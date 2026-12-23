//! 効果文ごとの効果の登録（docs/design-cards.md 4 章）。
//!
//! ワザ、特性、トレーナーズで鍵の空間を分け、それぞれのファイルに書く。登録には
//! `#[effect_test("効果文")]` のテストを 1 つ以上付ける（6 章）。

mod abilities;
mod attacks;
mod trainers;

use crate::registry::Registrations;

/// このクレートに手で書いた登録と、自動で組み立てた登録（[`crate::generated`]）。
pub(crate) const REGISTRATIONS: Registrations = Registrations {
    attacks: attacks::ATTACKS,
    abilities: abilities::ABILITIES,
    trainers: trainers::TRAINERS,
    generated_attacks: crate::generated::ATTACKS,
    generated_abilities: crate::generated::ABILITIES,
    generated_trainers: crate::generated::TRAINERS,
    attack_overrides: &[],
    ability_overrides: &[],
    trainer_overrides: &[],
};
