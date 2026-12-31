use std::collections::BTreeSet;
use std::fmt::Debug;

use ptcg_engine::{
    AbilityHolder, AbilityIndex, AttachedTo, AttackIndex, AttackLender, AttackRef, AttackerKind,
    BaseDamageChange, CardCatalog, CardId, CardName, CardTag, CardTags, ConditionImmunity,
    ContinuousEffect, CounterChange, CounterCondition, DamageCondition, DamageMark, DamageReceiver,
    DamageSize, EnergyType, GameConfig, HandSign, KnockOutCondition, NewActiveReason, Picks,
    PokemonAction, Position, PrizeSource, Purpose, ReflipLimit, SkillNameId, SpecialCondition,
    Stage, TrainerKind, TriggerPokemon, TriggerTiming, TriggerWhen, Whose,
};
use serde::Serialize;
use serde_json::json;

use super::*;
use crate::game::{Cards, Game, GameSettings};
use crate::seed::RandomChooser;
use crate::testing;

/// serde の名前。中身を持つ値では、外側の名前。
fn serde_name(value: &impl Serialize) -> String {
    let value = serde_json::to_value(value).unwrap();
    match value.as_str() {
        Some(name) => name.to_owned(),
        None => value.as_object().unwrap().keys().next().unwrap().clone(),
    }
}

/// `values` が `names` のすべてで、番号の名前が serde の名前と同じ。
fn check_names<T: Serialize + Copy + Debug>(names: &[&str], code: fn(T) -> i32, values: &[T]) {
    let mut seen = BTreeSet::new();
    for &value in values {
        let index = usize::try_from(code(value)).unwrap() - 1;
        assert_eq!(names[index], serde_name(&value), "{value:?}");
        seen.insert(index);
    }
    assert_eq!(seen.len(), names.len(), "試していない名前がある: {names:?}");
}

const CARD: CardIdx = CardIdx(0);

fn decision_kinds() -> Vec<DecisionKind> {
    let mut kinds = vec![
        DecisionKind::ChooseTurnOrder,
        DecisionKind::MulliganExtraDraw { max: 2 },
        DecisionKind::SetupActive,
        DecisionKind::SetupBench,
        DecisionKind::MainAction,
        DecisionKind::RetreatEnergy { cost: 2 },
        DecisionKind::TakePrize { count: 2 },
        DecisionKind::TakePrize { count: 1 },
        DecisionKind::UseCost {
            source: CARD,
            count: 2,
        },
        DecisionKind::CheckupBefore,
        DecisionKind::DeclaredAbility,
        DecisionKind::SecondAttack,
        DecisionKind::TrimBench { count: 2 },
        DecisionKind::Mulligan,
        DecisionKind::TrimTools { count: 1 },
        DecisionKind::DrawnCard { card: CARD },
        DecisionKind::TakenPrizes,
        DecisionKind::FirstTurnCard,
    ];
    let reasons = [NewActiveReason::Retreat, NewActiveReason::KnockedOut];
    kinds.extend(reasons.map(|reason| DecisionKind::NewActive { reason }));
    kinds.extend(TIMINGS.map(|timing| DecisionKind::TriggerOrder { timing }));
    kinds.extend(PROMPTS.map(|prompt| DecisionKind::EffectChoice {
        source: CARD,
        prompt,
    }));
    kinds
}

const PROMPTS: [EffectPrompt; 12] = [
    EffectPrompt::Cards,
    EffectPrompt::Pokemon,
    EffectPrompt::Order,
    EffectPrompt::Attack,
    EffectPrompt::YesNo,
    EffectPrompt::Option { count: 3 },
    EffectPrompt::Reflip { heads: 1, tails: 2 },
    EffectPrompt::Prize {
        player: PlayerId::P1,
    },
    EffectPrompt::Hp {
        name: CardName(CardId(1)),
    },
    EffectPrompt::RockPaperScissors { round: 2 },
    EffectPrompt::PokemonType,
    EffectPrompt::CoinFace,
];

const TIMINGS: [TriggerTiming; 9] = [
    TriggerTiming::OnDamaged,
    TriggerTiming::OnKnockOut,
    TriggerTiming::OnAttachEnergy,
    TriggerTiming::EndOfTurn,
    TriggerTiming::AfterAttack,
    TriggerTiming::Checkup,
    TriggerTiming::OnBenched,
    TriggerTiming::OnDiscardedFromDeck,
    TriggerTiming::OnDiscardedByTrainer,
];

fn choices(card: CardIdx, target: CardIdx) -> Vec<Choice> {
    vec![
        Choice::GoFirst,
        Choice::GoSecond,
        Choice::Count(1),
        Choice::Card(card),
        Choice::PrizeSlot(2),
        Choice::PlayBasic { card },
        Choice::Evolve { card, target },
        Choice::Attach {
            energy: card,
            to: target,
        },
        Choice::Play { card },
        Choice::AttachTool {
            tool: card,
            to: target,
        },
        Choice::Retreat,
        Choice::Attack {
            attack: AttackIndex(1),
        },
        Choice::AttackOf {
            card,
            attack: AttackIndex(1),
        },
        Choice::UseAbility {
            pokemon: target,
            ability: AbilityIndex(0),
        },
        Choice::UseStadium,
        Choice::DiscardFossil { pokemon: target },
        Choice::EndTurn,
        Choice::Done,
        Choice::Yes,
        Choice::No,
        Choice::Option(1),
        Choice::BenchAttack {
            pokemon: target,
            of: Some(card),
            attack: AttackIndex(1),
        },
        Choice::Number(120),
        Choice::OtherNumber,
        Choice::UseInDiscard { card },
        Choice::HandSign(HandSign::Paper),
        Choice::PlayTogether { card },
        Choice::PlayTurned { card },
    ]
}

/// 語彙の名前は、辞書の観測に出る名前と同じ。
#[test]
fn vocabulary_names_match_the_dictionary() {
    use ContinuousEffect as E;
    use EnergyType as T;

    check_names(v::DECISIONS, v::decision_code, &decision_kinds());
    check_names(v::ACTIONS, v::action_code, &choices(CARD, CARD));
    check_names(v::TIMINGS, v::timing_code, &TIMINGS);
    check_names(
        v::NEW_ACTIVE_REASONS,
        v::new_active_code,
        &[NewActiveReason::Retreat, NewActiveReason::KnockedOut],
    );
    check_names(v::PROMPTS, v::prompt_code, &PROMPTS);
    check_names(
        v::ENERGY_TYPES,
        v::energy_type_code,
        &[
            T::Grass,
            T::Fire,
            T::Water,
            T::Lightning,
            T::Psychic,
            T::Fighting,
            T::Darkness,
            T::Metal,
            T::Dragon,
            T::Fairy,
            T::Colorless,
        ],
    );
    check_names(
        v::STAGES,
        v::stage_code,
        &[
            Stage::Basic,
            Stage::Stage1,
            Stage::Stage2,
            Stage::VMax,
            Stage::VStar,
            Stage::Restored,
            Stage::Mega,
            Stage::Break,
            Stage::VUnion,
        ],
    );
    check_names(
        v::TRAINERS,
        v::trainer_code,
        &[
            TrainerKind::Item,
            TrainerKind::Supporter,
            TrainerKind::Stadium,
            TrainerKind::Tool,
        ],
    );
    check_names(
        v::DAMAGE_MARKS,
        v::damage_mark_code,
        &[DamageMark::Plus, DamageMark::Times, DamageMark::Minus],
    );
    check_names(
        v::CONDITIONS,
        v::condition_code,
        &[
            SpecialCondition::Poisoned,
            SpecialCondition::Burned,
            SpecialCondition::Asleep,
            SpecialCondition::Paralyzed,
            SpecialCondition::Confused,
        ],
    );
    check_names(
        v::WHOSE,
        v::whose_code,
        &[Whose::Own, Whose::Opponent, Whose::Both],
    );
    let always = DamageCondition::Always;
    check_names(
        v::CONTINUOUS,
        v::continuous,
        &[
            E::NegateAbilities,
            E::NegateTools,
            E::NegateSpecialEnergy(1),
            E::NegateSelfKnockOutAbilities,
            E::AddType(T::Fire),
            E::MaxHp(10),
            E::NoWeakness,
            E::NoResistance,
            E::AttackCost(1),
            E::NoAttackCost,
            E::RetreatCost(1),
            E::NoRetreatCost,
            E::Cannot(PokemonAction::Attack),
            E::Can(PokemonAction::Attack),
            E::EvolveOnEnteredTurn(T::Grass),
            E::EvolveAnyTurn,
            E::AttackOnFirstTurn,
            E::CannotUseAttack(AttackIndex(0)),
            E::CannotUseAttackOf(AttackRef {
                card: CardId(1),
                attack: AttackIndex(0),
            }),
            E::UseAttacksOf(AttackLender::OwnBench),
            E::AttackTwice { own_only: true },
            E::AttackNeedsHeads,
            E::NoAttackDamage(always),
            E::NoAttackDamageFrom(AttackerKind::Basic),
            E::NoAttackDamageFromOpponents(AttackerKind::Basic),
            E::NoAttackEffects(always),
            E::NoTrainerEffects(TrainerKind::Item),
            E::NoCondition(ConditionImmunity::All),
            E::RecoversFrom(ConditionImmunity::All),
            E::DamageDealt {
                amount: 10,
                when: always,
            },
            E::DamageToOpponentsActive(10),
            E::DamageToOpponentsActiveWithTag {
                amount: 10,
                tag: CardTag::Ex,
            },
            E::IgnoresOpponentsActiveEffects,
            E::DamageTaken {
                amount: 10,
                when: always,
            },
            E::CannotPlay(TrainerKind::Item),
            E::CannotPlayWithTag(CardTag::AceSpec),
            E::CannotAttachSpecialEnergy,
            E::ConditionCounters {
                condition: CounterCondition::Poisoned,
                change: CounterChange::More(1),
            },
            E::SurviveAttack {
                full_hp: true,
                when: always,
            },
            E::KnockedOutToHand(KnockOutCondition::Any),
            E::PrizesTaken {
                amount: -1,
                when: KnockOutCondition::Any,
            },
            E::PrizesTakenOncePerGame {
                amount: -1,
                when: KnockOutCondition::Any,
            },
            E::NoPrizesTaken(KnockOutCondition::Any),
            E::MorePrizes {
                count: 1,
                from: PrizeSource::Active,
            },
            E::RetreatEnergyToHand,
            E::WeaknessType(T::Fire),
            E::NoColorlessAttackCost,
            E::NoAttackEffectsFromOpponents(AttackerKind::Basic),
            E::AttackCostOf {
                attack: AttackIndex(0),
                amount: -1,
            },
            E::NoHeal,
            E::DamageTakenFromOpponents {
                amount: -30,
                from: AttackerKind::Basic,
            },
            E::AttackDamage {
                attack: AttackIndex(0),
                change: BaseDamageChange::Become(120),
            },
            E::AttackDamageOf {
                attack: AttackRef {
                    card: CardId(1),
                    attack: AttackIndex(0),
                },
                change: BaseDamageChange::More(50),
            },
            E::BenchCapacity(3),
            E::ToolCapacity(2),
            E::ReflipAttackCoins {
                limit: ReflipLimit::EachCard,
                any_player: false,
            },
            E::AvoidAttackDamageOnHeads,
            E::SurviveAttackOnHeads,
            E::AttackCostBecomes {
                attack: AttackIndex(0),
                energy_type: T::Colorless,
                count: 1,
            },
            E::AttackCostLess(1),
            E::SurviveAttackThenDiscard,
            E::NoCountersFromOpponents,
            E::NoOpponentsEffects,
            E::NoOpponentsAbilityEffects,
            E::CountersCannotMove,
            E::BasicEnergyUnits {
                energy_type: T::Grass,
                units: 2,
            },
            E::StaysInDiscard,
            E::WeaknessTimes(4),
            E::RetreatNeedsHeads,
            E::DamageToOpponentsActiveEvolved(30),
            E::NoAttackDamageOf {
                size: DamageSize::AtLeast(100),
                when: DamageCondition::Always,
            },
            E::NoEnergyFromHand,
            E::CannotReturnToHand,
            E::KeepsCondition(SpecialCondition::Confused),
            E::EvolvesFromHandAs {
                name: CardId(1),
                into: CardTag::Ex,
            },
            E::DamageToOpponentsActiveWithAbility(30),
            E::DamageTakenThenDiscard {
                amount: -60,
                from: AttackerKind::OfType(T::Fire),
            },
            E::CannotEvolveFromHand,
            E::TrainersNeedHeads,
            E::CannotPlayPokemonWithAbility { except: None },
            E::AddTypesOfOwnBench,
            E::AttackCostNamed {
                attack: SkillNameId(0),
                amount: -1,
            },
            E::HealsDouble,
            E::OnlyTypeInPlay(T::Darkness),
            E::DamageToOpponentsBench(30),
            E::IgnoresResistance,
            E::NoStadiumEffects,
            E::NoCountersFromOpponentsAttacks(AttackerKind::Basic),
            E::KeepsDeck,
            E::CannotTakeFromDiscard,
            E::OnlyInSetup,
            E::CannotEvolveByHand,
            E::CoinsAreTails,
            E::KeepsTrainersInDiscard,
            E::SleepCoins(2),
            E::KnockedOutToLostZone,
            E::PrizesToLostZone,
            E::NegateToolsExcept(CardId(1)),
            E::TypesOfOwnBasicEnergy,
            E::AttackAsleepOrParalyzed,
            E::EnergyFromHandNeedsHeads,
            E::TurnContinuesAfter(CardId(1)),
            E::KeepsConditionOnHeads(SpecialCondition::Burned),
            E::DamageToOpponents {
                amount: 30,
                to: Position::Active,
                receiver: DamageReceiver::OfType(T::Fire),
            },
            E::BasicRetreatEnergyToHand,
            E::SupporterLimit(3),
            E::NegateAbilitiesOutOfPlay(AbilityHolder::OfStage(Stage::Basic)),
            E::KeepsEnergies {
                basic_only: true,
                returning: false,
            },
            E::SupportersOnlyDraw(3),
            E::PrizesTakenDiscarded(KnockOutCondition::Any),
            E::NoSupporterEffectsOnPlayer,
            E::TurnContinuesOnEvolvingInto(CardId(1)),
            E::EvolveOnEnteredTurnToAny,
            E::EvolvesFromHandHealingAs(CardId(1)),
            E::EvolvesFromHandInto(Stage::Stage1),
            E::EvolvesFromHandAnyTurn,
            E::HealsOnEvolving,
            E::TwoEnergiesFromHand,
            E::MaxHpIs(200),
            E::AttackCostLessOf {
                energy_type: T::Fairy,
                count: 1,
            },
            E::EnergiesAre(T::Fire),
            E::TypeIs(T::Grass),
            E::IgnoresWeakness,
            E::NoDamageFromOwnAttacks,
            E::KeepsBasicEnergies,
            E::DamageToActive(10),
            E::NoAttackEffectsFrom(AttackerKind::WithTag(CardTag::OldEx)),
            E::LessAttackDamageOnHeads(50),
            E::AddTag(CardTag::TeamPlasma),
            E::DamageToType {
                amount: 50,
                energy_type: T::Darkness,
            },
            E::ResistanceMinus(40),
            E::CannotUseGxAttacks,
            E::CannotPlayFromHand,
            E::AnyNumberOfEnergiesFromHand,
            E::StadiumIgnoresTrainers,
            E::WeaknessNotCalculated(T::Psychic),
            E::DiscardedToHand,
            E::KnocksOutToLostZone,
            E::NoOwnersTrainerEffects(TrainerKind::Item),
            E::OnlyAttackOf(AttackRef {
                card: CardId(1),
                attack: AttackIndex(0),
            }),
            E::CoinsOfAttack {
                attack: SkillNameId(0),
                count: 6,
            },
            E::TurnDraw(2),
            E::CalculatesWeaknessOnBench,
            E::TypesOfOpponentsActive,
            E::NegateStadiums,
            E::KnockedOutEnergiesToHand(KnockOutCondition::Any),
            E::NoAttackEffectsOnPlayer,
            E::GxAttackAgain,
            E::DiscardsNextStadium,
            E::ChoosesNextCoin,
            E::PoisonFollowsTrainerSwitch,
            E::ReturnsFromActiveToDeck,
        ],
    );
    check_names(
        v::TRIGGERS,
        |when| v::trigger(when) - number(v::CONTINUOUS.len()),
        &[
            TriggerWhen::Damaged,
            TriggerWhen::DamagedInActiveByOpponent,
            TriggerWhen::EnergyAttached(TriggerPokemon::This),
            TriggerWhen::AttachedFromHand(AttachedTo::Any),
            TriggerWhen::DiscardedByHoldersAttack(None),
            TriggerWhen::EndOfTurn(Whose::Own),
            TriggerWhen::Checkup,
            TriggerWhen::KnockedOut {
                pokemon: TriggerPokemon::This,
                when: KnockOutCondition::Any,
            },
            TriggerWhen::DamagedByOpponent,
            TriggerWhen::OwnDamagedInActiveByOpponent(T::Fire),
            TriggerWhen::BasicPutOnBench { except: None },
            TriggerWhen::OpponentsActiveBenched(Position::Any),
            TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
            TriggerWhen::EvolvedFromHand(TriggerPokemon::This),
            TriggerWhen::DiscardedFromDeckByOpponent,
            TriggerWhen::OwnNamedDamagedInActiveByOpponent([CardId(1); 2]),
            TriggerWhen::StayedAsleep,
            TriggerWhen::BasicPlayedToBench,
            TriggerWhen::OwnActiveBenched,
            TriggerWhen::EnergyOfAttachedFromHand(T::Water),
            TriggerWhen::DiscardedFromHandByOpponent,
            TriggerWhen::DiscardedByOwnTrainer(CardId(1)),
            TriggerWhen::OpponentRetreated,
        ],
    );
}

/// 名前から作ったタグの番号が、一覧の位置と同じ。持ち主だけは、別の一覧に並べる。
#[test]
fn every_tag_has_its_own_code() {
    for (code, &name) in (1..).zip(v::TAGS) {
        let tag: CardTag = match name {
            "owned_by" => continue,
            name => serde_json::from_value(json!(name)).unwrap(),
        };
        assert_eq!(v::tag_code(tag), code, "{name}");
    }
    assert!(CardTags::default().is_empty());
    let entries = v::ARGUMENT.entries();
    let name = |argument: v::Argument| entries[usize::try_from(argument.code()).unwrap()].as_str();
    assert_eq!(name(v::Argument::None), "none");
    assert_eq!(name(v::Argument::WithAbility), "with_ability");
    assert_eq!(
        name(v::Argument::AttacksOf(AttackLender::ThisTool)),
        "this_tool"
    );
    assert_eq!(name(v::Argument::WithSpecialEnergy), "with_special_energy");
    assert_eq!(name(v::Argument::EnergiesAtMost), "energies_at_most");
    assert_eq!(name(v::Argument::Benched), "benched");
    for (argument, expected) in [
        (
            v::Argument::AttacksOf(AttackLender::OwnDiscardedBasics),
            "own_discarded_basics",
        ),
        (
            v::Argument::AttacksOf(AttackLender::OwnBasics),
            "own_basics",
        ),
        (
            v::Argument::AttacksOf(AttackLender::BothFields),
            "both_fields",
        ),
        (
            v::Argument::AttacksOf(AttackLender::OpponentsActive),
            "opponents_active",
        ),
        (v::Argument::RemainingHpAtMost, "remaining_hp_at_most"),
        (v::Argument::OfAttackersWeakness, "of_attackers_weakness"),
    ] {
        assert_eq!(name(argument), expected);
    }
    assert_eq!(name(v::Argument::Active), "active");
    for (stage, expected) in [
        (Stage::Restored, "restored"),
        (Stage::Mega, "mega"),
        (Stage::Break, "break"),
        (Stage::VUnion, "v_union"),
        (Stage::Basic, "basic"),
        (Stage::Stage1, "stage1"),
        (Stage::Stage2, "stage2"),
        (Stage::VMax, "vmax"),
        (Stage::VStar, "vstar"),
    ] {
        assert_eq!(name(v::Argument::Stage(stage)), expected);
    }
    assert_eq!(
        name(v::Argument::Type(EnergyType::Colorless)),
        "type:colorless"
    );
    let condition = v::Argument::Condition(SpecialCondition::Poisoned);
    assert_eq!(name(condition), "condition:Poisoned");
    assert_eq!(
        name(v::Argument::Trainer(TrainerKind::Tool)),
        "trainer:tool"
    );
    assert_eq!(name(v::Argument::PokemonOf(Whose::Both)), "pokemon_of:Both");
    assert_eq!(name(v::Argument::Tag(CardTag::Ex)), "tag:ex");
    let owner = ptcg_engine::OwnerId(14);
    let owned = v::Argument::Tag(CardTag::OwnedBy(owner));
    assert_eq!(name(owned), format!("owner:{}", ptcg_cards::OWNERS[14]));
}

/// 番が始まり、両者のバトル場が見えている対戦。
fn game_in_progress() -> Game {
    game_in_progress_with(&testing::cards())
}

fn game_in_progress_with(cards: &Cards) -> Game {
    let settings = GameSettings::new(GameConfig::default()).unwrap();
    let mut game = Game::new(cards, testing::decks(), [1; 32], settings).unwrap();
    let mut chooser = RandomChooser::new(1, 0);
    while game.turn() < 4 {
        let action = chooser.choose(game.num_actions()).unwrap();
        game.step(i64::try_from(action).unwrap()).unwrap();
    }
    game
}

/// 名前の付いた列の値。
fn column(encoding: &Encoding, table: Table, name: &str) -> Vec<i32> {
    let at = table.columns().iter().position(|c| c.name == name).unwrap();
    let rows = encoding.values(table).chunks_exact(table.width());
    rows.map(|row| row[at]).collect()
}

/// どの種類の判断と行動も配列になり、中身が違えば配列も違う。
#[test]
fn every_decision_and_action_is_encoded() {
    let game = game_in_progress();
    let cards = testing::cards();
    let me = game.player().unwrap();
    let observation = game.observe(me).unwrap();
    let own = observation.player(me);
    let active = own.active().unwrap().card().unwrap();
    let hand = own.hand().known()[0];
    let encode = |kind: DecisionKind, picked: u8| {
        let mut kind = serde_json::to_value(kind).unwrap();
        for name in ["UseCost", "EffectChoice"] {
            if let Some(source) = kind.pointer_mut(&format!("/{name}/source")) {
                *source = json!(active.idx());
            }
        }
        let decision: PendingDecision = serde_json::from_value(json!({
            "player": me,
            "kind": kind,
            "choices": choices(hand.idx(), active.idx()),
            "picks": {"picked": picked, "min": 1, "max": 3},
        }))
        .unwrap();
        let mut encoding = Encoding::default();
        encoding.fill(cards.db(), &observation, Some(&decision));
        encoding
    };

    let mut seen = BTreeSet::new();
    for kind in decision_kinds() {
        for picked in [0, 1] {
            let encoding = encode(kind, picked);
            assert!(seen.insert(encoding.globals.clone()), "{kind:?}");
            let source = column(&encoding, Table::Globals, "decision_source");
            let has_source = matches!(
                kind,
                DecisionKind::UseCost { .. } | DecisionKind::EffectChoice { .. }
            );
            assert_eq!(source, [if has_source { 0 } else { NO_ROW }], "{kind:?}");
        }
    }

    let encoding = encode(DecisionKind::MainAction, 0);
    let codes = column(&encoding, Table::Actions, "action");
    assert_eq!(codes, (1..=number(v::ACTIONS.len())).collect::<Vec<_>>());
    let [active_card, hand_card] = [active, hand].map(|card| card_number(cards.db(), card.id()));
    let hand_row = encoding.place(hand.idx()).row;
    let rows = encoding.values(Table::Actions);
    for (choice, row) in choices(hand.idx(), active.idx())
        .into_iter()
        .zip(rows.chunks_exact(Table::Actions.width()))
    {
        let expected = match choice {
            Choice::Card(_)
            | Choice::PlayBasic { .. }
            | Choice::Play { .. }
            | Choice::PlayTogether { .. }
            | Choice::PlayTurned { .. }
            | Choice::UseInDiscard { .. } => [hand_row, NO_ROW, hand_card, 0, -1],
            Choice::Evolve { .. } | Choice::Attach { .. } | Choice::AttachTool { .. } => {
                [hand_row, 0, hand_card, active_card, -1]
            }
            Choice::Retreat | Choice::DiscardFossil { .. } => [0, NO_ROW, active_card, 0, -1],
            Choice::Attack { .. } => [0, NO_ROW, active_card, 0, 1],
            Choice::AttackOf { .. } => [hand_row, NO_ROW, hand_card, 0, 1],
            Choice::BenchAttack { .. } => [0, hand_row, active_card, hand_card, 1],
            Choice::UseAbility { .. } => [0, NO_ROW, active_card, 0, 0],
            Choice::Count(n) | Choice::PrizeSlot(n) | Choice::Option(n) => {
                [NO_ROW, NO_ROW, 0, 0, i32::from(n)]
            }
            Choice::HandSign(_) => [NO_ROW, NO_ROW, 0, 0, 2],
            Choice::Number(n) => [NO_ROW, NO_ROW, 0, 0, i32::from(n)],
            // スタジアムは場に無い。
            Choice::GoFirst
            | Choice::GoSecond
            | Choice::UseStadium
            | Choice::EndTurn
            | Choice::Done
            | Choice::Yes
            | Choice::No
            | Choice::OtherNumber => [NO_ROW, NO_ROW, 0, 0, -1],
        };
        assert_eq!(row[1..6], expected, "{choice:?}");
        assert_eq!(row[6..], [0], "{choice:?}");
    }
}

/// 見えないカードを指す行動は、カードも行も出さない。前に書いた、見えている側の配列も残らない。
#[test]
fn an_unseen_card_is_never_named() {
    let game = game_in_progress();
    let cards = testing::cards();
    let me = game.player().unwrap();
    let mut encoding = Encoding::default();
    game.encode(me, &mut encoding).unwrap();
    let hand = game.observe(me).unwrap().player(me).hand().known()[0];
    assert_ne!(encoding.place(hand.idx()).row, NO_ROW);

    let rival = me.opponent();
    let decision: PendingDecision = serde_json::from_value(json!({
        "player": rival,
        "kind": {"EffectChoice": {"source": hand.idx(), "prompt": "Cards"}},
        "choices": [Choice::Card(hand.idx())],
        "picks": Picks::ONE,
    }))
    .unwrap();
    let observation = game.observe(rival).unwrap();
    encoding.fill(cards.db(), &observation, Some(&decision));
    let source = |name| column(&encoding, Table::Globals, name);
    assert_eq!(source("decision_source"), [NO_ROW]);
    assert_eq!(source("decision_source_card"), [0]);
    let row = encoding.values(Table::Actions);
    assert_eq!(row[1..], [NO_ROW, NO_ROW, 0, 0, -1, 0]);
}

/// 保存した状態を `change` で書き換えて読む。
fn edited(cards: &Cards, game: &Game, change: impl FnOnce(&mut serde_json::Value)) -> Game {
    let saved = String::from_utf8(game.save().unwrap()).unwrap();
    let (header, state) = saved.split_once('\n').unwrap();
    let mut state = serde_json::from_str(state).unwrap();
    change(&mut state);
    Game::load(cards, format!("{header}\n{state}").as_bytes()).unwrap()
}

/// スタジアムの効果を使う行動は、どちらのプレイヤーが出したスタジアムでも、その行を指す。
#[test]
fn use_stadium_points_at_the_stadium_of_either_player() {
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("../../tests/data/cards.json")).unwrap();
    data["cards"].as_array_mut().unwrap().push(json!({
        "kind": "trainer", "id": 301, "name": "架空のスタジアム", "expansion": "SV1S",
        "regulations": [], "trainer": "stadium", "tags": [], "text": "架空の効果。",
    }));
    let cards = Cards::from_json(&data.to_string()).unwrap();
    let game = game_in_progress_with(&cards);
    let me = game.player().unwrap();
    for owner in [0, 1] {
        let mut stadium = 0;
        let game = edited(&cards, &game, |state| {
            let hand = state["players"][owner]["hand"].as_array_mut().unwrap();
            stadium = hand.pop().unwrap().as_u64().unwrap();
            state["players"][owner]["stadium"] = json!(stadium);
            let card = &mut state["cards"][usize::try_from(stadium).unwrap()];
            card["id"] = json!(301);
            card["known"] = json!([true, true]);
        });
        let decision: PendingDecision = serde_json::from_value(json!({
            "player": me,
            "kind": "MainAction",
            "choices": [Choice::UseStadium],
            "picks": Picks::ONE,
        }))
        .unwrap();
        let mut encoding = Encoding::default();
        encoding.fill(cards.db(), &game.observe(me).unwrap(), Some(&decision));
        let row = encoding.place(CardIdx(u16::try_from(stadium).unwrap())).row;
        assert_ne!(row, NO_ROW);
        assert_eq!(column(&encoding, Table::Actions, "source"), [row]);
        let number = card_number(cards.db(), ptcg_engine::CardId(301));
        assert_eq!(column(&encoding, Table::Actions, "source_card"), [number]);
    }
}

/// 特殊エネルギーは、今働くタイプと個数で数える。2 つのタイプとして働くものは、両方に数える。
#[test]
fn special_energies_are_counted_as_what_they_provide() {
    let two_types = "このカードは「ロケット団のポケモン」にしかつけられず、「ロケット団のポケモン」以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー2個ぶんとしてはたらく。";
    let double = "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは「-20」される。";
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("../../tests/data/cards.json")).unwrap();
    for (id, text) in [(401, two_types), (402, double)] {
        data["cards"].as_array_mut().unwrap().push(json!({
            "kind": "special_energy", "id": id, "name": format!("架空のエネルギー{id}"),
            "expansion": "SV1S", "regulations": [], "tags": [], "text": text,
        }));
    }
    let cards = Cards::from_json(&data.to_string()).unwrap();
    let game = game_in_progress_with(&cards);
    let me = game.player().unwrap();
    let owner = usize::from(me == PlayerId::P1);
    let mut attached = Vec::new();
    let game = edited(&cards, &game, |state| {
        let own = &mut state["players"][owner];
        let before = own["active"]["energies"].take();
        let discard = own["discard"].as_array_mut().unwrap();
        discard.extend(before.as_array().unwrap().iter().cloned());
        for id in [401, 402] {
            let deck = state["players"][owner]["deck"].as_array_mut().unwrap();
            let card = deck.pop().unwrap();
            state["cards"][usize::try_from(card.as_u64().unwrap()).unwrap()]["id"] = json!(id);
            state["cards"][usize::try_from(card.as_u64().unwrap()).unwrap()]["known"] =
                json!([true, true]);
            attached.push(card);
        }
        state["players"][owner]["active"]["energies"] = json!(attached);
    });
    let mut encoding = Encoding::default();
    game.encode(me, &mut encoding).unwrap();
    let count = |name: &str| column(&encoding, Table::Entities, name)[0];
    for (name, units) in [
        ("energy_psychic", 2),
        ("energy_darkness", 2),
        ("energy_colorless", 2),
        ("energy_any", 0),
        ("energy_total", 4),
    ] {
        assert_eq!(count(name), units, "{name}");
    }
}

/// 使った特性と最後のワザは、カードの中の並び順と、使ったポケモンの行を持つ。
#[test]
fn used_abilities_and_attacks_keep_their_index() {
    let cards = testing::cards();
    let game = edited(&cards, &game_in_progress(), |state| {
        let active = state["players"][0]["active"].clone();
        let use_of = |ability: u8, pokemon: &serde_json::Value| {
            json!({
                "player": "P0",
                "pokemon": pokemon,
                "card": active["card"],
                "ability": ability,
            })
        };
        let gone = json!(9_999);
        state["used_abilities"] = json!([use_of(2, &active["id"]), use_of(0, &gone)]);
        state["history"]["attacks"] = json!([
            {"turn": 1, "pokemon": active["id"], "attack": 1, "card": active["card"]},
            null,
        ]);
    });
    for (viewer, row) in [(PlayerId::P0, 0), (PlayerId::P1, 1)] {
        let mut encoding = Encoding::default();
        game.encode(viewer, &mut encoding).unwrap();
        let names = v::HISTORY.entries();
        let records = column(&encoding, Table::History, "record");
        let columns = ["index", "pokemon", "side"].map(|name| {
            let values = column(&encoding, Table::History, name);
            let rows = records.iter().zip(values);
            let used = |record: i32| {
                let name = names[usize::try_from(record).unwrap()].as_str();
                ["ability_used", "attack_used"].contains(&name)
            };
            rows.filter(|&(&record, _)| used(record))
                .map(|(_, value)| value)
                .collect::<Vec<_>>()
        });
        let own_field = game.observe(viewer).unwrap();
        let field = own_field.player(viewer);
        // 相手の場のポケモンは、自分の場のポケモンのあとに並ぶ。
        let row = row * (1 + number(field.bench().len()));
        let side = side(viewer, PlayerId::P0);
        assert_eq!(
            columns,
            [vec![2, 0, 1], vec![row, NO_ROW, row], vec![side; 3]]
        );
    }
}

/// 自分のバトルポケモンが効果を受けている対戦。
fn game_with_an_effect() -> Game {
    edited(&testing::cards(), &game_in_progress(), |state| {
        let active = state["players"][0]["active"].clone();
        state["effects"] = json!([{
            "pokemon": active["id"],
            "kind": {"Continuous": "NoWeakness"},
            "span": "WhileInPlay",
            "origin": {"Attack": active["card"]},
            "user": "P0",
        }]);
    })
}

/// 番の終わりに働くことにした効果は、使ったプレイヤーの行になる。
#[test]
fn an_effect_waiting_for_the_end_of_the_turn_is_a_row() {
    let game = edited(&testing::cards(), &game_in_progress(), |state| {
        let active = state["players"][0]["active"].clone();
        state["player_listeners"] = json!([{
            "player": "P0",
            "trigger": {
                "when": {"EndOfTurn": "Own"},
                "effect": {"ShuffleDeck": {"player": "You"}},
            },
            "span": {"Through": 99},
            "origin": {"Attack": active["card"]},
        }]);
    });
    for viewer in PlayerId::ALL {
        let mut encoding = Encoding::default();
        game.encode(viewer, &mut encoding).unwrap();
        let of = |name| column(&encoding, Table::Effects, name);
        assert_eq!(of("side"), [side(viewer, PlayerId::P0)]);
        assert_eq!(of("user"), of("side"));
        assert_eq!(of("pokemon"), [NO_ROW]);
        let kind = v::trigger(TriggerWhen::EndOfTurn(Whose::Own));
        assert_eq!(of("effect"), [kind]);
    }
}

/// きぜつしたポケモンの行き先を選ぶ判断は、行動ごとに行き先を出す。選ぶカードが同じでも、行動の値は行き先で違う。
#[test]
fn each_action_tells_where_the_knocked_out_pokemon_goes() {
    let game = edited(&testing::cards(), &game_in_progress(), |state| {
        let active = &state["players"][0]["active"];
        let place = json!({"pokemon": active["id"], "lost_by": active["card"]});
        state["stack"]["progress"]["Waiting"] = json!({"KnockOut": {"HandOrLostZone": place}});
    });
    let [hand, lost] = [Purpose::ToHand, Purpose::ToLostZone].map(v::purpose_code);
    let mut encoding = Encoding::default();
    game.encode(PlayerId::P0, &mut encoding).unwrap();
    assert_eq!(column(&encoding, Table::Actions, "purpose"), [hand, lost]);
    let of = |name| column(&encoding, Table::Globals, name);
    assert_eq!(of("decision_purpose"), [hand]);
    assert_eq!(of("decision_purpose_second"), [lost]);
    let keys: Vec<_> = encoding.action_keys().collect();
    assert_ne!(keys[0], keys[1]);

    // 相手には、行動も行き先も出さない。
    game.encode(PlayerId::P1, &mut encoding).unwrap();
    assert!(encoding.values(Table::Actions).is_empty());
    assert_eq!(column(&encoding, Table::Globals, "decision_purpose"), [0]);
}

/// 使い回しても、前の中身が残らない。
#[test]
fn a_reused_encoding_equals_a_new_one() {
    let mut game = game_in_progress();
    let mut reused = Encoding::default();
    let with_effect = game_with_an_effect();
    with_effect.encode(PlayerId::P0, &mut reused).unwrap();
    assert_eq!(reused.values(Table::Effects).len(), Table::Effects.width());
    let mut chooser = RandomChooser::new(5, 0);
    while let Some(player) = game.player() {
        for player in [player, player.opponent()] {
            let mut fresh = Encoding::default();
            game.encode(player, &mut fresh).unwrap();
            game.encode(player, &mut reused).unwrap();
            for table in Table::ALL {
                assert_eq!(reused.values(table), fresh.values(table));
                assert_eq!(fresh.values(table).len() % table.width(), 0);
            }
            let answers = !fresh.values(Table::Actions).is_empty();
            assert_eq!(answers, game.player() == Some(player));
        }
        let action = chooser.choose(game.num_actions()).unwrap();
        game.step(i64::try_from(action).unwrap()).unwrap();
    }
}

/// HP を答える判断には、伝えられた名前と、答える数が出る。どのカードかは出ない。
#[test]
fn an_hp_question_shows_the_told_name_and_the_numbers() {
    let cards = testing::cards();
    let game = game_in_progress();
    let me = game.player().unwrap();
    let name = testing::decks()[0]
        .iter()
        .find_map(|&id| cards.db().named_pokemon(id))
        .unwrap()
        .name;
    let decision: PendingDecision = serde_json::from_value(json!({
        "player": me,
        "kind": {"EffectChoice": {"source": 0, "prompt": {"Hp": {"name": name}}}},
        "choices": [Choice::Number(60), Choice::Number(310), Choice::OtherNumber],
        "picks": Picks::ONE,
    }))
    .unwrap();
    let mut encoding = Encoding::default();
    let observation = game.observe(me).unwrap();
    encoding.fill(cards.db(), &observation, Some(&decision));
    let told = card_number(cards.db(), name.0);
    let of = |table, name| column(&encoding, table, name);
    assert_eq!(of(Table::Globals, "decision_name"), [told]);
    assert_eq!(of(Table::Actions, "number"), [60, 310, -1]);
    assert_eq!(of(Table::Actions, "source_card"), [0; 3]);
    let keys: BTreeSet<i64> = encoding.action_keys().collect();
    assert_eq!(keys.len(), 3);
}

/// 行動の値は、同じカードでも、付いているポケモンか、持ち主が違えば違う。
#[test]
fn action_keys_tell_holders_and_sides_apart() {
    let cards = testing::cards();
    let game = game_in_progress();
    let me = game.player().unwrap();
    let mut attached = [[0; 2]; 2];
    let game = edited(&cards, &game, |state| {
        for (side, attached) in attached.iter_mut().enumerate() {
            let hand = state["players"][side]["hand"].as_array_mut().unwrap();
            for card in &mut *attached {
                *card = hand.pop().unwrap().as_u64().unwrap();
            }
            for &card in &*attached {
                let card = &mut state["cards"][usize::try_from(card).unwrap()];
                card["id"] = json!(101);
                card["known"] = json!([true, true]);
            }
            let energies = &mut state["players"][side]["active"]["energies"];
            let energies = energies.as_array_mut().unwrap();
            energies.extend(attached.iter().map(|card| json!(card)));
        }
    });
    let observation = game.observe(me).unwrap();
    let attached = attached.as_flattened();
    let choices = attached
        .iter()
        .map(|&card| Choice::Card(CardIdx(u16::try_from(card).unwrap())));
    let choices: Vec<Choice> = choices.collect();
    let decision: PendingDecision = serde_json::from_value(json!({
        "player": me,
        "kind": {"EffectChoice": {"source": attached[0], "prompt": "Cards"}},
        "choices": choices,
        "picks": Picks::ONE,
    }))
    .unwrap();
    let mut encoding = Encoding::default();
    encoding.fill(cards.db(), &observation, Some(&decision));
    let keys = |encoding: &Encoding| encoding.action_keys().collect::<Vec<_>>();
    let [a, b, c, d] = keys(&encoding)[..] else {
        panic!("行動は 4 つ")
    };
    // 同じポケモンに付いた 2 枚は、区別が要らない。
    assert_eq!((a, c), (b, d));
    assert_ne!(a, c);

    // 付いているポケモンの場所だけを変える。
    let slot = EntityRow::COLUMNS.iter().position(|c| c.name == "slot");
    let row = usize::try_from(
        encoding
            .place(CardIdx(u16::try_from(attached[0]).unwrap()))
            .row,
    );
    let holder = EntityRow::read(&encoding.entities.as_chunks().0[row.unwrap()]).holder;
    let at = usize::try_from(holder).unwrap() * EntityRow::COLUMNS.len() + slot.unwrap();
    encoding.entities[at] += 1;
    assert_ne!(keys(&encoding)[0], a);
    assert_eq!(keys(&encoding)[2], c);
}
