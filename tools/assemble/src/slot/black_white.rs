//! BW 期のカードで足した、変数の言い回し（#328）。

use ptcg_engine::{
    CardFilter, CardTag, FieldFilter, Position, RetreatCost, Stage, TagFilter, Target, Whose,
};

use super::{Count, TYPES, any_energy};

const PLASMA: CardTag = CardTag::TeamPlasma;

/// 効果文が「」で指すポケモンのまとまり。
pub(super) const GROUPS: [(&str, CardTag); 2] = [
    ("「プラズマ団」のポケモン", PLASMA),
    ("「ポケモンEX」", CardTag::OldEx),
];

/// `{cards}` の言い回し。
pub(super) fn cards() -> Vec<(String, CardFilter)> {
    let plasma = |filter: CardFilter| filter.and(CardFilter::WithTag(PLASMA));
    let cheap = (0..3).map(|cost| CardFilter::RetreatCostIs(RetreatCost(cost)));
    let mut cards = vec![
        (
            "「プラズマ団」のカード".to_owned(),
            CardFilter::WithTag(PLASMA),
        ),
        (
            "「プラズマ団」のトレーナーズ".to_owned(),
            plasma(CardFilter::AnyTrainer),
        ),
        (
            "「プラズマ団」のエネルギー".to_owned(),
            plasma(any_energy()),
        ),
        (
            "復元ポケモン".to_owned(),
            CardFilter::PokemonOfStage(Stage::Restored),
        ),
        (
            "、にげるためのエネルギーが「3」以上のポケモン".to_owned(),
            CardFilter::Pokemon.except(CardFilter::AnyOf(cheap.collect())),
        ),
    ];
    cards.extend(TYPES.map(|(label, t)| {
        (
            format!("、{label}タイプの抵抗力を持つポケモン"),
            CardFilter::ResistsType(t),
        )
    }));
    cards
}

/// `{count}` の言い回し。
pub(super) fn counts() -> Vec<(String, Count)> {
    [
        (
            "おたがいの場のポケモンの数",
            Count::Pokemon(Target::BothFields),
        ),
        (
            "おたがいのポケモン全員についている{type}エネルギーの数",
            Count::EnergiesOfType(Target::BothFields),
        ),
        (
            "おたがいのプレイヤーがすでにとったサイドの枚数",
            Count::PrizesTakenByBoth,
        ),
    ]
    .map(|(label, count)| (label.to_owned(), count))
    .to_vec()
}

/// 「（「ポケモンEX」をのぞく）」
pub(super) const NO_OLD_EX: &str = "ポケモン（「ポケモンEX」をのぞく）";

/// [`NO_OLD_EX`] の場のポケモン。
pub(super) fn without_old_ex() -> FieldFilter {
    FieldFilter::new(Whose::Own, Position::Any).tagged(TagFilter::Without(CardTag::OldEx))
}
