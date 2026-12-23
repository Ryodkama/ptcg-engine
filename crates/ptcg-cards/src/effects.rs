//! 手で書いた、効果文ごとの効果の登録（docs/design-cards.md 4 章）。
//!
//! 特性とトレーナーズだけを書く。ワザは `tools/assemble` の型で組み立てる（10 章）。登録には
//! `#[effect_test("効果文")]` のテストを 1 つ以上付ける（6 章）。

mod abilities;
mod trainers;

use crate::registry::Registrations;

/// このクレートに手で書いた登録と、自動で組み立てた登録（[`crate::generated`]）。
pub(crate) const REGISTRATIONS: Registrations = Registrations {
    attacks: crate::generated::ATTACKS,
    abilities: abilities::ABILITIES,
    trainers: trainers::TRAINERS,
    generated_abilities: crate::generated::ABILITIES,
    generated_trainers: crate::generated::TRAINERS,
    ability_overrides: &[],
    trainer_overrides: &[],
};
