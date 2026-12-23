//! 効果文を鍵にした効果の登録（docs/design-cards.md 4〜5 章）。
//!
//! 効果はカードごとではなく効果文ごとに 1 回だけ書き、同じ文を持つカードに当てる。
//! ワザ（[`attack!`]）、特性（[`ability!`]）、トレーナーズ（[`trainer!`]）で鍵の空間を分ける。
//! 数値やタイプだけが違う文は型（`{n}` など）で 1 回に書き、完全に一致する文の登録を型より
//! 優先する。同じ文でもカードによって挙動が違うときは、カード ID を指定して上書きする。
//!
//! どのカードにどの登録を当てるかと、その検証は [`crate::CardDb`] の読み込みが行う。

mod attack_text;
mod text;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ptcg_engine::{
    Ability, AbilityIndex, AbilityLimit, Activated, AttackIndex, CardId, Declared, Effect, Passive,
    Trigger, UseEffect,
};

pub use attack_text::{
    AttackText, AttackTextError, TextPart, also_damage, also_damage_by, before_damage,
    bonus_damage, damage_weakness, effects, ignoring_effects, minus_damage, times_damage,
    unprinted, without_weakness,
};
pub use text::{ParamError, Params, Placeholder, Template, TemplateError, normalize};

/// 鍵の空間。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextKind {
    /// ワザ
    Attack,
    /// 特性
    Ability,
    /// トレーナーズ
    Trainer,
}

impl fmt::Display for TextKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TextKind::Attack => "ワザ",
            TextKind::Ability => "特性",
            TextKind::Trainer => "トレーナーズ",
        })
    }
}

/// トレーナーズの効果文から作った定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrainerText {
    /// グッズとサポート：使うときの定義。大きいので箱に入れる。
    Use(Box<UseEffect>),
    /// スタジアム：おたがいのプレイヤーが自分の番ごとに 1 回使える効果（「自分の番ごとに1回、
    /// 〜してよい」）。手札から使う効果と取り違えないよう、[`stadium_use`] で作る。
    StadiumUse(Box<UseEffect>),
    /// ポケモンのどうぐとスタジアム：場にあるかぎり働く効果。
    Passives(Vec<Passive>),
    /// ポケモンのどうぐ：付いているかぎり、出来事に合わせて働く効果（「自分の番の終わりに」）。
    Triggers(Vec<Trigger>),
}

impl From<UseEffect> for TrainerText {
    fn from(usage: UseEffect) -> Self {
        TrainerText::Use(Box::new(usage))
    }
}

impl From<Effect> for TrainerText {
    fn from(effect: Effect) -> Self {
        TrainerText::Use(Box::new(UseEffect::new(effect)))
    }
}

impl From<Vec<Passive>> for TrainerText {
    fn from(passives: Vec<Passive>) -> Self {
        TrainerText::Passives(passives)
    }
}

impl From<Trigger> for TrainerText {
    fn from(trigger: Trigger) -> Self {
        TrainerText::Triggers(vec![trigger])
    }
}

/// スタジアムの「おたがいのプレイヤーは、自分の番ごとに1回、〜してよい」。
#[must_use]
pub fn stadium_use(usage: UseEffect) -> TrainerText {
    TrainerText::StadiumUse(Box::new(usage))
}

/// 場にあるかぎり働く効果だけを持つ特性。名前はカードのものを読み込みのときに入れる。
#[must_use]
pub(crate) fn passive(passive: Passive) -> Ability {
    passives(vec![passive])
}

/// 場にあるかぎり働く 1 つ以上の効果だけを持つ特性。
#[must_use]
pub fn passives(passives: Vec<Passive>) -> Ability {
    Ability {
        passives,
        ..Ability::default()
    }
}

/// 出来事に合わせて働く効果だけを持つ特性。
#[must_use]
pub fn triggered(trigger: Trigger) -> Ability {
    Ability {
        triggers: vec![trigger],
        ..Ability::default()
    }
}

/// 自分の番に使う起動の特性だけを持つ特性。`limit` は「自分の番に1回使える」などの使える回数。
#[must_use]
pub(crate) fn activated(limit: AbilityLimit, effect: Effect) -> Ability {
    Ability {
        activated: Some(Activated {
            limit,
            usage: UseEffect::new(effect),
        }),
        ..Ability::default()
    }
}

/// 使える条件などを持つ起動の特性だけを持つ特性。
#[must_use]
pub fn activated_when(limit: AbilityLimit, usage: UseEffect) -> Ability {
    Ability {
        activated: Some(Activated { limit, usage }),
        ..Ability::default()
    }
}

/// 宣言して使う特性（「〜したとき、1回使える」）だけを持つ特性。
#[must_use]
pub fn declared(declared: Declared) -> Ability {
    Ability {
        declared: Some(declared),
        ..Ability::default()
    }
}

/// 効果文 1 つの登録。[`attack!`] などで書く。
pub(crate) struct Entry<T> {
    /// 書いたままの効果文。型なら `{n}` などを含む。
    pub key: &'static str,
    /// 型の値から定義を作る。
    pub build: fn(&Params) -> Result<T, ParamError>,
}

impl<T> Clone for Entry<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Entry<T> {}

impl<T> fmt::Debug for Entry<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry").field("key", &self.key).finish()
    }
}

/// カード ID を指定した上書き。`index` はワザか特性の並び順で、トレーナーズは `()`。
pub(crate) struct Override<K, T> {
    /// 上書きするカード。
    pub card: CardId,
    /// カードの中の位置。
    pub index: K,
    /// 定義を作る。
    pub build: fn() -> Result<T, ParamError>,
}

impl<K: Copy, T> Clone for Override<K, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: Copy, T> Copy for Override<K, T> {}

impl<K: fmt::Debug, T> fmt::Debug for Override<K, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Override")
            .field("card", &self.card)
            .field("index", &self.index)
            .finish()
    }
}

/// ワザの上書き。
pub(crate) type AttackOverride = Override<AttackIndex, AttackText>;
/// 特性の上書き。
pub(crate) type AbilityOverride = Override<AbilityIndex, Ability>;
/// トレーナーズの上書き。
pub(crate) type TrainerOverride = Override<(), TrainerText>;

/// 登録の一覧。組み込みの一覧は [`crate::effects`] にある。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Registrations {
    pub(crate) attacks: &'static [Entry<AttackText>],
    pub(crate) abilities: &'static [Entry<Ability>],
    pub(crate) trainers: &'static [Entry<TrainerText>],
    /// 自動で組み立てたワザの登録（[`crate::generated`]）。ファイルごとの一覧。
    pub(crate) generated_attacks: &'static [&'static [Entry<AttackText>]],
    /// 自動で組み立てた特性の登録。
    pub(crate) generated_abilities: &'static [Entry<Ability>],
    /// 自動で組み立てたトレーナーズの登録。
    pub(crate) generated_trainers: &'static [Entry<TrainerText>],
    pub(crate) attack_overrides: &'static [AttackOverride],
    pub(crate) ability_overrides: &'static [AbilityOverride],
    pub(crate) trainer_overrides: &'static [TrainerOverride],
}

/// 効果文を引ける形にした登録。
#[derive(Debug)]
pub(crate) struct Registry {
    pub(crate) attacks: Space<AttackText>,
    pub(crate) abilities: Space<Ability>,
    pub(crate) trainers: Space<TrainerText>,
    /// 自動で組み立てたワザの登録。手で書いた登録が当てはまらない効果文にだけ使う。
    pub(crate) generated_attacks: Space<AttackText>,
    /// 自動で組み立てた特性の登録。使い方はワザと同じ。
    pub(crate) generated_abilities: Space<Ability>,
    /// 自動で組み立てたトレーナーズの登録。使い方はワザと同じ。
    pub(crate) generated_trainers: Space<TrainerText>,
    pub(crate) attack_overrides: BTreeMap<(CardId, AttackIndex), AttackOverride>,
    pub(crate) ability_overrides: BTreeMap<(CardId, AbilityIndex), AbilityOverride>,
    pub(crate) trainer_overrides: BTreeMap<CardId, TrainerOverride>,
}

impl Registry {
    /// このクレートの登録。
    pub(crate) fn builtin() -> Result<Self, RegistryError> {
        Self::new(crate::effects::REGISTRATIONS)
    }

    /// このクレートに手で書いた登録だけ。
    pub(crate) fn hand_written() -> Result<Self, RegistryError> {
        Self::new(Registrations {
            generated_attacks: &[],
            generated_abilities: &[],
            generated_trainers: &[],
            ..crate::effects::REGISTRATIONS
        })
    }

    /// 鍵の重複、型の書き誤り、上書きの重複を確かめて作る。手で書いた登録と自動で組み立てた登録の
    /// 鍵が同じときも重複とする。
    pub(crate) fn new(r: Registrations) -> Result<Self, RegistryError> {
        let (attacks, generated_attacks) = spaces(
            TextKind::Attack,
            r.attacks,
            r.generated_attacks.iter().copied().flatten(),
        )?;
        let (abilities, generated_abilities) =
            spaces(TextKind::Ability, r.abilities, r.generated_abilities)?;
        let (trainers, generated_trainers) =
            spaces(TextKind::Trainer, r.trainers, r.generated_trainers)?;
        Ok(Self {
            attacks,
            generated_attacks,
            abilities,
            generated_abilities,
            trainers,
            generated_trainers,
            attack_overrides: overrides(r.attack_overrides, |o| (o.card, o.index))?,
            ability_overrides: overrides(r.ability_overrides, |o| (o.card, o.index))?,
            trainer_overrides: overrides(r.trainer_overrides, |o| o.card)?,
        })
    }

    /// 上書きしたカード。
    pub(crate) fn overridden_cards(&self) -> BTreeSet<CardId> {
        let attacks = self.attack_overrides.keys().map(|(card, _)| *card);
        let abilities = self.ability_overrides.keys().map(|(card, _)| *card);
        let trainers = self.trainer_overrides.keys().copied();
        attacks.chain(abilities).chain(trainers).collect()
    }

    /// 正規化したワザの効果文 `text` に当てはまる登録と、型の値。手で書いた登録を、自動で
    /// 組み立てた登録より優先する。
    pub(crate) fn resolve_attack(
        &self,
        text: &str,
    ) -> Result<Option<Found<AttackText>>, Ambiguous> {
        layered(&self.attacks, &self.generated_attacks, text)
    }

    /// 特性の効果文の、[`Registry::resolve_attack`]。
    pub(crate) fn resolve_ability(&self, text: &str) -> Result<Option<Found<Ability>>, Ambiguous> {
        layered(&self.abilities, &self.generated_abilities, text)
    }

    /// トレーナーズの効果文の、[`Registry::resolve_attack`]。
    pub(crate) fn resolve_trainer(
        &self,
        text: &str,
    ) -> Result<Option<Found<TrainerText>>, Ambiguous> {
        layered(&self.trainers, &self.generated_trainers, text)
    }

    /// すべての空間で、正規化した効果文 `text` に当てはまる登録の鍵。
    #[cfg(test)]
    pub(crate) fn resolve_any(
        &self,
        text: &str,
    ) -> Result<Vec<(TextKind, &'static str)>, Ambiguous> {
        let mut found = Vec::new();
        for (kind, key) in [
            (
                TextKind::Attack,
                self.resolve_attack(text)?.map(|(_, e, _)| e.key),
            ),
            (
                TextKind::Ability,
                self.resolve_ability(text)?.map(|(_, e, _)| e.key),
            ),
            (
                TextKind::Trainer,
                self.resolve_trainer(text)?.map(|(_, e, _)| e.key),
            ),
        ] {
            if let Some(key) = key {
                found.push((kind, key));
            }
        }
        Ok(found)
    }

    /// 手で書いたすべての登録の空間と鍵。
    pub(crate) fn keys(&self) -> impl Iterator<Item = (TextKind, &'static str)> + '_ {
        let attacks = self.attacks.keys().map(|k| (TextKind::Attack, k));
        let abilities = self.abilities.keys().map(|k| (TextKind::Ability, k));
        let trainers = self.trainers.keys().map(|k| (TextKind::Trainer, k));
        attacks.chain(abilities).chain(trainers)
    }
}

/// 当てはまった登録の出どころ、登録、型の値。
pub(crate) type Found<T> = (Origin, Entry<T>, Params);

/// 手で書いた登録 `hand` を、自動で組み立てた登録 `generated` より優先して引く。
fn layered<T>(
    hand: &Space<T>,
    generated: &Space<T>,
    text: &str,
) -> Result<Option<Found<T>>, Ambiguous> {
    if let Some((entry, params)) = hand.resolve(text)? {
        return Ok(Some((Origin::HandWritten, entry, params)));
    }
    let found = generated.resolve(text)?;
    Ok(found.map(|(entry, params)| (Origin::Generated, entry, params)))
}

/// 手で書いた登録と、自動で組み立てた登録の空間。同じ鍵が両方にあればエラー。
fn spaces<'a, T: 'a>(
    kind: TextKind,
    hand: impl IntoIterator<Item = &'a Entry<T>>,
    generated: impl IntoIterator<Item = &'a Entry<T>>,
) -> Result<(Space<T>, Space<T>), RegistryError> {
    let hand = Space::new(kind, hand)?;
    let generated = Space::new(kind, generated)?;
    match generated.first_shared_key(&hand) {
        Some(key) => Err(RegistryError::GeneratedDuplicate { kind, key }),
        None => Ok((hand, generated)),
    }
}

fn overrides<K: Ord + Copy + fmt::Debug, I: Copy, T>(
    list: &[Override<I, T>],
    key: impl Fn(&Override<I, T>) -> K,
) -> Result<BTreeMap<K, Override<I, T>>, RegistryError> {
    let mut map = BTreeMap::new();
    for o in list {
        if map.insert(key(o), *o).is_some() {
            return Err(RegistryError::DuplicateOverride(o.card));
        }
    }
    Ok(map)
}

/// 登録の出どころ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// 手で書いた。
    HandWritten,
    /// 自動で組み立てた。
    Generated,
}

/// 1 つの鍵の空間。
pub(crate) struct Space<T> {
    exact: BTreeMap<String, Entry<T>>,
    templates: Vec<(Template, Entry<T>)>,
}

impl<T> fmt::Debug for Space<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Space")
            .field("exact", &self.exact.len())
            .field("templates", &self.templates.len())
            .finish()
    }
}

/// 1 つの効果文が、完全一致の登録を除いて、複数の型に当てはまった。値は当てはまった型の鍵。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ambiguous(pub Vec<&'static str>);

impl<T> Space<T> {
    fn new<'a>(
        kind: TextKind,
        entries: impl IntoIterator<Item = &'a Entry<T>>,
    ) -> Result<Self, RegistryError>
    where
        T: 'a,
    {
        let mut seen = BTreeSet::new();
        let mut exact = BTreeMap::new();
        let mut templates = Vec::new();
        for entry in entries {
            let key = normalize(entry.key);
            if key.is_empty() {
                return Err(RegistryError::EmptyKey(kind));
            }
            if !seen.insert(key.clone()) {
                return Err(RegistryError::DuplicateKey {
                    kind,
                    key: entry.key,
                });
            }
            match Template::parse(&key) {
                Ok(Some(template)) => templates.push((template, *entry)),
                Ok(None) => {
                    exact.insert(key, *entry);
                }
                Err(error) => {
                    return Err(RegistryError::InvalidTemplate {
                        kind,
                        key: entry.key,
                        error,
                    });
                }
            }
        }
        Ok(Self { exact, templates })
    }

    /// 正規化した効果文に当てはまる登録と、型の値。完全一致を型より優先する。
    pub(crate) fn resolve(&self, text: &str) -> Result<Option<(Entry<T>, Params)>, Ambiguous> {
        if let Some(entry) = self.exact.get(text) {
            return Ok(Some((*entry, Params::default())));
        }
        let mut found: Vec<(Entry<T>, Params)> = self
            .templates
            .iter()
            .filter_map(|(template, entry)| Some((*entry, template.matches(text)?)))
            .collect();
        match found.len() {
            0 | 1 => Ok(found.pop()),
            _ => Err(Ambiguous(found.iter().map(|(e, _)| e.key).collect())),
        }
    }

    /// 正規化すると `other` の鍵と同じになる、最初の鍵。
    fn first_shared_key(&self, other: &Self) -> Option<&'static str> {
        let theirs: BTreeSet<String> = other.keys().map(normalize).collect();
        self.keys().find(|key| theirs.contains(&normalize(key)))
    }

    fn keys(&self) -> impl Iterator<Item = &'static str> + '_ {
        let exact = self.exact.values().map(|e| e.key);
        exact.chain(self.templates.iter().map(|(_, e)| e.key))
    }
}

/// 登録の一覧の誤り。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// 同じ効果文を 2 回登録した。
    DuplicateKey {
        /// 鍵の空間。
        kind: TextKind,
        /// 2 回目の鍵。
        key: &'static str,
    },
    /// 手で書いた登録と同じ効果文を、自動で組み立てた登録が持つ。
    GeneratedDuplicate {
        /// 鍵の空間。
        kind: TextKind,
        /// 自動で組み立てた登録の鍵。
        key: &'static str,
    },
    /// 空白を除くと空になる鍵。
    EmptyKey(TextKind),
    /// 型の書き方が誤っている。
    InvalidTemplate {
        /// 鍵の空間。
        kind: TextKind,
        /// 鍵。
        key: &'static str,
        /// 誤り。
        error: TemplateError,
    },
    /// 同じカードの同じ位置を 2 回上書きした。
    DuplicateOverride(CardId),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::DuplicateKey { kind, key } => {
                write!(f, "{kind}の効果文 {key:?} を 2 回登録している")
            }
            RegistryError::GeneratedDuplicate { kind, key } => write!(
                f,
                "{kind}の効果文 {key:?} を、手で書いた登録と自動で組み立てた登録の両方が持つ。\
                 tools/assemble の generate で生成し直す"
            ),
            RegistryError::EmptyKey(kind) => write!(f, "{kind}の効果文が空の登録がある"),
            RegistryError::InvalidTemplate { kind, key, error } => {
                write!(f, "{kind}の型 {key:?} が誤っている: {error}")
            }
            RegistryError::DuplicateOverride(card) => {
                write!(f, "カード ID {} の同じ位置を 2 回上書きしている", card.0)
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// 読み込みは止めないが、知らせること。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryWarning {
    /// どのカードの効果文にも当てはまらない登録。文の書き写し間違いに気づける。
    Unused {
        /// 鍵の空間。
        kind: TextKind,
        /// 鍵。
        key: &'static str,
    },
    /// 基本データに無いカードの上書き。
    UnusedOverride(CardId),
}

impl fmt::Display for RegistryWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryWarning::Unused { kind, key } => {
                write!(f, "{kind}の登録 {key:?} に当てはまるカードが無い")
            }
            RegistryWarning::UnusedOverride(card) => {
                write!(f, "上書きしたカード ID {} が基本データに無い", card.0)
            }
        }
    }
}

/// ワザの効果文を登録する。`=>` の右は [`AttackText`] か [`Effect`] を返す式で、型の値を
/// 使うときは `|p| 式` と書き、`p.n(0)?` のように引く。
#[cfg(test)]
macro_rules! attack {
    ($text:literal => |$p:ident| $body:expr) => {
        $crate::registry::entry!($crate::registry::AttackText, $text, $p, $body)
    };
    ($text:literal => $body:expr) => {
        $crate::registry::entry!($crate::registry::AttackText, $text, _p, $body)
    };
}

/// 特性の効果文を登録する。`=>` の右は `Ability` を返す式。名前はカードのものが入る。
macro_rules! ability {
    ($text:literal => |$p:ident| $body:expr) => {
        $crate::registry::entry!(::ptcg_engine::Ability, $text, $p, $body)
    };
    ($text:literal => $body:expr) => {
        $crate::registry::entry!(::ptcg_engine::Ability, $text, _p, $body)
    };
}

/// トレーナーズの効果文を登録する。`=>` の右は [`TrainerText`] にできる式
/// （`UseEffect`、`Effect`、`Vec<Passive>`）。
macro_rules! trainer {
    ($text:literal => |$p:ident| $body:expr) => {
        $crate::registry::entry!($crate::registry::TrainerText, $text, $p, $body)
    };
    ($text:literal => $body:expr) => {
        $crate::registry::entry!($crate::registry::TrainerText, $text, _p, $body)
    };
}

macro_rules! entry {
    ($ty:ty, $text:literal, $p:ident, $body:expr) => {
        $crate::registry::Entry::<$ty> {
            key: $text,
            build: {
                fn build(
                    $p: &$crate::registry::Params,
                ) -> ::std::result::Result<$ty, $crate::registry::ParamError> {
                    ::std::result::Result::Ok(::std::convert::Into::into($body))
                }
                build
            },
        }
    };
}

/// カード ID とワザの並び順（0 から）を指定して、効果文の登録を上書きする。
#[allow(unused_macros, reason = "上書きが要るカードはまだ無い。テストでは使う")]
macro_rules! override_attack {
    (card: $card:literal, attack: $index:literal => $body:expr) => {
        $crate::registry::Override {
            card: ::ptcg_engine::CardId($card),
            index: ::ptcg_engine::AttackIndex($index),
            build: {
                fn build()
                -> ::std::result::Result<$crate::registry::AttackText, $crate::registry::ParamError>
                {
                    ::std::result::Result::Ok(::std::convert::Into::into($body))
                }
                build
            },
        }
    };
}

/// カード ID と特性の並び順（0 から）を指定して、効果文の登録を上書きする。
#[allow(unused_macros, reason = "上書きが要るカードはまだ無い。テストでは使う")]
macro_rules! override_ability {
    (card: $card:literal, ability: $index:literal => $body:expr) => {
        $crate::registry::Override {
            card: ::ptcg_engine::CardId($card),
            index: ::ptcg_engine::AbilityIndex($index),
            build: {
                fn build()
                -> ::std::result::Result<::ptcg_engine::Ability, $crate::registry::ParamError>
                {
                    ::std::result::Result::Ok(::std::convert::Into::into($body))
                }
                build
            },
        }
    };
}

/// カード ID を指定して、トレーナーズの効果文の登録を上書きする。
#[allow(unused_macros, reason = "上書きが要るカードはまだ無い。テストでは使う")]
macro_rules! override_trainer {
    (card: $card:literal => $body:expr) => {
        $crate::registry::Override {
            card: ::ptcg_engine::CardId($card),
            index: (),
            build: {
                fn build() -> ::std::result::Result<
                    $crate::registry::TrainerText,
                    $crate::registry::ParamError,
                > {
                    ::std::result::Result::Ok(::std::convert::Into::into($body))
                }
                build
            },
        }
    };
}

#[cfg(test)]
pub(crate) use attack;
pub(crate) use {ability, entry, trainer};
#[allow(
    unused_imports,
    reason = "上書きが要るカードはまだ無い。テストでは使う"
)]
pub(crate) use {override_ability, override_attack, override_trainer};
