//! 盤面のカードだけからは分からない、今の様子の見え方。解決中の効果、もう選んだカード、この番にしたこと、
//! 継続効果を反映した値。

use serde::Serialize;
use smallvec::SmallVec;

use crate::catalog::{EnergyType, Hp, Resistance, RetreatCost, Weakness};
use crate::damage::DamageCounters;
use crate::derived::PokemonDerived;
use crate::effect::{ChoicePurpose, EffectFrame, field_pokemon};
use crate::history::{Happening, UsedAttack};
use crate::ids::{
    AbilityIndex, AttackIndex, AttackRef, CardId, CardIdx, CardName, PlayerId, PokemonId,
};
use crate::stack::Frame;
use crate::state::GameState;
use crate::turn::TurnFrame;
use crate::zones::FieldPokemon;

use super::{CardView, EffectSource};

/// 解決している途中のワザ、特性、トレーナーズ、どうぐの効果 1 つ。両者に公開する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvingView {
    source: Option<EffectSource>,
    card: Option<CardView>,
    attack: Option<AttackIndex>,
    using: Option<AttackRef>,
    user: PlayerId,
    #[serde(skip_serializing_if = "Option::is_none")]
    decider: Option<PlayerId>,
    held: Vec<CardView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    told_name: Option<CardName>,
}

impl ResolvingView {
    /// 効果を持つカード。対戦の中では `None` にならない。
    #[must_use]
    pub fn source(&self) -> Option<EffectSource> {
        self.source
    }

    /// 効果を持つカードが、今どこにあるか分かっているとき、そのカード。
    #[must_use]
    pub fn card(&self) -> Option<CardView> {
        self.card
    }

    /// ワザなら、宣言したワザの、カードの中の並び順。
    #[must_use]
    pub fn attack(&self) -> Option<AttackIndex> {
        self.attack
    }

    /// ワザなら、今解決しているワザ。ほかのカードに書かれているワザを使ったときと、ワザの効果で選んだワザを
    /// 使っているときは、[`ResolvingView::source`] のカードのワザではない。
    #[must_use]
    pub fn using(&self) -> Option<AttackRef> {
        self.using
    }

    /// 使っているプレイヤー。
    #[must_use]
    pub fn user(&self) -> PlayerId {
        self.user
    }

    /// 使っているプレイヤーに代わって選ぶ相手。ふつうは `None`。
    #[must_use]
    pub fn decider(&self) -> Option<PlayerId> {
        self.decider
    }

    /// 効果が、このあとのために持っているカード。見たカードと、選び終えたカードとポケモン（いちばん上の
    /// カード）で、[`CardIdx`] の順。観測するプレイヤーに分からないものは含まない。
    #[must_use]
    pub fn held(&self) -> &[CardView] {
        &self.held
    }

    /// 相手が HP を答えるのを待っているなら、伝えた名前。どのカードかは、伝えたプレイヤーの観測の
    /// [`ResolvingView::held`] だけにある。
    #[must_use]
    pub fn told_name(&self) -> Option<CardName> {
        self.told_name
    }
}

/// 1 つずつ選んでいる途中の判断で、もう選んだもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickedView {
    player: PlayerId,
    count: u32,
    cards: Vec<CardView>,
}

impl PickedView {
    /// 選んでいるプレイヤー。
    #[must_use]
    pub fn player(&self) -> PlayerId {
        self.player
    }

    /// もう選んだ数。
    #[must_use]
    pub fn count(&self) -> u32 {
        self.count
    }

    /// もう選んだカードとポケモン（いちばん上のカード）。選んだ順。相手が手札や山札から伏せて選んで
    /// いるときは、数だけが分かり、空になる。
    #[must_use]
    pub fn cards(&self) -> &[CardView] {
        &self.cards
    }
}

/// 最後に使ったワザ。両者に公開する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LastAttackView {
    turn: u32,
    card: CardId,
    attack: AttackIndex,
    of: CardId,
    pokemon: Option<CardIdx>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    by_gx_effect: bool,
}

impl LastAttackView {
    /// 使った番。
    #[must_use]
    pub fn turn(self) -> u32 {
        self.turn
    }

    /// 使ったときの、いちばん上のカード。
    #[must_use]
    pub fn card(self) -> CardId {
        self.card
    }

    /// 使ったワザの並び順。
    #[must_use]
    pub fn attack(self) -> AttackIndex {
        self.attack
    }

    /// 使ったワザが書かれているカード。効果で使えるほかのカードのワザでなければ、[`LastAttackView::card`]。
    #[must_use]
    pub fn of(self) -> CardId {
        self.of
    }

    /// 使ったポケモンがまだ場にいれば、今のいちばん上のカード。
    #[must_use]
    pub fn pokemon(self) -> Option<CardIdx> {
        self.pokemon
    }

    /// その効果で、GX ワザを使ったか。
    #[must_use]
    pub fn by_gx_effect(self) -> bool {
        self.by_gx_effect
    }
}

/// この番に使った特性 1 つ。両者に公開する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UsedAbilityView {
    card: CardId,
    ability: AbilityIndex,
    pokemon: Option<CardIdx>,
}

impl UsedAbilityView {
    /// 特性を持っていたカード。
    #[must_use]
    pub fn card(self) -> CardId {
        self.card
    }

    /// 特性の並び順。
    #[must_use]
    pub fn ability(self) -> AbilityIndex {
        self.ability
    }

    /// 使ったポケモンがまだ場にいれば、今のいちばん上のカード。
    #[must_use]
    pub fn pokemon(self) -> Option<CardIdx> {
        self.pokemon
    }
}

/// 場のポケモンの、継続効果を反映した今の値。両者に公開する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PokemonStatsView {
    max_hp: Option<Hp>,
    types: SmallVec<[EnergyType; 4]>,
    weakness: Option<Weakness>,
    resistance: Option<Resistance>,
    retreat_cost: Option<RetreatCost>,
    attack_costs: SmallVec<[u8; 8]>,
    abilities_active: bool,
    tools_active: bool,
}

impl PokemonStatsView {
    /// 最大 HP。
    #[must_use]
    pub fn max_hp(&self) -> Option<Hp> {
        self.max_hp
    }

    /// タイプ。カードのタイプが先。
    #[must_use]
    pub fn types(&self) -> &[EnergyType] {
        &self.types
    }

    /// 弱点。
    #[must_use]
    pub fn weakness(&self) -> Option<Weakness> {
        self.weakness
    }

    /// 抵抗力。
    #[must_use]
    pub fn resistance(&self) -> Option<Resistance> {
        self.resistance
    }

    /// にげるためのエネルギーの数。
    #[must_use]
    pub fn retreat_cost(&self) -> Option<RetreatCost> {
        self.retreat_cost
    }

    /// ワザごとの、必要なエネルギーの数。BREAK進化ポケモンが引きついだワザは、自分のカードのワザのあとに並ぶ。
    /// 効果で増減するのは【無】の数だけで、必要なエネルギーがなくなる効果では 0 になるので、内訳はカードの表記から
    /// 分かる。
    #[must_use]
    pub fn attack_costs(&self) -> &[u8] {
        &self.attack_costs
    }

    /// 特性を持ち、それがなくなっていないか。
    #[must_use]
    pub fn abilities_active(&self) -> bool {
        self.abilities_active
    }

    /// 付いているどうぐの効果が、なくなっていないか。どうぐが付いていなくても `true`。
    #[must_use]
    pub fn tools_active(&self) -> bool {
        self.tools_active
    }
}

/// 場のポケモンに、この番に起きたこと。効果の条件に使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ThisTurnView {
    healed: bool,
    moved_from_bench: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    moved_from_bench_last_turn: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    retreated: bool,
    tool_attached_from_hand: bool,
    coins_reflipped: bool,
    attack_damage_taken: DamageCounters,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    damaged_in_active: bool,
}

impl ThisTurnView {
    /// HP を回復したか。
    #[must_use]
    pub fn healed(self) -> bool {
        self.healed
    }

    /// ベンチからバトル場に出たか。
    #[must_use]
    pub fn moved_from_bench(self) -> bool {
        self.moved_from_bench
    }

    /// 1 つ前の番に、ベンチからバトル場に出たか。
    #[must_use]
    pub fn moved_from_bench_last_turn(self) -> bool {
        self.moved_from_bench_last_turn
    }

    /// 持ち主の最後の番（今が持ち主の番なら今の番）に、バトル場からにげたか。
    #[must_use]
    pub fn retreated(self) -> bool {
        self.retreated
    }

    /// 手札からポケモンのどうぐをつけたか。
    #[must_use]
    pub fn tool_attached_from_hand(self) -> bool {
        self.tool_attached_from_hand
    }

    /// 「自分の番ごとに 1 回」の効果で、ワザのコインを投げなおしたか。
    #[must_use]
    pub fn coins_reflipped(self) -> bool {
        self.coins_reflipped
    }

    /// 最後の相手の番（今が相手の番なら今の番）に、相手のワザで受けたダメージぶんのダメカン。回復しても
    /// 減らず、残り HP より多いこともある。
    #[must_use]
    pub fn attack_damage_taken(self) -> DamageCounters {
        self.attack_damage_taken
    }

    /// 最後の相手の番に、バトル場で相手のワザのダメージを受けたか。今の場所とは関わらない。
    #[must_use]
    pub fn damaged_in_active(self) -> bool {
        self.damaged_in_active
    }
}

impl GameState {
    /// 解決している途中の効果。いちばん内側（次に進むもの）が先。
    pub(super) fn resolving_views(&self, me: PlayerId) -> Vec<ResolvingView> {
        self.frames_inside_out()
            .filter_map(|frame| match frame {
                Frame::Effect(effect) => Some((effect, None)),
                Frame::Attack(attack) => Some((attack.resolver(), Some(attack.attack()))),
                Frame::Setup(_)
                | Frame::Turn(_)
                | Frame::KnockOut(_)
                | Frame::Play(_)
                | Frame::Trigger(_)
                | Frame::Checkup(_) => None,
                #[cfg(test)]
                Frame::Test(_) => None,
            })
            .map(|(effect, attack)| self.resolving_view(me, effect, attack))
            .collect()
    }

    fn resolving_view(
        &self,
        me: PlayerId,
        effect: &EffectFrame,
        attack: Option<AttackIndex>,
    ) -> ResolvingView {
        let card = effect.origin().card();
        let mut held = effect.held_cards(self, me);
        held.sort_unstable();
        held.dedup();
        ResolvingView {
            source: self.effect_source(effect.origin()),
            card: self
                .is_known(card, me)
                .then(|| self.card_view(card))
                .flatten(),
            attack,
            using: effect.attack(),
            user: effect.user(),
            decider: effect.decider(),
            held: self.card_views(&held),
            told_name: effect.told_name(),
        }
    }

    /// この番の 1 回目のワザの途中か。
    pub(super) fn in_first_attack(&self) -> bool {
        self.has_frame(|frame| matches!(frame, Frame::Turn(TurnFrame::SecondAttack { .. })))
    }

    /// 効果の中で 1 つずつ選んでいる途中なら、もう選んだもの。
    pub(super) fn picked_view(&self, me: PlayerId) -> Option<PickedView> {
        if !self.is_waiting() {
            return None;
        }
        let effect = match self.frames_inside_out().next()? {
            Frame::Effect(effect) => effect,
            Frame::Attack(attack) => attack.resolver(),
            Frame::Setup(_)
            | Frame::Turn(_)
            | Frame::KnockOut(_)
            | Frame::Play(_)
            | Frame::Trigger(_)
            | Frame::Checkup(_) => return None,
            #[cfg(test)]
            Frame::Test(_) => return None,
        };
        let (player, count, cards) = effect.picked_so_far(self, me)?;
        Some(PickedView {
            player,
            count: u32::try_from(count).unwrap_or(u32::MAX),
            cards: self.card_views(&cards),
        })
    }

    /// 待っている選択の、選んだものの使いみち。選ぶプレイヤーだけに見せる。
    pub(super) fn choice_purpose(&self) -> Option<ChoicePurpose> {
        match self.frames_inside_out().next()? {
            Frame::Effect(effect) => effect.choice_purpose(self, &[]),
            Frame::Attack(attack) => attack.choice_purpose(self),
            Frame::Turn(turn) => turn.choice_purpose(self),
            Frame::KnockOut(knock_out) => knock_out.choice_purpose(self),
            Frame::Play(play) => play.choice_purpose(),
            Frame::Setup(_) | Frame::Trigger(_) | Frame::Checkup(_) => None,
            #[cfg(test)]
            Frame::Test(_) => None,
        }
    }

    pub(super) fn last_attack_view(&self, player: PlayerId) -> Option<LastAttackView> {
        self.history()
            .last_attack(player)
            .and_then(|used| self.used_attack_view(used))
    }

    pub(super) fn earlier_attack_views(&self, player: PlayerId) -> Vec<LastAttackView> {
        let earlier = self.history().earlier_attacks(player);
        earlier
            .filter_map(|used| self.used_attack_view(used))
            .collect()
    }

    fn used_attack_view(&self, used: UsedAttack) -> Option<LastAttackView> {
        let card = self.card(used.card?)?.id();
        Some(LastAttackView {
            turn: used.turn.get(),
            card,
            of: used.of.unwrap_or(card),
            attack: used.attack,
            pokemon: self.top_card(used.pokemon),
            by_gx_effect: used.by_gx_effect,
        })
    }

    pub(super) fn used_ability_views(&self, player: PlayerId) -> Vec<UsedAbilityView> {
        self.used_abilities()
            .by_player(player)
            .filter_map(|(pokemon, card, ability)| {
                Some(UsedAbilityView {
                    card: self.card(card)?.id(),
                    ability,
                    pokemon: pokemon.and_then(|pokemon| self.top_card(pokemon)),
                })
            })
            .collect()
    }

    fn top_card(&self, pokemon: PokemonId) -> Option<CardIdx> {
        field_pokemon(self, pokemon).map(FieldPokemon::card)
    }

    pub(crate) fn this_turn_view(&self, owner: PlayerId, pokemon: PokemonId) -> ThisTurnView {
        let turn = self.turn();
        let mut view = ThisTurnView {
            attack_damage_taken: self.history().attack_damage_taken(turn, owner, pokemon),
            damaged_in_active: self.history().damaged_in_active(turn, owner, pokemon),
            healed: false,
            moved_from_bench: false,
            moved_from_bench_last_turn: self.history().happened_last_turn(
                turn,
                pokemon,
                Happening::MovedFromBench,
            ),
            // 相手の番には、にげられない。
            retreated: self
                .history()
                .happened_last_turn(turn, pokemon, Happening::Retreated),
            tool_attached_from_hand: false,
            coins_reflipped: false,
        };
        for happening in self.history().happenings(self.turn(), pokemon) {
            match happening {
                Happening::Healed => view.healed = true,
                Happening::MovedFromBench => view.moved_from_bench = true,
                Happening::Retreated => view.retreated = true,
                Happening::ToolAttachedFromHand => view.tool_attached_from_hand = true,
                // 番の終わりまでにほかの行動は無いので、見せない。
                Happening::AttackCoinTails | Happening::NoMoreReflips => {}
                Happening::CoinsReflipped(_) => view.coins_reflipped = true,
            }
        }
        view
    }

    /// 場のポケモン（いちばん上のカードが `pokemon`）の今の値。準備の間は、裏向きのポケモンの特性が
    /// 分かってしまわないように出さない。
    pub(super) fn stats_view(&self, pokemon: CardIdx) -> Option<PokemonStatsView> {
        self.turn()?;
        let derived = self.derived().pokemon(pokemon)?;
        let id = self.card(pokemon)?.id();
        let mut attack_costs: SmallVec<[u8; 8]> = SmallVec::new();
        attack_costs.extend(self.attack_costs(derived, id, 0));
        if let Some(inherited) = self.inherited_by(pokemon).and_then(|card| self.card(card)) {
            attack_costs.extend(self.attack_costs(derived, inherited.id(), attack_costs.len()));
        }
        Some(PokemonStatsView {
            max_hp: derived.max_hp(),
            types: SmallVec::from_slice(derived.types()),
            weakness: derived.weakness(),
            resistance: derived.resistance(),
            retreat_cost: derived.retreat_cost(),
            attack_costs,
            abilities_active: derived.abilities_active(),
            tools_active: !derived.tools_negated(),
        })
    }

    /// カード `id` のワザごとの、必要なエネルギーの数。`before` は、ポケモンのワザの並びで、前に並ぶワザの数。
    fn attack_costs(
        &self,
        derived: &PokemonDerived,
        id: CardId,
        before: usize,
    ) -> impl Iterator<Item = u8> {
        let printed = (0..=u8::MAX).map(AttackIndex);
        let indices = printed.clone().skip(before);
        let attacks = printed.zip(self.catalog().attacks(id));
        indices.zip(attacks).map(move |(index, (attack, printed))| {
            let attack = AttackRef { card: id, attack };
            let named = derived.named_cost_change(self.catalog(), attack);
            derived.attack_cost_count(index, named, &printed.cost)
        })
    }
}

#[cfg(test)]
mod tests;
