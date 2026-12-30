//! 組み立てだけが使う型の変数（`{who}`、`{cards}`、`{count}` など）と、その決まった言い回し
//! （docs/design-cards.md 10.3、10.4）。
//!
//! `{n}`、`{type}`、`{condition}`、`{card_name}` は登録の鍵と同じ照合
//! （[`ptcg_cards::parts::Template`]）で読む。ここの変数は、句の型を言い回しごとの型に展開して
//! から同じ照合にかけるので、表に無い言い回しには当てはまらない。

use std::sync::LazyLock;

use ptcg_cards::parts::{Params, normalize};
use ptcg_cards::{NAME_PARTS, OWNERS, SKILL_NAMES, name_part_id, owner_id, skill_name_id};
use ptcg_engine::{
    AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cond, Effect, EnergyFilter,
    EnergyType, Expr, FieldFilter, Flips, NamePartId, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, RetreatCost, Selection, Skill, SpecialCondition, Stage, Target, TrainerKind,
    Var,
};

use crate::phrase::BuildError;

mod black_white;
mod usage;
mod xy;

/// `{who}`：ポケモンの指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Who {
    /// 選ばずに決まるポケモン（「このポケモン」「相手のベンチポケモン全員」）。
    Fixed(Target),
    /// 自分が 1 匹選ぶポケモン（「相手のポケモン1匹」）。
    ChooseOne(PokemonGroup),
}

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// `{who}` の言い回し。
const WHO: [(&str, Who); 12] = [
    ("このポケモン", Who::Fixed(Target::This)),
    ("相手のバトルポケモン", Who::Fixed(Target::Active(OPPONENT))),
    ("自分のバトルポケモン", Who::Fixed(Target::Active(YOU))),
    (
        "相手のベンチポケモン全員",
        Who::Fixed(Target::Bench(OPPONENT)),
    ),
    ("自分のベンチポケモン全員", Who::Fixed(Target::Bench(YOU))),
    ("相手のポケモン全員", Who::Fixed(Target::Field(OPPONENT))),
    ("自分のポケモン全員", Who::Fixed(Target::Field(YOU))),
    ("おたがいのポケモン全員", Who::Fixed(Target::BothFields)),
    (
        "相手のポケモン1匹",
        Who::ChooseOne(PokemonGroup::Field(OPPONENT)),
    ),
    (
        "相手のベンチポケモン1匹",
        Who::ChooseOne(PokemonGroup::Bench(OPPONENT)),
    ),
    (
        "自分のポケモン1匹",
        Who::ChooseOne(PokemonGroup::Field(YOU)),
    ),
    (
        "自分のベンチポケモン1匹",
        Who::ChooseOne(PokemonGroup::Bench(YOU)),
    ),
];

impl Who {
    /// 選ばずに決まるポケモンなら、その対象。
    pub(crate) fn fixed(self) -> Option<Target> {
        match self {
            Who::Fixed(target) => Some(target),
            Who::ChooseOne(_) => None,
        }
    }

    /// 2 匹以上になりうる指定か（「全員」）。
    pub(crate) fn is_group(self) -> bool {
        match self {
            Who::Fixed(
                Target::Bench(_)
                | Target::Field(_)
                | Target::BothFields
                | Target::FieldExceptThis(_),
            ) => true,
            Who::Fixed(
                Target::This
                | Target::Active(_)
                | Target::Chosen(_)
                | Target::AttackUser
                | Target::EventPokemon,
            )
            | Who::ChooseOne(_) => false,
        }
    }

    /// 効果の対象にする。選ぶ指定なら、`filter` を満たすポケモンを 1 匹選ぶ命令と、選んだ
    /// ポケモンの対象を返す。
    pub(crate) fn resolve(self, filter: PokemonFilter, store: Var) -> (Option<Effect>, Target) {
        match self {
            Who::Fixed(target) => (None, target),
            Who::ChooseOne(from) => (
                Some(Effect::ChoosePokemon {
                    chooser: YOU,
                    from,
                    filter,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store,
                }),
                Target::Chosen(store),
            ),
        }
    }
}

/// `{type}` の表記。登録の鍵の型と同じ。
pub(crate) const TYPES: [(&str, EnergyType); 11] = [
    ("草", EnergyType::Grass),
    ("炎", EnergyType::Fire),
    ("水", EnergyType::Water),
    ("雷", EnergyType::Lightning),
    ("超", EnergyType::Psychic),
    ("闘", EnergyType::Fighting),
    ("悪", EnergyType::Darkness),
    ("鋼", EnergyType::Metal),
    ("ドラゴン", EnergyType::Dragon),
    ("フェアリー", EnergyType::Fairy),
    ("無色", EnergyType::Colorless),
];

/// 基本エネルギーのあるタイプ。
const BASIC_ENERGY_TYPES: [&str; 9] =
    ["草", "炎", "水", "雷", "超", "闘", "悪", "鋼", "フェアリー"];

/// 基本エネルギーと特殊エネルギー。
pub(crate) fn any_energy() -> CardFilter {
    CardFilter::Not(Box::new(CardFilter::Pokemon.or(CardFilter::AnyTrainer)))
}

/// 特殊エネルギー。
pub(crate) fn special_energy() -> CardFilter {
    any_energy().except(CardFilter::BasicEnergy)
}

/// `{energy_kind}`：ポケモンについているエネルギーの種類（「炎エネルギー」）。
fn energy_kinds() -> Vec<(String, CardFilter)> {
    let mut kinds = vec![
        ("基本エネルギー".to_owned(), CardFilter::BasicEnergy),
        ("特殊エネルギー".to_owned(), special_energy()),
    ];
    for (label, t) in TYPES {
        kinds.push((format!("{label}エネルギー"), CardFilter::EnergyOf(t)));
        if BASIC_ENERGY_TYPES.contains(&label) {
            let basic = CardFilter::BasicEnergyOf(t);
            kinds.push((format!("基本{label}エネルギー"), basic));
        }
    }
    kinds
}

/// `{energy}`：[`energy_kinds`] に、種類を問わない「エネルギー」を足したもの。ついているカードから
/// 選ぶので、条件は付けない。
fn energies() -> Vec<(String, CardFilter)> {
    let mut energies = vec![("エネルギー".to_owned(), CardFilter::Any)];
    energies.extend(energy_kinds());
    energies
}

/// 効果文が「」で指すポケモンのまとまりと、そのタグ（「「ロケット団のポケモン」」「「古代」のポケモン」）。
pub(crate) fn groups() -> Vec<(String, CardTag)> {
    let owners = OWNERS.into_iter().filter_map(|owner| {
        let tag = CardTag::OwnedBy(owner_id(owner)?);
        Some((format!("「{owner}のポケモン」"), tag))
    });
    let printed = [
        ("「古代」のポケモン", CardTag::Ancient),
        ("「未来」のポケモン", CardTag::Future),
        ("「ポケモンV」", CardTag::V),
        ("「ポケモンex・V」", CardTag::ExOrV),
        ("「ポケモンV・GX」", CardTag::VOrGx),
        ("「ポケモンGX」", CardTag::Gx),
        ("「ポケモンGX・EX」", CardTag::GxOrOldEx),
        ("「ウルトラビースト」", CardTag::UltraBeast),
        ("「TAG TEAM」のポケモン", CardTag::TagTeam),
        ("TAG TEAMのポケモン", CardTag::TagTeam),
        ("「ポケモンVMAX」", CardTag::VMax),
        ("「ポケモンVSTAR」", CardTag::VStar),
        ("「いちげき」のポケモン", CardTag::SingleStrike),
        ("「れんげき」のポケモン", CardTag::RapidStrike),
        ("「フュージョン」のポケモン", CardTag::FusionStrike),
    ];
    owners
        .chain(printed.map(|(label, tag)| (label.to_owned(), tag)))
        .chain(black_white::GROUPS.map(|(label, tag)| (label.to_owned(), tag)))
        .chain(xy::groups())
        .collect()
}

/// 「、名前に「●●」とつく」の、言葉ごとの言い回し。場所を指す言葉のあとに続くので「、」から始まる。
fn name_parts() -> impl Iterator<Item = (String, NamePartId)> {
    NAME_PARTS
        .into_iter()
        .filter_map(|part| Some((format!("、名前に「{part}」とつく"), name_part_id(part)?)))
}

/// 効果文が名前で指すワザと特性の、「ワザ「●●」を持つ」「特性「●●」を持つ」。
pub(crate) fn skills() -> impl Iterator<Item = (String, Skill)> {
    SKILL_NAMES.into_iter().flat_map(|name| {
        let id = skill_name_id(name);
        let attack = id.map(|id| (format!("ワザ「{name}」を持つ"), Skill::Attack(id)));
        let ability = id.map(|id| (format!("特性「{name}」を持つ"), Skill::Ability(id)));
        attack.into_iter().chain(ability)
    })
}

/// 「（「ポケモンGX・EX」をのぞく）」
const NO_GX: &str = "（「ポケモンGX・EX」をのぞく）";

/// 「たねポケモン（「ポケモンGX」をのぞく）」
fn basic_except_gx() -> PokemonFilter {
    traits(PokemonTraits {
        stage: Some(Stage::Basic),
        except_tag: Some(CardTag::Gx),
        ..PokemonTraits::default()
    })
}

/// 条件をすべて満たすポケモン。
pub(crate) fn traits(traits: PokemonTraits) -> PokemonFilter {
    PokemonFilter::AllOf(traits)
}

/// `{held}`：場のポケモンについているエネルギーか「ポケモンのどうぐ」、手札のカード（「このポケモンについている
/// 炎エネルギー」「自分の手札から基本エネルギー」）。
fn held() -> Vec<(String, Held)> {
    let mut held = Vec::new();
    for (place, target) in [
        ("このポケモン", Target::This),
        ("自分の場のポケモン", Target::Field(YOU)),
        ("自分のベンチポケモン", Target::Bench(YOU)),
    ] {
        for (label, filter) in energies() {
            held.push((
                format!("{place}についている{label}"),
                Held {
                    from: CardSource::Attached(target),
                    filter,
                },
            ));
        }
    }
    held.push((
        "自分の場のポケモンについている「ポケモンのどうぐ」".to_owned(),
        Held {
            from: CardSource::Tools(Target::Field(YOU)),
            filter: CardFilter::Any,
        },
    ));
    for (label, filter) in cards() {
        held.push((
            format!("自分の手札から{label}"),
            Held {
                from: CardSource::Zone {
                    player: YOU,
                    zone: CardZone::Hand,
                },
                filter,
            },
        ));
    }
    held
}

/// `{kind}`：ポケモンの種類（「進化ポケモン」「「ポケモンex」」）。どれか 1 つを満たせばよい条件の
/// 一覧で、条件は互いに重ならない。
pub(crate) fn kinds() -> Vec<(String, Vec<PokemonFilter>)> {
    let stage = PokemonFilter::OfStage;
    let mut kinds: Vec<(String, Vec<PokemonFilter>)> = [
        ("「ポケモンex」", vec![PokemonFilter::WithTag(CardTag::Ex)]),
        (
            "「メガシンカex」",
            vec![PokemonFilter::WithTag(CardTag::MegaEx)],
        ),
        (
            "「テラスタル」のポケモン",
            vec![PokemonFilter::WithTag(CardTag::Terastal)],
        ),
        (
            "特性を持つポケモン",
            vec![traits(PokemonTraits {
                with_ability: true,
                ..PokemonTraits::default()
            })],
        ),
        ("ダメカンがのっているポケモン", vec![PokemonFilter::Damaged]),
        (
            "ポケモン（「ルールを持つポケモン」をのぞく）",
            vec![traits(PokemonTraits {
                except_tag: Some(CardTag::RuleBox),
                ..PokemonTraits::default()
            })],
        ),
        ("たねポケモン", vec![stage(Stage::Basic)]),
        ("1進化ポケモン", vec![stage(Stage::Stage1)]),
        ("2進化ポケモン", vec![stage(Stage::Stage2)]),
        ("進化ポケモン", Stage::EVOLVED.map(stage).to_vec()),
        (
            "たねポケモン（「ポケモンGX」をのぞく）",
            vec![basic_except_gx()],
        ),
    ]
    .into_iter()
    .map(|(label, filters)| (label.to_owned(), filters))
    .collect();
    for (label, t) in TYPES {
        kinds.push((format!("{label}ポケモン"), vec![PokemonFilter::OfType(t)]));
        let of_type = PokemonTraits {
            energy_type: Some(t),
            ..PokemonTraits::default()
        };
        kinds.push((
            format!("{label}タイプの進化ポケモン"),
            vec![PokemonFilter::EvolvedOfType(t)],
        ));
        for (kind, traits) in [
            (
                "たねポケモン",
                PokemonTraits {
                    stage: Some(Stage::Basic),
                    ..of_type
                },
            ),
            (
                "2進化ポケモン",
                PokemonTraits {
                    stage: Some(Stage::Stage2),
                    ..of_type
                },
            ),
            (
                "「メガシンカex」",
                PokemonTraits {
                    tag: Some(CardTag::MegaEx),
                    ..of_type
                },
            ),
        ] {
            kinds.push((
                format!("{label}タイプの{kind}"),
                vec![PokemonFilter::AllOf(traits)],
            ));
        }
        kinds.push((
            format!("{label}エネルギーがついているポケモン"),
            vec![with_energy(t)],
        ));
    }
    let no_gx = traits(PokemonTraits {
        except_tag: Some(CardTag::GxOrOldEx),
        ..PokemonTraits::default()
    });
    kinds.push((format!("ポケモン{NO_GX}"), vec![no_gx]));
    for (label, tag) in groups() {
        kinds.push((label, vec![PokemonFilter::WithTag(tag)]));
    }
    for (named, part) in name_parts() {
        kinds.push((
            format!("{named}ポケモン"),
            vec![PokemonFilter::NameContains(part)],
        ));
    }
    // 場所を指す言葉のあとに続くので、「、」から始まる
    for (having, skill) in skills() {
        kinds.push((
            format!("、{having}ポケモン"),
            vec![PokemonFilter::WithSkill(skill)],
        ));
    }
    kinds
}

/// このタイプのエネルギーがついているポケモン。
fn with_energy(energy_type: EnergyType) -> PokemonFilter {
    traits(PokemonTraits {
        energy: Some(EnergyFilter::AtLeast {
            energy_type,
            count: 1,
        }),
        ..PokemonTraits::default()
    })
}

/// `from` のポケモンのうち、`kind` のものの数。
pub(crate) fn count_kind(from: PokemonGroup, kind: &[PokemonFilter]) -> Expr {
    kind.iter()
        .map(|&filter| Expr::PokemonMatching { from, filter })
        .reduce(|a, b| Expr::Add(Box::new(a), Box::new(b)))
        .unwrap_or(Expr::Const(0))
}

/// `from` に、`kind` のポケモンがいる。
pub(crate) fn has_kind(from: PokemonGroup, kind: &[PokemonFilter]) -> Cond {
    let mut conds: Vec<Cond> = kind
        .iter()
        .map(|&filter| Cond::has_pokemon(from, filter))
        .collect();
    match (conds.len(), conds.pop()) {
        (1, Some(cond)) => cond,
        (_, last) => {
            conds.extend(last);
            Cond::Or(conds)
        }
    }
}

/// `{coins}`：コインの投げ方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Coins {
    /// 「コインを{n}回投げ、」。回数は句の型の最初の `{n}`。
    Times,
    /// 「ウラが出るまでコインを投げ、」
    UntilTails,
}

/// `{coins}` の言い回し。
const COINS: [(&str, Coins); 2] = [
    ("コインを{n}回投げ、", Coins::Times),
    ("ウラが出るまでコインを投げ、", Coins::UntilTails),
];

impl Coins {
    pub(crate) fn flips(self, p: &Params) -> Result<Flips, BuildError> {
        Ok(match self {
            Coins::Times => Flips::Times(Expr::Const(p.n(0)?)),
            Coins::UntilTails => Flips::UntilTails,
        })
    }
}

/// `{mine}`：つける先に選ぶ、自分のポケモン。
const MINE: [(&str, PokemonGroup); 2] = [
    ("ベンチポケモン", PokemonGroup::Bench(YOU)),
    ("自分のポケモン", PokemonGroup::Field(YOU)),
];

/// `{pile}`：山札のほかの、カードを選ぶ領域。
const PILES: [(&str, CardZone); 2] = [
    ("自分のトラッシュ", CardZone::Discard),
    ("自分の手札", CardZone::Hand),
];

/// 名前に含まれる言葉 `part`。
pub(crate) fn name_part(part: &'static str) -> Result<NamePartId, BuildError> {
    name_part_id(part).ok_or(BuildError::Unsupported("一覧に無い、名前に含まれる言葉"))
}

/// 進化ポケモン。
pub(crate) fn evolved() -> CardFilter {
    CardFilter::AnyOf(Stage::EVOLVED.map(CardFilter::PokemonOfStage).to_vec())
}

fn basic_of(t: EnergyType) -> CardFilter {
    CardFilter::BasicPokemon.and(CardFilter::PokemonOfType(t))
}

fn supporter_of(tag: CardTag) -> CardFilter {
    CardFilter::Trainer(TrainerKind::Supporter).and(CardFilter::WithTag(tag))
}

/// 「（「ルールを持つポケモン」をのぞく）」
fn without_rule(filter: CardFilter) -> CardFilter {
    filter.except(CardFilter::PokemonWithTag(CardTag::RuleBox))
}

/// `{cards}`：選ぶカードの種類（「たねポケモン」「「基本水エネルギー」」）。
pub(crate) fn cards() -> Vec<(String, CardFilter)> {
    let mut cards: Vec<(String, CardFilter)> = [
        ("ポケモン", CardFilter::Pokemon),
        ("たねポケモン", CardFilter::BasicPokemon),
        ("1進化ポケモン", CardFilter::PokemonOfStage(Stage::Stage1)),
        ("2進化ポケモン", CardFilter::PokemonOfStage(Stage::Stage2)),
        ("基本エネルギー", CardFilter::BasicEnergy),
        ("サポート", CardFilter::Trainer(TrainerKind::Supporter)),
        ("グッズ", CardFilter::Trainer(TrainerKind::Item)),
        ("スタジアム", CardFilter::Trainer(TrainerKind::Stadium)),
        ("ポケモンのどうぐ", CardFilter::Trainer(TrainerKind::Tool)),
        (
            "「ポケモンのどうぐ」",
            CardFilter::Trainer(TrainerKind::Tool),
        ),
        ("エネルギー", any_energy()),
        ("特殊エネルギー", special_energy()),
        ("トレーナーズ", CardFilter::AnyTrainer),
        ("進化ポケモン", evolved()),
        (
            "ポケモン（「ルールを持つポケモン」をのぞく）",
            without_rule(CardFilter::Pokemon),
        ),
        (
            "たねポケモン（「ルールを持つポケモン」をのぞく）",
            without_rule(CardFilter::BasicPokemon),
        ),
        ("「ポケモンex」", CardFilter::PokemonWithTag(CardTag::Ex)),
        (
            "「メガシンカex」",
            CardFilter::PokemonWithTag(CardTag::MegaEx),
        ),
        (
            "「テラスタル」のポケモン",
            CardFilter::PokemonWithTag(CardTag::Terastal),
        ),
        (
            "ポケモンまたは基本エネルギー",
            CardFilter::Pokemon.or(CardFilter::BasicEnergy),
        ),
        (
            "ポケモンまたはエネルギー",
            CardFilter::Pokemon.or(any_energy()),
        ),
        ("好きなカード", CardFilter::Any),
        (
            "「TAG TEAM」のカード",
            CardFilter::WithTag(CardTag::TagTeam),
        ),
        ("「TAG TEAM」のサポート", supporter_of(CardTag::TagTeam)),
        // 場所を指す言葉のあとに続くので、「、」から始まる
        (
            "、それぞれちがうタイプのたねポケモン",
            CardFilter::BasicPokemon.and(CardFilter::DifferentTypeFromPicked),
        ),
        (
            "、それぞれちがう名前の「ポケモンGX」",
            CardFilter::PokemonWithTag(CardTag::Gx).and(CardFilter::DifferentNameFromPicked),
        ),
        (
            "、それぞれちがうタイプの基本エネルギー",
            CardFilter::BasicEnergy.and(CardFilter::DifferentTypeFromPicked),
        ),
        (
            "、それぞれちがうタイプのポケモン",
            CardFilter::Pokemon.and(CardFilter::DifferentTypeFromPicked),
        ),
        ("「古代」のカード", CardFilter::WithTag(CardTag::Ancient)),
        ("「未来」のカード", CardFilter::WithTag(CardTag::Future)),
        ("「古代」のサポート", supporter_of(CardTag::Ancient)),
        ("「未来」のサポート", supporter_of(CardTag::Future)),
        (
            "進化ポケモン（「ルールを持つポケモン」をのぞく）",
            without_rule(evolved()),
        ),
        (
            "、にげるためのエネルギーがないポケモン",
            CardFilter::RetreatCostIs(RetreatCost(0)),
        ),
        (
            "「ポケモンのどうぐ」「スタジアム」「特殊エネルギー」",
            CardFilter::AnyOf(vec![
                CardFilter::Trainer(TrainerKind::Tool),
                CardFilter::Trainer(TrainerKind::Stadium),
                special_energy(),
            ]),
        ),
        (
            "雷またはドラゴンタイプのたねポケモン",
            CardFilter::BasicPokemon.and(
                CardFilter::PokemonOfType(EnergyType::Lightning)
                    .or(CardFilter::PokemonOfType(EnergyType::Dragon)),
            ),
        ),
    ]
    .into_iter()
    .map(|(label, filter)| (label.to_owned(), filter))
    .collect();
    for cost in 1..=4 {
        cards.push((
            format!("にげるためのエネルギーが{cost}個のポケモン"),
            CardFilter::RetreatCostIs(RetreatCost(cost)),
        ));
    }
    for (label, t) in TYPES {
        cards.push((format!("{label}ポケモン"), CardFilter::PokemonOfType(t)));
        cards.push((format!("{label}エネルギー"), CardFilter::EnergyOf(t)));
        cards.push((format!("{label}タイプのたねポケモン"), basic_of(t)));
        cards.push((
            format!("{label}タイプのたねポケモンまたは{label}エネルギー"),
            basic_of(t).or(CardFilter::EnergyOf(t)),
        ));
        cards.push((
            format!("{label}タイプの進化ポケモン"),
            evolved().and(CardFilter::PokemonOfType(t)),
        ));
        cards.push((
            format!("{label}タイプの「ポケモンGX・EX」"),
            CardFilter::PokemonOfType(t).and(CardFilter::PokemonWithTag(CardTag::GxOrOldEx)),
        ));
        for (other, o) in TYPES.into_iter().filter(|&(other, _)| other != label) {
            let either = CardFilter::PokemonOfType(t).or(CardFilter::PokemonOfType(o));
            cards.push((format!("{label}または{other}ポケモン"), either.clone()));
            // 雷とドラゴンの組は、上の表にある
            if (label, other) != ("雷", "ドラゴン") {
                cards.push((
                    format!("{label}または{other}タイプのたねポケモン"),
                    CardFilter::BasicPokemon.and(either),
                ));
            }
        }
    }
    cards.push((
        format!("ポケモン{NO_GX}"),
        CardFilter::Pokemon.except(CardFilter::PokemonWithTag(CardTag::GxOrOldEx)),
    ));
    cards.push((
        "（プリズムスター）のカード".to_owned(),
        CardFilter::WithTag(CardTag::PrismStar),
    ));
    for (style, tag) in [
        ("「いちげき」の", CardTag::SingleStrike),
        ("「れんげき」の", CardTag::RapidStrike),
        ("「フュージョン」の", CardTag::FusionStrike),
    ] {
        let basic = CardFilter::BasicPokemon.and(CardFilter::PokemonWithTag(tag));
        let trainer = CardFilter::AnyTrainer.and(CardFilter::WithTag(tag));
        cards.push((format!("{style}カード"), CardFilter::WithTag(tag)));
        cards.push((format!("{style}サポート"), supporter_of(tag)));
        cards.push((format!("{style}トレーナーズ"), trainer));
        cards.push((format!("{style}たねポケモン"), basic));
    }
    for (label, tag) in groups() {
        let tagged = CardFilter::PokemonWithTag(tag);
        cards.push((
            format!("たねポケモンの{label}"),
            CardFilter::BasicPokemon.and(tagged.clone()),
        ));
        cards.push((label, tagged));
    }
    for (named, part) in name_parts() {
        let of = |filter: CardFilter| filter.and(CardFilter::NameContains(part));
        cards.push((format!("{named}ポケモン"), of(CardFilter::Pokemon)));
        cards.push((
            format!("{named}サポート"),
            of(CardFilter::Trainer(TrainerKind::Supporter)),
        ));
        cards.push((
            format!("{named}グッズ"),
            of(CardFilter::Trainer(TrainerKind::Item)),
        ));
    }
    for (having, skill) in skills() {
        cards.push((format!("、{having}ポケモン"), CardFilter::WithSkill(skill)));
    }
    for label in BASIC_ENERGY_TYPES {
        if let Some(&(_, t)) = TYPES.iter().find(|(l, _)| *l == label) {
            cards.push((
                format!("{label}タイプのたねポケモンまたは「基本{label}エネルギー」"),
                basic_of(t).or(CardFilter::BasicEnergyOf(t)),
            ));
            cards.push((
                format!("「基本{label}エネルギー」"),
                CardFilter::BasicEnergyOf(t),
            ));
            let others = BASIC_ENERGY_TYPES.into_iter().filter(|l| *l != label);
            for (other, o) in others.filter_map(|l| TYPES.into_iter().find(|(t, _)| *t == l)) {
                cards.push((
                    format!("{label}または{other}エネルギー"),
                    CardFilter::EnergyOf(t).or(CardFilter::EnergyOf(o)),
                ));
            }
        }
    }
    cards.extend(black_white::cards());
    cards.extend(xy::cards());
    cards
}

/// `{count}`：数える数（「このポケモンにのっているダメカンの数」）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Count {
    /// 対象のポケモンにのっているダメカンの数。
    DamageCounters(Target),
    /// 対象のポケモンについているエネルギーの数。個数で数える。
    Energies(Target),
    /// おたがいのバトルポケモンについているエネルギーの数。
    EnergiesOnBothActive,
    /// 対象のポケモンについている、言い回しの `{type}` のエネルギーの数。
    EnergiesOfType(Target),
    /// 対象のポケモンの数。
    Pokemon(Target),
    /// おたがいのベンチポケモンの数。
    BothBenches,
    /// 手札の枚数。
    Hand(PlayerSpec),
    /// すでにとったサイドの枚数。
    PrizesTaken(PlayerSpec),
    /// おたがいのプレイヤーがすでにとったサイドの枚数。
    PrizesTakenByBoth,
    /// 対象のポケモンの、にげるためのエネルギーの数。
    RetreatCost(Target),
    /// 対象のポケモンについている「ポケモンのどうぐ」の数。
    Tools(Target),
    /// 場のポケモンのうち、この種類のものの数。
    Kind(PokemonGroup, Vec<PokemonFilter>),
    /// トラッシュにある、この種類のカードの枚数。
    Discarded(PlayerSpec, CardFilter),
    /// 対象のポケモンについている、この種類のエネルギーの枚数。
    EnergyCards(Target, CardFilter),
    /// 対象のポケモンが受けている特殊状態の数。
    Conditions(Target),
    /// おたがいの場の、名前にこの言葉のどれかがつくポケモンの数。同じ名前が 2 つの言葉を含まないこと。
    NamedOnBothFields(&'static [&'static str]),
}

/// サイドの枚数（あそびかた「対戦の準備」）。
pub(crate) const PRIZES: u16 = 6;

/// `{count}` の、決まった言い回し。
const COUNTS: [(&str, Count); 30] = [
    (
        "自分のベンチポケモンにのっているダメカンの数",
        Count::DamageCounters(Target::Bench(YOU)),
    ),
    (
        "自分のポケモン全員についている基本エネルギーの数",
        Count::EnergyCards(Target::Field(YOU), CardFilter::BasicEnergy),
    ),
    (
        "このポケモンが受けている特殊状態の数",
        Count::Conditions(Target::This),
    ),
    (
        "相手のポケモン全員についている{type}エネルギーの数",
        Count::EnergiesOfType(Target::Field(OPPONENT)),
    ),
    (
        "おたがいのポケモン全員についているエネルギーの数",
        Count::Energies(Target::BothFields),
    ),
    (
        "おたがいのポケモン全員についている「ポケモンのどうぐ」の数",
        Count::Tools(Target::BothFields),
    ),
    // 基本エネルギーは、どれも 1 個ぶん
    (
        "このポケモンについている基本エネルギーの数",
        Count::EnergyCards(Target::This, CardFilter::BasicEnergy),
    ),
    (
        "相手のバトルポケモンが受けている特殊状態の数",
        Count::Conditions(Target::Active(OPPONENT)),
    ),
    (
        "このポケモンにのっているダメカンの数",
        Count::DamageCounters(Target::This),
    ),
    (
        "相手のバトルポケモンにのっているダメカンの数",
        Count::DamageCounters(Target::Active(OPPONENT)),
    ),
    (
        "このポケモンについているエネルギーの数",
        Count::Energies(Target::This),
    ),
    (
        "相手のバトルポケモンについているエネルギーの数",
        Count::Energies(Target::Active(OPPONENT)),
    ),
    (
        "相手のポケモン全員についているエネルギーの数",
        Count::Energies(Target::Field(OPPONENT)),
    ),
    (
        "自分のポケモン全員についているエネルギーの数",
        Count::Energies(Target::Field(YOU)),
    ),
    (
        "おたがいのバトルポケモンについているエネルギーの数",
        Count::EnergiesOnBothActive,
    ),
    (
        "このポケモンについている{type}エネルギーの数",
        Count::EnergiesOfType(Target::This),
    ),
    (
        "自分のポケモン全員についている{type}エネルギーの数",
        Count::EnergiesOfType(Target::Field(YOU)),
    ),
    (
        "相手のベンチポケモンの数",
        Count::Pokemon(Target::Bench(OPPONENT)),
    ),
    (
        "自分のベンチポケモンの数",
        Count::Pokemon(Target::Bench(YOU)),
    ),
    ("おたがいのベンチポケモンの数", Count::BothBenches),
    ("自分の場のポケモンの数", Count::Pokemon(Target::Field(YOU))),
    (
        "相手の場のポケモンの数",
        Count::Pokemon(Target::Field(OPPONENT)),
    ),
    ("自分の手札の枚数", Count::Hand(YOU)),
    ("相手の手札の枚数", Count::Hand(OPPONENT)),
    (
        "相手のポケモン全員にのっているダメカンの数",
        Count::DamageCounters(Target::Field(OPPONENT)),
    ),
    (
        "相手がすでにとったサイドの枚数",
        Count::PrizesTaken(OPPONENT),
    ),
    ("自分がすでにとったサイドの枚数", Count::PrizesTaken(YOU)),
    (
        "相手のバトルポケモンのにげるためのエネルギーの数",
        Count::RetreatCost(Target::Active(OPPONENT)),
    ),
    (
        "自分のポケモン全員についている「ポケモンのどうぐ」の数",
        Count::Tools(Target::Field(YOU)),
    ),
    (
        "おたがいの場の、名前に「ドガース」または「マタドガス」とつくポケモンの数",
        Count::NamedOnBothFields(&["ドガース", "マタドガス"]),
    ),
];

/// `{count}` の言い回し。[`COUNTS`] に、`{kind}` と `{cards}` ごとの数を足す。
fn counts() -> Vec<(String, Count)> {
    let mut counts: Vec<(String, Count)> = COUNTS
        .iter()
        .map(|(label, count)| ((*label).to_owned(), count.clone()))
        .collect();
    for (place, group) in [
        ("自分の場の", PokemonGroup::Field(YOU)),
        ("自分のベンチの", PokemonGroup::Bench(YOU)),
        ("相手の場の", PokemonGroup::Field(OPPONENT)),
        ("相手のベンチの", PokemonGroup::Bench(OPPONENT)),
    ] {
        for (label, kind) in kinds() {
            counts.push((format!("{place}{label}の数"), Count::Kind(group, kind)));
        }
    }
    for (place, target) in [
        ("このポケモン", Target::This),
        ("相手のポケモン全員", Target::Field(OPPONENT)),
    ] {
        counts.push((
            format!("{place}についている特殊エネルギーの枚数"),
            Count::EnergyCards(target, special_energy()),
        ));
    }
    let bench = PokemonGroup::Bench(YOU);
    counts.push((
        "ダメカンがのっている自分のベンチポケモンの数".to_owned(),
        Count::Kind(bench, vec![PokemonFilter::Damaged]),
    ));
    for (label, t) in TYPES {
        counts.push((
            format!("{label}エネルギーがついている自分のベンチポケモンの数"),
            Count::Kind(bench, vec![with_energy(t)]),
        ));
    }
    for (place, player) in [("自分の", YOU), ("相手の", OPPONENT)] {
        for (label, filter) in cards() {
            if matches!(filter, CardFilter::WithSkill(_)) {
                counts.push((
                    format!("{place}トラッシュにある{label}の数"),
                    Count::Discarded(player, filter.clone()),
                ));
            }
            counts.push((
                format!("{place}トラッシュにある{label}の枚数"),
                Count::Discarded(player, filter),
            ));
        }
    }
    counts.extend(black_white::counts());
    counts.extend(xy::counts());
    counts
}

fn prizes_taken(player: PlayerSpec) -> Expr {
    Expr::Sub(
        Box::new(Expr::Const(PRIZES)),
        Box::new(Expr::PrizesRemaining(player)),
    )
}

impl Count {
    /// 数の式。`{type}` を含む言い回しは、句の型の最初の `{type}` を使う。
    pub(crate) fn expr(&self, p: &Params) -> Result<Expr, BuildError> {
        let both =
            |of: fn(PlayerSpec) -> Expr| Expr::Add(Box::new(of(YOU)), Box::new(of(OPPONENT)));
        Ok(match *self {
            Count::DamageCounters(target) => Expr::DamageCounters(target),
            Count::Energies(target) => Expr::Energies(target),
            Count::EnergiesOnBothActive => both(|p| Expr::Energies(Target::Active(p))),
            Count::EnergiesOfType(target) => Expr::EnergiesOf(target, p.energy_type(0)?),
            Count::Pokemon(target) => Expr::PokemonCount(target),
            Count::BothBenches => both(|p| Expr::PokemonCount(Target::Bench(p))),
            Count::Hand(player) => Expr::CardsIn {
                player,
                zone: CardZone::Hand,
            },
            Count::PrizesTaken(player) => prizes_taken(player),
            Count::PrizesTakenByBoth => both(prizes_taken),
            Count::RetreatCost(target) => Expr::RetreatCost(target),
            Count::Tools(target) => Expr::CardsMatching {
                from: CardSource::Tools(target),
                filter: CardFilter::Any,
            },
            Count::EnergyCards(target, ref filter) => Expr::CardsMatching {
                from: CardSource::Attached(target),
                filter: filter.clone(),
            },
            Count::Conditions(target) => [
                SpecialCondition::Poisoned,
                SpecialCondition::Burned,
                SpecialCondition::Asleep,
                SpecialCondition::Paralyzed,
                SpecialCondition::Confused,
            ]
            .into_iter()
            .map(|condition| Expr::Holds(Box::new(Cond::InCondition(target, Some(condition)))))
            .reduce(|a, b| Expr::Add(Box::new(a), Box::new(b)))
            .unwrap_or(Expr::Const(0)),
            Count::Kind(group, ref kind) => count_kind(group, kind),
            Count::NamedOnBothFields(parts) => {
                let kind = parts
                    .iter()
                    .map(|&part| Ok(PokemonFilter::NameContains(name_part(part)?)))
                    .collect::<Result<Vec<_>, BuildError>>()?;
                let on = |player| Box::new(count_kind(PokemonGroup::Field(player), &kind));
                Expr::Add(on(YOU), on(OPPONENT))
            }
            Count::Discarded(player, ref filter) => Expr::CardsMatching {
                from: CardSource::Zone {
                    player,
                    zone: CardZone::Discard,
                },
                filter: filter.clone(),
            },
        })
    }
}

/// `{held}` の値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) from: CardSource,
    pub(crate) filter: CardFilter,
}

/// 組み立てだけが使う変数の値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SlotValue {
    /// `{who}`
    Who(Who),
    /// `{cards}`、`{energy}`、`{energy_kind}`
    Cards(CardFilter),
    /// `{count}`
    Count(Count),
    /// `{held}`
    Held(Held),
    /// `{kind}`
    Kind(Vec<PokemonFilter>),
    /// `{coins}`
    Coins(Coins),
    /// `{mine}`
    Mine(PokemonGroup),
    /// `{pile}`
    Pile(CardZone),
    /// `{to}`
    To(PokemonGroup, PokemonFilter),
    /// `{each}`、`{sum}`
    Kinds(Vec<CardFilter>),
    /// `{field}`
    Field(FieldFilter),
    /// `{holder}`。絞らないなら `None`。
    Holder(Option<FieldFilter>),
    /// `{attacker}`
    Attacker(AttackerKind),
}

/// 組み立てだけが使う変数の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotKind {
    Who,
    Cards,
    Energy,
    EnergyKind,
    Count,
    Held,
    Kind,
    Coins,
    Mine,
    Pile,
    To,
    Each,
    Sum,
    Field,
    Holder,
    Attacker,
}

impl SlotKind {
    const ALL: [(&'static str, SlotKind); 16] = [
        ("{who}", SlotKind::Who),
        ("{cards}", SlotKind::Cards),
        ("{energy}", SlotKind::Energy),
        ("{energy_kind}", SlotKind::EnergyKind),
        ("{count}", SlotKind::Count),
        ("{held}", SlotKind::Held),
        ("{kind}", SlotKind::Kind),
        ("{coins}", SlotKind::Coins),
        ("{mine}", SlotKind::Mine),
        ("{pile}", SlotKind::Pile),
        ("{to}", SlotKind::To),
        ("{each}", SlotKind::Each),
        ("{sum}", SlotKind::Sum),
        ("{field}", SlotKind::Field),
        ("{holder}", SlotKind::Holder),
        ("{attacker}", SlotKind::Attacker),
    ];

    fn vocabulary(self) -> Vec<(String, SlotValue)> {
        match self {
            SlotKind::Who => values(WHO, SlotValue::Who),
            SlotKind::Cards => values(cards(), SlotValue::Cards),
            SlotKind::Energy => values(energies(), SlotValue::Cards),
            SlotKind::EnergyKind => values(energy_kinds(), SlotValue::Cards),
            SlotKind::Count => values(counts(), SlotValue::Count),
            SlotKind::Held => values(held(), SlotValue::Held),
            SlotKind::Kind => values(kinds(), SlotValue::Kind),
            SlotKind::Coins => values(COINS, SlotValue::Coins),
            SlotKind::Mine => values(MINE, SlotValue::Mine),
            SlotKind::Pile => values(PILES, SlotValue::Pile),
            SlotKind::To => values(usage::to(), |(group, filter)| SlotValue::To(group, filter)),
            SlotKind::Each => values(usage::each(), SlotValue::Kinds),
            SlotKind::Sum => values(usage::sum(), SlotValue::Kinds),
            SlotKind::Field => values(usage::fields(), SlotValue::Field),
            SlotKind::Holder => values(usage::holders(), SlotValue::Holder),
            SlotKind::Attacker => values(usage::attackers(), SlotValue::Attacker),
        }
    }
}

/// 言い回しの表を、変数の値の表にする。
fn values<L: Into<String>, T>(
    table: impl IntoIterator<Item = (L, T)>,
    value: impl Fn(T) -> SlotValue,
) -> Vec<(String, SlotValue)> {
    table
        .into_iter()
        .map(|(label, item)| (label.into(), value(item)))
        .collect()
}

/// 句の型の、組み立てだけが使う変数を言い回しに置き換えた型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Expanded {
    /// 置き換えた型。`{n}` などはそのまま残る。
    pub(crate) key: String,
    /// 置き換えた変数の値。型に現れた順。
    pub(crate) slots: Vec<SlotValue>,
    /// 置き換えた言い回し。型に現れた順。
    pub(crate) labels: Vec<String>,
}

impl Expanded {
    /// まだ何も置き換えていない、句の型 `key`。
    pub(crate) fn unexpanded(key: String) -> Self {
        Self {
            key,
            slots: Vec::new(),
            labels: Vec::new(),
        }
    }

    /// 最初の変数を、表の言い回しに 1 つずつ置き換えた型。置き換える変数が無ければ `None`。
    pub(crate) fn step(&self) -> Option<impl Iterator<Item = Expanded>> {
        let (at, name, vocabulary) = VOCABULARIES
            .iter()
            .filter_map(|(name, vocabulary)| Some((self.key.find(name)?, *name, vocabulary)))
            .min_by_key(|&(at, _, _)| at)?;
        let (head, tail) = self.key.split_at(at);
        let tail = tail.get(name.len()..).unwrap_or_default();
        Some(vocabulary.iter().map(move |(label, value)| {
            let (mut slots, mut labels) = (self.slots.clone(), self.labels.clone());
            slots.push(value.clone());
            labels.push(label.clone());
            Expanded {
                key: format!("{head}{label}{tail}"),
                slots,
                labels,
            }
        }))
    }

    /// 変数をすべて置き換えた型のうち、途中の型も `fits` に合うもの。
    pub(crate) fn expand(self, fits: &impl Fn(&str) -> bool) -> Vec<Expanded> {
        if !fits(&self.key) {
            return Vec::new();
        }
        let next = self
            .step()
            .map(|next| next.flat_map(|e| e.expand(fits)).collect());
        next.unwrap_or_else(|| vec![self])
    }
}

/// 変数 1 つの、言い回しと値の表。
type Vocabulary = Vec<(String, SlotValue)>;

/// 変数ごとの表。言い回しは正規化してある。
static VOCABULARIES: LazyLock<Vec<(&str, Vocabulary)>> = LazyLock::new(|| {
    let of = |kind: SlotKind| kind.vocabulary().into_iter();
    SlotKind::ALL
        .iter()
        .map(|&(name, kind)| (name, of(kind).map(|(l, v)| (normalize(&l), v)).collect()))
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(key: &str) -> Vec<Expanded> {
        Expanded::unexpanded(key.to_owned()).expand(&|_| true)
    }

    #[test]
    fn expansion_replaces_each_slot_with_its_vocabulary() {
        let expanded = expand("{who}のHPを「{n}」回復する。");
        assert_eq!(expanded.len(), WHO.len());
        assert_eq!(expanded[0].key, "このポケモンのHPを「{n}」回復する。");
        assert_eq!(
            expanded[0].slots,
            [SlotValue::Who(Who::Fixed(Target::This))]
        );

        let expanded = expand("{who}に{cards}を{n}枚つける。");
        assert_eq!(expanded.len(), WHO.len() * cards().len());
        assert!(expanded.iter().any(|e| e.key
            == "相手のポケモン1匹に「基本水エネルギー」を{n}枚つける。"
            && e.slots
                == [
                    SlotValue::Who(Who::ChooseOne(PokemonGroup::Field(OPPONENT))),
                    SlotValue::Cards(CardFilter::BasicEnergyOf(EnergyType::Water)),
                ]));

        assert_eq!(
            expand("自分の山札を{n}枚引く。"),
            [Expanded {
                key: "自分の山札を{n}枚引く。".to_owned(),
                slots: Vec::new(),
                labels: Vec::new(),
            }]
        );
    }

    #[test]
    fn choosing_who_adds_a_choice() {
        let store = Var(4);
        let who = Who::ChooseOne(PokemonGroup::Bench(YOU));
        let (choose, target) = who.resolve(PokemonFilter::Damaged, store);
        assert_eq!(target, Target::Chosen(store));
        assert_eq!(
            choose,
            Some(Effect::ChoosePokemon {
                chooser: YOU,
                from: PokemonGroup::Bench(YOU),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(Expr::Const(1)),
                store,
            })
        );
        assert_eq!(
            Who::Fixed(Target::This).resolve(PokemonFilter::Any, store),
            (None, Target::This)
        );
    }

    #[test]
    fn labels_are_distinct() {
        for kind in SlotKind::ALL.map(|(_, k)| k) {
            let labels: Vec<String> = kind.vocabulary().into_iter().map(|(l, _)| l).collect();
            let mut unique = labels.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), labels.len(), "{kind:?}");
        }
    }
}
