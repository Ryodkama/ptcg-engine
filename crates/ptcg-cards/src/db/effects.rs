//! カードの効果文に、効果の登録を当てる（docs/design-cards.md 4〜5 章）。
//!
//! 読み込みのときに 1 回だけ行い、ワザの定義、特性、トレーナーズの定義をカードごとに作っておく。
//! 登録が無い効果文は「未対応」として覚え、デッキの検証で受け付けない。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ptcg_engine::{
    Ability, AbilityIndex, Attack, AttackDef, AttackIndex, CardId, Passive, TrainerKind, Trigger,
    UseEffect,
};

use super::CardDbError;
use crate::data::{CardData, Pokemon, Trainer};
use crate::registry::{
    Ambiguous, AttackTextError, Found, Origin, ParamError, Params, Registry, RegistryWarning,
    TextKind, TrainerText, normalize,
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
    /// トレーナーズの定義。
    pub(crate) trainer: Option<TrainerText>,
    /// 未対応の効果。
    pub(crate) missing: Vec<EffectSlot>,
    /// 効果文ごとに当てた登録。ワザ、特性、トレーナーズの順。
    pub(crate) sources: Vec<(EffectSlot, EffectSource)>,
}

impl CardEffects {
    pub(crate) fn trainer_effect(&self) -> Option<&UseEffect> {
        match self.trainer.as_ref()? {
            TrainerText::Use(usage) | TrainerText::StadiumUse(usage) => Some(usage),
            TrainerText::Passives(_) | TrainerText::Triggers(_) => None,
        }
    }

    pub(crate) fn trainer_passives(&self) -> &[Passive] {
        match &self.trainer {
            Some(TrainerText::Passives(passives)) => passives,
            Some(TrainerText::Use(_) | TrainerText::StadiumUse(_) | TrainerText::Triggers(_))
            | None => &[],
        }
    }

    pub(crate) fn tool_triggers(&self) -> &[Trigger] {
        match &self.trainer {
            Some(TrainerText::Triggers(triggers)) => triggers,
            Some(TrainerText::Use(_) | TrainerText::StadiumUse(_) | TrainerText::Passives(_))
            | None => &[],
        }
    }
}

/// カードの中の効果の位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectSlot {
    /// この並び順のワザ。
    Attack(AttackIndex),
    /// この並び順の特性。
    Ability(AbilityIndex),
    /// トレーナーズの効果。
    Trainer,
}

impl fmt::Display for EffectSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EffectSlot::Attack(i) => write!(f, "{} 番目のワザ", i.0),
            EffectSlot::Ability(i) => write!(f, "{} 番目の特性", i.0),
            EffectSlot::Trainer => f.write_str("トレーナーズの効果"),
        }
    }
}

/// 効果文に当てた登録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectSource {
    /// 効果文の無いワザ。ダメージの表記どおりに動く。
    NoText,
    /// 手で書いた、効果文と完全に一致する登録。値は登録の鍵。
    Exact(&'static str),
    /// 手で書いた型の登録。
    Template {
        /// 登録の鍵。
        key: &'static str,
        /// 型の変数に当てはまった値。文に現れた順。
        values: Vec<String>,
    },
    /// 自動で組み立てた登録（docs/design-cards.md 10 章）。特性とトレーナーズでは、手で書いた登録が
    /// 無いときだけ当てる。
    Generated {
        /// 登録の鍵。
        key: &'static str,
        /// 型の変数に当てはまった値。文に現れた順。型でなければ空。
        values: Vec<String>,
    },
    /// カード ID を指定した上書き。ワザには無い。
    Override,
    /// 登録が無い（未対応）。効果文の無い「×」のワザも含む。
    Missing,
}

impl EffectSource {
    fn found(origin: Origin, key: &'static str, params: &Params) -> Self {
        match origin {
            Origin::HandWritten => Self::matched(key, params),
            Origin::Generated => EffectSource::Generated {
                key,
                values: params.to_texts(),
            },
        }
    }

    fn matched(key: &'static str, params: &Params) -> Self {
        // 型の鍵は変数を 1 つ以上含み、当てはまれば値も 1 つ以上ある
        let values = params.to_texts();
        if values.is_empty() {
            EffectSource::Exact(key)
        } else {
            EffectSource::Template { key, values }
        }
    }
}

impl CardData {
    /// カードの中の位置の効果文。位置が無ければ `None`。
    #[must_use]
    pub fn effect_text(&self, slot: EffectSlot) -> Option<&str> {
        match (self, slot) {
            (CardData::Pokemon(p), EffectSlot::Attack(i)) => {
                Some(&p.attacks.get(usize::from(i.0))?.text)
            }
            (CardData::Pokemon(p), EffectSlot::Ability(i)) => {
                Some(&p.abilities.get(usize::from(i.0))?.text)
            }
            (CardData::Trainer(t), EffectSlot::Trainer) => Some(&t.text),
            (CardData::Pokemon(_), EffectSlot::Trainer)
            | (
                CardData::BasicEnergy(_),
                EffectSlot::Attack(_) | EffectSlot::Ability(_) | EffectSlot::Trainer,
            )
            | (CardData::Trainer(_), EffectSlot::Attack(_) | EffectSlot::Ability(_)) => None,
        }
    }
}

/// 登録から定義を作れなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectError {
    /// 完全一致の登録が無く、複数の型に当てはまった。値は型の鍵。
    Ambiguous(Vec<&'static str>),
    /// 登録が型に無い値を引いた。
    Param(ParamError),
    /// ワザの部品が、ダメージの表記と合わない。
    Attack(AttackTextError),
    /// トレーナーズの種類と、登録の定義の形（使う効果か、場にあるかぎり働く効果か）が合わない。
    TrainerKind(TrainerKind),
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

/// すべてのカードの定義と、使われなかった登録の警告。
pub(crate) struct Resolved {
    /// `cards` と同じ並び。
    pub(crate) effects: Vec<CardEffects>,
    pub(crate) warnings: Vec<RegistryWarning>,
}

/// `cards`（ID の昇順）の効果文に `registry` の登録を当てる。
pub(crate) fn resolve(cards: &[CardData], registry: &Registry) -> Result<Resolved, CardDbError> {
    let mut used = Used::new(cards);
    let effects = cards
        .iter()
        .map(|card| match card {
            CardData::Pokemon(p) => pokemon(p, registry, &mut used),
            CardData::BasicEnergy(_) => Ok(CardEffects::default()),
            CardData::Trainer(t) => trainer(t, registry, &mut used),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let warnings = warnings(cards, registry, &used)?;
    Ok(Resolved { effects, warnings })
}

/// 使った登録と、型の値をデータベースの中のものに直すための表。
struct Used<'a> {
    keys: BTreeSet<(TextKind, &'static str)>,
    /// 正規化した名前ごとの、その名前を持つ ID の最も小さいカード。空白だけが違う別の名前が
    /// あれば、名前の ID が決まらないので `None`。
    names: BTreeMap<String, Option<(CardId, &'a str)>>,
}

impl<'a> Used<'a> {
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
        Self {
            keys: BTreeSet::new(),
            names,
        }
    }

    /// 引いた登録 `found` を使ったことを覚え、型の値に、名前の指すカードと、効果文を持つカードの
    /// ワザの名前 `attacks` を添える。
    fn record<'b, T>(
        &mut self,
        kind: TextKind,
        found: Result<Option<Found<T>>, Ambiguous>,
        attacks: impl IntoIterator<Item = &'b str>,
    ) -> Result<Option<Found<T>>, Ambiguous> {
        let mut found = found?;
        if let Some((_, entry, params)) = &mut found {
            self.keys.insert((kind, entry.key));
            params.locate(
                |name| self.names.get(name).copied().flatten().map(|(id, _)| id),
                attacks,
            );
        }
        Ok(found)
    }
}

fn pokemon(p: &Pokemon, registry: &Registry, used: &mut Used) -> Result<CardEffects, CardDbError> {
    let mut effects = CardEffects {
        attacks: p
            .attacks
            .iter()
            .map(crate::data::PokemonAttack::to_attack)
            .collect(),
        ..CardEffects::default()
    };
    for (i, attack) in p.attacks.iter().enumerate() {
        let index = AttackIndex(u8::try_from(i).map_err(|_| CardDbError::TooManyEffects(p.id))?);
        let slot = EffectSlot::Attack(index);
        let fail = |error| CardDbError::Effect {
            id: p.id,
            slot,
            error,
        };
        let text = normalize(&attack.text);
        let (text, mut source) = if text.is_empty() {
            (None, EffectSource::NoText)
        } else if let Some((origin, entry, params)) = used
            .record(
                TextKind::Attack,
                registry.resolve_attack(&text),
                attack_names(p),
            )
            .map_err(|e| fail(e.into()))?
        {
            (
                Some((entry.build)(&params).map_err(|e| fail(e.into()))?),
                EffectSource::found(origin, entry.key, &params),
            )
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
    for (i, ability) in p.abilities.iter().enumerate() {
        let index = AbilityIndex(u8::try_from(i).map_err(|_| CardDbError::TooManyEffects(p.id))?);
        let slot = EffectSlot::Ability(index);
        let fail = |error| CardDbError::Effect {
            id: p.id,
            slot,
            error,
        };
        let built = match registry.ability_overrides.get(&(p.id, index)) {
            Some(o) => Some((
                (o.build)().map_err(|e| fail(e.into()))?,
                EffectSource::Override,
            )),
            None => match used
                .record(
                    TextKind::Ability,
                    registry.resolve_ability(&normalize(&ability.text)),
                    attack_names(p),
                )
                .map_err(|e| fail(e.into()))?
            {
                Some((origin, entry, params)) => Some((
                    (entry.build)(&params).map_err(|e| fail(e.into()))?,
                    EffectSource::found(origin, entry.key, &params),
                )),
                None => None,
            },
        };
        let (built, source) = built.unwrap_or_else(|| {
            effects.missing.push(slot);
            (Ability::default(), EffectSource::Missing)
        });
        effects.sources.push((slot, source));
        effects.abilities.push(Ability {
            name: ability.name.clone(),
            ..built
        });
    }
    Ok(effects)
}

fn attack_names(p: &Pokemon) -> impl Iterator<Item = &str> {
    p.attacks.iter().map(|attack| attack.name.as_str())
}

fn trainer(t: &Trainer, registry: &Registry, used: &mut Used) -> Result<CardEffects, CardDbError> {
    let fail = |error| CardDbError::Effect {
        id: t.id,
        slot: EffectSlot::Trainer,
        error,
    };
    let built = match registry.trainer_overrides.get(&t.id) {
        Some(o) => Some((
            (o.build)().map_err(|e| fail(e.into()))?,
            EffectSource::Override,
        )),
        None => match used
            .record(
                TextKind::Trainer,
                registry.resolve_trainer(&normalize(&t.text)),
                [],
            )
            .map_err(|e| fail(e.into()))?
        {
            Some((origin, entry, params)) => Some((
                (entry.build)(&params).map_err(|e| fail(e.into()))?,
                EffectSource::found(origin, entry.key, &params),
            )),
            None => None,
        },
    };
    let Some((built, source)) = built else {
        return Ok(CardEffects {
            missing: vec![EffectSlot::Trainer],
            sources: vec![(EffectSlot::Trainer, EffectSource::Missing)],
            ..CardEffects::default()
        });
    };
    let fits = match (&built, t.trainer_kind) {
        (TrainerText::Use(_), TrainerKind::Item | TrainerKind::Supporter)
        | (TrainerText::StadiumUse(_), TrainerKind::Stadium)
        | (TrainerText::Passives(_), TrainerKind::Stadium | TrainerKind::Tool)
        | (TrainerText::Triggers(_), TrainerKind::Tool) => true,
        (TrainerText::Use(_), TrainerKind::Stadium | TrainerKind::Tool)
        | (
            TrainerText::StadiumUse(_),
            TrainerKind::Item | TrainerKind::Supporter | TrainerKind::Tool,
        )
        | (TrainerText::Passives(_), TrainerKind::Item | TrainerKind::Supporter)
        // 出来事を聞くのは場のポケモンなので、スタジアムには持たせない。
        | (
            TrainerText::Triggers(_),
            TrainerKind::Item | TrainerKind::Supporter | TrainerKind::Stadium,
        ) => false,
    };
    if !fits {
        return Err(fail(EffectError::TrainerKind(t.trainer_kind)));
    }
    Ok(CardEffects {
        trainer: Some(built),
        sources: vec![(EffectSlot::Trainer, source)],
        ..CardEffects::default()
    })
}

/// 使われなかった登録と、無いカードの上書きを警告にする。あるカードの無い位置の上書きはエラー。
fn warnings(
    cards: &[CardData],
    registry: &Registry,
    used: &Used,
) -> Result<Vec<RegistryWarning>, CardDbError> {
    let find = |id: CardId| {
        cards
            .binary_search_by_key(&id, CardData::id)
            .ok()
            .and_then(|i| cards.get(i))
    };
    let mut warnings: Vec<RegistryWarning> = registry
        .keys()
        .filter(|key| !used.keys.contains(key))
        .map(|(kind, key)| RegistryWarning::Unused { kind, key })
        .collect();
    for card in registry.overridden_cards() {
        let Some(data) = find(card) else {
            warnings.push(RegistryWarning::UnusedOverride(card));
            continue;
        };
        let fits = match data {
            CardData::Pokemon(p) => {
                let abilities = registry.ability_overrides.range((card, AbilityIndex(0))..);
                abilities
                    .take_while(|((c, _), _)| *c == card)
                    .all(|((_, i), _)| usize::from(i.0) < p.abilities.len())
                    && !registry.trainer_overrides.contains_key(&card)
            }
            CardData::Trainer(_) => !registry.ability_overrides.keys().any(|(c, _)| *c == card),
            CardData::BasicEnergy(_) => false,
        };
        if !fits {
            return Err(CardDbError::OverrideTarget(card));
        }
    }
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use ptcg_engine::{
        CardCatalog, CardKind, ContinuousEffect, DamageCondition, DamageMark, DamageSpec, Effect,
        Expr, PlayerSpec, Recipients, Target,
    };

    use super::*;
    use crate::data::{CardDataFile, FORMAT_VERSION};
    use crate::db::{CardDb, DeckError, DeckProblem};
    use crate::generated::GeneratedAttacks;
    use crate::registry::{
        AbilityOverride, AttackText, Entry, Registrations, RegistryError, TemplateError,
        TrainerOverride, ability, also_damage, override_ability, override_trainer, passive,
        trainer,
    };
    use crate::testing::{ability as ability_data, attack as attack_data, basic, energy};

    const NOTHING: Registrations = Registrations {
        attacks: GeneratedAttacks::NONE,
        abilities: &[],
        trainers: &[],
        generated_abilities: &[],
        generated_trainers: &[],
        ability_overrides: &[],
        trainer_overrides: &[],
    };

    const fn attacks_only(attacks: &'static [&'static [Entry<AttackText>]]) -> Registrations {
        Registrations {
            attacks: GeneratedAttacks::of_test(attacks),
            ..NOTHING
        }
    }

    /// 手で書いた特性の登録だけ。
    const fn abilities_only(abilities: &'static [Entry<Ability>]) -> Registrations {
        Registrations {
            abilities,
            ..NOTHING
        }
    }

    /// 最大HPを `n` だけ増やす特性。
    fn more_hp(n: i16) -> Ability {
        passive(Passive::new(Recipients::This, ContinuousEffect::MaxHp(n)))
    }

    const MORE_HP: Entry<Ability> =
        ability! { "最大HPは「＋{n}」される。" => |p| more_hp(p.signed(0)?) };

    fn load(cards: Vec<CardData>, registrations: Registrations) -> Result<CardDb, CardDbError> {
        let registry = Registry::new(registrations).map_err(CardDbError::Registry)?;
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

    fn passive_effect(db: &CardDb, id: u32) -> Option<ContinuousEffect> {
        let [ability] = db.abilities(CardId(id)) else {
            return None;
        };
        Some(ability.passives.first()?.effect)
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

    #[test]
    fn exact_match_wins_over_template() {
        const ABILITIES: &[Entry<Ability>] = &[
            MORE_HP,
            ability! { "最大HPは「＋10」される。" => more_hp(99) },
        ];
        let texts = ["最大HPは「＋10」される。", "最大HPは 「＋20」される。"];
        let db = load(holders(&texts), abilities_only(ABILITIES)).unwrap();
        assert_eq!(passive_effect(&db, 1), Some(ContinuousEffect::MaxHp(99)));
        assert_eq!(passive_effect(&db, 2), Some(ContinuousEffect::MaxHp(20)));
        assert!(db.warnings().is_empty());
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
        // 使われない生成した登録は、書き写し間違いではないので警告にしない
        let unused = load(attackers(&[""]), attacks_only(&[&[SELF_DAMAGE]])).unwrap();
        assert!(unused.warnings().is_empty());
    }

    /// ワザでは、完全一致を型より優先せず、定義が 2 か所にあるとする。
    #[test]
    fn an_attack_text_is_defined_once() {
        const TEMPLATE: Entry<AttackText> = Entry {
            key: "このポケモンにも{n}ダメージ。",
            build: |p| Ok(also_damage(Target::This, p.n(0)?)),
        };
        let error = Registry::new(attacks_only(&[&[SELF_DAMAGE], &[TEMPLATE]])).unwrap_err();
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
        // 別のファイルどうしでも、同じ効果文は 1 回だけ
        assert!(matches!(
            Registry::new(attacks_only(&[&[SELF_DAMAGE], &[SELF_DAMAGE]])),
            Err(RegistryError::DuplicateKey { .. })
        ));
    }

    /// 特性とトレーナーズでは、手で書いた登録を優先し、同じ鍵が両方にあればエラーにする。
    #[test]
    fn hand_written_usage_registrations_win_over_generated_ones() {
        const HP: Passive = Passive {
            recipients: Recipients::This,
            effect: ContinuousEffect::MaxHp(10),
            stacking: ptcg_engine::Stacking::Stacks,
            condition: ptcg_engine::PassiveCondition::Always,
        };
        const ABILITIES: &[Entry<Ability>] =
            &[ability! { "最大HPは「＋{n}」される。" => |p| { p.n(0)?; passive(HP) } }];
        const TRAINERS: &[Entry<TrainerText>] =
            &[trainer! { "最大HPは「＋{n}」される。" => |p| { p.n(0)?; vec![HP] } }];
        const SAME_ABILITY: &[Entry<Ability>] =
            &[ability! { "最大HPは「＋50」される。" => Ability::default() }];
        const SAME_TRAINER: &[Entry<TrainerText>] =
            &[trainer! { "最大HPは「＋50」される。" => Vec::<Passive>::new() }];
        let registrations = Registrations {
            abilities: ABILITIES,
            trainers: TRAINERS,
            generated_abilities: SAME_ABILITY,
            generated_trainers: SAME_TRAINER,
            ..NOTHING
        };
        let mut holder = basic(1, "ポケモン1", 100);
        let text = "最大HPは「＋50」される。";
        holder.abilities.push(ability_data(text));
        let tool = crate::testing::trainer(2, TrainerKind::Tool, text);
        let cards = vec![CardData::Pokemon(holder), tool];
        let source = |db: &CardDb, id| db.effect_sources(CardId(id)).unwrap()[0].1.clone();
        let db = load(cards.clone(), registrations).unwrap();
        for id in [1, 2] {
            assert!(matches!(source(&db, id), EffectSource::Template { .. }));
        }
        // 手で書いた登録が無ければ、自動で組み立てた登録を当てる
        let only_generated = Registrations {
            abilities: &[],
            trainers: &[],
            ..registrations
        };
        let db = load(cards, only_generated).unwrap();
        for id in [1, 2] {
            assert!(matches!(source(&db, id), EffectSource::Generated { .. }));
        }
        let duplicate = |kind| {
            Err(RegistryError::GeneratedDuplicate {
                kind,
                key: "最大HPは「＋50」される。",
            })
        };
        let with_ability = Registrations {
            abilities: SAME_ABILITY,
            ..registrations
        };
        let with_trainer = Registrations {
            trainers: SAME_TRAINER,
            ..registrations
        };
        let new = |r| Registry::new(r).map(|_| ());
        assert_eq!(new(with_ability), duplicate(TextKind::Ability));
        assert_eq!(new(with_trainer), duplicate(TextKind::Trainer));
    }

    #[test]
    fn same_text_is_registered_once_per_kind() {
        const ABILITIES: &[Entry<Ability>] = &[
            ability! { "自分の山札を1枚引く。" => more_hp(10) },
            ability! { "自分の山札を1枚 引く。" => more_hp(20) },
        ];
        assert_eq!(
            Registry::new(abilities_only(ABILITIES)).unwrap_err(),
            RegistryError::DuplicateKey {
                kind: TextKind::Ability,
                key: "自分の山札を1枚 引く。",
            }
        );
        assert!(matches!(
            Registry::new(abilities_only(&[MORE_HP, MORE_HP])),
            Err(RegistryError::DuplicateKey { .. })
        ));
        // ワザと特性は鍵の空間が別
        const ATTACK: Entry<AttackText> = Entry {
            key: "自分の山札を1枚引く。",
            build: |_| Ok(AttackText::default()),
        };
        assert!(
            Registry::new(Registrations {
                abilities: &ABILITIES[..1],
                ..attacks_only(&[&[ATTACK]])
            })
            .is_ok()
        );
    }

    #[test]
    fn malformed_template_and_empty_key_are_errors() {
        const BAD: &[Entry<Ability>] = &[ability! { "{number}ダメージ。" => more_hp(10) }];
        assert_eq!(
            Registry::new(abilities_only(BAD)).unwrap_err(),
            RegistryError::InvalidTemplate {
                kind: TextKind::Ability,
                key: "{number}ダメージ。",
                error: TemplateError::UnknownPlaceholder("number".to_owned()),
            }
        );
        const EMPTY: &[Entry<Ability>] = &[ability! { " \n" => more_hp(10) }];
        assert_eq!(
            Registry::new(abilities_only(EMPTY)).unwrap_err(),
            RegistryError::EmptyKey(TextKind::Ability)
        );
    }

    #[test]
    fn text_matching_two_templates_is_error() {
        const ABILITIES: &[Entry<Ability>] = &[
            MORE_HP,
            ability! { "最大HPは「＋1{n}」される。" => |p| more_hp(p.signed(0)?) },
        ];
        let texts = ["最大HPは「＋10」される。"];
        let error = load(holders(&texts), abilities_only(ABILITIES)).unwrap_err();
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
        // 完全一致の登録があれば、あいまいにならない
        const WITH_EXACT: &[Entry<Ability>] = &[
            ABILITIES[0],
            ABILITIES[1],
            ability! { "最大HPは「＋10」される。" => more_hp(10) },
        ];
        assert!(load(holders(&texts), abilities_only(WITH_EXACT)).is_ok());
    }

    #[test]
    fn unused_registrations_are_warnings() {
        const ABILITIES: &[Entry<Ability>] = &[
            MORE_HP,
            ability! { "最大HPは「＋{n}」になる。" => |p| more_hp(p.signed(0)?) },
        ];
        const OVERRIDES: &[AbilityOverride] =
            &[override_ability!(card: 99, ability: 0 => more_hp(10))];
        let db = load(
            holders(&["最大HPは「＋10」される。"]),
            Registrations {
                ability_overrides: OVERRIDES,
                ..abilities_only(ABILITIES)
            },
        )
        .unwrap();
        assert_eq!(
            db.warnings(),
            [
                RegistryWarning::Unused {
                    kind: TextKind::Ability,
                    key: "最大HPは「＋{n}」になる。",
                },
                RegistryWarning::UnusedOverride(CardId(99)),
            ]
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

    #[test]
    fn override_replaces_the_registration_for_that_card_only() {
        const OVERRIDES: &[AbilityOverride] =
            &[override_ability!(card: 2, ability: 0 => more_hp(50))];
        let mut cards = holders(&["最大HPは「＋10」される。"; 2]);
        // 2 枚を同じ名前にする。上書きしたカードは、効果文が同じでも別の定義
        for card in &mut cards {
            if let CardData::Pokemon(p) = card {
                p.name = "同じ名前".to_owned();
            }
        }
        let db = load(
            cards,
            Registrations {
                ability_overrides: OVERRIDES,
                ..abilities_only(&[MORE_HP])
            },
        )
        .unwrap();
        assert_eq!(passive_effect(&db, 1), Some(ContinuousEffect::MaxHp(10)));
        assert_eq!(passive_effect(&db, 2), Some(ContinuousEffect::MaxHp(50)));
        assert_eq!(db.name_id(CardId(1)), db.name_id(CardId(2)));
        assert_ne!(db.def_id(CardId(1)), db.def_id(CardId(2)));
    }

    #[test]
    fn effect_sources_tell_which_registration_matched() {
        const ABILITIES: &[Entry<Ability>] = &[
            MORE_HP,
            ability! { "最大HPは「＋10」される。" => more_hp(99) },
        ];
        const OVERRIDES: &[AbilityOverride] =
            &[override_ability!(card: 2, ability: 0 => more_hp(50))];
        let mut cards = holders(&["最大HPは「＋10」される。", "未登録の文"]);
        if let Some(CardData::Pokemon(p)) = cards.first_mut() {
            p.abilities.push(ability_data("最大HPは 「＋20」される。"));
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
                attacks: GeneratedAttacks::of_test(&[&[SELF_DAMAGE]]),
                ability_overrides: OVERRIDES,
                ..abilities_only(ABILITIES)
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
                (ability(0), EffectSource::Exact("最大HPは「＋10」される。")),
                (
                    ability(1),
                    EffectSource::Template {
                        key: "最大HPは「＋{n}」される。",
                        values: vec!["20".to_owned()],
                    }
                ),
                (ability(2), EffectSource::Missing),
            ]
        );
        assert_eq!(
            db.effect_sources(CardId(2)).unwrap(),
            [(ability(0), EffectSource::Override)]
        );
        assert_eq!(db.effect_sources(CardId(3)), None);
    }

    #[test]
    fn override_of_a_missing_slot_is_error() {
        const OVERRIDES: &[AbilityOverride] =
            &[override_ability!(card: 1, ability: 1 => more_hp(50))];
        let error = load(
            holders(&["未登録の特性"]),
            Registrations {
                ability_overrides: OVERRIDES,
                ..NOTHING
            },
        )
        .unwrap_err();
        assert!(
            matches!(error, CardDbError::OverrideTarget(CardId(1))),
            "{error:?}"
        );

        const TRAINER_OVERRIDES: &[TrainerOverride] =
            &[override_trainer!(card: 1 => Effect::seq([]))];
        let error = load(
            attackers(&[""]),
            Registrations {
                trainer_overrides: TRAINER_OVERRIDES,
                ..NOTHING
            },
        )
        .unwrap_err();
        assert!(
            matches!(error, CardDbError::OverrideTarget(CardId(1))),
            "{error:?}"
        );

        const DUPLICATE: &[AbilityOverride] = &[
            override_ability!(card: 1, ability: 0 => Ability::default()),
            override_ability!(card: 1, ability: 0 => Ability::default()),
        ];
        assert_eq!(
            Registry::new(Registrations {
                ability_overrides: DUPLICATE,
                ..NOTHING
            })
            .unwrap_err(),
            RegistryError::DuplicateOverride(CardId(1))
        );
    }

    #[test]
    fn abilities_and_trainers_are_given_to_the_engine() {
        const ABILITIES: &[Entry<Ability>] = &[ability! {
            "このポケモンが受けるワザのダメージは「-{n}」される。"
            => |p| passive(Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTaken {
                    amount: -p.signed(0)?,
                    when: DamageCondition::Always,
                },
            ))
        }];
        const TRAINERS: &[Entry<TrainerText>] = &[
            trainer! { "自分の山札を2枚引く。" => Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(2),
            } },
            trainer! { "このカードをつけているポケモンは、にげるためのエネルギーが1個少なくなる。"
            => vec![Passive::new(Recipients::This, ContinuousEffect::RetreatCost(-1))] },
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
                abilities: ABILITIES,
                trainers: TRAINERS,
                ..NOTHING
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
        const TRAINERS: &[Entry<TrainerText>] = &[trainer! {
            "自分の山札を2枚引く。" => crate::registry::stadium_use(UseEffect::new(Effect::seq([])))
        }];
        let error = load(
            vec![crate::testing::trainer(
                1,
                TrainerKind::Item,
                "自分の山札を2枚引く。",
            )],
            Registrations {
                trainers: TRAINERS,
                ..NOTHING
            },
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
        const TRAINERS: &[Entry<TrainerText>] =
            &[trainer! { "自分の山札を2枚引く。" => Effect::seq([]) }];
        let error = load(
            vec![crate::testing::trainer(
                1,
                TrainerKind::Stadium,
                "自分の山札を2枚引く。",
            )],
            Registrations {
                trainers: TRAINERS,
                ..NOTHING
            },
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
        assert!(
            db.warnings()
                .iter()
                .all(|w| matches!(w, RegistryWarning::Unused { .. }))
        );
    }
}
