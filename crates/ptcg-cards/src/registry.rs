//! 効果文を鍵にした効果の登録（docs/design-cards.md 4〜5 章）。
//!
//! 効果はカードごとではなく効果文ごとに 1 回だけ定義し、同じ文を持つカードに当てる。
//! ワザ、特性、トレーナーズ、特殊エネルギーで鍵の空間を分ける。
//!
//! 登録は、`tools/assemble` が書き出したもの（[`crate::generated`]）だけで、1 つの効果文の定義は
//! 1 か所にしか無い。どのカードにどの登録を当てるかと、その検証は [`crate::CardDb`] の読み込みが行う。

mod attack_text;
mod text;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ptcg_engine::{
    Ability, AbilityLimit, Activated, BeforeEvolving, CardId, Cond, Declared, Effect, Passive,
    SpecialEnergyDef, Trigger, UseEffect,
};

use crate::generated::GeneratedEntries;

pub use attack_text::{
    AttackText, AttackTextError, TextPart, aimed_at, also_damage, also_damage_by,
    also_damage_without_weakness, alternate_cost, become_damage, before_damage, bonus_damage,
    damage_weakness, effects, gx_attack, ignoring_effects, minus_damage, times_damage, unprinted,
    usable_asleep, usable_from_bench, usable_on_first_turn, usable_when, vstar_power,
    without_weakness,
};
pub use text::{
    EX_SUFFIXES, NAME_QUOTES, ParamError, Params, Placeholder, Template, TemplateError,
    name_in_data, normalize,
};

/// 鍵の空間。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextKind {
    /// ワザ
    Attack,
    /// 特性
    Ability,
    /// トレーナーズ
    Trainer,
    /// 特殊エネルギー
    SpecialEnergy,
}

impl fmt::Display for TextKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TextKind::Attack => "ワザ",
            TextKind::Ability => "特性",
            TextKind::Trainer => "トレーナーズ",
            TextKind::SpecialEnergy => "特殊エネルギー",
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
    /// スタジアム：おたがいのプレイヤーが自分の番ごとに 1 回使える効果と、場にあるかぎり働く効果。
    StadiumUseWithPassives(Box<UseEffect>, Vec<Passive>),
    /// ポケモンのどうぐとスタジアム：場にあるかぎり働く効果。
    Passives(Vec<Passive>),
    /// スタジアム：場に出ている `replaces` と同じ名前のスタジアムをトラッシュしなければ場に出せず、それを出した番でも
    /// 場に出せる。場にあるかぎり `passives` が働く。
    ReplacingStadium {
        /// トラッシュするスタジアム。
        replaces: CardId,
        /// 場にあるかぎり働く効果。
        passives: Vec<Passive>,
    },
    /// スタジアム：上下の向きを選んで場に出し、場にあるかぎり働く効果。「自分」は、上側に書かれた効果が向いている
    /// プレイヤー。
    SidedStadium(Vec<Passive>),
    /// グッズとサポート：使うときの定義と、トラッシュにあるかぎり働く効果（「トラッシュにあるかぎり、手札に
    /// 加えられず、山札にもどせない」）。
    UseWithPassives(Box<UseEffect>, Vec<Passive>),
    /// グッズとサポート：手札から使うときの定義と、トラッシュにあるときに使う定義。
    UseAndFromDiscard {
        /// 手札から使うときの定義。
        played: Box<UseEffect>,
        /// トラッシュにあるときに使う定義。
        in_discard: Box<UseEffect>,
    },
    /// 番のはじめに引いたときに、手札に加える前にだけ使えるグッズを使うときの定義。
    WhenDrawn(Box<UseEffect>),
    /// 自分の番にウラのサイドからとったときに、手札に加える前にだけ使えるグッズを使うときの定義。
    WhenTakenAsPrize(Box<UseEffect>),
    /// 対戦準備で先攻と後攻を決めるときにだけ使えて、使ったプレイヤーが先攻になるグッズ。
    TakesFirstTurn,
    /// 化石：場に出ているかぎりの決まり（「特殊状態にならず、にげられない」）。自分の番にトラッシュできることは、
    /// どの化石でも同じなので、エンジンが持つ。
    Fossil(Vec<Passive>),
    /// ワザか特性を持つポケモンのどうぐ：それを使えるようにする効果。
    Machine {
        /// 付いているかぎり働く効果。
        passives: Vec<Passive>,
        /// 「自分の番の終わりにトラッシュする」か。
        discarded_at_end_of_turn: bool,
    },
    /// ポケモンのどうぐ：付いているかぎり、出来事に合わせて働く効果（「自分の番の終わりに」）。
    Triggers(Vec<Trigger>),
    /// ポケモンのどうぐ：付いているかぎり働く効果と、出来事に合わせて働く効果の両方。
    PassivesAndTriggers(Vec<Passive>, Vec<Trigger>),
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

/// 場にあるかぎり働く 1 つ以上の効果だけを持つ特性。名前はカードのものを読み込みのときに入れる。
#[must_use]
pub fn passives(passives: Vec<Passive>) -> Ability {
    Ability {
        passives,
        ..Ability::default()
    }
}

/// 「このカードは、〜の効果によってしか場に出せない」特性。
#[must_use]
pub fn only_by_replacing() -> Ability {
    Ability {
        enters_only_by_replacing: true,
        ..Ability::default()
    }
}

/// 「このカードは、〜の特性「`name`」の効果によってしか場に出せない」特性。その効果でベンチに出す。
#[must_use]
pub fn benched_only_by(name: &str) -> Ability {
    Ability {
        benched_by_ability: Some(name.to_owned()),
        ..only_by_replacing()
    }
}

/// 「自分の番に、このカードが手札にあり、`condition` なら、1回使える。このカードをベンチに出す」特性。
#[must_use]
pub fn benched_from_hand(condition: Cond) -> Ability {
    Ability {
        benched_from_hand: Some(condition),
        ..Ability::default()
    }
}

/// 「このカードが手札にあるなら、自分の番に1回使えて、〜」特性。
#[must_use]
pub fn activated_in_hand(usage: UseEffect) -> Ability {
    in_hand(AbilityLimit::Unlimited, usage)
}

/// 「このカードが手札にあるなら、自分の番に1回使える。〜この番、すでに別の「●●」を使っていたなら、この特性は
/// 使えない」特性。
#[must_use]
pub fn activated_in_hand_once(usage: UseEffect) -> Ability {
    in_hand(AbilityLimit::OncePerTurnByName, usage)
}

fn in_hand(limit: AbilityLimit, usage: UseEffect) -> Ability {
    Ability {
        activated_in_hand: Some(Activated { limit, usage }),
        ..Ability::default()
    }
}

/// 「自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使える」特性。
#[must_use]
pub fn activated_as_prize(usage: UseEffect) -> Ability {
    Ability {
        activated_as_prize: Some(usage),
        ..Ability::default()
    }
}

/// 「このカードがトラッシュにあるなら、自分の番に1回使えて、〜」特性。
#[must_use]
pub fn activated_in_discard(usage: UseEffect) -> Ability {
    Ability {
        activated_in_discard: Some(usage),
        ..Ability::default()
    }
}

/// 「自分の番のはじめに、山札からこのカードを引いたとき、手札に加える前に1回使える」特性。
#[must_use]
pub fn activated_when_drawn(usage: UseEffect) -> Ability {
    Ability {
        activated_when_drawn: Some(usage),
        ..Ability::default()
    }
}

/// 「手札から「`into`」を出して、このポケモンが進化するとき、1回使える。進化する前に、〜」特性。
#[must_use]
pub fn before_evolving(into: CardId, effect: Effect) -> Ability {
    Ability {
        before_evolving: Some(BeforeEvolving { into, effect }),
        ..Ability::default()
    }
}

/// 「自分が後攻プレイヤーなら、対戦準備でポケモンを場に出すとき、〜ウラにして出してよい」特性。
#[must_use]
pub fn placed_going_second() -> Ability {
    Ability {
        placed_in_setup_going_second: true,
        ..Ability::default()
    }
}

/// 「対戦準備でポケモンをバトル場に出すとき、〜ウラにしてバトル場に出してよい」特性。
#[must_use]
pub fn active_in_setup() -> Ability {
    Ability {
        active_in_setup: true,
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

/// [`triggered`] のうち、「この効果は、この特性を持つポケモンが何匹いても、重ならない」特性。
#[must_use]
pub fn triggered_once(trigger: Trigger) -> Ability {
    Ability {
        triggers_once: true,
        ..triggered(trigger)
    }
}

/// 自分の番に使う起動の特性だけを持つ特性。`limit` は「自分の番に1回使える」などの使える回数。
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

/// [`declared`] と [`triggered`] の両方で使える特性（「進化させたときと、〜きぜつしたとき、それぞれ1回使える」）。
#[must_use]
pub fn declared_and_triggered(declared: Declared, trigger: Trigger) -> Ability {
    Ability {
        declared: Some(declared),
        ..triggered(trigger)
    }
}

/// 効果文 1 つの登録。
pub(crate) struct Entry<T> {
    /// 効果文か、`{card_name}` などを含む型。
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

/// 登録の一覧。一覧は [`crate::generated`] だけが作れる。
#[derive(Debug)]
pub(crate) struct Registrations {
    pub(crate) attacks: GeneratedEntries<AttackText>,
    pub(crate) abilities: GeneratedEntries<Ability>,
    pub(crate) trainers: GeneratedEntries<TrainerText>,
    pub(crate) energies: GeneratedEntries<SpecialEnergyDef>,
}

/// 効果文を引ける形にした登録。
#[derive(Debug)]
pub(crate) struct Registry {
    pub(crate) attacks: Space<AttackText>,
    pub(crate) abilities: Space<Ability>,
    pub(crate) trainers: Space<TrainerText>,
    pub(crate) energies: Space<SpecialEnergyDef>,
}

impl Registry {
    /// このクレートの登録。1 つの効果文が 2 か所で定義されていないかは、読み込みのたびには確かめず、テストで確かめる
    /// （`generated.rs`）。
    pub(crate) fn builtin() -> Result<Self, RegistryError> {
        Self::read(&crate::generated::REGISTRATIONS)
    }

    /// 登録なし。
    pub(crate) fn empty() -> Result<Self, RegistryError> {
        Self::new(&Registrations {
            attacks: GeneratedEntries::NONE,
            abilities: GeneratedEntries::NONE,
            trainers: GeneratedEntries::NONE,
            energies: GeneratedEntries::NONE,
        })
    }

    /// 鍵の重複と型の書き誤りを確かめて作る。型の鍵がほかの鍵の文に当てはまるときも重複とする。
    pub(crate) fn new(r: &Registrations) -> Result<Self, RegistryError> {
        let registry = Self::read(r)?;
        registry.attacks.check_defined_once(TextKind::Attack)?;
        registry.abilities.check_defined_once(TextKind::Ability)?;
        registry.trainers.check_defined_once(TextKind::Trainer)?;
        let energies = &registry.energies;
        energies.check_defined_once(TextKind::SpecialEnergy)?;
        Ok(registry)
    }

    fn read(r: &Registrations) -> Result<Self, RegistryError> {
        Ok(Self {
            attacks: Space::new(TextKind::Attack, &r.attacks)?,
            abilities: Space::new(TextKind::Ability, &r.abilities)?,
            trainers: Space::new(TextKind::Trainer, &r.trainers)?,
            energies: Space::new(TextKind::SpecialEnergy, &r.energies)?,
        })
    }

    /// すべての空間で、正規化した効果文 `text` に当てはまる登録の鍵。
    #[cfg(test)]
    pub(crate) fn resolve_any(
        &self,
        text: &str,
    ) -> Result<Vec<(TextKind, &'static str)>, Ambiguous> {
        let found = [
            (
                TextKind::Attack,
                self.attacks.resolve(text)?.map(|(e, _)| e.key),
            ),
            (
                TextKind::Ability,
                self.abilities.resolve(text)?.map(|(e, _)| e.key),
            ),
            (
                TextKind::Trainer,
                self.trainers.resolve(text)?.map(|(e, _)| e.key),
            ),
            (
                TextKind::SpecialEnergy,
                self.energies.resolve(text)?.map(|(e, _)| e.key),
            ),
        ];
        Ok(found
            .into_iter()
            .filter_map(|(kind, key)| Some((kind, key?)))
            .collect())
    }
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

/// 1 つの効果文が、複数の型に当てはまった。値は当てはまった型の鍵。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ambiguous(pub Vec<&'static str>);

impl<T: 'static> Space<T> {
    fn new(kind: TextKind, entries: &GeneratedEntries<T>) -> Result<Self, RegistryError> {
        let mut seen = BTreeSet::new();
        let mut exact = BTreeMap::new();
        let mut templates = Vec::new();
        for entry in entries.entries() {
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

    /// どの鍵の文にも、ほかの型が当てはまらないことを確かめる。
    fn check_defined_once(&self, kind: TextKind) -> Result<(), RegistryError> {
        match self.first_covered_key() {
            Some((key, template)) => Err(RegistryError::DefinedTwice {
                kind,
                key,
                template,
            }),
            None => Ok(()),
        }
    }

    /// 正規化した効果文に当てはまる登録と、型の値。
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

    /// ほかの型が当てはまる文の、最初の鍵とその型。型の鍵は、`{card_name}` に仮の名前を入れて調べる。
    fn first_covered_key(&self) -> Option<(&'static str, &'static str)> {
        let exact = self.exact.values().map(|entry| entry.key);
        let templates = self.templates.iter().map(|(_, entry)| entry.key);
        exact.chain(templates).find_map(|key| {
            let text = normalize(&key.replace("{card_name}", "なまえ"));
            let (_, other) = self
                .templates
                .iter()
                .find(|(template, other)| other.key != key && template.matches(&text).is_some())?;
            Some((key, other.key))
        })
    }

    /// すべての登録の鍵。
    #[cfg(test)]
    pub(crate) fn keys(&self) -> impl Iterator<Item = &'static str> + '_ {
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
    /// 登録の鍵の文に、ほかの型の登録も当てはまる。
    DefinedTwice {
        /// 鍵の空間。
        kind: TextKind,
        /// 登録の鍵。
        key: &'static str,
        /// 当てはまるほかの型の鍵。
        template: &'static str,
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
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::DuplicateKey { kind, key } => {
                write!(f, "{kind}の効果文 {key:?} を 2 回登録している")
            }
            RegistryError::DefinedTwice {
                kind,
                key,
                template,
            } => write!(
                f,
                "{kind}の効果文 {key:?} の定義が、その登録と型 {template:?} の 2 か所にある。\
                 tools/assemble の句の型を直して generate で生成し直す"
            ),
            RegistryError::EmptyKey(kind) => write!(f, "{kind}の効果文が空の登録がある"),
            RegistryError::InvalidTemplate { kind, key, error } => {
                write!(f, "{kind}の型 {key:?} が誤っている: {error}")
            }
        }
    }
}

impl std::error::Error for RegistryError {}
