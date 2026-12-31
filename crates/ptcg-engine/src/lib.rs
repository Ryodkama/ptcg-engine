//! ゲームの状態、進行、効果の仕組み、ルール。入出力はしない。

mod applied;
mod attachment;
mod attack;
mod cached;
mod card;
mod catalog;
mod checkup;
mod condition;
mod config;
mod copies;
mod damage;
mod decision;
mod derived;
mod determinize;
mod effect;
mod event;
mod history;
mod ids;
mod inherit;
mod knockout;
mod observe;
mod play;
mod rng;
mod setup;
mod shared;
mod stack;
mod state;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod trigger;
mod turn;
mod victory;
mod zones;

pub use applied::{Duration, EffectPeriod};
pub use attack::{AttackDef, AttackOrder, AttackPart};
pub use card::CardInstance;
pub use catalog::{
    Ability, AbilityHolder, AbilityLimit, Activated, AttachTo, AttachedForm, AttachedTo, Attack,
    AttackLender, AttackerKind, BaseDamageChange, BeforeEvolving, CardCatalog, CardKind, CardTag,
    CardTags, CardTagsError, ConditionImmunity, ContinuousEffect, CounterChange, CounterCondition,
    Damage, DamageCondition, DamageMark, DamageReceiver, DamageSize, Declared, DeclaredWhen,
    DiscardTurn, EffectSlot, EnergyFilter, EnergyType, Evolutions, FieldFilter, FieldState,
    FirstTurn, HandCondition, Hp, KnockOutCondition, MovedPokemon, NamedPokemon, Passive,
    PassiveCondition, PassiveCount, PokemonAction, PokemonStats, PokemonTypes, Position,
    PrizeCondition, PrizeCount, PrizeSource, Provides, ProvidesWhen, Provision, RareTraits,
    Recipients, ReflipLimit, Resistance, RetreatCost, SpecialEnergyDef, Stacking, Stage, TagFilter,
    TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseCost, UseEffect, UseFrom, Weakness,
    WeaknessModifier, Whose,
};
pub use condition::{SpecialCondition, SpecialConditions};
pub use config::{ChanceMode, GameConfig, RuleSet};
pub use copies::ChoiceCopies;
pub use damage::{DamageCounters, DamageSpec, WeaknessRule};
pub use decision::{
    AbortReason, ChanceKind, ChanceNode, ChanceOutcome, Choice, ChoiceError, DecisionKind,
    EffectPrompt, HandSign, InternalError, NewActiveReason, Outcome, PendingDecision, Picks,
    StepResult,
};
pub use determinize::{
    AssumedZone, Assumption, Contents, DeckCard, DeckCardGroup, DeckPlace, DeckSituation,
    DeclarableAbility, DeterminizeError, Excess, HandCard, HandSituation, InformationSet,
    KnockOutAttack, KnockOutSituation, LastAttackSituation, NotRebuilt, OpponentKnowledge,
    OpponentSide, OwnSide, PlayerEffectSituation, PlayerListenerSituation, PokemonEffectSituation,
    PokemonSituation, PrizeKnowledge, PrizePlace, PrizeSituation, PrizesTakenSituation, PublicSide,
    Scene, SeenCard, Situation, SituationError, SourceCard, TurnSituation, UsedAbilitySituation,
    ZoneProblem,
};
pub use effect::{
    AttackSource, CardFilter, CardSource, CardZone, ChoicePurpose, ChosenUse, Cmp, Cond, CustomCtx,
    CustomFn, CustomId, CustomStage, CustomStep, Destination, Effect, EvolveTiming, Expr, Flips,
    LastAttacker, PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, PrizeChange, Purpose,
    Recipient, Selection, SwitchReceiver, Target, Var,
};
pub use event::{Event, EventLog, EventRecording, PokemonRef};
pub use ids::{
    AbilityIndex, AttackIndex, AttackRef, CardId, CardIdx, CardName, DefId, NameId, NamePartId,
    OwnerId, PlayerId, PokemonId, Skill, SkillNameId,
};
pub use observe::{
    CardView, DeckGroup, DeckPosition, EffectSource, HandLimitView, HiddenZone, KnockOutView,
    LastAttackView, Observation, PickedView, PlayerEffectView, PlayerListenerView, PlayerView,
    PokemonEffect, PokemonEffectView, PokemonStatsView, PokemonView, ProvidedEnergy, ResolvingView,
    ThisTurnView, UsedAbilityView,
};
pub use rng::{CoinFace, GameRng};
pub use setup::{NewGameError, SetupReport};
pub use state::{GameState, InvariantViolation, ZoneError};
pub use trigger::TriggerTiming;
pub use turn::{OncePerTurn, TurnInfo};
pub use zones::{
    DEFAULT_BENCH_CAPACITY, DeckEnd, FieldPokemon, Location, MAX_BENCH, PlayerZones, Zone,
};
