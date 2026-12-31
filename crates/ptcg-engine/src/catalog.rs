//! カードの定義を引く入口。ルールの処理が、`CardId` から必要な定義を引くのに使う。
//!
//! 定義そのもの（基本データの読み込みと検証）は `ptcg-cards` が持ち、[`CardCatalog`] を実装する。
//! engine が `ptcg-cards` に依存せずに定義を使えるよう、形だけをここで決める（依存性の逆転）。
//! 引ける内容は、ルールの処理が要るようになった Issue で足す。

mod energy;
mod facts;
mod passive;
mod pokemon;
mod tag;
mod trigger;
mod usage;

use std::fmt;
use std::sync::Arc;

use arrayvec::ArrayVec;
use serde::{Deserialize, Serialize};

use crate::attack::AttackDef;
use crate::effect::{Cond, CustomFn, CustomId};
use crate::ids::{
    AbilityIndex, AttackIndex, AttackRef, CardId, CardName, DefId, NameId, NamePartId, Skill,
    SkillNameId,
};
use crate::trigger::TimingSet;
use facts::{FactTable, Facts};

pub use energy::{AttachTo, DiscardTurn, Provides, ProvidesWhen, Provision, SpecialEnergyDef};
pub use passive::{
    Ability, AbilityHolder, AttachedForm, AttackLender, AttackerKind, BaseDamageChange,
    BeforeEvolving, ConditionImmunity, ContinuousEffect, CounterChange, CounterCondition,
    DamageCondition, DamageReceiver, DamageSize, EnergyFilter, FieldFilter, FieldState,
    HandCondition, KnockOutCondition, Passive, PassiveCondition, PassiveCount, PokemonAction,
    Position, PrizeCondition, PrizeSource, Recipients, ReflipLimit, Stacking, TagFilter, Whose,
};
pub(crate) use passive::{AttackerTraits, Reads};
pub use pokemon::{
    Attack, Damage, DamageMark, PokemonStats, PokemonTypes, Resistance, Weakness, WeaknessModifier,
};
pub use tag::{CardTag, CardTags, CardTagsError};
pub use trigger::{
    AttachedTo, Declared, DeclaredWhen, MovedPokemon, Trigger, TriggerPokemon, TriggerWhen,
};
pub use usage::{AbilityLimit, Activated, FirstTurn, UseCost, UseEffect, UseFrom};

/// カードの中の効果の位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectSlot {
    /// この並び順のワザ。
    Attack(AttackIndex),
    /// この並び順の特性。
    Ability(AbilityIndex),
    /// トレーナーズの効果。
    Trainer,
    /// 特殊エネルギーの効果。
    SpecialEnergy,
    /// 古代能力。
    AncientTrait,
}

impl fmt::Display for EffectSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EffectSlot::Attack(i) => write!(f, "{} 番目のワザ", i.0),
            EffectSlot::Ability(i) => write!(f, "{} 番目の特性", i.0),
            EffectSlot::Trainer => f.write_str("トレーナーズの効果"),
            EffectSlot::SpecialEnergy => f.write_str("特殊エネルギーの効果"),
            EffectSlot::AncientTrait => f.write_str("古代能力"),
        }
    }
}

/// ある名前のポケモンから進化するカードを、まとめて見たもの（[`CardCatalog::evolutions`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Evolutions {
    /// どれかのカードが持つ、印刷された区分。
    pub tags: CardTags,
    /// 1 進化ポケモンのカードがあるか。
    pub stage1: bool,
}

impl Evolutions {
    /// 進化するカードの 1 枚が `other` のものを加える。
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self {
            tags: self.tags.printed_in_either(other.tags),
            stage1: self.stage1 || other.stage1,
        }
    }
}

/// `CardId` からカードの定義を引く。対戦の間は変わらない。
///
/// 状態は `Arc` で持ち、探索で複製しても定義は複製しない（docs/design.md 3 章）。
pub trait CardCatalog: Send + Sync {
    /// `id` のカードの種類。知らない ID なら `None`。
    fn kind(&self, id: CardId) -> Option<CardKind>;

    /// `id` のカードの名前の ID。知らない ID なら `None`。
    fn name_id(&self, id: CardId) -> Option<NameId>;

    /// `id` のカードの、名前と効果が同じカードの ID。知らない ID なら `None`。
    fn def_id(&self, id: CardId) -> Option<DefId>;

    /// `id` のポケモンの、ワザ、ダメージ計算、きぜつに使う定義。たねポケモンとして場に出せるトレーナーズ（化石）
    /// なら、場に出ているときの定義。どちらでもないか、知らない ID なら `None`。
    fn pokemon(&self, id: CardId) -> Option<PokemonStats<'_>>;

    /// `id` のポケモンの、名前と、その名前だけから分かること。ポケモンでないか、知らない ID なら `None`。既定では、
    /// どのカードでも `None` で、名前を伝える効果は何もしない。
    fn named_pokemon(&self, _id: CardId) -> Option<NamedPokemon<'_>> {
        None
    }

    /// `id` のカードのタグ。ポケモンなら [`PokemonStats::tags`] と同じ。知らない ID なら空。既定では、
    /// ポケモンのほかのカードにはタグが無い。
    fn tags(&self, id: CardId) -> CardTags {
        self.pokemon(id).map(|stats| stats.tags).unwrap_or_default()
    }

    /// `id` のカードの名前に、言葉 `part` がつくか（「名前に「●●」とつく」）。知らない ID なら `false`。
    /// 既定では、どのカードにもつかない。
    fn name_contains(&self, _id: CardId, _part: NamePartId) -> bool {
        false
    }

    /// `id` のポケモンの進化元の名前に、言葉 `part` がつくか。進化しないか、知らない ID なら `false`。既定では、
    /// どのカードにもつかない。
    fn evolves_from_name_containing(&self, _id: CardId, _part: NamePartId) -> bool {
        false
    }

    /// `id` のポケモンのカードに、`skill` が書かれているか（「ワザ「●●」を持つポケモン」）。知らない ID なら
    /// `false`。既定では、どのカードも持たない。
    fn has_skill(&self, _id: CardId, _skill: Skill) -> bool {
        false
    }

    /// ワザ `attack` の名前の ID。効果文が名前で指さないワザか、知らないワザなら `None`。既定では、どのワザにも
    /// 無い。
    fn attack_name(&self, _attack: AttackRef) -> Option<SkillNameId> {
        None
    }

    /// 手札の `evolution` を、場の `base` に重ねて進化できるか。進化元は [`NameId`] で照合する。
    /// どちらかを知らないか、ポケモンでなければ `false`。進化の時期の制限は見ない（ルールの側で見る）。
    fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool;

    /// 手札の 2 進化 `evolution` を、場のたねポケモン `base` に重ねて、1 進化をとばして進化
    /// できるか。`evolution` の進化元の名前の 1 進化ポケモンのどれかが、`base` の名前から進化する
    /// ときに `true`。進化の時期の制限は見ない。既定では、どれもできない。
    fn can_evolve_skipping_stage1(&self, _evolution: CardId, _base: CardId) -> bool {
        false
    }

    /// `base` の名前のポケモンから進化するカードについて分かること。進化するカードが 1 枚も無ければ `None`。カードの
    /// 一覧だけで決め、デッキに入っているかは見ない（[`CardCatalog::can_evolve_from`] と同じ照合）。
    fn evolutions(&self, base: CardId) -> Option<Evolutions>;

    /// `id` のポケモンの `attack` 番目のワザの、効果文を反映した定義（docs/design-effects.md 2.2）。
    /// `None` なら、ダメージの表記だけから定義を作る（[`AttackDef::printed`]）。既定では、どのワザも
    /// ダメージの表記だけで決まる。
    fn attack_def(&self, _id: CardId, _attack: AttackIndex) -> Option<&AttackDef> {
        None
    }

    /// 互換モードで、`id` のカードの `slot` の効果（ワザ、特性、グッズ、サポート）を使える条件。あれば、カードに
    /// 書かれた使える条件と、何も変わらないかの判定の代わりに、これだけを確かめる（docs/design.md 7 章「C++ 版との
    /// 互換モード」）。既定では、どの効果にも無い。
    fn cabt_condition(&self, _id: CardId, _slot: EffectSlot) -> Option<&Cond> {
        None
    }

    /// 効果の木の [`Effect::Custom`] が指す、カード固有の処理。知らない ID なら `None`。
    /// 既定では、カード固有の処理を持たない。
    fn custom_effect(&self, _id: CustomId) -> Option<CustomFn> {
        None
    }

    /// `id` のポケモンか、どうぐの特性。並びはカードの表記どおり。特性が無いか、知らない ID なら空。
    /// どうぐの特性は、[`AttackLender::ThisTool`] を受けているポケモンが使う。
    fn abilities(&self, _id: CardId) -> &[Ability] {
        &[]
    }

    /// `id` のどうぐかスタジアムが、場にあるかぎり働く効果。無いか、知らない ID なら空。
    fn trainer_passives(&self, _id: CardId) -> &[Passive] {
        &[]
    }

    /// `id` のポケモンの古代能力の効果。特性ではないので、特性をなくす効果を受けず、特性を持つポケモンにも
    /// 数えない。無いか、知らない ID なら空。
    fn ancient_trait(&self, _id: CardId) -> &[Passive] {
        &[]
    }

    /// `id` のどうぐかスタジアムが、場にあるかぎり出来事に合わせて働く効果。「このポケモン」は、どうぐが
    /// 付いているポケモンか、スタジアムなら出来事のポケモン。無いか、知らない ID なら空。
    fn trainer_triggers(&self, _id: CardId) -> &[Trigger] {
        &[]
    }

    /// `id` のグッズかサポートを使うときの定義。無いか、知らない ID なら `None` で、そのカードは使えない。
    /// スタジアムなら、場にあるあいだ、おたがいのプレイヤーが自分の番ごとに 1 回使える効果。
    fn trainer_effect(&self, _id: CardId) -> Option<&UseEffect> {
        None
    }

    /// `id` のグッズかサポートを、`from` から使うときの定義。無いか、知らない ID なら `None`。
    fn trainer_effect_from(&self, _id: CardId, _from: UseFrom) -> Option<&UseEffect> {
        None
    }

    /// どうぐか特殊エネルギー `card` を、ポケモン `pokemon`（いちばん上のカード）につけられるか。
    /// `has_type` は、そのポケモンが今持つタイプか（足されたタイプも含む）を答える。
    /// 既定では、特殊エネルギーの定義がつけられるポケモンを限っていなければ、どのポケモンにもつけられる。
    fn can_attach(
        &self,
        card: CardId,
        pokemon: CardId,
        has_type: &dyn Fn(EnergyType) -> bool,
    ) -> bool {
        match self.special_energy(card).and_then(|def| def.attach_to) {
            None => true,
            Some(AttachTo::Tagged(tag)) => self.tags(pokemon).contains(tag),
            Some(AttachTo::OfType(wanted)) => has_type(wanted),
            Some(AttachTo::Evolved) => matches!(
                self.kind(pokemon),
                Some(CardKind::Pokemon { stage, .. }) if stage.is_evolved()
            ),
        }
    }

    /// `id` のどうぐに書かれているワザ。無いか、知らない ID なら空。ワザの定義は
    /// [`CardCatalog::attack_def`] で答える。
    fn tool_attacks(&self, _id: CardId) -> &[Attack] {
        &[]
    }

    /// `id` のどうぐを、付いているポケモンの持ち主の番の終わりにトラッシュするか。知らない ID なら `false`。
    fn tool_discarded_at_end_of_turn(&self, _id: CardId) -> bool {
        false
    }

    /// `id` のスタジアムが、場に出ているこの名前のスタジアムをトラッシュしなければ場に出せないなら、その名前の
    /// カード。そのスタジアムを出した番でも場に出せる。無いか、知らない ID なら `None`。
    fn stadium_replaces(&self, _id: CardId) -> Option<CardId> {
        None
    }

    /// `id` のスタジアムを、上下の向きを選んで場に出すか。知らない ID なら `false`。
    ///
    /// 継続効果の「自分」は、上側に書かれた効果が向いているプレイヤー。
    fn stadium_has_sides(&self, _id: CardId) -> bool {
        false
    }

    /// 2 枚を組み合わせて 1 枚のスタジアムとして場に出すカードの、`id` と組み合わせるカード。1 枚で出せるか、
    /// 知らない ID なら `None`。
    ///
    /// 2 枚は、たがいに組み合わせるカードで、名前と効果が同じ。
    fn stadium_partner(&self, _id: CardId) -> Option<CardId> {
        None
    }

    /// 組み合わせて 1 匹のポケモンになるカード `id` の、同じ刷りのすべての種類。はじめの 1 枚が、場のポケモンを表す
    /// カード。1 枚で 1 匹になるカードか、知らない ID なら空。
    ///
    /// 刷りが違っても、[`CardCatalog::def_id`] が同じなら同じ種類。
    fn union_parts(&self, _id: CardId) -> &[CardId] {
        &[]
    }

    /// `id` のトレーナーズが、対戦準備で先攻と後攻を決めるときに使って、使ったプレイヤーを先攻にするものか。
    /// 知らない ID なら `false`。
    fn takes_first_turn(&self, _id: CardId) -> bool {
        false
    }

    /// `id` の特殊エネルギーの定義。特殊エネルギーでないか、知らない ID なら `None`。
    fn special_energy(&self, _id: CardId) -> Option<&SpecialEnergyDef> {
        None
    }

    /// 定義の全体から決まる値。保存した対戦を、違う定義で読まないようにするのに使う。求めるのに時間が
    /// かかることがある。分からなければ `None`。
    fn fingerprint(&self) -> Option<u64> {
        None
    }

    /// `id` のカードの基本データと効果の定義から決まる値。対戦の記録を、作ったときと違う定義で再生していることに
    /// 気付くのに使う。分からなければ `None`。
    fn card_fingerprint(&self, _id: CardId) -> Option<u64> {
        None
    }

    /// `id` のカードの、場にあるかぎり働く効果に、[`Passive::reads_counts`] のものがあるか。派生値を求めるたびに
    /// 聞くので、データベースは始めに求めておくとよい。
    fn reads_counts(&self, id: CardId) -> bool {
        let abilities = self.abilities(id).iter();
        let energy = self.special_energy(id).into_iter();
        abilities
            .flat_map(|ability| &ability.passives)
            .chain(self.trainer_passives(id))
            .chain(self.ancient_trait(id))
            .chain(energy.flat_map(|def| &def.passives))
            .any(Passive::reads_counts)
    }

    /// `id` のカードの、対戦に無ければ処理を省ける性質。対戦の状態を作るたびに、カードごとに聞くので、
    /// データベースは始めに求めておくとよい。
    fn rare_traits(&self, id: CardId) -> RareTraits {
        let attacks = self.pokemon(id).map_or(&[][..], |stats| stats.attacks);
        let attacks = (0..).zip(attacks.iter().chain(self.tool_attacks(id)));
        let abilities = self.abilities(id).iter();
        let energy = self.special_energy(id).into_iter();
        RareTraits::of(
            attacks.filter_map(|(index, _)| self.attack_def(id, AttackIndex(index))),
            abilities.flat_map(|ability| &ability.passives),
            self.trainer_passives(id)
                .iter()
                .chain(self.ancient_trait(id))
                .chain(energy.flat_map(|def| &def.passives)),
        )
        .with_uses(self.abilities(id), |from| {
            self.trainer_effect_from(id, from).is_some()
        })
        .with_tags(self.tags(id))
        .with_energy(self.special_energy(id))
        .with_first_turn(self.takes_first_turn(id))
    }
}

/// 少ないカードだけが持つ性質。対戦のどのカードも持たなければ、その処理を省く。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RareTraits {
    /// ベンチからも使えるワザがある（[`AttackDef::usable_from_bench`]）。
    pub attacks_from_bench: bool,
    /// 場にあるかぎり、コインをウラにする（[`ContinuousEffect::CoinsAreTails`]）。
    pub makes_coins_tails: bool,
    /// 特性をなくす特性、スタジアムの効果を受けなくする特性、もとのタイプでなくなる特性のどれかがある。働き始めた順で、
    /// どれが残るかが変わりうる。
    /// 効果で持つ特性（`Effect::GrantAbility`）は数えない。
    pub ability_order_matters: bool,
    /// 場にあるかぎり、手札のサポートの効果を変える（[`ContinuousEffect::SupportersOnlyDraw`]）。
    pub changes_supporters: bool,
    /// 場にあるかぎり、プレイヤーが相手のサポートかワザの効果を受けない
    /// （[`ContinuousEffect::NoSupporterEffectsOnPlayer`]、[`ContinuousEffect::NoAttackEffectsOnPlayer`]）。
    pub shields_player: bool,
    /// `shields_player` のうち、すでに受けている効果もなくすもの。
    pub clears_player: bool,
    /// トラッシュから使える（[`UseFrom::Discard`]）。
    pub used_from_discard: bool,
    /// 番のはじめに引いたとき、手札に加える前に使える（[`UseFrom::Drawn`]）。
    pub used_when_drawn: bool,
    /// トラッシュで組み合わせて、場に出す（[`CardTag::VUnion`]）。
    pub united_in_discard: bool,
    /// トラッシュに行く代わりに、ロストゾーンに行く（[`CardTag::PrismStar`]）。
    pub never_discarded: bool,
    /// 相手のポケモンにつけるどうぐ（[`CardTag::FlareGear`]）。
    pub attached_to_opponent: bool,
    /// 古代能力（[`CardCatalog::ancient_trait`]）。
    pub ancient_trait: bool,
    /// 場からトラッシュに行く代わりに、手札にもどる（[`SpecialEnergyDef::returned_when_discarded`]、
    /// [`ContinuousEffect::DiscardedToHand`]）。
    pub returned_when_discarded: bool,
    /// BREAK進化ポケモン（[`Stage::Break`]、[`CardTag::Break`]）。
    pub break_evolution: bool,
    /// ついているエネルギーのタイプを変える（[`ContinuousEffect::EnergiesAre`]）。
    /// 効果で受けるものは数えない。
    pub changes_energy_types: bool,
    /// 場のポケモンに広く、ワザの効果を受けなくする（[`ContinuousEffect::NoAttackEffects`]）。GX ワザの
    /// 効果だけを受けなくするものも含む。
    pub shelters_field: bool,
    /// 使うポケモンの残り HP で、ワザのダメージを変える（[`FieldState::DamagedWithHpAtMost`]）。
    pub strengthens_hurt_user: bool,
    /// ポケモンのカードなのに、「ポケモンのどうぐ」か特殊エネルギーとしてポケモンにつく（[`Ability::attached`]）。
    pub attached_as_other: bool,
    /// 対戦準備で先攻と後攻を決めるときに使う（[`CardCatalog::takes_first_turn`]）。
    pub takes_first_turn: bool,
    /// 自分のトレーナーズの効果でトラッシュされたときに働く（[`TriggerWhen::DiscardedByOwnTrainer`]）。
    pub heard_when_discarded: bool,
    /// 相手のポケモンがにげたときに働く（[`TriggerWhen::OpponentRetreated`]）。
    pub hears_retreat: bool,
    /// 手札からエネルギーを 2 枚同時につけられる（[`ContinuousEffect::TwoEnergiesFromHand`]）。
    pub two_energies_from_hand: bool,
    /// ほかのポケモンか、決まったどうぐを手札から出したときに使える特性（[`DeclaredWhen::PlayedWithAttack`]、
    /// [`DeclaredWhen::ToolAttachedNamed`]）。
    pub hears_played_cards: bool,
}

impl RareTraits {
    /// ワザの定義 `attacks` と、場にあるかぎり働く効果のうち特性の `abilities`、ほかの `others` を持つカードの性質。
    pub fn of<'a>(
        attacks: impl IntoIterator<Item = &'a AttackDef>,
        abilities: impl IntoIterator<Item = &'a Passive>,
        others: impl IntoIterator<Item = &'a Passive>,
    ) -> Self {
        let mut traits = Self {
            attacks_from_bench: attacks.into_iter().any(|def| def.usable_from_bench),
            ..Self::default()
        };
        for passive in abilities {
            traits.add(passive);
            traits.ability_order_matters |= passive.effect.negates_abilities()
                || matches!(
                    passive.effect,
                    ContinuousEffect::NoStadiumEffects
                        | ContinuousEffect::TypesOfOwnBasicEnergy
                        | ContinuousEffect::TypeIs(_)
                        | ContinuousEffect::TypesOfOpponentsActive
                );
        }
        for passive in others {
            traits.add(passive);
        }
        traits
    }

    /// 出どころの種類によらない性質を足す。
    fn add(
        &mut self,
        Passive {
            effect,
            recipients,
            condition,
            ..
        }: &Passive,
    ) {
        self.changes_energy_types |= matches!(effect, ContinuousEffect::EnergiesAre(_));
        self.shelters_field |= matches!(
            effect,
            ContinuousEffect::NoAttackEffects(_)
                | ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::UsingGxAttack)
        ) && matches!(recipients, Recipients::Field(_));
        self.strengthens_hurt_user |= matches!(
            condition,
            PassiveCondition::Holder(FieldFilter {
                state: Some(FieldState::DamagedWithHpAtMost(_)),
                ..
            })
        );
        self.two_energies_from_hand |= *effect == ContinuousEffect::TwoEnergiesFromHand;
        self.makes_coins_tails |= *effect == ContinuousEffect::CoinsAreTails;
        self.changes_supporters |= matches!(effect, ContinuousEffect::SupportersOnlyDraw(_));
        let from_attacks = *effect == ContinuousEffect::NoAttackEffectsOnPlayer;
        self.clears_player |= from_attacks;
        self.shields_player |=
            from_attacks || *effect == ContinuousEffect::NoSupporterEffectsOnPlayer;
        self.returned_when_discarded |= *effect == ContinuousEffect::DiscardedToHand;
    }

    /// 特性 `abilities` か、`from` から使えるかを `trainer` が答えるトレーナーズの効果を、場にも手札にも無いときに
    /// 使えるかと、特性でポケモンにつくかを足す。
    #[must_use]
    pub fn with_uses(self, abilities: &[Ability], trainer: impl Fn(UseFrom) -> bool) -> Self {
        let used = |from| trainer(from) || abilities.iter().any(|a| a.used_from(from).is_some());
        Self {
            used_from_discard: used(UseFrom::Discard),
            used_when_drawn: used(UseFrom::Drawn),
            attached_as_other: abilities.iter().any(|a| a.attached.is_some()),
            hears_played_cards: (abilities.iter().filter_map(|a| a.declared.as_ref())).any(
                |declared| {
                    let when = declared.when;
                    matches!(
                        when,
                        DeclaredWhen::PlayedWithAttack(_) | DeclaredWhen::ToolAttachedNamed(_)
                    )
                },
            ),
            heard_when_discarded: (abilities.iter().flat_map(|ability| &ability.triggers))
                .any(|trigger| matches!(trigger.when, TriggerWhen::DiscardedByOwnTrainer(_))),
            hears_retreat: (abilities.iter().flat_map(|ability| &ability.triggers))
                .any(|trigger| trigger.when == TriggerWhen::OpponentRetreated),
            ..self
        }
    }

    /// カードのタグ `tags` で決まる性質を足す。
    #[must_use]
    pub fn with_tags(self, tags: CardTags) -> Self {
        Self {
            never_discarded: tags.contains(CardTag::PrismStar),
            attached_to_opponent: tags.contains(CardTag::FlareGear),
            ancient_trait: tags.contains(CardTag::AncientTrait),
            break_evolution: tags.contains(CardTag::Break),
            united_in_discard: tags.contains(CardTag::VUnion),
            ..self
        }
    }

    /// 特殊エネルギーの定義 `energy` で決まる性質を足す。
    #[must_use]
    pub fn with_energy(self, energy: Option<&SpecialEnergyDef>) -> Self {
        Self {
            returned_when_discarded: self.returned_when_discarded
                || energy.is_some_and(|def| def.returned_when_discarded),
            ..self
        }
    }

    /// 先攻と後攻を決めるときに使うカードか（`takes`）を足す。
    #[must_use]
    pub fn with_first_turn(self, takes: bool) -> Self {
        Self {
            takes_first_turn: takes,
            ..self
        }
    }

    /// どちらかが持つ性質。
    #[must_use]
    fn or(self, other: Self) -> Self {
        Self {
            attacks_from_bench: self.attacks_from_bench || other.attacks_from_bench,
            makes_coins_tails: self.makes_coins_tails || other.makes_coins_tails,
            ability_order_matters: self.ability_order_matters || other.ability_order_matters,
            changes_supporters: self.changes_supporters || other.changes_supporters,
            shields_player: self.shields_player || other.shields_player,
            clears_player: self.clears_player || other.clears_player,
            used_from_discard: self.used_from_discard || other.used_from_discard,
            used_when_drawn: self.used_when_drawn || other.used_when_drawn,
            united_in_discard: self.united_in_discard || other.united_in_discard,
            never_discarded: self.never_discarded || other.never_discarded,
            attached_to_opponent: self.attached_to_opponent || other.attached_to_opponent,
            ancient_trait: self.ancient_trait || other.ancient_trait,
            returned_when_discarded: self.returned_when_discarded || other.returned_when_discarded,
            break_evolution: self.break_evolution || other.break_evolution,
            changes_energy_types: self.changes_energy_types || other.changes_energy_types,
            shelters_field: self.shelters_field || other.shelters_field,
            strengthens_hurt_user: self.strengthens_hurt_user || other.strengthens_hurt_user,
            attached_as_other: self.attached_as_other || other.attached_as_other,
            takes_first_turn: self.takes_first_turn || other.takes_first_turn,
            heard_when_discarded: self.heard_when_discarded || other.heard_when_discarded,
            hears_retreat: self.hears_retreat || other.hears_retreat,
            hears_played_cards: self.hears_played_cards || other.hears_played_cards,
            two_energies_from_hand: self.two_energies_from_hand || other.two_energies_from_hand,
        }
    }
}

/// ポケモンの名前と、名前だけから分かること。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedPokemon<'a> {
    /// 名前。
    pub name: CardName,
    /// この名前のポケモンのカードに書かれている HP。小さい順で、重複は無い。
    pub hps: &'a [Hp],
}

/// カードの種類と、種類ごとにルールが使う定義。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardKind {
    /// ポケモン。
    Pokemon {
        /// 進化段階。
        stage: Stage,
        /// にげるためのエネルギーの数。
        retreat: RetreatCost,
    },
    /// 基本エネルギー。
    BasicEnergy {
        /// 出すエネルギーのタイプ。
        energy_type: EnergyType,
    },
    /// 特殊エネルギー。働くタイプと個数は、ついているポケモンで決まる（[`CardCatalog::special_energy`]）。
    SpecialEnergy,
    /// トレーナーズ。
    Trainer(TrainerKind),
}

impl CardKind {
    /// たねポケモンか。
    #[must_use]
    pub fn is_basic_pokemon(self) -> bool {
        match self {
            CardKind::Pokemon { stage, .. } => stage == Stage::Basic,
            CardKind::BasicEnergy { .. } | CardKind::SpecialEnergy | CardKind::Trainer(_) => false,
        }
    }

    /// ポケモンか。
    #[must_use]
    pub(crate) fn is_pokemon(self) -> bool {
        match self {
            CardKind::Pokemon { .. } => true,
            CardKind::BasicEnergy { .. } | CardKind::SpecialEnergy | CardKind::Trainer(_) => false,
        }
    }

    /// 基本エネルギーか。
    #[must_use]
    pub fn is_basic_energy(self) -> bool {
        match self {
            CardKind::BasicEnergy { .. } => true,
            CardKind::Pokemon { .. } | CardKind::SpecialEnergy | CardKind::Trainer(_) => false,
        }
    }

    /// エネルギー（基本エネルギーか特殊エネルギー）か。
    #[must_use]
    pub fn is_energy(self) -> bool {
        match self {
            CardKind::BasicEnergy { .. } | CardKind::SpecialEnergy => true,
            CardKind::Pokemon { .. } | CardKind::Trainer(_) => false,
        }
    }

    /// トレーナーズなら、その種類。
    #[must_use]
    pub fn trainer(self) -> Option<TrainerKind> {
        match self {
            CardKind::Trainer(kind) => Some(kind),
            CardKind::Pokemon { .. } | CardKind::BasicEnergy { .. } | CardKind::SpecialEnergy => {
                None
            }
        }
    }
}

/// トレーナーズの種類（上級ガイド p.10〜11）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainerKind {
    /// グッズ。番に何枚でも使える。
    Item,
    /// サポート。番に 1 枚だけ使え、先攻の最初の番は使えない。
    Supporter,
    /// スタジアム。番に 1 枚だけ出せ、場と同じ名前のスタジアムは出せない。
    Stadium,
    /// ポケモンのどうぐ。ポケモンにつける。
    Tool,
}

/// 進化段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// たね
    Basic,
    /// 1 進化
    Stage1,
    /// 2 進化
    Stage2,
    /// M進化。ゲンシカイキも含む。1 進化でも 2 進化でもないが、進化ポケモン（公式 Q&A のトレーニングセンター、
    /// しんかのおこう）。このポケモンになったとき、自分の番は終わる（カードのルール）。
    Mega,
    /// BREAK進化。1 進化でも 2 進化でもないが、進化ポケモン（公式 Q&A のトレーニングセンター、しんかのおこう）。進化する前の
    /// カードから、ワザや特性などを引きつぐ（カードのルール。`inherit`）。
    Break,
    /// ポケモン VMAX の V 進化。1 進化でも 2 進化でもないが、進化ポケモン（公式 Q&A のハイパーアロマ、
    /// しんかのおこう）。
    #[serde(rename = "vmax")]
    VMax,
    /// ポケモン VSTAR の V 進化。進化ポケモンとしての扱いは VMAX と同じ。
    #[serde(rename = "vstar")]
    VStar,
    /// 復元。カードの効果でだけ場に出せる。たねポケモンでも進化ポケモンでもない（公式 Q&A のしんかのきせき、
    /// 化石発掘員）。
    Restored,
    /// ポケモン V-UNION。4 種類のカードを組み合わせて場に出す（[`CardCatalog::union_parts`]）。たねポケモンでも
    /// 進化ポケモンでもない（公式 Q&A のクイックボール、しんかのおこう）。
    VUnion,
}

impl Stage {
    /// 進化ポケモンの進化段階。
    pub const EVOLVED: [Stage; 6] = [
        Stage::Stage1,
        Stage::Stage2,
        Stage::Mega,
        Stage::Break,
        Stage::VMax,
        Stage::VStar,
    ];

    /// 進化ポケモンか。
    #[must_use]
    pub const fn is_evolved(self) -> bool {
        match self {
            Stage::Stage1
            | Stage::Stage2
            | Stage::Mega
            | Stage::Break
            | Stage::VMax
            | Stage::VStar => true,
            Stage::Basic | Stage::Restored | Stage::VUnion => false,
        }
    }
}

/// ポケモンとエネルギーのタイプ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnergyType {
    /// 草
    Grass,
    /// 炎
    Fire,
    /// 水
    Water,
    /// 雷
    Lightning,
    /// 超
    Psychic,
    /// 闘
    Fighting,
    /// 悪
    Darkness,
    /// 鋼
    Metal,
    /// ドラゴン
    Dragon,
    /// フェアリー
    Fairy,
    /// 無色
    Colorless,
}

impl EnergyType {
    /// すべてのタイプ。
    pub const ALL: [EnergyType; 11] = [
        EnergyType::Grass,
        EnergyType::Fire,
        EnergyType::Water,
        EnergyType::Lightning,
        EnergyType::Psychic,
        EnergyType::Fighting,
        EnergyType::Darkness,
        EnergyType::Metal,
        EnergyType::Dragon,
        EnergyType::Fairy,
        EnergyType::Colorless,
    ];
}

/// にげるためのエネルギーの数（カードの表記の【無】の数）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RetreatCost(pub u8);

/// 最大 HP。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hp(pub u16);

/// きぜつしたときに相手がとるサイドの枚数。ふつうは 1 枚で、カードの特別なルール
/// （「ポケモンexがきぜつしたとき、相手はサイドを2枚とる。」など）があればその枚数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PrizeCount(pub u8);

/// スタジアム `id` を場に置くときの、すべてのカード。組み合わせるカードは ID の順にし、どちらから出しても
/// 同じ盤面にする。
pub(crate) fn stadium_cards(catalog: &dyn CardCatalog, id: CardId) -> ArrayVec<CardId, 2> {
    let mut cards: ArrayVec<CardId, 2> = [id].into_iter().collect();
    cards.extend(catalog.stadium_partner(id));
    cards.sort_unstable();
    cards
}

/// 状態が持つカードの定義。
///
/// 定義は保存せず、比べもしない。保存と比較の対象は対戦の様子で、定義は復元する側が渡す。
#[derive(Clone)]
pub(crate) struct Catalog(
    Arc<dyn CardCatalog>,
    RareTraits,
    HeardTimings,
    Arc<FactTable>,
);

/// 対戦のどれかのカードに書かれた効果が、聞く時期。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HeardTimings {
    pub(crate) abilities: TimingSet,
    /// どうぐとスタジアム。
    pub(crate) trainers: TimingSet,
    pub(crate) energies: TimingSet,
}

impl Catalog {
    pub(crate) fn new(catalog: Arc<dyn CardCatalog>) -> Self {
        Self(
            catalog,
            RareTraits::default(),
            HeardTimings::default(),
            Arc::new(FactTable::new()),
        )
    }

    /// 対戦にカード `id` があることを伝える。
    pub(crate) fn add_card(&mut self, id: CardId) {
        if self.facts(id).is_some() {
            return;
        }
        self.1 = self.1.or(self.0.rare_traits(id));
        self.2 = self.with_heard(id);
        if !self.3.is_full() {
            Arc::make_mut(&mut self.3).insert(self.0.as_ref(), id);
        }
    }

    /// `id` のカードについて、先に引いておいたこと。伝えられていないカードか、表に入りきらないカードなら `None`。
    #[inline]
    fn facts(&self, id: CardId) -> Option<&Facts> {
        self.3.get(id)
    }

    /// `facts` で、`id` のカードにその定義が無いと分かるか。
    #[inline]
    fn lacks(&self, id: CardId, has: impl Fn(&Facts) -> bool) -> bool {
        self.facts(id).is_some_and(|facts| !has(facts))
    }

    /// 聞く時期に、カード `id` の効果のものを足したもの。
    fn with_heard(&self, id: CardId) -> HeardTimings {
        let abilities = self.0.abilities(id).iter();
        let energy = self.0.special_energy(id);
        let mut heard = self.2;
        (heard.abilities).add(abilities.flat_map(|ability| &ability.triggers));
        heard.trainers.add(self.0.trainer_triggers(id));
        (heard.energies).add(energy.into_iter().flat_map(|energy| &energy.triggers));
        heard
    }

    /// 先に引いておいたことが、`ids` のカードを含み、今の定義と同じか。
    pub(crate) fn is_current(&self, ids: impl IntoIterator<Item = CardId>) -> bool {
        self.3.matches(self.0.as_ref())
            && ids.into_iter().all(|id| {
                self.1.or(self.0.rare_traits(id)) == self.1
                    && self.with_heard(id) == self.2
                    && (self.facts(id).is_some() || self.3.is_full())
            })
    }

    #[cfg(test)]
    pub(crate) fn forget_rare_traits(&mut self) {
        self.1 = RareTraits::default();
    }

    #[cfg(test)]
    pub(crate) fn forget_heard_timings(&mut self) {
        self.2 = HeardTimings::default();
    }

    /// 対戦のどれかのカードに書かれた効果が、聞く時期。
    #[inline]
    pub(crate) fn heard_timings(&self) -> &HeardTimings {
        &self.2
    }

    /// 対戦のどれかのカードが持つ性質。
    #[inline]
    pub(crate) fn traits_in_game(&self) -> &RareTraits {
        &self.1
    }

    /// 対戦のどれかのカードがBREAK進化ポケモンか。盤面を調べるたびに見るので、ほかの性質を写さない。
    #[inline]
    pub(crate) fn has_break_evolution(&self) -> bool {
        self.1.break_evolution
    }

    /// `id` のカードの種類。
    #[inline]
    pub(crate) fn kind(&self, id: CardId) -> Option<CardKind> {
        match self.facts(id) {
            Some(facts) => facts.kind,
            None => self.0.kind(id),
        }
    }

    /// 互換モードで、`id` のカードの `slot` の効果を使える条件。
    pub(crate) fn cabt_condition(&self, id: CardId, slot: EffectSlot) -> Option<&Cond> {
        self.0.cabt_condition(id, slot)
    }

    /// `id` が、場に出せるたねポケモンか。知らない ID は、たねポケモンとして扱わない。
    pub(crate) fn is_basic_pokemon(&self, id: CardId) -> bool {
        self.kind(id).is_some_and(CardKind::is_basic_pokemon) && !self.enters_only_by_replacing(id)
    }

    /// `id` が、たねポケモンでなくても、対戦準備でバトル場に出せるカードか。`second` は、後攻プレイヤーのカードか。
    pub(crate) fn may_start_in_active(&self, id: CardId, second: bool) -> bool {
        self.placed_by_ability(id, |a| {
            a.active_in_setup || second && a.placed_in_setup_going_second
        }) || self.enters_only_in_setup(id)
    }

    /// `id` が、対戦準備でベンチに出せるカードか。`second` は、後攻プレイヤーのカードか。
    pub(crate) fn may_start_on_bench(&self, id: CardId, second: bool) -> bool {
        self.is_basic_pokemon(id)
            || self.enters_only_in_setup(id)
            || second && self.placed_by_ability(id, |a| a.placed_in_setup_going_second)
    }

    /// ポケモン `id` が、対戦準備で場に出せるようにする特性 `placed` を持つか。
    fn placed_by_ability(&self, id: CardId, placed: impl Fn(&Ability) -> bool) -> bool {
        self.kind(id).is_some_and(CardKind::is_pokemon) && self.abilities(id).iter().any(placed)
    }

    /// `id` が、対戦準備でだけ、たねポケモンとして場に出せるトレーナーズか。
    pub(crate) fn enters_only_in_setup(&self, id: CardId) -> bool {
        let only = |passive: &Passive| passive.effect == ContinuousEffect::OnlyInSetup;
        self.is_fossil(id) && self.trainer_passives(id).iter().any(only)
    }

    /// `id` が、トラッシュにあるかぎり、手札に加えられず、山札にもどせないカードか。
    pub(crate) fn stays_in_discard(&self, id: CardId) -> bool {
        let stays = |passive: &Passive| passive.effect == ContinuousEffect::StaysInDiscard;
        self.trainer_passives(id).iter().any(stays)
    }

    /// `id` が、手札から使ったグッズとサポートの効果を受けないスタジアムか。
    pub(crate) fn stadium_ignores_trainers(&self, id: CardId) -> bool {
        let ignores =
            |passive: &Passive| passive.effect == ContinuousEffect::StadiumIgnoresTrainers;
        self.trainer_passives(id).iter().any(ignores)
    }

    /// `id` が、効果でベンチに出せるポケモンか化石か。化石を出せるのは、化石を選べる効果だけ。場への出し方を限る特性は
    /// 見ない（[`enters_only_by_replacing`](crate::effect::enters_only_by_replacing)）。BREAK進化ポケモンは出せない
    /// （公式 Q&A のアオギリの切り札、カイリューGX）。組み合わせて出すカードも出せない（公式 Q&A のベラカス
    /// 「さいきのいのり」）。
    pub(crate) fn can_be_benched(&self, id: CardId) -> bool {
        let pokemon = self.kind(id).is_some_and(CardKind::is_pokemon) || self.is_fossil(id);
        pokemon
            && !self.enters_only_in_setup(id)
            && self.stage(id) != Some(Stage::Break)
            && self.union_parts(id).is_empty()
    }

    /// 組み合わせて 1 匹のポケモンになるカード `id` の、同じ刷りのすべての種類。
    /// `id` が、手札のポケモンを上にかさねる特性（メタモン「へんしん」）を持つか。
    pub(crate) fn may_be_covered(&self, id: CardId) -> bool {
        let mut abilities = self.abilities(id).iter();
        abilities.any(|ability| {
            let activated = ability.activated.as_ref();
            activated.is_some_and(|activated| activated.usage.effect.covers_this_pokemon())
        })
    }

    #[inline]
    pub(crate) fn union_parts(&self, id: CardId) -> &[CardId] {
        if self.lacks(id, |facts| facts.has_union_parts) {
            return &[];
        }
        self.0.union_parts(id)
    }

    /// ポケモン `id` について、場に出ていないとき、名前とタイプと区分のほかは調べられないか（公式 Q&A のマメパト
    /// 「とりぶえ」と V-UNION）。
    pub(crate) fn is_unknown_out_of_play(&self, id: CardId) -> bool {
        !self.union_parts(id).is_empty()
    }

    /// `id` が、たねポケモンとして場に出せるトレーナーズ（化石）か。場に出ていないときは、トレーナーズとして
    /// 扱う（公式 Q&A の「〜の化石」）。
    pub(crate) fn is_fossil(&self, id: CardId) -> bool {
        match self.facts(id) {
            Some(facts) => facts.has_pokemon && facts.kind.and_then(CardKind::trainer).is_some(),
            None => {
                self.kind(id).and_then(CardKind::trainer).is_some() && self.pokemon(id).is_some()
            }
        }
    }

    /// 場のポケモンのいちばん上にある `id` のカードの種類。化石は、にげるためのエネルギーを持たないたねポケモン。
    pub(crate) fn kind_in_play(&self, id: CardId) -> Option<CardKind> {
        if self.is_fossil(id) {
            return Some(CardKind::Pokemon {
                stage: Stage::Basic,
                retreat: RetreatCost(0),
            });
        }
        self.kind(id)
    }

    /// ポケモンについている `id` のカードの種類。「ポケモンのどうぐ」か特殊エネルギーとしてついているポケモンの
    /// カードは、その種類。
    #[inline]
    pub(crate) fn kind_attached(&self, id: CardId) -> Option<CardKind> {
        let kind = self.kind(id)?;
        if kind.is_pokemon() && self.has_attached_pokemon() {
            return Some(self.attached_form(id).unwrap_or(kind));
        }
        Some(kind)
    }

    #[cold]
    fn attached_form(&self, id: CardId) -> Option<CardKind> {
        let mut abilities = self.abilities(id).iter();
        let form = abilities.find_map(|ability| ability.attached.as_ref())?;
        Some(match form {
            AttachedForm::Tool { .. } => CardKind::Trainer(TrainerKind::Tool),
            AttachedForm::Energy(_) => CardKind::SpecialEnergy,
        })
    }

    /// 対戦のどれかのカードが、ポケモンのカードなのに、どうぐか特殊エネルギーとしてつくか。
    #[inline]
    pub(crate) fn has_attached_pokemon(&self) -> bool {
        self.1.attached_as_other
    }

    /// `id` が、先攻と後攻を決めるときに使うカードか。
    pub(crate) fn takes_first_turn(&self, id: CardId) -> bool {
        self.0.takes_first_turn(id)
    }

    /// 場の `id` のポケモンの、進化段階と、にげるためのエネルギーの数。ポケモンでなければ `None`。
    pub(crate) fn pokemon_kind(&self, id: CardId) -> Option<(Stage, RetreatCost)> {
        match self.kind_in_play(id)? {
            CardKind::Pokemon { stage, retreat } => Some((stage, retreat)),
            CardKind::BasicEnergy { .. } | CardKind::SpecialEnergy | CardKind::Trainer(_) => None,
        }
    }

    /// `id` のカードに書かれているワザ。ポケモンかどうぐのもの。
    pub(crate) fn attacks(&self, id: CardId) -> &[Attack] {
        match self.pokemon(id) {
            Some(stats) => stats.attacks,
            None => self.0.tool_attacks(id),
        }
    }

    /// `id` のどうぐを、付いているポケモンの持ち主の番の終わりにトラッシュするか。
    pub(crate) fn tool_discarded_at_end_of_turn(&self, id: CardId) -> bool {
        self.0.tool_discarded_at_end_of_turn(id)
    }

    /// `id` のスタジアムを出すときにトラッシュする、決まった名前のスタジアム。無ければ `None`。
    pub(crate) fn stadium_replaces(&self, id: CardId) -> Option<CardId> {
        self.0.stadium_replaces(id)
    }

    /// `id` のスタジアムを、上下の向きを選んで場に出すか。
    pub(crate) fn stadium_has_sides(&self, id: CardId) -> bool {
        self.0.stadium_has_sides(id)
    }

    /// `id` と組み合わせて 1 枚のスタジアムになるカード。1 枚で出せるなら `None`。
    pub(crate) fn stadium_partner(&self, id: CardId) -> Option<CardId> {
        self.0.stadium_partner(id)
    }

    /// スタジアム `id` を場に置くときの、すべてのカード（[`stadium_cards`]）。
    pub(crate) fn stadium_cards(&self, id: CardId) -> ArrayVec<CardId, 2> {
        stadium_cards(self.0.as_ref(), id)
    }

    /// `id` のポケモンの進化段階。ポケモンでなければ `None`。
    pub(crate) fn stage(&self, id: CardId) -> Option<Stage> {
        self.pokemon_kind(id).map(|(stage, _)| stage)
    }

    /// `id` のポケモンの、ワザとダメージ計算に使う定義。
    #[inline]
    pub(crate) fn pokemon(&self, id: CardId) -> Option<PokemonStats<'_>> {
        if self.lacks(id, |facts| facts.has_pokemon) {
            return None;
        }
        self.0.pokemon(id)
    }

    /// `id` のカードのタグ。
    #[inline]
    pub(crate) fn tags(&self, id: CardId) -> CardTags {
        match self.facts(id) {
            Some(facts) => facts.tags,
            None => self.0.tags(id),
        }
    }

    /// `id` のカードの名前に、言葉 `part` がつくか。
    pub(crate) fn name_contains(&self, id: CardId, part: NamePartId) -> bool {
        self.0.name_contains(id, part)
    }

    /// `id` のポケモンの進化元の名前に、言葉 `part` がつくか。
    pub(crate) fn evolves_from_name_containing(&self, id: CardId, part: NamePartId) -> bool {
        self.0.evolves_from_name_containing(id, part)
    }

    /// `id` のポケモンのカードに、`skill` が書かれているか。
    pub(crate) fn has_skill(&self, id: CardId, skill: Skill) -> bool {
        self.0.has_skill(id, skill)
    }

    /// ワザ `attack` の名前の ID。効果文が名前で指さないワザなら `None`。
    pub(crate) fn attack_name(&self, attack: AttackRef) -> Option<SkillNameId> {
        self.0.attack_name(attack)
    }

    /// `id` の特殊エネルギーの定義。
    #[inline]
    pub(crate) fn special_energy(&self, id: CardId) -> Option<&SpecialEnergyDef> {
        if self.lacks(id, |facts| facts.has_special_energy) {
            return None;
        }
        self.0.special_energy(id)
    }

    /// `id` のカードの効果に、[`Passive::reads_counts`] のものがあるか。
    #[inline]
    pub(crate) fn reads_counts(&self, id: CardId) -> bool {
        match self.facts(id) {
            Some(facts) => facts.reads_counts,
            None => self.0.reads_counts(id),
        }
    }

    /// `id` の定義の ID。
    #[inline]
    pub(crate) fn def_id(&self, id: CardId) -> Option<DefId> {
        match self.facts(id) {
            Some(facts) => facts.def_id,
            None => self.0.def_id(id),
        }
    }

    /// `id` のポケモンか、どうぐの特性。
    #[inline]
    pub(crate) fn abilities(&self, id: CardId) -> &[Ability] {
        if self.lacks(id, |facts| facts.has_abilities) {
            return &[];
        }
        self.0.abilities(id)
    }

    /// `id` のどうぐかスタジアムの、場にあるかぎり働く効果。
    #[inline]
    pub(crate) fn trainer_passives(&self, id: CardId) -> &[Passive] {
        if self.lacks(id, |facts| facts.has_trainer_passives) {
            return &[];
        }
        self.0.trainer_passives(id)
    }

    /// `id` のポケモンの古代能力の効果。対戦のどのカードにも無ければ、定義を引かない。
    pub(crate) fn ancient_trait(&self, id: CardId) -> &[Passive] {
        if self.1.ancient_trait {
            self.0.ancient_trait(id)
        } else {
            &[]
        }
    }

    /// `id` のどうぐかスタジアムの、出来事に合わせて働く効果。
    #[inline]
    pub(crate) fn trainer_triggers(&self, id: CardId) -> &[Trigger] {
        if self.lacks(id, |facts| facts.has_trainer_triggers) {
            return &[];
        }
        self.0.trainer_triggers(id)
    }

    /// `id` のポケモンの名前と、名前だけから分かること。
    pub(crate) fn named_pokemon(&self, id: CardId) -> Option<NamedPokemon<'_>> {
        self.0.named_pokemon(id)
    }

    /// `id` が、この名前のポケモンか。
    pub(crate) fn is_named(&self, id: CardId, name: CardName) -> bool {
        self.named_pokemon(id)
            .is_some_and(|named| named.name == name)
    }

    /// `id` の名前の ID。
    #[inline]
    pub(crate) fn name_id(&self, id: CardId) -> Option<NameId> {
        match self.facts(id) {
            Some(facts) => facts.name_id,
            None => self.0.name_id(id),
        }
    }

    /// `id` のグッズかサポートを使うときの定義。スタジアムなら、番ごとに 1 回使える効果。
    #[inline]
    pub(crate) fn trainer_effect(&self, id: CardId) -> Option<&UseEffect> {
        if self.lacks(id, |facts| facts.has_trainer_effect) {
            return None;
        }
        self.0.trainer_effect(id)
    }

    /// `id` のグッズかサポートを、`from` から使うときの定義。
    pub(crate) fn trainer_effect_from(&self, id: CardId, from: UseFrom) -> Option<&UseEffect> {
        self.0.trainer_effect_from(id, from)
    }

    /// `card` を `pokemon` につけられるか。
    pub(crate) fn can_attach(
        &self,
        card: CardId,
        pokemon: CardId,
        has_type: &dyn Fn(EnergyType) -> bool,
    ) -> bool {
        self.0.can_attach(card, pokemon, has_type)
    }

    /// `evolution` を `base` に重ねて進化できるか。場への出し方を限る特性は見ない。
    pub(crate) fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
        self.0.can_evolve_from(evolution, base)
    }

    /// `id` のポケモンに、入れ替える効果でしか場に出せない特性があるか。
    pub(crate) fn enters_only_by_replacing(&self, id: CardId) -> bool {
        let mut abilities = self.abilities(id).iter();
        abilities.any(|ability| ability.enters_only_by_replacing)
    }

    /// `id` のポケモンを、カード `by` の特性の効果でなら、ベンチに出せるか。
    pub(crate) fn benched_by_ability_of(&self, id: CardId, by: CardId) -> bool {
        let mut names = self.abilities(id).iter();
        names.any(|ability| {
            let name = ability.benched_by_ability.as_ref();
            name.is_some_and(|name| self.abilities(by).iter().any(|by| by.name == *name))
        })
    }

    /// `evolution` を `base` に重ねて、1 進化をとばして進化できるか。場への出し方を限る特性は見ない。
    pub(crate) fn can_evolve_skipping_stage1(&self, evolution: CardId, base: CardId) -> bool {
        self.0.can_evolve_skipping_stage1(evolution, base)
    }

    /// `base` の名前のポケモンから進化するカードについて分かること。進化するカードが無ければ `None`。
    pub(crate) fn evolutions(&self, base: CardId) -> Option<Evolutions> {
        self.0.evolutions(base)
    }

    /// `id` のポケモンの `attack` 番目のワザの、カードの定義が持つ定義。
    pub(crate) fn attack_def(&self, id: CardId, attack: AttackIndex) -> Option<&AttackDef> {
        self.0.attack_def(id, attack)
    }

    /// カード固有の処理 `id`。
    pub(crate) fn custom_effect(&self, id: CustomId) -> Option<CustomFn> {
        self.0.custom_effect(id)
    }
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 定義の全部を出すと、状態の表示が読めなくなる。
        f.write_str("Catalog")
    }
}

impl PartialEq for Catalog {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for Catalog {}

#[cfg(test)]
pub(crate) mod testing {
    //! テストに使う架空のカードの定義。

    use std::collections::BTreeMap;

    use super::*;
    use crate::state::GameState;

    /// 架空のたねポケモン。にげるためのエネルギーは 1 個。
    pub(crate) const BASIC: CardId = CardId(1);
    /// 架空の別のたねポケモン。にげるためのエネルギーは 0 個。
    pub(crate) const OTHER_BASIC: CardId = CardId(2);
    /// 架空の 1 進化ポケモン。[`BASIC`] から進化する。にげるためのエネルギーは 2 個。
    pub(crate) const STAGE1: CardId = CardId(3);
    /// 架空の基本エネルギー（炎）。
    pub(crate) const ENERGY: CardId = CardId(4);
    /// 架空の別の基本エネルギー（水）。
    pub(crate) const OTHER_ENERGY: CardId = CardId(5);
    /// 架空の 2 進化ポケモン。[`STAGE1`] から進化する。にげるためのエネルギーは 3 個。
    pub(crate) const STAGE2: CardId = CardId(6);

    /// 決めた ID だけを知っている定義。
    struct Listed {
        kinds: BTreeMap<CardId, CardKind>,
        /// 進化するポケモンと、その進化元。
        evolves_from: BTreeMap<CardId, CardId>,
    }

    impl CardCatalog for Listed {
        fn kind(&self, id: CardId) -> Option<CardKind> {
            self.kinds.get(&id).copied()
        }

        // 架空のカードは、どれも名前が違う。
        fn name_id(&self, id: CardId) -> Option<NameId> {
            self.kinds.contains_key(&id).then_some(NameId(id.0))
        }

        fn def_id(&self, id: CardId) -> Option<DefId> {
            self.kinds.contains_key(&id).then_some(DefId(id.0))
        }

        fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
            self.evolves_from.get(&evolution) == Some(&base)
        }

        fn evolutions(&self, base: CardId) -> Option<Evolutions> {
            let mut bases = self.evolves_from.values();
            bases.any(|&from| from == base).then(Evolutions::default)
        }

        // ワザを使わないテストのための定義なので、ワザとダメージ計算の定義は持たない。
        fn pokemon(&self, _id: CardId) -> Option<PokemonStats<'_>> {
            None
        }
    }

    fn pokemon(stage: Stage, retreat: u8) -> CardKind {
        CardKind::Pokemon {
            stage,
            retreat: RetreatCost(retreat),
        }
    }

    fn energy(energy_type: EnergyType) -> CardKind {
        CardKind::BasicEnergy { energy_type }
    }

    /// 上の架空のカードをすべて知っている定義。
    pub(crate) fn sample() -> Arc<dyn CardCatalog> {
        Arc::new(Listed {
            kinds: BTreeMap::from([
                (BASIC, pokemon(Stage::Basic, 1)),
                (OTHER_BASIC, pokemon(Stage::Basic, 0)),
                (STAGE1, pokemon(Stage::Stage1, 2)),
                (ENERGY, energy(EnergyType::Fire)),
                (OTHER_ENERGY, energy(EnergyType::Water)),
                (STAGE2, pokemon(Stage::Stage2, 3)),
            ]),
            evolves_from: BTreeMap::from([(STAGE1, BASIC), (STAGE2, STAGE1)]),
        })
    }

    /// どの ID もたねポケモンとして知っている定義。ルールに関係しない仕組みのテストに使う。
    struct AllBasic;

    impl CardCatalog for AllBasic {
        fn evolutions(&self, _base: CardId) -> Option<Evolutions> {
            None
        }

        fn kind(&self, _id: CardId) -> Option<CardKind> {
            Some(pokemon(Stage::Basic, 1))
        }

        fn name_id(&self, id: CardId) -> Option<NameId> {
            Some(NameId(id.0))
        }

        fn def_id(&self, id: CardId) -> Option<DefId> {
            Some(DefId(id.0))
        }

        fn pokemon(&self, _id: CardId) -> Option<PokemonStats<'_>> {
            None
        }

        fn can_evolve_from(&self, _evolution: CardId, _base: CardId) -> bool {
            false
        }
    }

    /// どの ID もたねポケモンとして知っている定義。
    pub(crate) fn all_basic() -> Arc<dyn CardCatalog> {
        Arc::new(AllBasic)
    }

    /// [`all_basic`] の定義で、JSON の値から状態を復元する。
    pub(crate) fn restore(value: serde_json::Value) -> Result<GameState, serde_json::Error> {
        GameState::restore(value, all_basic())
    }

    /// [`all_basic`] の定義で、JSON の文字列から状態を復元する。
    pub(crate) fn restore_json(json: &str) -> Result<GameState, serde_json::Error> {
        GameState::restore(&mut serde_json::Deserializer::from_str(json), all_basic())
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::effect::Effect;
    use crate::testing::{TestCatalog, TestPokemon};

    #[test]
    fn only_basic_pokemon_is_basic() {
        let catalog = Catalog::new(sample());
        assert!(catalog.is_basic_pokemon(BASIC));
        assert!(!catalog.is_basic_pokemon(STAGE1));
        assert!(!catalog.is_basic_pokemon(ENERGY));
        assert!(!catalog.is_basic_pokemon(CardId(999)));
    }

    #[test]
    fn retreat_cost_is_read_only_for_pokemon() {
        let catalog = Catalog::new(sample());
        let retreat_cost = |id| catalog.pokemon_kind(id).map(|(_, retreat)| retreat);
        assert_eq!(retreat_cost(STAGE1), Some(RetreatCost(2)));
        assert_eq!(retreat_cost(OTHER_BASIC), Some(RetreatCost(0)));
        assert_eq!(retreat_cost(ENERGY), None);
        assert_eq!(retreat_cost(CardId(999)), None);
        let basic_energy = |id| catalog.kind(id).is_some_and(CardKind::is_basic_energy);
        assert!(basic_energy(ENERGY));
        assert!(!basic_energy(BASIC));
        assert!(!basic_energy(CardId(999)));
    }

    #[test]
    fn facts_of_cards_in_the_game_match_their_definitions() {
        let usage = || UseEffect::new(Effect::Seq(Vec::new()));
        let tails = Passive::new(
            Recipients::Players(Whose::Opponent),
            ContinuousEffect::CoinsAreTails,
        );
        let mon = || TestPokemon::basic(EnergyType::Fire, 100);
        let with_ability = mon().activated_ability("特性", AbilityLimit::OncePerTurn, usage());
        // 定義の種類ごとに 1 枚。最後の 1 枚は、定義が無い。
        let cards = TestCatalog::new()
            .add_pokemon(CardId(1), mon())
            .add_pokemon(CardId(2), with_ability)
            .add_energy(CardId(3), EnergyType::Fire)
            .add_special_energy(CardId(4), Provides::AllTypes, 1)
            .add_item(CardId(5), usage())
            .add_tool(CardId(6), [tails.clone()])
            .add_tool_trigger(CardId(7), TriggerWhen::Checkup, Effect::Seq(Vec::new()))
            .add_stadium(CardId(8), [tails])
            .add_union(&[CardId(9), CardId(10)], &mon())
            .build();
        let all: Vec<CardId> = (1..=11).map(CardId).collect();
        let plain = Catalog::new(Arc::clone(&cards));
        let mut known = Catalog::new(cards);
        for &id in &all {
            known.add_card(id);
        }
        let (mut some, mut none) = ([false; 7], [false; 7]);
        for &id in &all {
            assert!(plain.facts(id).is_none() && known.facts(id).is_some());
            assert_eq!(known.kind(id), plain.kind(id));
            assert_eq!(known.name_id(id), plain.name_id(id));
            assert_eq!(known.def_id(id), plain.def_id(id));
            assert_eq!(known.tags(id), plain.tags(id));
            assert_eq!(known.reads_counts(id), plain.reads_counts(id));
            assert_eq!(known.is_fossil(id), plain.is_fossil(id));
            let has = |catalog: &Catalog| {
                [
                    catalog.pokemon(id).is_some(),
                    !catalog.abilities(id).is_empty(),
                    !catalog.trainer_passives(id).is_empty(),
                    !catalog.trainer_triggers(id).is_empty(),
                    catalog.trainer_effect(id).is_some(),
                    catalog.special_energy(id).is_some(),
                    !catalog.union_parts(id).is_empty(),
                ]
            };
            assert_eq!(has(&known), has(&plain), "{id:?}");
            for (i, has) in has(&plain).into_iter().enumerate() {
                some[i] |= has;
                none[i] |= !has;
            }
        }
        // どの定義にも、あるカードと無いカードがある。
        assert_eq!((some, none), ([true; 7], [true; 7]));
        assert!(known.is_current(all.iter().copied()));
        assert!(!plain.is_current(all));
    }

    #[test]
    fn facts_that_differ_from_the_definitions_are_not_current() {
        let mut catalog = Catalog::new(sample());
        catalog.add_card(BASIC);
        assert!(catalog.is_current([BASIC]));
        catalog.0 = TestCatalog::new()
            .add_energy(BASIC, EnergyType::Fire)
            .build();
        assert!(!catalog.is_current([BASIC]));
    }

    #[test]
    fn cards_beyond_the_table_are_read_from_their_definitions() {
        let ids: Vec<CardId> = (0..300).map(|i| CardId(i * 256 + 1)).collect();
        let cards = ids.iter().fold(TestCatalog::new(), |cards, &id| {
            cards.add_energy(id, EnergyType::Fire)
        });
        let mut catalog = Catalog::new(cards.build());
        for &id in &ids {
            catalog.add_card(id);
        }
        assert!(ids.iter().any(|&id| catalog.facts(id).is_none()));
        for &id in &ids {
            assert!(catalog.kind(id).is_some_and(CardKind::is_basic_energy));
        }
        assert_eq!(catalog.kind(CardId(2)), None);
        assert!(catalog.is_current(ids));
    }
}
