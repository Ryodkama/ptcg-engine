//! 種類の名前と番号の対応。番号 0 は、どの語彙でも「無し」。
//!
//! 名前は、辞書の観測に出る名前と同じにする。

use ptcg_cards::OWNERS;
use ptcg_engine::{
    AttackLender, CardTag, Choice, ContinuousEffect, DamageMark, DecisionKind, EffectPeriod,
    EffectPrompt, EffectSource, EnergyType, FieldFilter, NewActiveReason, OwnerId, PokemonAction,
    Purpose, Recipients, SpecialCondition, Stage, TrainerKind, TriggerTiming, TriggerWhen, Whose,
};

use super::number;

/// 名前の一覧。
#[derive(Debug, Clone, Copy)]
pub(super) struct Vocabulary {
    pub(super) name: &'static str,
    /// 1 から番号を振る名前。いくつかの一覧をつなげたものは、一覧ごとの接頭辞を付ける。
    parts: &'static [(&'static str, &'static [&'static str])],
}

impl Vocabulary {
    /// 番号の順の名前。0 番は「無し」。
    pub(super) fn entries(self) -> Vec<String> {
        let names = self
            .parts
            .iter()
            .flat_map(|(prefix, names)| names.iter().map(move |name| format!("{prefix}{name}")));
        [String::from("none")].into_iter().chain(names).collect()
    }
}

/// すべての語彙。
pub(super) const ALL: [Vocabulary; 22] = [
    SIDE,
    ZONE,
    ANSWER,
    DECISION,
    PROMPT,
    PURPOSE,
    NEW_ACTIVE,
    TIMING,
    ACTION,
    HISTORY,
    EFFECT,
    ARGUMENT,
    RECIPIENTS,
    WHEN,
    PERIOD,
    SOURCE,
    CARD_KIND,
    TRAINER,
    STAGE,
    ENERGY_TYPE,
    DAMAGE_MARK,
    OWNER,
];

/// 名前の一覧と、値を 1 からの番号にする関数。場合を足すと、書き足すまでコンパイルが通らない。
macro_rules! names {
    ($(#[$doc:meta])* $names:ident, $code:ident($value:ty) {
        $($variant:ident $name:literal = $pattern:pat),+ $(,)?
    }) => {
        $(#[$doc])*
        pub(super) const $names: &[&str] = &[$($name),+];

        pub(super) fn $code(value: $value) -> i32 {
            enum Code { $($variant),+ }
            match value { $($pattern => Code::$variant as i32 + 1),+ }
        }
    };
}

/// 1 つの一覧だけの語彙。
macro_rules! vocabularies {
    ($($vocabulary:ident $name:literal = $names:expr;)+) => {
        $(pub(super) const $vocabulary: Vocabulary = Vocabulary {
            name: $name,
            parts: &[("", $names)],
        };)+
    };
}

vocabularies! {
    SIDE "side" = &["own", "opponent"];
    ZONE "zone" = ZONES;
    ANSWER "answer" = &["no", "yes"];
    DECISION "decision" = DECISIONS;
    PROMPT "prompt" = PROMPTS;
    PURPOSE "purpose" = PURPOSES;
    NEW_ACTIVE "new_active_reason" = NEW_ACTIVE_REASONS;
    TIMING "trigger_timing" = TIMINGS;
    ACTION "action" = ACTIONS;
    RECIPIENTS "recipients" = RECIPIENT_NAMES;
    HISTORY "history" = &[
        "knocked_out",
        "played",
        "ability_used",
        "attack_used",
        "once_per_game",
        "vstar_power_used",
        "gx_attack_used",
        "earlier_attack_used",
    ];
    WHEN "when" = &[
        "opponents_pokemon",
        "attack_damage",
        "opponents_attack_damage",
        "attack_damage_in_active",
        "opponents_attack_damage_in_active",
        "tagged_opponents_attack_damage",
        "opponents_attack_damage_at_full_hp",
    ];
    PERIOD "period" = PERIODS;
    SOURCE "source" = SOURCES;
    CARD_KIND "card_kind" = &["pokemon", "basic_energy", "trainer", "special_energy"];
    TRAINER "trainer" = TRAINERS;
    STAGE "stage" = STAGES;
    ENERGY_TYPE "energy_type" = ENERGY_TYPES;
    DAMAGE_MARK "damage_mark" = DAMAGE_MARKS;
    OWNER "owner" = &OWNERS;
}

/// 受けている効果の種類。継続効果のあとに、出来事に合わせて働く効果を並べる。
pub(super) const EFFECT: Vocabulary = Vocabulary {
    name: "effect",
    parts: &[("", CONTINUOUS), ("on:", TRIGGERS)],
};

/// 継続効果の番号。
pub(super) fn continuous(effect: ContinuousEffect) -> i32 {
    continuous_code(effect)
}

/// 出来事に合わせて働く効果の番号。
pub(super) fn trigger(when: TriggerWhen) -> i32 {
    number(CONTINUOUS.len()) + trigger_code(when)
}

/// 効果の種類ごとに意味の違う引数。タイプ、タグなどの一覧をつなげて、1 つの語彙にする。
pub(super) const ARGUMENT: Vocabulary = Vocabulary {
    name: "effect_argument",
    parts: &[
        ("", OTHER_ARGUMENTS),
        ("type:", ENERGY_TYPES),
        ("condition:", CONDITIONS),
        ("trainer:", TRAINERS),
        ("pokemon_of:", WHOSE),
        ("tag:", TAGS),
        ("owner:", &OWNERS),
    ],
};

const OTHER_ARGUMENTS: &[&str] = &[
    "attack",
    "retreat",
    "this_pokemon",
    "full_hp",
    "basic",
    "basic_except_colorless",
    "evolved",
    "with_ability",
    "active",
    "stage1",
    "stage2",
    "benched",
    "evolved_from",
    "own_bench",
    "own_attacks",
    "this_tool",
    "with_special_energy",
    "energies_at_most",
    "vmax",
    "vstar",
    "own_discarded_basics",
    "own_basics",
    "remaining_hp_at_most",
    "of_attackers_weakness",
    "restored",
    "mega",
    "break",
    "both_fields",
    "own_discarded_basics_of_any_kind",
    "own_benched_or_discarded_gx_or_ex",
    "gx_attack",
    "v_union",
    "opponents_active",
];

/// [`ARGUMENT`] の値。
#[derive(Debug, Clone, Copy)]
pub(super) enum Argument {
    None,
    Action(PokemonAction),
    ThisPokemon,
    FullHp,
    Basic,
    BasicExceptColorless,
    Evolved,
    WithAbility,
    WithSpecialEnergy,
    EnergiesAtMost,
    RemainingHpAtMost,
    OfAttackersWeakness,
    GxAttack,
    Active,
    Stage(Stage),
    Benched,
    AttacksOf(AttackLender),
    OwnAttacks,
    Type(EnergyType),
    Condition(SpecialCondition),
    Trainer(TrainerKind),
    PokemonOf(Whose),
    Tag(CardTag),
}

impl Argument {
    pub(super) fn code(self) -> i32 {
        let types = number(OTHER_ARGUMENTS.len());
        let conditions = types + number(ENERGY_TYPES.len());
        let trainers = conditions + number(CONDITIONS.len());
        let whose = trainers + number(TRAINERS.len());
        let tags = whose + number(WHOSE.len());
        let owners = tags + number(TAGS.len());
        match self {
            Argument::None => 0,
            Argument::Action(PokemonAction::Attack) => 1,
            Argument::Action(PokemonAction::Retreat) => 2,
            Argument::ThisPokemon => 3,
            Argument::FullHp => 4,
            Argument::Basic | Argument::Stage(Stage::Basic) => 5,
            Argument::BasicExceptColorless => 6,
            Argument::Evolved => 7,
            Argument::WithAbility => 8,
            Argument::Active => 9,
            Argument::Stage(Stage::Stage1) => 10,
            Argument::Stage(Stage::Stage2) => 11,
            Argument::Benched => 12,
            Argument::AttacksOf(AttackLender::EvolvedFrom) => 13,
            Argument::AttacksOf(AttackLender::OwnBench) => 14,
            Argument::OwnAttacks => 15,
            Argument::AttacksOf(AttackLender::ThisTool) => 16,
            Argument::WithSpecialEnergy => 17,
            Argument::EnergiesAtMost => 18,
            Argument::Stage(Stage::VMax) => 19,
            Argument::Stage(Stage::VStar) => 20,
            Argument::AttacksOf(AttackLender::OwnDiscardedBasics) => 21,
            Argument::AttacksOf(AttackLender::OwnBasics) => 22,
            Argument::RemainingHpAtMost => 23,
            Argument::OfAttackersWeakness => 24,
            Argument::Stage(Stage::Restored) => 25,
            Argument::Stage(Stage::Mega) => 26,
            Argument::Stage(Stage::Break) => 27,
            Argument::AttacksOf(AttackLender::BothFields) => 28,
            Argument::AttacksOf(AttackLender::OwnDiscardedBasicsOfAnyKind) => 29,
            Argument::AttacksOf(AttackLender::OwnBenchedOrDiscardedGxOrEx) => 30,
            Argument::GxAttack => 31,
            Argument::Stage(Stage::VUnion) => 32,
            Argument::AttacksOf(AttackLender::OpponentsActive) => 33,
            Argument::Type(energy_type) => types + energy_type_code(energy_type),
            Argument::Condition(condition) => conditions + condition_code(condition),
            Argument::Trainer(kind) => trainers + trainer_code(kind),
            Argument::PokemonOf(who) => whose + whose_code(who),
            Argument::Tag(CardTag::OwnedBy(owner)) => owners + owner_code(owner),
            Argument::Tag(tag) => tags + tag_code(tag),
        }
    }
}

pub(super) fn owner_code(OwnerId(owner): OwnerId) -> i32 {
    i32::from(owner) + 1
}

names! {
    /// 領域と、場のポケモンに重なるカードの役割。
    ZONES, zone_code(Zone) {
        Active "active" = Zone::Active,
        Bench "bench" = Zone::Bench,
        EvolvedFrom "evolved_from" = Zone::EvolvedFrom,
        Energy "energy" = Zone::Energy,
        Tool "tool" = Zone::Tool,
        Hand "hand" = Zone::Hand,
        Stadium "stadium" = Zone::Stadium,
        Playing "playing" = Zone::Playing,
        Discard "discard" = Zone::Discard,
        Deck "deck" = Zone::Deck,
        Prizes "prizes" = Zone::Prizes,
        Lost "lost_zone" = Zone::Lost,
        United "united_with" = Zone::United,
    }
}

/// カードがどこにあるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Zone {
    Active,
    Bench,
    EvolvedFrom,
    Energy,
    Tool,
    Hand,
    Stadium,
    Playing,
    Discard,
    Deck,
    Prizes,
    Lost,
    United,
}

names! {
    DECISIONS, decision_code(DecisionKind) {
        ChooseTurnOrder "ChooseTurnOrder" = DecisionKind::ChooseTurnOrder,
        MulliganExtraDraw "MulliganExtraDraw" = DecisionKind::MulliganExtraDraw { .. },
        SetupActive "SetupActive" = DecisionKind::SetupActive,
        SetupBench "SetupBench" = DecisionKind::SetupBench,
        MainAction "MainAction" = DecisionKind::MainAction,
        RetreatEnergy "RetreatEnergy" = DecisionKind::RetreatEnergy { .. },
        NewActive "NewActive" = DecisionKind::NewActive { .. },
        TakePrize "TakePrize" = DecisionKind::TakePrize { .. },
        UseCost "UseCost" = DecisionKind::UseCost { .. },
        TriggerOrder "TriggerOrder" = DecisionKind::TriggerOrder { .. },
        CheckupBefore "CheckupBefore" = DecisionKind::CheckupBefore,
        DeclaredAbility "DeclaredAbility" = DecisionKind::DeclaredAbility,
        SecondAttack "SecondAttack" = DecisionKind::SecondAttack,
        TrimBench "TrimBench" = DecisionKind::TrimBench { .. },
        Mulligan "Mulligan" = DecisionKind::Mulligan,
        EffectChoice "EffectChoice" = DecisionKind::EffectChoice { .. },
        TrimTools "TrimTools" = DecisionKind::TrimTools { .. },
        DrawnCard "DrawnCard" = DecisionKind::DrawnCard { .. },
        TakenPrizes "TakenPrizes" = DecisionKind::TakenPrizes,
        FirstTurnCard "FirstTurnCard" = DecisionKind::FirstTurnCard,
    }
}

names! {
    PROMPTS, prompt_code(EffectPrompt) {
        Cards "Cards" = EffectPrompt::Cards,
        Pokemon "Pokemon" = EffectPrompt::Pokemon,
        Order "Order" = EffectPrompt::Order,
        Attack "Attack" = EffectPrompt::Attack,
        YesNo "YesNo" = EffectPrompt::YesNo,
        Option "Option" = EffectPrompt::Option { .. },
        Reflip "Reflip" = EffectPrompt::Reflip { .. },
        Prize "Prize" = EffectPrompt::Prize { .. },
        Hp "Hp" = EffectPrompt::Hp { .. },
        RockPaperScissors "RockPaperScissors" = EffectPrompt::RockPaperScissors { .. },
        PokemonType "PokemonType" = EffectPrompt::PokemonType,
        CoinFace "CoinFace" = EffectPrompt::CoinFace,
    }
}

names! {
    PURPOSES, purpose_code(Purpose) {
        Unknown "Unknown" = Purpose::Unknown,
        ToHand "ToHand" = Purpose::ToHand,
        ShuffleIntoDeck "ShuffleIntoDeck" = Purpose::ShuffleIntoDeck,
        ToDeckTop "ToDeckTop" = Purpose::ToDeckTop,
        ToDeckBottom "ToDeckBottom" = Purpose::ToDeckBottom,
        Discard "Discard" = Purpose::Discard,
        ToBench "ToBench" = Purpose::ToBench,
        ToActive "ToActive" = Purpose::ToActive,
        Reveal "Reveal" = Purpose::Reveal,
        Attach "Attach" = Purpose::Attach,
        MoveEnergy "MoveEnergy" = Purpose::MoveEnergy,
        ReceiveEnergy "ReceiveEnergy" = Purpose::ReceiveEnergy,
        UseAttached "UseAttached" = Purpose::UseAttached,
        SwitchIn "SwitchIn" = Purpose::SwitchIn,
        Damage "Damage" = Purpose::Damage,
        PlaceDamageCounters "PlaceDamageCounters" = Purpose::PlaceDamageCounters,
        RemoveDamageCounters "RemoveDamageCounters" = Purpose::RemoveDamageCounters,
        Heal "Heal" = Purpose::Heal,
        KnockOut "KnockOut" = Purpose::KnockOut,
        Evolve "Evolve" = Purpose::Evolve,
        EvolveInto "EvolveInto" = Purpose::EvolveInto,
        Devolve "Devolve" = Purpose::Devolve,
        Replace "Replace" = Purpose::Replace,
        ReplaceWith "ReplaceWith" = Purpose::ReplaceWith,
        ReceiveEffect "ReceiveEffect" = Purpose::ReceiveEffect,
        ApplyCondition "ApplyCondition" = Purpose::ApplyCondition,
        RecoverConditions "RecoverConditions" = Purpose::RecoverConditions,
        AttackSource "AttackSource" = Purpose::AttackSource,
        UseAttack "UseAttack" = Purpose::UseAttack,
        ForbidAttack "ForbidAttack" = Purpose::ForbidAttack,
        FlipCoin "FlipCoin" = Purpose::FlipCoin,
        Amount "Amount" = Purpose::Amount,
        ToLostZone "ToLostZone" = Purpose::ToLostZone,
    }
}

names! {
    NEW_ACTIVE_REASONS, new_active_code(NewActiveReason) {
        Retreat "Retreat" = NewActiveReason::Retreat,
        KnockedOut "KnockedOut" = NewActiveReason::KnockedOut,
    }
}

names! {
    TIMINGS, timing_code(TriggerTiming) {
        OnDamaged "OnDamaged" = TriggerTiming::OnDamaged,
        OnKnockOut "OnKnockOut" = TriggerTiming::OnKnockOut,
        OnAttachEnergy "OnAttachEnergy" = TriggerTiming::OnAttachEnergy,
        EndOfTurn "EndOfTurn" = TriggerTiming::EndOfTurn,
        AfterAttack "AfterAttack" = TriggerTiming::AfterAttack,
        Checkup "Checkup" = TriggerTiming::Checkup,
        OnBenched "OnBenched" = TriggerTiming::OnBenched,
        OnDiscardedFromDeck "OnDiscardedFromDeck" = TriggerTiming::OnDiscardedFromDeck,
        OnDiscardedByTrainer "OnDiscardedByTrainer" = TriggerTiming::OnDiscardedByTrainer,
    }
}

names! {
    ACTIONS, action_code(Choice) {
        GoFirst "GoFirst" = Choice::GoFirst,
        GoSecond "GoSecond" = Choice::GoSecond,
        Count "Count" = Choice::Count(_),
        Card "Card" = Choice::Card(_),
        PrizeSlot "PrizeSlot" = Choice::PrizeSlot(_),
        PlayBasic "PlayBasic" = Choice::PlayBasic { .. },
        Evolve "Evolve" = Choice::Evolve { .. },
        Attach "Attach" = Choice::Attach { .. },
        Play "Play" = Choice::Play { .. },
        AttachTool "AttachTool" = Choice::AttachTool { .. },
        Retreat "Retreat" = Choice::Retreat,
        Attack "Attack" = Choice::Attack { .. },
        AttackOf "AttackOf" = Choice::AttackOf { .. },
        UseAbility "UseAbility" = Choice::UseAbility { .. },
        UseStadium "UseStadium" = Choice::UseStadium,
        DiscardFossil "DiscardFossil" = Choice::DiscardFossil { .. },
        EndTurn "EndTurn" = Choice::EndTurn,
        Done "Done" = Choice::Done,
        Yes "Yes" = Choice::Yes,
        No "No" = Choice::No,
        Option "Option" = Choice::Option(_),
        BenchAttack "BenchAttack" = Choice::BenchAttack { .. },
        Number "Number" = Choice::Number(_),
        OtherNumber "OtherNumber" = Choice::OtherNumber,
        UseInDiscard "UseInDiscard" = Choice::UseInDiscard { .. },
        HandSign "HandSign" = Choice::HandSign(_),
        PlayTogether "PlayTogether" = Choice::PlayTogether { .. },
        PlayTurned "PlayTurned" = Choice::PlayTurned { .. },
    }
}

names! {
    CONTINUOUS, continuous_code(ContinuousEffect) {
        NegateAbilities "NegateAbilities" = ContinuousEffect::NegateAbilities,
        NegateTools "NegateTools" = ContinuousEffect::NegateTools,
        NegateSpecialEnergy "NegateSpecialEnergy" = ContinuousEffect::NegateSpecialEnergy(_),
        NegateSelfKnockOutAbilities "NegateSelfKnockOutAbilities" =
            ContinuousEffect::NegateSelfKnockOutAbilities,
        AddType "AddType" = ContinuousEffect::AddType(_),
        MaxHp "MaxHp" = ContinuousEffect::MaxHp(_),
        NoWeakness "NoWeakness" = ContinuousEffect::NoWeakness,
        NoResistance "NoResistance" = ContinuousEffect::NoResistance,
        AttackCost "AttackCost" = ContinuousEffect::AttackCost(_),
        NoAttackCost "NoAttackCost" = ContinuousEffect::NoAttackCost,
        RetreatCost "RetreatCost" = ContinuousEffect::RetreatCost(_),
        NoRetreatCost "NoRetreatCost" = ContinuousEffect::NoRetreatCost,
        Cannot "Cannot" = ContinuousEffect::Cannot(_),
        Can "Can" = ContinuousEffect::Can(_),
        EvolveOnEnteredTurn "EvolveOnEnteredTurn" = ContinuousEffect::EvolveOnEnteredTurn(_),
        EvolveAnyTurn "EvolveAnyTurn" = ContinuousEffect::EvolveAnyTurn,
        AttackOnFirstTurn "AttackOnFirstTurn" = ContinuousEffect::AttackOnFirstTurn,
        CannotUseAttack "CannotUseAttack" = ContinuousEffect::CannotUseAttack(_),
        CannotUseAttackOf "CannotUseAttackOf" = ContinuousEffect::CannotUseAttackOf(_),
        UseAttacksOf "UseAttacksOf" = ContinuousEffect::UseAttacksOf(_),
        AttackTwice "AttackTwice" = ContinuousEffect::AttackTwice { .. },
        AttackNeedsHeads "AttackNeedsHeads" = ContinuousEffect::AttackNeedsHeads,
        NoAttackDamage "NoAttackDamage" = ContinuousEffect::NoAttackDamage(_),
        NoAttackDamageFrom "NoAttackDamageFrom" = ContinuousEffect::NoAttackDamageFrom(_),
        NoAttackDamageFromOpponents "NoAttackDamageFromOpponents" =
            ContinuousEffect::NoAttackDamageFromOpponents(_),
        NoAttackEffects "NoAttackEffects" = ContinuousEffect::NoAttackEffects(_),
        NoTrainerEffects "NoTrainerEffects" = ContinuousEffect::NoTrainerEffects(_),
        NoCondition "NoCondition" = ContinuousEffect::NoCondition(_),
        RecoversFrom "RecoversFrom" = ContinuousEffect::RecoversFrom(_),
        DamageDealt "DamageDealt" = ContinuousEffect::DamageDealt { .. },
        DamageToOpponentsActive "DamageToOpponentsActive" =
            ContinuousEffect::DamageToOpponentsActive(_),
        DamageToOpponentsActiveWithTag "DamageToOpponentsActiveWithTag" =
            ContinuousEffect::DamageToOpponentsActiveWithTag { .. },
        IgnoresOpponentsActiveEffects "IgnoresOpponentsActiveEffects" =
            ContinuousEffect::IgnoresOpponentsActiveEffects,
        DamageTaken "DamageTaken" = ContinuousEffect::DamageTaken { .. },
        CannotPlay "CannotPlay" = ContinuousEffect::CannotPlay(_),
        CannotPlayWithTag "CannotPlayWithTag" = ContinuousEffect::CannotPlayWithTag(_),
        CannotAttachSpecialEnergy "CannotAttachSpecialEnergy" =
            ContinuousEffect::CannotAttachSpecialEnergy,
        ConditionCounters "ConditionCounters" = ContinuousEffect::ConditionCounters { .. },
        SurviveAttack "SurviveAttack" = ContinuousEffect::SurviveAttack { .. },
        KnockedOutToHand "KnockedOutToHand" = ContinuousEffect::KnockedOutToHand(_),
        PrizesTaken "PrizesTaken" = ContinuousEffect::PrizesTaken { .. },
        PrizesTakenOncePerGame "PrizesTakenOncePerGame" =
            ContinuousEffect::PrizesTakenOncePerGame { .. },
        NoPrizesTaken "NoPrizesTaken" = ContinuousEffect::NoPrizesTaken(_),
        MorePrizes "MorePrizes" = ContinuousEffect::MorePrizes { .. },
        RetreatEnergyToHand "RetreatEnergyToHand" = ContinuousEffect::RetreatEnergyToHand,
        WeaknessType "WeaknessType" = ContinuousEffect::WeaknessType(_),
        NoColorlessAttackCost "NoColorlessAttackCost" = ContinuousEffect::NoColorlessAttackCost,
        NoAttackEffectsFromOpponents "NoAttackEffectsFromOpponents" =
            ContinuousEffect::NoAttackEffectsFromOpponents(_),
        AttackCostOf "AttackCostOf" = ContinuousEffect::AttackCostOf { .. },
        NoHeal "NoHeal" = ContinuousEffect::NoHeal,
        DamageTakenFromOpponents "DamageTakenFromOpponents" =
            ContinuousEffect::DamageTakenFromOpponents { .. },
        AttackDamage "AttackDamage" = ContinuousEffect::AttackDamage { .. },
        AttackDamageOf "AttackDamageOf" = ContinuousEffect::AttackDamageOf { .. },
        BenchCapacity "BenchCapacity" = ContinuousEffect::BenchCapacity(_),
        AvoidAttackDamageOnHeads "AvoidAttackDamageOnHeads" =
            ContinuousEffect::AvoidAttackDamageOnHeads,
        SurviveAttackOnHeads "SurviveAttackOnHeads" = ContinuousEffect::SurviveAttackOnHeads,
        AttackCostBecomes "AttackCostBecomes" = ContinuousEffect::AttackCostBecomes { .. },
        AttackCostLess "AttackCostLess" = ContinuousEffect::AttackCostLess(_),
        SurviveAttackThenDiscard "SurviveAttackThenDiscard" =
            ContinuousEffect::SurviveAttackThenDiscard,
        NoCountersFromOpponents "NoCountersFromOpponents" =
            ContinuousEffect::NoCountersFromOpponents,
        NoOpponentsEffects "NoOpponentsEffects" = ContinuousEffect::NoOpponentsEffects,
        NoOpponentsAbilityEffects "NoOpponentsAbilityEffects" =
            ContinuousEffect::NoOpponentsAbilityEffects,
        CountersCannotMove "CountersCannotMove" = ContinuousEffect::CountersCannotMove,
        BasicEnergyUnits "BasicEnergyUnits" = ContinuousEffect::BasicEnergyUnits { .. },
        StaysInDiscard "StaysInDiscard" = ContinuousEffect::StaysInDiscard,
        WeaknessTimes "WeaknessTimes" = ContinuousEffect::WeaknessTimes(_),
        RetreatNeedsHeads "RetreatNeedsHeads" = ContinuousEffect::RetreatNeedsHeads,
        DamageToOpponentsActiveEvolved "DamageToOpponentsActiveEvolved" =
            ContinuousEffect::DamageToOpponentsActiveEvolved(_),
        NoAttackDamageOf "NoAttackDamageOf" = ContinuousEffect::NoAttackDamageOf { .. },
        NoEnergyFromHand "NoEnergyFromHand" = ContinuousEffect::NoEnergyFromHand,
        CannotReturnToHand "CannotReturnToHand" = ContinuousEffect::CannotReturnToHand,
        KeepsCondition "KeepsCondition" = ContinuousEffect::KeepsCondition(_),
        EvolvesFromHandAs "EvolvesFromHandAs" = ContinuousEffect::EvolvesFromHandAs { .. },
        DamageToOpponentsActiveWithAbility "DamageToOpponentsActiveWithAbility" =
            ContinuousEffect::DamageToOpponentsActiveWithAbility(_),
        DamageTakenThenDiscard "DamageTakenThenDiscard" =
            ContinuousEffect::DamageTakenThenDiscard { .. },
        CannotEvolveFromHand "CannotEvolveFromHand" = ContinuousEffect::CannotEvolveFromHand,
        CannotPlayPokemonWithAbility "CannotPlayPokemonWithAbility" =
            ContinuousEffect::CannotPlayPokemonWithAbility { .. },
        TrainersNeedHeads "TrainersNeedHeads" = ContinuousEffect::TrainersNeedHeads,
        ToolCapacity "ToolCapacity" = ContinuousEffect::ToolCapacity(_),
        ReflipAttackCoins "ReflipAttackCoins" = ContinuousEffect::ReflipAttackCoins { .. },
        AddTypesOfOwnBench "AddTypesOfOwnBench" = ContinuousEffect::AddTypesOfOwnBench,
        AttackCostNamed "AttackCostNamed" = ContinuousEffect::AttackCostNamed { .. },
        HealsDouble "HealsDouble" = ContinuousEffect::HealsDouble,
        OnlyTypeInPlay "OnlyTypeInPlay" = ContinuousEffect::OnlyTypeInPlay(_),
        DamageToOpponentsBench "DamageToOpponentsBench" =
            ContinuousEffect::DamageToOpponentsBench(_),
        IgnoresResistance "IgnoresResistance" = ContinuousEffect::IgnoresResistance,
        NoStadiumEffects "NoStadiumEffects" = ContinuousEffect::NoStadiumEffects,
        NoCountersFromOpponentsAttacks "NoCountersFromOpponentsAttacks" =
            ContinuousEffect::NoCountersFromOpponentsAttacks(_),
        KeepsDeck "KeepsDeck" = ContinuousEffect::KeepsDeck,
        CannotTakeFromDiscard "CannotTakeFromDiscard" = ContinuousEffect::CannotTakeFromDiscard,
        OnlyInSetup "OnlyInSetup" = ContinuousEffect::OnlyInSetup,
        CannotEvolveByHand "CannotEvolveByHand" = ContinuousEffect::CannotEvolveByHand,
        CoinsAreTails "CoinsAreTails" = ContinuousEffect::CoinsAreTails,
        KeepsTrainersInDiscard "KeepsTrainersInDiscard" =
            ContinuousEffect::KeepsTrainersInDiscard,
        SleepCoins "SleepCoins" = ContinuousEffect::SleepCoins(_),
        KnockedOutToLostZone "KnockedOutToLostZone" = ContinuousEffect::KnockedOutToLostZone,
        PrizesToLostZone "PrizesToLostZone" = ContinuousEffect::PrizesToLostZone,
        NegateToolsExcept "NegateToolsExcept" = ContinuousEffect::NegateToolsExcept(_),
        TypesOfOwnBasicEnergy "TypesOfOwnBasicEnergy" = ContinuousEffect::TypesOfOwnBasicEnergy,
        AttackAsleepOrParalyzed "AttackAsleepOrParalyzed" =
            ContinuousEffect::AttackAsleepOrParalyzed,
        EnergyFromHandNeedsHeads "EnergyFromHandNeedsHeads" =
            ContinuousEffect::EnergyFromHandNeedsHeads,
        TurnContinuesAfter "TurnContinuesAfter" = ContinuousEffect::TurnContinuesAfter(_),
        KeepsConditionOnHeads "KeepsConditionOnHeads" = ContinuousEffect::KeepsConditionOnHeads(_),
        DamageToOpponents "DamageToOpponents" = ContinuousEffect::DamageToOpponents { .. },
        BasicRetreatEnergyToHand "BasicRetreatEnergyToHand" =
            ContinuousEffect::BasicRetreatEnergyToHand,
        SupporterLimit "SupporterLimit" = ContinuousEffect::SupporterLimit(_),
        NegateAbilitiesOutOfPlay "NegateAbilitiesOutOfPlay" =
            ContinuousEffect::NegateAbilitiesOutOfPlay(_),
        KeepsEnergies "KeepsEnergies" = ContinuousEffect::KeepsEnergies { .. },
        SupportersOnlyDraw "SupportersOnlyDraw" = ContinuousEffect::SupportersOnlyDraw(_),
        PrizesTakenDiscarded "PrizesTakenDiscarded" = ContinuousEffect::PrizesTakenDiscarded(_),
        NoSupporterEffectsOnPlayer "NoSupporterEffectsOnPlayer" =
            ContinuousEffect::NoSupporterEffectsOnPlayer,
        TurnContinuesOnEvolvingInto "TurnContinuesOnEvolvingInto" =
            ContinuousEffect::TurnContinuesOnEvolvingInto(_),
        EvolveOnEnteredTurnToAny "EvolveOnEnteredTurnToAny" =
            ContinuousEffect::EvolveOnEnteredTurnToAny,
        EvolvesFromHandHealingAs "EvolvesFromHandHealingAs" =
            ContinuousEffect::EvolvesFromHandHealingAs(_),
        EvolvesFromHandInto "EvolvesFromHandInto" = ContinuousEffect::EvolvesFromHandInto(_),
        EvolvesFromHandAnyTurn "EvolvesFromHandAnyTurn" =
            ContinuousEffect::EvolvesFromHandAnyTurn,
        HealsOnEvolving "HealsOnEvolving" = ContinuousEffect::HealsOnEvolving,
        TwoEnergiesFromHand "TwoEnergiesFromHand" = ContinuousEffect::TwoEnergiesFromHand,
        MaxHpIs "MaxHpIs" = ContinuousEffect::MaxHpIs(_),
        AttackCostLessOf "AttackCostLessOf" = ContinuousEffect::AttackCostLessOf { .. },
        EnergiesAre "EnergiesAre" = ContinuousEffect::EnergiesAre(_),
        TypeIs "TypeIs" = ContinuousEffect::TypeIs(_),
        IgnoresWeakness "IgnoresWeakness" = ContinuousEffect::IgnoresWeakness,
        NoDamageFromOwnAttacks "NoDamageFromOwnAttacks" = ContinuousEffect::NoDamageFromOwnAttacks,
        KeepsBasicEnergies "KeepsBasicEnergies" = ContinuousEffect::KeepsBasicEnergies,
        DamageToActive "DamageToActive" = ContinuousEffect::DamageToActive(_),
        DamageToType "DamageToType" = ContinuousEffect::DamageToType { .. },
        NoAttackEffectsFrom "NoAttackEffectsFrom" = ContinuousEffect::NoAttackEffectsFrom(_),
        LessAttackDamageOnHeads "LessAttackDamageOnHeads" =
            ContinuousEffect::LessAttackDamageOnHeads(_),
        AddTag "AddTag" = ContinuousEffect::AddTag(_),
        ResistanceMinus "ResistanceMinus" = ContinuousEffect::ResistanceMinus(_),
        CannotUseGxAttacks "CannotUseGxAttacks" = ContinuousEffect::CannotUseGxAttacks,
        CannotPlayFromHand "CannotPlayFromHand" = ContinuousEffect::CannotPlayFromHand,
        AnyNumberOfEnergiesFromHand "AnyNumberOfEnergiesFromHand" =
            ContinuousEffect::AnyNumberOfEnergiesFromHand,
        StadiumIgnoresTrainers "StadiumIgnoresTrainers" =
            ContinuousEffect::StadiumIgnoresTrainers,
        WeaknessNotCalculated "WeaknessNotCalculated" =
            ContinuousEffect::WeaknessNotCalculated(_),
        DiscardedToHand "DiscardedToHand" = ContinuousEffect::DiscardedToHand,
        KnocksOutToLostZone "KnocksOutToLostZone" = ContinuousEffect::KnocksOutToLostZone,
        NoOwnersTrainerEffects "NoOwnersTrainerEffects" =
            ContinuousEffect::NoOwnersTrainerEffects(_),
        OnlyAttackOf "OnlyAttackOf" = ContinuousEffect::OnlyAttackOf(_),
        CoinsOfAttack "CoinsOfAttack" = ContinuousEffect::CoinsOfAttack { .. },
        TurnDraw "TurnDraw" = ContinuousEffect::TurnDraw(_),
        CalculatesWeaknessOnBench "CalculatesWeaknessOnBench" =
            ContinuousEffect::CalculatesWeaknessOnBench,
        TypesOfOpponentsActive "TypesOfOpponentsActive" = ContinuousEffect::TypesOfOpponentsActive,
        NegateStadiums "NegateStadiums" = ContinuousEffect::NegateStadiums,
        KnockedOutEnergiesToHand "KnockedOutEnergiesToHand" =
            ContinuousEffect::KnockedOutEnergiesToHand(_),
        NoAttackEffectsOnPlayer "NoAttackEffectsOnPlayer" =
            ContinuousEffect::NoAttackEffectsOnPlayer,
        GxAttackAgain "GxAttackAgain" = ContinuousEffect::GxAttackAgain,
        DiscardsNextStadium "DiscardsNextStadium" = ContinuousEffect::DiscardsNextStadium,
        PoisonFollowsTrainerSwitch "PoisonFollowsTrainerSwitch" = ContinuousEffect::PoisonFollowsTrainerSwitch,
        ReturnsFromActiveToDeck "ReturnsFromActiveToDeck" = ContinuousEffect::ReturnsFromActiveToDeck,
        ChoosesNextCoin "ChoosesNextCoin" = ContinuousEffect::ChoosesNextCoin,
    }
}

names! {
    TRIGGERS, trigger_code(TriggerWhen) {
        Damaged "Damaged" = TriggerWhen::Damaged,
        DamagedInActiveByOpponent "DamagedInActiveByOpponent" =
            TriggerWhen::DamagedInActiveByOpponent,
        EnergyAttached "EnergyAttached" = TriggerWhen::EnergyAttached(_),
        AttachedFromHand "AttachedFromHand" = TriggerWhen::AttachedFromHand(_),
        DiscardedByHoldersAttack "DiscardedByHoldersAttack" =
            TriggerWhen::DiscardedByHoldersAttack(_),
        EndOfTurn "EndOfTurn" = TriggerWhen::EndOfTurn(_),
        Checkup "Checkup" = TriggerWhen::Checkup,
        KnockedOut "KnockedOut" = TriggerWhen::KnockedOut { .. },
        DamagedByOpponent "DamagedByOpponent" = TriggerWhen::DamagedByOpponent,
        OwnDamagedInActiveByOpponent "OwnDamagedInActiveByOpponent" =
            TriggerWhen::OwnDamagedInActiveByOpponent(_),
        BasicPutOnBench "BasicPutOnBench" = TriggerWhen::BasicPutOnBench { .. },
        OpponentsActiveBenched "OpponentsActiveBenched" = TriggerWhen::OpponentsActiveBenched(_),
        EnergyAttachedFromHand "EnergyAttachedFromHand" = TriggerWhen::EnergyAttachedFromHand(_),
        EvolvedFromHand "EvolvedFromHand" = TriggerWhen::EvolvedFromHand(_),
        DiscardedFromDeckByOpponent "DiscardedFromDeckByOpponent" =
            TriggerWhen::DiscardedFromDeckByOpponent,
        OwnNamedDamagedInActiveByOpponent "OwnNamedDamagedInActiveByOpponent" =
            TriggerWhen::OwnNamedDamagedInActiveByOpponent(_),
        StayedAsleep "StayedAsleep" = TriggerWhen::StayedAsleep,
        BasicPlayedToBench "BasicPlayedToBench" = TriggerWhen::BasicPlayedToBench,
        OwnActiveBenched "OwnActiveBenched" = TriggerWhen::OwnActiveBenched,
        EnergyOfAttachedFromHand "EnergyOfAttachedFromHand" =
            TriggerWhen::EnergyOfAttachedFromHand(_),
        DiscardedFromHandByOpponent "DiscardedFromHandByOpponent" =
            TriggerWhen::DiscardedFromHandByOpponent,
        DiscardedByOwnTrainer "DiscardedByOwnTrainer" = TriggerWhen::DiscardedByOwnTrainer(_),
        OpponentRetreated "OpponentRetreated" = TriggerWhen::OpponentRetreated,
    }
}

names! {
    /// 効果を受けるもの。プレイヤーの `own` は、効果を受けているプレイヤー。
    RECIPIENT_NAMES, recipients_code(Recipients) {
        This "this_pokemon" = Recipients::This,
        OwnPokemon "own_pokemon" = Recipients::Field(FieldFilter { whose: Whose::Own, .. }),
        OpponentsPokemon "opponents_pokemon" =
            Recipients::Field(FieldFilter { whose: Whose::Opponent, .. }),
        BothPokemon "both_pokemon" = Recipients::Field(FieldFilter { whose: Whose::Both, .. }),
        OwnPlayer "own_player" = Recipients::Players(Whose::Own),
        OpponentPlayer "opponent_player" = Recipients::Players(Whose::Opponent),
        BothPlayers "both_players" = Recipients::Players(Whose::Both),
        PlayersWith "players_with" = Recipients::PlayersWith(..),
    }
}

names! {
    PERIODS, period_code(EffectPeriod) {
        DuringTurn "DuringTurn" = EffectPeriod::DuringTurn(_),
        ThroughTurn "ThroughTurn" = EffectPeriod::ThroughTurn(_),
        WhileInPlay "WhileInPlay" = EffectPeriod::WhileInPlay,
    }
}

names! {
    SOURCES, source_code(EffectSource) {
        Attack "Attack" = EffectSource::Attack(_),
        Ability "Ability" = EffectSource::Ability(_),
        Trainer "Trainer" = EffectSource::Trainer(_),
        Tool "Tool" = EffectSource::Tool(_),
        Energy "Energy" = EffectSource::Energy(_),
    }
}

names! {
    TRAINERS, trainer_code(TrainerKind) {
        Item "item" = TrainerKind::Item,
        Supporter "supporter" = TrainerKind::Supporter,
        Stadium "stadium" = TrainerKind::Stadium,
        Tool "tool" = TrainerKind::Tool,
    }
}

names! {
    STAGES, stage_code(Stage) {
        Basic "basic" = Stage::Basic,
        Stage1 "stage1" = Stage::Stage1,
        Stage2 "stage2" = Stage::Stage2,
        VMax "vmax" = Stage::VMax,
        VStar "vstar" = Stage::VStar,
        Restored "restored" = Stage::Restored,
        Mega "mega" = Stage::Mega,
        Break "break" = Stage::Break,
        VUnion "v_union" = Stage::VUnion,
    }
}

names! {
    ENERGY_TYPES, energy_type_code(EnergyType) {
        Grass "grass" = EnergyType::Grass,
        Fire "fire" = EnergyType::Fire,
        Water "water" = EnergyType::Water,
        Lightning "lightning" = EnergyType::Lightning,
        Psychic "psychic" = EnergyType::Psychic,
        Fighting "fighting" = EnergyType::Fighting,
        Darkness "darkness" = EnergyType::Darkness,
        Metal "metal" = EnergyType::Metal,
        Dragon "dragon" = EnergyType::Dragon,
        Fairy "fairy" = EnergyType::Fairy,
        Colorless "colorless" = EnergyType::Colorless,
    }
}

names! {
    DAMAGE_MARKS, damage_mark_code(DamageMark) {
        Plus "plus" = DamageMark::Plus,
        Times "times" = DamageMark::Times,
        Minus "minus" = DamageMark::Minus,
    }
}

names! {
    CONDITIONS, condition_code(SpecialCondition) {
        Poisoned "Poisoned" = SpecialCondition::Poisoned,
        Burned "Burned" = SpecialCondition::Burned,
        Asleep "Asleep" = SpecialCondition::Asleep,
        Paralyzed "Paralyzed" = SpecialCondition::Paralyzed,
        Confused "Confused" = SpecialCondition::Confused,
    }
}

names! {
    WHOSE, whose_code(Whose) {
        Own "Own" = Whose::Own,
        Opponent "Opponent" = Whose::Opponent,
        Both "Both" = Whose::Both,
    }
}

names! {
    /// カードのタグ。印刷された区分のあとに、効果文だけが使うまとまりを並べる。
    TAGS, tag_code(CardTag) {
        Ex "ex" = CardTag::Ex,
        MegaEx "mega_ex" = CardTag::MegaEx,
        Terastal "terastal" = CardTag::Terastal,
        RuleBox "rule_box" = CardTag::RuleBox,
        V "v" = CardTag::V,
        Ancient "ancient" = CardTag::Ancient,
        Future "future" = CardTag::Future,
        VMax "v_max" = CardTag::VMax,
        VStar "v_star" = CardTag::VStar,
        VUnion "v_union" = CardTag::VUnion,
        SingleStrike "single_strike" = CardTag::SingleStrike,
        RapidStrike "rapid_strike" = CardTag::RapidStrike,
        FusionStrike "fusion_strike" = CardTag::FusionStrike,
        Radiant "radiant" = CardTag::Radiant,
        Gx "gx" = CardTag::Gx,
        TagTeam "tag_team" = CardTag::TagTeam,
        PrismStar "prism_star" = CardTag::PrismStar,
        UltraBeast "ultra_beast" = CardTag::UltraBeast,
        Alolan "alolan" = CardTag::Alolan,
        OldEx "old_ex" = CardTag::OldEx,
        MegaEvolution "mega_evolution" = CardTag::MegaEvolution,
        Primal "primal" = CardTag::Primal,
        Break "break" = CardTag::Break,
        Restored "restored" = CardTag::Restored,
        DualType "dual_type" = CardTag::DualType,
        AncientTrait "ancient_trait" = CardTag::AncientTrait,
        TeamPlasma "team_plasma" = CardTag::TeamPlasma,
        FlareGear "flare_gear" = CardTag::FlareGear,
        Great "great" = CardTag::Great,
        Legend "legend" = CardTag::Legend,
        Sp "sp" = CardTag::Sp,
        LvX "lv_x" = CardTag::LvX,
        Star "star" = CardTag::Star,
        AceSpec "ace_spec" = CardTag::AceSpec,
        ExOrV "ex_or_v" = CardTag::ExOrV,
        VOrGx "v_or_gx" = CardTag::VOrGx,
        GxOrOldEx "gx_or_old_ex" = CardTag::GxOrOldEx,
        OwnedBy "owned_by" = CardTag::OwnedBy(_),
    }
}
