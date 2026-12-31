//! ワザのダメージ計算（上級ガイド p.5〜6「ダメージ計算の手順」、docs/design-effects.md 3 章）と、
//! ダメカン。
//!
//! ワザの定義のダメージの部分（[`DamageSpec`]）と、6 つの手順の計算を持つ。ダメカンをのせるのは
//! 効果の木の [`Effect::Damage`](crate::Effect::Damage) の命令で、「ダメージを受けたとき」の
//! トリガー（#82）は、計算の結果の `received` を使う。

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use crate::card::CardInstance;
use crate::catalog::{
    AttackerTraits, CardKind, CardTags, DamageReceiver, EnergyType, Hp, Position, Resistance,
    Stage, Weakness, WeaknessModifier,
};
use crate::condition::SpecialConditions;
use crate::config::RuleSet;
use crate::derived::{DamageModifier, Derived, ModifierStep, PokemonDerived};
use crate::effect::{Expr, PlayerSpec, Target};
use crate::ids::{CardIdx, PlayerId};
use crate::state::{GameState, ZoneError};
use crate::zones::{FieldPokemon, Location, Zone};

/// ダメカン 1 個のダメージ（上級ガイド p.5）。
const DAMAGE_PER_COUNTER: u32 = 10;

/// のっているダメカンの数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DamageCounters(pub u16);

impl DamageCounters {
    /// ダメカンが表すダメージ。
    #[must_use]
    pub fn damage(self) -> u32 {
        u32::from(self.0) * DAMAGE_PER_COUNTER
    }

    /// 最大 HP が `hp` のポケモンの、残り HP がなくなっているか（上級ガイド p.5 の 7.）。
    #[must_use]
    pub fn knocks_out(self, hp: Hp) -> bool {
        self.damage() >= u32::from(hp.0)
    }

    /// `damage` のダメージぶんのダメカン。
    ///
    /// 基本データのダメージと弱点・抵抗力はみな 10 の倍数なので、端数は出ない。
    /// 出たときは、ガイドに記述が無いので切り捨てる。
    fn from_damage(damage: u32) -> Self {
        let count = damage / DAMAGE_PER_COUNTER;
        Self(u16::try_from(count).unwrap_or(u16::MAX))
    }

    /// `other` を足したダメカン。あふれるときは上限で止める。
    #[must_use]
    pub(crate) fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// ワザのダメージの与え方（docs/design-effects.md 2.2）。効果文の「＋」「×」「−」「ベンチにも」
/// 「このポケモンにも」は効果ではなくダメージ計算の一部なので（上級ガイド p.17〜22）、ここに書く。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageSpec {
    /// ダメージを受けるポケモン。2 匹以上なら、どれも同時に受ける。
    pub target: Target,
    /// 手順 1 の素点。「＋」「×」「−」を反映した式。
    pub base: Expr,
    /// 弱点と抵抗力を計算するか。
    pub weakness: WeaknessRule,
    /// 「ダメージを受けるポケモンにかかっている効果を計算しない」。手順 5 と、手順 6 の
    /// 「ワザのダメージを受けない」を行わない。弱点・抵抗力をなくす効果は無視しない（上級ガイド p.20〜21）。
    pub ignores_effects: bool,
}

/// 弱点と抵抗力（手順 3 と 4）を計算するか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeaknessRule {
    /// バトルポケモンにだけ計算する。ベンチポケモンには計算しない（上級ガイド p.22）。
    ActiveOnly,
    /// バトルポケモンに、抵抗力だけを計算する（「弱点を計算しない」）。
    NoWeakness,
    /// バトルポケモンに、弱点だけを計算する（「抵抗力を計算しない」）。
    NoResistance,
    /// ベンチポケモンにも計算する（効果文の特別な指示）。
    Always,
    /// 計算しない（「弱点・抵抗力を計算しない」）。
    Never,
}

impl DamageSpec {
    /// `target` に、素点 `base` のダメージを与える。
    #[must_use]
    pub fn new(target: Target, base: Expr) -> Self {
        Self {
            target,
            base,
            weakness: WeaknessRule::ActiveOnly,
            ignores_effects: false,
        }
    }

    /// 相手のバトルポケモンに `base` のダメージを与える。ダメージの表記だけのワザの形。
    #[must_use]
    pub fn to_opponent_active(base: u16) -> Self {
        Self::new(Target::Active(PlayerSpec::Opponent), Expr::Const(base))
    }

    /// 弱点と抵抗力の計算を変える。
    #[must_use]
    pub fn weakness(self, weakness: WeaknessRule) -> Self {
        Self { weakness, ..self }
    }

    /// 「ダメージを受けるポケモンにかかっている効果を計算しない」にする。
    #[must_use]
    pub fn ignoring_effects(self) -> Self {
        Self {
            ignores_effects: true,
            ..self
        }
    }
}

/// ダメージ計算の結果（docs/design-effects.md 3.1）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct DamageResult {
    /// のせるダメカン。
    pub(crate) amount: DamageCounters,
    /// 「ワザのダメージを受けた」か。10 以上のダメージを受けたときだけ真（上級ガイド p.51）。
    pub(crate) received: bool,
    /// 手順 5 の前のダメージが 10 以上で、手順 6 で防がれていないか。使うとトラッシュするどうぐが働くかを決める。
    pub(crate) reaches_defender: bool,
}

impl DamageResult {
    fn from_damage(damage: u32) -> Self {
        let amount = DamageCounters::from_damage(damage);
        Self {
            amount,
            received: amount.0 > 0,
            reaches_defender: false,
        }
    }
}

/// ワザのダメージを受けるポケモンの、弱点と抵抗力。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Defender {
    pub(crate) weakness: Option<Weakness>,
    pub(crate) resistance: Option<Resistance>,
}

/// ダメージ計算の各手順に使う値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Steps<'a> {
    /// 1. 素点。
    base: u32,
    /// 2. ダメージを与えるポケモンが受けている効果の合計。
    attacker_effects: i32,
    /// 3〜4. ダメージを与えるポケモンのタイプと、受けるポケモンの弱点・抵抗力。計算しないなら `None`。
    weakness: Option<(&'a [EnergyType], Defender)>,
    /// 5. ダメージを受けるポケモンが受けている効果の合計。
    defender_effects: i32,
    /// 6. ワザのダメージを受けない。
    blocked: bool,
}

/// ガイドの 6 つの手順で、最終的なダメージを求める。0 以下での打ち切りは手順 1、2、4、5 にあり、
/// 打ち切ったら後の手順の加算も行わない（上級ガイド p.5〜6、18）。
fn calculate(steps: Steps<'_>) -> DamageResult {
    let none = DamageResult::default();
    // 1. 素点。「×」「−」で 0 以下になっていれば終える。
    let mut damage = i64::from(steps.base);
    if damage <= 0 {
        return none;
    }
    // 2. ダメージを与えるポケモンが受けている効果。
    damage += i64::from(steps.attacker_effects);
    if damage <= 0 {
        return none;
    }
    if let Some((types, defender)) = steps.weakness {
        // 3. 弱点。ガイドはこの手順に 0 以下での打ち切りを書いていない。
        if let Some(weakness) = defender.weakness
            && types.contains(&weakness.energy_type)
        {
            damage = match weakness.modifier {
                WeaknessModifier::Times(n) => damage.saturating_mul(i64::from(n)),
                WeaknessModifier::Plus(n) => damage.saturating_add(i64::from(n)),
            };
        }
        // 4. 抵抗力。
        if let Some(resistance) = defender.resistance
            && types.contains(&resistance.energy_type)
        {
            damage -= i64::from(resistance.minus);
            if damage <= 0 {
                return none;
            }
        }
    }
    // 5. ダメージを受けるポケモンが受けている効果。
    damage += i64::from(steps.defender_effects);
    if damage <= 0 {
        return none;
    }
    // 6. ワザのダメージを受けないなら 0。
    if steps.blocked {
        return none;
    }
    DamageResult::from_damage(u32::try_from(damage).unwrap_or(u32::MAX))
}

/// ダメージを与える、ワザを使ったポケモン。
pub(crate) struct Attacking<'a> {
    /// 場にいれば、いちばん上のカードと派生値。
    on_field: Option<(CardIdx, &'a PokemonDerived)>,
    player: PlayerId,
    traits: AttackerTraits<'a>,
    /// ワザを使い始めたときの HP。無ければ今の値で見る。
    hp_at_start: Option<AttackerHp>,
}

impl<'a> Attacking<'a> {
    /// 場のポケモン `attacker`（いちばん上のカード）。
    ///
    /// # Errors
    ///
    /// `attacker` が場のポケモンでない：[`ZoneError::NotInPlay`]
    pub(crate) fn new(
        state: &'a GameState,
        derived: &'a Derived,
        attacker: CardIdx,
    ) -> Result<Self, ZoneError> {
        let gone = ZoneError::NotInPlay(attacker);
        let at = state.find_pokemon(attacker).ok_or(gone)?;
        let values = derived.pokemon(attacker).ok_or(gone)?;
        Ok(Self {
            on_field: Some((attacker, values)),
            player: at.player,
            traits: attacker_traits(state, derived, attacker, None).ok_or(gone)?,
            hp_at_start: None,
        })
    }

    /// このワザの効果で場を離れたポケモン（「自分の山札にもどして切る。…なら、●ダメージ」）。カードに書かれている値で
    /// 見て、受けていた効果とついていたカードの効果は働かない。タイプは [`printed_types`] を渡す。
    ///
    /// `card` がポケモンでなければ `None`。
    pub(crate) fn departed(
        state: &'a GameState,
        card: CardIdx,
        types: &'a [EnergyType],
        energy: Option<AttackerEnergy>,
    ) -> Option<Self> {
        let instance = state.card(card)?;
        let id = instance.id();
        let catalog = state.catalog();
        let stats = catalog.pokemon(id)?;
        Some(Self {
            on_field: None,
            player: instance.owner(),
            traits: AttackerTraits {
                catalog,
                card: id,
                stage: catalog.stage(id),
                types,
                tags: stats.tags,
                has_ability: !catalog.abilities(id).is_empty()
                    || energy.is_some_and(|energy| energy.inherits_ability),
                has_special_energy: energy.is_some_and(|energy| energy.special),
                energies: energy.map_or(0, |energy| energy.units),
                remaining_hp: u32::from(stats.hp.0),
                conditions: &SpecialConditions::NONE,
                uses_gx_attack: false,
            },
            hp_at_start: None,
        })
    }

    /// 使っているワザが GX ワザなら `is_gx` を立てる。
    pub(crate) fn using_gx_attack(mut self, is_gx: bool) -> Self {
        self.traits.uses_gx_attack = is_gx;
        self
    }

    /// ワザを使い始めたときの HP を `hp` にする。
    pub(crate) fn starting_at(mut self, hp: Option<AttackerHp>) -> Self {
        self.hp_at_start = hp;
        self
    }

    /// ワザを使い始めたとき、ダメカンがのっていて、残り HP が `most` 以下だったか。
    fn started_hurt(&self, state: &GameState, derived: &Derived, most: Hp) -> bool {
        let now = || AttackerHp::now(state, derived, self.on_field?.0);
        let hp = self.hp_at_start.or_else(now);
        hp.is_some_and(|hp| hp.damaged && hp.remaining <= u32::from(most.0))
    }

    /// 場にいれば、派生値。
    fn values(&self) -> Option<&'a PokemonDerived> {
        self.on_field.map(|(_, values)| values)
    }
}

/// ポケモン `card` の、カードに書かれているタイプ。
pub(crate) fn printed_types(state: &GameState, card: CardIdx) -> Option<SmallVec<[EnergyType; 2]>> {
    let id = state.card(card)?.id();
    Some(state.catalog().pokemon(id)?.types.iter().collect())
}

/// ポケモン `attacker` のワザで、素点 `base` のダメージを `spec` のとおりに `target` へ与えるときの
/// 結果。状態は変えない。派生値 `derived` は、計算する時点の盤面のもの。
///
/// ダメージを与えるポケモンが 2 つのタイプを持つときは、どちらかが一致すれば弱点・抵抗力を
/// 計算する（公式 Q&A のエンテイ&ライコウLEGEND。docs/design-effects.md 3.2）。
///
/// `less` は、コインで減らすことになったダメージの大きさ
/// （[`ContinuousEffect::LessAttackDamageOnHeads`](crate::catalog::ContinuousEffect::LessAttackDamageOnHeads)）。
///
/// # Errors
///
/// `target` が場のポケモンでない：[`ZoneError::NotInPlay`]
pub(crate) fn attack_damage(
    state: &GameState,
    derived: &Derived,
    attacker: &Attacking<'_>,
    target: CardIdx,
    base: u32,
    less: i32,
    spec: &DamageSpec,
) -> Result<DamageResult, ZoneError> {
    let (user, traits) = (attacker.player, attacker.traits);
    let at = state
        .find_pokemon(target)
        .ok_or(ZoneError::NotInPlay(target))?;
    let defender_values = derived
        .pokemon(target)
        .ok_or(ZoneError::NotInPlay(target))?;
    let calculates_weakness = match spec.weakness {
        WeaknessRule::ActiveOnly | WeaknessRule::NoWeakness | WeaknessRule::NoResistance => {
            at.zone == Zone::Active
                || at.player != user
                    && (attacker.values()).is_some_and(PokemonDerived::calculates_weakness_on_bench)
        }
        WeaknessRule::Always => true,
        WeaknessRule::Never => false,
    };
    let weakness = calculates_weakness.then(|| {
        let defender = Defender {
            weakness: defender_values.calculated_weakness().filter(|_| {
                spec.weakness != WeaknessRule::NoWeakness
                    && !(attacker.values()).is_some_and(PokemonDerived::ignores_weakness)
            }),
            resistance: defender_values
                .resistance()
                .filter(|_| {
                    spec.weakness != WeaknessRule::NoResistance
                        && !(attacker.values()).is_some_and(PokemonDerived::ignores_resistance)
                })
                .map(|r| resistance_for(state, r)),
        };
        (traits.types, defender)
    });
    // 修正は、加算か減算かではなく、どちらのポケモンが受けている効果かで手順を分ける（p.19〜20）。
    // 「相手のポケモンから」の条件は、自分のポケモンへのダメージでは働かない（p.23）。
    let active = at.zone == Zone::Active;
    let receiver_tags = pokemon_tags(state, derived, target);
    let receiver_evolved = state
        .card(target)
        .and_then(|card| state.catalog().stage(card.id()))
        .is_some_and(Stage::is_evolved);
    let receives = |receiver: DamageReceiver| match receiver {
        DamageReceiver::WithTag(tag) => receiver_tags.contains(tag),
        DamageReceiver::OfType(wanted) => defender_values.types().contains(&wanted),
        DamageReceiver::OfAttackersWeakness => attacker
            .values()
            .and_then(PokemonDerived::weakness)
            .is_some_and(|weakness| defender_values.types().contains(&weakness.energy_type)),
    };
    let total = |holder: CardIdx, step: ModifierStep| {
        derived
            .damage_modifiers()
            .iter()
            .filter(|m| {
                m.holder == holder
                    && m.step == step
                    && m.when.holds(user, at.player)
                    && match m.to {
                        Position::Any => true,
                        Position::Active => active,
                        Position::Bench => at.zone == Zone::Bench,
                    }
                    && (receiver_evolved || !m.receiver_evolved)
                    && (!m.receiver_with_ability || defender_values.abilities_active())
                    && m.receiver.is_none_or(receives)
                    && m.from.is_none_or(|from| from.matches(traits))
                    && (m.user_hurt_to)
                        .is_none_or(|most| attacker.started_hurt(state, derived, most))
            })
            .fold(0_i32, |sum, m| sum.saturating_add(m.amount))
    };
    let ignores_effects = ignores_effects(attacker, spec, at);
    let (defender_effects, blocked) = if ignores_effects {
        (0, false)
    } else {
        (
            total(target, ModifierStep::Defender).saturating_sub(less),
            defender_values.blocks_attack_damage(user, at.player)
                || defender_values.blocks_attack_damage_from(traits, user, at.player)
                || (defender_values.no_damage_from_own_attacks()
                    && attacker.on_field.is_some_and(|(card, _)| card == target)),
        )
    };
    let steps = Steps {
        base,
        attacker_effects: (attacker.on_field)
            .map_or(0, |(card, _)| total(card, ModifierStep::Attacker)),
        weakness,
        defender_effects,
        blocked,
    };
    let result = calculate(steps);
    let damage = u32::from(result.amount.0).saturating_mul(10);
    if !ignores_effects && defender_values.blocks_damage_of(damage, user, at.player) {
        return Ok(DamageResult::default());
    }
    let before_defender = calculate(Steps {
        defender_effects: 0,
        ..steps
    });
    Ok(DamageResult {
        reaches_defender: before_defender.received,
        ..result
    })
}

/// `attacker` のワザのダメージを受けた場の `target` の、働いたらトラッシュするどうぐ。
pub(crate) fn used_up_tools(
    state: &GameState,
    derived: &Derived,
    attacker: &Attacking<'_>,
    target: CardIdx,
) -> Vec<CardIdx> {
    let at = state.find_pokemon(target);
    let used_up = |modifier: &DamageModifier| {
        modifier.used_up.filter(|_| {
            modifier.holder == target
                && at.is_some_and(|at| modifier.when.holds(attacker.player, at.player))
                && (modifier.from).is_none_or(|from| from.matches(attacker.traits))
        })
    };
    let modifiers = derived.damage_modifiers().iter();
    modifiers.filter_map(used_up).collect()
}

/// ワザを使い始めたときの、ワザを使うポケモンの HP。ワザの途中で自分にのせたダメカンは、「残りHPが●●以下なら」に
/// 数えない（公式 Q&A のハッスルベルトとユキメノコ「うらみのといき」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttackerHp {
    remaining: u32,
    /// ダメカンがのっているか。
    damaged: bool,
}

impl AttackerHp {
    /// 場のポケモン `attacker`（いちばん上のカード）の今の HP。場にいなければ `None`。
    pub(crate) fn now(state: &GameState, derived: &Derived, attacker: CardIdx) -> Option<Self> {
        let at = state.find_pokemon(attacker)?;
        let (_, pokemon) = state.zones(at.player).find_pokemon(attacker)?;
        let counters = pokemon.damage_counters();
        let max_hp = derived.pokemon(attacker)?.max_hp()?;
        Some(Self {
            remaining: u32::from(max_hp.0).saturating_sub(counters.damage()),
            damaged: counters.0 > 0,
        })
    }
}

/// カード `attacker` が前に使ったワザの、場のポケモン全員にかかる効果を、`owner` のポケモンが、今、自分だけに働く
/// 効果で受けないか。`values` は、そのポケモンの派生値。
pub(crate) fn guards_itself_later(
    state: &GameState,
    values: &PokemonDerived,
    owner: PlayerId,
    attacker: CardIdx,
    by_gx_attack: bool,
) -> bool {
    let Some(user) = state.card(attacker).map(CardInstance::owner) else {
        return false;
    };
    let derived = state.derived();
    let blocks = |traits: AttackerTraits<'_>| {
        let traits = AttackerTraits {
            uses_gx_attack: by_gx_attack,
            ..traits
        };
        values.guards_itself_from_attack_of(traits, user, owner)
    };
    if let Some(traits) = attacker_traits(state, derived, attacker, None) {
        return blocks(traits);
    }
    let types = printed_types(state, attacker).unwrap_or_default();
    Attacking::departed(state, attacker, &types, None).is_some_and(|user| blocks(user.traits))
}

/// ワザのダメージを計算するときの、ワザを使うポケモンのエネルギー。ダメージのあとにトラッシュしたりつけたり
/// しても、続く効果を受けるかは、この値で判定する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttackerEnergy {
    /// 特殊エネルギーがついているか。
    special: bool,
    /// ついているエネルギーの個数。
    units: u32,
    /// BREAK進化ポケモンが、特性を引きついでいるか。場を離れると、引きつぐカードが分からなくなる。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    inherits_ability: bool,
}

impl AttackerEnergy {
    /// 場のポケモン `attacker`（いちばん上のカード）の今のエネルギー。場にいなければ `None`。
    pub(crate) fn now(state: &GameState, derived: &Derived, attacker: CardIdx) -> Option<Self> {
        let at = state.find_pokemon(attacker)?;
        let (_, pokemon) = state.zones(at.player).find_pokemon(attacker)?;
        Some(Self {
            special: has_special_energy(state, pokemon),
            units: derived.pokemon(attacker)?.energy().total(),
            inherits_ability: inherits_ability(state, pokemon),
        })
    }
}

fn inherits_ability(state: &GameState, pokemon: &FieldPokemon) -> bool {
    let inherited = state
        .inherited_card(pokemon)
        .and_then(|card| state.card(card));
    inherited.is_some_and(|card| !state.catalog().abilities(card.id()).is_empty())
}

/// ワザを使った場のポケモン `attacker`（いちばん上のカード）の、種類の判定に使う値。場にいなければ `None`。
/// エネルギーは `energy` で見る。無ければ今の値で見る。
pub(crate) fn attacker_traits<'a>(
    state: &'a GameState,
    derived: &'a Derived,
    attacker: CardIdx,
    energy: Option<AttackerEnergy>,
) -> Option<AttackerTraits<'a>> {
    let energy = energy.or_else(|| AttackerEnergy::now(state, derived, attacker))?;
    let values = derived.pokemon(attacker)?;
    let at = state.find_pokemon(attacker)?;
    let (_, pokemon) = state.zones(at.player).find_pokemon(attacker)?;
    let card = state.card(attacker)?.id();
    let catalog = state.catalog();
    Some(AttackerTraits {
        stage: catalog.stage(card),
        catalog,
        card,
        types: values.types(),
        tags: pokemon_tags(state, derived, attacker),
        has_ability: values.abilities_active(),
        has_special_energy: energy.special,
        energies: energy.units,
        remaining_hp: values.max_hp().map_or(0, |hp| {
            u32::from(hp.0).saturating_sub(pokemon.damage_counters().damage())
        }),
        conditions: pokemon.conditions(),
        uses_gx_attack: false,
    })
}

/// `attacker` のワザのダメージが、場の `target` にかかっている効果を計算しないか。
pub(crate) fn ignores_effects_of(
    state: &GameState,
    attacker: &Attacking<'_>,
    target: CardIdx,
    spec: &DamageSpec,
) -> bool {
    let at = state.find_pokemon(target);
    at.is_some_and(|at| ignores_effects(attacker, spec, at))
}

/// `attacker` のワザのダメージが、`at` のポケモンにかかっている効果を計算しないか。
fn ignores_effects(attacker: &Attacking<'_>, spec: &DamageSpec, at: Location) -> bool {
    let ignores = PokemonDerived::ignores_opponents_active_effects;
    spec.ignores_effects
        || (attacker.values().is_some_and(ignores)
            && at.zone == Zone::Active
            && attacker.player != at.player)
}

/// `pokemon` に、特殊エネルギーがついているか。
fn has_special_energy(state: &GameState, pokemon: &FieldPokemon) -> bool {
    let mut energies = pokemon.energies().iter();
    energies.any(|&energy| {
        state
            .card(energy)
            .and_then(|card| state.catalog().kind_attached(card.id()))
            == Some(CardKind::SpecialEnergy)
    })
}

/// 場のポケモン `pokemon`（いちばん上のカード）のタグ。
pub(crate) fn pokemon_tags(state: &GameState, derived: &Derived, pokemon: CardIdx) -> CardTags {
    let printed = state
        .card(pokemon)
        .and_then(|card| state.catalog().pokemon(card.id()))
        .map(|stats| stats.tags)
        .unwrap_or_default();
    let added = derived.pokemon(pokemon).and_then(PokemonDerived::added_tag);
    added.map_or(printed, |tag| printed.with(tag))
}

/// 計算に使う抵抗力。互換モードでは、C++ 版と同じく値を −30 に固定する（docs/design.md 7 章「抵抗力」）。
fn resistance_for(state: &GameState, printed: Resistance) -> Resistance {
    match state.config().rules {
        RuleSet::Official => printed,
        RuleSet::CabtCompatible => Resistance {
            minus: CABT_RESISTANCE,
            ..printed
        },
    }
}

/// C++ 版が抵抗力に使う固定の値。
const CABT_RESISTANCE: u16 = 30;

#[cfg(test)]
mod tests {
    use super::*;

    const FIRE: EnergyType = EnergyType::Fire;
    const WATER: EnergyType = EnergyType::Water;
    const GRASS: EnergyType = EnergyType::Grass;

    fn weak(energy_type: EnergyType, modifier: WeaknessModifier) -> Option<Weakness> {
        Some(Weakness {
            energy_type,
            modifier,
        })
    }

    fn resist(energy_type: EnergyType, minus: u16) -> Option<Resistance> {
        Some(Resistance { energy_type, minus })
    }

    fn defender(weakness: Option<Weakness>, resistance: Option<Resistance>) -> Defender {
        Defender {
            weakness,
            resistance,
        }
    }

    const PLAIN: Defender = Defender {
        weakness: None,
        resistance: None,
    };

    /// 素点 `base` で、タイプ `types` のポケモンが `target` に与えるときの手順。効果は無い。
    fn steps(base: u32, types: &[EnergyType], target: Defender) -> Steps<'_> {
        Steps {
            base,
            attacker_effects: 0,
            weakness: Some((types, target)),
            defender_effects: 0,
            blocked: false,
        }
    }

    /// 弱点・抵抗力だけを計算したときのダメカン。
    fn counters(base: u32, types: &[EnergyType], target: Defender) -> DamageCounters {
        calculate(steps(base, types, target)).amount
    }

    #[test]
    fn printed_damage_becomes_counters_of_ten() {
        // 上級ガイド p.5〜6：素点がそのまま最終的なダメージになり、10 ダメージで 1 個のせる。
        assert_eq!(counters(30, &[FIRE], PLAIN), DamageCounters(3));
        assert_eq!(counters(10, &[FIRE], PLAIN), DamageCounters(1));
    }

    #[test]
    fn zero_damage_puts_no_counters() {
        // 上級ガイド p.5 の 1.：ダメージが 0 ならそこで終える。弱点があっても計算しない。
        let fire_weak = defender(weak(FIRE, WeaknessModifier::Plus(20)), None);
        assert_eq!(counters(0, &[FIRE], fire_weak), DamageCounters(0));
    }

    #[test]
    fn weakness_uses_the_value_on_the_card() {
        // 上級ガイド p.6 の 3.：弱点の右の数字で計算する。
        let times2 = defender(weak(FIRE, WeaknessModifier::Times(2)), None);
        assert_eq!(counters(30, &[FIRE], times2), DamageCounters(6));
        let plus20 = defender(weak(FIRE, WeaknessModifier::Plus(20)), None);
        assert_eq!(counters(30, &[FIRE], plus20), DamageCounters(5));
        // タイプが違えば計算しない。
        assert_eq!(counters(30, &[WATER], times2), DamageCounters(3));
    }

    #[test]
    fn resistance_uses_the_value_on_the_card() {
        // 上級ガイド p.6 の 4.：抵抗力の右の数字で計算する。C++ 版は −30 に固定（design.md 7 章「抵抗力」）。
        let minus20 = defender(None, resist(FIRE, 20));
        assert_eq!(counters(50, &[FIRE], minus20), DamageCounters(3));
        let minus30 = defender(None, resist(FIRE, 30));
        assert_eq!(counters(50, &[FIRE], minus30), DamageCounters(2));
        assert_eq!(counters(50, &[WATER], minus30), DamageCounters(5));
    }

    #[test]
    fn resistance_down_to_zero_or_below_ends_the_calculation() {
        // 上級ガイド p.6 の 4.：抵抗力で 0 またはマイナスになったら、そこで終える。
        let minus30 = defender(None, resist(FIRE, 30));
        assert_eq!(counters(30, &[FIRE], minus30), DamageCounters(0));
        assert_eq!(counters(20, &[FIRE], minus30), DamageCounters(0));
        assert_eq!(counters(40, &[FIRE], minus30), DamageCounters(1));
        // 打ち切ったら、手順 5 の加算も行わない。
        let cut = Steps {
            defender_effects: 50,
            ..steps(30, &[FIRE], minus30)
        };
        assert_eq!(calculate(cut), DamageResult::default());
    }

    #[test]
    fn weakness_is_applied_before_resistance() {
        // 上級ガイド p.6：3. 弱点、4. 抵抗力の順。20 × 2 − 30 = 10。
        // 逆の順なら 20 − 30 で打ち切りになる。
        let both = defender(weak(FIRE, WeaknessModifier::Times(2)), resist(WATER, 30));
        assert_eq!(counters(20, &[FIRE, WATER], both), DamageCounters(1));
    }

    #[test]
    fn weakness_to_zero_is_not_cut_off() {
        // 上級ガイド p.6 の 3.：弱点には打ち切りの記述が無い。0 のまま手順 5 に進む。
        let times0 = defender(weak(FIRE, WeaknessModifier::Times(0)), None);
        assert_eq!(counters(30, &[FIRE], times0), DamageCounters(0));
        let plus = Steps {
            defender_effects: 20,
            ..steps(30, &[FIRE], times0)
        };
        assert_eq!(calculate(plus).amount, DamageCounters(2));
    }

    #[test]
    fn either_of_two_types_matches_weakness_and_resistance() {
        // 公式 Q&A のエンテイ&ライコウLEGEND：2 つのタイプのどちらかが一致すれば計算する。
        let times2 = defender(weak(WATER, WeaknessModifier::Times(2)), None);
        assert_eq!(counters(30, &[FIRE, WATER], times2), DamageCounters(6));
        let minus30 = defender(None, resist(WATER, 30));
        assert_eq!(counters(50, &[FIRE, WATER], minus30), DamageCounters(2));
        assert_eq!(counters(50, &[FIRE, GRASS], minus30), DamageCounters(5));
    }

    #[test]
    fn the_six_steps_run_in_the_guide_order() {
        // 上級ガイド p.5〜6：素点、与える側の効果、弱点、抵抗力、受ける側の効果、受けない効果の順。
        // (30 + 20) × 2 − 30 − 20 = 50。与える側の効果を弱点のあとにすると 60、受ける側の効果を
        // 弱点の前にすると 30 になる。
        let target = defender(weak(FIRE, WeaknessModifier::Times(2)), resist(FIRE, 30));
        let all = Steps {
            attacker_effects: 20,
            defender_effects: -20,
            ..steps(30, &[FIRE], target)
        };
        assert_eq!(calculate(all).amount, DamageCounters(5));
        // 6. 受けない効果は最後に 0 にする。
        let blocked = Steps {
            blocked: true,
            ..all
        };
        assert_eq!(calculate(blocked), DamageResult::default());
    }

    #[test]
    fn zero_base_ends_before_the_attackers_bonus() {
        // 上級ガイド p.5、18：「×」「−」で素点が 0 以下になったら終え、与える側の「+30」も加えない。
        let bonus = Steps {
            attacker_effects: 30,
            ..steps(0, &[FIRE], PLAIN)
        };
        assert_eq!(calculate(bonus), DamageResult::default());
    }

    #[test]
    fn attacker_and_defender_effects_down_to_zero_end_the_calculation() {
        // 上級ガイド p.5〜6 の 2. と 5.：0 以下になったら終える。打ち切ったら後の加算も行わない。
        let attacker = Steps {
            attacker_effects: -30,
            defender_effects: 50,
            ..steps(30, &[FIRE], PLAIN)
        };
        assert_eq!(calculate(attacker), DamageResult::default());
        let defender = Steps {
            defender_effects: -40,
            ..steps(30, &[FIRE], PLAIN)
        };
        assert_eq!(calculate(defender), DamageResult::default());
    }

    #[test]
    fn bench_damage_skips_weakness_and_resistance() {
        // 上級ガイド p.22：ベンチへのダメージは弱点・抵抗力を計算しない。
        let no_weakness = Steps {
            weakness: None,
            ..steps(30, &[FIRE], PLAIN)
        };
        assert_eq!(calculate(no_weakness).amount, DamageCounters(3));
    }

    #[test]
    fn damage_is_received_only_when_ten_or_more() {
        // 上級ガイド p.51：「ワザのダメージを受けたとき」は 10 以上のダメージを受けたとき。
        assert!(calculate(steps(10, &[FIRE], PLAIN)).received);
        assert!(!calculate(steps(5, &[FIRE], PLAIN)).received);
        let reduced = Steps {
            defender_effects: -30,
            ..steps(30, &[FIRE], PLAIN)
        };
        assert!(!calculate(reduced).received);
    }

    #[test]
    fn counters_knock_out_at_max_hp() {
        // 上級ガイド p.5 の 7.：残り HP がなくなったポケモンはきぜつする。
        assert!(!DamageCounters(5).knocks_out(Hp(60)));
        assert!(DamageCounters(6).knocks_out(Hp(60)));
        assert!(DamageCounters(7).knocks_out(Hp(60)));
    }

    #[test]
    fn huge_damage_saturates() {
        let times = defender(weak(FIRE, WeaknessModifier::Times(u16::MAX)), None);
        assert_eq!(counters(u32::MAX, &[FIRE], times), DamageCounters(u16::MAX));
        assert_eq!(
            DamageCounters(u16::MAX).saturating_add(DamageCounters(1)),
            DamageCounters(u16::MAX)
        );
    }
}
