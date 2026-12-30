//! 特性とトレーナーズの句の型が使う変数の言い回し。

use ptcg_engine::{
    AttackerKind, CardFilter, CardTag, EnergyFilter, FieldFilter, FieldState, PokemonFilter,
    PokemonGroup, PokemonTraits, Position, SpecialCondition, Stage, TagFilter, TrainerKind, Whose,
};

use super::{
    BASIC_ENERGY_TYPES, NO_GX, TYPES, YOU, any_energy, evolved, groups, traits, without_rule,
};

/// 「（「ルールを持つポケモン」をのぞく）」
const NO_RULE: &str = "（「ルールを持つポケモン」をのぞく）";

/// `{to}`：つける先に選ぶ、タイプかまとまりで絞った自分のポケモン。絞らないものは `{mine}`。
pub(super) fn to() -> Vec<(String, (PokemonGroup, PokemonFilter))> {
    let mut to = Vec::new();
    for (label, t) in TYPES {
        let filter = PokemonFilter::OfType(t);
        for (place, group) in [
            ("自分の", PokemonGroup::Field(YOU)),
            ("ベンチの", PokemonGroup::Bench(YOU)),
            ("自分のベンチの", PokemonGroup::Bench(YOU)),
        ] {
            to.push((format!("{place}{label}ポケモン"), (group, filter)));
        }
    }
    for (label, stage) in [
        ("たねポケモン", Stage::Basic),
        ("2進化ポケモン", Stage::Stage2),
    ] {
        for (place, group) in [
            ("自分の", PokemonGroup::Field(YOU)),
            ("ベンチの", PokemonGroup::Bench(YOU)),
        ] {
            let filter = PokemonFilter::OfStage(stage);
            to.push((format!("{place}{label}"), (group, filter)));
        }
    }
    for (label, energy_type) in TYPES {
        let filter = traits(PokemonTraits {
            energy_type: Some(energy_type),
            stage: Some(Stage::Basic),
            ..PokemonTraits::default()
        });
        let own = PokemonGroup::Field(YOU);
        to.push((format!("自分の{label}タイプのたねポケモン"), (own, filter)));
    }
    for (place, group) in [
        ("自分の", PokemonGroup::Field(YOU)),
        ("ベンチの", PokemonGroup::Bench(YOU)),
    ] {
        to.push((
            format!("{place}たねポケモン（「ポケモンGX」をのぞく）"),
            (group, super::basic_except_gx()),
        ));
        let no_rule = traits(PokemonTraits {
            except_tag: Some(CardTag::RuleBox),
            ..PokemonTraits::default()
        });
        to.push((format!("{place}ポケモン{NO_RULE}"), (group, no_rule)));
        let no_gx = traits(PokemonTraits {
            except_tag: Some(CardTag::GxOrOldEx),
            ..PokemonTraits::default()
        });
        to.push((format!("{place}ポケモン{NO_GX}"), (group, no_gx)));
    }
    let more = [
        ("「メガシンカex」", CardTag::MegaEx),
        ("「テラスタル」のポケモン", CardTag::Terastal),
    ];
    let more = more.map(|(label, tag)| (label.to_owned(), tag));
    for (label, tag) in groups().into_iter().chain(more) {
        for (place, group) in [
            ("自分の", PokemonGroup::Field(YOU)),
            ("ベンチの", PokemonGroup::Bench(YOU)),
            ("バトル場の", PokemonGroup::Active(YOU)),
        ] {
            let filter = PokemonFilter::WithTag(tag);
            to.push((format!("{place}{label}"), (group, filter)));
        }
    }
    to
}

/// `{each}`：1 枚ずつ選ぶカードの種類。種類は重ならない。
pub(super) fn each() -> Vec<(String, Vec<CardFilter>)> {
    let trainer = CardFilter::Trainer;
    let mut each: Vec<(String, Vec<CardFilter>)> = [
        (
            "「グッズ」と「ポケモンのどうぐ」",
            vec![trainer(TrainerKind::Item), trainer(TrainerKind::Tool)],
        ),
        (
            "「グッズ」「ポケモンのどうぐ」「サポート」「スタジアム」",
            vec![
                trainer(TrainerKind::Item),
                trainer(TrainerKind::Tool),
                trainer(TrainerKind::Supporter),
                trainer(TrainerKind::Stadium),
            ],
        ),
        (
            "「たねポケモン」「1進化ポケモン」「2進化ポケモン」",
            vec![
                CardFilter::BasicPokemon,
                CardFilter::PokemonOfStage(Stage::Stage1),
                CardFilter::PokemonOfStage(Stage::Stage2),
            ],
        ),
        (
            "「ポケモン」「サポート」「基本エネルギー」",
            vec![
                CardFilter::Pokemon,
                trainer(TrainerKind::Supporter),
                CardFilter::BasicEnergy,
            ],
        ),
        ("進化ポケモンとエネルギー", vec![evolved(), any_energy()]),
        (
            "サポートと基本エネルギー",
            vec![trainer(TrainerKind::Supporter), CardFilter::BasicEnergy],
        ),
        (
            "「ポケモン」と「ポケモンのどうぐ」と「スタジアム」と「エネルギー」",
            vec![
                CardFilter::Pokemon,
                trainer(TrainerKind::Tool),
                trainer(TrainerKind::Stadium),
                any_energy(),
            ],
        ),
        (
            "ポケモンとトレーナーズ",
            vec![CardFilter::Pokemon, CardFilter::AnyTrainer],
        ),
        (
            "スタジアムとエネルギー",
            vec![trainer(TrainerKind::Stadium), any_energy()],
        ),
    ]
    .into_iter()
    .map(|(label, kinds)| (label.to_owned(), kinds))
    .collect();
    each.push((
        "ポケモンとサポート".to_owned(),
        vec![CardFilter::Pokemon, trainer(TrainerKind::Supporter)],
    ));
    each.extend(super::xy::each());
    each.push((
        "サポートとスタジアム".to_owned(),
        vec![
            trainer(TrainerKind::Supporter),
            trainer(TrainerKind::Stadium),
        ],
    ));
    for (label, t) in TYPES {
        each.push((
            format!("グッズと{label}エネルギー"),
            vec![trainer(TrainerKind::Item), CardFilter::EnergyOf(t)],
        ));
        each.push((
            format!("{label}ポケモンとグッズ"),
            vec![CardFilter::PokemonOfType(t), trainer(TrainerKind::Item)],
        ));
        each.push((
            format!("{label}ポケモンとエネルギー"),
            vec![CardFilter::PokemonOfType(t), any_energy()],
        ));
    }
    let basics = || {
        BASIC_ENERGY_TYPES
            .into_iter()
            .filter_map(|label| TYPES.into_iter().find(|(l, _)| *l == label))
    };
    for (a, first) in basics() {
        for (b, second) in basics().filter(|&(b, _)| b != a) {
            each.push((
                format!("「基本{a}エネルギー」と「基本{b}エネルギー」"),
                vec![
                    CardFilter::BasicEnergyOf(first),
                    CardFilter::BasicEnergyOf(second),
                ],
            ));
            // 場の外にある特殊エネルギーは、どのタイプでもないので、重ならない
            each.push((
                format!("{a}エネルギーと{b}エネルギー"),
                vec![CardFilter::EnergyOf(first), CardFilter::EnergyOf(second)],
            ));
        }
    }
    each
}

/// `{sum}`：合わせて数えるカードの種類（「ポケモンと基本エネルギーを合計」）。
pub(super) fn sum() -> Vec<(String, Vec<CardFilter>)> {
    let mut sum = vec![
        (
            "ポケモンと基本エネルギー".to_owned(),
            vec![CardFilter::Pokemon, CardFilter::BasicEnergy],
        ),
        (
            format!("ポケモン{NO_RULE}と基本エネルギー"),
            vec![without_rule(CardFilter::Pokemon), CardFilter::BasicEnergy],
        ),
        (
            "サポートとスタジアム".to_owned(),
            vec![
                CardFilter::Trainer(TrainerKind::Supporter),
                CardFilter::Trainer(TrainerKind::Stadium),
            ],
        ),
    ];
    for (label, second) in [
        (
            "ポケモンとサポート",
            CardFilter::Trainer(TrainerKind::Supporter),
        ),
        (
            "ポケモンとスタジアム",
            CardFilter::Trainer(TrainerKind::Stadium),
        ),
    ] {
        sum.push((label.to_owned(), vec![CardFilter::Pokemon, second]));
    }
    sum.push((
        "「グッズ」と「ポケモンのどうぐ」".to_owned(),
        vec![
            CardFilter::Trainer(TrainerKind::Item),
            CardFilter::Trainer(TrainerKind::Tool),
        ],
    ));
    for (label, t) in TYPES {
        sum.push((
            format!("{label}ポケモンと{label}エネルギー"),
            vec![CardFilter::PokemonOfType(t), CardFilter::EnergyOf(t)],
        ));
    }
    for label in BASIC_ENERGY_TYPES {
        if let Some((_, t)) = TYPES.into_iter().find(|(l, _)| *l == label) {
            sum.push((
                format!("{label}ポケモンと「基本{label}エネルギー」"),
                vec![CardFilter::PokemonOfType(t), CardFilter::BasicEnergyOf(t)],
            ));
            for (group, tag) in groups() {
                sum.push((
                    format!("{group}と「基本{label}エネルギー」"),
                    vec![
                        CardFilter::PokemonWithTag(tag),
                        CardFilter::BasicEnergyOf(t),
                    ],
                ));
            }
        }
    }
    sum
}

/// 「自分の」「相手の」を除いた、場のポケモンの言い回しと条件。
fn kinds_of_pokemon() -> Vec<(String, FieldFilter)> {
    let any = FieldFilter::new(Whose::Own, Position::Any);
    let bench = FieldFilter::new(Whose::Own, Position::Bench);
    let no_rule = TagFilter::Without(CardTag::RuleBox);
    let mut kinds: Vec<(String, FieldFilter)> = vec![
        ("ポケモン".to_owned(), any),
        ("ベンチポケモン".to_owned(), bench),
        (
            "バトルポケモン".to_owned(),
            FieldFilter::new(Whose::Own, Position::Active),
        ),
        ("たねポケモン".to_owned(), any.of_stage(Stage::Basic)),
        ("1進化ポケモン".to_owned(), any.of_stage(Stage::Stage1)),
        ("2進化ポケモン".to_owned(), any.of_stage(Stage::Stage2)),
        (
            "「ルールを持つポケモン」".to_owned(),
            any.tagged(TagFilter::With(CardTag::RuleBox)),
        ),
        (
            "「テラスタル」のポケモン".to_owned(),
            any.tagged(TagFilter::With(CardTag::Terastal)),
        ),
        (format!("ポケモン{NO_RULE}"), any.tagged(no_rule)),
        (format!("ベンチポケモン{NO_RULE}"), bench.tagged(no_rule)),
        (
            format!("ポケモン{NO_GX}"),
            any.tagged(TagFilter::Without(CardTag::GxOrOldEx)),
        ),
        (
            "ベンチのたねポケモン".to_owned(),
            bench.of_stage(Stage::Basic),
        ),
        (
            format!("たねポケモン{NO_RULE}"),
            any.of_stage(Stage::Basic).tagged(no_rule),
        ),
        (
            "たねポケモン（「ポケモンGX」をのぞく）".to_owned(),
            any.of_stage(Stage::Basic)
                .tagged(TagFilter::Without(CardTag::Gx)),
        ),
    ];
    for (named, part) in super::name_parts() {
        kinds.push((format!("{named}ポケモン"), any.name_contains(part)));
    }
    for (label, t) in TYPES {
        kinds.push((format!("{label}ポケモン"), any.of_type(t)));
    }
    kinds.push((
        "ポケモン（「メガシンカex」をのぞく）".to_owned(),
        any.tagged(TagFilter::Without(CardTag::MegaEx)),
    ));
    kinds.push((
        "どくのポケモン".to_owned(),
        any.in_state(FieldState::InCondition(SpecialCondition::Poisoned)),
    ));
    kinds.push((
        "「ルールを持つポケモン」（「未来」のポケモンをのぞく）".to_owned(),
        any.tagged(TagFilter::WithExcept {
            with: CardTag::RuleBox,
            except: CardTag::Future,
        }),
    ));
    kinds.push((
        super::black_white::NO_OLD_EX.to_owned(),
        super::black_white::without_old_ex(),
    ));
    for (label, tag) in groups() {
        let tagged = any.tagged(TagFilter::With(tag));
        kinds.push((
            format!("たねポケモンの{label}"),
            tagged.of_stage(Stage::Basic),
        ));
        kinds.push((label, tagged));
    }
    kinds
}

/// `{field}`：継続効果を受ける場のポケモン。「全員」の有無で意味は変わらない。
pub(super) fn fields() -> Vec<(String, FieldFilter)> {
    let mut fields = Vec::new();
    for (owner, whose) in [
        ("自分の", Whose::Own),
        ("相手の", Whose::Opponent),
        ("おたがいの", Whose::Both),
    ] {
        for (label, filter) in kinds_of_pokemon() {
            for place in ["", "場の"] {
                for all in ["", "全員"] {
                    fields.push((
                        format!("{owner}{place}{label}{all}"),
                        FieldFilter { whose, ..filter },
                    ));
                }
            }
        }
    }
    let own = FieldFilter::new(Whose::Own, Position::Any);
    fields.push((
        "エネルギーがついている自分のポケモン全員".to_owned(),
        own.with_energy(EnergyFilter::Attached),
    ));
    for (label, energy_type) in TYPES {
        fields.push((
            format!("{label}エネルギーがついている自分のポケモン全員"),
            own.with_energy(EnergyFilter::AtLeast {
                energy_type,
                count: 1,
            }),
        ));
    }
    fields
}

/// `{holder}`：どうぐをつけているポケモン。
pub(super) fn holders() -> Vec<(String, Option<FieldFilter>)> {
    kinds_of_pokemon()
        .into_iter()
        // 場所で絞る言い回しは、どうぐには無い
        .filter(|(_, filter)| filter.position == Position::Any)
        .map(|(label, filter)| {
            let plain = filter == FieldFilter::new(Whose::Own, Position::Any);
            (label, (!plain).then_some(filter))
        })
        .collect()
}

/// `{attacker}`：ワザを使う相手のポケモン。
pub(super) fn attackers() -> Vec<(String, AttackerKind)> {
    let mut attackers = vec![
        (
            "「ポケモンex」".to_owned(),
            AttackerKind::WithTag(CardTag::Ex),
        ),
        (
            "「メガシンカex」".to_owned(),
            AttackerKind::WithTag(CardTag::MegaEx),
        ),
        (
            "「テラスタル」のポケモン".to_owned(),
            AttackerKind::WithTag(CardTag::Terastal),
        ),
        (
            "たねポケモンの「ポケモンex」".to_owned(),
            AttackerKind::BasicWithTag(CardTag::Ex),
        ),
        (
            "やけどのポケモン".to_owned(),
            AttackerKind::InCondition(SpecialCondition::Burned),
        ),
        ("特性を持つポケモン".to_owned(), AttackerKind::WithAbility),
    ];
    for (label, t) in TYPES {
        attackers.push((format!("{label}ポケモン"), AttackerKind::OfType(t)));
    }
    for (label, tag) in groups() {
        attackers.push((label, AttackerKind::WithTag(tag)));
    }
    attackers
}
