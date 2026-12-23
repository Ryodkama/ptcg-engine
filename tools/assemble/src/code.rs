//! 組み立てた部品を、同じ値を作る Rust のコードにする（docs/design-cards.md 10.5）。
//!
//! 値からコードを作るので、句の型の部品の作り方を 2 か所に書かない。差分で読めるように、engine の
//! 部品の関数（[`Effect::search_deck`] など）で作れる形は、その呼び出しに戻す。戻すときは、関数が
//! 同じ値を作ることを等しさで確かめる。整形は rustfmt に任せる。

use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ptcg_cards::parts::{AttackText, TextPart, normalize};
use ptcg_engine::{
    AttackIndex, AttackerKind, CardFilter, CardSource, CardZone, Cond, ConditionImmunity,
    ContinuousEffect, DamageSpec, Destination, Effect, EnergyFilter, Expr, FieldFilter, Flips,
    KnockOutCondition, PlayerSpec, PokemonFilter, PokemonGroup, Recipients, Selection, TagFilter,
    Target, Var, WeaknessRule,
};

/// コードが使う名前。生成するファイルの `use` にする。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Uses {
    /// `ptcg_engine` の型。
    pub(crate) engine: BTreeSet<&'static str>,
    /// `crate::registry` のワザの部品。
    pub(crate) registry: BTreeSet<&'static str>,
    /// 生成したファイルの親（`crate::generated`）の短い書き方。
    pub(crate) helpers: BTreeSet<&'static str>,
}

/// コードにできなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CodeError {
    /// 句の型がまだ作らない値なので、書き方を決めていない。
    Unsupported(String),
    /// ワザの並び順に当たる名前が、効果文に無い。
    UnnamedAttack(AttackIndex),
    /// 部品が 1 つも無い。
    Empty,
}

impl fmt::Display for CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodeError::Unsupported(value) => write!(f, "コードの書き方が無い値 {value}"),
            CodeError::UnnamedAttack(index) => {
                write!(f, "{} 番目のワザの名前が効果文に無い", index.0)
            }
            CodeError::Empty => f.write_str("部品が無い"),
        }
    }
}

type Code = Result<String, CodeError>;

/// 1 つの効果文の部品をコードにする。
#[derive(Debug)]
pub(crate) struct Writer<'a> {
    /// 登録の鍵の `{card_name}` に当たる名前。現れた順。
    names: &'a [String],
    /// 効果文を持つポケモンのワザの名前。並び順どおり。
    attacks: &'a [String],
    uses: Uses,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(names: &'a [String], attacks: &'a [String]) -> Self {
        Self {
            names,
            attacks,
            uses: Uses::default(),
        }
    }

    /// 書いたコードが使う名前。
    pub(crate) fn into_uses(self) -> Uses {
        self.uses
    }

    /// `text` と同じ値を作る式。型の値を使うときは `p` から引く。
    pub(crate) fn attack_text(&mut self, text: &AttackText) -> Code {
        let mut code = String::new();
        for part in text.parts() {
            let part = self.part(part)?;
            if code.is_empty() {
                code = part;
            } else {
                code = format!("{code}.and({part})");
            }
        }
        if code.is_empty() {
            return Err(CodeError::Empty);
        }
        Ok(code)
    }

    fn part(&mut self, part: TextPart<'_>) -> Code {
        Ok(match part {
            TextPart::BeforeDamage(e) => {
                format!("{}({})", self.registry("before_damage"), self.effect(e)?)
            }
            TextPart::Bonus(e) => {
                format!("{}({})", self.registry("bonus_damage"), self.expr(e)?)
            }
            TextPart::Times(e) => {
                format!("{}({})", self.registry("times_damage"), self.expr(e)?)
            }
            TextPart::Minus(e) => {
                format!("{}({})", self.registry("minus_damage"), self.expr(e)?)
            }
            TextPart::AlsoDamage(spec) => {
                if *spec != DamageSpec::new(spec.target, spec.base.clone()) {
                    return Err(unsupported(spec));
                }
                let target = self.target(spec.target);
                if let Expr::Const(amount) = spec.base {
                    format!("{}({target}, {amount})", self.registry("also_damage"))
                } else {
                    let amount = self.expr(&spec.base)?;
                    format!("{}({target}, {amount})", self.registry("also_damage_by"))
                }
            }
            TextPart::Weakness(WeaknessRule::Never) => {
                format!("{}()", self.registry("without_weakness"))
            }
            TextPart::Weakness(
                rule @ (WeaknessRule::ActiveOnly
                | WeaknessRule::NoWeakness
                | WeaknessRule::NoResistance
                | WeaknessRule::Always),
            ) => format!(
                "{}({})",
                self.registry("damage_weakness"),
                self.name("WeaknessRule", &rule)
            ),
            TextPart::IgnoringEffects => format!("{}()", self.registry("ignoring_effects")),
            TextPart::Effects(e) => {
                format!("{}({})", self.registry("effects"), self.effect(e)?)
            }
        })
    }

    fn effect(&mut self, effect: &Effect) -> Code {
        if let Some(call) = Call::of(effect) {
            return self.call(&call);
        }
        self.engine("Effect");
        Ok(match effect {
            Effect::Seq(effects) => {
                let effects = effects
                    .iter()
                    .map(|e| self.effect(e))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("Effect::seq([{}])", effects.join(", "))
            }
            Effect::If {
                cond,
                then,
                otherwise: None,
            } => format!("Effect::when({}, {})", self.cond(cond)?, self.effect(then)?),
            Effect::Optional {
                chooser: PlayerSpec::You,
                effect,
            } => format!("{}({})", self.helper("optional"), self.effect(effect)?),
            Effect::AndThen { first, then } => {
                format!("{}.and_then({})", self.effect(first)?, self.effect(then)?)
            }
            Effect::FlipCoins { flips, store } => {
                self.engine("Flips");
                let flips = match flips {
                    Flips::Times(count) => format!("Flips::Times({})", self.expr(count)?),
                    Flips::UntilTails => "Flips::UntilTails".to_owned(),
                };
                let store = self.var(*store);
                format!("Effect::FlipCoins {{ flips: {flips}, store: {store} }}")
            }
            Effect::ChooseCards {
                chooser,
                from,
                filter,
                selection,
                store,
            } => format!(
                "Effect::ChooseCards {{ chooser: {}, from: {}, filter: {}, selection: {}, store: {} }}",
                self.name("PlayerSpec", chooser),
                self.source(*from),
                self.card_filter(filter)?,
                self.selection(selection)?,
                self.var(*store)
            ),
            Effect::CollectCards {
                from,
                filter,
                store,
            } => format!(
                "Effect::CollectCards {{ from: {}, filter: {}, store: {} }}",
                self.source(*from),
                self.card_filter(filter)?,
                self.var(*store)
            ),
            Effect::ChoosePokemon {
                chooser,
                from,
                filter,
                selection,
                store,
            } => format!(
                "Effect::ChoosePokemon {{ chooser: {}, from: {}, filter: {}, selection: {}, store: {} }}",
                self.name("PlayerSpec", chooser),
                self.group(*from),
                self.pokemon_filter(*filter)?,
                self.selection(selection)?,
                self.var(*store)
            ),
            Effect::MoveCards { cards, to } => format!(
                "Effect::MoveCards {{ cards: {}, to: {} }}",
                self.var(*cards),
                self.name("Destination", to)
            ),
            Effect::Draw { player, count } => format!(
                "Effect::Draw {{ player: {}, count: {} }}",
                self.name("PlayerSpec", player),
                self.expr(count)?
            ),
            Effect::DiscardDeckTop {
                player,
                count,
                store,
            } => format!(
                "Effect::DiscardDeckTop {{ player: {}, count: {}, store: {} }}",
                self.name("PlayerSpec", player),
                self.expr(count)?,
                self.var(*store)
            ),
            Effect::ShuffleDeck { player } => format!(
                "Effect::ShuffleDeck {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::ShuffleHandIntoDeck { player } => format!(
                "Effect::ShuffleHandIntoDeck {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::CollectPokemon { target, store } => format!(
                "Effect::CollectPokemon {{ target: {}, store: {} }}",
                self.target(*target),
                self.var(*store)
            ),
            Effect::PickUnseen {
                player,
                count,
                store,
            } => format!(
                "Effect::PickUnseen {{ player: {}, count: {}, store: {} }}",
                self.name("PlayerSpec", player),
                self.expr(count)?,
                self.var(*store)
            ),
            Effect::Reveal { cards } => {
                format!("Effect::Reveal {{ cards: {} }}", self.var(*cards))
            }
            Effect::RecoverConditions { target } => format!(
                "Effect::RecoverConditions {{ target: {} }}",
                self.target(*target)
            ),
            Effect::Damage(spec) if *spec == DamageSpec::new(spec.target, spec.base.clone()) => {
                self.engine("DamageSpec");
                format!(
                    "Effect::Damage(DamageSpec::new({}, {}))",
                    self.target(spec.target),
                    self.expr(&spec.base)?
                )
            }
            Effect::PlaceDamageCounters { target, count } => format!(
                "Effect::PlaceDamageCounters {{ target: {}, count: {} }}",
                self.target(*target),
                self.expr(count)?
            ),
            Effect::Heal { target, amount } => format!(
                "Effect::Heal {{ target: {}, amount: {} }}",
                self.target(*target),
                self.expr(amount)?
            ),
            Effect::FailAttack => "Effect::FailAttack".to_owned(),
            Effect::AttachEnergy { cards, to } => format!(
                "Effect::AttachEnergy {{ cards: {}, to: {} }}",
                self.var(*cards),
                self.target(*to)
            ),
            Effect::ApplyContinuous {
                target,
                effect,
                duration,
            } => format!(
                "{}({}, {}, {})",
                self.helper("continuous"),
                self.target(*target),
                self.continuous(*effect)?,
                self.name("Duration", duration)
            ),
            Effect::ApplyContinuousToPlayer {
                player,
                recipients,
                effect,
                duration,
            } => format!(
                "Effect::ApplyContinuousToPlayer {{ player: {}, recipients: {}, effect: {}, duration: {} }}",
                self.name("PlayerSpec", player),
                self.recipients(*recipients),
                self.continuous(*effect)?,
                self.name("Duration", duration)
            ),
            Effect::ApplyCondition {
                target,
                condition,
                counters: None,
            } => format!(
                "Effect::apply_condition({}, {})",
                self.target(*target),
                self.name("SpecialCondition", condition)
            ),
            Effect::ApplyCondition {
                target,
                condition,
                counters: Some(counters),
            } => format!(
                "Effect::ApplyCondition {{ target: {}, condition: {}, counters: Some({counters}) }}",
                self.target(*target),
                self.name("SpecialCondition", condition)
            ),
            Effect::If {
                otherwise: Some(_), ..
            }
            | Effect::Optional {
                chooser: PlayerSpec::Opponent,
                ..
            }
            | Effect::ChooseOne { .. }
            | Effect::Repeat { .. }
            | Effect::FlipCoinForEach { .. }
            | Effect::LookAtDeckTop { .. }
            | Effect::LookAtDeckBottom { .. }
            | Effect::MoveCardsRevealed { .. }
            | Effect::ShuffleToDeckBottom { .. }
            | Effect::Clear(_)
            | Effect::RemoveDamageCounters { .. }
            | Effect::Switch { .. }
            | Effect::Damage(_)
            | Effect::Listen { .. }
            | Effect::Evolve { .. }
            | Effect::OrderForCoins { .. }
            | Effect::Custom(_) => return Err(unsupported(effect)),
        })
    }

    fn call(&mut self, call: &Call) -> Code {
        self.engine("Effect");
        Ok(match call {
            Call::SearchDeck {
                filter,
                selection,
                to,
                store,
                revealed,
            } => format!(
                "Effect::{}({}, {}, {}, {})",
                if *revealed {
                    "search_deck_revealed"
                } else {
                    "search_deck"
                },
                self.card_filter(filter)?,
                self.selection(selection)?,
                self.name("Destination", to),
                self.var(*store)
            ),
            Call::TakeCards {
                from,
                filter,
                selection,
                to,
                store,
            } => format!(
                "Effect::take_cards({}, {}, {}, {}, {})",
                self.name("CardZone", from),
                self.card_filter(filter)?,
                self.selection(selection)?,
                self.name("Destination", to),
                self.var(*store)
            ),
            Call::DiscardEnergy {
                target,
                selection,
                store,
            } => format!(
                "Effect::discard_energy({}, {}, {})",
                self.target(*target),
                self.selection(selection)?,
                self.var(*store)
            ),
            Call::Switch { name, store } => format!("Effect::{name}({})", self.var(*store)),
            Call::DistributeDamageCounters { from, count, store } => format!(
                "Effect::distribute_damage_counters({}, {}, {})",
                self.group(*from),
                self.expr(count)?,
                self.var(*store)
            ),
            Call::AttachFreely {
                chosen,
                to,
                card,
                pokemon,
            } => format!(
                "Effect::attach_freely({}, {}, {}, {})",
                self.var(*chosen),
                self.group(*to),
                self.var(*card),
                self.var(*pokemon)
            ),
        })
    }

    fn expr(&mut self, expr: &Expr) -> Code {
        let code = match expr {
            Expr::Const(value) => format!("{}({value})", self.helper("n")),
            Expr::Add(a, b) => self.pair("add", a, b)?,
            Expr::Sub(a, b) => self.pair("sub", a, b)?,
            Expr::Mul(a, b) => self.pair("mul", a, b)?,
            Expr::Min(a, b) => self.pair("min", a, b)?,
            Expr::Heads(var) => format!("Expr::Heads({})", self.var(*var)),
            Expr::Tails(var) => format!("Expr::Tails({})", self.var(*var)),
            Expr::CardsIn { player, zone } => format!(
                "Expr::CardsIn {{ player: {}, zone: {} }}",
                self.name("PlayerSpec", player),
                self.name("CardZone", zone)
            ),
            Expr::PokemonCount(target) => format!("Expr::PokemonCount({})", self.target(*target)),
            Expr::PrizesRemaining(player) => {
                format!("Expr::PrizesRemaining({})", self.name("PlayerSpec", player))
            }
            Expr::DamageCounters(target) => {
                format!("Expr::DamageCounters({})", self.target(*target))
            }
            Expr::Energies(target) => format!("Expr::Energies({})", self.target(*target)),
            Expr::EnergiesOf(target, energy) => format!(
                "Expr::EnergiesOf({}, {})",
                self.target(*target),
                self.name("EnergyType", energy)
            ),
            Expr::Count(var) => format!("Expr::Count({})", self.var(*var)),
            Expr::CountOf(var, filter) => format!(
                "Expr::CountOf({}, {})",
                self.var(*var),
                self.card_filter(filter)?
            ),
            Expr::CardsMatching { from, filter } => format!(
                "Expr::CardsMatching {{ from: {}, filter: {} }}",
                self.source(*from),
                self.card_filter(filter)?
            ),
            Expr::PokemonMatching { from, filter } => format!(
                "Expr::PokemonMatching {{ from: {}, filter: {} }}",
                self.group(*from),
                self.pokemon_filter(*filter)?
            ),
            Expr::RetreatCost(target) => format!("Expr::RetreatCost({})", self.target(*target)),
            Expr::Holds(cond) => format!("Expr::Holds(Box::new({}))", self.cond(cond)?),
            Expr::BenchRoom(_) => return Err(unsupported(expr)),
        };
        if code.starts_with("Expr::") {
            self.engine("Expr");
        }
        Ok(code)
    }

    fn pair(&mut self, name: &'static str, a: &Expr, b: &Expr) -> Code {
        let (a, b) = (self.expr(a)?, self.expr(b)?);
        Ok(format!("{}({a}, {b})", self.helper(name)))
    }

    fn cond(&mut self, cond: &Cond) -> Code {
        self.engine("Cond");
        if let Cond::Compare(Expr::Heads(coins), ..) = cond
            && *cond == Cond::heads(*coins)
        {
            return Ok(format!("Cond::heads({})", self.var(*coins)));
        }
        if let Cond::Compare(Expr::PokemonMatching { from, filter }, ..) = cond
            && *cond == Cond::has_pokemon(*from, *filter)
        {
            let from = self.group(*from);
            return Ok(format!(
                "Cond::has_pokemon({from}, {})",
                self.pokemon_filter(*filter)?
            ));
        }
        Ok(match cond {
            Cond::Not(inner) => format!("Cond::Not(Box::new({}))", self.cond(inner)?),
            Cond::Compare(a, cmp, b) => format!(
                "Cond::Compare({}, {}, {})",
                self.expr(a)?,
                self.name("Cmp", cmp),
                self.expr(b)?
            ),
            Cond::MovedFromBench(target) => {
                format!("Cond::MovedFromBench({})", self.target(*target))
            }
            Cond::Healed(target) => format!("Cond::Healed({})", self.target(*target)),
            Cond::InCondition(target, None) => {
                format!("Cond::InCondition({}, None)", self.target(*target))
            }
            Cond::InCondition(target, Some(condition)) => format!(
                "Cond::InCondition({}, Some({}))",
                self.target(*target),
                self.name("SpecialCondition", condition)
            ),
            Cond::Or(conds) => {
                let conds = conds
                    .iter()
                    .map(|cond| self.cond(cond))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("Cond::Or(vec![{}])", conds.join(", "))
            }
            Cond::And(_)
            | Cond::KnockedOutLastTurn(_)
            | Cond::FirstTurnOf(_)
            | Cond::Evolved(_)
            | Cond::IsActive(_)
            | Cond::UsedAbilityNamed(..) => return Err(unsupported(cond)),
        })
    }

    fn continuous(&mut self, effect: ContinuousEffect) -> Code {
        self.engine("ContinuousEffect");
        Ok(match effect {
            ContinuousEffect::Cannot(action) => {
                format!(
                    "ContinuousEffect::Cannot({})",
                    self.name("PokemonAction", &action)
                )
            }
            // 並び順はカードごとに違うので、読み込みのときに名前から引く。
            ContinuousEffect::CannotUseAttack(index) => {
                let name = self.attacks.get(usize::from(index.0));
                let position = name.and_then(|name| {
                    let name = normalize(name);
                    self.names.iter().position(|n| *n == name)
                });
                let position = position.ok_or(CodeError::UnnamedAttack(index))?;
                format!("ContinuousEffect::CannotUseAttack(p.attack({position})?)")
            }
            ContinuousEffect::NoAttackDamage(when) => format!(
                "ContinuousEffect::NoAttackDamage({})",
                self.name("DamageCondition", &when)
            ),
            ContinuousEffect::NoAttackDamageFrom(kind) => format!(
                "ContinuousEffect::NoAttackDamageFrom({})",
                self.attacker_kind(kind)
            ),
            ContinuousEffect::NoAttackDamageFromOpponents(kind) => format!(
                "ContinuousEffect::NoAttackDamageFromOpponents({})",
                self.attacker_kind(kind)
            ),
            ContinuousEffect::DamageToOpponentsActiveWithTag { amount, tag } => format!(
                "ContinuousEffect::DamageToOpponentsActiveWithTag {{ amount: {amount}, tag: {} }}",
                self.name("PokemonTag", &tag)
            ),
            ContinuousEffect::NoWeakness => "ContinuousEffect::NoWeakness".to_owned(),
            ContinuousEffect::IgnoresOpponentsActiveEffects => {
                "ContinuousEffect::IgnoresOpponentsActiveEffects".to_owned()
            }
            ContinuousEffect::NegateAbilities => "ContinuousEffect::NegateAbilities".to_owned(),
            ContinuousEffect::NegateTools => "ContinuousEffect::NegateTools".to_owned(),
            ContinuousEffect::NoRetreatCost => "ContinuousEffect::NoRetreatCost".to_owned(),
            ContinuousEffect::AddType(energy) => format!(
                "ContinuousEffect::AddType({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::MaxHp(more) => format!("ContinuousEffect::MaxHp({more})"),
            ContinuousEffect::RetreatCost(more) => format!("ContinuousEffect::RetreatCost({more})"),
            ContinuousEffect::NoTrainerEffects(kind) => format!(
                "ContinuousEffect::NoTrainerEffects({})",
                self.name("TrainerKind", &kind)
            ),
            ContinuousEffect::NoCondition(immunity) => {
                self.engine("ConditionImmunity");
                let immunity = match immunity {
                    ConditionImmunity::All => "ConditionImmunity::All".to_owned(),
                    ConditionImmunity::Only(condition) => format!(
                        "ConditionImmunity::Only({})",
                        self.name("SpecialCondition", &condition)
                    ),
                };
                format!("ContinuousEffect::NoCondition({immunity})")
            }
            ContinuousEffect::ConditionCounters { condition, change } => format!(
                "ContinuousEffect::ConditionCounters {{ condition: {}, change: {} }}",
                self.name("CounterCondition", &condition),
                self.name("CounterChange", &change)
            ),
            ContinuousEffect::SurviveAttack { full_hp, when } => format!(
                "ContinuousEffect::SurviveAttack {{ full_hp: {full_hp}, when: {} }}",
                self.name("DamageCondition", &when)
            ),
            ContinuousEffect::PrizesTaken { amount, when } => format!(
                "ContinuousEffect::PrizesTaken {{ amount: {amount}, when: {} }}",
                self.knock_out_condition(when)
            ),
            ContinuousEffect::AttackNeedsHeads => "ContinuousEffect::AttackNeedsHeads".to_owned(),
            ContinuousEffect::AttackCost(more) => format!("ContinuousEffect::AttackCost({more})"),
            ContinuousEffect::DamageToOpponentsActive(more) => {
                format!("ContinuousEffect::DamageToOpponentsActive({more})")
            }
            ContinuousEffect::NoAttackEffects(when) => format!(
                "ContinuousEffect::NoAttackEffects({})",
                self.name("DamageCondition", &when)
            ),
            ContinuousEffect::DamageTaken { amount, when } => format!(
                "ContinuousEffect::DamageTaken {{ amount: {amount}, when: {} }}",
                self.name("DamageCondition", &when)
            ),
            ContinuousEffect::DamageDealt { amount, when } => format!(
                "ContinuousEffect::DamageDealt {{ amount: {amount}, when: {} }}",
                self.name("DamageCondition", &when)
            ),
            ContinuousEffect::CannotPlay(kind) => format!(
                "ContinuousEffect::CannotPlay({})",
                self.name("TrainerKind", &kind)
            ),
            ContinuousEffect::NoResistance
            | ContinuousEffect::NoAttackCost
            | ContinuousEffect::Can(_)
            | ContinuousEffect::EvolveOnEnteredTurn(_)
            | ContinuousEffect::KnockedOutToHand(_)
            | ContinuousEffect::NoPrizesTaken(_)
            | ContinuousEffect::RetreatEnergyToHand => return Err(unsupported(&effect)),
        })
    }

    fn attacker_kind(&mut self, kind: AttackerKind) -> String {
        self.engine("AttackerKind");
        match kind {
            AttackerKind::Basic
            | AttackerKind::BasicExceptColorless
            | AttackerKind::Evolved
            | AttackerKind::WithAbility => self.name("AttackerKind", &kind),
            AttackerKind::OfType(energy) => {
                format!("AttackerKind::OfType({})", self.name("EnergyType", &energy))
            }
            AttackerKind::WithTag(tag) => {
                format!("AttackerKind::WithTag({})", self.name("PokemonTag", &tag))
            }
        }
    }

    fn knock_out_condition(&mut self, when: KnockOutCondition) -> String {
        self.engine("KnockOutCondition");
        match when {
            KnockOutCondition::Any => "KnockOutCondition::Any".to_owned(),
            KnockOutCondition::AttackDamage(when) => format!(
                "KnockOutCondition::AttackDamage({})",
                self.name("DamageCondition", &when)
            ),
        }
    }

    fn recipients(&mut self, recipients: Recipients) -> String {
        self.engine("Recipients");
        match recipients {
            Recipients::This => "Recipients::This".to_owned(),
            Recipients::Players(whose) => {
                format!("Recipients::Players({})", self.name("Whose", &whose))
            }
            Recipients::Field(filter) => {
                format!("Recipients::Field({})", self.field_filter(filter))
            }
        }
    }

    fn field_filter(&mut self, filter: FieldFilter) -> String {
        let FieldFilter {
            whose,
            position,
            with_ability,
            exclude_this,
            pokemon_type,
            stage,
            tag,
            energy,
        } = filter;
        let mut code = format!(
            "{}::new({}, {})",
            self.engine("FieldFilter"),
            self.name("Whose", &whose),
            self.name("Position", &position)
        );
        if let Some(energy) = pokemon_type {
            let _ = write!(code, ".of_type({})", self.name("EnergyType", &energy));
        }
        if let Some(stage) = stage {
            let _ = write!(code, ".of_stage({})", self.name("Stage", &stage));
        }
        if let Some(tag) = tag {
            self.engine("TagFilter");
            let tag = match tag {
                TagFilter::With(tag) => format!("With({})", self.name("PokemonTag", &tag)),
                TagFilter::Without(tag) => format!("Without({})", self.name("PokemonTag", &tag)),
            };
            let _ = write!(code, ".tagged(TagFilter::{tag})");
        }
        if let Some(energy) = energy {
            self.engine("EnergyFilter");
            let energy = match energy {
                EnergyFilter::Attached | EnergyFilter::NotAttached => format!("{energy:?}"),
                EnergyFilter::AtLeast { energy_type, count } => format!(
                    "AtLeast {{ energy_type: {}, count: {count} }}",
                    self.name("EnergyType", &energy_type)
                ),
            };
            let _ = write!(code, ".with_energy(EnergyFilter::{energy})");
        }
        // 作る関数の無い条件は、値のまま書く。
        if with_ability || exclude_this {
            code = format!(
                "FieldFilter {{ with_ability: {with_ability}, exclude_this: {exclude_this}, ..{code} }}"
            );
        }
        code
    }

    fn selection(&mut self, selection: &Selection) -> Code {
        self.engine("Selection");
        Ok(match selection {
            Selection::Exactly(count) => format!("Selection::Exactly({})", self.expr(count)?),
            Selection::UpTo(count) => format!("Selection::UpTo({})", self.expr(count)?),
            Selection::AnyNumber => "Selection::AnyNumber".to_owned(),
            Selection::All => "Selection::All".to_owned(),
        })
    }

    fn card_filter(&mut self, filter: &CardFilter) -> Code {
        self.engine("CardFilter");
        Ok(match filter {
            CardFilter::Any
            | CardFilter::Pokemon
            | CardFilter::BasicPokemon
            | CardFilter::BasicEnergy
            | CardFilter::AnyTrainer
            | CardFilter::DifferentTypeFromPicked
            | CardFilter::SkipsStage1 => format!("CardFilter::{filter:?}"),
            CardFilter::PokemonOfStage(stage) => {
                format!("CardFilter::PokemonOfStage({})", self.name("Stage", stage))
            }
            CardFilter::PokemonOfType(energy) => format!(
                "CardFilter::PokemonOfType({})",
                self.name("EnergyType", energy)
            ),
            CardFilter::BasicEnergyOf(energy) => format!(
                "CardFilter::BasicEnergyOf({})",
                self.name("EnergyType", energy)
            ),
            CardFilter::EnergyOf(energy) => {
                format!("CardFilter::EnergyOf({})", self.name("EnergyType", energy))
            }
            CardFilter::AllOf(filters) => {
                format!("CardFilter::AllOf(vec![{}])", self.card_filters(filters)?)
            }
            CardFilter::AnyOf(filters) => {
                format!("CardFilter::AnyOf(vec![{}])", self.card_filters(filters)?)
            }
            CardFilter::Not(filter) => {
                format!("CardFilter::Not(Box::new({}))", self.card_filter(filter)?)
            }
            CardFilter::Trainer(kind) => {
                format!("CardFilter::Trainer({})", self.name("TrainerKind", kind))
            }
            CardFilter::HpAtMost(_) | CardFilter::PokemonWithTag(_) | CardFilter::SameName(_) => {
                return Err(unsupported(filter));
            }
        })
    }

    fn card_filters(&mut self, filters: &[CardFilter]) -> Code {
        let filters = filters
            .iter()
            .map(|filter| self.card_filter(filter))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(filters.join(", "))
    }

    fn pokemon_filter(&mut self, filter: PokemonFilter) -> Code {
        self.engine("PokemonFilter");
        match filter {
            PokemonFilter::Any | PokemonFilter::Damaged => Ok(format!("PokemonFilter::{filter:?}")),
            PokemonFilter::WithTag(tag) => Ok(format!(
                "PokemonFilter::WithTag({})",
                self.name("PokemonTag", &tag)
            )),
            PokemonFilter::OfStage(stage) => Ok(format!(
                "PokemonFilter::OfStage({})",
                self.name("Stage", &stage)
            )),
            PokemonFilter::OfType(energy) => Ok(format!(
                "PokemonFilter::OfType({})",
                self.name("EnergyType", &energy)
            )),
            // カード ID はデータごとに決まるので、名前で比べる条件はそのままでは書けない。
            PokemonFilter::SameName(_)
            | PokemonFilter::Other(_)
            | PokemonFilter::DamagedWithTag(_)
            | PokemonFilter::SkipsStage1Into(_) => Err(unsupported(&filter)),
        }
    }

    fn source(&mut self, source: CardSource) -> String {
        self.engine("CardSource");
        match source {
            CardSource::Zone { player, zone } => format!(
                "CardSource::Zone {{ player: {}, zone: {} }}",
                self.name("PlayerSpec", &player),
                self.name("CardZone", &zone)
            ),
            CardSource::Looked(var) => format!("CardSource::Looked({})", self.var(var)),
            CardSource::Attached(target) => {
                format!("CardSource::Attached({})", self.target(target))
            }
            CardSource::Tools(target) => format!("CardSource::Tools({})", self.target(target)),
            CardSource::Stadium => "CardSource::Stadium".to_owned(),
            CardSource::Chosen(var) => format!("CardSource::Chosen({})", self.var(var)),
        }
    }

    fn group(&mut self, group: PokemonGroup) -> String {
        self.engine("PokemonGroup");
        let (name, player) = match group {
            PokemonGroup::Active(player) => ("Active", player),
            PokemonGroup::Bench(player) => ("Bench", player),
            PokemonGroup::Field(player) => ("Field", player),
        };
        format!("PokemonGroup::{name}({})", self.name("PlayerSpec", &player))
    }

    fn target(&mut self, target: Target) -> String {
        self.engine("Target");
        let (name, player) = match target {
            Target::This => return "Target::This".to_owned(),
            Target::AttackUser => return "Target::AttackUser".to_owned(),
            Target::Chosen(var) => return format!("Target::Chosen({})", self.var(var)),
            Target::Active(player) => ("Active", player),
            Target::Bench(player) => ("Bench", player),
            Target::Field(player) => ("Field", player),
        };
        format!("Target::{name}({})", self.name("PlayerSpec", &player))
    }

    fn var(&mut self, var: Var) -> String {
        format!("{}({})", self.engine("Var"), var.0)
    }

    /// 値を持たない列挙子。`Debug` の表記は列挙子の名前と同じ。
    fn name(&mut self, ty: &'static str, value: &impl fmt::Debug) -> String {
        format!("{}::{value:?}", self.engine(ty))
    }

    fn engine(&mut self, name: &'static str) -> &'static str {
        self.uses.engine.insert(name);
        name
    }

    fn registry(&mut self, name: &'static str) -> &'static str {
        self.uses.registry.insert(name);
        name
    }

    fn helper(&mut self, name: &'static str) -> &'static str {
        self.uses.helpers.insert(name);
        name
    }
}

fn unsupported(value: &impl fmt::Debug) -> CodeError {
    CodeError::Unsupported(format!("{value:?}"))
}

/// engine の部品の関数の呼び出し。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    SearchDeck {
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        store: Var,
        revealed: bool,
    },
    TakeCards {
        from: CardZone,
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        store: Var,
    },
    DiscardEnergy {
        target: Target,
        selection: Selection,
        store: Var,
    },
    Switch {
        name: &'static str,
        store: Var,
    },
    DistributeDamageCounters {
        from: PokemonGroup,
        count: Expr,
        store: Var,
    },
    AttachFreely {
        chosen: Var,
        to: PokemonGroup,
        card: Var,
        pokemon: Var,
    },
}

impl Call {
    /// `effect` と同じ値を作る呼び出し。候補を値から読み取り、作り直して等しいものだけを返す。
    fn of(effect: &Effect) -> Option<Self> {
        Self::candidates(effect)
            .into_iter()
            .find(|call| call.build() == *effect)
    }

    fn candidates(effect: &Effect) -> Vec<Self> {
        // ベンチに出す効果は、ベンチの空きがあるときだけ行う形に包まれている。
        let steps = if let Effect::If { then, .. } = effect {
            then
        } else {
            effect
        };
        if let Effect::Seq(effects) = steps {
            return Self::of_steps(effects);
        }
        let Effect::Repeat { times, body } = effect else {
            return Vec::new();
        };
        let Effect::Seq(effects) = body.as_ref() else {
            return Vec::new();
        };
        match (times, effects.as_slice()) {
            (
                Expr::Count(chosen),
                [
                    Effect::ChooseCards { store: card, .. },
                    Effect::ChoosePokemon { from, store, .. },
                    ..,
                ],
            ) => vec![Call::AttachFreely {
                chosen: *chosen,
                to: *from,
                card: *card,
                pokemon: *store,
            }],
            (count, [Effect::ChoosePokemon { from, store, .. }, ..]) => {
                vec![Call::DistributeDamageCounters {
                    from: *from,
                    count: count.clone(),
                    store: *store,
                }]
            }
            _ => Vec::new(),
        }
    }

    fn of_steps(effects: &[Effect]) -> Vec<Self> {
        match effects {
            [
                Effect::ChooseCards {
                    from,
                    filter,
                    selection,
                    store,
                    ..
                },
                Effect::MoveCards { to, .. } | Effect::MoveCardsRevealed { to, .. },
                ..,
            ] => {
                let (filter, to, store) = (filter.clone(), *to, *store);
                let selection = without_bench_room(selection);
                match from {
                    CardSource::Zone {
                        zone: CardZone::Deck,
                        ..
                    } => [false, true]
                        .map(|revealed| Call::SearchDeck {
                            filter: filter.clone(),
                            selection: selection.clone(),
                            to,
                            store,
                            revealed,
                        })
                        .to_vec(),
                    CardSource::Zone { zone, .. } => vec![Call::TakeCards {
                        from: *zone,
                        filter,
                        selection,
                        to,
                        store,
                    }],
                    CardSource::Attached(target) => vec![Call::DiscardEnergy {
                        target: *target,
                        selection,
                        store,
                    }],
                    CardSource::Looked(_)
                    | CardSource::Tools(_)
                    | CardSource::Stadium
                    | CardSource::Chosen(_) => Vec::new(),
                }
            }
            [Effect::ChoosePokemon { store, .. }, Effect::Switch { .. }] => SWITCHES
                .map(|(name, _)| Call::Switch {
                    name,
                    store: *store,
                })
                .to_vec(),
            _ => Vec::new(),
        }
    }

    fn build(&self) -> Effect {
        match self.clone() {
            Call::SearchDeck {
                filter,
                selection,
                to,
                store,
                revealed: false,
            } => Effect::search_deck(filter, selection, to, store),
            Call::SearchDeck {
                filter,
                selection,
                to,
                store,
                revealed: true,
            } => Effect::search_deck_revealed(filter, selection, to, store),
            Call::TakeCards {
                from,
                filter,
                selection,
                to,
                store,
            } => Effect::take_cards(from, filter, selection, to, store),
            Call::DiscardEnergy {
                target,
                selection,
                store,
            } => Effect::discard_energy(target, selection, store),
            Call::Switch { name, store } => SWITCHES
                .iter()
                .find(|(n, _)| *n == name)
                .map_or(Effect::FailAttack, |(_, build)| build(store)),
            Call::DistributeDamageCounters { from, count, store } => {
                Effect::distribute_damage_counters(from, count, store)
            }
            Call::AttachFreely {
                chosen,
                to,
                card,
                pokemon,
            } => Effect::attach_freely(chosen, to, card, pokemon),
        }
    }
}

type SwitchPart = fn(Var) -> Effect;

/// バトルポケモンを入れ替える部品の関数。
const SWITCHES: [(&str, SwitchPart); 3] = [
    ("switch_own_active", Effect::switch_own_active),
    ("switch_opponent_active", Effect::switch_opponent_active),
    ("gust_opponent", Effect::gust_opponent),
];

/// 部品の関数が足す「ベンチの空きまで」を外した選び方。
fn without_bench_room(selection: &Selection) -> Selection {
    let inner = |count: &Expr| {
        let Expr::Min(count, limit) = count else {
            return None;
        };
        (**limit == Expr::BenchRoom(PlayerSpec::You)).then(|| count.as_ref().clone())
    };
    let bare = match selection {
        Selection::Exactly(count) => inner(count).map(Selection::Exactly),
        Selection::UpTo(count) => inner(count).map(Selection::UpTo),
        Selection::AnyNumber | Selection::All => None,
    };
    bare.unwrap_or_else(|| selection.clone())
}
