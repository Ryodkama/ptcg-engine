//! 特性とトレーナーズの、句の型とつなぎの規則のテスト（#158）。

use std::sync::LazyLock;

use ptcg_cards::parts::{TrainerText, generated_abilities, generated_trainers};
use ptcg_cards::{name_group, skill_name_id};
use ptcg_engine::{
    Ability, AbilityLimit, Activated, AttackerKind, CardTag, ConditionImmunity, CounterChange,
    CounterCondition, Declared, DeclaredWhen, EnergyFilter, FieldFilter, HandCondition, Hp,
    KnockOutCondition, Passive, PassiveCondition, Position, PrizeSource, SwitchReceiver, TagFilter,
    Trigger, TriggerPokemon, TriggerWhen, UseCost, UseEffect,
};

use super::phrases::{
    attach_chosen, cards, collect, energy, exactly, flip, move_to, mul, special_energy, units,
    up_to, zone,
};
use super::*;
use crate::phrase::passive::{PASSIVES, TOOL_PASSIVES, WHILES};
use crate::phrase::usage::{self, AGAINST_ATTACKER, NAMED, ON_HOLDER};
use crate::phrase::{ability, fossils, lost_zone};
use crate::usage::{ABILITY_FRAMES, ENDINGS, STADIUM_COSTS, TRAINER_FRAMES, UsageAssembly};

/// 組み立てる特性の名前。
const NAME: &str = "テスト";

const FROM_OPPONENT: DamageCondition = DamageCondition::OpponentsPokemon;

/// 特性を持つポケモンのワザの名前。「」の名前のワザを引けるよう、[`text_of`] の名前にする。
static ATTACK_NAMES: LazyLock<Vec<String>> =
    LazyLock::new(|| NAMED_CARDS.map(|(name, _)| name.to_owned()).to_vec());

fn context() -> CardContext<'static> {
    CardContext {
        card_of: &card_of,
        attacks: &ATTACK_NAMES,
    }
}

pub(super) fn try_ability(text: &str) -> Result<UsageAssembly<Ability>, Rejection> {
    assembler().ability(text, NAME, context())
}

pub(super) fn ability(text: &str) -> Ability {
    let assembly = try_ability(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    assembly.definition
}

fn try_trainer(kind: TrainerKind, text: &str) -> Result<UsageAssembly<TrainerText>, Rejection> {
    assembler().trainer(text, kind, context())
}

pub(super) fn trainer(kind: TrainerKind, text: &str) -> TrainerText {
    let assembly = try_trainer(kind, text).unwrap_or_else(|e| panic!("{text}: {e}"));
    assembly.definition
}

fn activated(limit: AbilityLimit, usage: UseEffect) -> Ability {
    Ability {
        activated: Some(Activated { limit, usage }),
        ..Ability::default()
    }
}

fn once(effect: Effect) -> Ability {
    activated(AbilityLimit::OncePerTurn, UseEffect::new(effect))
}

/// 「自分の番に1回使える。」のあとに文を続けた特性の効果。
fn assert_ability_effects(cases: impl IntoIterator<Item = (&'static str, Effect)>) {
    for (text, expected) in cases {
        assert_eq!(
            ability(&format!("自分の番に1回使える。{text}")),
            once(expected),
            "{text}"
        );
    }
}

/// グッズの効果。
fn assert_item_effects(cases: impl IntoIterator<Item = (&'static str, Effect)>) {
    for (text, expected) in cases {
        let expected = TrainerText::from(expected);
        assert_eq!(trainer(TrainerKind::Item, text), expected, "{text}");
    }
}

fn draw(player: PlayerSpec, count: Expr) -> Effect {
    Effect::Draw { player, count }
}

fn shuffle(player: PlayerSpec) -> Effect {
    Effect::ShuffleDeck { player }
}

fn count(store: u8) -> Expr {
    Expr::Count(Var(store))
}

fn at_least(count: Expr, n: u16) -> Cond {
    Cond::Compare(count, Cmp::Ge, c(n))
}

fn look(count: u16) -> Effect {
    Effect::LookAtDeckTop {
        player: YOU,
        count: c(count),
        store: Var(0),
    }
}

/// 見たカードから選ぶ。
fn from_looked(filter: CardFilter, selection: Selection) -> Effect {
    cards(CardSource::Looked(Var(0)), filter, selection, 1)
}

/// `player` の手札をすべてウラにして切り、山札の下にもどす。
fn hide_hand(player: PlayerSpec, store: u8) -> [Effect; 2] {
    [
        collect(zone(player, CardZone::Hand), CardFilter::Any, store),
        Effect::ShuffleToDeckBottom { cards: Var(store) },
    ]
}

fn field(whose: Whose, position: Position) -> FieldFilter {
    FieldFilter::new(whose, position)
}

fn on_field(filter: FieldFilter, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(filter), effect)
}

fn on_this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn holder(filter: FieldFilter) -> PassiveCondition {
    PassiveCondition::Holder(filter)
}

fn own() -> FieldFilter {
    field(Whose::Own, Position::Any)
}

fn evolved() -> CardFilter {
    CardFilter::AnyOf(Stage::EVOLVED.map(CardFilter::PokemonOfStage).to_vec())
}

fn less_damage(n: i16) -> ContinuousEffect {
    ContinuousEffect::DamageTaken {
        amount: -n,
        when: FROM_OPPONENT,
    }
}

fn assert_passives(text: &str, expected: Vec<Passive>) {
    let expected = Ability {
        passives: expected,
        ..Ability::default()
    };
    assert_eq!(ability(text), expected, "{text}");
}

fn assert_trainer_passives(kind: TrainerKind, text: &str, expected: Vec<Passive>) {
    assert_eq!(
        trainer(kind, text),
        TrainerText::Passives(expected),
        "{text}"
    );
}

fn is_no_phrase<T>(result: Result<T, Rejection>) -> bool {
    matches!(result, Err(Rejection::NoPhrase(_)))
}

// --- 特性のつなぎの規則 ---

#[test]
fn the_first_sentence_decides_how_an_ability_is_used() {
    let draw = || draw(YOU, c(1));
    let once_with = |cost| activated(AbilityLimit::OncePerTurn, UseEffect::new(draw()).cost(cost));
    let water = |count| UseCost::DiscardFromHand {
        filter: CardFilter::BasicEnergyOf(EnergyType::Water),
        count,
    };
    let active = || Cond::IsActive(Target::This);
    for (frame, expected) in [
        ("自分の番に1回使える。", once(draw())),
        (
            "自分の番に何回でも使える。",
            activated(AbilityLimit::Unlimited, UseEffect::new(draw())),
        ),
        (
            "最初の自分の番にだけ1回使える。",
            activated(
                AbilityLimit::OncePerTurn,
                UseEffect::new(draw()).when(Cond::FirstTurnOf(YOU)),
            ),
        ),
        (
            "自分の番に、自分の手札を2枚トラッシュするなら、1回使える。",
            once_with(UseCost::discard_from_hand(2)),
        ),
        (
            "自分の番に、自分の手札から「基本水エネルギー」を1枚トラッシュするなら、1回使える。",
            once_with(water(1)),
        ),
        (
            "このポケモンがバトル場にいて、自分の番に、自分の手札から「基本水エネルギー」を1枚トラッシュするなら、1回使える。",
            activated(
                AbilityLimit::OncePerTurn,
                UseEffect::new(draw()).when(active()).cost(water(1)),
            ),
        ),
        (
            "このポケモンがバトル場にいるなら、自分の番に1回使える。",
            activated(
                AbilityLimit::OncePerTurn,
                UseEffect::new(draw()).when(active()),
            ),
        ),
        (
            "このポケモンがベンチにいるなら、自分の番に何回でも使える。",
            activated(
                AbilityLimit::Unlimited,
                UseEffect::new(draw()).when(Cond::Not(Box::new(active()))),
            ),
        ),
    ] {
        let text = format!("{frame}自分の山札を1枚引く。");
        assert_eq!(ability(&text), expected, "{frame}");
    }
}

/// 宣言して使う特性（上級ガイド p.53〜54）。
#[test]
fn abilities_used_when_played_from_hand_are_declared() {
    let terastal = Cond::has_pokemon(
        PokemonGroup::Field(YOU),
        PokemonFilter::WithTag(CardTag::Terastal),
    );
    let made = |when, condition: Option<Cond>| {
        let declared = ptcg_engine::Declared::new(when, draw(YOU, c(1)));
        Ability {
            declared: Some(match condition {
                Some(condition) => declared.when(condition),
                None => declared,
            }),
            ..Ability::default()
        }
    };
    for (frame, expected) in [
        (
            "自分の番に、このカードを手札から出して進化させたとき、1回使える。",
            made(DeclaredWhen::Evolved, None),
        ),
        (
            "自分の番に、このカードを手札からベンチに出したとき、1回使える。",
            made(DeclaredWhen::PlayedToBench, None),
        ),
        (
            "自分の番に、このカードを手札から出して進化させたとき、自分の場に「テラスタル」のポケモンがいるなら、1回使える。",
            made(DeclaredWhen::Evolved, Some(terastal.clone())),
        ),
        (
            "自分の番に、このカードを手札からベンチに出したとき、自分の場に「テラスタル」のポケモンがいるなら、1回使える。",
            made(DeclaredWhen::PlayedToBench, Some(terastal)),
        ),
        (
            "自分の番に、このポケモンがベンチにいるなら、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。",
            made(
                DeclaredWhen::EnergyAttached,
                Some(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ),
        ),
    ] {
        let text = format!("{frame}自分の山札を1枚引く。");
        assert_eq!(ability(&text), expected, "{frame}");
    }
}

/// 同じ名前の特性は番に 1 回だけ（上級ガイド p.57〜58）。「」がほかの特性の名前なら、意味が違う。
#[test]
fn a_named_limit_must_name_the_ability_itself() {
    let by_name = activated(
        AbilityLimit::OncePerTurnByName,
        UseEffect::new(draw(YOU, c(1))),
    );
    for suffix in [
        "この番、すでに別の「テスト」を使っていたなら、この特性は使えない。",
        "この特性は別の「テスト」を使った番は使えない。",
    ] {
        let text = format!("自分の番に1回使える。自分の山札を1枚引く。{suffix}");
        assert_eq!(ability(&text), by_name, "{suffix}");
        let other = text.replace("テスト", "べつのなまえ");
        assert!(is_rule(&try_ability(&other).unwrap_err()), "{suffix}");
        // 宣言する特性は、番に 1 回だけの代わりに、使ったかを条件で見る
        let declared = text.replace(
            "自分の番に1回使える。",
            "自分の番に、このカードを手札からベンチに出したとき、1回使える。",
        );
        let declared = ability(&declared).declared.unwrap();
        assert_eq!(declared.when, DeclaredWhen::PlayedToBench);
        assert!(matches!(declared.condition, Cond::Not(_)), "{suffix}");
    }
}

#[test]
fn usage_conditions() {
    let named = |card| Cond::has_pokemon(PokemonGroup::Field(YOU), PokemonFilter::SameName(card));
    for (head, expected) in [
        (
            "このポケモンにエネルギーがついている",
            at_least(Expr::Energies(Target::This), 1),
        ),
        (
            "自分の場のポケモンにエネルギーが1枚もついていない",
            Cond::Not(Box::new(at_least(Expr::Energies(Target::Field(YOU)), 1))),
        ),
        (
            "前の相手の番に、自分のポケモンがきぜつしていた",
            Cond::KnockedOutLastTurn(YOU),
        ),
        (
            "自分のサイドの残り枚数が6枚",
            Cond::Compare(Expr::PrizesRemaining(YOU), Cmp::Eq, c(6)),
        ),
        (
            "自分の手札が1枚もない",
            Cond::Not(Box::new(at_least(
                Expr::CardsIn {
                    player: YOU,
                    zone: CardZone::Hand,
                },
                1,
            ))),
        ),
        ("自分の場に「カラミンゴ」がいる", named(FLAMIGO)),
        (
            "自分の場に「カラミンゴ」「ルナトーン」がいる",
            Cond::And(vec![named(FLAMIGO), named(LUNATONE)]),
        ),
    ] {
        let text = format!("{head}なら、自分の番に1回使える。自分の山札を1枚引く。");
        let usage = UseEffect::new(draw(YOU, c(1))).when(expected);
        assert_eq!(
            ability(&text),
            activated(AbilityLimit::OncePerTurn, usage),
            "{head}"
        );
    }
}

#[test]
fn triggered_abilities() {
    let knocked_out = TriggerWhen::KnockedOut {
        pokemon: TriggerPokemon::This,
        when: KnockOutCondition::AttackDamage(FROM_OPPONENT),
    };
    let on_attacker = |count| Effect::PlaceDamageCounters {
        target: Target::AttackUser,
        count: c(count),
    };
    let on_active = Effect::PlaceDamageCounters {
        target: Target::Active(OPP),
        count: c(1),
    };
    for (text, when, effect) in [
        (
            "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを3個のせる。",
            TriggerWhen::DamagedInActiveByOpponent,
            on_attacker(3),
        ),
        (
            "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンをどくにする。",
            TriggerWhen::DamagedInActiveByOpponent,
            Effect::apply_condition(Target::AttackUser, SpecialCondition::Poisoned),
        ),
        (
            "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンについているエネルギーを1個選び、トラッシュする。",
            TriggerWhen::DamagedInActiveByOpponent,
            Effect::discard_energy(Target::AttackUser, units(1), Var(0)),
        ),
        (
            "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
            knocked_out,
            Effect::search_deck(CardFilter::Any, exactly(1), Destination::Hand, Var(0)),
        ),
        (
            "このポケモンがいるかぎり、ポケモンチェックのたび、相手のバトルポケモンにダメカンを1個のせる。",
            TriggerWhen::Checkup,
            on_active.clone(),
        ),
        (
            "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、相手のバトルポケモンにダメカンを1個のせる。",
            TriggerWhen::Checkup,
            Effect::when(Cond::IsActive(Target::This), on_active),
        ),
    ] {
        let expected = Ability {
            triggers: vec![Trigger { when, effect }],
            ..Ability::default()
        };
        assert_eq!(ability(text), expected, "{text}");
    }
    // 「ワザを使ったポケモン」は、ワザのダメージを受けたときの効果でだけ決まる
    assert!(is_no_phrase(try_ability(
        "自分の番に1回使える。ワザを使ったポケモンにダメカンを3個のせる。"
    )));
}

// --- 継続効果 ---

#[test]
fn passives_on_this_pokemon() {
    use ContinuousEffect as E;
    let only = |condition| E::NoCondition(ConditionImmunity::Only(condition));
    for (text, effects) in [
        (
            "このポケモンが受けるワザのダメージは「-30」される。",
            vec![E::DamageTaken {
                amount: -30,
                when: DamageCondition::Always,
            }],
        ),
        (
            "このポケモンが使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。",
            vec![E::IgnoresOpponentsActiveEffects],
        ),
        (
            "このポケモンの最大HPは「＋100」される。",
            vec![E::MaxHp(100)],
        ),
        (
            "このポケモンは最大HPが「＋250」される。",
            vec![E::MaxHp(250)],
        ),
        (
            "このポケモンの最大HPは「＋100」され、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+50」される。",
            vec![E::MaxHp(100), E::DamageToOpponentsActive(50)],
        ),
        (
            "このポケモンのにげるためのエネルギーは、すべてなくなる。",
            vec![E::NoRetreatCost],
        ),
        (
            "このポケモンはにげるためのエネルギーが、すべてなくなる。",
            vec![E::NoRetreatCost],
        ),
        (
            "このポケモンは特殊状態にならない。",
            vec![E::NoCondition(ConditionImmunity::All)],
        ),
        (
            "このポケモンはマヒにならない。",
            vec![only(SpecialCondition::Paralyzed)],
        ),
        (
            "このポケモンは、相手の「ポケモンex」からワザのダメージを受けない。",
            vec![E::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                CardTag::Ex,
            ))],
        ),
        (
            "このポケモンは、相手の「メガシンカex」からワザのダメージを受けない。",
            vec![E::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                CardTag::MegaEx,
            ))],
        ),
        (
            "このポケモンは、相手の特性を持つポケモンからワザのダメージを受けない。",
            vec![E::NoAttackDamageFromOpponents(AttackerKind::WithAbility)],
        ),
        (
            "このポケモンは、相手の炎ポケモンからワザのダメージを受けず、やけどにならない。",
            vec![
                E::NoAttackDamageFromOpponents(AttackerKind::OfType(EnergyType::Fire)),
                only(SpecialCondition::Burned),
            ],
        ),
        (
            "このポケモンは、相手のポケモンが使うワザの効果を受けない。",
            vec![E::NoAttackEffects(FROM_OPPONENT)],
        ),
        (
            "このポケモンは、相手が手札からグッズを出して使ったとき、その効果を受けない。",
            vec![E::NoTrainerEffects(TrainerKind::Item)],
        ),
        (
            "このポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。",
            vec![
                E::NoTrainerEffects(TrainerKind::Item),
                E::NoTrainerEffects(TrainerKind::Supporter),
            ],
        ),
        (
            "このポケモンは、場にいるかぎり草と炎の2つのタイプになる。",
            vec![E::AddType(EnergyType::Grass), E::AddType(EnergyType::Fire)],
        ),
        (
            "このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、きぜつせず、残りHPが「10」の状態で場に残る。",
            vec![E::SurviveAttack {
                full_hp: true,
                when: DamageCondition::Always,
            }],
        ),
    ] {
        assert_passives(text, effects.into_iter().map(on_this).collect());
    }
}

#[test]
fn passives_on_this_pokemon_while_benched() {
    let benched = |effect| on_this(effect).only_while(holder(field(Whose::Own, Position::Bench)));
    assert_passives(
        "このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。",
        vec![benched(ContinuousEffect::NoAttackDamage(
            DamageCondition::Always,
        ))],
    );
    assert_passives(
        "このポケモンは、ベンチにいるかぎり、相手のポケモンからワザのダメージや効果を受けない。",
        vec![
            benched(ContinuousEffect::NoAttackDamage(FROM_OPPONENT)),
            benched(ContinuousEffect::NoAttackEffects(FROM_OPPONENT)),
        ],
    );
}

/// 「〜かぎり、」「〜なら、」が、働く条件になる。
#[test]
fn passives_work_only_while_their_condition_holds() {
    let of_type = |energy_type, count| EnergyFilter::AtLeast { energy_type, count };
    let energy = |energy| holder(own().with_energy(energy));
    for (head, condition) in [
        ("このポケモンがいるかぎり、", PassiveCondition::Always),
        (
            "このポケモンがバトル場にいるかぎり、",
            holder(field(Whose::Own, Position::Active)),
        ),
        (
            "このポケモンがベンチにいるかぎり、",
            holder(field(Whose::Own, Position::Bench)),
        ),
        (
            "このポケモンにエネルギーがついているなら、",
            energy(EnergyFilter::Attached),
        ),
        (
            "このポケモンにエネルギーがついていないなら、",
            energy(EnergyFilter::NotAttached),
        ),
        (
            "このポケモンに悪エネルギーがついているなら、",
            energy(of_type(EnergyType::Darkness, 1)),
        ),
        (
            "このポケモンに鋼エネルギーが3個以上ついているなら、",
            energy(of_type(EnergyType::Metal, 3)),
        ),
        (
            "このポケモンに「ポケモンのどうぐ」がついているなら、",
            PassiveCondition::AnyToolAttached,
        ),
        (
            "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、",
            PassiveCondition::MorePrizesRemaining,
        ),
    ] {
        assert_passives(
            &format!("{head}このポケモンの最大HPは「＋100」される。"),
            vec![on_this(ContinuousEffect::MaxHp(100)).only_while(condition)],
        );
    }
    // 働く条件が 2 つになる文は組み立てない
    let twice = "このポケモンにエネルギーがついているなら、このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。";
    assert!(is_rule(&try_ability(twice).unwrap_err()));
    assert!(is_no_phrase(try_ability(
        "このポケモンがこんらんなら、このポケモンの最大HPは「＋100」される。"
    )));
}

#[test]
fn passives_on_the_field() {
    use ContinuousEffect as E;
    let bench = || field(Whose::Own, Position::Bench);
    let theirs = |position| field(Whose::Opponent, position);
    let no_rule = TagFilter::Without(CardTag::RuleBox);
    let metal = EnergyFilter::AtLeast {
        energy_type: EnergyType::Metal,
        count: 1,
    };
    let more = |condition, n| E::ConditionCounters {
        condition,
        change: CounterChange::More(n),
    };
    for (text, passives) in [
        (
            "自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-10」される。",
            vec![on_field(own(), less_damage(10))],
        ),
        (
            "自分のたねポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。",
            vec![on_field(
                own().of_stage(Stage::Basic),
                E::DamageToOpponentsActive(30),
            )],
        ),
        (
            "相手のバトルポケモンが使うワザのダメージは「-20」される。",
            vec![on_field(
                theirs(Position::Active),
                E::DamageDealt {
                    amount: -20,
                    when: DamageCondition::Always,
                },
            )],
        ),
        (
            "鋼エネルギーがついている自分のポケモン全員のにげるためのエネルギーは、すべてなくなる。",
            vec![on_field(own().with_energy(metal), E::NoRetreatCost)],
        ),
        (
            "自分のたねポケモン全員は、にげるためのエネルギーが、すべてなくなる。",
            vec![on_field(own().of_stage(Stage::Basic), E::NoRetreatCost)],
        ),
        (
            "相手のバトルポケモンのにげるためのエネルギーは、1個ぶん多くなる。",
            vec![on_field(theirs(Position::Active), E::RetreatCost(1))],
        ),
        (
            "相手のバトルポケモンは、にげるためのエネルギーが1個ぶん多くなる。",
            vec![on_field(theirs(Position::Active), E::RetreatCost(1))],
        ),
        (
            "自分のバトルポケモンのにげるためのエネルギーは、2個ぶん少なくなる。",
            vec![on_field(
                field(Whose::Own, Position::Active),
                E::RetreatCost(-2),
            )],
        ),
        (
            "相手のバトルポケモンは、ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。",
            vec![on_field(theirs(Position::Active), E::AttackCost(1))],
        ),
        (
            "自分のベンチポケモン（「ルールを持つポケモン」をのぞく）全員は、相手のワザのダメージを受けない。",
            vec![on_field(
                bench().tagged(no_rule),
                E::NoAttackDamage(FROM_OPPONENT),
            )],
        ),
        (
            "自分のベンチポケモン全員は、相手のポケモンからワザのダメージや効果を受けない。",
            vec![
                on_field(bench(), E::NoAttackDamage(FROM_OPPONENT)),
                on_field(bench(), E::NoAttackEffects(FROM_OPPONENT)),
            ],
        ),
        (
            "エネルギーがついている自分のポケモン全員は、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）",
            vec![on_field(
                own().with_energy(EnergyFilter::Attached),
                E::NoAttackEffects(FROM_OPPONENT),
            )],
        ),
        (
            "自分のポケモン全員の弱点は、すべてなくなる。",
            vec![on_field(own(), E::NoWeakness)],
        ),
        (
            "自分の場のポケモン全員の最大HPは、それぞれ「＋40」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。",
            vec![on_field(own(), E::MaxHp(40)).once()],
        ),
        (
            "自分の場のポケモン全員の最大HPは、それぞれ「＋40」される。この特性の効果は重ならない。",
            vec![on_field(own(), E::MaxHp(40)).once()],
        ),
        (
            "相手のどくのポケモンは、どくでのせるダメカンの数が5個多くなる。",
            vec![on_field(
                theirs(Position::Any),
                more(CounterCondition::Poisoned, 5),
            )],
        ),
        (
            "相手のやけどのポケモンは、やけどでのせるダメカンの数が3個多くなる。",
            vec![on_field(
                theirs(Position::Any),
                more(CounterCondition::Burned, 3),
            )],
        ),
        (
            "相手は手札からグッズを出して使えない。",
            vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                E::CannotPlay(TrainerKind::Item),
            )],
        ),
        (
            "相手は手札から「ACE SPEC」のカードを出して使えない。",
            vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                E::CannotPlayWithTag(CardTag::AceSpec),
            )],
        ),
    ] {
        assert_passives(&format!("このポケモンがいるかぎり、{text}"), passives);
    }
    // 注記は、ワザの効果を受けない効果にだけ付く
    assert!(is_no_phrase(try_ability(
        "このポケモンはマヒにならない。（すでに受けている効果は、なくならない。）"
    )));
}

#[test]
fn stadiums_affect_both_players() {
    use ContinuousEffect as E;
    let both = || field(Whose::Both, Position::Any);
    for (text, filter, effect) in [
        (
            "おたがいのたねポケモン全員のにげるためのエネルギーは、それぞれ1個ぶん少なくなる。",
            both().of_stage(Stage::Basic),
            E::RetreatCost(-1),
        ),
        (
            "おたがいの場のたねポケモンがワザを使うためのエネルギーは、それぞれ無色エネルギー1個ぶん多くなる。",
            both().of_stage(Stage::Basic),
            E::AttackCost(1),
        ),
        (
            "おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。",
            both().of_stage(Stage::Stage2),
            E::MaxHp(-30),
        ),
        (
            "おたがいの場の「ルールを持つポケモン」の特性は、すべてなくなる。",
            both().tagged(TagFilter::With(CardTag::RuleBox)),
            E::NegateAbilities,
        ),
        (
            "おたがいのポケモン全員についている「ポケモンのどうぐ」の効果は、すべてなくなる。",
            both(),
            E::NegateTools,
        ),
        (
            "おたがいの鋼ポケモンが、相手のポケモンから受けるワザのダメージは「-30」される。",
            both().of_type(EnergyType::Metal),
            less_damage(30),
        ),
    ] {
        assert_trainer_passives(TrainerKind::Stadium, text, vec![on_field(filter, effect)]);
    }
    // 出した人だけに働く読み方は、スタジアムには無い
    let own = "自分のポケモン全員のにげるためのエネルギーは、すべてなくなる。";
    assert!(is_rule(
        &try_trainer(TrainerKind::Stadium, own).unwrap_err()
    ));
}

/// 「おたがいのプレイヤーは、自分の番ごとに1回、〜してよい」。言い切りの形にして句の型で読む。
#[test]
fn stadium_effects_are_used_once_per_turn() {
    let usage = |effect| TrainerText::StadiumUse(Box::new(UseEffect::new(effect)));
    let with_cost =
        |effect, cost| TrainerText::StadiumUse(Box::new(UseEffect::new(effect).cost(cost)));
    let deck_to = |filter, to| Effect::search_deck(filter, exactly(1), to, Var(0));
    for (text, expected) in [
        (
            "自分の山札からたねポケモンを1枚選び、ベンチに出してよい。そして山札を切る。",
            usage(deck_to(CardFilter::BasicPokemon, Destination::Bench)),
        ),
        (
            "自分の山札からグッズを1枚選び、手札に加えてよい。そして山札を切る。",
            usage(deck_to(
                CardFilter::Trainer(TrainerKind::Item),
                Destination::Hand,
            )),
        ),
        (
            "自分の手札を2枚トラッシュするなら、自分の山札を1枚引いてよい。",
            with_cost(draw(YOU, c(1)), UseCost::discard_from_hand(2)),
        ),
        (
            "自分の手札から「基本超エネルギー」を1枚トラッシュするなら、自分のポケモン全員のHPを、それぞれ「30」回復してよい。",
            with_cost(
                Effect::Heal {
                    target: Target::Field(YOU),
                    amount: c(30),
                },
                UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                    count: 1,
                },
            ),
        ),
        (
            "自分のバトルポケモンをベンチポケモンと入れ替えてよい。",
            usage(Effect::switch_own_active(Var(0))),
        ),
    ] {
        let text = format!("おたがいのプレイヤーは、自分の番ごとに1回、{text}");
        assert_eq!(trainer(TrainerKind::Stadium, &text), expected, "{text}");
    }
    let ending = "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を1枚引いてよい。この効果を使ったなら、自分の番は終わる。";
    assert!(is_no_phrase(try_trainer(TrainerKind::Stadium, ending)));
}

#[test]
fn tools_affect_the_pokemon_holding_them() {
    use ContinuousEffect as E;
    let no_rule = || holder(own().tagged(TagFilter::Without(CardTag::RuleBox)));
    let basic = || holder(own().of_stage(Stage::Basic));
    let always = PassiveCondition::Always;
    for (text, condition, effects) in [
        (
            "このカードをつけているポケモンは、にげるためのエネルギーが2個ぶん少なくなる。",
            always,
            vec![E::RetreatCost(-2)],
        ),
        (
            "このカードをつけている2進化ポケモンのにげるためのエネルギーは、すべてなくなる。",
            holder(own().of_stage(Stage::Stage2)),
            vec![E::NoRetreatCost],
        ),
        (
            "このカードをつけているたねポケモンの最大HPは「＋50」される。",
            basic(),
            vec![E::MaxHp(50)],
        ),
        (
            "このカードをつけている闘ポケモンが、相手のポケモンから受けるワザのダメージは「-30」される。",
            holder(own().of_type(EnergyType::Fighting)),
            vec![less_damage(30)],
        ),
        (
            "このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+10」される。",
            always,
            vec![E::DamageToOpponentsActive(10)],
        ),
        (
            "このカードをつけているポケモン（「ルールを持つポケモン」をのぞく）が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+30」される。",
            no_rule(),
            vec![E::DamageToOpponentsActiveWithTag {
                amount: 30,
                tag: CardTag::Ex,
            }],
        ),
        (
            "このカードをつけているたねポケモンの弱点は、すべてなくなる。",
            basic(),
            vec![E::NoWeakness],
        ),
        (
            "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、このカードをつけているポケモンがワザを使うためのエネルギーは、無色エネルギー1個ぶん少なくなる。",
            PassiveCondition::MorePrizesRemaining,
            vec![E::AttackCost(-1)],
        ),
        (
            "このカードをつけているポケモン（「ルールを持つポケモン」をのぞく）の最大HPは「＋100」され、そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚多くなる。",
            no_rule(),
            vec![
                E::MaxHp(100),
                E::PrizesTaken {
                    amount: 1,
                    when: KnockOutCondition::AttackDamage(FROM_OPPONENT),
                },
            ],
        ),
    ] {
        let passives = effects
            .into_iter()
            .map(|e| on_this(e).only_while(condition));
        assert_trainer_passives(TrainerKind::Tool, text, passives.collect());
    }
}

#[test]
fn triggered_tools() {
    let knocked_out = TriggerWhen::KnockedOut {
        pokemon: TriggerPokemon::This,
        when: KnockOutCondition::AttackDamage(FROM_OPPONENT),
    };
    let heal = Effect::Heal {
        target: Target::This,
        amount: c(20),
    };
    for (text, when, effect) in [
        (
            "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を2枚引く。",
            TriggerWhen::DamagedInActiveByOpponent,
            draw(YOU, c(2)),
        ),
        (
            "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札を1枚引く。",
            knocked_out,
            draw(YOU, c(1)),
        ),
        (
            "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、そのポケモンのHPを「20」回復する。",
            TriggerWhen::EndOfTurn(Whose::Own),
            Effect::when(Cond::IsActive(Target::This), heal),
        ),
    ] {
        let expected = TrainerText::Triggers(vec![Trigger { when, effect }]);
        assert_eq!(trainer(TrainerKind::Tool, text), expected, "{text}");
    }
}

// --- グッズとサポート ---

/// 使うためにトラッシュしたカードは選べない（公式 Q&A のダウジングマシン）。除けない読み方では登録しない。
#[test]
fn cards_discarded_as_the_cost_are_not_left_to_choose() {
    const RECOVER: &str = "自分のトラッシュからグッズを1枚選び、相手に見せて、手札に加える。";
    let read = |cost: &str| try_trainer(TrainerKind::Item, &format!("{cost}{RECOVER}"));
    assert!(read("").is_ok());
    for cost in [
        "このカードは、自分の手札を1枚トラッシュしなければ使えない。",
        "このカードは、自分の手札からグッズを1枚トラッシュしなければ使えない。",
    ] {
        let rejection = read(cost).unwrap_err();
        assert!(matches!(rejection, Rejection::Rule { .. }), "{rejection}");
    }
}

#[test]
fn trainer_conditions_and_costs() {
    let more_prizes = Cond::Compare(
        Expr::PrizesRemaining(YOU),
        Cmp::Gt,
        Expr::PrizesRemaining(OPP),
    );
    let hand = Expr::CardsIn {
        player: YOU,
        zone: CardZone::Hand,
    };
    let when = |cond| UseEffect::new(draw(YOU, c(1))).when(cond);
    let poisoned = Some(SpecialCondition::Poisoned);
    for (frame, expected) in [
        (
            "このカードは、自分の手札を2枚トラッシュしなければ使えない。",
            UseEffect::new(draw(YOU, c(1))).cost(UseCost::discard_from_hand(2)),
        ),
        (
            "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。",
            when(Cond::KnockedOutLastTurn(YOU)),
        ),
        (
            "このカードは、最初の自分の番にしか使えない。",
            when(Cond::FirstTurnOf(YOU)),
        ),
        (
            "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。",
            when(Cond::Compare(hand, Cmp::Eq, c(0))),
        ),
        (
            "このカードは、先攻プレイヤーの最初の番でも使える。",
            UseEffect::new(draw(YOU, c(1))).usable_on_first_turn(),
        ),
        (
            "このカードは、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いときにしか使えない。",
            when(more_prizes),
        ),
        (
            "このカードは、相手のサイドの残り枚数が3枚以下のときにしか使えない。",
            when(Cond::Compare(Expr::PrizesRemaining(OPP), Cmp::Le, c(3))),
        ),
        (
            "このカードは、相手のバトルポケモンがどくのときにしか使えない。",
            when(Cond::InCondition(Target::Active(OPP), poisoned)),
        ),
    ] {
        let text = format!("{frame}自分の山札を1枚引く。");
        let expected = TrainerText::from(expected);
        assert_eq!(trainer(TrainerKind::Supporter, &text), expected, "{frame}");
    }
    // 先攻の最初の番に使えないのは、サポートだけ（上級ガイド p.10）
    let first = "このカードは、先攻プレイヤーの最初の番でも使える。自分の山札を1枚引く。";
    assert!(is_rule(&try_trainer(TrainerKind::Item, first).unwrap_err()));
    assert!(is_no_phrase(try_trainer(
        TrainerKind::Item,
        "このカードは、雨のときにしか使えない。自分の山札を1枚引く。"
    )));
}

/// ワザだけの句と、「このポケモン」は、トレーナーズには使えない。
#[test]
fn attack_only_phrases_are_rejected_in_usage_texts() {
    for text in [
        "このワザは失敗。",
        "相手のポケモン1匹に、30ダメージ。",
        "30ダメージ追加。",
    ] {
        assert!(
            is_rule(&try_trainer(TrainerKind::Item, text).unwrap_err()),
            "{text}"
        );
        let ability = format!("自分の番に1回使える。{text}");
        assert!(is_rule(&try_ability(&ability).unwrap_err()), "{text}");
    }
    let this = "このポケモンをベンチポケモンと入れ替える。";
    assert!(is_rule(&try_trainer(TrainerKind::Item, this).unwrap_err()));
}

// --- 効果の句の型 ---

#[test]
fn looking_at_the_deck() {
    let supporter = || CardFilter::Trainer(TrainerKind::Supporter);
    let water = || CardFilter::BasicEnergyOf(EnergyType::Water);
    let take = |end, filter, selection| {
        let count = c(7);
        let hand = Destination::Hand;
        Effect::look_and_take_revealed(end, count, filter, selection, hand, Var(0), Var(1))
    };
    let top = ptcg_engine::DeckEnd::Top;
    let grass = CardFilter::AnyOf(vec![
        CardFilter::PokemonOfType(EnergyType::Grass),
        CardFilter::BasicEnergyOf(EnergyType::Grass),
    ]);
    let everything_left = || collect(CardSource::Looked(Var(0)), CardFilter::Any, 2);
    let attached = |to, among, selection| {
        Effect::seq([
            look(5),
            from_looked(water(), selection),
            Effect::attach_freely_among(Var(1), to, among, Var(2), Var(3)),
            shuffle(YOU),
        ])
    };
    let own_field = PokemonGroup::Field(YOU);
    let bench = PokemonGroup::Bench(YOU);
    let lightning = PokemonFilter::OfType(EnergyType::Lightning);
    assert_item_effects([
        (
            "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
            take(top, supporter(), exactly(1)),
        ),
        (
            "自分の山札を上から7枚見て、その中からサポートを好きなだけ選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
            take(top, supporter(), Selection::AnyNumber),
        ),
        (
            "自分の山札を上から7枚見て、その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
            take(top, grass, up_to(2)),
        ),
        (
            "自分の山札を下から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
            take(ptcg_engine::DeckEnd::Bottom, supporter(), exactly(1)),
        ),
        (
            "自分の山札を上から4枚見て、その中からカードを2枚選び、手札に加える。残りのカードはすべてウラにして切り、山札の下にもどす。",
            Effect::seq([
                look(4),
                from_looked(CardFilter::Any, exactly(2)),
                move_to(1, Destination::Hand),
                everything_left(),
                Effect::ShuffleToDeckBottom { cards: Var(2) },
            ]),
        ),
        (
            "自分の山札を上から4枚見て、その中からカードを2枚まで選び、手札に加える。残りのカードはウラにして切り、山札の下にもどす。",
            Effect::seq([
                look(4),
                from_looked(CardFilter::Any, up_to(2)),
                move_to(1, Destination::Hand),
                everything_left(),
                Effect::ShuffleToDeckBottom { cards: Var(2) },
            ]),
        ),
        (
            "自分の山札を上から6枚見て、その中からカードを2枚選び、手札に加える。残りのカードはトラッシュする。",
            Effect::seq([
                look(6),
                from_looked(CardFilter::Any, exactly(2)),
                move_to(1, Destination::Hand),
                Effect::seq([everything_left(), move_to(2, Destination::Discard)]),
            ]),
        ),
        (
            "自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の下にもどす。",
            Effect::seq([
                look(2),
                from_looked(CardFilter::Any, exactly(1)),
                move_to(1, Destination::Hand),
                Effect::put_looked_on_bottom(Var(0), Var(2)),
            ]),
        ),
        (
            "自分の山札を上から5枚見て、その中から「基本水エネルギー」を好きなだけ選び、自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
            attached(own_field, PokemonFilter::Any, Selection::AnyNumber),
        ),
        (
            "自分の山札を上から5枚見て、その中から「基本水エネルギー」を好きなだけ選び、ベンチの雷ポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
            Effect::when(
                Cond::has_pokemon(bench, lightning),
                attached(bench, lightning, Selection::AnyNumber),
            ),
        ),
        (
            "自分の山札を上から5枚見て、その中から「基本水エネルギー」を2枚まで選び、ベンチの雷ポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
            Effect::when(
                Cond::has_pokemon(bench, lightning),
                attached(bench, lightning, up_to(2)),
            ),
        ),
        (
            "自分の山札を上から6枚見て、その中から基本エネルギーを1枚選び、自分のポケモンにつける。残りのカードは山札にもどして切る。",
            Effect::seq([
                look(6),
                from_looked(CardFilter::BasicEnergy, exactly(1)),
                Effect::when(
                    at_least(count(1), 1),
                    Effect::seq([
                        choose(own_field, PokemonFilter::Any, 1, Var(2)),
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::Chosen(Var(2)),
                        },
                    ]),
                ),
                shuffle(YOU),
            ]),
        ),
    ]);
    assert_ability_effects([(
        "自分の山札を上から4枚見て、その中から基本エネルギーを1枚選び、このポケモンにつける。残りのカードは山札にもどして切る。",
        Effect::seq([
            look(4),
            from_looked(CardFilter::BasicEnergy, exactly(1)),
            Effect::AttachEnergy {
                cards: Var(1),
                to: Target::This,
            },
            shuffle(YOU),
        ]),
    )]);
    // 残りの扱いが無いか、読めなければ組み立てない
    for rest in ["", "残りのカードはサイドに置く。"] {
        let text =
            format!("自分の山札を上から5枚見て、その中からカードを3枚選び、手札に加える。{rest}");
        assert!(is_rule(&try_trainer(TrainerKind::Item, &text).unwrap_err()));
    }
}

#[test]
fn searching_the_deck_for_kinds() {
    let hand = Destination::Hand;
    let search = |filter, selection| Effect::search_deck_revealed(filter, selection, hand, Var(0));
    let small = |filter: CardFilter, hp| filter.and(CardFilter::HpAtMost(Hp(hp)));
    let each = |kinds: Vec<CardFilter>| {
        Effect::search_deck_one_of_each_revealed(kinds.into_iter().zip((0..).map(Var)).collect())
    };
    let kind = CardFilter::Trainer;
    let no_rule = CardFilter::PokemonWithTag(CardTag::RuleBox);
    let bench = Destination::Bench;
    let fighting = EnergyType::Fighting;
    assert_item_effects([
        (
            "自分の山札から、HPが「90」以下のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。",
            search(small(CardFilter::Pokemon, 90), exactly(1)),
        ),
        (
            "自分の山札から、HPが「120」以下のたねポケモンを3枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
            search(small(CardFilter::BasicPokemon, 120), up_to(3)),
        ),
        (
            "自分の山札から、HPが「70」以下のたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。",
            Effect::search_deck(small(CardFilter::BasicPokemon, 70), up_to(2), bench, Var(0)),
        ),
        (
            "自分の山札からたねポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。",
            Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::AnyNumber,
                bench,
                Var(0),
            ),
        ),
        (
            "自分の山札から好きなカードを3枚まで選び、トラッシュする。そして山札を切る。",
            Effect::search_deck(CardFilter::Any, up_to(3), Destination::Discard, Var(0)),
        ),
        (
            "自分の山札から「グッズ」と「ポケモンのどうぐ」を1枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。",
            each(vec![kind(TrainerKind::Item), kind(TrainerKind::Tool)]),
        ),
        (
            "自分の山札から進化ポケモンとエネルギーを1枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。",
            each(vec![evolved(), energy()]),
        ),
        (
            "自分の山札から「基本炎エネルギー」と「基本雷エネルギー」を1枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。",
            each(vec![
                CardFilter::BasicEnergyOf(EnergyType::Fire),
                CardFilter::BasicEnergyOf(EnergyType::Lightning),
            ]),
        ),
        (
            "自分の山札から水ポケモンとグッズをそれぞれ1枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。",
            each(vec![
                CardFilter::PokemonOfType(EnergyType::Water),
                kind(TrainerKind::Item),
            ]),
        ),
        (
            "自分の山札からサポートとスタジアムを合計3枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
            search(
                CardFilter::AnyOf(vec![
                    kind(TrainerKind::Supporter),
                    kind(TrainerKind::Stadium),
                ]),
                up_to(3),
            ),
        ),
        // {cards} に足した言い回し
        (
            "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。そして山札を切る。",
            search(CardFilter::Pokemon.except(no_rule), exactly(1)),
        ),
        (
            "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。そして山札を切る。",
            search(CardFilter::PokemonWithTag(CardTag::MegaEx), exactly(1)),
        ),
        (
            "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び、相手に見せて、手札に加える。そして山札を切る。",
            search(
                CardFilter::BasicPokemon
                    .and(CardFilter::PokemonOfType(fighting))
                    .or(CardFilter::BasicEnergyOf(fighting)),
                exactly(1),
            ),
        ),
        (
            "自分の山札から鋼タイプの進化ポケモンを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
            search(
                evolved().and(CardFilter::PokemonOfType(EnergyType::Metal)),
                up_to(2),
            ),
        ),
        // 名前で選ぶ
        (
            "自分の山札から「カラミンゴ」を1枚選び、相手に見せて、手札に加える。そして山札を切る。",
            search(CardFilter::SameName(FLAMIGO), exactly(1)),
        ),
        (
            "自分の山札から「カラミンゴ」を3枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
            search(CardFilter::SameName(FLAMIGO), up_to(3)),
        ),
        (
            "自分のトラッシュから「カラミンゴ」を2枚まで選び、相手に見せて、手札に加える。",
            Effect::take_cards(
                CardZone::Discard,
                CardFilter::SameName(FLAMIGO),
                up_to(2),
                hand,
                Var(0),
            ),
        ),
    ]);
    // カードの名前ではない「」は、名前として読まない
    let group =
        "自分の山札から「ためす種類」を1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    assert!(is_unsupported(
        &try_trainer(TrainerKind::Item, group).unwrap_err()
    ));
}

#[test]
fn returning_cards_from_the_discard() {
    let both = || CardFilter::AnyOf(vec![CardFilter::Pokemon, CardFilter::BasicEnergy]);
    let recycle = |filter, n| {
        Effect::seq([
            cards(zone(YOU, CardZone::Discard), filter, up_to(n), 0),
            move_to(0, Destination::DeckTop),
            // もどさなければ切らない
            Effect::when(at_least(count(0), 1), shuffle(YOU)),
        ])
    };
    assert_item_effects([
        (
            "自分のトラッシュからサポートを2枚まで選び、相手に見せて、山札にもどして切る。",
            recycle(CardFilter::Trainer(TrainerKind::Supporter), 2),
        ),
        (
            "自分のトラッシュからポケモンと基本エネルギーを合計3枚まで選び、相手に見せて、山札にもどして切る。",
            recycle(both(), 3),
        ),
        (
            "自分のトラッシュからポケモンと基本エネルギーを合計5枚まで選び、相手に見せて、手札に加える。",
            Effect::take_cards(
                CardZone::Discard,
                both(),
                up_to(5),
                Destination::Hand,
                Var(0),
            ),
        ),
    ]);
}

#[test]
fn drawing_cards() {
    let hand = || Expr::CardsIn {
        player: YOU,
        zone: CardZone::Hand,
    };
    let short = |n| Expr::Sub(b(c(n)), b(hand()));
    let few = Cond::Compare(Expr::PrizesRemaining(OPP), Cmp::Le, c(3));
    let shuffle_hand = |player| Effect::ShuffleHandIntoDeck { player };
    let both_hands = || Effect::seq([shuffle_hand(YOU), shuffle_hand(OPP)]);
    let instead = |cond, then, otherwise| Effect::If {
        cond,
        then: Box::new(then),
        otherwise: Some(Box::new(otherwise)),
    };
    let supporters = || CardFilter::Trainer(TrainerKind::Supporter);
    let looked = |count| {
        Effect::seq([
            Effect::seq([
                collect(zone(OPP, CardZone::Hand), CardFilter::Any, 0),
                Effect::Reveal { cards: Var(0) },
            ]),
            draw(YOU, count),
        ])
    };
    assert_item_effects([
        (
            "自分の山札を2枚引く。相手のサイドの残り枚数が3枚以下なら、さらに2枚引く。",
            Effect::seq([draw(YOU, c(2)), Effect::when(few.clone(), draw(YOU, c(2)))]),
        ),
        (
            "自分の手札をすべて山札にもどして切る。その後、山札を4枚引く。相手のサイドの残り枚数が3枚以下なら、引く枚数は8枚になる。",
            shuffle_hand(YOU).and_then(instead(few, draw(YOU, c(8)), draw(YOU, c(4)))),
        ),
        (
            "自分の手札が5枚になるように、山札を引く。前の相手の番に、自分のポケモンがきぜつしていたなら、8枚になるように引く。",
            instead(
                Cond::KnockedOutLastTurn(YOU),
                draw(YOU, short(8)),
                draw(YOU, short(5)),
            ),
        ),
        (
            "相手のベンチポケモンの数ぶん、自分の山札を引く。",
            draw(YOU, Expr::PokemonCount(Target::Bench(OPP))),
        ),
        (
            "相手は相手自身の手札をすべて山札にもどして切る。その後、相手は山札を3枚引く。",
            shuffle_hand(OPP).and_then(draw(OPP, c(3))),
        ),
        (
            "おたがいのプレイヤーは、それぞれ山札を1枚引く。",
            Effect::seq([draw(YOU, c(1)), draw(OPP, c(1))]),
        ),
        (
            "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。",
            both_hands().and_then(Effect::seq([draw(YOU, c(4)), draw(OPP, c(4))])),
        ),
        (
            "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分は5枚、相手は2枚、山札を引く。",
            both_hands().and_then(Effect::seq([draw(YOU, c(5)), draw(OPP, c(2))])),
        ),
        (
            "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。その後、それぞれ自分のサイドの残り枚数ぶん、山札を引く。",
            Effect::seq(hide_hand(YOU, 0).into_iter().chain(hide_hand(OPP, 1))).and_then(
                Effect::seq([
                    draw(YOU, Expr::PrizesRemaining(YOU)),
                    draw(OPP, Expr::PrizesRemaining(OPP)),
                ]),
            ),
        ),
        (
            "自分の手札をすべてウラにして切り、山札の下にもどす。その後、山札を1枚引く。",
            Effect::seq(hide_hand(YOU, 0)).and_then(draw(YOU, c(1))),
        ),
        (
            "相手は相手自身の手札をすべてウラにして切り、山札の下にもどす。その後、相手は山札を4枚引く。",
            Effect::seq(hide_hand(OPP, 0)).and_then(draw(OPP, c(4))),
        ),
        (
            "自分の手札をすべて山札にもどして切る。その後、コインを1回投げ、オモテなら8枚、ウラなら3枚、山札を引く。",
            shuffle_hand(YOU).and_then(Effect::seq([
                flip(Flips::Times(c(1)), 0),
                draw(
                    YOU,
                    Expr::Add(
                        b(mul(Expr::Heads(Var(0)), 8)),
                        b(mul(Expr::Tails(Var(0)), 3)),
                    ),
                ),
            ])),
        ),
        (
            "相手の手札を見て、その中にあるポケモンの枚数ぶん、自分の山札を引く。",
            looked(Expr::CountOf(Var(0), CardFilter::Pokemon)),
        ),
        (
            "相手の手札を見て、その中にあるサポートの枚数×2枚ぶん、自分の山札を引く。",
            looked(mul(Expr::CountOf(Var(0), supporters()), 2)),
        ),
        (
            "自分の手札からポケモンを2枚までトラッシュし、その枚数×3枚ぶん、山札を引く。",
            Effect::seq([
                cards(zone(YOU, CardZone::Hand), CardFilter::Pokemon, up_to(2), 0),
                move_to(0, Destination::Discard),
                draw(YOU, mul(count(0), 3)),
            ]),
        ),
        (
            "相手の手札を見て、その中からポケモンを1枚選び、相手の山札の下にもどす。",
            Effect::seq([
                cards(
                    zone(OPP, CardZone::Hand),
                    CardFilter::Pokemon,
                    exactly(1),
                    0,
                ),
                move_to(0, Destination::DeckBottom),
            ]),
        ),
    ]);
    // 前の文が、枚数を変えられる引き方ではない
    for text in [
        "引く枚数は8枚になる。",
        "相手のサイドの残り枚数が3枚以下なら、引く枚数は8枚になる。",
        "相手は相手自身の手札をすべて山札にもどして切る。その後、相手は山札を3枚引く。相手のサイドの残り枚数が3枚以下なら、引く枚数は8枚になる。",
        "自分の山札を2枚引く。相手のサイドの残り枚数が3枚以下なら、8枚になるように引く。",
        "自分のバトルポケモンをベンチポケモンと入れ替える。相手のサイドの残り枚数が3枚以下なら、さらに2枚引く。",
        "自分の山札を2枚引く。その後、それぞれ山札を4枚引く。",
    ] {
        assert!(
            is_rule(&try_trainer(TrainerKind::Item, text).unwrap_err()),
            "{text}"
        );
    }
}

#[test]
fn moving_energy() {
    let hand = || zone(YOU, CardZone::Hand);
    let discard = || zone(YOU, CardZone::Discard);
    let metal = || CardFilter::BasicEnergyOf(EnergyType::Metal);
    let metal_mon = PokemonFilter::OfType(EnergyType::Metal);
    let own_field = PokemonGroup::Field(YOU);
    let to_one = |selection| {
        Effect::when(
            Cond::has_pokemon(own_field, metal_mon),
            Effect::seq([
                cards(discard(), metal(), selection, 0),
                Effect::when(
                    at_least(count(0), 1),
                    Effect::seq([
                        choose(own_field, metal_mon, 1, Var(1)),
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::Chosen(Var(1)),
                        },
                    ]),
                ),
            ]),
        )
    };
    let attach = |from, filter, selection, to| {
        Effect::seq([
            cards(from, filter, selection, 0),
            Effect::AttachEnergy { cards: Var(0), to },
        ])
    };
    let benched = || CardSource::Attached(Target::Bench(YOU));
    let theirs = |target| CardSource::Attached(target);
    let fire = || CardFilter::EnergyOf(EnergyType::Fire);
    let moved = |from, filter, to| Effect::seq([cards(from, filter, units(1), 0), move_to(0, to)]);
    assert_item_effects([
        (
            "自分の手札からエネルギーを1枚選び、バトルポケモンにつける。",
            attach(
                hand(),
                energy().and(CardFilter::AttachableFromHand),
                exactly(1),
                Target::Active(YOU),
            ),
        ),
        (
            "自分のトラッシュから「基本鋼エネルギー」を1枚選び、自分の鋼ポケモンにつける。",
            to_one(exactly(1)),
        ),
        (
            "自分のトラッシュから「基本鋼エネルギー」を2枚まで選び、自分の鋼ポケモン1匹につける。",
            to_one(up_to(2)),
        ),
        (
            "自分のトラッシュから「基本鋼エネルギー」を2枚まで選び、自分の鋼ポケモンに好きなようにつける。",
            Effect::when(
                Cond::has_pokemon(own_field, metal_mon),
                Effect::seq([
                    cards(discard(), metal(), up_to(2), 0),
                    Effect::attach_freely_among(Var(0), own_field, metal_mon, Var(1), Var(2)),
                ]),
            ),
        ),
        (
            "自分の場のポケモンについている基本エネルギーを1個選び、自分の別のポケモンにつけ替える。",
            Effect::move_energy(CardFilter::BasicEnergy, Var(0), Var(1)),
        ),
        (
            "自分のベンチポケモンについている炎エネルギーを1個選び、バトルポケモンにつけ替える。",
            attach(benched(), fire(), units(1), Target::Active(YOU)),
        ),
        (
            "自分のベンチポケモンについているエネルギーを2個まで選び、バトルポケモンにつけ替える。",
            attach(
                benched(),
                CardFilter::Any,
                Selection::UpToUnits(c(2)),
                Target::Active(YOU),
            ),
        ),
        (
            "相手の場のポケモンについている特殊エネルギーを1個選び、トラッシュする。",
            moved(
                theirs(Target::Field(OPP)),
                special_energy(),
                Destination::Discard,
            ),
        ),
        (
            "相手のバトルポケモンについているエネルギーを1個選び、相手の山札の上にもどす。",
            moved(
                theirs(Target::Active(OPP)),
                CardFilter::Any,
                Destination::DeckTop,
            ),
        ),
    ]);
    assert_ability_effects([(
        "自分の手札から「基本鋼エネルギー」を2枚まで選び、このポケモンにつける。",
        attach(hand(), metal(), up_to(2), Target::This),
    )]);
}

#[test]
fn healing_and_damage_counters() {
    let own_field = PokemonGroup::Field(YOU);
    let all = |target| Effect::Heal {
        target,
        amount: mul(Expr::DamageCounters(target), 10),
    };
    let chosen = Target::Chosen(Var(0));
    let mega = PokemonFilter::DamagedWithTag(CardTag::MegaEx);
    let place = |target, n| Effect::PlaceDamageCounters {
        target,
        count: c(n),
    };
    let grass = CardFilter::BasicEnergyOf(EnergyType::Grass);
    assert_item_effects([
        (
            "自分のポケモン1匹のHPを、すべて回復する。",
            Effect::seq([
                choose(own_field, PokemonFilter::Damaged, 1, Var(0)),
                all(chosen),
            ]),
        ),
        (
            "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。",
            Effect::seq([choose(own_field, mega, 1, Var(0)), all(chosen)]).and_then(Effect::seq([
                collect(CardSource::Attached(chosen), CardFilter::Any, 1),
                move_to(1, Destination::Hand),
            ])),
        ),
        (
            "自分のバトル場のドラゴンポケモンのHPを「60」回復する。",
            Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(YOU),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
                Effect::Heal {
                    target: Target::Active(YOU),
                    amount: c(60),
                },
            ),
        ),
        (
            "自分の手札から「基本草エネルギー」を1枚選び、自分のポケモンにつける。その後、つけたポケモンのHPを「30」回復する。",
            attach_chosen(zone(YOU, CardZone::Hand), grass, exactly(1), own_field).and_then(
                Effect::Heal {
                    target: Target::Chosen(Var(1)),
                    amount: c(30),
                },
            ),
        ),
        (
            "相手のバトルポケモンにダメカンを1個のせる。",
            place(Target::Active(OPP), 1),
        ),
        (
            "相手のポケモン2匹に、それぞれダメカンを2個のせる。",
            Effect::seq([
                choose(PokemonGroup::Field(OPP), PokemonFilter::Any, 2, Var(0)),
                place(chosen, 2),
            ]),
        ),
        (
            "相手のベンチポケモン2匹に、それぞれダメカンを1個のせる。",
            Effect::seq([
                choose(PokemonGroup::Bench(OPP), PokemonFilter::Any, 2, Var(0)),
                place(chosen, 1),
            ]),
        ),
    ]);
    assert_ability_effects([(
        "このポケモンにダメカンを1個のせる。その後、自分の山札を1枚引く。",
        place(Target::This, 1).and_then(draw(YOU, c(1))),
    )]);
    // 「つけたポケモン」は、1 匹につけた文のあとでだけ決まる
    assert!(is_rule(
        &try_trainer(
            TrainerKind::Item,
            "自分の山札を1枚引く。その後、つけたポケモンのHPを「30」回復する。"
        )
        .unwrap_err()
    ));
}

#[test]
fn switching_and_leaving_the_field() {
    let own_field = PokemonGroup::Field(YOU);
    let this = |store| Effect::CollectPokemon {
        target: Target::This,
        store: Var(store),
    };
    let returned = |filter| {
        Effect::seq([
            choose(own_field, filter, 1, Var(0)),
            move_to(0, Destination::Hand),
        ])
    };
    let basic = PokemonFilter::OfStage(Stage::Basic);
    let gust_basic = Effect::seq([
        choose(PokemonGroup::Bench(OPP), basic, 1, Var(0)),
        Effect::Switch {
            player: OPP,
            with: Var(0),
            receiver: SwitchReceiver::Benched,
        },
    ]);
    assert_item_effects([
        (
            "自分のバトルポケモンをベンチポケモンと入れ替える。",
            Effect::switch_own_active(Var(0)),
        ),
        (
            "相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。",
            Effect::switch_opponent_active(Var(0)),
        ),
        (
            "相手のベンチのたねポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをこんらんにする。",
            gust_basic.and_then(Effect::apply_condition(
                Target::Active(OPP),
                SpecialCondition::Confused,
            )),
        ),
        (
            "自分の場のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。",
            returned(PokemonFilter::Any),
        ),
        (
            "自分の場のたねポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。",
            returned(basic),
        ),
    ]);
    assert_ability_effects([
        (
            "このポケモンをバトルポケモンと入れ替える。",
            Effect::seq([
                this(0),
                Effect::Switch {
                    player: YOU,
                    with: Var(0),
                    receiver: SwitchReceiver::Benched,
                },
            ]),
        ),
        (
            "このポケモンと、ついているすべてのカードを、トラッシュする。",
            Effect::seq([this(0), move_to(0, Destination::Discard)]),
        ),
    ]);
}

/// プレイヤーが受ける期間つきの効果（上級ガイド p.37）。
#[test]
fn effects_on_your_field_for_a_while() {
    let lasting = |filter, effect, duration| Effect::ApplyContinuousToPlayer {
        player: YOU,
        recipients: Recipients::Field(filter),
        effect,
        duration,
        per: None,
    };
    assert_item_effects([
        (
            "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。",
            lasting(
                own().of_type(EnergyType::Fighting),
                ContinuousEffect::DamageToOpponentsActive(30),
                Duration::ThisTurn,
            ),
        ),
        (
            "この番、自分のポケモンが使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+40」される。",
            lasting(
                own(),
                ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: 40,
                    tag: CardTag::Ex,
                },
                Duration::ThisTurn,
            ),
        ),
        (
            "次の相手の番、自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-30」される。（新しく場に出したポケモンもふくむ。）",
            lasting(own(), less_damage(30), Duration::OpponentsNextTurn),
        ),
    ]);
    let theirs =
        "この番、相手のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。";
    assert!(is_unsupported(
        &try_trainer(TrainerKind::Item, theirs).unwrap_err()
    ));
}

/// 見える領域から「●●まで」選ぶ効果は、ほかの効果のあとやどうぐの効果でも組み立てる。1 枚以上を選ばせるのは
/// エンジン。
#[test]
fn choosing_up_to_from_visible_zones_may_come_later() {
    for text in [
        "自分の山札を2枚引く。自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。",
        "自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。自分の山札を2枚引く。",
        "コインを1回投げオモテなら、自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。",
    ] {
        let read = try_trainer(TrainerKind::Item, text);
        assert!(read.is_ok(), "{text}: {read:?}");
    }
    let tool = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。";
    assert!(try_trainer(TrainerKind::Tool, tool).is_ok());
}

// --- 生成した登録 ---

/// 生成した登録の鍵を、名前を入れた効果文にする。「別の「●●」」は特性自身の名前。
fn text_of(key: &str) -> String {
    let mut names = NAMED_CARDS.into_iter().map(|(name, _)| name);
    let mut text = normalize(key)
        .replace("別の「{card_name}」を使", &format!("別の「{NAME}」を使"))
        // 特性の名前
        .replace("特性（「{card_name}」", "特性（「いたずらロック」")
        // ワザの名前
        .replace(
            "ワザ「{card_name}」を使うための",
            "ワザ「ガッツファイト」を使うための",
        )
        .replace("ワザ「{card_name}」を持つ", "ワザ「ほっぺすりすり」を持つ")
        .replace(
            "この「{card_name}」と残りのサイドを",
            &format!("この「{}」と残りのサイドを", NAMED_CARDS[0].0),
        )
        .replace(
            "と「{card_name}」が、相手のポケモンから受けるワザ",
            &format!("と「{}」が、相手のポケモンから受けるワザ", NAMED_CARDS[0].0),
        )
        // 1 つ目と同じ名前
        .replace(
            "「{card_name}」を出した番でも",
            &format!("「{}」を出した番でも", NAMED_CARDS[0].0),
        )
        .replace(
            "2枚まで、自分の場の「{card_name}」または",
            &format!("2枚まで、自分の場の「{}」または", NAMED_CARDS[0].0),
        )
        .replace(
            "選んだ「{card_name}」を出す",
            &format!("選んだ「{}」を出す", NAMED_CARDS[0].0),
        );
    // 決まった名前の並び
    for card in ["タケシのトレーニング", "カスミの水さばき"] {
        let group = name_group(card).unwrap();
        let written: String = group.iter().map(|name| format!("「{name}」")).collect();
        text = text.replace(&"「{card_name}」".repeat(group.len()), &written);
    }
    while text.contains("{card_name}") {
        text = text.replacen("{card_name}", names.next().expect("名前が足りない"), 1);
    }
    text
}

/// 登録の鍵 `key` の、`text` での型の値。
fn params_of(key: &str, text: &str) -> Params {
    let mut params = match Template::parse(&normalize(key)).unwrap() {
        Some(template) => template.matches(text).unwrap(),
        None => Params::default(),
    };
    params.locate(card_of, ATTACK_NAMES.iter().map(String::as_str));
    params
}

/// トレーナーズの種類は登録に無いので、組み立てられる種類で読む。どの種類でも、定義が重なっていれば
/// 失敗する。
fn trainer_of_any_kind(text: &str) -> UsageAssembly<TrainerText> {
    let kinds = [
        TrainerKind::Supporter,
        TrainerKind::Stadium,
        TrainerKind::Tool,
    ];
    let mut found = None;
    for kind in kinds {
        match try_trainer(kind, text) {
            Ok(assembly) => found = found.or(Some(assembly)),
            Err(rejection) => assert!(!rejection.is_double_definition(), "{text}: {rejection}"),
        }
    }
    found.unwrap_or_else(|| panic!("組み立てられない：{text}"))
}

/// 登録の鍵 `key` の特性の読み方。
pub(super) fn ability_steps(key: &str) -> Vec<Step> {
    let text = text_of(key);
    let assembly = try_ability(&text);
    assembly.unwrap_or_else(|e| panic!("{text}: {e}")).steps
}

/// 登録の鍵 `key` のトレーナーズの読み方。
pub(super) fn trainer_steps(key: &str) -> Vec<Step> {
    trainer_of_any_kind(&text_of(key)).steps
}

/// コミットした登録が、今の型で組み立てた結果と同じこと。
#[test]
fn committed_usage_registrations_match_the_phrases() {
    let mut wholes = Vec::new();
    for registered in generated_abilities() {
        let key = registered.key();
        let text = text_of(key);
        let expected = try_ability(&text).unwrap_or_else(|e| panic!("{key}: {e}"));
        let built = registered.build(&params_of(key, &text)).unwrap();
        assert_eq!(built, expected.definition, "{key}: generate で生成し直す");
        wholes.extend(whole_of(&expected.steps).map(|whole| (whole, key)));
    }
    let types = whole::ABILITIES
        .iter()
        .chain(whole::decks::ABILITIES)
        .chain(whole::pool_abilities::ABILITIES)
        .chain(whole::sv::ABILITIES)
        .chain(whole::older::ABILITIES)
        .chain(whole::vstar::ABILITIES)
        .chain(whole::promo::ABILITIES)
        .chain(whole::obsidian::ABILITIES)
        .chain(whole::violet::ABILITIES)
        .chain(whole::prizes::ABILITIES)
        .chain(whole::evolving::ABILITIES)
        .chain(whole::sun_moon_rest::ABILITIES)
        .chain(whole::reprints::ABILITIES);
    let types = types.map(|whole| whole.key);
    assert_wholes_are_listed(TextKind::Ability, types, &wholes);

    wholes.clear();
    for registered in generated_trainers() {
        let key = registered.key();
        let text = text_of(key);
        let expected = trainer_of_any_kind(&text);
        let built = registered.build(&params_of(key, &text)).unwrap();
        assert_eq!(built, expected.definition, "{key}: generate で生成し直す");
        wholes.extend(whole_of(&expected.steps).map(|whole| (whole, key)));
    }
    let types = whole::TRAINERS
        .iter()
        .chain(whole::decks::TRAINERS)
        .chain(whole::shown::TRAINERS)
        .chain(whole::sv::TRAINERS)
        .chain(whole::older::TRAINERS)
        .chain(whole::vstar::TRAINERS)
        .chain(whole::promo::TRAINERS)
        .chain(whole::obsidian::TRAINERS)
        .chain(whole::violet::TRAINERS)
        .chain(whole::prizes::TRAINERS)
        .chain(whole::evolving::TRAINERS)
        .chain(whole::sun_moon_rest::TRAINERS)
        .chain(whole::reprints::TRAINERS)
        .chain(whole::pool_trainers::TRAINERS);
    let types = types.map(|whole| whole.key);
    assert_wholes_are_listed(TextKind::Trainer, types, &wholes);
    assert!(generated_abilities().next().is_some() && generated_trainers().next().is_some());
}

/// 今の登録では使わない句の型の効果文。
const NOT_GENERATED: [&str; 2] = [
    "自分の場に「カラミンゴ」がいるなら、自分の番に1回使える。自分の山札を1枚引く。",
    "自分の番に1回使える。自分の山札から「カラミンゴ」を1枚選び、相手に見せて、手札に加える。そして山札を切る。",
];

/// 特性とトレーナーズの句の型、条件、始めの文の型のすべてが、実際の効果文で使われていて、部品を
/// コードにできること。
#[test]
fn every_usage_phrase_is_used_and_can_be_written_as_code() {
    let mut used = BTreeSet::new();
    let mut read = |steps: &[Step]| {
        for step in steps {
            used.extend(step.phrase.iter().map(|p| p.key));
            for rule in &step.rules {
                if let Rule::If(phrase) | Rule::Frame(phrase) = rule {
                    used.insert(phrase.key);
                }
            }
        }
    };
    let cards = NAMED_CARDS.map(|(name, card)| (name.to_owned(), Some(card)));
    // 「テスト」は特性の名前
    let (names, named): (Vec<_>, Vec<_>) = cards
        .into_iter()
        .chain([("テスト".to_owned(), None)])
        .unzip();
    let abilities = generated_abilities().map(|r| (None, text_of(r.key())));
    let trainers = generated_trainers().map(|r| (Some(TrainerKind::Item), text_of(r.key())));
    let others = NOT_GENERATED.map(|text| (None, text.to_owned()));
    for (kind, text) in abilities.chain(trainers).chain(others) {
        let mut writer = Writer::new(&names, &named, &ATTACK_NAMES);
        let code = if kind.is_none() {
            let assembly = try_ability(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
            read(&assembly.steps);
            writer.ability(&assembly.definition)
        } else {
            let assembly = trainer_of_any_kind(&text);
            read(&assembly.steps);
            writer.trainer(&assembly.definition)
        };
        code.unwrap_or_else(|e| panic!("{text}: {e}"));
    }
    // ワザだけが使う型は、`every_new_phrase_is_used` で確かめる。
    let phrases = [usage::PHRASES, NAMED, AGAINST_ATTACKER, ON_HOLDER];
    let passives = [
        PASSIVES,
        TOOL_PASSIVES,
        ability::PASSIVES,
        fossils::PASSIVES,
        lost_zone::PASSIVES,
    ];
    let frames = [ABILITY_FRAMES, TRAINER_FRAMES, STADIUM_COSTS];
    let unused: Vec<&str> = phrases
        .iter()
        .flat_map(|table| table.iter().map(|p| p.key))
        .chain(
            passives
                .iter()
                .flat_map(|table| table.iter().map(|p| p.key)),
        )
        .chain(frames.iter().flat_map(|table| table.iter().map(|f| f.key)))
        .chain(usage::CONDITIONS.iter().map(|c| c.key))
        .chain(WHILES.iter().chain(ability::WHILES).map(|w| w.key))
        .chain(ENDINGS.iter().map(|f| f.key))
        .chain(whole::ABILITIES.iter().map(|w| w.key))
        .chain(whole::decks::ABILITIES.iter().map(|w| w.key))
        .chain(whole::pool_abilities::ABILITIES.iter().map(|w| w.key))
        .chain(whole::sv::ABILITIES.iter().map(|w| w.key))
        .chain(whole::older::ABILITIES.iter().map(|w| w.key))
        .chain(whole::vstar::ABILITIES.iter().map(|w| w.key))
        .chain(whole::promo::ABILITIES.iter().map(|w| w.key))
        .chain(whole::obsidian::ABILITIES.iter().map(|w| w.key))
        .chain(whole::violet::ABILITIES.iter().map(|w| w.key))
        .chain(whole::reprints::ABILITIES.iter().map(|w| w.key))
        .chain(whole::TRAINERS.iter().map(|w| w.key))
        .chain(whole::decks::TRAINERS.iter().map(|w| w.key))
        .chain(whole::shown::TRAINERS.iter().map(|w| w.key))
        .chain(whole::sv::TRAINERS.iter().map(|w| w.key))
        .chain(whole::older::TRAINERS.iter().map(|w| w.key))
        .chain(whole::vstar::TRAINERS.iter().map(|w| w.key))
        .chain(whole::promo::TRAINERS.iter().map(|w| w.key))
        .chain(whole::obsidian::TRAINERS.iter().map(|w| w.key))
        .chain(whole::violet::TRAINERS.iter().map(|w| w.key))
        .chain(whole::reprints::TRAINERS.iter().map(|w| w.key))
        .chain(whole::pool_trainers::TRAINERS.iter().map(|w| w.key))
        .filter(|key| !used.contains(key))
        .collect();
    assert!(unused.is_empty(), "使われていない句の型：{unused:#?}");
}

#[test]
fn a_named_pokemon_and_a_cost_allow_an_ability() {
    let in_play = Cond::has_pokemon(PokemonGroup::Field(YOU), PokemonFilter::SameName(LUNATONE));
    let cost = UseCost::DiscardFromHand {
        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
        count: 1,
    };
    let usage = UseEffect::new(draw(YOU, c(3))).when(in_play).cost(cost);
    assert_eq!(
        ability(&format!(
            "自分の場に「ルナトーン」がいて、自分の番に、自分の手札から「基本闘エネルギー」を1枚トラッシュするなら、1回使える。自分の山札を3枚引く。この特性は別の「{NAME}」を使った番は使えない。"
        )),
        activated(AbilityLimit::OncePerTurnByName, usage)
    );
}

#[test]
fn an_ability_can_exclude_abilities_by_part_of_their_names() {
    let used = Cond::UsedAbilityNamed(YOU, "おくのて".to_owned());
    let made = Declared::new(DeclaredWhen::PlayedToBench, draw(YOU, c(1)));
    assert_eq!(
        ability(
            "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札を1枚引く。この番、名前に「おくのて」とつく特性を使っていたなら、この特性は使えない。"
        ),
        Ability {
            declared: Some(made.when(Cond::Not(Box::new(used)))),
            ..Ability::default()
        }
    );
}

#[test]
fn some_pokemon_can_evolve_on_the_turn_they_entered() {
    assert_trainer_passives(
        TrainerKind::Stadium,
        "おたがいの草ポケモン全員は、出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。",
        vec![on_field(
            field(Whose::Both, Position::Any).of_type(EnergyType::Grass),
            ContinuousEffect::EvolveOnEnteredTurn(EnergyType::Grass),
        )],
    );
}

/// バトル場に水ポケモンがいなければ使えない。
#[test]
fn switching_pokemon_of_a_type_needs_one_in_the_active_spot() {
    let water = PokemonFilter::OfType(EnergyType::Water);
    let TrainerText::StadiumUse(usage) = trainer(
        TrainerKind::Stadium,
        "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトル場の水ポケモンを、ベンチの水ポケモンと入れ替えてよい。",
    ) else {
        panic!("スタジアムの使う効果ではない");
    };
    assert_eq!(
        usage.condition,
        Cond::has_pokemon(PokemonGroup::Active(YOU), water)
    );
    assert_eq!(
        usage.effect,
        Effect::seq([
            choose(PokemonGroup::Bench(YOU), water, 1, Var(0)),
            Effect::Switch {
                player: YOU,
                with: Var(0),
                receiver: SwitchReceiver::Active,
            },
        ])
    );
}

// --- 継続効果とサイド（#260） ---

const BY_ATTACK_DAMAGE: KnockOutCondition = KnockOutCondition::AttackDamage(FROM_OPPONENT);

#[test]
fn passives_about_healing_types_and_bench_damage() {
    let water = own().of_type(EnergyType::Water);
    for (text, expected) in [
        (
            "このポケモンがいるかぎり、自分の水ポケモンが使うワザの、相手のベンチポケモンへのダメージは「+30」される。この特性の効果は重ならない。",
            vec![on_field(water, ContinuousEffect::DamageToOpponentsBench(30)).once()],
        ),
        (
            "このポケモンが使うワザのダメージは、抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。",
            vec![
                on_this(ContinuousEffect::IgnoresResistance),
                on_this(ContinuousEffect::IgnoresOpponentsActiveEffects),
            ],
        ),
        (
            "このポケモンは、場にいるかぎりもとのタイプに加え、自分のベンチポケモン全員と同じタイプも持つ。（2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）",
            vec![on_this(ContinuousEffect::AddTypesOfOwnBench)],
        ),
        (
            "自分の手札が5枚なら、このポケモンがきぜつしても、相手はサイドをとれない。",
            vec![
                on_this(ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any))
                    .only_while(PassiveCondition::Hand(HandCondition::OwnExactly(5))),
            ],
        ),
    ] {
        assert_passives(text, expected);
    }
    assert_trainer_passives(
        TrainerKind::Stadium,
        "おたがいのポケモン全員は、HPを回復するとき、回復するHPが2倍になる。",
        vec![on_field(
            field(Whose::Both, Position::Any),
            ContinuousEffect::HealsDouble,
        )],
    );
}

/// 古代能力の文は、特性と同じ型で読む。
#[test]
fn ancient_traits_are_read_as_passives() {
    use ContinuousEffect as E;
    let item_and_supporter = [TrainerKind::Item, TrainerKind::Supporter];
    let four = [
        EnergyType::Grass,
        EnergyType::Fire,
        EnergyType::Water,
        EnergyType::Lightning,
    ];
    for (text, expected) in [
        (
            "このカードは、最初の自分の番や出したばかりのポケモンからでも、手札から進化できる。",
            vec![E::EvolvesFromHandAnyTurn],
        ),
        (
            "このポケモンが、ワザのダメージで相手のポケモンをきぜつさせたなら、サイドを1枚多くとる。",
            vec![E::MorePrizes {
                count: 1,
                from: PrizeSource::Any,
            }],
        ),
        (
            "このポケモンが、相手の草炎水雷ポケモンから受けるワザのダメージは、「-20」される。",
            vec![E::DamageTakenFromOpponents {
                amount: -20,
                from: AttackerKind::OfAnyType(four.map(Some)),
            }],
        ),
        (
            "このポケモンは、相手のポケモンからの特性の効果を受けない。",
            vec![E::NoOpponentsAbilityEffects],
        ),
        (
            "このポケモンは、「ポケモンのどうぐ」を2枚までつけられる。",
            vec![E::ToolCapacity(2)],
        ),
        (
            "このポケモンになったとき、このポケモンのHPをすべて回復する。",
            vec![E::HealsOnEvolving],
        ),
        (
            "このポケモンは、相手が使うトレーナーズの効果を受けない。（ポケモンのどうぐ・スタジアムはのぞく。）",
            item_and_supporter.map(E::NoTrainerEffects).to_vec(),
        ),
        (
            "このポケモンは、ワザを2回連続で使える。（1回目で相手のバトルポケモンがきぜつしたなら、次のポケモンが出た後、2回目を使う。）",
            vec![E::AttackTwice { own_only: false }],
        ),
        (
            "このポケモンに、手札からエネルギーをつけるとき、同時に2枚までつけられる。（ワザ・特性・トレーナーズでつける場合はのぞく。）",
            vec![E::TwoEnergiesFromHand],
        ),
        (
            "このポケモンのHPが回復するとき、その回復する量は2倍になる。",
            vec![E::HealsDouble],
        ),
    ] {
        assert_passives(text, expected.into_iter().map(on_this).collect());
    }
}

/// タイプの注記は、ベンチポケモンのタイプを足す効果にだけ付く。
#[test]
fn the_note_about_types_needs_the_effect() {
    assert!(is_no_phrase(try_ability(
        "このポケモンが使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。（2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）"
    )));
}

#[test]
fn an_attack_with_a_name_in_the_list_can_cost_less() {
    let text = |name: &str| {
        format!(
            "このポケモンがいるかぎり、自分のポケモンは、ワザ「{name}」を使うためのエネルギーが、無色エネルギー1個ぶん少なくなる。"
        )
    };
    let attack = skill_name_id("ガッツファイト").unwrap();
    let cheaper = ContinuousEffect::AttackCostNamed { attack, amount: -1 };
    assert_passives(&text("ガッツファイト"), vec![on_field(own(), cheaper)]);
    assert!(try_ability(&text("一覧に無いワザ")).is_err());
}

#[test]
fn a_stadium_lowers_the_prizes_of_a_kind_of_pokemon() {
    let text = |whose| {
        format!(
            "{whose}の無色ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。"
        )
    };
    assert_trainer_passives(
        TrainerKind::Stadium,
        &text("おたがい"),
        vec![on_field(
            field(Whose::Both, Position::Any).of_type(EnergyType::Colorless),
            ContinuousEffect::PrizesTaken {
                amount: -1,
                when: BY_ATTACK_DAMAGE,
            },
        )],
    );
    // 相手のポケモンでは、「相手のポケモンから」がどちらを指すか決まらない。
    assert!(try_trainer(TrainerKind::Stadium, &text("相手")).is_err());
}

#[test]
fn a_tool_works_only_for_the_kind_of_its_holder() {
    let text = |holder| {
        format!(
            "このカードをつけている{holder}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。"
        )
    };
    let search = Effect::search_deck(
        CardFilter::Any,
        Selection::Exactly(c(1)),
        Destination::Hand,
        Var(0),
    );
    let mega = Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::MegaEx));
    let expected = Trigger {
        when: TriggerWhen::KnockedOut {
            pokemon: TriggerPokemon::This,
            when: BY_ATTACK_DAMAGE,
        },
        effect: Effect::when(mega, search),
    };
    assert_eq!(
        trainer(TrainerKind::Tool, &text("「メガシンカex」")),
        TrainerText::Triggers(vec![expected])
    );
    assert!(try_trainer(TrainerKind::Tool, &text("知らないもの")).is_err());
}
