//! XY 期のカードで足した、変数の言い回し（#329）。

use ptcg_cards::owner_id;
use ptcg_engine::{CardFilter, CardTag, EnergyType, PlayerSpec, Target};

use super::{BASIC_ENERGY_TYPES, Count, TYPES};

/// 効果文が「」で指すポケモンのまとまり。「M進化ポケモン」は、ゲンシカイキしたポケモンも含む。
pub(super) fn groups() -> Vec<(String, CardTag)> {
    let teams = ["アクア団", "マグマ団"].into_iter().filter_map(|team| {
        let tag = CardTag::OwnedBy(owner_id(team)?);
        Some((format!("「{team}」のポケモン"), tag))
    });
    std::iter::once(("M進化ポケモン".to_owned(), CardTag::MegaEvolution))
        .chain(teams)
        .collect()
}

/// 「基本炎エネルギー」。XY 期は「」を付けない。
pub(super) fn basic_energies() -> impl Iterator<Item = (String, CardFilter)> {
    TYPES
        .into_iter()
        .filter(|(label, _)| BASIC_ENERGY_TYPES.contains(label))
        .map(|(label, t)| {
            (
                format!("基本{label}エネルギー"),
                CardFilter::BasicEnergyOf(t),
            )
        })
}

/// `{cards}` の言い回し。
pub(super) fn cards() -> Vec<(String, CardFilter)> {
    let old_ex = || CardFilter::PokemonWithTag(CardTag::OldEx);
    let mut cards = vec![(
        "たねポケモン（「ポケモンEX」をのぞく）".to_owned(),
        CardFilter::BasicPokemon.except(old_ex()),
    )];
    let teams = ["アクア団", "マグマ団"].into_iter().filter_map(|team| {
        let tag = CardFilter::PokemonWithTag(CardTag::OwnedBy(owner_id(team)?));
        let basic = CardFilter::BasicPokemon.and(tag);
        Some((format!("「{team}」のたねポケモン"), basic))
    });
    cards.extend(teams);
    cards
}

/// `{each}` の言い回し。「スーパーボール」は、持ち主と同じ側のたねポケモンとエネルギー。
pub(super) fn each() -> Vec<(String, Vec<CardFilter>)> {
    let teams = [
        ("アクア団", "水", EnergyType::Water),
        ("マグマ団", "闘", EnergyType::Fighting),
    ];
    let teams = teams.into_iter().filter_map(|(team, label, energy)| {
        let tag = CardFilter::PokemonWithTag(CardTag::OwnedBy(owner_id(team)?));
        let kinds = vec![
            CardFilter::BasicPokemon.and(tag),
            CardFilter::BasicEnergyOf(energy),
        ];
        Some((
            format!("「{team}」のたねポケモンと基本{label}エネルギー"),
            kinds,
        ))
    });
    teams.collect()
}

/// `{count}` の言い回し。
pub(super) fn counts() -> Vec<(String, Count)> {
    let theirs = Target::Active(PlayerSpec::Opponent);
    let mut counts = vec![
        (
            "相手のバトルポケモンについている{type}エネルギーの数".to_owned(),
            Count::EnergiesOfType(theirs),
        ),
        (
            "自分のベンチポケモンにのっているダメカンの数".to_owned(),
            Count::DamageCounters(Target::Bench(PlayerSpec::You)),
        ),
    ];
    counts.extend(basic_energies().map(|(label, filter)| {
        (
            format!("このポケモンについている{label}の数"),
            Count::EnergyCards(Target::This, filter),
        )
    }));
    counts
}
