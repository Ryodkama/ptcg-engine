//! 効果の中で選ぶものが、このあとどうなるか。
//!
//! 選んだものを入れる変数を、これから行う効果が何に使うかを、行う順にたどる。カードごとの表は持たない。

use serde::Serialize;

use super::tree::{
    AttackSource, CardSource, Destination, Effect, Expr, Flips, Selection, Target, Var,
};
use super::unread;

/// 選んだものの使いみち。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Purpose {
    /// 効果からは分からない。
    Unknown,
    /// 手札に加えるか、手札にもどす。
    ToHand,
    /// 山札にもどして切る。
    ShuffleIntoDeck,
    /// 山札の上に置く。
    ToDeckTop,
    /// 山札の下に置く。
    ToDeckBottom,
    /// トラッシュする。
    Discard,
    /// ロストゾーンに置く。
    ToLostZone,
    /// ベンチに出す。
    ToBench,
    /// バトル場に出す。
    ToActive,
    /// 動かさずに見せる。
    Reveal,
    /// ポケモンにつけるエネルギー。
    Attach,
    /// ほかのポケモンにつけ替えるエネルギー。
    MoveEnergy,
    /// エネルギーをつける先のポケモン。
    ReceiveEnergy,
    /// 付いているカードを使うポケモン（エネルギーをトラッシュする、つけ替えるなど）。
    UseAttached,
    /// バトルポケモンと入れ替えるベンチポケモン。
    SwitchIn,
    /// ワザのダメージを与える。
    Damage,
    /// ダメカンをのせる。
    PlaceDamageCounters,
    /// ダメカンを取り除く。回復ではない。
    RemoveDamageCounters,
    /// HP を回復する。
    Heal,
    /// きぜつさせる。
    KnockOut,
    /// 進化させるポケモン。
    Evolve,
    /// 進化先のカード。
    EvolveInto,
    /// 退化させるポケモン。
    Devolve,
    /// 山札のカードと入れ替えるポケモン。
    Replace,
    /// 場のポケモンと入れ替えるカード。
    ReplaceWith,
    /// 効果を受ける（「次の相手の番」に働く効果など）。
    ReceiveEffect,
    /// 特殊状態にする。
    ApplyCondition,
    /// 特殊状態を回復する。
    RecoverConditions,
    /// 書かれているワザを使うカード。
    AttackSource,
    /// 使うワザ。
    UseAttack,
    /// 使えなくするワザ。
    ForbidAttack,
    /// コインを投げるポケモン。
    FlipCoin,
    /// 選んだ数か種類で、ほかの効果の量か、行うかが決まる。
    Amount,
}

/// 使いみち 1 つと、1 枚か 1 匹ごとの量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ChosenUse {
    purpose: Purpose,
    amount: Option<u32>,
}

impl ChosenUse {
    fn without_amount(purpose: Purpose) -> Self {
        Self {
            purpose,
            amount: None,
        }
    }

    /// 使いみち。
    #[must_use]
    pub fn purpose(self) -> Purpose {
        self.purpose
    }

    /// 1 匹ごとの量。ダメージの素点、ダメカンの数、回復する HP。選ぶ前に決まっていないか、量の無い使いみち
    /// なら `None`。
    #[must_use]
    pub fn amount(self) -> Option<u32> {
        self.amount
    }
}

/// 選択の目的。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChoicePurpose {
    uses: Vec<ChosenUse>,
    remaining: Option<u32>,
    by_choice: Vec<Purpose>,
}

impl ChoicePurpose {
    /// 選んだものがどれも `purpose` になる判断。
    pub(crate) fn only(purpose: Purpose) -> Self {
        Self {
            uses: vec![ChosenUse::without_amount(purpose)],
            remaining: None,
            by_choice: Vec::new(),
        }
    }

    /// 選択肢ごとに使いみちが違う判断。`by_choice` は選択肢と同じ並びで、選び終える選択肢は [`Purpose::Unknown`]。
    pub(crate) fn by_choice_of(by_choice: Vec<Purpose>) -> Self {
        let mut uses: Vec<ChosenUse> = Vec::new();
        for &purpose in &by_choice {
            if purpose != Purpose::Unknown && uses.iter().all(|used| used.purpose != purpose) {
                uses.push(ChosenUse::without_amount(purpose));
            }
        }
        Self {
            uses,
            remaining: None,
            by_choice,
        }
    }

    /// 使いみちが 1 つだけなら、選択肢ごとには分けない。
    pub(crate) fn unless_the_same(mut self) -> Self {
        if self.uses.len() == 1 {
            self.by_choice.clear();
        }
        self
    }

    /// `uses` が空なら、効果からは分からない。
    pub(super) fn new(mut uses: Vec<ChosenUse>, remaining: Option<u32>) -> Self {
        if uses.is_empty() {
            uses.push(ChosenUse::without_amount(Purpose::Unknown));
        }
        Self {
            uses,
            remaining,
            by_choice: Vec::new(),
        }
    }

    /// 選んだものの使いみち。行う順で、同じものは 1 つにまとめる。1 つ以上ある。
    ///
    /// 条件によって行わないことがあるものも含む。量や条件を決めるだけの [`Purpose::Amount`] は最後に置く。
    #[must_use]
    pub fn uses(&self) -> &[ChosenUse] {
        &self.uses
    }

    /// これから選ぶものも含めた、残りの数。好きなようにのせるダメカンの数か、個数で選ぶエネルギーの個数。
    /// ほかの選択では `None`。
    #[must_use]
    pub fn remaining(&self) -> Option<u32> {
        self.remaining
    }

    /// 選択肢ごとに使いみちが違うときの、選択肢と同じ並びの使いみち。ほかの選択では空。
    ///
    /// きぜつしたポケモンを手札にもどすか、ロストゾーンに置くかを選ぶ判断（動くのは、選んだカードではなく、
    /// きぜつしたポケモン）と、手札にもどるものとトラッシュするものがある、にげるためのエネルギーを選ぶ判断で使う。
    /// 選び終える選択肢は [`Purpose::Unknown`]。
    #[must_use]
    pub fn by_choice(&self) -> &[Purpose] {
        &self.by_choice
    }
}

/// 選んだものの使いみちを、行う順に集める。
pub(super) struct Tracer<'a> {
    /// 選んだものが入っている変数。
    chosen: Vec<Var>,
    /// 選ぶカードが、もう場のポケモンに付いているか。
    attached: bool,
    /// 式の値を、今の盤面で求める。
    eval: &'a dyn Fn(&Expr) -> u32,
    /// 選んだあとに別のものを入れた変数。
    replaced: Vec<Var>,
    uses: Vec<ChosenUse>,
    sets_amount: bool,
    /// 残りの効果を行わない。
    ended: bool,
}

impl<'a> Tracer<'a> {
    pub(super) fn new(store: Var, attached: bool, eval: &'a dyn Fn(&Expr) -> u32) -> Self {
        Self {
            chosen: vec![store],
            attached,
            eval,
            replaced: Vec::new(),
            uses: Vec::new(),
            sets_amount: false,
            ended: false,
        }
    }

    pub(super) fn finish(mut self) -> Vec<ChosenUse> {
        if self.sets_amount {
            self.add(Purpose::Amount, None);
        }
        self.uses
    }

    fn holds(&self, var: Var) -> bool {
        self.chosen.contains(&var)
    }

    fn aims_at(&self, target: Target) -> bool {
        matches!(target, Target::Chosen(var) if self.holds(var))
    }

    fn add(&mut self, purpose: Purpose, amount: Option<u32>) {
        match self.uses.iter_mut().find(|used| used.purpose == purpose) {
            // 何を選ぶかで量が変わるなど、1 つに決まらない。
            Some(used) if used.amount != amount => used.amount = None,
            Some(_) => {}
            None => self.uses.push(ChosenUse { purpose, amount }),
        }
    }

    fn add_if(&mut self, used: bool, purpose: Purpose) {
        if used {
            self.add(purpose, None);
        }
    }

    /// `target` が選んだものなら、`count` の量で使う。
    fn add_amount(&mut self, target: Target, purpose: Purpose, count: &Expr) {
        if self.aims_at(target) {
            let amount = self.is_settled(count).then(|| (self.eval)(count));
            self.add(purpose, amount);
        }
        self.measure(count);
    }

    /// 今の値のまま変わらず、両者に分かる式か。盤面を数える式は、行うまでに変わりうる。
    fn is_settled(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Const(_) => true,
            Expr::Heads(coins) | Expr::Tails(coins) => !self.replaced.contains(coins),
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Min(a, b) => {
                self.is_settled(a) && self.is_settled(b)
            }
            Expr::Count(_)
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
            | Expr::Holds(_)
            | Expr::CountersReceived
            | Expr::AttackDamageTaken(_)
            | Expr::TimesPicked { .. } => false,
        }
    }

    fn measure(&mut self, expr: &Expr) {
        self.sets_amount |= self.chosen.iter().any(|&var| unread::in_expr(expr, var));
    }

    /// `store` に別のものを入れる。`subset` なら、選んだものの一部が入る。
    pub(super) fn store(&mut self, store: Var, subset: bool) {
        self.replaced.push(store);
        self.chosen.retain(|&var| var != store);
        if subset {
            self.chosen.push(store);
        }
    }

    /// `from` が選んだものの中から選ぶか。選んだポケモンに付いているカードを選ぶときは、使いみちに足す。
    fn narrows(&mut self, from: CardSource) -> bool {
        match from {
            CardSource::Looked(cards) | CardSource::Chosen(cards) => self.holds(cards),
            CardSource::Attached(target) | CardSource::Tools(target) => {
                self.add_if(self.aims_at(target), Purpose::UseAttached);
                false
            }
            CardSource::Zone { .. }
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => false,
        }
    }

    pub(super) fn run_all<'e>(&mut self, effects: impl IntoIterator<Item = &'e Effect>) {
        for effect in effects {
            self.run(effect);
        }
    }

    /// 行わないこともある効果。別のものを入れても、前のものが残っていることがある。
    pub(super) fn maybe(&mut self, effect: &Effect) {
        let before = self.chosen.clone();
        self.run(effect);
        self.ended = false;
        for var in before {
            if !self.holds(var) {
                self.chosen.push(var);
            }
        }
    }

    /// ポケモンを 1 匹ずつ `each` に入れて `body` を行う。`subset` なら、選んだポケモンを順に入れる。
    pub(super) fn each(&mut self, subset: bool, each: Var, body: &Effect) {
        let held = self.holds(each);
        self.store(each, subset);
        self.maybe(body);
        self.chosen.retain(|&var| var != each);
        if held {
            self.chosen.push(each);
        }
    }

    pub(super) fn run(&mut self, effect: &Effect) {
        if self.ended || self.chosen.is_empty() {
            return;
        }
        match effect {
            Effect::Seq(effects) => self.run_all(effects),
            Effect::If {
                cond,
                then,
                otherwise,
            } => {
                self.sets_amount |= self.chosen.iter().any(|&var| unread::in_cond(cond, var));
                self.maybe(then);
                if let Some(otherwise) = otherwise {
                    self.maybe(otherwise);
                }
            }
            Effect::ChooseOne { options, .. } => {
                for option in options {
                    self.maybe(option);
                }
            }
            Effect::Optional { effect, .. } => self.maybe(effect),
            Effect::AndThen { first, then } => {
                self.run(first);
                self.maybe(then);
            }
            Effect::Repeat { times, body } => {
                self.measure(times);
                self.maybe(body);
            }
            Effect::ForEachPokemon {
                pokemon,
                each,
                body,
            } => self.each(self.holds(*pokemon), *each, body),
            Effect::FlipCoins { flips, store, .. } => {
                if let Flips::Times(times) = flips {
                    self.measure(times);
                }
                self.store(*store, false);
            }
            Effect::FlipCoinForEach { pokemon, heads } => {
                let flips = self.holds(*pokemon);
                self.add_if(flips, Purpose::FlipCoin);
                self.store(*heads, flips);
            }
            Effect::LookAtDeckTop { count, store, .. }
            | Effect::LookAtDeckBottom { count, store, .. }
            | Effect::DiscardDeckTop { count, store, .. }
            | Effect::LoseDeckTop { count, store, .. }
            | Effect::PickUnseen { count, store, .. } => {
                self.measure(count);
                self.store(*store, false);
            }
            Effect::ChooseCards {
                from,
                selection,
                store,
                ..
            } => {
                self.select(selection);
                let subset = self.narrows(*from);
                self.store(*store, subset);
            }
            Effect::CollectCards { from, store, .. } => {
                let subset = self.narrows(*from);
                self.store(*store, subset);
            }
            Effect::ChoosePokemon {
                selection, store, ..
            } => {
                self.select(selection);
                self.store(*store, false);
            }
            Effect::OrderForCoins { store, .. }
            | Effect::ChooseReceiver { store, .. }
            | Effect::CollectPokemonMatching { store, .. }
            | Effect::Clear(store) => self.store(*store, false),
            Effect::CollectPokemon { target, store } => {
                let same = self.aims_at(*target);
                self.store(*store, same);
            }
            Effect::MoveCards { cards, to } | Effect::MoveCardsRevealed { cards, to } => {
                self.add_if(self.holds(*cards), moved_to(*to));
            }
            Effect::Reveal { cards } => self.add_if(self.holds(*cards), Purpose::Reveal),
            // 使いみちは、続けて行う命令が決める。
            Effect::TellName { .. } => {}
            Effect::AnswerHp { store, .. }
            | Effect::AnswerType { store, .. }
            | Effect::PlayRockPaperScissors { store } => self.store(*store, false),
            Effect::ShuffleToDeckBottom { cards } => {
                self.add_if(self.holds(*cards), Purpose::ToDeckBottom);
            }
            Effect::Draw { count, .. } | Effect::DrawFromBottom { count, .. } => {
                self.measure(count);
            }
            Effect::PlaceDamageCounters { target, count } => {
                self.add_amount(*target, Purpose::PlaceDamageCounters, count);
            }
            Effect::RemoveDamageCounters {
                target,
                count,
                store,
            } => {
                self.add_amount(*target, Purpose::RemoveDamageCounters, count);
                self.store(*store, false);
            }
            Effect::Heal { target, amount } => self.add_amount(*target, Purpose::Heal, amount),
            Effect::Damage(spec) => self.add_amount(spec.target, Purpose::Damage, &spec.base),
            Effect::KnockOut { target } => self.add_if(self.aims_at(*target), Purpose::KnockOut),
            Effect::Switch { with, .. } => self.add_if(self.holds(*with), Purpose::SwitchIn),
            Effect::AttachEnergy { cards, to } => {
                self.attach(*cards);
                self.add_if(self.aims_at(*to), Purpose::ReceiveEnergy);
            }
            Effect::AttachTool { cards, to } => {
                self.add_if(self.holds(*cards), Purpose::Attach);
                self.add_if(self.aims_at(*to), Purpose::ReceiveEffect);
            }
            Effect::AttachThisCard { to } => {
                self.add_if(self.aims_at(*to), Purpose::ReceiveEffect);
            }
            Effect::SetNumber { value, store } => {
                self.measure(value);
                self.store(*store, false);
            }
            Effect::AttachEnergyToEach { cards, to } => {
                self.attach(*cards);
                self.add_if(self.holds(*to), Purpose::ReceiveEnergy);
            }
            Effect::Listen { target, .. }
            | Effect::ApplyContinuous { target, .. }
            | Effect::GrantAbility { target, .. } => {
                self.add_if(self.aims_at(*target), Purpose::ReceiveEffect);
            }
            Effect::ApplyCondition { target, .. } => {
                self.add_if(self.aims_at(*target), Purpose::ApplyCondition);
            }
            Effect::RecoverConditions { target } | Effect::RecoverCondition { target, .. } => {
                self.add_if(self.aims_at(*target), Purpose::RecoverConditions);
            }
            Effect::ChooseAttack { from, store, .. } => {
                if let AttackSource::Cards(cards, _) = from.any_attack() {
                    self.add_if(self.holds(*cards), Purpose::AttackSource);
                }
                self.store(*store, false);
            }
            Effect::UseAttack(attack) => {
                self.add_if(self.holds(*attack), Purpose::UseAttack);
                self.ended = true;
            }
            Effect::UseRecordedAttack { .. } => self.ended = true,
            // どの効果になるかは、カードを見るまで分からない。
            Effect::UseTrainerEffect(card) | Effect::LetOpponentUse(card) => {
                self.add_if(self.holds(*card), Purpose::Unknown);
            }
            Effect::ReplaceCard { card, pokemon }
            | Effect::Cover { card, pokemon }
            | Effect::PutInPlaceOf { card, pokemon } => {
                self.add_if(self.holds(*card), Purpose::ReplaceWith);
                self.add_if(self.aims_at(*pokemon), Purpose::Replace);
            }
            Effect::Evolve { card, pokemon } => {
                self.add_if(self.holds(*card), Purpose::EvolveInto);
                self.add_if(self.holds(*pokemon), Purpose::Evolve);
            }
            Effect::Devolve { target, .. } => {
                self.add_if(self.aims_at(*target), Purpose::Devolve);
            }
            Effect::ReturnToHand { target } => {
                self.add_if(self.aims_at(*target), Purpose::ToHand);
            }
            Effect::LosePokemon { target, .. } => {
                self.add_if(self.aims_at(*target), Purpose::ToLostZone);
            }
            Effect::DiscardPokemon { pokemon, .. } => {
                self.add_if(self.holds(*pokemon), Purpose::Discard);
            }
            Effect::PutInActive { card } => self.add_if(self.holds(*card), Purpose::ToActive),
            Effect::PutStadiumInPlay { card, .. } => {
                self.add_if(self.holds(*card), Purpose::Unknown);
            }
            Effect::MorePoisonCounters { target, .. } => {
                self.add_if(self.aims_at(*target), Purpose::ReceiveEffect);
            }
            Effect::ForbidAttack { target, attack, .. } => {
                self.add_if(self.holds(*attack), Purpose::ForbidAttack);
                self.add_if(self.aims_at(*target), Purpose::ReceiveEffect);
            }
            Effect::ChooseFaceDownPrize { store, .. }
            | Effect::ChoosePrizes { store, .. }
            | Effect::CollectPrizes { store, .. }
            | Effect::LookAtPrizes { store, .. } => {
                self.store(*store, false);
            }
            // カードを選ぶ判断では選ばない。
            Effect::ShowPrize { .. }
            | Effect::PutInPrizes { .. }
            | Effect::SwapPrizeWithDeckTop { .. } => {}
            Effect::SwapPrize { prize, .. } => self.add_if(self.holds(*prize), Purpose::ToHand),
            // 残りは、後の文が使う。
            Effect::Exclude { .. } | Effect::KeepMovable { .. } => {}
            Effect::FailAttack => self.ended = true,
            // 切れば、どこに置いたかは残らない。
            Effect::ShuffleDeck { .. } | Effect::ShuffleHandIntoDeck { .. } => {
                for used in &mut self.uses {
                    if matches!(used.purpose, Purpose::ToDeckTop | Purpose::ToDeckBottom) {
                        used.purpose = Purpose::ShuffleIntoDeck;
                    }
                }
            }
            Effect::ApplyContinuousToPlayer { .. }
            | Effect::EndAttackEffects { .. }
            | Effect::ListenForYou { .. }
            | Effect::EndTurn
            | Effect::ExtraTurn
            | Effect::WinGame { .. }
            | Effect::ChangePrizes { .. }
            | Effect::ChooseNextActive { .. }
            | Effect::TakePrizes { .. }
            | Effect::ShufflePrizes { .. }
            | Effect::PutDeckTopInPrizes { .. }
            | Effect::PutDeckTopOnBottom { .. }
            | Effect::ReplacePrizes { .. } => {}
            Effect::Custom(_) => self.unknown(),
        }
    }

    /// 中身の分からない処理が、選んだものを使うかもしれない。
    pub(super) fn unknown(&mut self) {
        self.add(Purpose::Unknown, None);
    }

    fn attach(&mut self, cards: Var) {
        let purpose = if self.attached {
            Purpose::MoveEnergy
        } else {
            Purpose::Attach
        };
        self.add_if(self.holds(cards), purpose);
    }

    fn select(&mut self, selection: &Selection) {
        match selection {
            Selection::Exactly(count)
            | Selection::UpTo(count)
            | Selection::Repeated(count)
            | Selection::Units(count)
            | Selection::UpToUnits(count) => self.measure(count),
            Selection::Between(min, max) => {
                self.measure(min);
                self.measure(max);
            }
            Selection::AnyNumber | Selection::All | Selection::OneOfEach(_) => {}
        }
    }
}

fn moved_to(to: Destination) -> Purpose {
    match to {
        Destination::Hand => Purpose::ToHand,
        Destination::Discard => Purpose::Discard,
        Destination::LostZone => Purpose::ToLostZone,
        Destination::DeckTop => Purpose::ToDeckTop,
        Destination::DeckBottom => Purpose::ToDeckBottom,
        Destination::Bench => Purpose::ToBench,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applied::Duration;
    use crate::effect::{
        CardFilter, CardZone, Cond, PlayerSpec, PokemonFilter, PokemonGroup, SwitchReceiver,
    };

    const V0: Var = Var(0);
    const V1: Var = Var(1);

    /// 変数 0 に選んだあと `effect` を行うときの使いみち。コインのオモテは 3 回とする。
    fn uses(effect: Effect) -> Vec<(Purpose, Option<u32>)> {
        let eval = |expr: &Expr| {
            if let Expr::Const(value) = expr {
                return u32::from(*value);
            }
            assert_eq!(
                *expr,
                Expr::Mul(Box::new(Expr::Heads(V1)), Box::new(Expr::Const(2)))
            );
            6
        };
        let mut tracer = Tracer::new(V0, false, &eval);
        tracer.run(&effect);
        let uses = tracer.finish();
        uses.iter()
            .map(|used| (used.purpose, used.amount))
            .collect()
    }

    fn moves(cards: Var, to: Destination) -> Effect {
        Effect::MoveCards { cards, to }
    }

    fn counters(on: Var, count: Expr) -> Effect {
        Effect::PlaceDamageCounters {
            target: Target::Chosen(on),
            count,
        }
    }

    fn shuffle() -> Effect {
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        }
    }

    fn choose_cards(from: CardSource, store: Var) -> Effect {
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from,
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store,
        }
    }

    #[test]
    fn uses_are_listed_in_the_order_they_happen() {
        use Purpose::{
            Amount, Attach, Discard, Reveal, ShuffleIntoDeck, SwitchIn, ToBench, ToDeckBottom,
            ToDeckTop, ToHand,
        };
        assert_eq!(uses(moves(V1, Destination::Hand)), []);
        assert_eq!(uses(moves(V0, Destination::Bench)), [(ToBench, None)]);
        // 山札から選んで切ってから、上に置く。
        let top = Effect::seq([shuffle(), moves(V0, Destination::DeckTop)]);
        assert_eq!(uses(top), [(ToDeckTop, None)]);
        let back = Effect::seq([moves(V0, Destination::DeckTop), shuffle()]);
        assert_eq!(uses(back), [(ShuffleIntoDeck, None)]);
        let bottom = Effect::ShuffleToDeckBottom { cards: V0 };
        assert_eq!(uses(bottom), [(ToDeckBottom, None)]);
        // 2 枚選んで、1 枚は手札に、残りはつける。枚数で引く。
        let split = Effect::seq([
            Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Count(V0),
            },
            Effect::Reveal { cards: V0 },
            choose_cards(CardSource::Chosen(V0), V1),
            moves(V1, Destination::Hand),
            Effect::AttachEnergy {
                cards: V0,
                to: Target::This,
            },
        ]);
        let expected = [Reveal, ToHand, Attach, Amount].map(|purpose| (purpose, None));
        assert_eq!(uses(split), expected);
        // 別のものを入れたあとの使いみちは、数えない。
        let zone = CardSource::Zone {
            player: PlayerSpec::You,
            zone: CardZone::Hand,
        };
        let again = Effect::seq([
            moves(V0, Destination::Discard),
            choose_cards(zone, V0),
            moves(V0, Destination::Hand),
        ]);
        assert_eq!(uses(again), [(Discard, None)]);
        // 行わないことがあれば、前のものが残る。
        let maybe = Effect::seq([
            Effect::when(Cond::heads(V1), choose_cards(zone, V0)),
            moves(V0, Destination::Hand),
        ]);
        assert_eq!(uses(maybe), [(ToHand, None)]);
        let switch = Effect::Switch {
            player: PlayerSpec::You,
            with: V0,
            receiver: SwitchReceiver::Active,
        };
        let copied = Effect::seq([
            Effect::CollectPokemon {
                target: Target::Chosen(V0),
                store: V1,
            },
            Effect::Clear(V0),
            Effect::FailAttack,
            switch.clone(),
        ]);
        assert_eq!(uses(copied), []);
        assert_eq!(uses(switch), [(SwitchIn, None)]);
        let unknown = Effect::Custom(crate::effect::CustomId(1));
        assert_eq!(uses(unknown), [(Purpose::Unknown, None)]);
    }

    #[test]
    fn devolving_forbidding_and_entering_are_told_apart() {
        let devolve = Effect::Devolve {
            target: Target::Chosen(V0),
            to: Destination::Hand,
        };
        assert_eq!(uses(devolve), [(Purpose::Devolve, None)]);
        let back = Effect::ReturnToHand {
            target: Target::Chosen(V0),
        };
        assert_eq!(uses(back), [(Purpose::ToHand, None)]);
        assert_eq!(
            uses(Effect::PutInActive { card: V0 }),
            [(Purpose::ToActive, None)]
        );
        let forbid = |target, attack| Effect::ForbidAttack {
            target,
            attack,
            others: false,
            duration: Duration::OpponentsNextTurn,
        };
        assert_eq!(
            uses(forbid(Target::Chosen(V1), V0)),
            [(Purpose::ForbidAttack, None)]
        );
        assert_eq!(
            uses(forbid(Target::Chosen(V0), V1)),
            [(Purpose::ReceiveEffect, None)]
        );
        // 何回選んだかで、ダメージが決まる。
        let times = Expr::TimesPicked {
            picked: V0,
            pokemon: V1,
        };
        let each = Effect::ForEachPokemon {
            pokemon: V0,
            each: V1,
            body: Box::new(counters(V1, times)),
        };
        let expected = [Purpose::PlaceDamageCounters, Purpose::Amount];
        assert_eq!(uses(each), expected.map(|purpose| (purpose, None)));
        for selection in [
            Selection::Between(Expr::Count(V0), Expr::Const(4)),
            Selection::Between(Expr::Const(1), Expr::Count(V0)),
            Selection::Repeated(Expr::Count(V0)),
        ] {
            let mut choose = choose_cards(CardSource::Stadium, V1);
            if let Effect::ChooseCards { selection: s, .. } = &mut choose {
                *s = selection;
            }
            assert_eq!(uses(choose), [(Purpose::Amount, None)]);
        }
    }

    #[test]
    fn amounts_are_given_only_when_they_are_settled() {
        let placed = |amount| vec![(Purpose::PlaceDamageCounters, amount)];
        assert_eq!(uses(counters(V0, Expr::Const(2))), placed(Some(2)));
        let doubled = Expr::Mul(Box::new(Expr::Heads(V1)), Box::new(Expr::Const(2)));
        assert_eq!(uses(counters(V0, doubled.clone())), placed(Some(6)));
        // まだ投げていないコイン、盤面を数える式、2 通りの量。
        let flip = Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(2)),
            store: V1,
        };
        assert_eq!(
            uses(Effect::seq([flip, counters(V0, doubled)])),
            placed(None)
        );
        let energies = Expr::Energies(Target::This);
        assert_eq!(uses(counters(V0, energies)), placed(None));
        let one_of = Effect::ChooseOne {
            chooser: PlayerSpec::You,
            options: vec![counters(V0, Expr::Const(1)), counters(V0, Expr::Const(2))],
        };
        assert_eq!(uses(one_of), placed(None));
        // 選んだポケモンに付いているエネルギーをつけ替える。
        let source = Effect::seq([
            choose_cards(CardSource::Attached(Target::Chosen(V0)), V1),
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::Other(V0),
                selection: Selection::Exactly(Expr::Const(1)),
                store: Var(2),
            },
            Effect::AttachEnergy {
                cards: V1,
                to: Target::Chosen(Var(2)),
            },
        ]);
        assert_eq!(uses(source), [(Purpose::UseAttached, None)]);
    }
}
