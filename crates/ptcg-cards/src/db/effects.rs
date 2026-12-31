//! カードの効果文に、効果の登録を当てる（docs/design-cards.md 4〜5 章）。
//!
//! 読み込みのときに 1 回だけ行い、ワザの定義、特性、トレーナーズの定義をカードごとに作っておく。
//! 登録が無い効果文は「未対応」として覚え、デッキの検証で受け付けない。

use std::collections::BTreeMap;
use std::fmt;

use ptcg_engine::{
    Ability, AbilityIndex, AbilityLimit, AttachedForm, Attack, AttackDef, AttackIndex, CardId,
    CardTags, EffectSlot, Passive, RareTraits, SpecialEnergyDef, TrainerKind, Trigger,
    TriggerPokemon, TriggerWhen, UseCost, UseEffect, UseFrom, Whose,
};

use super::CardDbError;
use crate::data::{CardData, Trainer};
use crate::registry::{
    Ambiguous, AttackTextError, ParamError, Params, Registry, Space, TrainerText, normalize,
};

/// 1 枚のカードの、登録から作った定義。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CardEffects {
    /// ルールが使う形のワザ。
    pub(crate) attacks: Vec<Attack>,
    /// ワザの定義。効果文の無いワザと、未対応のワザは `None` で、ダメージの表記から作る。
    pub(crate) attack_defs: Vec<Option<AttackDef>>,
    /// 特性。未対応の特性は名前だけを持ち、何もしない。
    pub(crate) abilities: Vec<Ability>,
    /// 古代能力の効果。未対応なら空。
    pub(crate) ancient_trait: Vec<Passive>,
    /// トレーナーズの定義。
    pub(crate) trainer: Option<TrainerText>,
    /// 特殊エネルギーの定義。未対応なら `None` で、デッキに入れられない。
    pub(crate) energy: Option<SpecialEnergyDef>,
    /// 未対応の効果。
    pub(crate) missing: Vec<EffectSlot>,
    /// 効果文ごとに当てた登録。ワザ、特性、古代能力、トレーナーズの順。
    pub(crate) sources: Vec<(EffectSlot, EffectSource)>,
    /// 場にあるかぎり働く効果に、[`Passive::reads_counts`] のものがあるか。
    pub(crate) reads_counts: bool,
    /// 対戦に無ければ処理を省ける性質。
    pub(crate) rare_traits: RareTraits,
}

impl CardEffects {
    /// 対戦の中で繰り返し聞かれる性質を求めておく。`tags` はカードのタグ。
    fn with_traits(self, tags: CardTags) -> Self {
        let abilities = || {
            let abilities = self.abilities.iter();
            abilities.flat_map(|ability| &ability.passives)
        };
        let others = || {
            let energy = self.energy.iter().flat_map(|def| &def.passives);
            let printed = self.trainer_passives().iter().chain(&self.ancient_trait);
            printed.chain(energy)
        };
        let reads_counts = abilities().chain(others()).any(Passive::reads_counts);
        let attacks = self.attack_defs.iter().flatten();
        let rare_traits = RareTraits::of(attacks, abilities(), others())
            .with_uses(&self.abilities, |from| {
                self.trainer_effect_from(from).is_some()
            })
            .with_tags(tags)
            .with_energy(self.energy.as_ref())
            .with_first_turn(self.takes_first_turn());
        Self {
            reads_counts,
            rare_traits,
            ..self
        }
    }

    pub(crate) fn trainer_effect(&self) -> Option<&UseEffect> {
        match self.trainer.as_ref()? {
            TrainerText::Use(usage)
            | TrainerText::StadiumUse(usage)
            | TrainerText::StadiumUseWithPassives(usage, _)
            | TrainerText::UseWithPassives(usage, _)
            | TrainerText::UseAndFromDiscard { played: usage, .. } => Some(usage),
            TrainerText::Passives(_)
            | TrainerText::WhenDrawn(_)
            | TrainerText::WhenTakenAsPrize(_)
            | TrainerText::TakesFirstTurn
            | TrainerText::ReplacingStadium { .. }
            | TrainerText::SidedStadium(_)
            | TrainerText::Triggers(_)
            | TrainerText::PassivesAndTriggers(..)
            | TrainerText::Fossil(_)
            | TrainerText::Machine { .. } => None,
        }
    }

    /// トラッシュにあるか、番のはじめに引いたか、サイドからとったときに使う定義。
    pub(crate) fn trainer_effect_from(&self, from: UseFrom) -> Option<&UseEffect> {
        match (self.trainer.as_ref()?, from) {
            (TrainerText::UseAndFromDiscard { in_discard, .. }, UseFrom::Discard) => {
                Some(in_discard)
            }
            (TrainerText::WhenDrawn(usage), UseFrom::Drawn)
            | (TrainerText::WhenTakenAsPrize(usage), UseFrom::Prize) => Some(usage),
            (
                TrainerText::Use(_)
                | TrainerText::StadiumUse(_)
                | TrainerText::StadiumUseWithPassives(..)
                | TrainerText::UseWithPassives(..)
                | TrainerText::UseAndFromDiscard { .. }
                | TrainerText::WhenDrawn(_)
                | TrainerText::WhenTakenAsPrize(_)
                | TrainerText::TakesFirstTurn
                | TrainerText::Passives(_)
                | TrainerText::ReplacingStadium { .. }
                | TrainerText::SidedStadium(_)
                | TrainerText::Triggers(_)
                | TrainerText::PassivesAndTriggers(..)
                | TrainerText::Fossil(_)
                | TrainerText::Machine { .. },
                UseFrom::Discard | UseFrom::Drawn | UseFrom::Prize,
            ) => None,
        }
    }

    /// 先攻と後攻を決めるときに使うカードか。
    pub(crate) fn takes_first_turn(&self) -> bool {
        self.trainer == Some(TrainerText::TakesFirstTurn)
    }

    pub(crate) fn trainer_passives(&self) -> &[Passive] {
        match &self.trainer {
            Some(
                TrainerText::Passives(passives)
                | TrainerText::PassivesAndTriggers(passives, _)
                | TrainerText::ReplacingStadium { passives, .. }
                | TrainerText::SidedStadium(passives)
                | TrainerText::UseWithPassives(_, passives)
                | TrainerText::StadiumUseWithPassives(_, passives)
                | TrainerText::Fossil(passives)
                | TrainerText::Machine { passives, .. },
            ) => passives,
            Some(
                TrainerText::Use(_)
                | TrainerText::StadiumUse(_)
                | TrainerText::UseAndFromDiscard { .. }
                | TrainerText::WhenDrawn(_)
                | TrainerText::WhenTakenAsPrize(_)
                | TrainerText::TakesFirstTurn
                | TrainerText::Triggers(_),
            )
            | None => &[],
        }
    }

    pub(crate) fn trainer_triggers(&self) -> &[Trigger] {
        match &self.trainer {
            Some(
                TrainerText::Triggers(triggers) | TrainerText::PassivesAndTriggers(_, triggers),
            ) => triggers,
            Some(
                TrainerText::Use(_)
                | TrainerText::UseWithPassives(..)
                | TrainerText::UseAndFromDiscard { .. }
                | TrainerText::WhenDrawn(_)
                | TrainerText::WhenTakenAsPrize(_)
                | TrainerText::TakesFirstTurn
                | TrainerText::StadiumUse(_)
                | TrainerText::StadiumUseWithPassives(..)
                | TrainerText::Passives(_)
                | TrainerText::ReplacingStadium { .. }
                | TrainerText::SidedStadium(_)
                | TrainerText::Fossil(_)
                | TrainerText::Machine { .. },
            )
            | None => &[],
        }
    }

    /// 場に出すときにトラッシュする、決まった名前のスタジアム。
    pub(crate) fn stadium_replaces(&self) -> Option<CardId> {
        if let Some(TrainerText::ReplacingStadium { replaces, .. }) = &self.trainer {
            Some(*replaces)
        } else {
            None
        }
    }

    /// 上下の向きを選んで場に出すスタジアムか。
    pub(crate) fn stadium_has_sides(&self) -> bool {
        matches!(self.trainer, Some(TrainerText::SidedStadium(_)))
    }

    pub(crate) fn discarded_at_end_of_turn(&self) -> bool {
        matches!(
            self.trainer,
            Some(TrainerText::Machine {
                discarded_at_end_of_turn: true,
                ..
            })
        )
    }
}

/// 効果文に当てた登録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectSource {
    /// 効果文の無いワザ。ダメージの表記どおりに動く。
    NoText,
    /// 自動で組み立てた登録（docs/design-cards.md 10 章）。
    Generated {
        /// 登録の鍵。
        key: &'static str,
        /// 型の変数に当てはまった値。文に現れた順。型でなければ空。
        values: Vec<String>,
    },
    /// 登録が無い（未対応）。効果文の無い「×」のワザも含む。
    Missing,
}

impl EffectSource {
    fn found(key: &'static str, params: &Params) -> Self {
        EffectSource::Generated {
            key,
            values: params.to_texts(),
        }
    }
}

impl CardData {
    /// カードの中の位置の効果文。位置が無ければ `None`。
    #[must_use]
    pub fn effect_text(&self, slot: EffectSlot) -> Option<&str> {
        match slot {
            EffectSlot::Attack(i) => Some(&self.attacks().get(usize::from(i.0))?.text),
            EffectSlot::Ability(i) => Some(&self.abilities().get(usize::from(i.0))?.text),
            EffectSlot::AncientTrait => Some(&self.ancient_trait()?.text),
            EffectSlot::Trainer => match self {
                CardData::Trainer(t) => Some(&t.text),
                CardData::Pokemon(_) | CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => {
                    None
                }
            },
            EffectSlot::SpecialEnergy => match self {
                CardData::SpecialEnergy(e) => Some(&e.text),
                CardData::Pokemon(_) | CardData::BasicEnergy(_) | CardData::Trainer(_) => None,
            },
        }
    }
}

/// 登録から定義を作れなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectError {
    /// 複数の型に当てはまった。値は型の鍵。
    Ambiguous(Vec<&'static str>),
    /// 登録が型に無い値を引いた。
    Param(ParamError),
    /// ワザの部品が、ダメージの表記と合わない。
    Attack(AttackTextError),
    /// トレーナーズの種類と、登録の定義の形（使う効果か、場にあるかぎり働く効果か）が合わない。
    TrainerKind(TrainerKind),
    /// 手札にあるときに使う特性（[`Ability::activated_in_hand`]）が、そのカードが手札を離れるものでも、名前で
    /// 1 回に限られるものでもない。
    HandAbilityCost,
    /// サイドからとったときに使う効果に、コストがある。
    PrizeCost,
    /// 古代能力の登録に、場にあるかぎり働く効果でないものがある。
    NotPassive,
}

impl fmt::Display for EffectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EffectError::Ambiguous(keys) => write!(f, "複数の型に当てはまる {keys:?}"),
            EffectError::Param(e) => e.fmt(f),
            EffectError::Attack(e) => e.fmt(f),
            EffectError::TrainerKind(kind) => {
                write!(f, "{kind:?} に合わない形の定義を登録している")
            }
            EffectError::PrizeCost => {
                write!(f, "サイドからとったときに使う効果に、コストがある")
            }
            EffectError::NotPassive => {
                write!(f, "古代能力に、場にあるかぎり働く効果でないものがある")
            }
            EffectError::HandAbilityCost => {
                write!(
                    f,
                    "手札にあるときに使う特性で、使ったカードが手札を離れない"
                )
            }
        }
    }
}

impl From<Ambiguous> for EffectError {
    fn from(Ambiguous(keys): Ambiguous) -> Self {
        EffectError::Ambiguous(keys)
    }
}

impl From<ParamError> for EffectError {
    fn from(e: ParamError) -> Self {
        EffectError::Param(e)
    }
}

impl From<AttackTextError> for EffectError {
    fn from(e: AttackTextError) -> Self {
        EffectError::Attack(e)
    }
}

/// `cards`（ID の昇順）の効果文に `registry` の登録を当てる。`cards` と同じ並び。
pub(crate) fn resolve(
    cards: &[CardData],
    registry: &Registry,
) -> Result<Vec<CardEffects>, CardDbError> {
    let names = Names::new(cards);
    // `Result` に集めると、必要な数が分からず、伸ばすたびに写す。
    let mut resolved = Vec::with_capacity(cards.len());
    for card in cards {
        let effects = match card {
            CardData::Pokemon(_) => attacks_and_abilities(card, registry, &names)?,
            CardData::BasicEnergy(_) => CardEffects::default(),
            CardData::SpecialEnergy(e) => special_energy(e, registry, &names)?,
            CardData::Trainer(t) => trainer(card, t, registry, &names)?,
        };
        resolved.push(effects.with_traits(card.tags()));
    }
    Ok(resolved)
}

/// 正規化した名前ごとの、その名前を持つ ID の最も小さいカード。空白だけが違う別の名前があれば、
/// 名前の ID が決まらないので `None`。
struct Names<'a>(BTreeMap<String, Option<(CardId, &'a str)>>);

impl<'a> Names<'a> {
    /// `cards` は ID の昇順。
    fn new(cards: &'a [CardData]) -> Self {
        let mut names: BTreeMap<String, Option<(CardId, &str)>> = BTreeMap::new();
        for card in cards {
            let name = card.name();
            names
                .entry(normalize(name))
                .and_modify(|first| {
                    if first.is_some_and(|(_, seen)| seen != name) {
                        *first = None;
                    }
                })
                .or_insert(Some((card.id(), name)));
        }
        Self(names)
    }

    /// 効果文 `text` に当てはまる `space` の登録から、定義を作る。型の値には、名前の指すカードと、
    /// 効果文を持つカードのワザの名前 `attacks` を添える。
    fn build<'b, T: 'static>(
        &self,
        space: &Space<T>,
        text: &str,
        attacks: impl IntoIterator<Item = &'b str>,
    ) -> Result<Option<(T, EffectSource)>, EffectError> {
        let Some((entry, mut params)) = space.resolve(&normalize(text))? else {
            return Ok(None);
        };
        params.locate(
            |name| self.0.get(name).copied().flatten().map(|(id, _)| id),
            attacks,
        );
        let source = EffectSource::found(entry.key, &params);
        Ok(Some(((entry.build)(&params)?, source)))
    }
}

/// カードに書かれているワザと特性の定義。
fn attacks_and_abilities(
    card: &CardData,
    registry: &Registry,
    names: &Names,
) -> Result<CardEffects, CardDbError> {
    let id = card.id();
    let mut effects = CardEffects {
        attacks: card
            .attacks()
            .iter()
            .map(crate::data::PokemonAttack::to_attack)
            .collect(),
        attack_defs: Vec::with_capacity(card.attacks().len()),
        abilities: Vec::with_capacity(card.abilities().len()),
        sources: Vec::with_capacity(card.attacks().len() + card.abilities().len()),
        ..CardEffects::default()
    };
    for (i, attack) in card.attacks().iter().enumerate() {
        let index = AttackIndex(u8::try_from(i).map_err(|_| CardDbError::TooManyEffects(id))?);
        let slot = EffectSlot::Attack(index);
        let fail = |error| CardDbError::Effect { id, slot, error };
        let (text, mut source) = if attack.text.trim().is_empty() {
            (None, EffectSource::NoText)
        } else if let Some((text, source)) = names
            .build(&registry.attacks, &attack.text, attack_names(card))
            .map_err(fail)?
        {
            (Some(text), source)
        } else {
            effects.missing.push(slot);
            (None, EffectSource::Missing)
        };
        let def = match text {
            Some(text) => Some(text.into_def(attack.damage).map_err(|e| fail(e.into()))?),
            None => None,
        };
        // 効果文の無い「×」のワザは素点が決まらない
        if def.is_none()
            && AttackDef::printed(attack.damage).is_none()
            && !effects.missing.contains(&slot)
        {
            effects.missing.push(slot);
            source = EffectSource::Missing;
        }
        effects.attack_defs.push(def);
        effects.sources.push((slot, source));
    }
    for (i, ability) in card.abilities().iter().enumerate() {
        let index = AbilityIndex(u8::try_from(i).map_err(|_| CardDbError::TooManyEffects(id))?);
        let slot = EffectSlot::Ability(index);
        let fail = |error| CardDbError::Effect { id, slot, error };
        let built = names
            .build(&registry.abilities, &ability.text, attack_names(card))
            .map_err(fail)?;
        let (built, source) = built.unwrap_or_else(|| {
            effects.missing.push(slot);
            (Ability::default(), EffectSource::Missing)
        });
        // トラッシュしないなら、回数を数えないと、何度でも使えてしまう。
        let in_hand = built.activated_in_hand.as_ref();
        let leaves = |usage: &UseEffect| {
            matches!(
                usage.cost,
                Some(
                    UseCost::DiscardThis
                        | UseCost::BenchThis
                        | UseCost::LoseThis
                        | UseCost::ActiveThis
                )
            ) || usage.effect.attaches_this_card()
        };
        if in_hand.is_some_and(|activated| match activated.limit {
            AbilityLimit::Unlimited => !leaves(&activated.usage),
            AbilityLimit::OncePerTurnByName => false,
            AbilityLimit::OncePerTurn | AbilityLimit::VstarPower => true,
        }) {
            return Err(fail(EffectError::HandAbilityCost));
        }
        let as_prize = built.activated_as_prize.as_ref();
        if as_prize.is_some_and(|usage| usage.cost.is_some()) {
            return Err(fail(EffectError::PrizeCost));
        }
        effects.sources.push((slot, source));
        // ついているあいだのことは、ふつうのどうぐと特殊エネルギーと同じところで答える。
        match &built.attached {
            Some(AttachedForm::Tool { passives, triggers }) => {
                let text = TrainerText::PassivesAndTriggers(passives.clone(), triggers.clone());
                effects.trainer = Some(text);
            }
            Some(AttachedForm::Energy(def)) => effects.energy = Some(def.clone()),
            None => {}
        }
        effects.abilities.push(Ability {
            name: ability.name.clone(),
            ..built
        });
    }
    if let Some(printed) = card.ancient_trait() {
        let slot = EffectSlot::AncientTrait;
        let fail = |error| CardDbError::Effect { id, slot, error };
        let built = names
            .build(&registry.abilities, &printed.text, attack_names(card))
            .map_err(fail)?;
        let source = if let Some((built, source)) = built {
            // 古代能力の文は特性と同じ登録で読むが、使うものや出来事で働くものは無い。
            let only_passives = Ability {
                passives: built.passives.clone(),
                ..Ability::default()
            };
            if built != only_passives {
                return Err(fail(EffectError::NotPassive));
            }
            effects.ancient_trait = built.passives;
            source
        } else {
            effects.missing.push(slot);
            EffectSource::Missing
        };
        effects.sources.push((slot, source));
    }
    Ok(effects)
}

fn attack_names(card: &CardData) -> impl Iterator<Item = &str> {
    card.attacks().iter().map(|attack| attack.name.as_str())
}

fn special_energy(
    e: &crate::data::SpecialEnergy,
    registry: &Registry,
    names: &Names,
) -> Result<CardEffects, CardDbError> {
    let slot = EffectSlot::SpecialEnergy;
    let built = names
        .build(&registry.energies, &e.text, [])
        .map_err(|error| CardDbError::Effect {
            id: e.id,
            slot,
            error,
        })?;
    let (energy, source) = built.map_or((None, EffectSource::Missing), |(energy, source)| {
        (Some(energy), source)
    });
    Ok(CardEffects {
        missing: energy.is_none().then_some(slot).into_iter().collect(),
        energy,
        sources: vec![(slot, source)],
        ..CardEffects::default()
    })
}

fn trainer(
    card: &CardData,
    t: &Trainer,
    registry: &Registry,
    names: &Names,
) -> Result<CardEffects, CardDbError> {
    let mut effects = attacks_and_abilities(card, registry, names)?;
    let fail = |error| CardDbError::Effect {
        id: t.id,
        slot: EffectSlot::Trainer,
        error,
    };
    let built = names.build(&registry.trainers, &t.text, []).map_err(fail)?;
    let Some((built, source)) = built else {
        effects.missing.push(EffectSlot::Trainer);
        effects
            .sources
            .push((EffectSlot::Trainer, EffectSource::Missing));
        return Ok(effects);
    };
    // 化石の文は、場に出たときの値を持つカードだけに当てる。
    let fits = matches!(built, TrainerText::Fossil(_)) == t.fossil.is_some()
        && match &built {
            TrainerText::Fossil(_)
            | TrainerText::WhenDrawn(_)
            | TrainerText::WhenTakenAsPrize(_)
            | TrainerText::TakesFirstTurn => t.trainer_kind == TrainerKind::Item,
            TrainerText::Use(_)
            | TrainerText::UseWithPassives(..)
            | TrainerText::UseAndFromDiscard { .. } => {
                matches!(t.trainer_kind, TrainerKind::Item | TrainerKind::Supporter)
            }
            TrainerText::StadiumUse(_)
            | TrainerText::StadiumUseWithPassives(..)
            | TrainerText::ReplacingStadium { .. }
            | TrainerText::SidedStadium(_) => t.trainer_kind == TrainerKind::Stadium,
            TrainerText::Passives(_) => {
                matches!(t.trainer_kind, TrainerKind::Stadium | TrainerKind::Tool)
            }
            TrainerText::PassivesAndTriggers(..) => t.trainer_kind == TrainerKind::Tool,
            // スタジアムが聞く出来事と、付いているポケモンから聞く出来事は別。
            TrainerText::Triggers(triggers) => {
                let on_field = t.trainer_kind == TrainerKind::Stadium;
                let mut triggers = triggers.iter();
                (on_field || t.trainer_kind == TrainerKind::Tool)
                    && triggers.all(|trigger| {
                        let both = TriggerPokemon::Field(Whose::Both);
                        let from_field = matches!(
                            trigger.when,
                            TriggerWhen::BasicPutOnBench { .. }
                                | TriggerWhen::BasicPlayedToBench
                                | TriggerWhen::OwnActiveBenched
                                | TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::ExceptType(
                                    Whose::Both,
                                    _
                                ))
                        ) || trigger.when == TriggerWhen::EvolvedFromHand(both)
                            || trigger.when == TriggerWhen::EnergyAttachedFromHand(both);
                        // ポケモンチェックは、どちらも聞く。
                        from_field == on_field || trigger.when == TriggerWhen::Checkup
                    })
            }
            TrainerText::Machine { .. } => {
                t.trainer_kind == TrainerKind::Tool
                    && !(t.attacks.is_empty() && t.abilities.is_empty())
            }
        };
    if !fits {
        return Err(fail(EffectError::TrainerKind(t.trainer_kind)));
    }
    if matches!(&built, TrainerText::WhenTakenAsPrize(usage) if usage.cost.is_some()) {
        return Err(fail(EffectError::PrizeCost));
    }
    effects.trainer = Some(built);
    effects.sources.push((EffectSlot::Trainer, source));
    Ok(effects)
}

#[cfg(test)]
mod tests {
    use ptcg_engine::{
        CardCatalog, CardFilter, CardKind, ContinuousEffect, DamageCondition, DamageMark,
        DamageSpec, Effect, Expr, PlayerSpec, Recipients, Target,
    };

    use super::*;
    use crate::data::{CardDataFile, FORMAT_VERSION};
    use crate::db::{CardDb, DeckError, DeckProblem};
    use crate::generated::GeneratedEntries;
    use crate::registry::{
        AttackText, Entry, Registrations, RegistryError, TemplateError, TextKind,
        activated_as_prize, activated_in_hand, also_damage, passives, stadium_use,
    };
    use crate::testing::{ability as ability_data, attack as attack_data, basic, energy, trainer};

    const NOTHING: Registrations = Registrations {
        attacks: GeneratedEntries::NONE,
        abilities: GeneratedEntries::NONE,
        trainers: GeneratedEntries::NONE,
        energies: GeneratedEntries::NONE,
    };

    const fn attacks_only(attacks: &'static [&'static [Entry<AttackText>]]) -> Registrations {
        Registrations {
            attacks: GeneratedEntries::of_test(attacks),
            ..NOTHING
        }
    }

    const fn abilities_only(abilities: &'static [&'static [Entry<Ability>]]) -> Registrations {
        Registrations {
            abilities: GeneratedEntries::of_test(abilities),
            ..NOTHING
        }
    }

    const fn trainers_only(trainers: &'static [&'static [Entry<TrainerText>]]) -> Registrations {
        Registrations {
            trainers: GeneratedEntries::of_test(trainers),
            ..NOTHING
        }
    }

    /// 最大HPを `n` だけ増やす特性。
    fn more_hp(n: i16) -> Ability {
        passives(vec![Passive::new(
            Recipients::This,
            ContinuousEffect::MaxHp(n),
        )])
    }

    const MORE_HP: Entry<Ability> = Entry {
        key: "最大HPは「＋{n}」される。",
        build: |p| Ok(more_hp(p.signed(0)?)),
    };

    fn load(cards: Vec<CardData>, registrations: Registrations) -> Result<CardDb, CardDbError> {
        let registry = Registry::new(&registrations).map_err(CardDbError::Registry)?;
        CardDb::with_registry(
            CardDataFile {
                v: FORMAT_VERSION,
                cards,
            },
            &registry,
        )
    }

    /// ID 1 から順に、効果文 `texts` のワザを 1 つずつ持つポケモン。ダメージは 30。
    fn attackers(texts: &[&str]) -> Vec<CardData> {
        (1..)
            .zip(texts)
            .map(|(id, text)| {
                let mut p = basic(id, &format!("ポケモン{id}"), 100);
                p.attacks.push(attack_data(Some((30, None)), text));
                CardData::Pokemon(p)
            })
            .collect()
    }

    /// ID 1 から順に、効果文 `texts` の特性を 1 つずつ持つポケモン。
    fn holders(texts: &[&str]) -> Vec<CardData> {
        (1..)
            .zip(texts)
            .map(|(id, text)| {
                let mut p = basic(id, &format!("ポケモン{id}"), 100);
                p.abilities.push(ability_data(text));
                CardData::Pokemon(p)
            })
            .collect()
    }

    fn self_damage(db: &CardDb, id: u32) -> Option<Vec<DamageSpec>> {
        let def = db.attack_def(CardId(id), AttackIndex(0))?;
        Some(def.damage.iter().skip(1).cloned().collect())
    }

    fn this(amount: u16) -> Vec<DamageSpec> {
        vec![DamageSpec::new(Target::This, Expr::Const(amount))]
    }

    #[test]
    fn names_in_text_are_located_by_name_and_attack() {
        const ATTACKS: &[&[Entry<AttackText>]] = &[&[Entry {
            key: "「{card_name}」と「{card_name}」。",
            build: |p| {
                p.card(0)?;
                Ok(Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Const(u16::from(p.attack(1)?.0)),
                }
                .into())
            },
        }]];
        let text = "「ポケモン2」と「ワザ」。";
        let mut cards = attackers(&[text, ""]);
        let db = load(cards.clone(), attacks_only(ATTACKS)).unwrap();
        assert_eq!(
            db.attack_def(CardId(1), AttackIndex(0)).unwrap().effects,
            Some(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(0),
            })
        );
        let fails = |cards, error| {
            assert!(matches!(
                load(cards, attacks_only(ATTACKS)),
                Err(CardDbError::Effect { error: e, .. }) if e == EffectError::Param(error)
            ));
        };
        // 空白だけが違う別の名前があると、名前が決まらない。
        let mut spaced = basic(3, "ポケモン 2", 100);
        spaced.attacks.push(attack_data(None, ""));
        cards.push(CardData::Pokemon(spaced));
        fails(cards, ParamError::UnknownName("ポケモン2".to_owned()));
        // そのポケモンに無いワザの名前。
        fails(
            attackers(&["「ポケモン1」と「べつのワザ」。"]),
            ParamError::UnknownAttack("べつのワザ".to_owned()),
        );
    }

    const SELF_DAMAGE: Entry<AttackText> = Entry {
        key: "このポケモンにも10ダメージ。",
        build: |_| Ok(also_damage(Target::This, 10)),
    };

    #[test]
    fn attack_registrations_are_generated() {
        const NAMED: Entry<AttackText> = Entry {
            key: "「{card_name}」にも20ダメージ。",
            build: |_| Ok(also_damage(Target::This, 20)),
        };
        let texts = ["このポケモンにも 10ダメージ。", "「A」にも20ダメージ。"];
        let db = load(attackers(&texts), attacks_only(&[&[SELF_DAMAGE], &[NAMED]])).unwrap();
        assert_eq!(self_damage(&db, 1), Some(this(10)));
        assert_eq!(self_damage(&db, 2), Some(this(20)));
        let source = |id| &db.effect_sources(CardId(id)).unwrap()[0].1;
        assert_eq!(
            source(2),
            &EffectSource::Generated {
                key: "「{card_name}」にも20ダメージ。",
                values: vec!["A".to_owned()],
            }
        );
    }

    /// 完全一致と型の両方か、2 つの型が当てはまる文は、どちらかを選ばずにエラーにする。
    #[test]
    fn a_text_is_defined_once() {
        const TEMPLATE: Entry<AttackText> = Entry {
            key: "このポケモンにも{n}ダメージ。",
            build: |p| Ok(also_damage(Target::This, p.n(0)?)),
        };
        let error = Registry::new(&attacks_only(&[&[SELF_DAMAGE], &[TEMPLATE]])).unwrap_err();
        assert_eq!(
            error,
            RegistryError::DefinedTwice {
                kind: TextKind::Attack,
                key: SELF_DAMAGE.key,
                template: TEMPLATE.key,
            }
        );
        let message = error.to_string();
        assert!(
            message.contains(SELF_DAMAGE.key) && message.contains(TEMPLATE.key),
            "{message}"
        );

        const fn ability(key: &'static str) -> Entry<Ability> {
            Entry {
                key,
                build: |_| Ok(more_hp(10)),
            }
        }
        const NAMED: Entry<Ability> = ability("「{card_name}」を選ぶ。");
        const EXACT: Entry<Ability> = ability("「ポケモン」を選ぶ。");
        const OTHER: Entry<Ability> = ability("「{card_name}」を選ぶ 。");
        const WIDER: Entry<Ability> = ability("「な{card_name}」を選ぶ。");
        let twice = |registrations: Registrations| {
            matches!(
                Registry::new(&registrations),
                Err(RegistryError::DefinedTwice { .. } | RegistryError::DuplicateKey { .. })
            )
        };
        assert!(twice(abilities_only(&[&[NAMED, EXACT]])));
        assert!(twice(abilities_only(&[&[EXACT], &[NAMED]])));
        assert!(twice(abilities_only(&[&[NAMED, OTHER]])));
        assert!(!twice(abilities_only(&[&[NAMED]])));
        // 「{card_name}」は「」の中の全体なので、一部だけの型は書けない
        assert!(Registry::new(&abilities_only(&[&[WIDER]])).is_err());

        const fn item(key: &'static str) -> Entry<TrainerText> {
            Entry {
                key,
                build: |_| Ok(TrainerText::Passives(Vec::new())),
            }
        }
        const ITEM: Entry<TrainerText> = item("「ポケモン」を引く。");
        const NAMED_ITEM: Entry<TrainerText> = item("「{card_name}」を引く。");
        assert!(twice(trainers_only(&[&[ITEM, NAMED_ITEM]])));
        // 別のファイルどうしでも、同じ効果文は 1 回だけ
        assert!(twice(trainers_only(&[&[ITEM], &[ITEM]])));
    }

    #[test]
    fn same_text_is_registered_once_per_kind() {
        const ABILITY: Entry<Ability> = Entry {
            key: "自分の山札を1枚引く。",
            build: |_| Ok(more_hp(10)),
        };
        const SPACED: Entry<Ability> = Entry {
            key: "自分の山札を1枚 引く。",
            build: |_| Ok(more_hp(20)),
        };
        assert_eq!(
            Registry::new(&abilities_only(&[&[ABILITY, SPACED]])).unwrap_err(),
            RegistryError::DuplicateKey {
                kind: TextKind::Ability,
                key: SPACED.key,
            }
        );
        assert!(matches!(
            Registry::new(&abilities_only(&[&[MORE_HP, MORE_HP]])),
            Err(RegistryError::DuplicateKey { .. })
        ));
        // ワザと特性は鍵の空間が別
        const ATTACK: Entry<AttackText> = Entry {
            key: "自分の山札を1枚引く。",
            build: |_| Ok(AttackText::default()),
        };
        assert!(
            Registry::new(&Registrations {
                attacks: GeneratedEntries::of_test(&[&[ATTACK]]),
                ..abilities_only(&[&[ABILITY]])
            })
            .is_ok()
        );
    }

    #[test]
    fn malformed_template_and_empty_key_are_errors() {
        const BAD: Entry<Ability> = Entry {
            key: "{number}ダメージ。",
            build: |_| Ok(more_hp(10)),
        };
        assert_eq!(
            Registry::new(&abilities_only(&[&[BAD]])).unwrap_err(),
            RegistryError::InvalidTemplate {
                kind: TextKind::Ability,
                key: "{number}ダメージ。",
                error: TemplateError::UnknownPlaceholder("number".to_owned()),
            }
        );
        const EMPTY: Entry<Ability> = Entry {
            key: " \n",
            build: |_| Ok(more_hp(10)),
        };
        assert_eq!(
            Registry::new(&abilities_only(&[&[EMPTY]])).unwrap_err(),
            RegistryError::EmptyKey(TextKind::Ability)
        );
    }

    #[test]
    fn text_matching_two_templates_is_error() {
        const MORE: Entry<Ability> = Entry {
            key: "最大HPは「＋1{n}」される。",
            build: |p| Ok(more_hp(p.signed(0)?)),
        };
        let texts = ["最大HPは「＋10」される。"];
        let error = load(holders(&texts), abilities_only(&[&[MORE_HP, MORE]])).unwrap_err();
        let CardDbError::Effect { id, slot, error } = error else {
            panic!("{error:?}");
        };
        assert_eq!(
            (id, slot),
            (CardId(1), EffectSlot::Ability(AbilityIndex(0)))
        );
        assert_eq!(
            error,
            EffectError::Ambiguous(vec![
                "最大HPは「＋{n}」される。",
                "最大HPは「＋1{n}」される。"
            ])
        );
    }

    #[test]
    fn registration_must_use_only_its_placeholders() {
        const ATTACKS: &[&[Entry<AttackText>]] = &[&[Entry {
            key: "このポケモンにも{n}ダメージ。",
            build: |p| Ok(also_damage(Target::This, p.n(1)?)),
        }]];
        let error = load(
            attackers(&["このポケモンにも10ダメージ。"]),
            attacks_only(ATTACKS),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                CardDbError::Effect {
                    error: EffectError::Param(ParamError::Missing { index: 1, .. }),
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn damage_parts_must_agree_with_the_printed_mark() {
        const ATTACKS: &[&[Entry<AttackText>]] = &[&[Entry {
            key: "20ダメージ追加。",
            build: |_| Ok(crate::registry::bonus_damage(Expr::Const(20))),
        }]];
        let mut p = basic(1, "ポケモン", 100);
        p.attacks.push(attack_data(
            Some((30, Some(DamageMark::Times))),
            "20ダメージ追加。",
        ));
        let error = load(vec![CardData::Pokemon(p)], attacks_only(ATTACKS)).unwrap_err();
        assert!(
            matches!(
                error,
                CardDbError::Effect {
                    error: EffectError::Attack(AttackTextError::MarkMismatch(..)),
                    ..
                }
            ),
            "{error:?}"
        );
    }

    /// 手札にあるときに使う特性は、使ったカードをトラッシュする形だけを受け付ける。
    #[test]
    fn abilities_used_in_the_hand_must_discard_the_card() {
        fn usage() -> UseEffect {
            UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(1),
            })
        }
        const ABILITIES: &[&[Entry<Ability>]] = &[&[
            Entry {
                key: "トラッシュする。",
                build: |_| Ok(activated_in_hand(usage().cost(UseCost::DiscardThis))),
            },
            Entry {
                key: "コストが無い。",
                build: |_| Ok(activated_in_hand(usage())),
            },
            Entry {
                key: "ほかのコスト。",
                build: |_| {
                    Ok(activated_in_hand(usage().cost(UseCost::DiscardFromHand {
                        filter: CardFilter::Any,
                        count: 1,
                    })))
                },
            },
        ]];
        let load = |text| load(holders(&[text]), abilities_only(ABILITIES));
        assert!(load("トラッシュする。").is_ok());
        for text in ["コストが無い。", "ほかのコスト。"] {
            let error = load(text).unwrap_err();
            assert!(
                matches!(
                    error,
                    CardDbError::Effect {
                        error: EffectError::HandAbilityCost,
                        ..
                    }
                ),
                "{error:?}"
            );
        }
    }

    /// サイドからとったときに使う効果は、コストを払う段が無いので、コストがあれば受け付けない。
    #[test]
    fn effects_used_as_a_prize_cannot_have_a_cost() {
        fn usage() -> UseEffect {
            let draw = Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(1),
            };
            UseEffect::new(draw).cost(UseCost::LoseFromHand { count: 1 })
        }
        const ABILITIES: &[&[Entry<Ability>]] = &[&[Entry {
            key: "コスト。",
            build: |_| Ok(activated_as_prize(usage())),
        }]];
        const TRAINERS: &[&[Entry<TrainerText>]] = &[&[Entry {
            key: "コスト。",
            build: |_| Ok(TrainerText::WhenTakenAsPrize(Box::new(usage()))),
        }]];
        let item = trainer(1, TrainerKind::Item, "コスト。");
        for loaded in [
            load(holders(&["コスト。"]), abilities_only(ABILITIES)),
            load(vec![item], trainers_only(TRAINERS)),
        ] {
            let error = loaded.unwrap_err();
            assert!(
                matches!(
                    error,
                    CardDbError::Effect {
                        error: EffectError::PrizeCost,
                        ..
                    }
                ),
                "{error:?}"
            );
        }
    }

    #[test]
    fn effect_sources_tell_which_registration_matched() {
        let mut cards = holders(&["最大HPは「＋10」される。"]);
        if let Some(CardData::Pokemon(p)) = cards.first_mut() {
            p.abilities.push(ability_data("未登録の特性"));
            p.attacks.push(attack_data(
                Some((30, None)),
                "このポケモンにも10ダメージ。",
            ));
            p.attacks
                .push(attack_data(Some((30, None)), "未登録のワザ"));
            p.attacks.push(attack_data(Some((30, None)), ""));
            p.attacks
                .push(attack_data(Some((30, Some(DamageMark::Times))), ""));
        }
        let db = load(
            cards,
            Registrations {
                attacks: GeneratedEntries::of_test(&[&[SELF_DAMAGE]]),
                ..abilities_only(&[&[MORE_HP]])
            },
        )
        .unwrap();
        let attack = |i| EffectSlot::Attack(AttackIndex(i));
        let ability = |i| EffectSlot::Ability(AbilityIndex(i));
        assert_eq!(
            db.effect_sources(CardId(1)).unwrap(),
            [
                (
                    attack(0),
                    EffectSource::Generated {
                        key: "このポケモンにも10ダメージ。",
                        values: Vec::new(),
                    }
                ),
                (attack(1), EffectSource::Missing),
                (attack(2), EffectSource::NoText),
                (attack(3), EffectSource::Missing),
                (
                    ability(0),
                    EffectSource::Generated {
                        key: "最大HPは「＋{n}」される。",
                        values: vec!["10".to_owned()],
                    }
                ),
                (ability(1), EffectSource::Missing),
            ]
        );
        assert_eq!(db.effect_sources(CardId(2)), None);
    }

    #[test]
    fn abilities_and_trainers_are_given_to_the_engine() {
        const ABILITIES: &[Entry<Ability>] = &[Entry {
            key: "このポケモンが受けるワザのダメージは「-{n}」される。",
            build: |p| {
                let less = ContinuousEffect::DamageTaken {
                    amount: -p.signed(0)?,
                    when: DamageCondition::Always,
                };
                Ok(passives(vec![Passive::new(Recipients::This, less)]))
            },
        }];
        const TRAINERS: &[Entry<TrainerText>] = &[
            Entry {
                key: "自分の山札を2枚引く。",
                build: |_| {
                    Ok(TrainerText::from(Effect::Draw {
                        player: PlayerSpec::You,
                        count: Expr::Const(2),
                    }))
                },
            },
            Entry {
                key: "このカードをつけているポケモンは、にげるためのエネルギーが1個少なくなる。",
                build: |_| {
                    let less = ContinuousEffect::RetreatCost(-1);
                    Ok(vec![Passive::new(Recipients::This, less)].into())
                },
            },
        ];
        let mut p = basic(1, "ポケモン", 100);
        p.abilities.push(ability_data(
            "このポケモンが受けるワザのダメージは「-20」される。",
        ));
        let cards = vec![
            CardData::Pokemon(p),
            crate::testing::trainer(2, TrainerKind::Item, "自分の山札を2枚引く。"),
            crate::testing::trainer(
                3,
                TrainerKind::Tool,
                "このカードをつけているポケモンは、にげるためのエネルギーが1個少なくなる。",
            ),
        ];
        let db = load(
            cards,
            Registrations {
                abilities: GeneratedEntries::of_test(&[ABILITIES]),
                ..trainers_only(&[TRAINERS])
            },
        )
        .unwrap();
        let abilities = db.abilities(CardId(1));
        assert_eq!(abilities.len(), 1);
        assert_eq!(abilities[0].name, "とくせい");
        assert_eq!(
            abilities[0].passives[0].effect,
            ContinuousEffect::DamageTaken {
                amount: -20,
                when: DamageCondition::Always
            }
        );
        assert_eq!(
            db.kind(CardId(2)),
            Some(CardKind::Trainer(TrainerKind::Item))
        );
        assert!(db.trainer_effect(CardId(2)).is_some());
        assert!(db.trainer_passives(CardId(2)).is_empty());
        assert!(db.trainer_effect(CardId(3)).is_none());
        assert_eq!(db.trainer_passives(CardId(3)).len(), 1);
        assert!(db.is_supported(CardId(1)) && db.is_supported(CardId(2)));
    }

    #[test]
    fn stadium_use_must_be_registered_for_a_stadium() {
        const TRAINERS: &[Entry<TrainerText>] = &[Entry {
            key: "自分の山札を2枚引く。",
            build: |_| Ok(stadium_use(UseEffect::new(Effect::seq([])))),
        }];
        let error = load(
            vec![crate::testing::trainer(
                1,
                TrainerKind::Item,
                "自分の山札を2枚引く。",
            )],
            trainers_only(&[TRAINERS]),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                CardDbError::Effect {
                    slot: EffectSlot::Trainer,
                    error: EffectError::TrainerKind(TrainerKind::Item),
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn trainer_definition_must_fit_its_kind() {
        const TRAINERS: &[Entry<TrainerText>] = &[Entry {
            key: "自分の山札を2枚引く。",
            build: |_| Ok(Effect::seq([]).into()),
        }];
        let error = load(
            vec![crate::testing::trainer(
                1,
                TrainerKind::Stadium,
                "自分の山札を2枚引く。",
            )],
            trainers_only(&[TRAINERS]),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                CardDbError::Effect {
                    slot: EffectSlot::Trainer,
                    error: EffectError::TrainerKind(TrainerKind::Stadium),
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn cards_without_effects_are_unsupported() {
        let mut vanilla = basic(1, "効果文の無いポケモン", 100);
        vanilla.attacks.push(attack_data(Some((30, None)), ""));
        let mut unknown = basic(2, "未対応のワザ", 100);
        unknown.attacks.push(attack_data(Some((30, None)), ""));
        unknown
            .attacks
            .push(attack_data(Some((30, None)), "まだ書いていない効果文。"));
        let mut times = basic(3, "効果文の無い×", 100);
        times
            .attacks
            .push(attack_data(Some((30, Some(DamageMark::Times))), ""));
        let mut ability = basic(4, "未対応の特性", 100);
        ability
            .abilities
            .push(ability_data("まだ書いていない特性。"));
        let cards = vec![
            CardData::Pokemon(vanilla),
            CardData::Pokemon(unknown),
            CardData::Pokemon(times),
            CardData::Pokemon(ability),
            crate::testing::trainer(5, TrainerKind::Supporter, "まだ書いていないサポート。"),
            energy(6),
        ];
        let db = load(cards, NOTHING).unwrap();
        assert!(db.is_supported(CardId(1)));
        assert!(db.is_supported(CardId(6)));
        assert_eq!(
            db.missing_effects(CardId(2)),
            Some([EffectSlot::Attack(AttackIndex(1))].as_slice())
        );
        assert_eq!(
            db.missing_effects(CardId(3)),
            Some([EffectSlot::Attack(AttackIndex(0))].as_slice())
        );
        assert_eq!(
            db.missing_effects(CardId(4)),
            Some([EffectSlot::Ability(AbilityIndex(0))].as_slice())
        );
        assert_eq!(
            db.missing_effects(CardId(5)),
            Some([EffectSlot::Trainer].as_slice())
        );
        assert_eq!(db.missing_effects(CardId(99)), None);
        // 未対応のワザは、エンジンにはダメージの表記だけのワザとして見せる
        assert_eq!(db.attack_def(CardId(2), AttackIndex(1)), None);
        // 未対応の特性も、並び順を保つため名前だけを持つ
        assert_eq!(db.abilities(CardId(4)).len(), 1);

        let deck = |cards: &[(u32, usize)]| {
            let mut deck: Vec<CardId> = cards
                .iter()
                .flat_map(|&(id, n)| std::iter::repeat_n(CardId(id), n))
                .collect();
            deck.resize(60, CardId(6));
            deck
        };
        assert_eq!(db.check_deck(&deck(&[(1, 4)])), Ok(()));
        assert_eq!(
            db.check_deck(&deck(&[(5, 1), (99, 1), (1, 4), (5, 1)])),
            Err(DeckError(vec![
                DeckProblem::Unsupported {
                    id: CardId(5),
                    missing: vec![EffectSlot::Trainer],
                },
                DeckProblem::UnknownCard(CardId(99)),
            ]))
        );
    }

    #[test]
    fn builtin_registrations_load() {
        let db = crate::testing::db(attackers(&["このポケモンにも30ダメージ。"]));
        assert_eq!(self_damage(&db, 1), Some(this(30)));
    }
}
