//! 特性とトレーナーズのつなぎの規則（docs/design-cards.md 10.3）。
//!
//! 特性の種類（起動、宣言して使う、出来事に合わせて働く、継続）と、トレーナーズの使う条件とコストを
//! 効果文から決め、残りの文をワザと同じ句の型とつなぎの規則で読む。

use std::collections::BTreeSet;

use ptcg_cards::TemplateError;
use ptcg_cards::parts::{
    TrainerText, activated_in_hand, activated_when, declared, normalize, passives, stadium_use,
    triggered,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttachedTo, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect,
    DamageCondition, Declared, DeclaredWhen, Effect, Expr, FieldFilter, KnockOutCondition,
    MovedPokemon, Passive, PassiveCondition, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, Recipients, Selection, SpecialEnergyDef, Target, TrainerKind, Trigger,
    TriggerPokemon, TriggerWhen, UseCost, UseEffect, Whose,
};

use crate::assemble::{
    State, Words, any_instruction, find, or_reworded, rule, split_vstar_note, unsupported, use_of,
};
use crate::matcher::{Matched, Matcher};
use crate::phrase::energy::{
    ENERGIES, ENERGY_PASSIVES, ENERGY_PHRASES, EnergyParts, EnergyPhrase, typed_pokemon,
};
use crate::phrase::passive::{
    COST_NOTE, KEPT_NOTE, ONCE_NOTES, PASSIVES, PLACES, PassivePhrase, TOOL_PASSIVES, TWICE_NOTE,
    WHILES, While,
};
use crate::phrase::{
    self, AFTER, AFTER_THEN, Bound, BuildError, Condition, Keyed, Phrase, ability, any_kind,
    black_white, fossils, lost_zone, not, older, sun_moon_energy, sun_moon_passive, usage, xy,
    xy_energy, xy_mechanisms,
};
use crate::sentence::{Unit, split};
use crate::{Assembler, CardContext, PhraseUse, Rejection, Rule, Scope, Step, slot, whole};

/// 使うためにトラッシュしたカードは、その効果でトラッシュから選べない（公式 Q&A のダウジングマシン）。[`UseCost`] で
/// トラッシュしたカードは効果から指せないので、全体の型で、トラッシュするところから効果として書く。
const TAKES_BACK_COST: &str = "使うためにトラッシュしたカードを、トラッシュから選べてしまう";

fn may_take_back_cost(text: &TrainerText) -> bool {
    let (TrainerText::Use(usage) | TrainerText::UseWithPassives(usage, _)) = text else {
        return false;
    };
    let own_discard = CardSource::Zone {
        player: YOU,
        zone: CardZone::Discard,
    };
    matches!(usage.cost, Some(UseCost::DiscardFromHand { .. }))
        && any_instruction(
            &usage.effect,
            &|e| matches!(e, Effect::ChooseCards { from, .. } if *from == own_discard),
        )
}

/// 組み立てた特性かトレーナーズの定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageAssembly<T> {
    /// 単位ごとの読み方。
    pub steps: Vec<Step>,
    /// 定義。特性の名前は空。
    pub definition: T,
}

/// 特性とトレーナーズの効果文を読む表。
#[derive(Debug)]
pub(crate) struct UsageTables {
    phrases: Matcher<Phrase>,
    named: Named<Phrase>,
    named_conditions: Named<Condition>,
    against_attacker: Matcher<Phrase>,
    on_holder: Matcher<Phrase>,
    conditions: Matcher<Condition>,
    ability_frames: Matcher<Frame>,
    endings: Matcher<Frame>,
    trainer_frames: Matcher<Frame>,
    stadium_costs: Matcher<Frame>,
    passives: Matcher<PassivePhrase>,
    tool_passives: Matcher<PassivePhrase>,
    energies: Matcher<EnergyPhrase>,
    energy_passives: Matcher<PassivePhrase>,
    energy_phrases: Matcher<Phrase>,
    whiles: Matcher<While>,
}

impl UsageTables {
    pub(crate) fn new() -> Result<Self, (&'static str, TemplateError)> {
        Ok(Self {
            phrases: Matcher::of_tables(phrase::TABLES)?,
            named: Named::new(phrase::NAMED_TABLES)?,
            named_conditions: Named::new(phrase::NAMED_CONDITION_TABLES)?,
            against_attacker: Matcher::new(usage::AGAINST_ATTACKER)?,
            on_holder: Matcher::new(usage::ON_HOLDER)?,
            conditions: Matcher::of_tables(phrase::CONDITION_TABLES)?,
            ability_frames: Matcher::new(ABILITY_FRAMES)?,
            endings: Matcher::new(ENDINGS)?,
            trainer_frames: Matcher::new(TRAINER_FRAMES)?,
            stadium_costs: Matcher::new(STADIUM_COSTS)?,
            passives: Matcher::of_tables(&[
                PASSIVES,
                ability::PASSIVES,
                fossils::PASSIVES,
                lost_zone::PASSIVES,
                older::PASSIVES,
                sun_moon_passive::PASSIVES,
                black_white::PASSIVES,
                xy::PASSIVES,
                xy_mechanisms::PASSIVES,
            ])?,
            tool_passives: Matcher::of_tables(&[
                TOOL_PASSIVES,
                older::TOOL_PASSIVES,
                sun_moon_passive::TOOL_PASSIVES,
                black_white::TOOL_PASSIVES,
                xy::TOOL_PASSIVES,
                xy_mechanisms::TOOL_PASSIVES,
            ])?,
            energies: Matcher::of_tables(&[
                ENERGIES,
                sun_moon_energy::ENERGIES,
                xy_energy::ENERGIES,
            ])?,
            energy_passives: Matcher::of_tables(&[
                TOOL_PASSIVES,
                older::TOOL_PASSIVES,
                black_white::TOOL_PASSIVES,
                xy::TOOL_PASSIVES,
                xy_mechanisms::TOOL_PASSIVES,
                ENERGY_PASSIVES,
                xy_energy::ENERGY_PASSIVES,
            ])?,
            energy_phrases: Matcher::of_tables(&[ENERGY_PHRASES, sun_moon_energy::ENERGY_PHRASES])?,
            whiles: Matcher::of_tables(&[
                WHILES,
                ability::WHILES,
                older::WHILES,
                sun_moon_passive::WHILES,
                black_white::WHILES,
                xy::WHILES,
            ])?,
        })
    }
}

/// 「」の名前のカードを指す型（[`phrase::NAMED_TABLES`]、[`phrase::NAMED_CONDITION_TABLES`]）。
#[derive(Debug)]
pub(crate) struct Named<T: 'static> {
    table: Matcher<T>,
    /// 「」に書かれる、カードの種類の言葉（「基本草エネルギー」など）。カードの名前としては読まない。
    kinds: BTreeSet<String>,
}

impl<T: Keyed> Named<T> {
    /// 型の表 `tables` から作る。
    pub(crate) fn new(tables: &[&'static [T]]) -> Result<Self, (&'static str, TemplateError)> {
        let quoted = |label: &str| Some(label.strip_prefix('「')?.strip_suffix('」')?.to_owned());
        let kinds = slot::cards()
            .into_iter()
            .filter_map(|(label, _)| quoted(&label));
        Ok(Self {
            table: Matcher::of_tables(tables)?,
            kinds: kinds.collect(),
        })
    }

    pub(crate) fn find(
        &self,
        sentence: &str,
        clause: &str,
        card: CardContext<'_>,
    ) -> Result<Option<Matched<T>>, Rejection> {
        let found = find(&self.table, sentence, clause, card)?;
        Ok(found.filter(|matched| {
            let name = matched.bound.params.card_name(0);
            !name.is_ok_and(|name| self.kinds.contains(name))
        }))
    }
}

/// 使う条件や回数を決める文の型。
#[derive(Debug)]
pub(crate) struct Frame {
    /// 型。
    pub(crate) key: &'static str,
    /// 型の値から、決まることを作る。
    build: fn(&Bound) -> Result<Vec<Part>, BuildError>,
}

impl Keyed for Frame {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// [`Frame`] が決めること。
enum Part {
    /// 起動の特性で、使える回数。
    Limit(AbilityLimit),
    /// 宣言して使う特性（上級ガイド p.53〜54）。
    Declared(DeclaredWhen),
    /// 使える条件。
    When(Cond),
    /// コスト。
    Cost(UseCost),
    /// 先攻の最初の番にも使えるサポート。
    FirstTurn,
    /// 使ったあと、番が終わる。
    EndsTurn,
    /// 手札にあるときに使う特性。使ったカードは手札を離れるので、回数は決めない。
    InHand,
    /// 同じ名前の特性は番に 1 回だけ（上級ガイド p.57〜58）。値は「」の名前で、この特性の名前。
    OncePerTurnByName(String),
}

const YOU: PlayerSpec = PlayerSpec::You;

/// 特性の終わりの文。
pub(crate) const ENDINGS: &[Frame] = &[
    Frame {
        key: "（最初の自分の番には使えない。）",
        build: |_| Ok(vec![Part::When(not(Cond::FirstTurnOf(YOU)))]),
    },
    Frame {
        key: "この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。",
        build: |p| {
            Ok(vec![Part::OncePerTurnByName(
                p.params.card_name(0)?.to_owned(),
            )])
        },
    },
    Frame {
        key: "この特性は別の「{card_name}」を使った番は使えない。",
        build: |p| {
            Ok(vec![Part::OncePerTurnByName(
                p.params.card_name(0)?.to_owned(),
            )])
        },
    },
    Frame {
        key: "この番、名前に「{card_name}」とつく特性を使っていたなら、この特性は使えない。",
        build: |p| {
            let used = Cond::UsedAbilityNamed(YOU, p.params.card_name(0)?.to_owned());
            Ok(vec![Part::When(not(used))])
        },
    },
];

fn discard(p: &Bound, any: bool) -> Result<Part, BuildError> {
    let count =
        u8::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("コストの枚数が多すぎる"))?;
    Ok(Part::Cost(if any {
        UseCost::discard_from_hand(count)
    } else {
        UseCost::DiscardFromHand {
            filter: p.cards(0)?,
            count,
        }
    }))
}

/// 特性の始めの文。
pub(crate) const ABILITY_FRAMES: &[Frame] = &[
    Frame {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。",
        build: |_| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                Part::Cost(UseCost::KnockOutThis),
            ])
        },
    },
    Frame {
        key: "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをトラッシュする。",
        build: |_| Ok(vec![Part::InHand, Part::Cost(UseCost::DiscardThis)]),
    },
    Frame {
        key: "自分の番に1回使えて、使ったなら、番は終わる。",
        build: |_| Ok(vec![Part::Limit(AbilityLimit::OncePerTurn), Part::EndsTurn]),
    },
    Frame {
        key: "自分の番に1回使える。",
        build: |_| Ok(vec![Part::Limit(AbilityLimit::OncePerTurn)]),
    },
    // 回数は、終わりの注記が決める
    Frame {
        key: "自分の番に使える。",
        build: |_| Ok(vec![Part::Limit(AbilityLimit::VstarPower)]),
    },
    Frame {
        key: "自分の番に何回でも使える。",
        build: |_| Ok(vec![Part::Limit(AbilityLimit::Unlimited)]),
    },
    Frame {
        key: "最初の自分の番にだけ1回使える。",
        build: |_| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                Part::When(Cond::FirstTurnOf(YOU)),
            ])
        },
    },
    Frame {
        key: "後攻プレイヤーの最初の自分の番にだけ1回使える。",
        build: |_| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                Part::When(Cond::SecondPlayersFirstTurn),
            ])
        },
    },
    Frame {
        key: "自分の番に、自分の手札を{n}枚トラッシュするなら、1回使える。",
        build: |p| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                discard(p, true)?,
            ])
        },
    },
    Frame {
        key: "自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。",
        build: |p| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                discard(p, false)?,
            ])
        },
    },
    Frame {
        key: "このポケモンがバトル場にいて、自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。",
        build: |p| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                Part::When(Cond::IsActive(Target::This)),
                discard(p, false)?,
            ])
        },
    },
    Frame {
        key: "自分の場に「{card_name}」がいて、自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。",
        build: |p| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                Part::When(usage::in_play(p, 0)?),
                discard(p, false)?,
            ])
        },
    },
    Frame {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。",
        build: |_| Ok(vec![Part::Declared(DeclaredWhen::Evolved)]),
    },
    Frame {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。",
        build: |_| Ok(vec![Part::Declared(DeclaredWhen::PlayedToBench)]),
    },
    Frame {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。",
        build: |_| {
            let moved = DeclaredWhen::MovedToActive(MovedPokemon::This);
            Ok(vec![Part::Declared(moved)])
        },
    },
    // この特性を持つポケモンは、バトル場とベンチのどちらにいてもよい（公式 Q&A のラティオス「ラスターアシスト」）。
    Frame {
        key: "自分の番に、自分の「{card_name}」がベンチからバトル場に出たとき、1回使える。",
        build: |p| {
            let named = MovedPokemon::OwnNamed(p.params.card(0)?);
            Ok(vec![Part::Declared(DeclaredWhen::MovedToActive(named))])
        },
    },
    Frame {
        key: "自分の番に、このポケモンがベンチにいるなら、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。",
        build: |_| {
            let benched = Cond::Not(Box::new(Cond::IsActive(Target::This)));
            Ok(vec![
                Part::Declared(DeclaredWhen::EnergyAttached),
                Part::When(benched),
            ])
        },
    },
    Frame {
        key: "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。",
        build: |_| Ok(vec![Part::Declared(DeclaredWhen::MovedToBench)]),
    },
    Frame {
        key: "自分の番に、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。",
        build: |_| Ok(vec![Part::Declared(DeclaredWhen::EnergyAttached)]),
    },
];

/// 条件を挟める [`ABILITY_FRAMES`]。条件の前と後ろに分けて書く。
const CONDITIONED_FRAMES: [(&str, &str); 6] = [
    ("", "自分の番に1回使える。"),
    ("", "自分の番に1回使えて、使ったなら、番は終わる。"),
    (
        "",
        "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。",
    ),
    ("", "自分の番に何回でも使える。"),
    (
        "自分の番に、このカードを手札から出して進化させたとき、",
        "1回使える。",
    ),
    (
        "自分の番に、このカードを手札からベンチに出したとき、",
        "1回使える。",
    ),
];

/// グッズとサポートの始めの文。
pub(crate) const TRAINER_FRAMES: &[Frame] = &[
    Frame {
        key: "このカードは、自分の手札から{cards}を{n}枚トラッシュしなければ使えない。",
        build: |p| Ok(vec![discard(p, false)?]),
    },
    Frame {
        key: "このカードは、後攻プレイヤーの最初の番しか使えず、使ったら、自分の番は終わる。",
        build: |_| {
            Ok(vec![
                Part::When(Cond::SecondPlayersFirstTurn),
                Part::EndsTurn,
            ])
        },
    },
    // 使うこのカードは、手札の枚数に数えない。
    Frame {
        key: "このカードは、自分の手札がこのカードをふくめて{n}枚以上なら使えない。",
        build: |p| {
            let hand = Expr::CardsIn {
                player: YOU,
                zone: CardZone::Hand,
            };
            let others = Expr::Const(p.n(0)?.saturating_sub(1));
            Ok(vec![Part::When(Cond::Compare(hand, Cmp::Lt, others))])
        },
    },
    Frame {
        key: "このカードは、自分の場に特性を持つポケモンがいるなら、使えない。",
        build: |_| {
            let having = slot::traits(PokemonTraits {
                with_ability: true,
                ..PokemonTraits::default()
            });
            let any = Cond::has_pokemon(PokemonGroup::Field(YOU), having);
            Ok(vec![Part::When(not(any))])
        },
    },
    Frame {
        key: "このカードは、自分の手札を{n}枚トラッシュしなければ使えない。",
        build: |p| Ok(vec![discard(p, true)?]),
    },
    Frame {
        key: "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。",
        build: |_| Ok(vec![Part::When(Cond::KnockedOutLastTurn(YOU))]),
    },
    Frame {
        key: "このカードは、前の相手の番に、自分の{kind}がきぜつしていなければ使えない。",
        build: |p| {
            let cond = any_kind(p.kind(0)?, |pokemon| Cond::KnockedOutLastTurnWhere {
                player: YOU,
                pokemon,
                when: KnockOutCondition::Any,
            });
            Ok(vec![Part::When(cond)])
        },
    },
    Frame {
        key: "このカードは、後攻プレイヤーの最初の番しか使えない。",
        build: |_| Ok(vec![Part::When(Cond::SecondPlayersFirstTurn)]),
    },
    // すべていなければ使えない（公式 Q&A のバーベナとヘレナ）。
    Frame {
        key: "このカードは、自分の場に「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」がいなければ使えない。",
        build: |p| {
            let all = (0..6).map(|index| usage::in_play(p, index));
            Ok(vec![Part::When(Cond::And(all.collect::<Result<_, _>>()?))])
        },
    },
    // このカードは、手札の枚数に数えない。
    Frame {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。",
        build: |_| {
            let hand = Expr::CardsIn {
                player: YOU,
                zone: CardZone::Hand,
            };
            Ok(vec![Part::When(Cond::Compare(
                hand,
                Cmp::Eq,
                Expr::Const(0),
            ))])
        },
    },
    // 山札から 1 枚も選ばなくても終わる（公式 Q&A のカスミの元気）。
    Frame {
        key: "このカードを使ったなら、自分の番は終わる。",
        build: |_| Ok(vec![Part::EndsTurn]),
    },
    Frame {
        key: "このカードを使ったら、自分の番は終わる。",
        build: |_| Ok(vec![Part::EndsTurn]),
    },
    Frame {
        key: "このカードは、最初の自分の番にしか使えない。",
        build: |_| Ok(vec![Part::When(Cond::FirstTurnOf(YOU))]),
    },
    Frame {
        key: "このカードは、先攻プレイヤーの最初の番でも使える。",
        build: |_| Ok(vec![Part::FirstTurn]),
    },
];

/// 「このカードは、〜ときにしか使えない。」。「〜」は条件の句の型。
const ONLY_WHEN: (&str, &str) = ("このカードは、", "ときにしか使えない。");

/// スタジアムの「自分の番ごとに1回、」のあとのコスト。
pub(crate) const STADIUM_COSTS: &[Frame] = &[
    Frame {
        key: "自分の手札を{n}枚トラッシュするなら、",
        build: |p| Ok(vec![discard(p, true)?]),
    },
    Frame {
        key: "手札から{cards}を{n}枚トラッシュするなら、",
        build: |p| Ok(vec![discard(p, false)?]),
    },
    Frame {
        key: "自分の手札から{cards}を{n}枚トラッシュするなら、",
        build: |p| Ok(vec![discard(p, false)?]),
    },
];

const STADIUM_USE: &str = "おたがいのプレイヤーは、自分の番ごとに1回、";
/// 条件を満たすプレイヤーだけが使えるスタジアム。前に条件の句の型が付く。
const STADIUM_USE_WHEN: &str = "プレイヤーは、自分の番ごとに1回、";

/// 「〜してよい。」と、言い切りの形。使うことを選んだら行う。
const MAY_DO: [(&str, &str); 7] = [
    ("出してよい。", "出す。"),
    ("加えてよい。", "加える。"),
    ("引いてよい。", "引く。"),
    ("回復してよい。", "回復する。"),
    ("入れ替えてよい。", "入れ替える。"),
    ("つけてよい。", "つける。"),
    ("もどしてよい。", "もどす。"),
];

/// 出来事に合わせて働く効果の、文の始め。
struct Occasion {
    text: &'static str,
    when: TriggerWhen,
    /// 効果を行うときに、このポケモンがバトル場にいなければならないか。
    in_active: bool,
}

/// ワザのダメージを受けて、このポケモンがきぜつしたとき。
const KNOCKED_OUT: TriggerWhen = TriggerWhen::KnockedOut {
    pokemon: TriggerPokemon::This,
    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
};

/// [`KNOCKED_OUT`] のうち、バトル場でダメージを受けたとき。
const KNOCKED_OUT_IN_ACTIVE: TriggerWhen = TriggerWhen::KnockedOut {
    pokemon: TriggerPokemon::This,
    when: KnockOutCondition::AttackDamageInActive(DamageCondition::OpponentsPokemon),
};

const ABILITY_OCCASIONS: [Occasion; 5] = [
    Occasion {
        text: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、",
        when: KNOCKED_OUT_IN_ACTIVE,
        in_active: false,
    },
    Occasion {
        text: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、",
        when: TriggerWhen::DamagedInActiveByOpponent,
        in_active: false,
    },
    Occasion {
        text: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、",
        when: KNOCKED_OUT,
        in_active: false,
    },
    Occasion {
        text: "このポケモンがいるかぎり、ポケモンチェックのたび、",
        when: TriggerWhen::Checkup,
        in_active: false,
    },
    Occasion {
        text: "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、",
        when: TriggerWhen::Checkup,
        in_active: true,
    },
];

/// [`KNOCKED_OUT`] のうち、どうぐをつけているポケモンの種類を限ったもの。間は種類。
const KNOCKED_OUT_HOLDER: (&str, &str) = (
    "このカードをつけている",
    "が、相手のポケモンからワザのダメージを受けてきぜつしたとき、",
);

const TOOL_OCCASIONS: [Occasion; 3] = [
    Occasion {
        text: "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、",
        when: TriggerWhen::DamagedInActiveByOpponent,
        in_active: false,
    },
    Occasion {
        text: "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、",
        when: KNOCKED_OUT,
        in_active: false,
    },
    Occasion {
        text: "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、",
        when: TriggerWhen::EndOfTurn(Whose::Own),
        in_active: true,
    },
];

/// 前の句の効果が、対戦中に 1 回だけ働くとする文。間はこのカードの名前。
const ONCE_PER_GAME: (&str, &str) = ("対戦中、自分の「", "」のこの効果は、1回しかはたらかない。");

/// 前の句の効果が、同じポケモンに何枚ついていても 1 枚ぶんだけ働くとする文。間はこのカードの名前。
const NOT_STACKED: (&str, &str) = ("この効果は、「", "」が何枚ついていても、重ならない。");

/// ポケモンだけが手札にもどることの注記。
const ONLY_POKEMON_NOTE: &str = "（ポケモン以外のカードは、すべてトラッシュする。）";

/// つけられるポケモンの注記の始まり。
const ATTACH_NOTE: &str = "（このカードが";

/// 読んでいる途中の特殊エネルギー。
#[derive(Default)]
struct EnergyReading {
    steps: Vec<Step>,
    def: SpecialEnergyDef,
}

impl EnergyReading {
    fn add(&mut self, sentence: &str, parts: EnergyParts) -> Result<(), Rejection> {
        let EnergyParts {
            provisions,
            attach_to,
            discarded_at_end_of_turn,
            hand_cost,
            attachable_as_prize,
            returned_when_discarded,
        } = parts;
        self.def.provisions.extend(provisions);
        self.def.discarded_at_end_of_turn =
            (self.def.discarded_at_end_of_turn).or(discarded_at_end_of_turn);
        self.def.hand_cost += hand_cost;
        self.def.attachable_as_prize |= attachable_as_prize;
        self.def.returned_when_discarded |= returned_when_discarded;
        if attach_to.is_some() {
            if self.def.attach_to.is_some() && self.def.attach_to != attach_to {
                return Err(rule(sentence, "つけられるポケモンが 2 つある"));
            }
            self.def.attach_to = attach_to;
        }
        Ok(())
    }
}

/// 起動の特性の「自分の手札を{n}枚トラッシュする。その後、〜」を、必ず `n` 枚払う形にし、使える条件を返す。
/// `n` 枚に足りなければ使えない（公式 Q&A のヨマワル「ひとだましんか」）。払うことも効果なので、
/// 「その後」で何も変わらなくても使える（同じくキュウコン、デンリュウ）。1 枚なら、選べるカードが無いだけで
/// 使えないので、そのままにする。
fn pay_in_full(effect: &mut Effect) -> Option<Cond> {
    let Effect::AndThen { first, .. } = effect else {
        return None;
    };
    let Effect::Seq(parts) = first.as_mut() else {
        return None;
    };
    let [
        Effect::ChooseCards {
            chooser: YOU,
            from,
            filter,
            selection,
            ..
        },
        Effect::MoveCards { .. },
    ] = parts.as_mut_slice()
    else {
        return None;
    };
    let Selection::Exactly(count) = &*selection else {
        return None;
    };
    if *from != phrase::hand_of(YOU) || !matches!(count, Expr::Const(2..)) {
        return None;
    }
    let count = count.clone();
    *selection = Selection::Between(count.clone(), count.clone());
    let held = Expr::CardsMatching {
        from: *from,
        filter: filter.clone(),
    };
    Some(Cond::Compare(held, Cmp::Ge, count))
}

/// 使う条件などを集めたもの。
#[derive(Default, Clone)]
struct Usage {
    limit: Option<AbilityLimit>,
    declared: Option<DeclaredWhen>,
    conditions: Vec<Cond>,
    cost: Option<UseCost>,
    first_turn: bool,
    ends_turn: bool,
    in_hand: bool,
    /// 終わりの文の「」に書かれた、この特性の名前。
    named: Option<String>,
}

impl Usage {
    fn add(&mut self, sentence: &str, parts: Vec<Part>) -> Result<(), Rejection> {
        for part in parts {
            match part {
                Part::Limit(limit) => self.limit = Some(limit),
                Part::Declared(when) => self.declared = Some(when),
                Part::When(cond) => self.conditions.push(cond),
                Part::Cost(cost) => {
                    if self.cost.replace(cost).is_some() {
                        return Err(rule(sentence, "コストが 2 つある"));
                    }
                }
                Part::FirstTurn => self.first_turn = true,
                Part::EndsTurn => self.ends_turn = true,
                Part::InHand => self.in_hand = true,
                Part::OncePerTurnByName(name) => self.named = Some(name),
            }
        }
        Ok(())
    }

    /// 使える条件。無ければ `None`。
    fn condition(&mut self) -> Option<Cond> {
        let mut conditions = std::mem::take(&mut self.conditions);
        match conditions.len() {
            0 | 1 => conditions.pop(),
            _ => Some(Cond::And(conditions)),
        }
    }

    fn into_use(mut self, effect: Effect) -> UseEffect {
        let effect = if self.ends_turn {
            Effect::seq([effect, Effect::EndTurn])
        } else {
            effect
        };
        let mut usage = UseEffect::new(effect);
        if let Some(cond) = self.condition() {
            usage = usage.when(cond);
        }
        if let Some(cost) = self.cost {
            usage = usage.cost(cost);
        }
        if self.first_turn {
            usage = usage.usable_on_first_turn();
        }
        usage
    }
}

/// 規則だけの単位。
fn framed(text: &str, rules: Vec<Rule>) -> Step {
    Step {
        text: text.to_owned(),
        rules,
        phrase: None,
    }
}

/// 値の無い、決まった文の規則。
fn fixed(key: &'static str) -> Rule {
    Rule::Frame(PhraseUse {
        scope: Scope::Clause,
        key,
        values: Vec::new(),
        card_names: Vec::new(),
    })
}

impl<T> UsageAssembly<T> {
    /// 効果文の全体の型で読んだ定義。
    fn whole(step: Step, definition: T) -> Self {
        Self {
            steps: vec![step],
            definition,
        }
    }

    fn describe(&self) -> String {
        let steps: Vec<String> = self.steps.iter().map(Step::describe).collect();
        steps.join(" ")
    }
}

/// 場にあるかぎり働く効果の、1 つの読み方。
type PassiveReading = Result<(Vec<Step>, Vec<Passive>), Rejection>;

/// 効果文 `text` の、すべての読み方のうち、読めたただ 1 つ。どれでも読めなければ、最初の読み方の理由。
fn only_reading<T>(
    text: &str,
    readings: Vec<Result<UsageAssembly<T>, Rejection>>,
) -> Result<UsageAssembly<T>, Rejection> {
    let mut read = Vec::new();
    let mut reason = None;
    for reading in readings {
        match reading {
            Ok(assembly) => read.push(assembly),
            Err(rejection) if rejection.is_double_definition() => return Err(rejection),
            Err(rejection) => reason = reason.or(Some(rejection)),
        }
    }
    if read.len() > 1 {
        return Err(Rejection::ReadTwice {
            text: text.to_owned(),
            readings: read.iter().map(UsageAssembly::describe).collect(),
        });
    }
    read.pop()
        .ok_or_else(|| reason.unwrap_or_else(|| Rejection::NoPhrase(text.to_owned())))
}

/// 使う条件などを決める文 `sentence` に当てはまった、ただ 1 つの型。
fn only_frame<T>(
    sentence: &str,
    mut frames: Vec<(T, Step)>,
) -> Result<Option<(T, Step)>, Rejection> {
    if frames.len() > 1 {
        return Err(Rejection::ReadTwice {
            text: sentence.to_owned(),
            readings: frames.iter().map(|(_, step)| step.describe()).collect(),
        });
    }
    Ok(frames.pop())
}

impl Assembler {
    /// 特性の効果文を組み立てる。`name` はその特性の名前。
    ///
    /// # Errors
    ///
    /// [`Assembler::attack`] と同じとき。
    pub fn ability(
        &self,
        text: &str,
        name: &str,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<Ability>, Rejection> {
        let text = normalize(text);
        let (body, note) = split_vstar_note(&text);
        let mut assembly = or_reworded(
            body,
            true,
            |text| {
                whole::read(
                    &self.whole_abilities,
                    text,
                    card,
                    UsageAssembly::whole,
                    || self.ability_by_sentence(text, name, card),
                )
            },
            |assembly| &mut assembly.steps,
        )?;
        let activated = assembly.definition.activated.as_ref();
        let limit = activated.map(|activated| activated.limit);
        if (limit == Some(AbilityLimit::VstarPower)) != note.is_some() {
            return Err(rule(&text, "VSTARパワーの注記と、使える回数が合わない"));
        }
        assembly.steps.extend(note);
        Ok(assembly)
    }

    fn ability_by_sentence(
        &self,
        text: &str,
        name: &str,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<Ability>, Rejection> {
        let units = split(text).ok_or(Rejection::Malformed)?;
        let Some((Unit::Sentence(first), rest)) = units.split_first() else {
            return Err(Rejection::Malformed);
        };
        let mut readings = Vec::new();
        match self.ability_frame(first, card) {
            Ok(Some((usage, step))) => {
                readings.push(self.used_ability(&usage, &step, rest, name, card));
            }
            Ok(None) => {}
            Err(rejection) => readings.push(Err(rejection)),
        }
        for (occasion, tail) in occasions(&ABILITY_OCCASIONS, first) {
            let read = self.trigger(occasion, tail, rest, &[], card);
            readings.push(read.map(|(steps, trigger)| UsageAssembly {
                steps,
                definition: triggered(trigger),
            }));
        }
        for read in self.passives(&self.usage.passives, first, rest, card) {
            readings.push(read.map(|(steps, list)| UsageAssembly {
                steps,
                definition: passives(list),
            }));
        }
        only_reading(text, readings)
    }

    /// トレーナーズの効果文を組み立てる。
    ///
    /// # Errors
    ///
    /// [`Assembler::attack`] と同じとき。
    pub fn trainer(
        &self,
        text: &str,
        kind: TrainerKind,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<TrainerText>, Rejection> {
        let assembly = or_reworded(
            &normalize(text),
            false,
            |text| {
                whole::read(
                    &self.whole_trainers,
                    text,
                    card,
                    UsageAssembly::whole,
                    || self.trainer_by_sentence(text, kind, card),
                )
            },
            |assembly| &mut assembly.steps,
        )?;
        if may_take_back_cost(&assembly.definition) {
            return Err(rule(text, TAKES_BACK_COST));
        }
        Ok(assembly)
    }

    fn trainer_by_sentence(
        &self,
        text: &str,
        kind: TrainerKind,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<TrainerText>, Rejection> {
        let units = split(text).ok_or(Rejection::Malformed)?;
        // 「このポケモン」は、特性かワザを持つポケモンだけを指す
        if text.contains("このポケモン") {
            return Err(rule(text, "トレーナーズに「このポケモン」がある"));
        }
        let Some((Unit::Sentence(first), rest)) = units.split_first() else {
            return Err(Rejection::Malformed);
        };
        let mut readings = Vec::new();
        match kind {
            TrainerKind::Item | TrainerKind::Supporter => {
                readings = self.played(&units, kind, card);
            }
            TrainerKind::Stadium => {
                if let Some(tail) = first.strip_prefix(STADIUM_USE) {
                    let usage = Usage::default();
                    let start = framed(STADIUM_USE, vec![fixed(STADIUM_USE)]);
                    readings.extend(self.used_stadium(&usage, &start, tail, rest, card));
                } else if let Some((head, tail)) = first.split_once(STADIUM_USE_WHEN)
                    && let Some((cond, used)) =
                        self.usage_words(&[]).condition(first, head, card)?
                {
                    let mut usage = Usage::default();
                    usage.conditions.push(cond);
                    let rules = vec![Rule::If(used), fixed(STADIUM_USE_WHEN)];
                    let start = framed(&format!("{head}{STADIUM_USE_WHEN}"), rules);
                    readings.extend(self.used_stadium(&usage, &start, tail, rest, card));
                }
                for read in self.passives(&self.usage.passives, first, rest, card) {
                    readings.push(read.and_then(|(steps, list)| {
                        if !list.iter().all(for_both_players) {
                            return Err(rule(first, "スタジアムの「自分」「相手」は扱わない"));
                        }
                        Ok(UsageAssembly {
                            steps,
                            definition: TrainerText::Passives(list),
                        })
                    }));
                }
            }
            TrainerKind::Tool => {
                for (occasion, tail) in occasions(&TOOL_OCCASIONS, first) {
                    let on_holder = [&self.usage.on_holder];
                    let read = self.trigger(occasion, tail, rest, &on_holder, card);
                    readings.push(read.map(|(steps, trigger)| UsageAssembly {
                        steps,
                        definition: TrainerText::Triggers(vec![trigger]),
                    }));
                }
                if let Some((holder, head, tail)) = knocked_out_holder(first) {
                    let occasion = Occasion {
                        text: "",
                        when: KNOCKED_OUT,
                        in_active: false,
                    };
                    let on_holder = [&self.usage.on_holder];
                    let read = self.trigger_on(&occasion, tail, rest, &on_holder, card);
                    readings.push(read.map(|(mut steps, mut trigger)| {
                        trigger.effect =
                            Effect::when(Cond::Matches(Target::This, holder), trigger.effect);
                        steps.insert(0, framed(head, vec![Rule::Note(head.to_owned())]));
                        UsageAssembly {
                            steps,
                            definition: TrainerText::Triggers(vec![trigger]),
                        }
                    }));
                }
                for read in self.passives(&self.usage.tool_passives, first, rest, card) {
                    readings.push(read.map(|(steps, list)| UsageAssembly {
                        steps,
                        definition: TrainerText::Passives(list),
                    }));
                }
            }
        }
        only_reading(text, readings)
    }

    /// 特殊エネルギーの効果文を組み立てる。`name` はそのカードの名前。
    ///
    /// # Errors
    ///
    /// [`Assembler::attack`] と同じとき。
    pub fn special_energy(
        &self,
        text: &str,
        name: &str,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<SpecialEnergyDef>, Rejection> {
        or_reworded(
            &normalize(text),
            false,
            |text| self.energy_by_sentence(text, name, card),
            |assembly| &mut assembly.steps,
        )
    }

    fn energy_by_sentence(
        &self,
        text: &str,
        name: &str,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<SpecialEnergyDef>, Rejection> {
        let units = split(text).ok_or(Rejection::Malformed)?;
        let mut made = EnergyReading::default();
        let mut rest = units.as_slice();
        while let Some((unit, tail)) = rest.split_first() {
            let sentence = match unit {
                Unit::Sentence(sentence) => sentence,
                // ほかのカードのワザも、いつもの手順で必要なエネルギーを確かめる。
                Unit::Note(note) if *note == COST_NOTE && made.def.passives.iter().any(borrows) => {
                    let steps = vec![Rule::Note((*note).to_owned())];
                    made.steps.push(framed(&format!("［{note}］"), steps));
                    rest = tail;
                    continue;
                }
                Unit::Note(_) => return Err(rule(text, "前の句に付けられない注記")),
            };
            if self.energy_sentence(&mut made, sentence, name, card)? {
                rest = tail;
                continue;
            }
            // 出来事の文は、残りの文まで含めて 1 つの効果にする。つけられるポケモンの注記は、出来事の文では
            // ないので先に読む
            let before_notes = made.steps.len();
            let mut tail = tail;
            while let Some((Unit::Sentence(note), before)) = tail.split_last()
                && note.starts_with(ATTACH_NOTE)
                && self.energy_sentence(&mut made, note, name, card)?
            {
                tail = before;
            }
            let (steps, trigger) = self.energy_trigger(sentence, tail, card)?;
            // 登録の鍵は、文に現れた順に並べる。
            let notes = made.steps.split_off(before_notes);
            made.steps.extend(steps);
            made.steps.extend(notes.into_iter().rev());
            made.def.triggers.push(trigger);
            rest = &[];
        }
        let always = made.def.provisions.first();
        if !always.is_some_and(|provision| provision.when.is_empty()) {
            return Err(rule(text, "いつも働くタイプと個数の文が最初に無い"));
        }
        Ok(UsageAssembly {
            steps: made.steps,
            definition: made.def,
        })
    }

    /// `sentence` が、働くタイプと個数などの文か、ついているあいだの効果の文なら、`made` に足して `true`。
    fn energy_sentence(
        &self,
        made: &mut EnergyReading,
        sentence: &str,
        name: &str,
        card: CardContext<'_>,
    ) -> Result<bool, Rejection> {
        let last = made.def.passives.last_mut();
        if sentence == KEPT_NOTE {
            if !last.is_some_and(|p| matches!(p.effect, ContinuousEffect::NoAttackEffects(_))) {
                return Err(rule(sentence, "前の句に付けられない注記"));
            }
            let note = vec![Rule::Note(sentence.to_owned())];
            made.steps.push(framed(sentence, note));
            return Ok(true);
        }
        if sentence == ONLY_POKEMON_NOTE
            && last
                .as_ref()
                .is_some_and(|p| matches!(p.effect, ContinuousEffect::KnockedOutToHand(_)))
        {
            let note = vec![Rule::Note(sentence.to_owned())];
            made.steps.push(framed(sentence, note));
            return Ok(true);
        }
        let (before, after) = NOT_STACKED;
        if let Some(named) = sentence
            .strip_prefix(before)
            .and_then(|tail| tail.strip_suffix(after))
        {
            let Some(passive) = last.filter(|_| named == normalize(name)) else {
                return Err(rule(
                    sentence,
                    "重ならない効果が前に無いか、「」がこのカードの名前ではない",
                ));
            };
            *passive = passive.clone().once();
            let note = vec![Rule::Note(sentence.to_owned())];
            made.steps.push(framed(sentence, note));
            return Ok(true);
        }
        let (before, after) = ONCE_PER_GAME;
        if let Some(named) = sentence
            .strip_prefix(before)
            .and_then(|tail| tail.strip_suffix(after))
        {
            if named != normalize(name) {
                return Err(rule(sentence, "「」がこのカードの名前ではない"));
            }
            let Some(Passive {
                effect: effect @ ContinuousEffect::PrizesTaken { .. },
                ..
            }) = last
            else {
                return Err(rule(sentence, "前の句に付けられない回数"));
            };
            if let ContinuousEffect::PrizesTaken { amount, when } = *effect {
                *effect = ContinuousEffect::PrizesTakenOncePerGame { amount, when };
            }
            let note = vec![Rule::Note(sentence.to_owned())];
            made.steps.push(framed(sentence, note));
            return Ok(true);
        }
        let parts = find(&self.usage.energies, sentence, sentence, card)?;
        let passives = find(&self.usage.energy_passives, sentence, sentence, card)?;
        let used = match (parts, passives) {
            (Some(_), Some(_)) => {
                return Err(Rejection::ReadTwice {
                    text: sentence.to_owned(),
                    readings: vec!["働くタイプと個数".to_owned(), "継続効果".to_owned()],
                });
            }
            (Some(matched), None) => {
                let parts = (matched.phrase.build)(&matched.bound)
                    .map_err(|error| unsupported(sentence, &error))?;
                made.add(sentence, parts)?;
                use_of(matched.phrase.key, &matched)
            }
            (None, Some(matched)) => {
                let passives = (matched.phrase.build)(&matched.bound)
                    .map_err(|error| unsupported(sentence, &error))?;
                made.def.passives.extend(passives);
                use_of(matched.phrase.key, &matched)
            }
            (None, None) => return Ok(false),
        };
        made.steps.push(Step {
            text: sentence.to_owned(),
            rules: Vec::new(),
            phrase: Some(used),
        });
        Ok(true)
    }

    /// 出来事に合わせて働く特殊エネルギーの効果。
    fn energy_trigger(
        &self,
        sentence: &str,
        rest: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Trigger), Rejection> {
        let mut occasions: Vec<(String, TriggerWhen)> = TOOL_OCCASIONS
            .iter()
            .filter(|occasion| !occasion.in_active)
            .map(|occasion| (occasion.text.to_owned(), occasion.when))
            .collect();
        occasions.push((
            "このカードを手札からベンチポケモンにつけたとき、".to_owned(),
            TriggerWhen::AttachedFromHand(AttachedTo::Bench),
        ));
        occasions.push((
            "このカードを手札からバトルポケモンにつけたとき、".to_owned(),
            TriggerWhen::AttachedFromHand(AttachedTo::Active),
        ));
        let mut holders = Vec::new();
        for (pokemon, of_type) in typed_pokemon() {
            let to = of_type.map_or(AttachedTo::Any, AttachedTo::OfType);
            if let Some(of_type) = of_type {
                holders.push((
                    format!(
                        "このカードをつけている{pokemon}が、バトル場で相手のポケモンからワザのダメージを受けたとき、"
                    ),
                    TriggerWhen::DamagedInActiveByOpponent,
                    Cond::Matches(Target::This, PokemonFilter::OfType(of_type)),
                ));
                holders.push((
                    format!(
                        "このカードをつけている{pokemon}が、バトル場で相手の「ポケモンEX」からワザのダメージを受けるたび、"
                    ),
                    TriggerWhen::DamagedInActiveByOpponent,
                    Cond::And(vec![
                        Cond::Matches(Target::This, PokemonFilter::OfType(of_type)),
                        Cond::Matches(Target::AttackUser, PokemonFilter::WithTag(CardTag::OldEx)),
                    ]),
                ));
            }
            occasions.push((
                format!("このカードを手札から{pokemon}につけたとき、"),
                TriggerWhen::AttachedFromHand(to),
            ));
            occasions.push((
                format!(
                    "このカードをつけている{pokemon}が使うワザの効果で、このカードがトラッシュされたなら、\
                     ワザのダメージや効果のあとに、"
                ),
                TriggerWhen::DiscardedByHoldersAttack(of_type),
            ));
        }
        // 「ポケモンV」は、VMAX と VSTAR も含む。2 枚ついていれば、それぞれが働く（公式 Q&A のリゲインエネルギー）。
        holders.push((
            "このカードをつけている「ポケモンV」を、手札から出したポケモンに進化させるたび、"
                .to_owned(),
            TriggerWhen::EvolvedFromHand(TriggerPokemon::This),
            Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::V)),
        ));
        let mut readings = Vec::new();
        occasions.extend(holders.iter().map(|(text, when, _)| (text.clone(), *when)));
        for (text, when) in occasions {
            let holder = holders.iter().find(|(holder, ..)| *holder == text);
            let Some(tail) = sentence.strip_prefix(text.as_str()) else {
                continue;
            };
            let occasion = Occasion {
                text: "",
                when,
                in_active: false,
            };
            let more = [&self.usage.on_holder, &self.usage.energy_phrases];
            let read = self.trigger_on(&occasion, tail, rest, &more, card);
            readings.push(read.map(|(mut steps, mut trigger)| {
                if let Some((.., holds)) = holder {
                    trigger.effect = Effect::when(holds.clone(), trigger.effect);
                }
                let note = vec![Rule::Note(text.clone())];
                steps.insert(0, framed(&text, note));
                UsageAssembly {
                    steps,
                    definition: trigger,
                }
            }));
        }
        if readings.is_empty() {
            return Err(Rejection::NoPhrase(sentence.to_owned()));
        }
        only_reading(sentence, readings).map(|read| (read.steps, read.definition))
    }

    /// 特性の始めの文が使える回数などを決めるなら、それと読み方。
    fn ability_frame(
        &self,
        sentence: &str,
        card: CardContext<'_>,
    ) -> Result<Option<(Usage, Step)>, Rejection> {
        let frames = &self.usage.ability_frames;
        let mut found = Vec::new();
        if let Some(matched) = find(frames, sentence, sentence, card)? {
            let used = Rule::Frame(use_of(matched.phrase.key, &matched));
            found.push((matched, None, vec![used]));
        }
        for (before, after) in CONDITIONED_FRAMES {
            let head = sentence
                .strip_prefix(before)
                .and_then(|tail| tail.strip_suffix(after)?.strip_suffix("なら、"));
            let Some(head) = head else {
                continue;
            };
            let whole = format!("{before}{after}");
            let Some(matched) = find(frames, sentence, &whole, card)? else {
                continue;
            };
            match self.usage_words(&[]).condition(sentence, head, card)? {
                Some((cond, used)) => {
                    let rules = vec![fixed(matched.phrase.key), Rule::If(used)];
                    found.push((matched, Some(cond), rules));
                }
                None if found.is_empty() => {
                    return Err(Rejection::NoPhrase(format!("{head}なら、")));
                }
                None => {}
            }
        }
        let frames = found.into_iter().map(|(matched, cond, rules)| {
            let parts = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(sentence, &error))?;
            let mut usage = Usage::default();
            usage.add(sentence, parts)?;
            usage.conditions.extend(cond);
            Ok((usage, framed(sentence, rules)))
        });
        only_frame(sentence, frames.collect::<Result<_, _>>()?)
    }

    /// 起動の特性と、宣言して使う特性。
    fn used_ability(
        &self,
        usage: &Usage,
        frame: &Step,
        rest: &[Unit<'_>],
        name: &str,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<Ability>, Rejection> {
        let mut readings = Vec::new();
        if let Some((Unit::Sentence(sentence), body)) = rest.split_last()
            && let Some(matched) = find(&self.usage.endings, sentence, sentence, card)?
        {
            let mut usage = usage.clone();
            let parts = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(sentence, &error))?;
            usage.add(sentence, parts)?;
            if let Some(named) = usage.named.take() {
                if named != normalize(name) {
                    return Err(rule(sentence, "「」がこの特性の名前ではない"));
                }
                match (usage.limit, usage.declared) {
                    // 1 匹ごとの「1回」もそれに含まれる。
                    (Some(AbilityLimit::OncePerTurn), None) => {
                        usage.limit = Some(AbilityLimit::OncePerTurnByName);
                    }
                    // 宣言して使う特性は回数を持たないので、条件で書く
                    (None, Some(_)) => {
                        let used = Cond::UsedAbilityNamed(YOU, name.to_owned());
                        usage.conditions.push(not(used));
                    }
                    _ => return Err(rule(sentence, "番に 1 回使う特性ではない")),
                }
            }
            let used = Rule::Frame(use_of(matched.phrase.key, &matched));
            let last = framed(sentence, vec![used]);
            readings.push(self.ability_effect(usage, frame, body, Some(last), card));
        }
        readings.push(self.ability_effect(usage.clone(), frame, rest, None, card));
        // 読み方が分かれるのは終わりの文
        let ending = match rest.last() {
            Some(Unit::Sentence(sentence)) => sentence,
            Some(Unit::Note(_)) | None => frame.text.as_str(),
        };
        only_reading(ending, readings)
    }

    /// `usage` で使い、`body` の効果を行う特性。`last` は終わりの文。
    fn ability_effect(
        &self,
        mut usage: Usage,
        frame: &Step,
        body: &[Unit<'_>],
        last: Option<Step>,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<Ability>, Rejection> {
        let (mut steps, mut effect) = self.effect(body, &[], card)?;
        steps.insert(0, frame.clone());
        steps.extend(last);
        if usage.limit.is_some() {
            usage.conditions.extend(pay_in_full(&mut effect));
        }
        let definition = match (usage.limit, usage.declared, usage.in_hand) {
            (None, None, true) => activated_in_hand(usage.into_use(effect)),
            (Some(limit), None, false) => activated_when(limit, usage.into_use(effect)),
            (None, Some(when), false) => {
                let made = Declared::new(when, effect);
                declared(match usage.condition() {
                    Some(cond) => made.when(cond),
                    None => made,
                })
            }
            (None, None, false)
            | (Some(_), Some(_), _)
            | (Some(_), _, true)
            | (_, Some(_), true) => {
                return Err(rule("", "特性の使い方が決まらない"));
            }
        };
        Ok(UsageAssembly { steps, definition })
    }

    /// グッズとサポート。始めの文を、条件やコストとして読む数を変えた読み方。多く読むものから並べる。
    fn played(
        &self,
        units: &[Unit<'_>],
        kind: TrainerKind,
        card: CardContext<'_>,
    ) -> Vec<Result<UsageAssembly<TrainerText>, Rejection>> {
        let mut usage = Usage::default();
        let mut frames = Vec::new();
        let mut readings = Vec::new();
        let mut body = units;
        loop {
            readings.push(self.play(usage.clone(), &frames, body, kind, card));
            let Some((Unit::Sentence(sentence), rest)) = body.split_first() else {
                break;
            };
            let added = self.trainer_frame(sentence, card).and_then(|frame| {
                let Some((parts, step)) = frame else {
                    return Ok(false);
                };
                usage.add(sentence, parts)?;
                frames.push(step);
                Ok(true)
            });
            match added {
                Ok(true) => body = rest,
                Ok(false) => break,
                Err(rejection) => {
                    readings.push(Err(rejection));
                    break;
                }
            }
        }
        readings.reverse();
        readings
    }

    fn play(
        &self,
        usage: Usage,
        frames: &[Step],
        body: &[Unit<'_>],
        kind: TrainerKind,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<TrainerText>, Rejection> {
        if usage.first_turn && kind != TrainerKind::Supporter {
            return Err(rule("", "先攻の最初の番に使えないのはサポートだけ"));
        }
        let (steps, effect) = self.effect(body, &[], card)?;
        Ok(UsageAssembly {
            steps: frames.iter().cloned().chain(steps).collect(),
            definition: usage.into_use(effect).into(),
        })
    }

    /// グッズとサポートの、使う条件かコストの文。
    fn trainer_frame(
        &self,
        sentence: &str,
        card: CardContext<'_>,
    ) -> Result<Option<(Vec<Part>, Step)>, Rejection> {
        let mut found = Vec::new();
        if let Some(matched) = find(&self.usage.trainer_frames, sentence, sentence, card)? {
            let parts = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(sentence, &error))?;
            let used = Rule::Frame(use_of(matched.phrase.key, &matched));
            found.push((parts, framed(sentence, vec![used])));
        }
        let (before, after) = ONLY_WHEN;
        let head = sentence
            .strip_prefix(before)
            .and_then(|tail| tail.strip_suffix(after));
        if let Some(head) = head {
            // 「3枚以下のとき」「どくのとき」と「多いとき」「いるとき」
            for head in [Some(head), head.strip_suffix('の')].into_iter().flatten() {
                let read = self.usage_words(&[]).condition(sentence, head, card)?;
                if let Some((cond, used)) = read {
                    let step = framed(sentence, vec![Rule::If(used)]);
                    found.push((vec![Part::When(cond)], step));
                }
            }
            if found.is_empty() {
                return Err(Rejection::NoPhrase(sentence.to_owned()));
            }
        }
        only_frame(sentence, found)
    }

    /// スタジアムの「おたがいのプレイヤーは、自分の番ごとに1回、〜してよい」。`tail` は「1回、」の
    /// あと、`start` はそこまでの読み方。始めをコストとして読む読み方と、読まない読み方を返す。
    fn used_stadium(
        &self,
        usage: &Usage,
        start: &Step,
        tail: &str,
        rest: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> Vec<Result<UsageAssembly<TrainerText>, Rejection>> {
        let mut readings = Vec::new();
        for (at, word) in tail.match_indices("なら、") {
            let (cost, clause) = tail.split_at(at.saturating_add(word.len()));
            let read = find(&self.usage.stadium_costs, tail, cost, card).and_then(|matched| {
                let matched = matched.ok_or_else(|| Rejection::NoPhrase(cost.to_owned()))?;
                let parts = (matched.phrase.build)(&matched.bound)
                    .map_err(|error| unsupported(tail, &error))?;
                let mut usage = usage.clone();
                usage.add(tail, parts)?;
                let used = Rule::Frame(use_of(matched.phrase.key, &matched));
                let start = [start.clone(), framed(cost, vec![used])];
                self.stadium_effect(usage, &start, clause, rest, card)
            });
            readings.push(read);
        }
        let start = [start.clone()];
        readings.push(self.stadium_effect(usage.clone(), &start, tail, rest, card));
        readings
    }

    /// `usage` で使うスタジアムの効果。`start` は、使う条件とコストの読み方。`clause` は「〜してよい。」の文。
    fn stadium_effect(
        &self,
        usage: Usage,
        start: &[Step],
        clause: &str,
        rest: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<TrainerText>, Rejection> {
        let done = MAY_DO.iter().find_map(|(may, does)| {
            let head = clause.strip_suffix(may)?;
            Some(format!("{head}{does}"))
        });
        let done = done.ok_or_else(|| Rejection::NoPhrase(clause.to_owned()))?;
        let mut body = vec![Unit::Sentence(done.as_str())];
        body.extend(rest);
        let (mut read, effect) = self.effect_from(State::of_stadium(), &body, &[], card)?;
        if let Some(step) = read.first_mut() {
            clause.clone_into(&mut step.text);
            step.rules.insert(0, Rule::MayDo);
        }
        let steps = start.iter().cloned().chain(read).collect();
        Ok(UsageAssembly {
            steps,
            definition: stadium_use(usage.into_use(effect)),
        })
    }

    /// 出来事に合わせて働く効果。`tail` は最初の文の、出来事のあと。
    fn trigger(
        &self,
        occasion: &Occasion,
        tail: &str,
        rest: &[Unit<'_>],
        more: &[&Matcher<Phrase>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Trigger), Rejection> {
        let (mut steps, trigger) = self.trigger_on(occasion, tail, rest, more, card)?;
        steps.insert(0, framed(occasion.text, vec![fixed(occasion.text)]));
        Ok((steps, trigger))
    }

    /// [`Assembler::trigger`] と同じだが、出来事の読み方は返さない。
    fn trigger_on(
        &self,
        occasion: &Occasion,
        tail: &str,
        rest: &[Unit<'_>],
        more: &[&Matcher<Phrase>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Trigger), Rejection> {
        let mut body = vec![Unit::Sentence(tail)];
        body.extend(rest);
        let mut tables = more.to_vec();
        match occasion.when {
            TriggerWhen::DamagedInActiveByOpponent
            | TriggerWhen::DamagedByOpponent
            | TriggerWhen::OwnDamagedInActiveByOpponent(_)
            | TriggerWhen::OwnNamedDamagedInActiveByOpponent(_)
            | TriggerWhen::KnockedOut { .. } => {
                tables.push(&self.usage.against_attacker);
            }
            TriggerWhen::Damaged
            | TriggerWhen::EnergyAttached(_)
            | TriggerWhen::AttachedFromHand(_)
            | TriggerWhen::DiscardedByHoldersAttack(_)
            | TriggerWhen::EndOfTurn(_)
            | TriggerWhen::OpponentsActiveBenched(_)
            | TriggerWhen::OpponentRetreated
            | TriggerWhen::DiscardedFromDeckByOpponent
            | TriggerWhen::BasicPutOnBench { .. }
            | TriggerWhen::EnergyAttachedFromHand(_)
            | TriggerWhen::EnergyOfAttachedFromHand(_)
            | TriggerWhen::BasicPlayedToBench
            | TriggerWhen::OwnActiveBenched
            | TriggerWhen::DiscardedFromHandByOpponent
            | TriggerWhen::DiscardedByOwnTrainer(_)
            | TriggerWhen::EvolvedFromHand(_)
            | TriggerWhen::StayedAsleep
            | TriggerWhen::Checkup => {}
        }
        let (steps, effect) = self.effect(&body, &tables, card)?;
        let effect = if occasion.in_active {
            Effect::when(Cond::IsActive(Target::This), effect)
        } else {
            effect
        };
        let when = occasion.when;
        Ok((steps, Trigger { when, effect }))
    }

    /// 場にあるかぎり働く効果。1 つの文と、その注記だけを読む。文の始めを、働く場所か条件として読む
    /// 読み方と、読まない読み方を返す。
    fn passives(
        &self,
        table: &Matcher<PassivePhrase>,
        first: &str,
        rest: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> Vec<PassiveReading> {
        let mut readings = Vec::new();
        for (text, build) in PLACES {
            if let Some(clause) = first.strip_prefix(text) {
                let place = Some((fixed(text), build()));
                readings.push(self.passive(table, first, place, clause, rest, card));
            }
        }
        for (at, word) in first.match_indices("なら、") {
            let (head, tail) = first.split_at(at);
            let clause = tail.strip_prefix(word).unwrap_or(tail);
            let read = find(&self.usage.whiles, first, head, card).and_then(|matched| {
                let matched =
                    matched.ok_or_else(|| Rejection::NoPhrase(format!("{head}{word}")))?;
                let condition = (matched.phrase.build)(&matched.bound)
                    .map_err(|error| unsupported(first, &error))?;
                let used = Rule::If(use_of(matched.phrase.key, &matched));
                self.passive(table, first, Some((used, condition)), clause, rest, card)
            });
            readings.push(read);
        }
        readings.push(self.passive(table, first, None, first, rest, card));
        readings
    }

    /// 働く条件が `place` の、`clause` の効果。
    fn passive(
        &self,
        table: &Matcher<PassivePhrase>,
        first: &str,
        place: Option<(Rule, PassiveCondition)>,
        clause: &str,
        rest: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> PassiveReading {
        let (rules, condition) = match place {
            Some((rule, condition)) => (vec![rule], condition),
            None => (Vec::new(), PassiveCondition::Always),
        };
        let matched = find(table, first, clause, card)?
            .ok_or_else(|| Rejection::NoPhrase(clause.to_owned()))?;
        let mut passives =
            (matched.phrase.build)(&matched.bound).map_err(|error| unsupported(first, &error))?;
        if condition != PassiveCondition::Always {
            for passive in &mut passives {
                if passive.condition != PassiveCondition::Always {
                    return Err(rule(first, "働く条件が 2 つある"));
                }
                passive.condition = condition;
            }
        }
        let mut steps = vec![Step {
            text: first.to_owned(),
            rules,
            phrase: Some(use_of(matched.phrase.key, &matched)),
        }];
        for unit in rest {
            let changes = |p: &Passive| matches!(p.effect, ContinuousEffect::WeaknessType(_));
            let weakens = |p: &Passive| {
                matches!(
                    p.effect,
                    ContinuousEffect::AttackCost(1..)
                        | ContinuousEffect::DamageDealt { amount: ..0, .. }
                )
            };
            let note = match unit {
                Unit::Sentence(note) => note,
                Unit::Note(note) => {
                    // ほかのカードのワザも、いつもの手順で必要なエネルギーを確かめる。
                    let fits = (*note == COST_NOTE && passives.iter().any(borrows))
                        || (*note == ability::WEAKNESS_NOTE && passives.iter().any(changes))
                        || (*note == xy::GEAR_NOTE && passives.iter().any(weakens));
                    if !fits {
                        return Err(rule(first, "前の句に付けられない注記"));
                    }
                    steps.push(framed(
                        &format!("［{note}］"),
                        vec![Rule::Note((*note).to_owned())],
                    ));
                    continue;
                }
            };
            let blocks_effects = passives
                .iter()
                .any(|p| matches!(p.effect, ContinuousEffect::NoAttackEffects(_)));
            let adds_types = |p: &Passive| p.effect == ContinuousEffect::AddTypesOfOwnBench;
            if ONCE_NOTES.contains(note) {
                passives = passives.into_iter().map(Passive::once).collect();
            } else if !(*note == KEPT_NOTE && blocks_effects
                || *note == TWICE_NOTE && passives.iter().any(attacks_twice)
                || *note == ability::BENCH_TYPES_NOTE && passives.iter().any(adds_types))
            {
                return Err(Rejection::NoPhrase((*note).to_owned()));
            }
            steps.push(framed(note, vec![Rule::Note((*note).to_owned())]));
        }
        Ok((steps, passives))
    }

    /// 残りの文を効果にする。`more` は、特性とトレーナーズの句の型に加えて当てはめる表。
    fn effect(
        &self,
        units: &[Unit<'_>],
        more: &[&Matcher<Phrase>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Effect), Rejection> {
        self.effect_from(State::of_usage(), units, more, card)
    }

    /// [`Assembler::effect`] と同じだが、`state` から読み始める。
    fn effect_from(
        &self,
        mut state: State,
        units: &[Unit<'_>],
        more: &[&Matcher<Phrase>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Effect), Rejection> {
        let mut phrases = more.to_vec();
        phrases.push(&self.usage.phrases);
        self.usage_words(&phrases).units(&mut state, units, card)?;
        state.finish_usage()
    }

    /// 特性とトレーナーズの文を読む表。
    fn usage_words<'a>(&'a self, phrases: &'a [&'a Matcher<Phrase>]) -> Words<'a> {
        Words {
            phrases,
            named: Some(&self.usage.named),
            conditions: &self.usage.conditions,
            named_conditions: Some(&self.usage.named_conditions),
            leads: self.leads(),
            after_then: &[AFTER_THEN, usage::AFTER_THEN],
            after: &[AFTER, usage::AFTER],
        }
    }
}

fn attacks_twice(passive: &Passive) -> bool {
    matches!(passive.effect, ContinuousEffect::AttackTwice { .. })
}

/// 「このカードをつけている{kind}が、〜きぜつしたとき、」の、種類で限ったポケモンと、文の始めと残り。種類の
/// 条件は 1 つに限る。
fn knocked_out_holder(sentence: &str) -> Option<(PokemonFilter, &str, &str)> {
    let (before, after) = KNOCKED_OUT_HOLDER;
    let (holder, tail) = sentence.strip_prefix(before)?.split_once(after)?;
    let head = sentence.strip_suffix(tail)?;
    let (_, filters) = slot::kinds()
        .into_iter()
        .find(|(label, _)| label == holder)?;
    if let [filter] = filters[..] {
        Some((filter, head, tail))
    } else {
        None
    }
}

/// `sentence` の始めの出来事と、残り。
fn occasions<'a>(
    occasions: &'a [Occasion],
    sentence: &'a str,
) -> impl Iterator<Item = (&'a Occasion, &'a str)> {
    occasions
        .iter()
        .filter_map(|occasion| Some((occasion, sentence.strip_prefix(occasion.text)?)))
}

/// ほかのカードのワザを使えるようにする効果か。
fn borrows(passive: &Passive) -> bool {
    matches!(passive.effect, ContinuousEffect::UseAttacksOf(_))
}

/// 「おたがいの」ポケモンが受けるか。
fn for_both_players(passive: &Passive) -> bool {
    match passive.recipients {
        Recipients::Field(FieldFilter { whose, .. })
        | Recipients::Players(whose)
        | Recipients::PlayersWith(whose, _) => whose == Whose::Both,
        Recipients::This => false,
    }
}

/// 同じ効果文を 2 通りに読める型を足すと、どちらかを黙って選ばずにエラーにすること。
#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrase::{Follow, Piece};
    use crate::whole::Whole;

    const FLAMIGO: ptcg_engine::CardId = ptcg_engine::CardId(70);

    const CONTEXT: CardContext<'static> = CardContext {
        card_of: &|name| (name == "カラミンゴ").then_some(FLAMIGO),
        attacks: &[],
    };

    const fn phrase(key: &'static str, follow: Follow) -> Phrase {
        Phrase {
            key,
            build: |_, _| Ok(Piece::Effect(Effect::FailAttack)),
            follow,
        }
    }

    const fn passive(key: &'static str) -> PassivePhrase {
        PassivePhrase {
            key,
            build: |_| {
                let everyone = Recipients::Players(Whose::Both);
                Ok(vec![Passive::new(everyone, ContinuousEffect::NoWeakness)])
            },
        }
    }

    /// 1 つの表に型を足した [`Assembler`]。
    fn with(add: impl FnOnce(&mut UsageTables)) -> Assembler {
        let mut assembler = Assembler::new().unwrap();
        add(&mut assembler.usage);
        assembler
    }

    fn with_phrases(more: &'static [Phrase]) -> Assembler {
        with(|tables| {
            tables.phrases = Matcher::of_tables(&[phrase::PHRASES, usage::PHRASES, more]).unwrap();
        })
    }

    /// `kind` のトレーナーズか、`None` なら特性の `text` を読んだ理由。読めれば `None`。
    fn read(assembler: &Assembler, kind: Option<TrainerKind>, text: &str) -> Option<Rejection> {
        match kind {
            None => assembler.ability(text, "テスト", CONTEXT).err(),
            Some(kind) => assembler.trainer(text, kind, CONTEXT).err(),
        }
    }

    /// `text` は足す前には読め、足したあとは定義が 2 つになる。
    fn assert_defined_twice(assembler: &Assembler, kind: Option<TrainerKind>, text: &str) {
        assert_eq!(read(&Assembler::new().unwrap(), kind, text), None, "{text}");
        let error = read(assembler, kind, text).unwrap_or_else(|| panic!("読めた：{text}"));
        assert!(error.is_double_definition(), "{text}: {error:?}");
        // 重なっている文を示す
        let (Rejection::Ambiguous { text: shown, .. }
        | Rejection::ReadTwice { text: shown, .. }
        | Rejection::DefinedTwice { text: shown, .. }) = &error
        else {
            panic!("{error:?}");
        };
        assert!(text.contains(shown.as_str()), "{error}");
    }

    #[test]
    fn a_phrase_that_an_ability_frame_can_also_read_is_an_error() {
        const FRAME: &[Frame] = &[Frame {
            key: "このポケモンに{type}エネルギーがついているなら、自分の番に1回使える。",
            build: |_| Ok(vec![Part::Limit(AbilityLimit::OncePerTurn)]),
        }];
        let frames = with(|tables| {
            tables.ability_frames = Matcher::of_tables(&[ABILITY_FRAMES, FRAME]).unwrap();
        });
        assert_defined_twice(
            &frames,
            None,
            "このポケモンに炎エネルギーがついているなら、自分の番に1回使える。自分の山札を1枚引く。",
        );

        const ENDING: &[Phrase] = &[phrase(
            "この特性は別の「{card_name}」を使った番は使えない。",
            Follow::Nothing,
        )];
        assert_defined_twice(
            &with_phrases(ENDING),
            None,
            "自分の番に1回使える。自分の山札を1枚引く。この特性は別の「テスト」を使った番は使えない。",
        );
    }

    #[test]
    fn a_passive_that_the_start_of_a_text_can_also_read_is_an_error() {
        const MORE: &[PassivePhrase] = &[
            passive(
                "このポケモンがいるかぎり、ポケモンチェックのたび、相手のバトルポケモンにダメカンを{n}個のせる。",
            ),
            passive("このポケモンがバトル場にいるかぎり、相手は手札からグッズを出して使えない。"),
            passive(
                "このポケモンに{type}エネルギーがついているなら、このポケモンの最大HPは「＋{n}」される。",
            ),
            passive("おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を{n}枚引いてよい。"),
        ];
        let assembler = with(|tables| {
            tables.passives = Matcher::of_tables(&[PASSIVES, MORE]).unwrap();
        });
        for (kind, text) in [
            (
                None,
                "このポケモンがいるかぎり、ポケモンチェックのたび、相手のバトルポケモンにダメカンを1個のせる。",
            ),
            (
                None,
                "このポケモンがバトル場にいるかぎり、相手は手札からグッズを出して使えない。",
            ),
            (
                None,
                "このポケモンに炎エネルギーがついているなら、このポケモンの最大HPは「＋50」される。",
            ),
            (
                Some(TrainerKind::Stadium),
                "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を1枚引いてよい。",
            ),
        ] {
            assert_defined_twice(&assembler, kind, text);
        }

        const TOOL: &[PassivePhrase] = &[passive(
            "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を{n}枚引く。",
        )];
        let assembler = with(|tables| {
            tables.tool_passives = Matcher::of_tables(&[TOOL_PASSIVES, TOOL]).unwrap();
        });
        assert_defined_twice(
            &assembler,
            Some(TrainerKind::Tool),
            "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を1枚引く。",
        );
    }

    #[test]
    fn a_phrase_that_a_trainer_frame_can_also_read_is_an_error() {
        const MORE: &[Phrase] = &[
            phrase(
                "このカードは、自分の手札を{n}枚トラッシュしなければ使えない。",
                Follow::Nothing,
            ),
            phrase(
                "自分の手札を{n}枚トラッシュするなら、自分の山札を{n}枚引く。",
                Follow::Nothing,
            ),
        ];
        let phrases = with_phrases(MORE);
        assert_defined_twice(
            &phrases,
            Some(TrainerKind::Item),
            "このカードは、自分の手札を2枚トラッシュしなければ使えない。自分の山札を1枚引く。",
        );
        assert_defined_twice(
            &phrases,
            Some(TrainerKind::Stadium),
            "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を1枚トラッシュするなら、自分の山札を1枚引いてよい。",
        );

        const FRAME: &[Frame] = &[Frame {
            key: "このカードは、相手のサイドの残り枚数が{n}枚以下のときにしか使えない。",
            build: |_| Ok(vec![Part::FirstTurn]),
        }];
        let frames = with(|tables| {
            tables.trainer_frames = Matcher::of_tables(&[TRAINER_FRAMES, FRAME]).unwrap();
        });
        assert_defined_twice(
            &frames,
            Some(TrainerKind::Supporter),
            "このカードは、相手のサイドの残り枚数が2枚以下のときにしか使えない。自分の山札を1枚引く。",
        );
    }

    /// 名前のカードを選ぶ型とほかの句の型も、優先順位を付けずに比べる。種類の言葉は名前と読まない。
    #[test]
    fn a_named_card_is_read_by_one_phrase_only() {
        const MORE: &[Phrase] = &[phrase(
            "自分の山札から「カラミンゴ」を{n}枚選び、相手に見せて、手札に加える。",
            Follow::Shuffle,
        )];
        let named = "自分の番に1回使える。自分の山札から「カラミンゴ」を1枚選び、相手に見せて、手札に加える。そして山札を切る。";
        assert_defined_twice(&with_phrases(MORE), None, named);
        let kind = named.replace("カラミンゴ", "基本草エネルギー");
        let assembly = Assembler::new()
            .unwrap()
            .ability(&kind, "テスト", CONTEXT)
            .unwrap();
        let phrase = assembly.steps[1].phrase.as_ref().unwrap();
        assert_eq!(phrase.values, ["1", "「基本草エネルギー」"]);
    }

    #[test]
    fn a_whole_text_that_sentences_can_also_read_is_an_error() {
        const ABILITY: &[Whole<Ability>] = &[Whole {
            key: "このポケモンは特殊状態にならない。",
            build: |_, _| Ok(Ability::default()),
        }];
        const TRAINER: &[Whole<TrainerText>] = &[Whole {
            key: "自分の山札を{n}枚引く。",
            build: |_, _| Ok(TrainerText::Passives(Vec::new())),
        }];
        let assembler = Assembler {
            whole_abilities: Matcher::new(ABILITY).unwrap(),
            whole_trainers: Matcher::new(TRAINER).unwrap(),
            ..with(|_| {})
        };
        assert_defined_twice(&assembler, None, "このポケモンは特殊状態にならない。");
        let supporter = Some(TrainerKind::Supporter);
        assert_defined_twice(&assembler, supporter, "自分の山札を2枚引く。");
    }
}
