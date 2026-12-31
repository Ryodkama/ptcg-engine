//! 組み立てた部品を、同じ値を作る Rust のコードにする（docs/design-cards.md 10.5）。
//!
//! 値からコードを作るので、句の型の部品の作り方を 2 か所に書かない。差分で読めるように、engine の
//! 部品の関数（[`Effect::search_deck`] など）で作れる形は、その呼び出しに戻す。戻すときは、関数が
//! 同じ値を作ることを等しさで確かめる。整形は rustfmt に任せる。

use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use ptcg_cards::parts::{AttackText, TextPart, TrainerText, normalize};
use ptcg_cards::{OWNERS, SKILL_NAMES, name_part_word};
use ptcg_engine::{
    Ability, AbilityHolder, AbilityLimit, Activated, AttachTo, AttachedForm, AttachedTo,
    AttackIndex, AttackSource, AttackerKind, BeforeEvolving, CardFilter, CardId, CardSource,
    CardTag, CardZone, Cond, ConditionImmunity, ContinuousEffect, CustomId, DamageReceiver,
    DamageSpec, DeckEnd, Declared, DeclaredWhen, Destination, Effect, EnergyFilter, Expr,
    FieldFilter, FieldState, FirstTurn, Flips, KnockOutCondition, LastAttacker, MovedPokemon,
    NamePartId, Passive, PassiveCondition, PassiveCount, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, PrizeSource, Provides, ProvidesWhen, Provision, Recipients, Selection, Skill,
    SkillNameId, SpecialEnergyDef, Stacking, TagFilter, Target, Trigger, TriggerPokemon,
    TriggerWhen, UseCost, UseEffect, Var, WeaknessRule,
};

/// コードが使う名前。生成するファイルの `use` にする。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Uses {
    /// `ptcg_engine` の型。
    pub(crate) engine: BTreeSet<&'static str>,
    /// `crate::registry` の部品。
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
    /// カードの名前が、効果文に無い。
    UnnamedCard,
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
            CodeError::UnnamedCard => f.write_str("カードの名前が効果文に無い"),
            CodeError::Empty => f.write_str("部品が無い"),
        }
    }
}

type Code = Result<String, CodeError>;

/// [`EX_SUFFIXES`] のそれぞれのカードを引く、`Params` のメソッド。
pub(crate) const EX_METHODS: [&str; 3] = ["ex_card", "old_ex_card", "gx_card"];

/// 1 つの効果文の部品をコードにする。
#[derive(Debug)]
pub(crate) struct Writer<'a> {
    /// 登録の鍵の `{card_name}` に当たる名前。現れた順。
    names: &'a [String],
    /// `names` のそれぞれの名前を持つカード。
    cards: &'a [Option<CardId>],
    /// `names` のそれぞれの名前に、[`EX_SUFFIXES`] の順に「ex」などをつけた名前のカード。
    ex_cards: &'a [[Option<CardId>; 3]],
    /// 効果文を持つポケモンのワザの名前。並び順どおり。
    attacks: &'a [String],
    uses: Uses,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(
        names: &'a [String],
        cards: &'a [Option<CardId>],
        attacks: &'a [String],
    ) -> Self {
        Self {
            names,
            cards,
            ex_cards: &[],
            attacks,
            uses: Uses::default(),
        }
    }

    /// 「（『ポケモンex』をふくむ）」などで指すカードも書けるようにする。
    pub(crate) fn with_ex_cards(mut self, ex_cards: &'a [[Option<CardId>; 3]]) -> Self {
        self.ex_cards = ex_cards;
        self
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

    /// `ability` と同じ値を作る式。名前は、読み込みのときにカードのものが入るので書かない。
    pub(crate) fn ability(&mut self, ability: &Ability) -> Code {
        let Ability {
            name: _,
            passives,
            activated,
            triggers,
            declared,
            enters_only_by_replacing,
            benched_by_ability,
            triggers_once,
            active_in_setup,
            placed_in_setup_going_second,
            benched_from_hand,
            activated_in_hand,
            activated_as_prize,
            activated_in_discard,
            activated_when_drawn,
            before_evolving,
            attached,
        } = ability;
        if let Some(form) = attached {
            let used = Ability {
                attached: None,
                ..ability.clone()
            };
            let (used, form) = (self.ability(&used)?, self.attached_form(form)?);
            return Ok(format!("{used}.attached_as({form})"));
        }
        if let Some(BeforeEvolving { into, effect }) = before_evolving {
            let (into, effect) = (self.card(*into)?, self.effect(effect)?);
            return Ok(format!(
                "{}({into}, {effect})",
                self.registry("before_evolving")
            ));
        }
        for (part, usage) in [
            ("activated_in_discard", activated_in_discard),
            ("activated_when_drawn", activated_when_drawn),
        ] {
            if let Some(usage) = usage {
                let usage = self.usage(usage)?;
                return Ok(format!("{}({usage})", self.registry(part)));
            }
        }
        if let Some(usage) = activated_as_prize {
            let usage = self.usage(usage)?;
            return Ok(format!("{}({usage})", self.registry("activated_as_prize")));
        }
        if let Some(Activated { limit, usage }) = activated_in_hand {
            let part = match limit {
                AbilityLimit::Unlimited => "activated_in_hand",
                AbilityLimit::OncePerTurnByName => "activated_in_hand_once",
                AbilityLimit::OncePerTurn | AbilityLimit::VstarPower => {
                    return Err(unsupported(ability));
                }
            };
            let usage = self.usage(usage)?;
            return Ok(format!("{}({usage})", self.registry(part)));
        }
        if let Some(condition) = benched_from_hand {
            let condition = self.cond(condition)?;
            return Ok(format!(
                "{}({condition})",
                self.registry("benched_from_hand")
            ));
        }
        if *active_in_setup {
            return Ok(format!("{}()", self.registry("active_in_setup")));
        }
        if *placed_in_setup_going_second {
            return Ok(format!("{}()", self.registry("placed_going_second")));
        }
        if let Some(name) = benched_by_ability {
            return Ok(format!("{}({name:?})", self.registry("benched_only_by")));
        }
        if *enters_only_by_replacing {
            return Ok(format!("{}()", self.registry("only_by_replacing")));
        }
        match (
            passives.as_slice(),
            activated,
            triggers.as_slice(),
            declared,
        ) {
            (passives @ [_, ..], None, [], None) => {
                let passives = self.passives(passives)?;
                Ok(format!("{}({passives})", self.registry("passives")))
            }
            ([], Some(activated), [], None) => {
                let limit = self.name("AbilityLimit", &activated.limit);
                let usage = self.usage(&activated.usage)?;
                let part = self.registry("activated_when");
                Ok(format!("{part}({limit}, {usage})"))
            }
            ([], None, [trigger], None) => {
                let trigger = self.trigger(trigger)?;
                let part = if *triggers_once {
                    "triggered_once"
                } else {
                    "triggered"
                };
                Ok(format!("{}({trigger})", self.registry(part)))
            }
            ([], None, [], Some(declared)) => {
                let code = self.declared(declared)?;
                Ok(format!("{}({code})", self.registry("declared")))
            }
            ([], None, [trigger], Some(declared)) if !*triggers_once => {
                let declared = self.declared(declared)?;
                let trigger = self.trigger(trigger)?;
                let part = self.registry("declared_and_triggered");
                Ok(format!("{part}({declared}, {trigger})"))
            }
            _ => Err(unsupported(ability)),
        }
    }

    fn attached_form(&mut self, form: &AttachedForm) -> Code {
        self.engine("AttachedForm");
        Ok(match form {
            AttachedForm::Tool { passives, triggers } => {
                let triggers = triggers.iter().map(|trigger| self.trigger(trigger));
                let triggers = triggers.collect::<Result<Vec<_>, _>>()?;
                format!(
                    "AttachedForm::Tool {{ passives: {}, triggers: vec![{}] }}",
                    self.passives(passives)?,
                    triggers.join(", ")
                )
            }
            AttachedForm::Energy(def) => {
                format!("AttachedForm::Energy({})", self.special_energy(def)?)
            }
        })
    }

    fn declared(&mut self, declared: &Declared) -> Code {
        let when = self.declared_when(declared.when)?;
        let effect = self.effect(&declared.effect)?;
        let mut code = format!("{}::new({when}, {effect})", self.engine("Declared"));
        if declared.condition != Cond::And(Vec::new()) {
            let _ = write!(code, ".when({})", self.cond(&declared.condition)?);
        }
        Ok(code)
    }

    fn declared_when(&mut self, when: DeclaredWhen) -> Code {
        Ok(match when {
            DeclaredWhen::Evolved
            | DeclaredWhen::PlayedToBench
            | DeclaredWhen::EnergyAttached
            | DeclaredWhen::MovedToBench => self.name("DeclaredWhen", &when),
            DeclaredWhen::BasicEnergyAttached(store) => {
                self.engine("DeclaredWhen");
                format!("DeclaredWhen::BasicEnergyAttached({})", self.var(store))
            }
            DeclaredWhen::EnergyOfAttached(energy) => {
                self.engine("DeclaredWhen");
                format!(
                    "DeclaredWhen::EnergyOfAttached({})",
                    self.name("EnergyType", &energy)
                )
            }
            DeclaredWhen::EnergyAttachedNamed(part) => {
                self.engine("DeclaredWhen");
                format!(
                    "DeclaredWhen::EnergyAttachedNamed({})",
                    self.name_part(part)?
                )
            }
            DeclaredWhen::ToolAttachedNamed(part) => {
                self.engine("DeclaredWhen");
                format!("DeclaredWhen::ToolAttachedNamed({})", self.name_part(part)?)
            }
            DeclaredWhen::PlayedWithAttack(name) => {
                self.engine("DeclaredWhen");
                format!("DeclaredWhen::PlayedWithAttack({})", self.skill(name)?)
            }
            DeclaredWhen::MovedToActive(moved) => {
                self.engine("DeclaredWhen");
                self.engine("MovedPokemon");
                let moved = match moved {
                    MovedPokemon::This => "MovedPokemon::This".to_owned(),
                    MovedPokemon::OwnNamed(card) => {
                        format!("MovedPokemon::OwnNamed({})", self.card(card)?)
                    }
                };
                format!("DeclaredWhen::MovedToActive({moved})")
            }
        })
    }

    /// `text` と同じ値を作る式。
    pub(crate) fn trainer(&mut self, text: &TrainerText) -> Code {
        Ok(match text {
            TrainerText::Use(usage) => format!("{}.into()", self.usage(usage)?),
            TrainerText::StadiumUse(usage) => {
                format!("{}({})", self.registry("stadium_use"), self.usage(usage)?)
            }
            TrainerText::StadiumUseWithPassives(usage, passives) => format!(
                "{}::StadiumUseWithPassives(Box::new({}), {})",
                self.registry("TrainerText"),
                self.usage(usage)?,
                self.passives(passives)?
            ),
            TrainerText::UseWithPassives(usage, passives) => format!(
                "{}::UseWithPassives(Box::new({}), {})",
                self.registry("TrainerText"),
                self.usage(usage)?,
                self.passives(passives)?
            ),
            TrainerText::UseAndFromDiscard { played, in_discard } => format!(
                "{}::UseAndFromDiscard {{ played: Box::new({}), in_discard: Box::new({}) }}",
                self.registry("TrainerText"),
                self.usage(played)?,
                self.usage(in_discard)?
            ),
            TrainerText::WhenDrawn(usage) => format!(
                "{}::WhenDrawn(Box::new({}))",
                self.registry("TrainerText"),
                self.usage(usage)?
            ),
            TrainerText::TakesFirstTurn => {
                format!("{}::TakesFirstTurn", self.registry("TrainerText"))
            }
            TrainerText::WhenTakenAsPrize(usage) => format!(
                "{}::WhenTakenAsPrize(Box::new({}))",
                self.registry("TrainerText"),
                self.usage(usage)?
            ),
            TrainerText::Passives(passives) => format!("{}.into()", self.passives(passives)?),
            TrainerText::PassivesAndTriggers(passives, triggers) => {
                let triggers: Vec<_> = (triggers.iter())
                    .map(|trigger| self.trigger(trigger))
                    .collect::<Result<_, _>>()?;
                format!(
                    "{}::PassivesAndTriggers({}, vec![{}])",
                    self.registry("TrainerText"),
                    self.passives(passives)?,
                    triggers.join(", ")
                )
            }
            TrainerText::ReplacingStadium { replaces, passives } => format!(
                "{}::ReplacingStadium {{ replaces: {}, passives: {} }}",
                self.registry("TrainerText"),
                self.card(*replaces)?,
                self.passives(passives)?
            ),
            TrainerText::SidedStadium(passives) => format!(
                "{}::SidedStadium({})",
                self.registry("TrainerText"),
                self.passives(passives)?
            ),
            TrainerText::Fossil(passives) => format!(
                "{}::Fossil({})",
                self.registry("TrainerText"),
                self.passives(passives)?
            ),
            TrainerText::Machine {
                passives,
                discarded_at_end_of_turn,
            } => format!(
                "{}::Machine {{ passives: {}, discarded_at_end_of_turn: {discarded_at_end_of_turn} }}",
                self.registry("TrainerText"),
                self.passives(passives)?
            ),
            TrainerText::Triggers(triggers) => match triggers.as_slice() {
                [trigger] => format!("{}.into()", self.trigger(trigger)?),
                triggers => {
                    let triggers: Vec<_> = (triggers.iter())
                        .map(|trigger| self.trigger(trigger))
                        .collect::<Result<_, _>>()?;
                    let name = self.registry("TrainerText");
                    format!("{name}::Triggers(vec![{}])", triggers.join(", "))
                }
            },
        })
    }

    fn usage(&mut self, usage: &UseEffect) -> Code {
        let UseEffect {
            condition,
            cost,
            effect,
            first_turn,
            copies,
            or_together,
        } = usage;
        let mut code = format!(
            "{}::new({})",
            self.engine("UseEffect"),
            self.effect(effect)?
        );
        if *condition != Cond::And(Vec::new()) {
            let _ = write!(code, ".when({})", self.cond(condition)?);
        }
        match cost {
            None => {}
            Some(UseCost::DiscardFromHand { filter, count }) => {
                let cost = self.engine("UseCost");
                let filter = self.card_filter(filter)?;
                let _ = write!(
                    code,
                    ".cost({cost}::DiscardFromHand {{ filter: {filter}, count: {count} }})"
                );
            }
            Some(
                cost @ (UseCost::LoseFromHand { .. }
                | UseCost::KnockOutThis
                | UseCost::DiscardThis
                | UseCost::BenchThis
                | UseCost::LoseThis
                | UseCost::ActiveThis),
            ) => {
                let _ = write!(code, ".cost({}::{cost:?})", self.engine("UseCost"));
            }
        }
        match first_turn {
            FirstTurn::Forbidden => {}
            FirstTurn::Allowed => code.push_str(".usable_on_first_turn()"),
        }
        if *copies != 1 {
            let _ = write!(code, ".played_together({copies})");
        }
        if let Some(usage) = or_together {
            let _ = write!(code, ".or_together({})", self.usage(usage)?);
        }
        Ok(code)
    }

    fn passives(&mut self, passives: &[Passive]) -> Code {
        let passives = passives
            .iter()
            .map(|passive| self.passive(passive))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(format!("vec![{}]", passives.join(", ")))
    }

    fn passive(&mut self, passive: &Passive) -> Code {
        let Passive {
            recipients,
            effect,
            stacking,
            condition,
            per,
        } = *passive;
        let mut code = format!(
            "{}::new({}, {})",
            self.engine("Passive"),
            self.recipients(recipients)?,
            self.continuous(effect)?
        );
        match condition {
            PassiveCondition::Always => {}
            PassiveCondition::Holder(filter) => {
                let condition = self.engine("PassiveCondition");
                let filter = self.field_filter(filter)?;
                let _ = write!(code, ".only_while({condition}::Holder({filter}))");
            }
            PassiveCondition::MorePrizesRemaining => {
                let condition = self.engine("PassiveCondition");
                let _ = write!(code, ".only_while({condition}::MorePrizesRemaining)");
            }
            PassiveCondition::SecondPlayersFirstTurn => {
                let condition = self.engine("PassiveCondition");
                let _ = write!(code, ".only_while({condition}::SecondPlayersFirstTurn)");
            }
            PassiveCondition::FewerThan { filter, count } => {
                let condition = self.engine("PassiveCondition");
                let filter = self.field_filter(filter)?;
                let _ = write!(
                    code,
                    ".only_while({condition}::FewerThan {{ filter: {filter}, count: {count} }})"
                );
            }
            PassiveCondition::ToolAttached(card) => {
                let condition = self.engine("PassiveCondition");
                let card = self.card(card)?;
                let _ = write!(code, ".only_while({condition}::ToolAttached({card}))");
            }
            PassiveCondition::StadiumInPlay(card) => {
                let condition = self.engine("PassiveCondition");
                let card = self.card(card)?;
                let _ = write!(code, ".only_while({condition}::StadiumInPlay({card}))");
            }
            PassiveCondition::EnergyNamed(card) => {
                let condition = self.engine("PassiveCondition");
                let card = self.card(card)?;
                let _ = write!(code, ".only_while({condition}::EnergyNamed({card}))");
            }
            PassiveCondition::OwnFirstTurn
            | PassiveCondition::OwnFieldNotLarger
            | PassiveCondition::OwnFieldSmaller
            | PassiveCondition::ActiveInOpponentsTurn
            | PassiveCondition::HolderRetreatCost { .. } => {
                let condition = self.name("PassiveCondition", &condition);
                let _ = write!(code, ".only_while({condition})");
            }
            PassiveCondition::AnyToolAttached => {
                let condition = self.engine("PassiveCondition");
                let _ = write!(code, ".only_while({condition}::AnyToolAttached)");
            }
            PassiveCondition::EnergiesMatchOpponentsActive => {
                let condition = self.engine("PassiveCondition");
                let _ = write!(
                    code,
                    ".only_while({condition}::EnergiesMatchOpponentsActive)"
                );
            }
            PassiveCondition::AtLeast { filter, count } => {
                let condition = self.engine("PassiveCondition");
                let filter = self.field_filter(filter)?;
                let _ = write!(
                    code,
                    ".only_while({condition}::AtLeast {{ filter: {filter}, count: {count} }})"
                );
            }
            PassiveCondition::AllInPlay(named) => {
                let condition = self.engine("PassiveCondition");
                let named = named
                    .into_iter()
                    .map(|card| {
                        card.map_or(Ok("None".to_owned()), |card| {
                            Ok(format!("Some({})", self.card(card)?))
                        })
                    })
                    .collect::<Result<Vec<_>, CodeError>>()?;
                let named = named.join(", ");
                let _ = write!(code, ".only_while({condition}::AllInPlay([{named}]))");
            }
            PassiveCondition::Discarded(whose, part) => {
                let condition = self.engine("PassiveCondition");
                let whose = self.name("Whose", &whose);
                let part = self.name_part(part)?;
                let _ = write!(code, ".only_while({condition}::Discarded({whose}, {part}))");
            }
            PassiveCondition::OwnLostZoneAtLeast(count) => {
                let condition = self.engine("PassiveCondition");
                let _ = write!(
                    code,
                    ".only_while({condition}::OwnLostZoneAtLeast({count}))"
                );
            }
            PassiveCondition::OwnDiscardedAtLeast(kind, count) => {
                let condition = self.engine("PassiveCondition");
                let kind = self.name("TrainerKind", &kind);
                let _ = write!(
                    code,
                    ".only_while({condition}::OwnDiscardedAtLeast({kind}, {count}))"
                );
            }
            PassiveCondition::PlayedThisTurn(card) => {
                let condition = self.engine("PassiveCondition");
                let card = self.card(card)?;
                let _ = write!(code, ".only_while({condition}::PlayedThisTurn({card}))");
            }
            PassiveCondition::HolderWhilePrizes(filter, prizes) => {
                let condition = self.engine("PassiveCondition");
                let filter = self.field_filter(filter)?;
                let prizes = self.name("PrizeCondition", &prizes);
                let _ = write!(
                    code,
                    ".only_while({condition}::HolderWhilePrizes({filter}, {prizes}))"
                );
            }
            PassiveCondition::Prizes(prizes) => {
                let condition = self.engine("PassiveCondition");
                let prizes = self.name("PrizeCondition", &prizes);
                let _ = write!(code, ".only_while({condition}::Prizes({prizes}))");
            }
            PassiveCondition::AnyStadiumInPlay(whose) => {
                let condition = self.engine("PassiveCondition");
                let whose = self.name("Whose", &whose);
                let _ = write!(code, ".only_while({condition}::AnyStadiumInPlay({whose}))");
            }
            PassiveCondition::HolderWithoutAbility => {
                let condition = self.engine("PassiveCondition");
                let _ = write!(code, ".only_while({condition}::HolderWithoutAbility)");
            }
            PassiveCondition::Hand(hand) => {
                let condition = self.engine("PassiveCondition");
                let hand = self.name("HandCondition", &hand);
                let _ = write!(code, ".only_while({condition}::Hand({hand}))");
            }
        }
        if let Some(per) = per {
            let per = self.passive_count(per)?;
            let _ = write!(code, ".per({per})");
        }
        match stacking {
            Stacking::Stacks => {}
            Stacking::Once => code.push_str(".once()"),
        }
        Ok(code)
    }

    fn passive_count(&mut self, count: PassiveCount) -> Code {
        self.engine("PassiveCount");
        let count = match count {
            PassiveCount::PrizesTaken(whose) => {
                format!("PrizesTaken({})", self.name("Whose", &whose))
            }
            PassiveCount::Pokemon(filter) => {
                format!("Pokemon({})", self.field_filter(filter)?)
            }
            PassiveCount::EnergiesOnThis(energy) => {
                format!("EnergiesOnThis({})", self.name("EnergyType", &energy))
            }
            PassiveCount::Discarded(card) => format!("Discarded({})", self.card(card)?),
            PassiveCount::OpponentsActiveRetreatCost => "OpponentsActiveRetreatCost".to_owned(),
        };
        Ok(format!("PassiveCount::{count}"))
    }

    fn trigger(&mut self, trigger: &Trigger) -> Code {
        self.engine("Trigger");
        self.engine("TriggerWhen");
        let when = match trigger.when {
            TriggerWhen::Damaged
            | TriggerWhen::DamagedInActiveByOpponent
            | TriggerWhen::DamagedByOpponent
            | TriggerWhen::DiscardedFromDeckByOpponent
            | TriggerWhen::DiscardedFromHandByOpponent
            | TriggerWhen::OpponentRetreated
            | TriggerWhen::BasicPlayedToBench
            | TriggerWhen::OwnActiveBenched
            | TriggerWhen::StayedAsleep
            | TriggerWhen::Checkup => {
                format!("{:?}", trigger.when)
            }
            TriggerWhen::EndOfTurn(whose) => format!("EndOfTurn({})", self.name("Whose", &whose)),
            TriggerWhen::OpponentsActiveBenched(position) => {
                format!(
                    "OpponentsActiveBenched({})",
                    self.name("Position", &position)
                )
            }
            TriggerWhen::KnockedOut { pokemon, when } => format!(
                "KnockedOut {{ pokemon: {}, when: {} }}",
                self.trigger_pokemon(pokemon)?,
                self.knock_out_condition(when)?
            ),
            TriggerWhen::BasicPutOnBench { except } => {
                let except = match except {
                    Some(t) => format!("Some({})", self.name("EnergyType", &t)),
                    None => "None".to_owned(),
                };
                format!("BasicPutOnBench {{ except: {except} }}")
            }
            TriggerWhen::OwnDamagedInActiveByOpponent(energy) => format!(
                "OwnDamagedInActiveByOpponent({})",
                self.name("EnergyType", &energy)
            ),
            TriggerWhen::OwnNamedDamagedInActiveByOpponent([name, or_name]) => format!(
                "OwnNamedDamagedInActiveByOpponent([{}, {}])",
                self.card(name)?,
                self.card(or_name)?
            ),
            TriggerWhen::DiscardedByOwnTrainer(name) => {
                format!("DiscardedByOwnTrainer({})", self.card(name)?)
            }
            TriggerWhen::EnergyAttachedFromHand(pokemon) => {
                format!("EnergyAttachedFromHand({})", self.trigger_pokemon(pokemon)?)
            }
            TriggerWhen::EnergyOfAttachedFromHand(energy_type) => format!(
                "EnergyOfAttachedFromHand({})",
                self.name("EnergyType", &energy_type)
            ),
            TriggerWhen::EvolvedFromHand(pokemon) => {
                format!("EvolvedFromHand({})", self.trigger_pokemon(pokemon)?)
            }
            TriggerWhen::AttachedFromHand(to) => {
                let to = match to {
                    AttachedTo::OfType(t) => format!("OfType({})", self.name("EnergyType", &t)),
                    AttachedTo::Any | AttachedTo::Bench | AttachedTo::Active => format!("{to:?}"),
                };
                format!("AttachedFromHand({}::{to})", self.engine("AttachedTo"))
            }
            TriggerWhen::DiscardedByHoldersAttack(of_type) => {
                let of_type = match of_type {
                    Some(t) => format!("Some({})", self.name("EnergyType", &t)),
                    None => "None".to_owned(),
                };
                format!("DiscardedByHoldersAttack({of_type})")
            }
            TriggerWhen::EnergyAttached(pokemon) => {
                format!("EnergyAttached({})", self.trigger_pokemon(pokemon)?)
            }
        };
        let effect = self.effect(&trigger.effect)?;
        Ok(format!(
            "Trigger {{ when: TriggerWhen::{when}, effect: {effect} }}"
        ))
    }

    fn trigger_pokemon(&mut self, pokemon: TriggerPokemon) -> Code {
        self.engine("TriggerPokemon");
        Ok(match pokemon {
            TriggerPokemon::This => "TriggerPokemon::This".to_owned(),
            TriggerPokemon::Field(whose) => {
                format!("TriggerPokemon::Field({})", self.name("Whose", &whose))
            }
            TriggerPokemon::Active(whose) => {
                format!("TriggerPokemon::Active({})", self.name("Whose", &whose))
            }
            TriggerPokemon::OfType(whose, energy) => format!(
                "TriggerPokemon::OfType({}, {})",
                self.name("Whose", &whose),
                self.name("EnergyType", &energy)
            ),
            TriggerPokemon::ExceptType(whose, energy) => format!(
                "TriggerPokemon::ExceptType({}, {})",
                self.name("Whose", &whose),
                self.name("EnergyType", &energy)
            ),
            TriggerPokemon::WithTag(whose, tag) => format!(
                "TriggerPokemon::WithTag({}, {})",
                self.name("Whose", &whose),
                self.tag(tag)?
            ),
        })
    }

    /// カード `card` を、登録の鍵の `{card_name}` から引く式。ID はデータごとに決まるので書かない。
    fn card(&mut self, card: CardId) -> Code {
        if let Some(position) = self.cards.iter().position(|c| *c == Some(card)) {
            return Ok(format!("p.card({position})?"));
        }
        let found = self.ex_cards.iter().enumerate().find_map(|(index, cards)| {
            let suffix = cards.iter().position(|c| *c == Some(card))?;
            Some((index, EX_METHODS.get(suffix)?))
        });
        let (position, method) = found.ok_or(CodeError::UnnamedCard)?;
        Ok(format!("p.{method}({position})?"))
    }

    fn part(&mut self, part: TextPart<'_>) -> Code {
        Ok(match part {
            TextPart::BeforeDamage(e) => {
                format!("{}({})", self.registry("before_damage"), self.effect(e)?)
            }
            TextPart::Bonus(e) => {
                format!("{}({})", self.registry("bonus_damage"), self.expr(e)?)
            }
            TextPart::Times(e, unit) => {
                format!(
                    "{}({}, {unit})",
                    self.registry("times_damage"),
                    self.expr(e)?
                )
            }
            TextPart::Minus(e) => {
                format!("{}({})", self.registry("minus_damage"), self.expr(e)?)
            }
            TextPart::Become(cond, damage) => {
                let cond = self.cond(cond)?;
                format!("{}({cond}, {damage})", self.registry("become_damage"))
            }
            TextPart::AlsoDamage(spec) => {
                if let Expr::Const(amount) = spec.base
                    && spec.weakness == WeaknessRule::NoWeakness
                    && !spec.ignores_effects
                {
                    let target = self.target(spec.target);
                    let part = self.registry("also_damage_without_weakness");
                    return Ok(format!("{part}({target}, {amount})"));
                }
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
            TextPart::AimedAt(target) => {
                format!("{}({})", self.registry("aimed_at"), self.target(target))
            }
            TextPart::Unprinted => format!("{}()", self.registry("unprinted")),
            TextPart::UsableWhen(cond) => {
                format!("{}({})", self.registry("usable_when"), self.cond(cond)?)
            }
            TextPart::UsableFromBench => format!("{}()", self.registry("usable_from_bench")),
            TextPart::UsableAsleep => format!("{}()", self.registry("usable_asleep")),
            TextPart::UsableOnFirstTurn => format!("{}()", self.registry("usable_on_first_turn")),
            TextPart::AlternateCost(cond, cost) => {
                let types = cost.iter().map(|energy| self.name("EnergyType", energy));
                let types: Vec<String> = types.collect();
                format!(
                    "{}({}, [{}])",
                    self.registry("alternate_cost"),
                    self.cond(cond)?,
                    types.join(", ")
                )
            }
            TextPart::VstarPower => format!("{}()", self.registry("vstar_power")),
            TextPart::GxAttack => format!("{}()", self.registry("gx_attack")),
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
            Effect::If {
                cond,
                then,
                otherwise: Some(otherwise),
            } => format!(
                "Effect::If {{ cond: {}, then: Box::new({}), otherwise: Some(Box::new({})) }}",
                self.cond(cond)?,
                self.effect(then)?,
                self.effect(otherwise)?
            ),
            Effect::LookAtDeckTop {
                player,
                count,
                store,
            } => format!(
                "Effect::LookAtDeckTop {{ player: {}, count: {}, store: {} }}",
                self.name("PlayerSpec", player),
                self.expr(count)?,
                self.var(*store)
            ),
            Effect::MoveCardsRevealed { cards, to } => format!(
                "Effect::MoveCardsRevealed {{ cards: {}, to: {} }}",
                self.var(*cards),
                self.name("Destination", to)
            ),
            Effect::ShuffleToDeckBottom { cards } => format!(
                "Effect::ShuffleToDeckBottom {{ cards: {} }}",
                self.var(*cards)
            ),
            Effect::Switch {
                player,
                with,
                receiver,
            } => format!(
                "Effect::Switch {{ player: {}, with: {}, receiver: {} }}",
                self.name("PlayerSpec", player),
                self.var(*with),
                self.name("SwitchReceiver", receiver)
            ),
            Effect::Optional {
                chooser: PlayerSpec::You,
                effect,
            } => format!("{}({})", self.helper("optional"), self.effect(effect)?),
            Effect::AndThen { first, then } => {
                format!("{}.and_then({})", self.effect(first)?, self.effect(then)?)
            }
            Effect::FlipCoins {
                player,
                flips,
                store,
            } => {
                let player = self.name("PlayerSpec", player);
                self.engine("Flips");
                let flips = match flips {
                    Flips::Times(count) => format!("Flips::Times({})", self.expr(count)?),
                    Flips::UntilTails => "Flips::UntilTails".to_owned(),
                };
                let store = self.var(*store);
                format!("Effect::FlipCoins {{ player: {player}, flips: {flips}, store: {store} }}")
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
            Effect::DrawFromBottom { player, count } => format!(
                "Effect::DrawFromBottom {{ player: {}, count: {} }}",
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
            Effect::LoseDeckTop {
                player,
                count,
                store,
            } => format!(
                "Effect::LoseDeckTop {{ player: {}, count: {}, store: {} }}",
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
            Effect::CollectPokemonMatching {
                from,
                filter,
                store,
            } => format!(
                "Effect::CollectPokemonMatching {{ from: {}, filter: {}, store: {} }}",
                self.group(*from),
                self.pokemon_filter(*filter)?,
                self.var(*store)
            ),
            Effect::AttachEnergyToEach { cards, to } => format!(
                "Effect::AttachEnergyToEach {{ cards: {}, to: {} }}",
                self.var(*cards),
                self.var(*to)
            ),
            Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options,
            } => {
                let options = options
                    .iter()
                    .map(|option| self.effect(option))
                    .collect::<Result<Vec<_>, _>>()?;
                format!(
                    "Effect::ChooseOne {{ chooser: {}::You, options: vec![{}] }}",
                    self.engine("PlayerSpec"),
                    options.join(", ")
                )
            }
            Effect::RemoveDamageCounters {
                target,
                count,
                store,
            } => format!(
                "Effect::RemoveDamageCounters {{ target: {}, count: {}, store: {} }}",
                self.target(*target),
                self.expr(count)?,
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
            Effect::TellName { card } => {
                format!("Effect::TellName {{ card: {} }}", self.var(*card))
            }
            Effect::PlayRockPaperScissors { store } => format!(
                "Effect::PlayRockPaperScissors {{ store: {} }}",
                self.var(*store)
            ),
            Effect::AnswerType {
                chooser,
                card,
                store,
            } => format!(
                "Effect::AnswerType {{ chooser: {}, card: {}, store: {} }}",
                self.name("PlayerSpec", chooser),
                self.var(*card),
                self.var(*store)
            ),
            Effect::AnswerHp {
                chooser,
                card,
                store,
            } => format!(
                "Effect::AnswerHp {{ chooser: {}, card: {}, store: {} }}",
                self.name("PlayerSpec", chooser),
                self.var(*card),
                self.var(*store)
            ),
            Effect::ChooseAttack {
                chooser,
                from,
                optional,
                store,
            } => format!(
                "Effect::ChooseAttack {{ chooser: {}, from: {}, optional: {optional}, store: {} }}",
                self.name("PlayerSpec", chooser),
                self.attack_source(from)?,
                self.var(*store)
            ),
            Effect::UseAttack(attack) => format!("Effect::UseAttack({})", self.var(*attack)),
            Effect::UseRecordedAttack {
                player,
                except_gx,
                order,
            } => format!(
                "Effect::UseRecordedAttack {{ player: {}, except_gx: {except_gx}, order: {order:?} }}",
                self.name("PlayerSpec", player),
            ),
            Effect::LetOpponentUse(card) => {
                format!("Effect::LetOpponentUse({})", self.var(*card))
            }
            Effect::UseTrainerEffect(card) => {
                format!("Effect::UseTrainerEffect({})", self.var(*card))
            }
            Effect::Cover { card, pokemon } => format!(
                "Effect::Cover {{ card: {}, pokemon: {} }}",
                self.var(*card),
                self.target(*pokemon)
            ),
            Effect::ReplaceCard { card, pokemon } => format!(
                "Effect::ReplaceCard {{ card: {}, pokemon: {} }}",
                self.var(*card),
                self.target(*pokemon)
            ),
            Effect::PutInPlaceOf { card, pokemon } => format!(
                "Effect::PutInPlaceOf {{ card: {}, pokemon: {} }}",
                self.var(*card),
                self.target(*pokemon)
            ),
            Effect::EndAttackEffects { player } => format!(
                "Effect::EndAttackEffects {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::RecoverConditions { target } => format!(
                "Effect::RecoverConditions {{ target: {} }}",
                self.target(*target)
            ),
            Effect::RecoverCondition { target, condition } => {
                let condition = match condition {
                    Some(condition) => {
                        format!("Some({})", self.name("SpecialCondition", condition))
                    }
                    None => "None".to_owned(),
                };
                let target = self.target(*target);
                format!("Effect::RecoverCondition {{ target: {target}, condition: {condition} }}")
            }
            Effect::AttachThisCard { to } => {
                format!("Effect::AttachThisCard {{ to: {} }}", self.target(*to))
            }
            Effect::AttachTool { cards, to } => format!(
                "Effect::AttachTool {{ cards: {}, to: {} }}",
                self.var(*cards),
                self.target(*to)
            ),
            Effect::SetNumber { value, store } => format!(
                "Effect::SetNumber {{ value: {}, store: {} }}",
                self.expr(value)?,
                self.var(*store)
            ),
            Effect::WinGame { player } => format!(
                "Effect::WinGame {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::KeepMovable { cards, to } => {
                let to = to.as_ref().map(|to| self.name("Destination", to));
                format!(
                    "Effect::KeepMovable {{ cards: {}, to: {} }}",
                    self.var(*cards),
                    to.map_or_else(|| "None".to_owned(), |to| format!("Some({to})"))
                )
            }
            Effect::Exclude { cards, from } => format!(
                "Effect::Exclude {{ cards: {}, from: {} }}",
                self.var(*cards),
                self.var(*from)
            ),
            Effect::ChooseOne { chooser, options } => {
                let options = options.iter().map(|effect| self.effect(effect));
                let options = options.collect::<Result<Vec<_>, _>>()?;
                format!(
                    "Effect::ChooseOne {{ chooser: {}, options: vec![{}] }}",
                    self.name("PlayerSpec", chooser),
                    options.join(", ")
                )
            }
            Effect::LookAtDeckBottom {
                player,
                count,
                store,
            } => format!(
                "Effect::LookAtDeckBottom {{ player: {}, count: {}, store: {} }}",
                self.name("PlayerSpec", player),
                self.expr(count)?,
                self.var(*store)
            ),
            Effect::Damage(spec) if *spec == DamageSpec::new(spec.target, spec.base.clone()) => {
                self.engine("DamageSpec");
                format!(
                    "Effect::Damage(DamageSpec::new({}, {}))",
                    self.target(spec.target),
                    self.expr(&spec.base)?
                )
            }
            Effect::Damage(spec)
                if *spec
                    == (DamageSpec {
                        weakness: WeaknessRule::Never,
                        ..DamageSpec::new(spec.target, spec.base.clone())
                    }) =>
            {
                self.engine("DamageSpec");
                self.engine("WeaknessRule");
                let (target, base) = (self.target(spec.target), self.expr(&spec.base)?);
                format!(
                    "Effect::Damage(DamageSpec {{ weakness: WeaknessRule::Never, ..DamageSpec::new({target}, {base}) }})"
                )
            }
            Effect::PlaceDamageCounters { target, count } => format!(
                "Effect::PlaceDamageCounters {{ target: {}, count: {} }}",
                self.target(*target),
                self.expr(count)?
            ),
            Effect::KnockOut { target } => {
                format!("Effect::KnockOut {{ target: {} }}", self.target(*target))
            }
            Effect::ForEachPokemon {
                pokemon,
                each,
                body,
            } => format!(
                "Effect::ForEachPokemon {{ pokemon: {}, each: {}, body: Box::new({}) }}",
                self.var(*pokemon),
                self.var(*each),
                self.effect(body)?
            ),
            Effect::Listen {
                target,
                trigger,
                duration,
            } => format!(
                "Effect::Listen {{ target: {}, trigger: Box::new({}), duration: {} }}",
                self.target(*target),
                self.trigger(trigger)?,
                self.name("Duration", duration)
            ),
            Effect::ListenForYou { trigger, duration } => format!(
                "Effect::ListenForYou {{ trigger: Box::new({}), duration: {} }}",
                self.trigger(trigger)?,
                self.name("Duration", duration)
            ),
            Effect::Heal { target, amount } => format!(
                "Effect::Heal {{ target: {}, amount: {} }}",
                self.target(*target),
                self.expr(amount)?
            ),
            Effect::Evolve { card, pokemon } => format!(
                "Effect::Evolve {{ card: {}, pokemon: {} }}",
                self.var(*card),
                self.var(*pokemon)
            ),
            Effect::FailAttack => "Effect::FailAttack".to_owned(),
            Effect::EndTurn => "Effect::EndTurn".to_owned(),
            Effect::ExtraTurn => "Effect::ExtraTurn".to_owned(),
            // 関数は対戦中に動くので `ptcg-cards` にあり、番号で指す。
            Effect::Custom(CustomId(id)) => {
                format!("Effect::Custom({}({id}))", self.engine("CustomId"))
            }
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
            Effect::GrantAbility { target, ability } => format!(
                "Effect::GrantAbility {{ target: {}, ability: Box::new({}) }}",
                self.target(*target),
                self.passive(ability)?
            ),
            Effect::ApplyContinuousToPlayer {
                player,
                recipients,
                effect,
                duration,
                per,
            } => {
                let per = match per {
                    Some(per) => format!("Some({})", self.passive_count(*per)?),
                    None => "None".to_owned(),
                };
                format!(
                    "Effect::ApplyContinuousToPlayer {{ player: {}, recipients: {}, effect: {}, duration: {}, per: {per} }}",
                    self.name("PlayerSpec", player),
                    self.recipients(*recipients)?,
                    self.continuous(*effect)?,
                    self.name("Duration", duration)
                )
            }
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
            Effect::Optional {
                chooser: chooser @ PlayerSpec::Opponent,
                effect,
            } => format!(
                "Effect::Optional {{ chooser: {}, effect: Box::new({}) }}",
                self.name("PlayerSpec", chooser),
                self.effect(effect)?
            ),
            Effect::OrderForCoins {
                chooser,
                from,
                store,
            } => format!(
                "Effect::OrderForCoins {{ chooser: {}, from: {}, store: {} }}",
                self.name("PlayerSpec", chooser),
                self.group(*from),
                self.var(*store)
            ),
            Effect::FlipCoinForEach { pokemon, heads } => format!(
                "Effect::FlipCoinForEach {{ pokemon: {}, heads: {} }}",
                self.var(*pokemon),
                self.var(*heads)
            ),
            Effect::Repeat { times, body } => format!(
                "Effect::Repeat {{ times: {}, body: Box::new({}) }}",
                self.expr(times)?,
                self.effect(body)?
            ),
            Effect::Devolve { target, to } => format!(
                "Effect::Devolve {{ target: {}, to: {} }}",
                self.target(*target),
                self.name("Destination", to)
            ),
            Effect::ReturnToHand { target } => {
                format!(
                    "Effect::ReturnToHand {{ target: {} }}",
                    self.target(*target)
                )
            }
            Effect::LosePokemon { target, card_only } => {
                let target = self.target(*target);
                format!("Effect::LosePokemon {{ target: {target}, card_only: {card_only} }}")
            }
            Effect::DiscardPokemon { player, pokemon } => format!(
                "Effect::DiscardPokemon {{ player: {}, pokemon: {} }}",
                self.name("PlayerSpec", player),
                self.var(*pokemon)
            ),
            Effect::PutInActive { card } => {
                format!("Effect::PutInActive {{ card: {} }}", self.var(*card))
            }
            Effect::ChooseNextActive { player } => format!(
                "Effect::ChooseNextActive {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::ChangePrizes { target, change } => format!(
                "Effect::ChangePrizes {{ target: {}, change: {} }}",
                self.target(*target),
                self.name("PrizeChange", change)
            ),
            Effect::ChooseFaceDownPrize { player, store } => format!(
                "Effect::ChooseFaceDownPrize {{ player: {}, store: {} }}",
                self.name("PlayerSpec", player),
                self.var(*store)
            ),
            Effect::ChoosePrizes { up_to, store } => format!(
                "Effect::ChoosePrizes {{ up_to: {up_to}, store: {} }}",
                self.var(*store)
            ),
            Effect::CollectPrizes { player, store } => format!(
                "Effect::CollectPrizes {{ player: {}, store: {} }}",
                self.name("PlayerSpec", player),
                self.var(*store)
            ),
            Effect::PutDeckTopInPrizes { player, count } => format!(
                "Effect::PutDeckTopInPrizes {{ player: {}, count: {} }}",
                self.name("PlayerSpec", player),
                self.expr(count)?
            ),
            Effect::PutDeckTopOnBottom { player } => format!(
                "Effect::PutDeckTopOnBottom {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::PutInPrizes { cards } => {
                format!("Effect::PutInPrizes {{ cards: {} }}", self.var(*cards))
            }
            Effect::LookAtPrizes { player, store } => format!(
                "Effect::LookAtPrizes {{ player: {}, store: {} }}",
                self.name("PlayerSpec", player),
                self.var(*store)
            ),
            Effect::ShufflePrizes { player } => format!(
                "Effect::ShufflePrizes {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::ShowPrize { prize, face_up } => format!(
                "Effect::ShowPrize {{ prize: {}, face_up: {face_up} }}",
                self.var(*prize)
            ),
            Effect::SwapPrize { prize, card } => format!(
                "Effect::SwapPrize {{ prize: {}, card: {} }}",
                self.var(*prize),
                self.var(*card)
            ),
            Effect::PutStadiumInPlay { card, turned } => format!(
                "Effect::PutStadiumInPlay {{ card: {}, turned: {turned:?} }}",
                self.var(*card)
            ),
            Effect::MorePoisonCounters { target, count } => format!(
                "Effect::MorePoisonCounters {{ target: {}, count: {count} }}",
                self.target(*target)
            ),
            Effect::SwapPrizeWithDeckTop { prize } => format!(
                "Effect::SwapPrizeWithDeckTop {{ prize: {} }}",
                self.var(*prize)
            ),
            Effect::ReplacePrizes { player } => format!(
                "Effect::ReplacePrizes {{ player: {} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::ForbidAttack {
                target,
                attack,
                others,
                duration,
            } => format!(
                "Effect::ForbidAttack {{ target: {}, attack: {}, others: {others}, duration: {} }}",
                self.target(*target),
                self.var(*attack),
                self.name("Duration", duration)
            ),
            Effect::TakePrizes { player, count } => format!(
                "Effect::TakePrizes {{ player: {}, count: {count} }}",
                self.name("PlayerSpec", player)
            ),
            Effect::ChooseReceiver {
                energy,
                from,
                filter,
                store,
            } => format!(
                "Effect::ChooseReceiver {{ energy: {}, from: {}, filter: {}, store: {} }}",
                self.var(*energy),
                self.group(*from),
                self.pokemon_filter(*filter)?,
                self.var(*store)
            ),
            Effect::Clear(_) | Effect::Damage(_) => {
                return Err(unsupported(effect));
            }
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
                filter: PokemonFilter::Any,
                card,
                pokemon,
            } => format!(
                "Effect::attach_freely({}, {}, {}, {})",
                self.var(*chosen),
                self.group(*to),
                self.var(*card),
                self.var(*pokemon)
            ),
            Call::AttachFreely {
                chosen,
                to,
                filter,
                card,
                pokemon,
            } => format!(
                "Effect::attach_freely_among({}, {}, {}, {}, {})",
                self.var(*chosen),
                self.group(*to),
                self.pokemon_filter(*filter)?,
                self.var(*card),
                self.var(*pokemon)
            ),
            Call::OneOfEach { kinds } => {
                let kinds = kinds
                    .iter()
                    .map(|(filter, store)| {
                        Ok(format!(
                            "({}, {})",
                            self.card_filter(filter)?,
                            self.var(*store)
                        ))
                    })
                    .collect::<Result<Vec<_>, CodeError>>()?;
                format!(
                    "Effect::search_deck_one_of_each_revealed(vec![{}])",
                    kinds.join(", ")
                )
            }
            Call::MoveEnergy { filter, energy, to } => format!(
                "Effect::move_energy({}, {}, {})",
                self.card_filter(filter)?,
                self.var(*energy),
                self.var(*to)
            ),
            Call::MoveDamageCounters {
                from,
                to,
                up_to,
                vars,
            } => format!(
                "Effect::move_damage_counters({}, {}, {up_to}, [{}])",
                self.group(*from),
                self.group(*to),
                vars.map(|var| self.var(var)).join(", ")
            ),
            Call::DiscardDeckTopUpTo {
                player,
                up_to,
                store,
            } => format!(
                "Effect::discard_deck_top_up_to({}, {up_to}, {})",
                self.name("PlayerSpec", player),
                self.var(*store)
            ),
            Call::LookAndTake {
                end,
                count,
                filter,
                selection,
                looked,
                chosen,
            } => format!(
                "Effect::look_and_take_revealed({}, {}, {}, {}, {}::Hand, {}, {})",
                self.name("DeckEnd", end),
                self.expr(count)?,
                self.card_filter(filter)?,
                self.selection(selection)?,
                self.engine("Destination"),
                self.var(*looked),
                self.var(*chosen)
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
            Expr::FaceDownPrizes(player) => {
                format!("Expr::FaceDownPrizes({})", self.name("PlayerSpec", player))
            }
            Expr::PrizesTakenLastTurn(player) => format!(
                "Expr::PrizesTakenLastTurn({})",
                self.name("PlayerSpec", player)
            ),
            Expr::DamageCounters(target) => {
                format!("Expr::DamageCounters({})", self.target(*target))
            }
            Expr::Energies(target) => format!("Expr::Energies({})", self.target(*target)),
            Expr::EnergiesOf(target, energy) => format!(
                "Expr::EnergiesOf({}, {})",
                self.target(*target),
                self.name("EnergyType", energy)
            ),
            Expr::EnergiesOfEither(target, first, second) => format!(
                "Expr::EnergiesOfEither({}, {}, {})",
                self.target(*target),
                self.name("EnergyType", first),
                self.name("EnergyType", second)
            ),
            Expr::EnergiesOverCostOf(energy) => format!(
                "Expr::EnergiesOverCostOf({})",
                self.name("EnergyType", energy)
            ),
            Expr::Count(var) => format!("Expr::Count({})", self.var(*var)),
            Expr::TypesOf(var) => format!("Expr::TypesOf({})", self.var(*var)),
            Expr::PrintedHpOf(var) => format!("Expr::PrintedHpOf({})", self.var(*var)),
            Expr::EnergiesAmong(var, energy) => format!(
                "Expr::EnergiesAmong({}, {})",
                self.var(*var),
                self.name("EnergyType", energy)
            ),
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
            Expr::SelectableCards { from, filter } => format!(
                "Expr::SelectableCards {{ from: {}, filter: {} }}",
                self.source(*from),
                self.card_filter(filter)?
            ),
            Expr::PokemonMatching { from, filter } => format!(
                "Expr::PokemonMatching {{ from: {}, filter: {} }}",
                self.group(*from),
                self.pokemon_filter(*filter)?
            ),
            Expr::TypesOn(target) => format!("Expr::TypesOn({})", self.target(*target)),
            Expr::RetreatCost(target) => format!("Expr::RetreatCost({})", self.target(*target)),
            Expr::RemainingCounters(target) => {
                format!("Expr::RemainingCounters({})", self.target(*target))
            }
            Expr::DamageDealt => "Expr::DamageDealt".to_owned(),
            Expr::CountersReceived => "Expr::CountersReceived".to_owned(),
            Expr::AttackDamageTaken(target) => {
                format!("Expr::AttackDamageTaken({})", self.target(*target))
            }
            Expr::TimesPicked { picked, pokemon } => format!(
                "Expr::TimesPicked {{ picked: {}, pokemon: {} }}",
                self.var(*picked),
                self.var(*pokemon)
            ),
            Expr::Holds(cond) => format!("Expr::Holds(Box::new({}))", self.cond(cond)?),
            Expr::BenchRoom(player) => {
                format!("Expr::BenchRoom({})", self.name("PlayerSpec", player))
            }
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
            Cond::MovedFromBenchLastTurn(target) => {
                format!("Cond::MovedFromBenchLastTurn({})", self.target(*target))
            }
            Cond::DamagedInActive(target) => {
                format!("Cond::DamagedInActive({})", self.target(*target))
            }
            Cond::RetreatedLastTurn(target) => {
                format!("Cond::RetreatedLastTurn({})", self.target(*target))
            }
            Cond::AttackCoinTails(target) => {
                format!("Cond::AttackCoinTails({})", self.target(*target))
            }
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
            Cond::And(conds) => {
                let conds = conds
                    .iter()
                    .map(|cond| self.cond(cond))
                    .collect::<Result<Vec<_>, _>>()?;
                format!("Cond::And(vec![{}])", conds.join(", "))
            }
            Cond::KnockedOutLastTurn(player) => format!(
                "Cond::KnockedOutLastTurn({})",
                self.name("PlayerSpec", player)
            ),
            Cond::FirstTurnOf(player) => {
                format!("Cond::FirstTurnOf({})", self.name("PlayerSpec", player))
            }
            Cond::IsActive(target) => format!("Cond::IsActive({})", self.target(*target)),
            Cond::HandsShareName => "Cond::HandsShareName".to_owned(),
            Cond::OpponentIsAffected => "Cond::OpponentIsAffected".to_owned(),
            Cond::VstarPowerUsed(player) => {
                format!("Cond::VstarPowerUsed({})", self.name("PlayerSpec", player))
            }
            Cond::GxAttackedLastTurn(player) => format!(
                "Cond::GxAttackedLastTurn({})",
                self.name("PlayerSpec", player)
            ),
            Cond::GxAttackUsed(player) => {
                format!("Cond::GxAttackUsed({})", self.name("PlayerSpec", player))
            }
            Cond::UnderEffectThisTurn {
                player,
                recipients,
                effect,
            } => {
                let effect = self.continuous(**effect)?;
                format!(
                    "Cond::UnderEffectThisTurn {{ player: {}, recipients: Box::new({}), effect: Box::new({effect}) }}",
                    self.name("PlayerSpec", player),
                    self.recipients(**recipients)?
                )
            }
            Cond::UsedAbilityNamed(player, name) => {
                let position = self.names.iter().position(|n| n == name);
                let position = position.ok_or(CodeError::UnnamedCard)?;
                format!(
                    "Cond::UsedAbilityNamed({}, p.card_name({position})?.to_owned())",
                    self.name("PlayerSpec", player)
                )
            }
            Cond::KnockedOutLastTurnWhere {
                player,
                pokemon,
                when,
            } => format!(
                "Cond::KnockedOutLastTurnWhere {{ player: {}, pokemon: {}, when: {} }}",
                self.name("PlayerSpec", player),
                self.pokemon_filter(*pokemon)?,
                self.knock_out_condition(*when)?
            ),
            Cond::KnockedOutByThisAttack(player) => format!(
                "Cond::KnockedOutByThisAttack({})",
                self.name("PlayerSpec", player)
            ),
            Cond::SecondPlayersFirstTurn => "Cond::SecondPlayersFirstTurn".to_owned(),
            Cond::PlayedThisTurn(player, filter) => format!(
                "Cond::PlayedThisTurn({}, {})",
                self.name("PlayerSpec", player),
                self.card_filter(filter)?
            ),
            Cond::HasPreEvolution(target) => {
                format!("Cond::HasPreEvolution({})", self.target(*target))
            }
            Cond::SameNameMayRemain(player) => {
                format!(
                    "Cond::SameNameMayRemain({})",
                    self.name("PlayerSpec", player)
                )
            }
            Cond::EnergiesOverCost(more) => format!("Cond::EnergiesOverCost({more})"),
            Cond::HasEnergyFor(attack) => format!("Cond::HasEnergyFor({})", self.var(*attack)),
            Cond::EnergiesOverCostOfEach(types) => {
                let types: Vec<String> = types
                    .iter()
                    .map(|energy_type| self.name("EnergyType", energy_type))
                    .collect();
                format!("Cond::EnergiesOverCostOfEach(vec![{}])", types.join(", "))
            }
            Cond::AttackedLastTurn {
                player,
                user,
                attack,
            } => {
                self.engine("LastAttacker");
                let user = match user {
                    LastAttacker::Any => "LastAttacker::Any".to_owned(),
                    LastAttacker::This => "LastAttacker::This".to_owned(),
                    LastAttacker::OtherWithTag(tag) => {
                        format!("LastAttacker::OtherWithTag({})", self.tag(*tag)?)
                    }
                    LastAttacker::Named(card) => {
                        format!("LastAttacker::Named({})", self.card(*card)?)
                    }
                };
                let attack = match attack {
                    Some(name) => {
                        let position = self.names.iter().position(|n| n == name);
                        let position = position.ok_or(CodeError::UnnamedCard)?;
                        format!("Some(p.card_name({position})?.to_owned())")
                    }
                    None => "None".to_owned(),
                };
                format!(
                    "Cond::AttackedLastTurn {{ player: {}, user: {user}, attack: {attack} }}",
                    self.name("PlayerSpec", player)
                )
            }
            Cond::Resists(target, energy) => format!(
                "Cond::Resists({}, {})",
                self.target(*target),
                self.name("EnergyType", energy)
            ),
            Cond::WeakToTypeOf(weak, of) => format!(
                "Cond::WeakToTypeOf({}, {})",
                self.target(*weak),
                self.target(*of)
            ),
            Cond::Matches(target, filter) => format!(
                "Cond::Matches({}, {})",
                self.target(*target),
                self.pokemon_filter(*filter)?
            ),
            Cond::Evolved(target) => format!("Cond::Evolved({})", self.target(*target)),
            Cond::EvolvedFrom(target, card) => format!(
                "Cond::EvolvedFrom({}, {})",
                self.target(*target),
                self.card(*card)?
            ),
            Cond::ToolAttachedFromHand(target) => {
                format!("Cond::ToolAttachedFromHand({})", self.target(*target))
            }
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
            ContinuousEffect::Can(action) => {
                format!(
                    "ContinuousEffect::Can({})",
                    self.name("PokemonAction", &action)
                )
            }
            ContinuousEffect::CannotUseAttack(index) => {
                format!("ContinuousEffect::CannotUseAttack({})", self.attack(index)?)
            }
            ContinuousEffect::NoAttackDamage(when) => format!(
                "ContinuousEffect::NoAttackDamage({})",
                self.name("DamageCondition", &when)
            ),
            ContinuousEffect::NoAttackDamageFrom(kind) => format!(
                "ContinuousEffect::NoAttackDamageFrom({})",
                self.attacker_kind(kind)?
            ),
            ContinuousEffect::NoAttackDamageFromOpponents(kind) => format!(
                "ContinuousEffect::NoAttackDamageFromOpponents({})",
                self.attacker_kind(kind)?
            ),
            ContinuousEffect::DamageToOpponentsActiveWithTag { amount, tag } => format!(
                "ContinuousEffect::DamageToOpponentsActiveWithTag {{ amount: {amount}, tag: {} }}",
                self.tag(tag)?
            ),
            ContinuousEffect::UseAttacksOf(lender) => format!(
                "ContinuousEffect::UseAttacksOf({})",
                self.name("AttackLender", &lender)
            ),
            ContinuousEffect::AttackTwice { own_only } => {
                format!("ContinuousEffect::AttackTwice {{ own_only: {own_only} }}")
            }
            ContinuousEffect::NoWeakness => "ContinuousEffect::NoWeakness".to_owned(),
            ContinuousEffect::NoResistance => "ContinuousEffect::NoResistance".to_owned(),
            ContinuousEffect::IgnoresOpponentsActiveEffects => {
                "ContinuousEffect::IgnoresOpponentsActiveEffects".to_owned()
            }
            ContinuousEffect::NegateAbilities => "ContinuousEffect::NegateAbilities".to_owned(),
            ContinuousEffect::NegateAbilitiesOutOfPlay(holder) => {
                self.engine("AbilityHolder");
                let holder = match holder {
                    AbilityHolder::OfStage(stage) => {
                        format!("OfStage({})", self.name("Stage", &stage))
                    }
                    AbilityHolder::ExceptType(energy) => {
                        format!("ExceptType({})", self.name("EnergyType", &energy))
                    }
                    AbilityHolder::ExceptSkill(skill) => {
                        format!("ExceptSkill({})", self.skill(skill)?)
                    }
                    AbilityHolder::TaggedExceptSkill { tag, except } => format!(
                        "TaggedExceptSkill {{ tag: {}, except: {} }}",
                        self.tag(tag)?,
                        self.skill(except)?
                    ),
                    AbilityHolder::Any => "Any".to_owned(),
                    AbilityHolder::AnyInDiscard => "AnyInDiscard".to_owned(),
                };
                format!("ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::{holder})")
            }
            ContinuousEffect::NegateSelfKnockOutAbilities => {
                "ContinuousEffect::NegateSelfKnockOutAbilities".to_owned()
            }
            ContinuousEffect::EvolveAnyTurn => "ContinuousEffect::EvolveAnyTurn".to_owned(),
            ContinuousEffect::EvolveOnEnteredTurnToAny => {
                "ContinuousEffect::EvolveOnEnteredTurnToAny".to_owned()
            }
            ContinuousEffect::EvolvesFromHandHealingAs(name) => format!(
                "ContinuousEffect::EvolvesFromHandHealingAs({})",
                self.card(name)?
            ),
            ContinuousEffect::EvolvesFromHandInto(stage) => format!(
                "ContinuousEffect::EvolvesFromHandInto({})",
                self.name("Stage", &stage)
            ),
            ContinuousEffect::AttackOnFirstTurn => "ContinuousEffect::AttackOnFirstTurn".to_owned(),
            ContinuousEffect::MorePrizes { count, from } => {
                self.engine("PrizeSource");
                let from = match from {
                    PrizeSource::Any => "PrizeSource::Any".to_owned(),
                    PrizeSource::Active => "PrizeSource::Active".to_owned(),
                    PrizeSource::ActiveWithEitherTag(first, second) => format!(
                        "PrizeSource::ActiveWithEitherTag({}, {})",
                        self.tag(first)?,
                        self.tag(second)?
                    ),
                    PrizeSource::OfStage(stage) => {
                        format!("PrizeSource::OfStage({})", self.name("Stage", &stage))
                    }
                    PrizeSource::ActiveUntilKnockedOut => {
                        "PrizeSource::ActiveUntilKnockedOut".to_owned()
                    }
                };
                format!("ContinuousEffect::MorePrizes {{ count: {count}, from: {from} }}")
            }
            ContinuousEffect::NegateTools => "ContinuousEffect::NegateTools".to_owned(),
            ContinuousEffect::NoRetreatCost => "ContinuousEffect::NoRetreatCost".to_owned(),
            ContinuousEffect::AddType(energy) => format!(
                "ContinuousEffect::AddType({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::AttackCostLessOf { energy_type, count } => format!(
                "ContinuousEffect::AttackCostLessOf {{ energy_type: {}, count: {count} }}",
                self.name("EnergyType", &energy_type)
            ),
            ContinuousEffect::TypeIs(energy) => format!(
                "ContinuousEffect::TypeIs({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::EnergiesAre(energy) => format!(
                "ContinuousEffect::EnergiesAre({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::EvolveOnEnteredTurn(energy) => format!(
                "ContinuousEffect::EvolveOnEnteredTurn({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::MaxHp(more) => format!("ContinuousEffect::MaxHp({more})"),
            ContinuousEffect::RetreatCost(more) => format!("ContinuousEffect::RetreatCost({more})"),
            ContinuousEffect::NoOwnersTrainerEffects(kind) => format!(
                "ContinuousEffect::NoOwnersTrainerEffects({})",
                self.name("TrainerKind", &kind)
            ),
            ContinuousEffect::NoTrainerEffects(kind) => format!(
                "ContinuousEffect::NoTrainerEffects({})",
                self.name("TrainerKind", &kind)
            ),
            ContinuousEffect::NoCondition(immunity) => {
                format!("ContinuousEffect::NoCondition({})", self.immunity(immunity))
            }
            ContinuousEffect::RecoversFrom(immunity) => {
                format!(
                    "ContinuousEffect::RecoversFrom({})",
                    self.immunity(immunity)
                )
            }
            ContinuousEffect::NegateSpecialEnergy(units) => {
                format!("ContinuousEffect::NegateSpecialEnergy({units})")
            }
            ContinuousEffect::CannotAttachSpecialEnergy => {
                "ContinuousEffect::CannotAttachSpecialEnergy".to_owned()
            }
            ContinuousEffect::PrizesTakenDiscarded(when) => format!(
                "ContinuousEffect::PrizesTakenDiscarded({})",
                self.knock_out_condition(when)?
            ),
            ContinuousEffect::PrizesTakenOncePerGame { amount, when } => format!(
                "ContinuousEffect::PrizesTakenOncePerGame {{ amount: {amount}, when: {} }}",
                self.knock_out_condition(when)?
            ),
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
                self.knock_out_condition(when)?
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
            ContinuousEffect::NoCountersFromOpponentsAttacks(kind) => format!(
                "ContinuousEffect::NoCountersFromOpponentsAttacks({})",
                self.attacker_kind(kind)?
            ),
            ContinuousEffect::CannotPlay(kind) => format!(
                "ContinuousEffect::CannotPlay({})",
                self.name("TrainerKind", &kind)
            ),
            ContinuousEffect::CannotPlayWithTag(tag) => {
                format!("ContinuousEffect::CannotPlayWithTag({})", self.tag(tag)?)
            }
            ContinuousEffect::NoAttackCost => "ContinuousEffect::NoAttackCost".to_owned(),
            ContinuousEffect::NoColorlessAttackCost => {
                "ContinuousEffect::NoColorlessAttackCost".to_owned()
            }
            ContinuousEffect::WeaknessTimes(times) => {
                format!("ContinuousEffect::WeaknessTimes({times})")
            }
            ContinuousEffect::DamageToOpponentsActiveEvolved(amount) => {
                format!("ContinuousEffect::DamageToOpponentsActiveEvolved({amount})")
            }
            ContinuousEffect::RetreatNeedsHeads => "ContinuousEffect::RetreatNeedsHeads".to_owned(),
            ContinuousEffect::NoHeal => "ContinuousEffect::NoHeal".to_owned(),
            ContinuousEffect::ReflipAttackCoins { limit, any_player } => format!(
                "ContinuousEffect::ReflipAttackCoins {{ limit: {}, any_player: {any_player} }}",
                self.name("ReflipLimit", &limit)
            ),
            ContinuousEffect::NoAttackEffectsFrom(kind) => format!(
                "ContinuousEffect::NoAttackEffectsFrom({})",
                self.attacker_kind(kind)?
            ),
            ContinuousEffect::LessAttackDamageOnHeads(less) => {
                format!("ContinuousEffect::LessAttackDamageOnHeads({less})")
            }
            ContinuousEffect::AddTag(tag) => {
                format!("ContinuousEffect::AddTag({})", self.tag(tag)?)
            }
            ContinuousEffect::DamageToActive(more) => {
                format!("ContinuousEffect::DamageToActive({more})")
            }
            ContinuousEffect::DamageToType {
                amount,
                energy_type,
            } => format!(
                "ContinuousEffect::DamageToType {{ amount: {amount}, energy_type: {} }}",
                self.name("EnergyType", &energy_type)
            ),
            ContinuousEffect::RetreatEnergyToHand => {
                "ContinuousEffect::RetreatEnergyToHand".to_owned()
            }
            ContinuousEffect::BasicRetreatEnergyToHand => {
                "ContinuousEffect::BasicRetreatEnergyToHand".to_owned()
            }
            ContinuousEffect::SupporterLimit(count) => {
                format!("ContinuousEffect::SupporterLimit({count})")
            }
            ContinuousEffect::ToolCapacity(count) => {
                format!("ContinuousEffect::ToolCapacity({count})")
            }
            ContinuousEffect::OnlyTypeInPlay(energy) => format!(
                "ContinuousEffect::OnlyTypeInPlay({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::BenchCapacity(count) => {
                format!("ContinuousEffect::BenchCapacity({count})")
            }
            ContinuousEffect::AvoidAttackDamageOnHeads
            | ContinuousEffect::SurviveAttackOnHeads
            | ContinuousEffect::SurviveAttackThenDiscard
            | ContinuousEffect::NoCountersFromOpponents
            | ContinuousEffect::NoStadiumEffects
            | ContinuousEffect::KeepsDeck
            | ContinuousEffect::DiscardsNextStadium
            | ContinuousEffect::ChoosesNextCoin
            | ContinuousEffect::PoisonFollowsTrainerSwitch
            | ContinuousEffect::ReturnsFromActiveToDeck
            | ContinuousEffect::CannotTakeFromDiscard
            | ContinuousEffect::KeepsTrainersInDiscard
            | ContinuousEffect::KeepsEnergies { .. }
            | ContinuousEffect::SupportersOnlyDraw(_)
            | ContinuousEffect::NoSupporterEffectsOnPlayer
            | ContinuousEffect::NoAttackEffectsOnPlayer
            | ContinuousEffect::CoinsAreTails
            | ContinuousEffect::CannotEvolveByHand
            | ContinuousEffect::SleepCoins(_)
            | ContinuousEffect::OnlyInSetup
            | ContinuousEffect::NoOpponentsEffects
            | ContinuousEffect::NoOpponentsAbilityEffects
            | ContinuousEffect::CountersCannotMove
            | ContinuousEffect::StaysInDiscard
            | ContinuousEffect::StadiumIgnoresTrainers
            | ContinuousEffect::KnockedOutToLostZone
            | ContinuousEffect::PrizesToLostZone
            | ContinuousEffect::NoEnergyFromHand
            | ContinuousEffect::CannotReturnToHand
            | ContinuousEffect::CannotEvolveFromHand
            | ContinuousEffect::TrainersNeedHeads
            | ContinuousEffect::DamageToOpponentsActiveWithAbility(_)
            | ContinuousEffect::DamageToOpponentsBench(_)
            | ContinuousEffect::IgnoresResistance
            | ContinuousEffect::IgnoresWeakness
            | ContinuousEffect::DiscardedToHand
            | ContinuousEffect::KnocksOutToLostZone
            | ContinuousEffect::NoDamageFromOwnAttacks
            | ContinuousEffect::KeepsBasicEnergies
            | ContinuousEffect::MaxHpIs(_)
            | ContinuousEffect::ResistanceMinus(_)
            | ContinuousEffect::CannotUseGxAttacks
            | ContinuousEffect::GxAttackAgain
            | ContinuousEffect::CannotPlayFromHand
            | ContinuousEffect::AnyNumberOfEnergiesFromHand
            | ContinuousEffect::HealsDouble
            | ContinuousEffect::HealsOnEvolving
            | ContinuousEffect::EvolvesFromHandAnyTurn
            | ContinuousEffect::TwoEnergiesFromHand
            | ContinuousEffect::AddTypesOfOwnBench
            | ContinuousEffect::TypesOfOwnBasicEnergy
            | ContinuousEffect::AttackAsleepOrParalyzed
            | ContinuousEffect::EnergyFromHandNeedsHeads
            | ContinuousEffect::TurnDraw(_)
            | ContinuousEffect::CalculatesWeaknessOnBench
            | ContinuousEffect::TypesOfOpponentsActive
            | ContinuousEffect::NegateStadiums
            | ContinuousEffect::AttackCostLess(_) => self.name("ContinuousEffect", &effect),
            ContinuousEffect::NegateToolsExcept(card) => {
                format!("ContinuousEffect::NegateToolsExcept({})", self.card(card)?)
            }
            ContinuousEffect::TurnContinuesAfter(card) => {
                format!("ContinuousEffect::TurnContinuesAfter({})", self.card(card)?)
            }
            ContinuousEffect::TurnContinuesOnEvolvingInto(card) => format!(
                "ContinuousEffect::TurnContinuesOnEvolvingInto({})",
                self.card(card)?
            ),
            ContinuousEffect::KeepsConditionOnHeads(condition) => format!(
                "ContinuousEffect::KeepsConditionOnHeads({})",
                self.name("SpecialCondition", &condition)
            ),
            ContinuousEffect::DamageToOpponents {
                amount,
                to,
                receiver,
            } => {
                let to = self.name("Position", &to);
                self.engine("DamageReceiver");
                let receiver = match receiver {
                    DamageReceiver::WithTag(tag) => format!("WithTag({})", self.tag(tag)?),
                    DamageReceiver::OfType(energy) => {
                        format!("OfType({})", self.name("EnergyType", &energy))
                    }
                    DamageReceiver::OfAttackersWeakness => "OfAttackersWeakness".to_owned(),
                };
                format!(
                    "ContinuousEffect::DamageToOpponents {{ amount: {amount}, to: {to}, receiver: DamageReceiver::{receiver} }}"
                )
            }
            ContinuousEffect::AttackCostNamed { attack, amount } => format!(
                "ContinuousEffect::AttackCostNamed {{ attack: {}({})?, amount: {amount} }}",
                self.helper("attack_name"),
                self.skill_name(attack)?
            ),
            ContinuousEffect::CoinsOfAttack { attack, count } => format!(
                "ContinuousEffect::CoinsOfAttack {{ attack: {}({})?, count: {count} }}",
                self.helper("attack_name"),
                self.skill_name(attack)?
            ),
            ContinuousEffect::AttackCostBecomes {
                attack,
                energy_type,
                count,
            } => format!(
                "ContinuousEffect::AttackCostBecomes {{ attack: {}, energy_type: {}, count: {count} }}",
                self.attack(attack)?,
                self.name("EnergyType", &energy_type)
            ),
            ContinuousEffect::NoAttackDamageOf { size, when } => format!(
                "ContinuousEffect::NoAttackDamageOf {{ size: {}, when: {} }}",
                self.name("DamageSize", &size),
                self.name("DamageCondition", &when)
            ),
            ContinuousEffect::KeepsCondition(condition) => format!(
                "ContinuousEffect::KeepsCondition({})",
                self.name("SpecialCondition", &condition)
            ),
            ContinuousEffect::EvolvesFromHandAs { name, into } => format!(
                "ContinuousEffect::EvolvesFromHandAs {{ name: {}, into: {} }}",
                self.card(name)?,
                self.tag(into)?
            ),
            ContinuousEffect::CannotPlayPokemonWithAbility { except } => {
                let except = match except {
                    Some(tag) => format!("Some({})", self.tag(tag)?),
                    None => "None".to_owned(),
                };
                format!("ContinuousEffect::CannotPlayPokemonWithAbility {{ except: {except} }}")
            }
            ContinuousEffect::DamageTakenThenDiscard { amount, from } => format!(
                "ContinuousEffect::DamageTakenThenDiscard {{ amount: {amount}, from: {} }}",
                self.attacker_kind(from)?
            ),
            ContinuousEffect::BasicEnergyUnits { energy_type, units } => format!(
                "ContinuousEffect::BasicEnergyUnits {{ energy_type: {}, units: {units} }}",
                self.name("EnergyType", &energy_type)
            ),
            ContinuousEffect::WeaknessNotCalculated(energy) => format!(
                "ContinuousEffect::WeaknessNotCalculated({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::WeaknessType(energy) => format!(
                "ContinuousEffect::WeaknessType({})",
                self.name("EnergyType", &energy)
            ),
            ContinuousEffect::AttackCostOf { attack, amount } => format!(
                "ContinuousEffect::AttackCostOf {{ attack: {}, amount: {amount} }}",
                self.attack(attack)?
            ),
            ContinuousEffect::NoAttackEffectsFromOpponents(kind) => format!(
                "ContinuousEffect::NoAttackEffectsFromOpponents({})",
                self.attacker_kind(kind)?
            ),
            ContinuousEffect::DamageTakenFromOpponents { amount, from } => format!(
                "ContinuousEffect::DamageTakenFromOpponents {{ amount: {amount}, from: {} }}",
                self.attacker_kind(from)?
            ),
            ContinuousEffect::AttackDamage { attack, change } => format!(
                "ContinuousEffect::AttackDamage {{ attack: {}, change: {} }}",
                self.attack(attack)?,
                self.name("BaseDamageChange", &change)
            ),
            ContinuousEffect::KnockedOutEnergiesToHand(when) => format!(
                "ContinuousEffect::KnockedOutEnergiesToHand({})",
                self.knock_out_condition(when)?
            ),
            ContinuousEffect::KnockedOutToHand(when) => format!(
                "ContinuousEffect::KnockedOutToHand({})",
                self.knock_out_condition(when)?
            ),
            ContinuousEffect::NoPrizesTaken(when) => format!(
                "ContinuousEffect::NoPrizesTaken({})",
                self.knock_out_condition(when)?
            ),
            // ほかのカードのワザの形は、かけるときにエンジンが作る。
            ContinuousEffect::CannotUseAttackOf(_)
            | ContinuousEffect::OnlyAttackOf(_)
            | ContinuousEffect::AttackDamageOf { .. } => {
                return Err(unsupported(&effect));
            }
        })
    }

    /// 効果文に名前が書かれたワザ。並び順はカードごとに違うので、読み込みのときに名前から引く。
    fn attack(&mut self, index: AttackIndex) -> Code {
        let name = self.attacks.get(usize::from(index.0));
        let position = name.and_then(|name| {
            let name = normalize(name);
            self.names.iter().position(|n| *n == name)
        });
        let position = position.ok_or(CodeError::UnnamedAttack(index))?;
        Ok(format!("p.attack({position})?"))
    }

    fn immunity(&mut self, immunity: ConditionImmunity) -> String {
        self.engine("ConditionImmunity");
        match immunity {
            ConditionImmunity::All => "ConditionImmunity::All".to_owned(),
            ConditionImmunity::Only(condition) => format!(
                "ConditionImmunity::Only({})",
                self.name("SpecialCondition", &condition)
            ),
        }
    }

    /// 特殊エネルギーの定義。
    pub(crate) fn special_energy(&mut self, def: &SpecialEnergyDef) -> Code {
        let SpecialEnergyDef {
            provisions,
            attach_to,
            passives,
            triggers,
            discarded_at_end_of_turn,
            hand_cost,
            attachable_as_prize,
            returned_when_discarded,
        } = def;
        let provisions = provisions
            .iter()
            .map(|provision| self.provision(provision))
            .collect::<Result<Vec<_>, _>>()?;
        let mut fields = vec![format!("provisions: vec![{}]", provisions.join(", "))];
        if let Some(to) = attach_to {
            let to = match to {
                AttachTo::Tagged(tag) => format!("Tagged({})", self.tag(*tag)?),
                AttachTo::OfType(t) => format!("OfType({})", self.name("EnergyType", t)),
                AttachTo::Evolved => "Evolved".to_owned(),
            };
            fields.push(format!(
                "attach_to: Some({}::{to})",
                self.engine("AttachTo")
            ));
        }
        if !passives.is_empty() {
            fields.push(format!("passives: {}", self.passives(passives)?));
        }
        if !triggers.is_empty() {
            let triggers = triggers
                .iter()
                .map(|trigger| self.trigger(trigger))
                .collect::<Result<Vec<_>, _>>()?;
            fields.push(format!("triggers: vec![{}]", triggers.join(", ")));
        }
        if let Some(turn) = discarded_at_end_of_turn {
            let turn = self.name("DiscardTurn", turn);
            fields.push(format!("discarded_at_end_of_turn: Some({turn})"));
        }
        if *hand_cost > 0 {
            fields.push(format!("hand_cost: {hand_cost}"));
        }
        if *attachable_as_prize {
            fields.push("attachable_as_prize: true".to_owned());
        }
        if *returned_when_discarded {
            fields.push("returned_when_discarded: true".to_owned());
        }
        let name = self.engine("SpecialEnergyDef");
        fields.push(format!("..{name}::default()"));
        Ok(format!("{name} {{ {} }}", fields.join(", ")))
    }

    fn provision(&mut self, provision: &Provision) -> Code {
        let Provision {
            provides,
            units,
            when,
        } = provision;
        let provides = match provides {
            Provides::Type(t) => format!("Type({})", self.name("EnergyType", t)),
            Provides::AllTypes => "AllTypes".to_owned(),
            Provides::TwoTypes(a, b) => format!(
                "TwoTypes({}, {})",
                self.name("EnergyType", a),
                self.name("EnergyType", b)
            ),
            Provides::OfAnyType(types) => {
                let types = types.iter().map(|energy| match energy {
                    Some(energy) => format!("Some({})", self.name("EnergyType", energy)),
                    None => "None".to_owned(),
                });
                let types: Vec<String> = types.collect();
                format!("OfAnyType([{}])", types.join(", "))
            }
        };
        let mut code = format!(
            "{}::new({}::{provides}, {units})",
            self.engine("Provision"),
            self.engine("Provides")
        );
        if !when.is_empty() {
            let mut whens = Vec::new();
            for when in when {
                let name = match when {
                    ProvidesWhen::OnPokemonWith(tag) => {
                        format!("OnPokemonWith({})", self.tag(*tag)?)
                    }
                    ProvidesWhen::OnPokemonWithout(tag) => {
                        format!("OnPokemonWithout({})", self.tag(*tag)?)
                    }
                    ProvidesWhen::OnBasic
                    | ProvidesWhen::OnEvolved
                    | ProvidesWhen::OnStage2
                    | ProvidesWhen::MorePrizesRemaining
                    | ProvidesWhen::Stage2InPlay(_)
                    | ProvidesWhen::WithOtherSpecialEnergy => format!("{when:?}"),
                };
                whens.push(format!("{}::{name}", self.engine("ProvidesWhen")));
            }
            let _ = write!(code, ".only_when([{}])", whens.join(", "));
        }
        Ok(code)
    }

    fn attacker_kind(&mut self, kind: AttackerKind) -> Code {
        self.engine("AttackerKind");
        Ok(match kind {
            AttackerKind::Basic
            | AttackerKind::BasicExceptColorless
            | AttackerKind::Evolved
            | AttackerKind::WithAbility
            | AttackerKind::WithSpecialEnergy
            | AttackerKind::UsingGxAttack => self.name("AttackerKind", &kind),
            AttackerKind::OfType(energy) => {
                format!("AttackerKind::OfType({})", self.name("EnergyType", &energy))
            }
            AttackerKind::ExceptType(energy) => format!(
                "AttackerKind::ExceptType({})",
                self.name("EnergyType", &energy)
            ),
            AttackerKind::OfStage(stage) => {
                format!("AttackerKind::OfStage({})", self.name("Stage", &stage))
            }
            AttackerKind::OfTypeWithTag(energy, tag) => format!(
                "AttackerKind::OfTypeWithTag({}, {})",
                self.name("EnergyType", &energy),
                self.tag(tag)?
            ),
            AttackerKind::WithBothTags(first, second) => format!(
                "AttackerKind::WithBothTags({}, {})",
                self.tag(first)?,
                self.tag(second)?
            ),
            AttackerKind::WithAbilityAndTag(tag) => {
                format!("AttackerKind::WithAbilityAndTag({})", self.tag(tag)?)
            }
            AttackerKind::OfAnyType(types) => {
                let types = types.iter().map(|energy| match energy {
                    Some(energy) => format!("Some({})", self.name("EnergyType", energy)),
                    None => "None".to_owned(),
                });
                let types: Vec<String> = types.collect();
                format!("AttackerKind::OfAnyType([{}])", types.join(", "))
            }
            AttackerKind::WithTag(tag) => {
                format!("AttackerKind::WithTag({})", self.tag(tag)?)
            }
            AttackerKind::WithTagExcept(tag, card) => format!(
                "AttackerKind::WithTagExcept({}, {})",
                self.tag(tag)?,
                self.card(card)?
            ),
            AttackerKind::BasicWithTag(tag) => {
                format!("AttackerKind::BasicWithTag({})", self.tag(tag)?)
            }
            AttackerKind::WithAbilityExcept(named) => {
                format!("AttackerKind::WithAbilityExcept({})", self.card(named)?)
            }
            AttackerKind::EnergiesAtMost(most) => format!("AttackerKind::EnergiesAtMost({most})"),
            AttackerKind::RemainingHpAtMost(hp) => {
                format!(
                    "AttackerKind::RemainingHpAtMost({}({}))",
                    self.engine("Hp"),
                    hp.0
                )
            }
            AttackerKind::InCondition(condition) => format!(
                "AttackerKind::InCondition({})",
                self.name("SpecialCondition", &condition)
            ),
        })
    }

    fn knock_out_condition(&mut self, when: KnockOutCondition) -> Code {
        self.engine("KnockOutCondition");
        Ok(match when {
            KnockOutCondition::Any => "KnockOutCondition::Any".to_owned(),
            KnockOutCondition::AttackDamage(when) => format!(
                "KnockOutCondition::AttackDamage({})",
                self.name("DamageCondition", &when)
            ),
            KnockOutCondition::AttackDamageInActive(when) => format!(
                "KnockOutCondition::AttackDamageInActive({})",
                self.name("DamageCondition", &when)
            ),
            KnockOutCondition::AttackDamageFromOpponentsWithTag(tag) => format!(
                "KnockOutCondition::AttackDamageFromOpponentsWithTag({})",
                self.tag(tag)?
            ),
            KnockOutCondition::AttackDamageFromOpponentsAtFullHp => {
                "KnockOutCondition::AttackDamageFromOpponentsAtFullHp".to_owned()
            }
        })
    }

    fn recipients(&mut self, recipients: Recipients) -> Code {
        self.engine("Recipients");
        Ok(match recipients {
            Recipients::This => "Recipients::This".to_owned(),
            Recipients::Players(whose) => {
                format!("Recipients::Players({})", self.name("Whose", &whose))
            }
            Recipients::PlayersWith(whose, tag) => format!(
                "Recipients::PlayersWith({}, {})",
                self.name("Whose", &whose),
                self.tag(tag)?
            ),
            Recipients::Field(filter) => {
                format!("Recipients::Field({})", self.field_filter(filter)?)
            }
        })
    }

    fn field_filter(&mut self, filter: FieldFilter) -> Code {
        let FieldFilter {
            whose,
            position,
            with_ability,
            exclude_this,
            pokemon_type,
            or_type,
            except_type,
            stage,
            tag,
            energy,
            except_name,
            name,
            except_skill,
            state,
            with_tool,
            name_contains,
            skill,
            evolves_from,
        } = filter;
        let mut code = format!(
            "{}::new({}, {})",
            self.engine("FieldFilter"),
            self.name("Whose", &whose),
            self.name("Position", &position)
        );
        if let Some(energy) = pokemon_type {
            let energy = self.name("EnergyType", &energy);
            let _ = match or_type {
                Some(other) => {
                    let other = self.name("EnergyType", &other);
                    write!(code, ".of_either_type({energy}, {other})")
                }
                None => write!(code, ".of_type({energy})"),
            };
        }
        if let Some(energy) = except_type {
            let _ = write!(code, ".except_type({})", self.name("EnergyType", &energy));
        }
        if with_tool {
            code.push_str(".with_tool()");
        }
        if let Some(part) = name_contains {
            let _ = write!(code, ".name_contains({})", self.name_part(part)?);
        }
        if let Some(stage) = stage {
            let _ = write!(code, ".of_stage({})", self.name("Stage", &stage));
        }
        if let Some(tag) = tag {
            self.engine("TagFilter");
            let tag = match tag {
                TagFilter::With(tag) => format!("With({})", self.tag(tag)?),
                TagFilter::Without(tag) => format!("Without({})", self.tag(tag)?),
                TagFilter::WithExcept { with, except } => format!(
                    "WithExcept {{ with: {}, except: {} }}",
                    self.tag(with)?,
                    self.tag(except)?
                ),
            };
            let _ = write!(code, ".tagged(TagFilter::{tag})");
        }
        if let Some(energy) = energy {
            let _ = write!(code, ".with_energy({})", self.energy_filter(energy)?);
        }
        if let Some(card) = except_name {
            let _ = write!(code, ".except_named({})", self.card(card)?);
        }
        if let Some(card) = name {
            let _ = write!(code, ".named({})", self.card(card)?);
        }
        if let Some(skill) = skill {
            let _ = write!(code, ".with_skill({})", self.skill(skill)?);
        }
        if let Some(skill) = except_skill {
            let _ = write!(code, ".except_skill({})", self.skill(skill)?);
        }
        if let Some(card) = evolves_from {
            let _ = write!(code, ".evolving_from({})", self.card(card)?);
        }
        if let Some(state) = state {
            self.engine("FieldState");
            let state = match state {
                FieldState::Undamaged | FieldState::CountersAtLeast(_) => format!("{state:?}"),
                FieldState::RemainingHpAtMost(hp) => {
                    format!("RemainingHpAtMost({}({}))", self.engine("Hp"), hp.0)
                }
                FieldState::DamagedWithHpAtMost(hp) => {
                    format!("DamagedWithHpAtMost({}({}))", self.engine("Hp"), hp.0)
                }
                FieldState::InAnyCondition => "InAnyCondition".to_owned(),
                FieldState::InCondition(condition) => {
                    format!("InCondition({})", self.name("SpecialCondition", &condition))
                }
            };
            let _ = write!(code, ".in_state(FieldState::{state})");
        }
        // 作る関数の無い条件は、値のまま書く。
        if with_ability || exclude_this {
            code = format!(
                "FieldFilter {{ with_ability: {with_ability}, exclude_this: {exclude_this}, ..{code} }}"
            );
        }
        Ok(code)
    }

    fn energy_filter(&mut self, energy: EnergyFilter) -> Code {
        self.engine("EnergyFilter");
        Ok(match energy {
            EnergyFilter::Attached
            | EnergyFilter::NotAttached
            | EnergyFilter::Special
            | EnergyFilter::Basic
            | EnergyFilter::AtMost(_)
            | EnergyFilter::TotalAtLeast(_) => {
                format!("EnergyFilter::{energy:?}")
            }
            EnergyFilter::AtLeast { energy_type, count } => format!(
                "EnergyFilter::AtLeast {{ energy_type: {}, count: {count} }}",
                self.name("EnergyType", &energy_type)
            ),
            EnergyFilter::BasicOf(energy) => format!(
                "EnergyFilter::BasicOf({})",
                self.name("EnergyType", &energy)
            ),
            EnergyFilter::Named(card) => format!("EnergyFilter::Named({})", self.card(card)?),
            EnergyFilter::OfEither(first, second) => format!(
                "EnergyFilter::OfEither({}, {})",
                self.name("EnergyType", &first),
                self.name("EnergyType", &second)
            ),
        })
    }

    /// 名前で指すワザか特性。
    fn skill(&mut self, skill: Skill) -> Code {
        let (helper, id) = match skill {
            Skill::Attack(id) => ("attack_named", id),
            Skill::Ability(id) => ("ability_named", id),
        };
        let name = self.skill_name(id)?;
        Ok(format!("{}({name})?", self.helper(helper)))
    }

    /// 名前で指すワザか特性の名前。
    fn skill_name(&self, id: SkillNameId) -> Code {
        let name = SKILL_NAMES.get(usize::from(id.0));
        let name = name.ok_or_else(|| unsupported(&id))?;
        // 鍵の `{card_name}` なら、効果文の名前から引く
        let written = self.names.iter().position(|n| n == name);
        Ok(written.map_or_else(
            || format!("{name:?}"),
            |index| format!("p.card_name({index})?"),
        ))
    }

    fn pokemon_traits(&mut self, traits: PokemonTraits) -> Code {
        let PokemonTraits {
            energy_type,
            or_type,
            third_type,
            except_type,
            name_part,
            stage,
            evolved,
            tag,
            except_tag,
            name,
            or_name,
            except_name,
            except_this,
            with_tool,
            tool_room,
            without_tool,
            with_ability,
            energy,
            tool,
            damaged,
            remaining_hp,
            max_hp_at_least,
            retreat_cost,
            same_name_as_field,
            damaged_or_in_condition,
        } = traits;
        let mut fields = Vec::new();
        for (field, energy) in [
            ("energy_type", energy_type),
            ("or_type", or_type),
            ("third_type", third_type),
            ("except_type", except_type),
        ] {
            if let Some(energy) = energy {
                let energy = self.name("EnergyType", &energy);
                fields.push(format!("{field}: Some({energy})"));
            }
        }
        if let Some(part) = name_part {
            fields.push(format!("name_part: Some({})", self.name_part(part)?));
        }
        if let Some(stage) = stage {
            fields.push(format!("stage: Some({})", self.name("Stage", &stage)));
        }
        if let Some(tag) = tag {
            fields.push(format!("tag: Some({})", self.tag(tag)?));
        }
        if let Some(tag) = except_tag {
            fields.push(format!("except_tag: Some({})", self.tag(tag)?));
        }
        if let Some(card) = name {
            fields.push(format!("name: Some({})", self.card(card)?));
        }
        if let Some(card) = or_name {
            fields.push(format!("or_name: Some({})", self.card(card)?));
        }
        if let Some(card) = except_name {
            fields.push(format!("except_name: Some({})", self.card(card)?));
        }
        for (field, set) in [
            ("evolved", evolved),
            ("except_this", except_this),
            ("with_tool", with_tool),
            ("tool_room", tool_room),
            ("without_tool", without_tool),
            ("with_ability", with_ability),
            ("damaged", damaged),
            ("damaged_or_in_condition", damaged_or_in_condition),
        ] {
            if set {
                fields.push(format!("{field}: true"));
            }
        }
        if let Some(energy) = energy {
            fields.push(format!("energy: Some({})", self.energy_filter(energy)?));
        }
        if let Some(card) = tool {
            fields.push(format!("tool: Some({})", self.card(card)?));
        }
        if let Some((cmp, hp)) = remaining_hp {
            let (cmp, ty) = (self.name("Cmp", &cmp), self.engine("Hp"));
            fields.push(format!("remaining_hp: Some(({cmp}, {ty}({})))", hp.0));
        }
        if let Some(hp) = max_hp_at_least {
            let ty = self.engine("Hp");
            fields.push(format!("max_hp_at_least: Some({ty}({}))", hp.0));
        }
        if let Some(cost) = retreat_cost {
            let ty = self.engine("RetreatCost");
            fields.push(format!("retreat_cost: Some({ty}({}))", cost.0));
        }
        if let Some(player) = same_name_as_field {
            let player = self.name("PlayerSpec", &player);
            fields.push(format!("same_name_as_field: Some({player})"));
        }
        let ty = self.engine("PokemonTraits");
        fields.push(format!("..{ty}::default()"));
        Ok(format!("{ty} {{ {} }}", fields.join(", ")))
    }

    fn selection(&mut self, selection: &Selection) -> Code {
        self.engine("Selection");
        Ok(match selection {
            Selection::Exactly(count) => format!("Selection::Exactly({})", self.expr(count)?),
            Selection::UpTo(count) => format!("Selection::UpTo({})", self.expr(count)?),
            Selection::AnyNumber => "Selection::AnyNumber".to_owned(),
            Selection::All => "Selection::All".to_owned(),
            Selection::Between(min, max) => {
                let (min, max) = (self.expr(min)?, self.expr(max)?);
                format!("Selection::Between({min}, {max})")
            }
            Selection::Repeated(count) => format!("Selection::Repeated({})", self.expr(count)?),
            Selection::Units(count) => format!("Selection::Units({})", self.expr(count)?),
            Selection::UpToUnits(count) => format!("Selection::UpToUnits({})", self.expr(count)?),
            Selection::OneOfEach(types) => {
                let types: Vec<String> = (types.iter())
                    .map(|energy| self.name("EnergyType", energy))
                    .collect();
                format!("Selection::OneOfEach(vec![{}])", types.join(", "))
            }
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
            | CardFilter::SkipsStage1
            | CardFilter::SkipsStage1AnyTime => format!("CardFilter::{filter:?}"),
            CardFilter::DifferentTypeFrom(cards) => {
                format!("CardFilter::DifferentTypeFrom({})", self.var(*cards))
            }
            CardFilter::PokemonOfTypeAmong(energies) => {
                format!("CardFilter::PokemonOfTypeAmong({})", self.var(*energies))
            }
            CardFilter::PokemonWithAbility => "CardFilter::PokemonWithAbility".to_owned(),
            CardFilter::EvolvesFrom(target, timing) => format!(
                "CardFilter::EvolvesFrom({}, {})",
                self.target(*target),
                self.name("EvolveTiming", timing)
            ),
            CardFilter::PokemonOfBasicEnergyOn(target) => {
                format!(
                    "CardFilter::PokemonOfBasicEnergyOn({})",
                    self.target(*target)
                )
            }
            CardFilter::ResistsType(energy) => format!(
                "CardFilter::ResistsType({})",
                self.name("EnergyType", energy)
            ),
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
            CardFilter::AttachableFromHand => "CardFilter::AttachableFromHand".to_owned(),
            CardFilter::CanBeBenched => "CardFilter::CanBeBenched".to_owned(),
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
            CardFilter::RetreatCostIs(cost) => {
                let retreat = self.engine("RetreatCost");
                format!("CardFilter::RetreatCostIs({retreat}({}))", cost.0)
            }
            CardFilter::HpAtMost(hp) => {
                format!("CardFilter::HpAtMost({}({}))", self.engine("Hp"), hp.0)
            }
            CardFilter::PokemonWithTag(tag) => {
                format!("CardFilter::PokemonWithTag({})", self.tag(*tag)?)
            }
            CardFilter::WithTag(tag) => {
                format!("CardFilter::WithTag({})", self.tag(*tag)?)
            }
            CardFilter::NameContains(part) => {
                format!("CardFilter::NameContains({})", self.name_part(*part)?)
            }
            CardFilter::EvolvesFromCard(card) => {
                format!("CardFilter::EvolvesFromCard({})", self.card(*card)?)
            }
            CardFilter::EvolvesFromNameContains(part) => format!(
                "CardFilter::EvolvesFromNameContains({})",
                self.name_part(*part)?
            ),
            CardFilter::UsableSupporter => "CardFilter::UsableSupporter".to_owned(),
            CardFilter::OtherStadium(var) => {
                format!("CardFilter::OtherStadium({})", self.var(*var))
            }
            CardFilter::DifferentNameFromPicked => "CardFilter::DifferentNameFromPicked".to_owned(),
            CardFilter::SameNameAsDiscarded(player) => format!(
                "CardFilter::SameNameAsDiscarded({})",
                self.name("PlayerSpec", player)
            ),
            CardFilter::SameNameAsField(player) => format!(
                "CardFilter::SameNameAsField({})",
                self.name("PlayerSpec", player)
            ),
            CardFilter::SharesTypeWithField(player) => format!(
                "CardFilter::SharesTypeWithField({})",
                self.name("PlayerSpec", player)
            ),
            CardFilter::SameName(card) => format!("CardFilter::SameName({})", self.card(*card)?),
            CardFilter::WithSkill(skill) => {
                format!("CardFilter::WithSkill({})", self.skill(*skill)?)
            }
            CardFilter::NotChosen(var) => format!("CardFilter::NotChosen({})", self.var(*var)),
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
            PokemonFilter::Any
            | PokemonFilter::Damaged
            | PokemonFilter::DamagedOrInCondition
            | PokemonFilter::Evolved
            | PokemonFilter::LeastRemainingHpExceptThis => Ok(format!("PokemonFilter::{filter:?}")),
            PokemonFilter::EvolvesInto(card, timing) => Ok(format!(
                "PokemonFilter::EvolvesInto({}, {})",
                self.var(card),
                self.name("EvolveTiming", &timing)
            )),
            PokemonFilter::AllOf(traits) => Ok(format!(
                "PokemonFilter::AllOf({})",
                self.pokemon_traits(traits)?
            )),
            PokemonFilter::WithSkill(skill) => {
                Ok(format!("PokemonFilter::WithSkill({})", self.skill(skill)?))
            }
            PokemonFilter::TakesTool(tool) => {
                Ok(format!("PokemonFilter::TakesTool({})", self.var(tool)))
            }
            PokemonFilter::WithToolOrSpecialEnergy => {
                Ok("PokemonFilter::WithToolOrSpecialEnergy".to_owned())
            }
            PokemonFilter::SharesTypeWithActive(player) => Ok(format!(
                "PokemonFilter::SharesTypeWithActive({})",
                self.name("PlayerSpec", &player)
            )),
            PokemonFilter::SharesTypeWithField(player) => Ok(format!(
                "PokemonFilter::SharesTypeWithField({})",
                self.name("PlayerSpec", &player)
            )),
            PokemonFilter::WithDamageCounters(count) => {
                Ok(format!("PokemonFilter::WithDamageCounters({count})"))
            }
            PokemonFilter::RemainingHpAtMost(hp) => Ok(format!(
                "PokemonFilter::RemainingHpAtMost({}({}))",
                self.engine("Hp"),
                hp.0
            )),
            PokemonFilter::MaxHpIs(hp) => Ok(format!(
                "PokemonFilter::MaxHpIs({}({}))",
                self.engine("Hp"),
                hp.0
            )),
            PokemonFilter::WithTag(tag) => {
                Ok(format!("PokemonFilter::WithTag({})", self.tag(tag)?))
            }
            PokemonFilter::OfStage(stage) => Ok(format!(
                "PokemonFilter::OfStage({})",
                self.name("Stage", &stage)
            )),
            PokemonFilter::Evolvable => Ok("PokemonFilter::Evolvable".to_owned()),
            PokemonFilter::BasicEvolvableIntoStage1 => {
                Ok("PokemonFilter::BasicEvolvableIntoStage1".to_owned())
            }
            PokemonFilter::EvolvableIntoTag(tag) => Ok(format!(
                "PokemonFilter::EvolvableIntoTag({})",
                self.tag(tag)?
            )),
            PokemonFilter::EvolvesIntoCard(card) => Ok(format!(
                "PokemonFilter::EvolvesIntoCard({})",
                self.card(card)?
            )),
            PokemonFilter::EvolvableOfStage(stage) => Ok(format!(
                "PokemonFilter::EvolvableOfStage({})",
                self.name("Stage", &stage)
            )),
            PokemonFilter::OfType(energy) => Ok(format!(
                "PokemonFilter::OfType({})",
                self.name("EnergyType", &energy)
            )),
            PokemonFilter::EvolvedOfType(energy) => Ok(format!(
                "PokemonFilter::EvolvedOfType({})",
                self.name("EnergyType", &energy)
            )),
            PokemonFilter::DamagedWithTag(tag) => {
                Ok(format!("PokemonFilter::DamagedWithTag({})", self.tag(tag)?))
            }
            PokemonFilter::NameContains(part) => Ok(format!(
                "PokemonFilter::NameContains({})",
                self.name_part(part)?
            )),
            PokemonFilter::OtherWithTag(var, tag) => Ok(format!(
                "PokemonFilter::OtherWithTag({}, {})",
                self.var(var),
                self.tag(tag)?
            )),
            PokemonFilter::OtherOfType(var, energy) => Ok(format!(
                "PokemonFilter::OtherOfType({}, {})",
                self.var(var),
                self.name("EnergyType", &energy)
            )),
            PokemonFilter::Other(var) => Ok(format!("PokemonFilter::Other({})", self.var(var))),
            PokemonFilter::SameName(card) => {
                Ok(format!("PokemonFilter::SameName({})", self.card(card)?))
            }
            PokemonFilter::SkipsStage1AnyTimeInto(card) => Ok(format!(
                "PokemonFilter::SkipsStage1AnyTimeInto({})",
                self.var(card)
            )),
            PokemonFilter::SkipsStage1Into(card) => Ok(format!(
                "PokemonFilter::SkipsStage1Into({})",
                self.var(card)
            )),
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
            CardSource::WholeDiscard(player) => {
                format!(
                    "CardSource::WholeDiscard({})",
                    self.name("PlayerSpec", &player)
                )
            }
            CardSource::Looked(var) => format!("CardSource::Looked({})", self.var(var)),
            CardSource::Attached(target) => {
                format!("CardSource::Attached({})", self.target(target))
            }
            CardSource::Tools(target) => format!("CardSource::Tools({})", self.target(target)),
            CardSource::Stadium => "CardSource::Stadium".to_owned(),
            CardSource::StadiumOf(player) => {
                format!(
                    "CardSource::StadiumOf({})",
                    self.name("PlayerSpec", &player)
                )
            }
            CardSource::ThisCard => "CardSource::ThisCard".to_owned(),
            CardSource::Playing => "CardSource::Playing".to_owned(),
            CardSource::Chosen(var) => format!("CardSource::Chosen({})", self.var(var)),
        }
    }

    fn attack_source(&mut self, source: &AttackSource) -> Code {
        self.engine("AttackSource");
        Ok(match source {
            AttackSource::Pokemon(group, filter) => format!(
                "AttackSource::Pokemon({}, {})",
                self.group(*group),
                self.pokemon_filter(*filter)?
            ),
            AttackSource::EvolvedFrom(target) => {
                format!("AttackSource::EvolvedFrom({})", self.target(*target))
            }
            AttackSource::ExceptGx(from) => {
                format!(
                    "AttackSource::ExceptGx(Box::new({}))",
                    self.attack_source(from)?
                )
            }
            AttackSource::Cards(cards, filter) => format!(
                "AttackSource::Cards({}, {})",
                self.var(*cards),
                self.card_filter(filter)?
            ),
        })
    }

    fn group(&mut self, group: PokemonGroup) -> String {
        self.engine("PokemonGroup");
        let (name, player) = match group {
            PokemonGroup::Active(player) => ("Active", player),
            PokemonGroup::Bench(player) => ("Bench", player),
            PokemonGroup::Field(player) => ("Field", player),
            PokemonGroup::BothFields => return "PokemonGroup::BothFields".to_owned(),
            PokemonGroup::BothBenches => return "PokemonGroup::BothBenches".to_owned(),
        };
        format!("PokemonGroup::{name}({})", self.name("PlayerSpec", &player))
    }

    fn target(&mut self, target: Target) -> String {
        self.engine("Target");
        let (name, player) = match target {
            Target::This => return "Target::This".to_owned(),
            Target::AttackUser => return "Target::AttackUser".to_owned(),
            Target::BothFields => return "Target::BothFields".to_owned(),
            Target::EventPokemon => return "Target::EventPokemon".to_owned(),
            Target::Chosen(var) => return format!("Target::Chosen({})", self.var(var)),
            Target::Active(player) => ("Active", player),
            Target::Bench(player) => ("Bench", player),
            Target::Field(player) => ("Field", player),
            Target::FieldExceptThis(player) => ("FieldExceptThis", player),
        };
        format!("Target::{name}({})", self.name("PlayerSpec", &player))
    }

    fn var(&mut self, var: Var) -> String {
        format!("{}({})", self.engine("Var"), var.0)
    }

    /// タグ。持ち主は、ID ではなく名前から引く式にする。
    fn tag(&mut self, tag: CardTag) -> Code {
        let CardTag::OwnedBy(owner) = tag else {
            return Ok(self.name("CardTag", &tag));
        };
        let name = OWNERS.get(usize::from(owner.0));
        let name = name.ok_or_else(|| unsupported(&tag))?;
        Ok(format!("{}({name:?})?", self.helper("owned_by")))
    }

    /// 名前に含まれる言葉。
    fn name_part(&mut self, part: NamePartId) -> Code {
        let word = name_part_word(part).ok_or_else(|| unsupported(&part))?;
        Ok(format!("{}({word:?})?", self.helper("name_part")))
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
        filter: PokemonFilter,
        card: Var,
        pokemon: Var,
    },
    OneOfEach {
        kinds: Vec<(CardFilter, Var)>,
    },
    MoveEnergy {
        filter: CardFilter,
        energy: Var,
        to: Var,
    },
    MoveDamageCounters {
        from: PokemonGroup,
        to: PokemonGroup,
        up_to: u8,
        /// 取り除くポケモン、取り除いた数、のせるポケモン。
        vars: [Var; 3],
    },
    DiscardDeckTopUpTo {
        player: PlayerSpec,
        up_to: u8,
        store: Var,
    },
    /// 山札の `end` から見て選び、相手に見せて、手札に加える。
    LookAndTake {
        end: DeckEnd,
        count: Expr,
        filter: CardFilter,
        selection: Selection,
        looked: Var,
        chosen: Var,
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
        if let Effect::If {
            then,
            otherwise: Some(_),
            ..
        } = effect
            && let Effect::ChooseOne { options, .. } = then.as_ref()
            && let Some(Effect::DiscardDeckTop { player, store, .. }) = options.first()
            && let Ok(up_to) = u8::try_from(options.len().saturating_sub(1))
        {
            return vec![Call::DiscardDeckTopUpTo {
                player: *player,
                up_to,
                store: *store,
            }];
        }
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
                    Effect::ChooseReceiver {
                        from,
                        filter,
                        store,
                        ..
                    },
                    ..,
                ],
            ) => vec![Call::AttachFreely {
                chosen: *chosen,
                to: *from,
                filter: *filter,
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
                look @ (Effect::LookAtDeckTop { count, store, .. }
                | Effect::LookAtDeckBottom { count, store, .. }),
                Effect::ChooseCards {
                    filter,
                    selection,
                    store: chosen,
                    ..
                },
                ..,
            ] => vec![Call::LookAndTake {
                end: if matches!(look, Effect::LookAtDeckTop { .. }) {
                    DeckEnd::Top
                } else {
                    DeckEnd::Bottom
                },
                count: count.clone(),
                filter: filter.clone(),
                selection: selection.clone(),
                looked: *store,
                chosen: *chosen,
            }],
            [
                Effect::ChooseCards { filter, store, .. },
                Effect::If { then, .. },
            ] => {
                let Effect::Seq(attach) = then.as_ref() else {
                    return Vec::new();
                };
                let Some(Effect::ChoosePokemon { store: to, .. }) = attach.first() else {
                    return Vec::new();
                };
                vec![Call::MoveEnergy {
                    filter: filter.clone(),
                    energy: *store,
                    to: *to,
                }]
            }
            [Effect::ChooseCards { .. }, Effect::ChooseCards { .. }, ..] => {
                let kinds = effects.iter().filter_map(|effect| {
                    if let Effect::ChooseCards { filter, store, .. } = effect {
                        Some((filter.clone(), *store))
                    } else {
                        None
                    }
                });
                vec![Call::OneOfEach {
                    kinds: kinds.collect(),
                }]
            }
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
                let (filter, to, store) = (without_benchable(filter, *to), *to, *store);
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
                    CardSource::WholeDiscard(_)
                    | CardSource::Looked(_)
                    | CardSource::Tools(_)
                    | CardSource::ThisCard
                    | CardSource::Playing
                    | CardSource::Stadium
                    | CardSource::StadiumOf(_)
                    | CardSource::Chosen(_) => Vec::new(),
                }
            }
            [
                Effect::ChoosePokemon {
                    from,
                    store: source,
                    ..
                },
                Effect::If {
                    then,
                    otherwise: Some(_),
                    ..
                },
                Effect::ChoosePokemon {
                    from: to,
                    store: destination,
                    ..
                },
                Effect::PlaceDamageCounters {
                    count: Expr::Count(removed),
                    ..
                },
            ] => {
                let Effect::ChooseOne { options, .. } = then.as_ref() else {
                    return Vec::new();
                };
                let Ok(up_to) = u8::try_from(options.len()) else {
                    return Vec::new();
                };
                vec![Call::MoveDamageCounters {
                    from: *from,
                    to: *to,
                    up_to,
                    vars: [*source, *removed, *destination],
                }]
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
                filter,
                card,
                pokemon,
            } => Effect::attach_freely_among(chosen, to, filter, card, pokemon),
            Call::OneOfEach { kinds } => Effect::search_deck_one_of_each_revealed(kinds),
            Call::MoveEnergy { filter, energy, to } => Effect::move_energy(filter, energy, to),
            Call::MoveDamageCounters {
                from,
                to,
                up_to,
                vars,
            } => Effect::move_damage_counters(from, to, up_to, vars),
            Call::DiscardDeckTopUpTo {
                player,
                up_to,
                store,
            } => Effect::discard_deck_top_up_to(player, up_to, store),
            Call::LookAndTake {
                end,
                count,
                filter,
                selection,
                looked,
                chosen,
            } => Effect::look_and_take_revealed(
                end,
                count,
                filter,
                selection,
                Destination::Hand,
                looked,
                chosen,
            ),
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

/// 部品の関数が、ベンチに出すときに足した「ベンチに出せる」の条件を外したもの。
fn without_benchable(filter: &CardFilter, to: Destination) -> CardFilter {
    if to == Destination::Bench
        && let CardFilter::AllOf(filters) = filter
        && let [filter, CardFilter::CanBeBenched] = filters.as_slice()
    {
        return filter.clone();
    }
    filter.clone()
}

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
        // 「好きなだけ」は、ベンチの空きまでになる
        Selection::UpTo(Expr::BenchRoom(PlayerSpec::You)) => Some(Selection::AnyNumber),
        Selection::UpTo(count) => inner(count).map(Selection::UpTo),
        Selection::AnyNumber
        | Selection::Between(..)
        | Selection::Repeated(_)
        | Selection::All
        | Selection::Units(_)
        | Selection::UpToUnits(_)
        | Selection::OneOfEach(_) => None,
    };
    bare.unwrap_or_else(|| selection.clone())
}
