//! 外部に見せる型（判断待ち、選択、観測、ログ）と、対戦を進める口 [`Game`]、
//! 対戦の記録 [`Replay`]。
//!
//! 判断と観測の型は `step`、`apply`、`observe` が直接使うので `ptcg-engine` に定義し、
//! ここから公開する。
//! 依存は ptcg-api から ptcg-engine への一方向に保つ。

mod game;

pub use game::{
    Answer, ApplyError, CardLabel, Checkpoint, Digest, End, ForfeitReason, FullFrame, FullTimeline,
    Game, GameSetup, HiddenCards, Mismatch, MismatchKind, Played, PlayerFrame, PlayerTimeline,
    Preview, REPLAY_FORMAT, Refusal, Replay, ReplayError, ReplayStep, Revision, Rewind, SaveError,
    Seed, SoloError, SoloOpponent, SoloSetup, SoloStatus, TIMELINE_FORMAT, TurnStart, VIEW_FORMAT,
    View, Waiting,
};
pub use ptcg_engine::{
    AbilityIndex, AbortReason, AttackIndex, AttackRef, CardCatalog, CardId, CardIdx, CardName,
    CardView, ChanceKind, ChanceMode, ChanceNode, ChanceOutcome, Choice, ChoiceCopies, ChoiceError,
    ChoicePurpose, DecisionKind, DeckGroup, DeckPosition, DeterminizeError, EffectPrompt,
    EffectSource, Event, GameConfig, HiddenZone, InformationSet, InternalError, Location,
    NewActiveReason, NewGameError, Observation, OncePerTurn, Outcome, PendingDecision, Picks,
    PlayerId, PlayerView, PokemonRef, PokemonView, RuleSet, SetupReport, StepResult, TurnInfo,
    Zone, ZoneError,
};
