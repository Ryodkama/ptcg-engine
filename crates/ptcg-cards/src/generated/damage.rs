//! 自動で組み立てたワザの登録：ダメージの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect,
    DamageCondition, DamageSpec, Destination, Duration, Effect, EnergyFilter, EnergyType, Expr,
    FieldFilter, Flips, Hp, KnockOutCondition, LastAttacker, PlayerSpec, PokemonAction,
    PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients, RetreatCost, Selection,
    SpecialCondition, Stage, TagFilter, Target, TrainerKind, Var, WeaknessRule, Whose,
};

use super::{
    ability_named, add, attack_named, continuous, min, mul, n, name_part, optional, owned_by, sub,
};
use crate::registry::{
    AttackText, Entry, also_damage, also_damage_by, become_damage, before_damage, bonus_damage,
    damage_weakness, effects, gx_attack, ignoring_effects, minus_damage, times_damage, unprinted,
    usable_when, vstar_power, without_weakness,
};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 全体 「ポケモンのどうぐ」がついている相手のポケモン全員に、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 90）
    Entry {
        key: "「ポケモンのどうぐ」がついている相手のポケモン全員に、\
              それぞれ90ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::AllOf(PokemonTraits {
                    with_tool: true,
                    ..PokemonTraits::default()
                }),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 90))
            .and(unprinted()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、おたがいのバトルポケモンについているエネルギーの数）
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、おたがいのバトルポケモンについているエネルギーの数）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×20ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(times_damage(
                add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                20,
            )
            .and(without_weakness()))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、おたがいのバトルポケモンについているエネルギーの数）
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、おたがいのバトルポケモンについているエネルギーの数）
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、おたがいのバトルポケモンについているエネルギーの数）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×30ダメージを追加。\
              このワザのダメージは弱点の計算をしない。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                n(30),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、おたがいのバトルポケモンについているエネルギーの数）
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、おたがいのバトルポケモンについているエネルギーの数）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×60ダメージ。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                60,
            )
            .and(vstar_power()))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 60、おたがいのバトルポケモンについているエネルギーの数）
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数ぶんコインを投げ、\
              オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(add(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                )),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、おたがいのプレイヤーがすでにとったサイドの枚数）
    Entry {
        key: "おたがいのプレイヤーがすでにとったサイドの枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                    sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                ),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、おたがいのベンチポケモンの数）
    Entry {
        key: "おたがいのベンチポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                ),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、おたがいのベンチポケモンの数）
    Entry {
        key: "おたがいのベンチポケモンの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                ),
                n(20),
            )))
        },
    },
    // 全体 おたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 10）
    Entry {
        key: "おたがいのベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 10)
                .and(also_damage(Target::Bench(PlayerSpec::You), 10)))
        },
    },
    // 全体 おたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 10）
    Entry {
        key: "おたがいのベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 10)
                .and(also_damage(Target::Bench(PlayerSpec::You), 10)))
        },
    },
    // 全体 おたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 10）
    Entry {
        key: "おたがいのベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 10)
                .and(also_damage(Target::Bench(PlayerSpec::You), 10)))
        },
    },
    // 全体 おたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 20）
    Entry {
        key: "おたがいのベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 20)
                .and(also_damage(Target::Bench(PlayerSpec::You), 20)))
        },
    },
    // 全体 おたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 20）
    Entry {
        key: "おたがいのベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 20)
                .and(also_damage(Target::Bench(PlayerSpec::You), 20)))
        },
    },
    // 全体 おたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 30）
    Entry {
        key: "おたがいのベンチポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 30)
                .and(also_damage(Target::Bench(PlayerSpec::You), 30)))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 草、10、おたがいのポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "おたがいのポケモンについている草エネルギーの合計×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::BothFields, EnergyType::Grass),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、おたがいのポケモン全員についている「ポケモンのどうぐ」の数）
    Entry {
        key: "おたがいのポケモン全員についている「ポケモンのどうぐ」の数×40ダメージ\
              。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Tools(Target::BothFields),
                    filter: CardFilter::Any,
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、おたがいのポケモン全員についているエネルギーの数）
    Entry {
        key: "おたがいのポケモン全員についているエネルギーの数×30ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::BothFields), 30)),
    },
    // 句 おたがいのロストゾーンにある「ポケモンのどうぐ」の枚数×{n}ダメージ。（値 20）
    Entry {
        key: "おたがいのロストゾーンにある「ポケモンのどうぐ」の枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::LostZone,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Tool),
                    },
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::LostZone,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Tool),
                    },
                ),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、おたがいの場のポケモンの数）
    Entry {
        key: "おたがいの場にいるポケモンの数×10ダメージ。",
        build: |_| Ok(times_damage(Expr::PokemonCount(Target::BothFields), 10)),
    },
    // 句 {count}×{n}ダメージ。（値 40、おたがいの場の、名前に「ドガース」または「マタドガス」とつくポケモンの数）
    Entry {
        key: "おたがいの場の、\
              名前に「ドガース」または「マタドガス」とつくポケモンの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    add(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::NameContains(name_part("ドガース")?),
                        },
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::NameContains(name_part("マタドガス")?),
                        },
                    ),
                    add(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::NameContains(name_part("ドガース")?),
                        },
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::NameContains(name_part("マタドガス")?),
                        },
                    ),
                ),
                40,
            ))
        },
    },
    // 句 おたがいの場の{kind}全員に、それぞれ{n}ダメージ。（値 50、「ポケモンV・GX」）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "おたがいの場の「ポケモンV・GX」全員に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::BothFields,
                filter: PokemonFilter::WithTag(CardTag::VOrGx),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、おたがいのポケモン全員についている「ポケモンのどうぐ」の数）
    Entry {
        key: "おたがいの場のポケモンについている「ポケモンのどうぐ」の合計×20ダメー\
              ジ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Tools(Target::BothFields),
                    filter: CardFilter::Any,
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、おたがいのポケモン全員についているエネルギーの数）
    Entry {
        key: "おたがいの場のポケモンについているエネルギーの合計×20ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::BothFields), 20)),
    },
    // 句 おたがいの場の{kind}全員に、それぞれ{n}ダメージ。（値 60、特性を持つポケモン）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "おたがいの場の特性を持つポケモン全員に、それぞれ60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::BothFields,
                filter: PokemonFilter::AllOf(PokemonTraits {
                    with_ability: true,
                    ..PokemonTraits::default()
                }),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 おたがいの山札を上から1枚ずつトラッシュし、その中にある{cards}の枚数×{n}ダメージ追加。（値 100、エネルギー）
    Entry {
        key: "おたがいの山札を上から1枚ずつトラッシュし、\
              その中にあるエネルギーの枚数×100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ]))
            .and(bonus_damage(mul(
                add(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    Expr::CountOf(
                        Var(1),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                ),
                n(100),
            ))))
        },
    },
    // 句 おたがいの山札を上から1枚ずつトラッシュし、その中にある{cards}の枚数×{n}ダメージ追加。（値 140、エネルギー）
    Entry {
        key: "おたがいの山札を上から1枚ずつトラッシュし、\
              その中にあるエネルギーの枚数×140ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ]))
            .and(bonus_damage(mul(
                add(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    Expr::CountOf(
                        Var(1),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                ),
                n(140),
            ))))
        },
    },
    // 句 おたがいの山札を上から1枚ずつトラッシュし、その中にある{cards}の枚数×{n}ダメージ追加。（値 100、トレーナーズ）
    Entry {
        key: "おたがいの山札を上から1枚ずつトラッシュし、\
              その中にあるトレーナーズの枚数×100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ]))
            .and(bonus_damage(mul(
                add(
                    Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                    Expr::CountOf(Var(1), CardFilter::AnyTrainer),
                ),
                n(100),
            ))))
        },
    },
    // 全体 おたがいの山札を上から{n}枚ずつトラッシュし、その中のエネルギーの枚数×{n}ダメージ追加。（値 1、100）
    Entry {
        key: "おたがいの山札を上から1枚ずつトラッシュし、\
              その中のエネルギーの枚数×100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ]))
            .and(bonus_damage(mul(
                add(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    Expr::CountOf(
                        Var(1),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                ),
                n(100),
            ))))
        },
    },
    // 全体 おたがいの山札を上から{n}枚ずつトラッシュし、その中のエネルギーの枚数×{n}ダメージ追加。（値 1、60）
    Entry {
        key: "おたがいの山札を上から1枚ずつトラッシュし、\
              その中のエネルギーの枚数×60ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ]))
            .and(bonus_damage(mul(
                add(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    Expr::CountOf(
                        Var(1),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                ),
                n(60),
            ))))
        },
    },
    // 全体 おたがいの山札を上から{n}枚ずつトラッシュし、その中のエネルギーの枚数×{n}ダメージ追加。（値 1、60）
    Entry {
        key: "おたがいの山札を上から1枚ずつトラッシュし、\
              その中のエネルギーの枚数×60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ]))
            .and(bonus_damage(mul(
                add(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    Expr::CountOf(
                        Var(1),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                ),
                n(60),
            ))))
        },
    },
    // 全体 おたがいの手札を見せ合い、その中にあるグッズの枚数×{n}ダメージ。（値 20）
    Entry {
        key: "おたがいの手札を見せ合い、その中にあるグッズの枚数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::Reveal { cards: Var(1) },
                ]),
            ]))
            .and(times_damage(
                add(
                    Expr::CountOf(Var(0), CardFilter::Trainer(TrainerKind::Item)),
                    Expr::CountOf(Var(1), CardFilter::Trainer(TrainerKind::Item)),
                ),
                20,
            )))
        },
    },
    // 全体 おたがいの手札を見せ合い、その中にそれぞれ同じ名前のカードがあるなら、{n}ダメージ追加。（値 90）
    Entry {
        key: "おたがいの手札を見せ合い、その中にそれぞれ同じ名前のカードがあるなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::Reveal { cards: Var(1) },
                ]),
            ]))
            .and(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::HandsShareName)),
                n(90),
            ))))
        },
    },
    // 規則 〜なら、：{who}が{condition}でない（値 こんらん、このポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "このポケモンがこんらんでないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::InCondition(
                    Target::This,
                    Some(SpecialCondition::Confused),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、このポケモン） ＋ 句 {n}ダメージ追加。（値 130）
    Entry {
        key: "このポケモンがどくなら、130ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::This,
                    Some(SpecialCondition::Poisoned),
                ))),
                n(130),
            )))
        },
    },
    // 全体 このポケモンが{condition}または{condition}なら、{n}ダメージ追加。（値 どく、やけど、100）
    Entry {
        key: "このポケモンがどくまたはやけどなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::InCondition(Target::This, Some(SpecialCondition::Poisoned)),
                    Cond::InCondition(Target::This, Some(SpecialCondition::Burned)),
                ]))),
                n(100),
            )))
        },
    },
    // 全体 このポケモンが{condition}または{condition}なら、{n}ダメージ追加。（値 どく、やけど、60）
    Entry {
        key: "このポケモンがどくまたはやけどなら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::InCondition(Target::This, Some(SpecialCondition::Poisoned)),
                    Cond::InCondition(Target::This, Some(SpecialCondition::Burned)),
                ]))),
                n(60),
            )))
        },
    },
    // 全体 このポケモンが{condition}または{condition}なら、{n}ダメージ追加。（値 どく、やけど、80）
    Entry {
        key: "このポケモンがどくまたはやけどなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::InCondition(Target::This, Some(SpecialCondition::Poisoned)),
                    Cond::InCondition(Target::This, Some(SpecialCondition::Burned)),
                ]))),
                n(80),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 100、このポケモンが受けている特殊状態の数）
    Entry {
        key: "このポケモンが受けている特殊状態の数×100ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::This,
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::This,
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::This,
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::This,
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::This,
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                100,
            ))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンが特殊状態なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(Target::This, None))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "このポケモンが特殊状態なら、160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(Target::This, None))),
                n(160),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "このポケモンが特殊状態なら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(Target::This, None))),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンが特殊状態なら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(Target::This, None))),
                n(60),
            )))
        },
    },
    // 全体 このポケモンが特殊状態なら、{n}ダメージを追加。その後、このポケモンの特殊状態をすべて回復する。（値 80）
    Entry {
        key: "このポケモンが特殊状態なら、80ダメージを追加。\
              その後、このポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(Target::This, None))),
                n(80),
            ))
            .and(effects(Effect::RecoverConditions {
                target: Target::This,
            })))
        },
    },
    // 全体 このポケモンと、相手のベンチポケモンを1匹選び、それぞれのポケモンと、ついているすべてのカードを、山札にもどして切る。相手のベンチポケモンがいないなら、このワザは失敗。
    Entry {
        key: "このポケモンと、相手のベンチポケモンを1匹選び、それぞれのポケモンと、\
              ついているすべてのカードを、山札にもどして切る。\
              相手のベンチポケモンがいないなら、このワザは失敗。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::Not(Box::new(Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ))),
                    Effect::FailAttack,
                ),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    }),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ])))
        },
    },
    // 全体 このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、{n}ダメージ追加。（値 100）
    Entry {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::Energies(Target::This),
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                    Expr::Energies(Target::This),
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(100),
            )))
        },
    },
    // 全体 このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、{n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::Energies(Target::This),
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                    Expr::Energies(Target::This),
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(120),
            )))
        },
    },
    // 全体 このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、{n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::Energies(Target::This),
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                    Expr::Energies(Target::This),
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(60),
            )))
        },
    },
    // 全体 このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、{n}ダメージ追加。（値 70）
    Entry {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::Energies(Target::This),
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                    Expr::Energies(Target::This),
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(70),
            )))
        },
    },
    // 全体 このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、{n}ダメージ追加。（値 80）
    Entry {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::Energies(Target::This),
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                    Expr::Energies(Target::This),
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(80),
            )))
        },
    },
    // 全体 このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、{n}ダメージ追加。（値 90）
    Entry {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::Energies(Target::This),
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                                    Expr::Energies(Target::This),
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 句 このポケモンに{n}ダメージ。（値 100）
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンをきぜつさせる。
    Entry {
        key: "このポケモンに100ダメージ。\
              コインを1回投げオモテなら、相手のバトルポケモンをきぜつさせる。",
        build: |_| {
            Ok(also_damage(Target::This, 100).and(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::KnockOut {
                        target: Target::Active(PlayerSpec::Opponent),
                    },
                ),
            ]))))
        },
    },
    // 全体 このポケモンに「{card_name}」がついていないなら、このワザは失敗。
    Entry {
        key: "このポケモンに「{card_name}」がついていないなら、\
              このワザは失敗。",
        build: |p| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::SameName(p.card(0)?),
                    },
                    Cmp::Ge,
                    n(1),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              40ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]))),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              60ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]))),
                n(80),
            )))
        },
    },
    // 全体 このポケモンに「{card_name}」がついているなら、相手のバトルポケモンについているエネルギーの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              相手のバトルポケモンについているエネルギーの数×30ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                mul(
                    min(
                        sub(
                            add(
                                Expr::CardsMatching {
                                    from: CardSource::Attached(Target::This),
                                    filter: CardFilter::SameName(p.card(0)?),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                    Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                ),
                n(30),
            )))
        },
    },
    // 全体 このポケモンに「{card_name}」がついているなら、相手のバトルポケモンにのっているダメカンの数×{n}ダメージ追加。（値 10）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              相手のバトルポケモンにのっているダメカンの数×10ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                mul(
                    min(
                        sub(
                            add(
                                Expr::CardsMatching {
                                    from: CardSource::Attached(Target::This),
                                    filter: CardFilter::SameName(p.card(0)?),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                ),
                n(10),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 規則 {n}ダメージ追加し、（値 60） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、60ダメージ追加し、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::This),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 全体 このポケモンに「ポケモンのどうぐ」がついているなら、{n}ダメージ追加。その場合、このワザのダメージは抵抗力を計算しない。（値 90）
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、90ダメージ追加。\
              その場合、このワザのダメージは抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Matches(
                    Target::This,
                    PokemonFilter::AllOf(PokemonTraits {
                        with_tool: true,
                        ..PokemonTraits::default()
                    }),
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::IgnoresResistance,
                    Duration::ThisTurn,
                ),
            ))
            .and(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Matches(
                    Target::This,
                    PokemonFilter::AllOf(PokemonTraits {
                        with_tool: true,
                        ..PokemonTraits::default()
                    }),
                ))),
                n(90),
            ))))
        },
    },
    // 句 このポケモンについている「{card_name}」の数×{n}ダメージぶん、このポケモンのHPを回復する。（値 20）
    Entry {
        key: "このポケモンについている「{card_name}」の数×20ダメージぶん\
              、このポケモンのHPを回復する。",
        build: |p| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: mul(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::SameName(p.card(0)?),
                    },
                    n(20),
                ),
            }))
        },
    },
    // 句 このポケモンについている「{card_name}」の数×{n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンについている「{card_name}」の数×30ダメージを追\
              加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::SameName(p.card(0)?),
                },
                n(30),
            )))
        },
    },
    // 全体 このポケモンについている「{card_name}」を{n}個選び、トラッシュする。トラッシュできないなら、このワザは失敗。（値 1）
    Entry {
        key: "このポケモンについている「{card_name}」を1個選び、\
              トラッシュする。トラッシュできないなら、このワザは失敗。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::SameName(p.card(0)?),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)))),
                    Effect::FailAttack,
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×20ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::This), 20)),
    },
    // 句 {count}×{n}ダメージ。（値 30、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×30ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::This), 30)),
    },
    // 句 {count}×{n}ダメージ追加。（値 30、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×30ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::Energies(Target::This), n(30)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 30、このポケモンについているエネルギーの数）
    // 規則 のぞむなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 3、エネルギー）
    Entry {
        key: "このポケモンについているエネルギーの数×30ダメージ追加。\
              のぞむなら、ダメージを与えたあとに、\
              トラッシュからエネルギーを3枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(
                bonus_damage(mul(Expr::Energies(Target::This), n(30))).and(effects(optional(
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::This,
                        },
                    ]),
                ))),
            )
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×40ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::This), 40)),
    },
    // 句 {count}×{n}ダメージ。（値 50、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×50ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::This), 50)),
    },
    // 句 {count}×{n}ダメージ追加。（値 50、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×50ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::Energies(Target::This), n(50)))),
    },
    // 句 {count}×{n}ダメージ。（値 60、このポケモンについているエネルギーの数）
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "このポケモンについているエネルギーの数×60ダメージ。\
              このポケモンをベンチポケモンと入れ替える。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(Expr::Energies(Target::This), 60)
                .and(effects(Effect::switch_own_active(Var(0))))
                .and(vstar_power()))
        },
    },
    // 全体 このポケモンについているエネルギーの数が、相手のバトルポケモンについているエネルギーの数より多いなら、{n}ダメージ追加。（値 160）
    Entry {
        key: "このポケモンについているエネルギーの数が、\
              相手のバトルポケモンについているエネルギーの数より多いなら、\
              160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        Expr::Energies(Target::This),
                        Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                    ),
                    n(1),
                ),
                n(160),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 40、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数ぶんコインを投げ、\
              オモテの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Energies(Target::This)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40)))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 50、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数ぶんコインを投げ、\
              オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Energies(Target::This)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 60、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数ぶんコインを投げ、\
              オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Energies(Target::This)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60)))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 70、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数ぶんコインを投げ、\
              オモテの数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Energies(Target::This)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 70)))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 80、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数ぶんコインを投げ、\
              オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Energies(Target::This)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 90、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数ぶんコインを投げ、\
              オモテの数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Energies(Target::This)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90)))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 1、エネルギー） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを1個トラッシュし、\
              相手のベンチポケモン1匹にも、50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(50))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについているエネルギーを{n}個、ロストゾーンに置き、（値 2） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個、ロストゾーンに置き、\
              相手のベンチポケモン1匹にも、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のベンチポケモン1匹にも、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のベンチポケモン1匹にも、50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(50))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン1匹に、100ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(100))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、150）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン1匹に、150ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(150))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、170）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン1匹に、170ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(170))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン1匹に、90ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(90))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン2匹に、それぞれ120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン2匹に、それぞれ60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(60))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のポケモン2匹に、それぞれ90ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(90))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 2、120、このポケモンについているエネルギー）
    Entry {
        key: "このポケモンについているエネルギーを2枚までトラッシュし、\
              その枚数×120ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::Any,
                selection: Selection::UpTo(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 120))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 3、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、220）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを3個トラッシュし、\
              相手のポケモン1匹に、220ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(3)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(220))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 3、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、280）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを3個トラッシュし、\
              相手のポケモン1匹に、280ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(3)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(280))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個手札にもどし、（値 3、エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、180）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを3個手札にもどし、\
              相手のポケモン1匹に、180ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(3)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(180))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手の{kind}{n}匹に、{n}ダメージ。（値 1、160、「ポケモンV・GX」）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手の「ポケモンV・GX」1匹に、160ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::WithTag(CardTag::VOrGx),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(160))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のベンチの{kind}{n}匹に、{n}ダメージ。（値 1、210、「ポケモンex」）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のベンチの「ポケモンex」1匹に、210ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::WithTag(CardTag::Ex),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(210))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のベンチポケモン1匹に、100ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(100))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のベンチポケモン1匹にも、100ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(100))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のベンチポケモン1匹にも、90ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(90))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、160）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、160ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(160))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、90ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(90))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のポケモン2匹に、それぞれ120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 3、110）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のポケモン3匹に、それぞれ110ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(3)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(110))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについているエネルギーをすべて山札にもどして切り、 ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、220）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべて山札にもどして切り、\
              相手のポケモン1匹に、220ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(220))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ]))))
        },
    },
    // 規則 このポケモンについているエネルギーをすべて手札にもどし、 ＋ 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについているエネルギーをすべて手札にもどし、\
              相手のベンチポケモン1匹に、100ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(100))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 フェアリー、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについているフェアリーエネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Fairy),
                n(20),
            )))
        },
    },
    // 句 このポケモンについている基本エネルギーのタイプの数×{n}ダメージ追加。（値 20）
    Entry {
        key: "このポケモンについている基本エネルギーのタイプの数×20ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::TypesOf(Var(0)), n(20)))))
        },
    },
    // 句 このポケモンについている基本エネルギーのタイプの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンについている基本エネルギーのタイプの数×30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::TypesOf(Var(0)), n(30)))))
        },
    },
    // 句 このポケモンについている基本エネルギーのタイプの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンについている基本エネルギーのタイプの数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::TypesOf(Var(0)), n(30)))))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、このポケモンについている基本エネルギーの数）
    Entry {
        key: "このポケモンについている基本エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergy,
                },
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、このポケモンについている基本エネルギーの数）
    Entry {
        key: "このポケモンについている基本エネルギーの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergy,
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、このポケモンについている基本エネルギーの数）
    Entry {
        key: "このポケモンについている基本エネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergy,
                },
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、このポケモンについている基本エネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについている基本エネルギーの数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergy,
                },
                50,
            )
            .and(gx_attack()))
        },
    },
    // 句 {held}をすべてトラッシュし、その枚数×{n}ダメージ。（値 80、このポケモンについている基本エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについている基本エネルギーをすべてトラッシュし、\
              その枚数×80ダメージ。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 80))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            }))
            .and(gx_attack()))
        },
    },
    // 全体 このポケモンについている基本エネルギーをすべてトラッシュし、トラッシュした基本エネルギーのタイプの数×{n}ダメージ。（値 80）
    Entry {
        key: "このポケモンについている基本エネルギーをすべてトラッシュし、\
              トラッシュした基本エネルギーのタイプの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergy,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(times_damage(Expr::TypesOf(Var(0)), 80)))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ追加。（値 50、このポケモンについている基本エネルギー）
    Entry {
        key: "このポケモンについている基本エネルギーを好きなだけトラッシュし、\
              その枚数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergy,
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(50))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 60、このポケモンについている基本エネルギー）
    Entry {
        key: "このポケモンについている基本エネルギーを好きなだけトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergy,
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 60))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、トラッシュした基本{type}エネルギーの数×{n}ダメージ追加。（値 炎、40、このポケモンについている基本炎エネルギー）
    Entry {
        key: "このポケモンについている基本炎エネルギーを好きなだけトラッシュし、\
              トラッシュした基本炎エネルギーの数×40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::EnergiesAmong(Var(0), EnergyType::Fire),
                n(40),
            )))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 このポケモンについている{energy}をすべてトラッシュし、その枚数×{n}ダメージ追加。（値 80、基本超エネルギー）
    Entry {
        key: "このポケモンについている基本超エネルギーをすべてトラッシュし、\
              その枚数×80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(80))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、このポケモンについている基本雷エネルギーの数）
    Entry {
        key: "このポケモンについている基本雷エネルギーの数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                },
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 悪、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている悪エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Darkness),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 悪、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている悪エネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Darkness),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、10、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、10、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 水、30、このポケモンについている{type}エネルギーの数）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンについている水エネルギーの数×30ダメージ。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(
                times_damage(Expr::EnergiesOf(Target::This, EnergyType::Water), 30)
                    .and(effects(Effect::switch_own_active(Var(0)))),
            )
        },
    },
    // 全体 このポケモンについている{type}エネルギーの数×{n}ダメージ。のぞむなら、ダメージを与える前に、自分の手札から「基本{type}エネルギー」を好きなだけ選び、このポケモンにつける。（値 水、30、水）
    Entry {
        key: "このポケモンについている水エネルギーの数×30ダメージ。\
              のぞむなら、ダメージを与える前に、\
              自分の手札から「基本水エネルギー」を好きなだけ選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ]))
            .and(times_damage(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                30,
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 水、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、40、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについている水エネルギーの数×40ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(40),
            ))
            .and(gx_attack()))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、50、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Water),
                n(50),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ追加。（値 水、10、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数ぶんコインを投げ、\
              オモテの数×10ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Water)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(10)))))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ追加。（値 水、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数ぶんコインを投げ、\
              オモテの数×30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Water)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 水、90、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている水エネルギーの数ぶんコインを投げ、\
              オモテの数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Water)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90)))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 1、水エネルギー） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている水エネルギーを1個トラッシュし、\
              相手のベンチポケモン1匹にも、30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(30))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、水エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている水エネルギーを2個トラッシュし、\
              相手のポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、水エネルギー） ＋ 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、80）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている水エネルギーを2個トラッシュし、\
              相手のポケモンを2匹選び、それぞれに80ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(80))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ追加。（値 50、このポケモンについている水エネルギー）
    Entry {
        key: "このポケモンについている水エネルギーを好きなだけトラッシュし、\
              その枚数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Water),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(50))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 全体 このポケモンについている{type}エネルギーを好きなだけトラッシュし、その枚数ぶん、相手のポケモンを選ぶ（1匹を2回以上選べる）。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×{n}ダメージ。（値 水、30）
    Entry {
        key: "このポケモンについている水エネルギーを好きなだけトラッシュし、\
              その枚数ぶん、相手のポケモンを選ぶ（1匹を2回以上選べる）。\
              その後、選んだポケモン全員に、弱点・抵抗力を計算せず、\
              選んだ回数×30ダメージ。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Repeated(Expr::Count(Var(0))),
                    store: Var(1),
                },
                Effect::CollectPokemon {
                    target: Target::Chosen(Var(1)),
                    store: Var(2),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(2),
                    each: Var(3),
                    body: Box::new(Effect::Damage(DamageSpec {
                        weakness: WeaknessRule::Never,
                        ..DamageSpec::new(
                            Target::Chosen(Var(3)),
                            mul(
                                Expr::TimesPicked {
                                    picked: Var(1),
                                    pokemon: Var(3),
                                },
                                n(30),
                            ),
                        )
                    })),
                },
            ])))
        },
    },
    // 全体 このポケモンについている{type}または{type}の基本エネルギーをすべてトラッシュし、トラッシュしたエネルギーの枚数×{n}ダメージ。（値 炎、雷、60）
    Entry {
        key: "このポケモンについている炎または雷の基本エネルギーをすべてトラッシュし、\
              トラッシュしたエネルギーの枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::CollectCards {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                                store: Var(0),
                            },
                            Effect::CollectCards {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                                store: Var(0),
                            },
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        store: Var(0),
                    })),
                }),
                otherwise: Some(Box::new(Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                    store: Var(0),
                })),
            })
            .and(times_damage(Expr::Count(Var(0)), 60))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 全体 このポケモンについている{type}または{type}タイプのどちらかの基本エネルギーを好きなだけトラッシュし、その枚数×{n}ダメージ追加。（値 炎、雷、80）
    Entry {
        key: "このポケモンについている炎または雷タイプのどちらかの基本エネルギーを好き\
              なだけトラッシュし、その枚数×80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                                selection: Selection::AnyNumber,
                                store: Var(0),
                            },
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                                selection: Selection::AnyNumber,
                                store: Var(0),
                            },
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    })),
                }),
                otherwise: Some(Box::new(Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                })),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(80))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 炎、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Fire),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 炎、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Fire),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 炎、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Fire),
                n(40),
            )))
        },
    },
    // 全体 このポケモンについている{type}エネルギーの数×{n}ダメージ追加。のぞむなら、ダメージを与えたあとに、自分のトラッシュから{type}エネルギーを{n}枚選び、このポケモンにつける。（値 炎、40、炎、1）
    Entry {
        key: "このポケモンについている炎エネルギーの数×40ダメージ追加。\
              のぞむなら、ダメージを与えたあとに、\
              自分のトラッシュから炎エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(
                bonus_damage(mul(Expr::EnergiesOf(Target::This, EnergyType::Fire), n(40))).and(
                    effects(Effect::when(
                        Cond::Compare(Expr::DamageDealt, Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Fire),
                                selection: Selection::UpTo(n(1)),
                                store: Var(0),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::This,
                            },
                        ]),
                    )),
                ),
            )
        },
    },
    // 句 {count}×{n}ダメージ。（値 炎、50、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについている炎エネルギーの数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(Expr::EnergiesOf(Target::This, EnergyType::Fire), 50).and(gx_attack()))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 炎、80、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数×80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Fire),
                n(80),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ追加。（値 炎、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数ぶんコインを投げ、\
              オモテの数×20ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Fire)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 炎、50、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数ぶんコインを投げ、\
              オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Fire)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ追加。（値 炎、50、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数ぶんコインを投げ、\
              オモテの数×50ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Fire)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 炎、80、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数ぶんコインを投げ、\
              オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Fire)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 1、炎エネルギー） ＋ 句 {who}にも、それぞれ{n}ダメージ。（値 20、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている炎エネルギーを1個トラッシュし、\
              相手のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::Damage(DamageSpec::new(Target::Bench(PlayerSpec::Opponent), n(20))),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、炎エネルギー） ＋ 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている炎エネルギーを2個トラッシュし、\
              相手のベンチポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 5、70、このポケモンについている炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーを5枚までトラッシュし、\
              その枚数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Fire),
                selection: Selection::UpTo(n(5)),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 70))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 このポケモンについている{energy}をすべてトラッシュし、その枚数×{n}ダメージ追加。（値 50、炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーをすべてトラッシュし、\
              その枚数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Fire),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(50))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 炎エネルギー） ＋ 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、180）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている炎エネルギーをすべてトラッシュし、\
              相手のベンチポケモン1匹に、180ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(180))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、このポケモンについている特殊エネルギーの枚数）
    Entry {
        key: "このポケモンについている特殊エネルギーの枚数×70ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                },
                70,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 草、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている草エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Grass),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 草、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている草エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Grass),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 草、30、このポケモンについている{type}エネルギーの数）
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "このポケモンについている草エネルギーの数×30ダメージ。\
              次の自分の番、このポケモンは「{card_name}」を使えない。",
        build: |p| {
            Ok(
                times_damage(Expr::EnergiesOf(Target::This, EnergyType::Grass), 30).and(effects(
                    continuous(
                        Target::This,
                        ContinuousEffect::CannotUseAttack(p.attack(0)?),
                        Duration::OwnNextTurn,
                    ),
                )),
            )
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 草、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている草エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Grass),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 草、50、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについている草エネルギーの数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(
                times_damage(Expr::EnergiesOf(Target::This, EnergyType::Grass), 50)
                    .and(gx_attack()),
            )
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 草、50、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている草エネルギーの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Grass),
                n(50),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ追加。（値 草、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている草エネルギーの数ぶんコインを投げ、\
              オモテの数×30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Grass)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 草、80、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている草エネルギーの数ぶんコインを投げ、\
              オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Grass)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 超、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Psychic),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 超、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::This, EnergyType::Psychic),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 超、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Psychic),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 超、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::This, EnergyType::Psychic),
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 超、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Psychic),
                n(40),
            )))
        },
    },
    // 句 このポケモンについている{energy}をすべてトラッシュし、その枚数×{n}ダメージ追加。（値 60、超エネルギー）
    Entry {
        key: "このポケモンについている超エネルギーをすべてトラッシュし、\
              その枚数×60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Psychic),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(60))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 超エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている超エネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Psychic),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 鋼、10、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている鋼エネルギーの数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Metal),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 鋼、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている鋼エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Metal),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 鋼、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている鋼エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Metal),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 鋼、30、このポケモンについている{type}エネルギーの数）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンについている鋼エネルギーの数×30ダメージ。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(
                times_damage(Expr::EnergiesOf(Target::This, EnergyType::Metal), 30)
                    .and(effects(Effect::switch_own_active(Var(0)))),
            )
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 鋼、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている鋼エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Metal),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 鋼、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている鋼エネルギーの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::This, EnergyType::Metal),
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 鋼、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている鋼エネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Metal),
                n(40),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 鋼、80、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている鋼エネルギーの数ぶんコインを投げ、\
              オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Metal)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 2、120、このポケモンについている鋼エネルギー）
    Entry {
        key: "このポケモンについている鋼エネルギーを2枚までトラッシュし、\
              その枚数×120ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Metal),
                selection: Selection::UpTo(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 120))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}をすべてトラッシュし、その枚数×{n}ダメージ。（値 50、このポケモンについている鋼エネルギー）
    Entry {
        key: "このポケモンについている鋼エネルギーをすべてトラッシュし、\
              その枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Metal),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 50))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、トラッシュした{type}エネルギーの数×{n}ダメージ追加。（値 鋼、20、このポケモンについている鋼エネルギー）
    Entry {
        key: "このポケモンについている鋼エネルギーを好きなだけトラッシュし、\
              トラッシュした鋼エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Metal),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::EnergiesAmong(Var(0), EnergyType::Metal),
                n(20),
            )))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 闘、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている闘エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Fighting),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 闘、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている闘エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Fighting),
                n(30),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 闘、50、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている闘エネルギーの数ぶんコインを投げ、\
              オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Fighting)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、闘エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、80）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている闘エネルギーを2個トラッシュし、\
              相手のポケモン1匹に、80ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(80))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 このポケモンについている{energy}をすべてトラッシュし、その枚数×{n}ダメージ追加。（値 60、闘エネルギー）
    Entry {
        key: "このポケモンについている闘エネルギーをすべてトラッシュし、\
              その枚数×60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Fighting),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(60))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 雷、20、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている雷エネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Lightning),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 雷、40、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている雷エネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::This, EnergyType::Lightning),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 雷、60、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている雷エネルギーの数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::This, EnergyType::Lightning),
                60,
            ))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 雷、80、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている雷エネルギーの数ぶんコインを投げ、\
              オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::EnergiesOf(Target::This, EnergyType::Lightning)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、雷エネルギー） ＋ 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーを2個トラッシュし、\
              相手のベンチポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、雷エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、200）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーを2個トラッシュし、\
              相手のポケモン1匹に、200ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(200))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、雷エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、220）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーを2個トラッシュし、\
              相手のポケモン1匹に、220ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(220))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 {held}をすべてトラッシュし、その枚数×{n}ダメージ。（値 30、このポケモンについている雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              その枚数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 30))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}をすべてトラッシュし、その枚数×{n}ダメージ。（値 50、このポケモンについている雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              その枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 50))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}をすべてトラッシュし、その枚数×{n}ダメージ。（値 30、このポケモンについている雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              トラッシュしたエネルギーの枚数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 30))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}をすべてトラッシュし、その枚数×{n}ダメージ。（値 50、このポケモンについている雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              トラッシュした枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 50))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 雷エネルギー） ＋ 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              相手のベンチポケモン2匹にも、それぞれ40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(40))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 雷エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、100ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(100))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 雷エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、150）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、150ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(150))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 雷エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、80）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、80ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(80))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 雷エネルギー） ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、90ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(unprinted().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(90))),
                ]),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×10ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This), 10)),
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 10、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×10ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| Ok(minus_damage(mul(Expr::DamageCounters(Target::This), n(10)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 10、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×10ダメージを追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(10)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 10、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×10ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(10)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 10、このポケモンにのっているダメカンの数）
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "このポケモンにのっているダメカンの数×10ダメージ追加。\
              このポケモンをこんらんにする。",
        build: |_| {
            Ok(
                bonus_damage(mul(Expr::DamageCounters(Target::This), n(10))).and(effects(
                    Effect::apply_condition(Target::This, SpecialCondition::Confused),
                )),
            )
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×20ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This), 20)),
    },
    // 句 {count}×{n}ダメージ。（値 20、このポケモンにのっているダメカンの数）
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "このポケモンにのっているダメカンの数×20ダメージ。\
              このポケモンをこんらんにする。",
        build: |_| {
            Ok(
                times_damage(Expr::DamageCounters(Target::This), 20).and(effects(
                    Effect::apply_condition(Target::This, SpecialCondition::Confused),
                )),
            )
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 20、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×20ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| Ok(minus_damage(mul(Expr::DamageCounters(Target::This), n(20)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 20、このポケモンにのっているダメカンの数）
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "このポケモンにのっているダメカンの数×20ダメージ追加。\
              このポケモンをこんらんにする。",
        build: |_| {
            Ok(
                bonus_damage(mul(Expr::DamageCounters(Target::This), n(20))).and(effects(
                    Effect::apply_condition(Target::This, SpecialCondition::Confused),
                )),
            )
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×30ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This), 30)),
    },
    // 句 {count}×{n}ダメージ。（値 30、このポケモンにのっているダメカンの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンにのっているダメカンの数×30ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This), 30).and(gx_attack())),
    },
    // 句 {count}×{n}ダメージ追加。（値 30、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×30ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(30)))),
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 40、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×40ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| Ok(minus_damage(mul(Expr::DamageCounters(Target::This), n(40)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 40、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×40ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(40)))),
    },
    // 句 {count}×{n}ダメージ。（値 50、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×50ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This), 50)),
    },
    // 句 {count}×{n}ダメージ追加。（値 50、このポケモンにのっているダメカンの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンにのっているダメカンの数×50ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(50))).and(gx_attack())),
    },
    // 句 {count}×{n}ダメージ。（値 70、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×70ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This), 70)),
    },
    // 句 {count}×{n}ダメージ追加。（値 70、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×70ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(70)))),
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 30、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数ぶんコインを投げ、\
              オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::DamageCounters(Target::This)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 このポケモンにも{n}ダメージ。（値 100）
    Entry {
        key: "このポケモンにも100ダメージ。",
        build: |_| Ok(also_damage(Target::This, 100)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 10）
    Entry {
        key: "このポケモンにも10ダメージ。",
        build: |_| Ok(also_damage(Target::This, 10)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 120）
    Entry {
        key: "このポケモンにも120ダメージ。",
        build: |_| Ok(also_damage(Target::This, 120)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "このポケモンにも20ダメージ。",
        build: |_| Ok(also_damage(Target::This, 20)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 30）
    Entry {
        key: "このポケモンにも30ダメージ。",
        build: |_| Ok(also_damage(Target::This, 30)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 30）
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンにも30ダメージ。\
              相手のベンチポケモン1匹にも、30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::This, 30))
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 このポケモンにも{n}ダメージ。（値 30）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "このポケモンにも30ダメージ。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| Ok(also_damage(Target::This, 30).and(vstar_power())),
    },
    // 句 このポケモンにも{n}ダメージ。（値 40）
    Entry {
        key: "このポケモンにも40ダメージ。",
        build: |_| Ok(also_damage(Target::This, 40)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 50）
    Entry {
        key: "このポケモンにも50ダメージ。",
        build: |_| Ok(also_damage(Target::This, 50)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 50）
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンにも50ダメージ。相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(
                also_damage(Target::This, 50).and(effects(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ))),
            )
        },
    },
    // 句 このポケモンにも{n}ダメージ。（値 60）
    Entry {
        key: "このポケモンにも60ダメージ。",
        build: |_| Ok(also_damage(Target::This, 60)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 60）
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンにも60ダメージ。相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(
                also_damage(Target::This, 60).and(effects(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ))),
            )
        },
    },
    // 句 このポケモンにも{n}ダメージ。（値 70）
    Entry {
        key: "このポケモンにも70ダメージ。",
        build: |_| Ok(also_damage(Target::This, 70)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 70）
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    Entry {
        key: "このポケモンにも70ダメージ。相手のバトルポケモンをどくとマヒにする。",
        build: |_| {
            Ok(also_damage(Target::This, 70).and(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ]))))
        },
    },
    // 句 このポケモンにも{n}ダメージ。（値 80）
    Entry {
        key: "このポケモンにも80ダメージ。",
        build: |_| Ok(also_damage(Target::This, 80)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 90）
    Entry {
        key: "このポケモンにも90ダメージ。",
        build: |_| Ok(also_damage(Target::This, 90)),
    },
    // 句 このポケモンにも{n}ダメージ。（値 90）
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "このポケモンにも90ダメージ。相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(
                also_damage(Target::This, 90).and(effects(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ))),
            )
        },
    },
    // 全体 このポケモンにも、このポケモンにのっているダメカンの数×{n}ダメージ。（値 10）
    Entry {
        key: "このポケモンにも、このポケモンにのっているダメカンの数×10ダメージ。",
        build: |_| {
            Ok(also_damage_by(
                Target::This,
                mul(Expr::DamageCounters(Target::This), n(10)),
            ))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 10、このポケモン） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "このポケモンにダメカンが10個以上のっているなら、150ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(10)),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 10、このポケモン） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "このポケモンにダメカンが10個以上のっているなら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(10)),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 2、このポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "このポケモンにダメカンが2個以上のっているなら、90ダメージ追加。\
              このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(2)),
                    n(1),
                ),
                n(90),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 4、このポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "このポケモンにダメカンが4個以上のっているなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(4)),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 8、このポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンにダメカンが8個以上のっているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(8)),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 8、このポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "このポケモンにダメカンが8個以上のっているなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(8)),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっていない（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンにダメカンがのっていないなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                        n(1),
                    ),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっていない（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "このポケモンにダメカンがのっていないなら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                        n(1),
                    ),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっていない（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "このポケモンにダメカンがのっていないなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっていない（値 このポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "このポケモンにダメカンがのっていないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::DamageCounters(Target::This),
                    Cmp::Ge,
                    n(1),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "このポケモンにダメカンがのっているなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "このポケモンにダメカンがのっているなら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "このポケモンにダメカンがのっているなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンにダメカンがのっているなら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンにダメカンがのっているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "このポケモンにダメカンがのっているなら、70ダメージ追加。\
              このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(70),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "このポケモンにダメカンがのっているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 このポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "このポケモンにダメカンがのっているなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 全体 このポケモンにダメカンを{n}個までのせ、のせた数×{n}ダメージ。（値 12、20）
    Entry {
        key: "このポケモンにダメカンを12個までのせ、のせた数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::SetNumber {
                    value: Expr::DamageCounters(Target::This),
                    store: Var(0),
                },
                Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(0),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(1),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(3),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(4),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(5),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(6),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(7),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(8),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(9),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(10),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(11),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(12),
                        },
                    ],
                },
            ]))
            .and(times_damage(
                sub(Expr::DamageCounters(Target::This), Expr::Count(Var(0))),
                20,
            )))
        },
    },
    // 全体 このポケモンにダメカンを{n}個までのせ、のせた数×{n}ダメージ。（値 7、20）
    Entry {
        key: "このポケモンにダメカンを7個までのせ、のせた数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::SetNumber {
                    value: Expr::DamageCounters(Target::This),
                    store: Var(0),
                },
                Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(0),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(1),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(3),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(4),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(5),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(6),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(7),
                        },
                    ],
                },
            ]))
            .and(times_damage(
                sub(Expr::DamageCounters(Target::This), Expr::Count(Var(0))),
                20,
            )))
        },
    },
    // 全体 このポケモンにダメカンを{n}個までのせ、のせた数×{n}ダメージ。（値 9、20）
    Entry {
        key: "このポケモンにダメカンを9個までのせ、のせた数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::SetNumber {
                    value: Expr::DamageCounters(Target::This),
                    store: Var(0),
                },
                Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(0),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(1),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(3),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(4),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(5),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(6),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(7),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(8),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::This,
                            count: n(9),
                        },
                    ],
                },
            ]))
            .and(times_damage(
                sub(Expr::DamageCounters(Target::This), Expr::Count(Var(0))),
                20,
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Darkness), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Darkness), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Darkness), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Darkness), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Darkness), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 水） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンに水エネルギーがついているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Water), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 水） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンに水エネルギーがついているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Water), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 水） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "このポケモンに水エネルギーがついているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Water), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 炎） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "このポケモンに炎エネルギーがついているなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Fire), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 炎） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "このポケモンに炎エネルギーがついているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Fire), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 炎） ＋ 規則 {n}ダメージ追加し、（値 80） ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "このポケモンに炎エネルギーがついているなら、80ダメージ追加し、\
              相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Fire), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Fire),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            ))))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 炎） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "このポケモンに炎エネルギーがついているなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Fire), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 炎） ＋ 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンに炎エネルギーがついているなら、\
              相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Fire),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}のHPを、それぞれ「{n}」回復する。（値 30、自分のポケモン全員）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、30ダメージを追加し、\
              自分のポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(30),
                },
            ))))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 全体 このポケモンに{type}エネルギーが{n}個以上ついているなら、{n}ダメージ追加。（値 草、2、120）
    Entry {
        key: "このポケモンに草エネルギーが2個以上ついているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Grass), n(1)),
                        n(2),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 超） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンに超エネルギーがついているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Psychic), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 超） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "このポケモンに超エネルギーがついているなら、50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Psychic), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 鋼） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンに鋼エネルギーがついているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Metal), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 鋼） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "このポケモンに鋼エネルギーがついているなら、40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Metal), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 闘） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "このポケモンに闘エネルギーがついているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Fighting), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 闘） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "このポケモンに闘エネルギーがついているなら、20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Fighting), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 闘） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "このポケモンに闘エネルギーがついているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Fighting), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 雷） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "このポケモンに雷エネルギーがついているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOf(Target::This, EnergyType::Lightning), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 雷） ＋ 句 {who}にも、それぞれ{n}ダメージ。（値 20、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このポケモンに雷エネルギーがついているなら、\
              相手のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(also_damage_by(
                Target::Bench(PlayerSpec::Opponent),
                mul(
                    min(
                        sub(
                            add(Expr::EnergiesOf(Target::This, EnergyType::Lightning), n(1)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(20),
                ),
            ))
        },
    },
    // 規則 〜なら、：このポケモンのHPがまんたんの状態 ＋ 規則 {n}ダメージ追加し、（値 40） ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "このポケモンのHPがまんたんの状態なら、40ダメージを追加し、\
              相手のバトルポケモンをどくとこんらんにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(add(Expr::DamageCounters(Target::This), n(1)), n(1)),
                        n(1),
                    ),
                ),
                n(40),
            ))
            .and(effects(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::DamageCounters(Target::This),
                    Cmp::Ge,
                    n(1),
                ))),
                Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Confused,
                    ),
                ]),
            ))))
        },
    },
    // 規則 〜なら、：このポケモンの残りHPが「{n}」（値 10） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "このポケモンの残りHPが「10」なら、70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Matches(
                    Target::This,
                    PokemonFilter::AllOf(PokemonTraits {
                        remaining_hp: Some((Cmp::Eq, Hp(10))),
                        ..PokemonTraits::default()
                    }),
                ))),
                n(70),
            )))
        },
    },
    // 全体 このポケモンの残りHPが「{n}」以下なら、{n}ダメージ追加。（値 30、160）
    Entry {
        key: "このポケモンの残りHPが「30」以下なら、160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(n(3), n(1)), Expr::RemainingCounters(Target::This)),
                    n(1),
                ),
                n(160),
            )))
        },
    },
    // 全体 このポケモンの残りHPが「{n}」以下なら、{n}ダメージ追加。（値 50、170）
    Entry {
        key: "このポケモンの残りHPが「50」以下なら、170ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(n(5), n(1)), Expr::RemainingCounters(Target::This)),
                    n(1),
                ),
                n(170),
            )))
        },
    },
    // 全体 このポケモン以外の、ダメカンがのっているおたがいのポケモン全員に、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 50）
    Entry {
        key: "このポケモン以外の、ダメカンがのっているおたがいのポケモン全員に、\
              それぞれ50ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::BothFields,
                filter: PokemonFilter::AllOf(PokemonTraits {
                    except_this: true,
                    damaged: true,
                    ..PokemonTraits::default()
                }),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 このワザのダメージで、相手のM進化ポケモンがきぜつしたなら、サイドを{n}枚多くとる。（値 2）
    Entry {
        key: "このワザのダメージで、相手のM進化ポケモンをきぜつさせたなら、\
              サイドを2枚多くとる。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .tagged(TagFilter::With(CardTag::MegaEvolution)),
                ),
                effect: ContinuousEffect::PrizesTaken {
                    amount: 2,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                duration: Duration::ThisTurn,
                per: None,
            }))
        },
    },
    // 句 このワザのダメージで、相手のたねポケモンがきぜつしたなら、サイドを{n}枚多くとる。（値 1）
    Entry {
        key: "このワザのダメージで、相手のたねポケモンがきぜつしたなら、\
              サイドを1枚多くとる。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any).of_stage(Stage::Basic),
                ),
                effect: ContinuousEffect::PrizesTaken {
                    amount: 1,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                duration: Duration::ThisTurn,
                per: None,
            }))
        },
    },
    // 句 このワザのダメージで、相手のたねポケモンがきぜつしたなら、サイドを{n}枚多くとる。（値 2）
    Entry {
        key: "このワザのダメージで、相手のたねポケモンがきぜつしたなら、\
              サイドを2枚多くとる。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any).of_stage(Stage::Basic),
                ),
                effect: ContinuousEffect::PrizesTaken {
                    amount: 2,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                duration: Duration::ThisTurn,
                per: None,
            }))
        },
    },
    // 全体 このワザのダメージで、相手のバトルポケモンの残りHPが「{n}」以下になったなら、そのポケモンをきぜつさせる。（値 60）
    Entry {
        key: "このワザのダメージで、\
              相手のバトルポケモンの残りHPが「60」以下になったなら、\
              そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::And(vec![
                    Cond::Compare(Expr::DamageDealt, Cmp::Ge, n(1)),
                    Cond::Matches(
                        Target::Active(PlayerSpec::Opponent),
                        PokemonFilter::RemainingHpAtMost(Hp(60)),
                    ),
                ]),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            )))
        },
    },
    // 句 このワザのダメージは、弱点・抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このワザのダメージは、弱点・抵抗力と、\
              相手のバトルポケモンにかかっている効果の計算をしない。",
        build: |_| Ok(without_weakness().and(ignoring_effects())),
    },
    // 句 このワザのダメージは、弱点・抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このワザのダメージは、弱点・抵抗力と、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| Ok(without_weakness().and(ignoring_effects())),
    },
    // 句 このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このワザのダメージは、\
              相手のバトルポケモンにかかっている効果の計算をしない。",
        build: |_| Ok(ignoring_effects()),
    },
    // 句 このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| Ok(ignoring_effects()),
    },
    // 句 このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 特性を持つポケモン）
    Entry {
        key: "このワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。\
              次の相手の番、\
              このポケモンは特性を持つポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(ignoring_effects().and(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithAbility),
                Duration::OpponentsNextTurn,
            ))))
        },
    },
    // 句 このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(ignoring_effects().and(gx_attack())),
    },
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "このワザのダメージは弱点を計算しない。",
        build: |_| Ok(damage_weakness(WeaknessRule::NoWeakness)),
    },
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "このワザのダメージは弱点・抵抗力の計算をしない。",
        build: |_| Ok(without_weakness()),
    },
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "このワザのダメージは弱点・抵抗力の計算をしない。\
              次の自分の番、このポケモンはワザを使えない。",
        build: |_| {
            Ok(without_weakness().and(effects(continuous(
                Target::This,
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OwnNextTurn,
            ))))
        },
    },
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| Ok(without_weakness()),
    },
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "このワザのダメージは弱点・抵抗力を計算しない。\
              次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(without_weakness().and(effects(continuous(
                Target::This,
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OwnNextTurn,
            ))))
        },
    },
    // 句 このワザのダメージは抵抗力を計算しない。
    Entry {
        key: "このワザのダメージは抵抗力の計算をしない。",
        build: |_| Ok(damage_weakness(WeaknessRule::NoResistance)),
    },
    // 句 このワザのダメージは抵抗力を計算しない。
    Entry {
        key: "このワザのダメージは抵抗力を計算しない。",
        build: |_| Ok(damage_weakness(WeaknessRule::NoResistance)),
    },
    // 句 このワザのダメージは抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このワザのダメージは抵抗力を計算しない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(damage_weakness(WeaknessRule::NoResistance).and(gx_attack())),
    },
    // 全体 このワザは、前の自分の番に「{card_name}」が「{card_name}」を使っていなければ使えない。相手のポケモン全員に、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 60）
    Entry {
        key: "このワザは、\
              前の自分の番に「{card_name}」が「{card_name}」を使\
              っていなければ使えない。相手のポケモン全員に、それぞれ60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(usable_when(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Named(p.card(0)?),
                attack: Some(p.card_name(1)?.to_owned()),
            })
            .and(also_damage(Target::Field(PlayerSpec::Opponent), 60))
            .and(unprinted()))
        },
    },
    // 全体 このワザは、自分のトラッシュにサポートが1枚もないときにしか使えない。相手のポケモン1匹に、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 100）
    Entry {
        key: "このワザは、自分のトラッシュにサポートが1枚もないときにしか使えない。\
              相手のポケモン1匹に、100ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(usable_when(Cond::Not(Box::new(Cond::Compare(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                },
                Cmp::Ge,
                n(1),
            ))))
            .and(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            }))
            .and(also_damage(Target::Chosen(Var(0)), 100))
            .and(unprinted()))
        },
    },
    // 全体 このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、{n}ダメージ追加。（値 1、60）
    Entry {
        key: "このワザを使うためのエネルギーより、1個多くエネルギーがついているなら、\
              60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EnergiesOverCost(1))),
                n(60),
            )))
        },
    },
    // 全体 このワザを使うためのエネルギーより、1個多く{type}エネルギーがついているなら、{n}ダメージ追加。（値 闘、70）
    Entry {
        key: "このワザを使うためのエネルギーより、\
              1個多く闘エネルギーがついているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::EnergiesOverCostOf(EnergyType::Fighting), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 全体 このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、{n}ダメージ追加。（値 2、100）
    Entry {
        key: "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、\
              100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EnergiesOverCost(2))),
                n(100),
            )))
        },
    },
    // 全体 このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、{n}ダメージ追加。（値 2、130）
    Entry {
        key: "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、\
              130ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EnergiesOverCost(2))),
                n(130),
            )))
        },
    },
    // 全体 このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、{n}ダメージ追加。（値 2、140）
    Entry {
        key: "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、\
              140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EnergiesOverCost(2))),
                n(140),
            )))
        },
    },
    // 全体 このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、{n}ダメージ追加。（値 2、80）
    Entry {
        key: "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、\
              80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EnergiesOverCost(2))),
                n(80),
            )))
        },
    },
    // 全体 このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、相手のベンチポケモン{n}匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 2、1、120）
    Entry {
        key: "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、\
              相手のベンチポケモン1匹にも、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::EnergiesOverCost(2),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 120)))
        },
    },
    // 全体 このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、相手のベンチポケモン{n}匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 3、1、180）
    Entry {
        key: "このワザを使うためのエネルギーより、3個多くエネルギーがついているなら、\
              相手のベンチポケモン1匹にも、180ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::EnergiesOverCost(3),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 180)))
        },
    },
    // 全体 このワザを使うためのエネルギーより、多くついている{type}エネルギーの数×{n}ダメージ追加。追加できるダメージは{type}エネルギー{n}個ぶんまで。（値 悪、50、悪、2）
    Entry {
        key: "このワザを使うためのエネルギーより、\
              多くついている悪エネルギーの数×50ダメージ追加。\
              追加できるダメージは悪エネルギー2個ぶんまで。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(Expr::EnergiesOverCostOf(EnergyType::Darkness), n(2)),
                n(50),
            )))
        },
    },
    // 全体 このワザを使うためのエネルギーより、多くついている{type}エネルギーの数×{n}ダメージ追加。追加できるダメージは{type}エネルギー{n}個ぶんまで。（値 鋼、60、鋼、2）
    Entry {
        key: "このワザを使うためのエネルギーより、\
              多くついている鋼エネルギーの数×60ダメージ追加。\
              追加できるダメージは鋼エネルギー2個ぶんまで。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(Expr::EnergiesOverCostOf(EnergyType::Metal), n(2)),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していた ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "この番、このポケモンが「{card_name}」から進化していたなら、\
              100ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していた ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "この番、このポケモンが「{card_name}」から進化していたなら、\
              30ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していた ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "この番、このポケモンが「{card_name}」から進化していたなら、\
              40ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番、このポケモンが「{card_name}」から進化していたなら、\
              90ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 70）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              70ダメージ追加。このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(70),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 規則 {n}ダメージ追加し、（値 80） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              80ダメージ追加し、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(80),
            ))
            .and(effects(Effect::when(
                Cond::MovedFromBench(Target::This),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていない ＋ 句 このワザは失敗。
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていないなら、\
              このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::MovedFromBench(Target::This))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンがベンチからバトル場に出ていない ＋ 句 このワザは失敗。
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていないなら、\
              このワザは失敗。このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::MovedFromBench(Target::This))),
                Effect::FailAttack,
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 規則 〜なら、：この番、このポケモンに進化していた ＋ 句 このワザは失敗。
    Entry {
        key: "この番、このポケモンに進化していたなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Evolved(Target::This),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンのHPを回復していた ＋ 句 {n}ダメージ追加。（値 130）
    Entry {
        key: "この番、このポケモンのHPを回復していたなら、130ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(130),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンのHPを回復していた ＋ 規則 {n}ダメージ追加し、（値 60） ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "この番、このポケモンのHPを回復していたなら、60ダメージを追加し、\
              このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(60),
            ))
            .and(effects(Effect::when(
                Cond::Healed(Target::This),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            ))))
        },
    },
    // 規則 〜なら、：この番、このポケモンのHPを回復していた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "この番、このポケモンのHPを回復していたなら、80ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンのHPを回復していた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "この番、このポケモンのHPを回復していたなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンのHPを回復していた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番、このポケモンのHPを回復していたなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              100ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              120ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 130）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              130ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(130),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              140ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              50ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              60ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              90ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 規則 {n}ダメージ追加し、（値 90） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              90ダメージ追加し、相手のバトルポケモンをマヒにする。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(90),
            ))
            .and(effects(Effect::when(
                Cond::PlayedThisTurn(PlayerSpec::You, CardFilter::SameName(p.card(0)?)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 「いちげき」のサポート） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番、手札から「いちげき」のサポートを出して使っていたなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Supporter),
                        CardFilter::WithTag(CardTag::SingleStrike),
                    ]),
                ))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 「れんげき」のサポート） ＋ 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "この番、手札から「れんげき」のサポートを出して使っていたなら、\
              相手のベンチポケモン2匹にも、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Supporter),
                        CardFilter::WithTag(CardTag::RapidStrike),
                    ]),
                ),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 50)))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 「未来」のサポート） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "この番、手札から「未来」のサポートを出して使っていたなら、\
              100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Supporter),
                        CardFilter::WithTag(CardTag::Future),
                    ]),
                ))),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：この番、手札からこのポケモンに「ポケモンのどうぐ」をつけていた ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "この番、手札からこのポケモンに「ポケモンのどうぐ」をつけていたなら、\
              70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::ToolAttachedFromHand(Target::This))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 サポート） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "この番、手札からサポートを出して使っていたなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::Trainer(TrainerKind::Supporter),
                ))),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 サポート） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "この番、手札からサポートを出して使っていたなら、70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::Trainer(TrainerKind::Supporter),
                ))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 サポート） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "この番、手札からサポートを出して使っていたなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::Trainer(TrainerKind::Supporter),
                ))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 サポート） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "この番、手札からサポートを出して使っていたなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::Trainer(TrainerKind::Supporter),
                ))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 サポート） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番、手札からサポートを出して使っていたなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::Trainer(TrainerKind::Supporter),
                ))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 サポート） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "この番、手札からサポートを出して使っていたなら、\
              相手のベンチポケモンを1匹選び、そのポケモンにも50ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::PlayedThisTurn(PlayerSpec::You, CardFilter::Trainer(TrainerKind::Supporter)),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 50)))
        },
    },
    // 規則 〜なら、：この番に、このポケモンが「{card_name}」から進化していた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "この番に、このポケモンが「{card_name}」から進化していたなら、\
              120ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：この番に、このポケモンが「{card_name}」から進化していた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "この番に、このポケモンが「{card_name}」から進化していたなら、\
              80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：この番に、このポケモンが「{card_name}」から進化していた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番に、このポケモンが「{card_name}」から進化していたなら、\
              90ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番に、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 170）
    Entry {
        key: "この番に、このポケモンがベンチからバトル場に出ていたなら、\
              170ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(170),
            )))
        },
    },
    // 規則 〜なら、：この番に、このポケモンがベンチからバトル場に出ていた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "この番に、このポケモンがベンチからバトル場に出ていたなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBench(Target::This))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：この番に、このポケモンのHPを回復していた ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "この番に、このポケモンのHPを回復していたなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：この番に、このポケモンのHPを回復していた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "この番に、このポケモンのHPを回復していたなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：この番に、このポケモンのHPを回復していた ＋ 句 {n}ダメージ追加。（値 200）
    Entry {
        key: "この番に、このポケモンのHPを回復していたなら、200ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Healed(Target::This))),
                n(200),
            )))
        },
    },
    // 規則 〜なら、：この番に、手札から{cards}を出して使っていた（値 、名前に「ロケット団」とつくサポート） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "この番に、手札から、\
              名前に「ロケット団」とつくサポートを出して使っていたなら、\
              100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Supporter),
                        CardFilter::NameContains(name_part("ロケット団")?),
                    ]),
                ))),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：この番に、手札から「{card_name}」を出して使っていた ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "この番に、手札から「{card_name}」を出して使っていたなら、\
              60ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                n(60),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 100）
    // 規則 その場合、 ＋ 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "のぞむなら、100ダメージ追加。\
              その場合、次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(100))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OwnNextTurn,
                ),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 120）
    // 規則 その場合、 ＋ 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "のぞむなら、120ダメージ追加。\
              その場合、このポケモンと、ついているすべてのカードを、\
              自分の山札にもどして切る。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(120))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 120）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 50）
    Entry {
        key: "のぞむなら、120ダメージ追加。その場合、このポケモンにも50ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(120))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Count(Var(0)), n(50)),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 20）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "のぞむなら、20ダメージを追加してよい。\
              その場合、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(20))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Count(Var(0)), n(20)),
            )))
        },
    },
    // 全体 のぞむなら、{n}ダメージを追加してよい。その場合、おたがいの山札を上からそれぞれ{n}枚ずつトラッシュする。（値 30、3）
    Entry {
        key: "のぞむなら、30ダメージを追加してよい。\
              その場合、おたがいの山札を上からそれぞれ3枚ずつトラッシュする。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(30),
            )))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(3),
                        store: Var(1),
                    },
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(3),
                        store: Var(2),
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 30）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 30）
    Entry {
        key: "のぞむなら、30ダメージを追加してよい。\
              その場合、このポケモンにも30ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(30))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Count(Var(0)), n(30)),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 30）
    // 規則 その場合、 ＋ 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    Entry {
        key: "のぞむなら、30ダメージを追加してよい。\
              その場合、このポケモンをねむりにする。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(30))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 30）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 30）
    Entry {
        key: "のぞむなら、30ダメージ追加。その場合、このポケモンにも30ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(30))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Count(Var(0)), n(30)),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 40）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "のぞむなら、40ダメージを追加してよい。\
              その場合、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Count(Var(0)), n(20)),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 40）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "のぞむなら、40ダメージ追加。その場合、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Count(Var(0)), n(20)),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 40）
    // 規則 その場合、 ＋ 句 自分の山札を上から{n}枚トラッシュする。（値 2）
    Entry {
        key: "のぞむなら、40ダメージ追加。\
              その場合、自分の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(2),
                    store: Var(1),
                },
            ))))
        },
    },
    // 全体 のぞむなら、{n}ダメージを追加し、相手のバトルポケモンを{condition}にしてよい。その場合、このポケモンにも{n}ダメージ。（値 50、マヒ、30）
    Entry {
        key: "のぞむなら、50ダメージを追加し、相手のバトルポケモンをマヒにしてよい。\
              その場合、このポケモンにも30ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(50),
            )))
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {n}ダメージ追加。（値 50）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "のぞむなら、50ダメージを追加してよい。\
              その場合、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(50))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Count(Var(0)), n(20)),
            )))
        },
    },
    // 全体 のぞむなら、おたがいの山札を上から{n}枚ずつトラッシュしてよい。その場合、そのトラッシュした中にあるエネルギーの枚数×{n}ダメージを追加。（値 3、40）
    Entry {
        key: "のぞむなら、おたがいの山札を上から3枚ずつトラッシュしてよい。\
              その場合、\
              そのトラッシュした中にあるエネルギーの枚数×40ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                    store: Var(1),
                },
            ])))
            .and(bonus_damage(mul(
                add(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    Expr::CountOf(
                        Var(1),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                ),
                n(40),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを2個トラッシュし、\
              100ダメージ追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(1),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(100))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}を{n}枚まで選び、トラッシュする。その場合、トラッシュした枚数×{n}ダメージ追加。（値 2、120、エネルギー）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを2枚まで選び、\
              トラッシュする。その場合、トラッシュした枚数×120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::Any,
                selection: Selection::UpTo(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(120))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 {n}ダメージ追加。（値 130）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーをすべてトラッシュし、\
              130ダメージ追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(1),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(130))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}をすべてトラッシュしてよい。その場合、{n}ダメージを追加。（値 70、エネルギー）
    Entry {
        key: "のぞむなら、\
              このポケモンについているエネルギーをすべてトラッシュしてよい。\
              その場合、70ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(70),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 規則 このポケモンについているエネルギーをすべて山札にもどして切り、 ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "のぞむなら、\
              このポケモンについているエネルギーをすべて山札にもどして切り、\
              80ダメージ追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(1),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(80))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ),
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 規則 このポケモンについているエネルギーをすべて手札にもどし、 ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーをすべて手札にもどし、\
              80ダメージ追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(1),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(80))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{type}エネルギーの数×{n}ダメージを追加してよい。その場合、自分の山札を上から{n}枚トラッシュする。（値 水、20、2）
    Entry {
        key: "のぞむなら、\
              このポケモンについている水エネルギーの数×20ダメージを追加してよい。\
              その場合、自分の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(bonus_damage(mul(
                mul(
                    min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                    Expr::EnergiesOf(Target::This, EnergyType::Water),
                ),
                n(20),
            )))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(2),
                    store: Var(1),
                },
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 規則 このポケモンについている{energy}を{n}個手札にもどし、（値 1、水エネルギー） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "のぞむなら、このポケモンについている水エネルギーを1個手札にもどし、\
              80ダメージ追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(1),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(80))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{type}エネルギーを{n}個選び、手札にもどしてよい。その場合、{n}ダメージを追加。（値 水、1、20）
    Entry {
        key: "のぞむなら、このポケモンについている水エネルギーを1個選び、\
              手札にもどしてよい。その場合、20ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(20),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{type}または{type}タイプのどちらかの基本エネルギーを{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 炎、雷、2、80）
    Entry {
        key: "のぞむなら、\
              このポケモンについている炎または雷タイプのどちらかの基本エネルギーを2枚\
              までトラッシュし、その枚数×80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                                selection: Selection::UpTo(n(2)),
                                store: Var(0),
                            },
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                                selection: Selection::UpTo(n(2)),
                                store: Var(0),
                            },
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    })),
                }),
                otherwise: Some(Box::new(Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                })),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(80))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}をすべてトラッシュしてよい。その場合、{n}ダメージを追加。（値 80、炎エネルギー）
    Entry {
        key: "のぞむなら、\
              このポケモンについている炎エネルギーをすべてトラッシュしてよい。\
              その場合、80ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(80),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}を{n}枚まで選び、トラッシュする。その場合、トラッシュした枚数×{n}ダメージ追加。（値 3、50、草エネルギー）
    Entry {
        key: "のぞむなら、このポケモンについている草エネルギーを3枚まで選び、\
              トラッシュする。その場合、トラッシュした枚数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Grass),
                selection: Selection::UpTo(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(50))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 3、鋼エネルギー） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "のぞむなら、このポケモンについている鋼エネルギーを3個トラッシュし、\
              150ダメージ追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(1),
            }))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(150))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
                        selection: Selection::Units(n(3)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}をすべてトラッシュしてよい。その場合、{n}ダメージを追加。（値 80、鋼エネルギー）
    Entry {
        key: "のぞむなら、\
              このポケモンについている鋼エネルギーをすべてトラッシュしてよい。\
              その場合、80ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(80),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}をすべてトラッシュしてよい。その場合、{n}ダメージを追加。（値 70、闘エネルギー）
    Entry {
        key: "のぞむなら、\
              このポケモンについている闘エネルギーをすべてトラッシュしてよい。\
              その場合、70ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(70),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 2、80、このポケモンについている雷エネルギー）
    Entry {
        key: "のぞむなら、このポケモンについている雷エネルギーを2枚までトラッシュし、\
              その枚数×80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                selection: Selection::UpTo(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(80))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}をすべてトラッシュしてよい。その場合、{n}ダメージを追加。（値 50、雷エネルギー）
    Entry {
        key: "のぞむなら、\
              このポケモンについている雷エネルギーをすべてトラッシュしてよい。\
              その場合、50ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(50),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンについている{energy}をすべてトラッシュしてよい。その場合、{n}ダメージを追加。（値 60、雷エネルギー）
    Entry {
        key: "のぞむなら、\
              このポケモンについている雷エネルギーをすべてトラッシュしてよい。\
              その場合、60ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(60),
            ))))
        },
    },
    // 全体 のぞむなら、このポケモンにも{n}ダメージを与え、相手のバトルポケモンを{condition}にする。（値 60、マヒ）
    Entry {
        key: "のぞむなら、このポケモンにも60ダメージを与え、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(optional(Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            }))
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 全体 のぞむなら、ウラになっている自分のサイドを1枚選び、オモテにする。その場合、{n}ダメージ追加。（対戦が終わるまで、そのサイドはオモテのまま。）（値 80）
    Entry {
        key: "のぞむなら、ウラになっている自分のサイドを1枚選び、オモテにする。\
              その場合、80ダメージ追加。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: true,
                },
            ])))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(80),
            ))))
        },
    },
    // 全体 のぞむなら、コインを1回投げてよい。オモテなら、{n}ダメージを追加。ウラなら、自分のベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力の計算をしない。］（値 120、20）
    Entry {
        key: "のぞむなら、コインを1回投げてよい。オモテなら、120ダメージを追加。\
              ウラなら、自分のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(optional(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            }))
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(120))))
            .and(also_damage_by(
                Target::Bench(PlayerSpec::You),
                mul(Expr::Tails(Var(0)), n(20)),
            )))
        },
    },
    // 全体 のぞむなら、ダメージを与えたあとに、このポケモンについている「{card_name}」をトラッシュする。その場合、次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 150）
    Entry {
        key: "のぞむなら、ダメージを与えたあとに、\
              このポケモンについている「{card_name}」をトラッシュする。\
              その場合、次の相手の番、\
              このポケモンが受けるワザのダメージは「-150」される。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::And(vec![
                    Cond::Compare(Expr::DamageDealt, Cmp::Ge, n(1)),
                    Cond::Matches(
                        Target::This,
                        PokemonFilter::AllOf(PokemonTraits {
                            tool: Some(p.card(0)?),
                            ..PokemonTraits::default()
                        }),
                    ),
                ]),
                optional(
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Tools(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ])
                    .and_then(continuous(
                        Target::This,
                        ContinuousEffect::DamageTaken {
                            amount: -150,
                            when: DamageCondition::Always,
                        },
                        Duration::OpponentsNextTurn,
                    )),
                ),
            )))
        },
    },
    // 全体 のぞむなら、ダメージを与える前に、コインを1回投げてよい。オモテなら、{n}ダメージ追加。ウラなら、このワザは失敗。（値 60）
    Entry {
        key: "のぞむなら、ダメージを与える前に、コインを1回投げてよい。\
              オモテなら、60ダメージを追加。ウラなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(optional(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::FailAttack,
                ),
            ])))
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(60)))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 2、60、自分のベンチポケモンについているエネルギー）
    Entry {
        key: "のぞむなら、\
              自分のベンチポケモンについているエネルギーを2枚までトラッシュし、\
              その枚数×60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                filter: CardFilter::Any,
                selection: Selection::UpTo(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(60))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 2、90、自分のベンチポケモンについている基本エネルギー）
    Entry {
        key: "のぞむなら、\
              自分のベンチポケモンについている基本エネルギーを2枚までトラッシュし、\
              その枚数×90ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                filter: CardFilter::BasicEnergy,
                selection: Selection::UpTo(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(90))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 全体 のぞむなら、自分の山札を上から{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 10、10）
    Entry {
        key: "のぞむなら、自分の山札を上から10枚までトラッシュし、\
              その枚数×10ダメージ追加。",
        build: |_| {
            Ok(
                before_damage(Effect::discard_deck_top_up_to(PlayerSpec::You, 10, Var(0)))
                    .and(bonus_damage(mul(Expr::Count(Var(0)), n(10)))),
            )
        },
    },
    // 全体 のぞむなら、自分の山札を上から1枚トラッシュしてよい。その場合、トラッシュしたカードが{energy}なら、{n}ダメージを追加。（値 50、炎エネルギー）
    Entry {
        key: "のぞむなら、自分の山札を上から1枚トラッシュしてよい。\
              その場合、トラッシュしたカードが炎エネルギーなら、50ダメージを追加。",
        build: |_| {
            Ok(before_damage(optional(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(1),
                store: Var(0),
            }))
            .and(bonus_damage(mul(
                Expr::CountOf(Var(0), CardFilter::EnergyOf(EnergyType::Fire)),
                n(50),
            ))))
        },
    },
    // 全体 のぞむなら、自分の山札を上から{n}枚までトラッシュする。その後、トラッシュした枚数×{n}ダメージ追加。（値 5、40）
    Entry {
        key: "のぞむなら、自分の山札を上から5枚までトラッシュする。\
              その後、トラッシュした枚数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(0),
                        store: Var(0),
                    },
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(1),
                        store: Var(0),
                    },
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(2),
                        store: Var(0),
                    },
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(3),
                        store: Var(0),
                    },
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(4),
                        store: Var(0),
                    },
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(5),
                        store: Var(0),
                    },
                ],
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40)))))
        },
    },
    // 全体 のぞむなら、自分の手札から「{card_name}」を1枚選び、トラッシュする。その場合、{n}ダメージ追加。（値 120）
    Entry {
        key: "のぞむなら、自分の手札から「{card_name}」を1枚選び、\
              トラッシュする。その場合、120ダメージ追加。",
        build: |p| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(1)),
                Destination::Discard,
                Var(0),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(120)))))
        },
    },
    // 全体 のぞむなら、自分の手札から「{card_name}」を1枚選び、相手に見せる。その場合、{n}ダメージ追加。（値 120）
    Entry {
        key: "のぞむなら、自分の手札から「{card_name}」を1枚選び、\
              相手に見せる。その場合、120ダメージ追加。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                    selection: Selection::UpTo(n(1)),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(120)))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 3、30、自分の手札からエネルギー）
    Entry {
        key: "のぞむなら、自分の手札からエネルギーを3枚までトラッシュし、\
              その枚数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(3)),
                Destination::Discard,
                Var(0),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(30)))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 3、70、自分の手札からエネルギー）
    Entry {
        key: "のぞむなら、自分の手札からエネルギーを3枚までトラッシュし、\
              その枚数×70ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(3)),
                Destination::Discard,
                Var(0),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(70)))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ追加。（値 4、40、自分の手札からエネルギー）
    Entry {
        key: "のぞむなら、自分の手札からエネルギーを4枚までトラッシュし、\
              その枚数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(4)),
                Destination::Discard,
                Var(0),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40)))))
        },
    },
    // 全体 のぞむなら、自分の手札をすべてトラッシュする。トラッシュした場合、{n}ダメージ追加。（値 120）
    Entry {
        key: "のぞむなら、自分の手札をすべてトラッシュする。\
              トラッシュした場合、120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                }),
            ))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(120),
            )))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 100）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 100)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 100）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(100)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 10）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 10)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 20）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 20)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 20）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×20ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 20）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×20ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 30）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 40）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 40）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×40ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40))))
            .and(gx_attack()))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 50）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 50）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 50）
    // 規則 （同じコインの）最初のコインがウラなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×50ダメージ追加。\
              最初のコインがウラなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Eq, n(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 60）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 70）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 70)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 80）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 90）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 90）
    // 規則 （同じコインの）最初のコインがウラなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×90ダメージ。\
              最初のコインがウラなら、相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Eq, n(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 10）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 10)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 20）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 20)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 20）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×20ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 30）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 50）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 90）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90)))
        },
    },
    // 全体 ウラになっている自分のサイドを1枚選び、そのサイドをオモテにする。そのカードがポケモンなら、{n}ダメージを追加。（対戦が終わるまで、そのサイドはオモテのまま。）（値 60）
    Entry {
        key: "ウラになっている自分のサイドを1枚選び、そのサイドをオモテにする。\
              そのカードがポケモンなら、60ダメージを追加。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: true,
                },
            ]))
            .and(bonus_damage(mul(
                Expr::CountOf(Var(0), CardFilter::Pokemon),
                n(60),
            ))))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このワザは失敗。
    Entry {
        key: "コインを1回投げ、ウラなら失敗。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::FailAttack,
            ))))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 10）
    Entry {
        key: "コインを1回投げウラなら、このポケモンにも10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(10)),
            )))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "コインを1回投げウラなら、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(20)),
            )))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 30）
    Entry {
        key: "コインを1回投げウラなら、このポケモンにも30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(30)),
            )))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 50）
    Entry {
        key: "コインを1回投げウラなら、このポケモンにも50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(50)),
            )))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 60）
    Entry {
        key: "コインを1回投げウラなら、このポケモンにも60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(60)),
            )))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このワザは失敗。
    Entry {
        key: "コインを1回投げウラなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::FailAttack,
            ))))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このワザは失敗。
    // 規則 （同じコインの）オモテなら、 ＋ 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    Entry {
        key: "コインを1回投げウラなら、このワザは失敗。\
              オモテなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::FailAttack,
            )))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::seq([
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                ]),
            ))))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このワザは失敗。
    // 規則 （同じコインの）オモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げウラなら、このワザは失敗。\
              オモテなら、相手のバトルポケモンについているエネルギーを、\
              1個トラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::FailAttack,
            )))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(1),
                ),
            ))))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このワザは失敗。
    // 規則 （同じコインの）オモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げウラなら、このワザは失敗。\
              オモテなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::FailAttack,
            )))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "コインを1回投げオモテなら、100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(100)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 10）
    Entry {
        key: "コインを1回投げオモテなら、10ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(10)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 10）
    // 規則 （同じコインの）ウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 10）
    Entry {
        key: "コインを1回投げオモテなら、10ダメージを追加。\
              ウラなら、このポケモンにも10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(10))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(10)),
            )))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 10） ＋ 句 {who}のHPを「{n}」回復する。（値 10、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、10ダメージを追加し、\
              このポケモンのHPを「10」回復する。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(1)), n(10))))
            .and(effects(Effect::when(
                Cond::heads(Var(1)),
                Effect::Heal {
                    target: Target::This,
                    amount: n(10),
                },
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 10）
    Entry {
        key: "コインを1回投げオモテなら、10ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(10)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 140）
    // 規則 （同じコインの）ウラなら、 ＋ 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "コインを1回投げオモテなら、140ダメージ追加。\
              ウラなら、次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(140))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OwnNextTurn,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "コインを1回投げオモテなら、150ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(150)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 20） ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージを追加。\
              さらに相手のバトルポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(1)), n(20))))
            .and(effects(Effect::when(
                Cond::heads(Var(1)),
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 20）
    // 規則 （同じコインの）ウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージを追加。\
              ウラなら、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(20)),
            )))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 20） ＋ 句 {who}のHPを「{n}」回復する。（値 20、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージを追加し、\
              このポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(1)), n(20))))
            .and(effects(Effect::when(
                Cond::heads(Var(1)),
                Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 20） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージを追加し、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20))))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 20） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージを追加し、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20))))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 20）
    // 規則 （同じコインの）ウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "コインを1回投げオモテなら、20ダメージ追加。\
              ウラなら、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(20)),
            )))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 30）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージを追加。\
              ウラなら、相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 30）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージを追加。\
              ウラなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージを追加し、\
              このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(1)), n(30))))
            .and(effects(Effect::when(
                Cond::heads(Var(1)),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージを追加し、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30))))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 30）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージ追加。\
              ウラなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、30ダメージ追加し、\
              このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(1)), n(30))))
            .and(effects(Effect::when(
                Cond::heads(Var(1)),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "コインを1回投げオモテなら、40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 40）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、40ダメージを追加。\
              ウラなら、相手のバトルポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(1),
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 40）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、40ダメージを追加。\
              ウラなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 40） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、40ダメージを追加し、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40))))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "コインを1回投げオモテなら、40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 40）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、40ダメージ追加。\
              ウラなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "コインを1回投げオモテなら、50ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "コインを1回投げオモテなら、50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "コインを1回投げオモテなら、60ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(60)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "コインを1回投げオモテなら、60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(60)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 60）
    // 規則 （同じコインの）ウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 20）
    Entry {
        key: "コインを1回投げオモテなら、60ダメージ追加。\
              ウラなら、このポケモンにも20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(60))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(20)),
            )))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 60）
    // 規則 （同じコインの）ウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 60）
    Entry {
        key: "コインを1回投げオモテなら、60ダメージ追加。\
              ウラなら、このポケモンにも60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(60))))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(60)),
            )))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "コインを1回投げオモテなら、70ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(70)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "コインを1回投げオモテなら、80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(80)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "コインを1回投げオモテなら、90ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(90)))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 規則 {n}ダメージ追加し、（値 90） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、90ダメージ追加し、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(90))))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 全体 コインを1回投げオモテなら、{count}×{n}ダメージ。（値 水、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "コインを1回投げオモテなら、\
              このポケモンについている水エネルギーの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(times_damage(
                mul(
                    Expr::Heads(Var(0)),
                    Expr::EnergiesOf(Target::This, EnergyType::Water),
                ),
                30,
            )))
        },
    },
    // 全体 コインを1回投げオモテなら、{count}×{n}ダメージ。（値 10、このポケモンにのっているダメカンの数）
    Entry {
        key: "コインを1回投げオモテなら、\
              このポケモンにのっているダメカンの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(times_damage(
                mul(Expr::Heads(Var(0)), Expr::DamageCounters(Target::This)),
                10,
            )))
        },
    },
    // 全体 コインを1回投げオモテなら、{count}×{n}ダメージ。（値 20、このポケモンにのっているダメカンの数）
    Entry {
        key: "コインを1回投げオモテなら、\
              このポケモンにのっているダメカンの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(times_damage(
                mul(Expr::Heads(Var(0)), Expr::DamageCounters(Target::This)),
                20,
            )))
        },
    },
    // 全体 コインを1回投げオモテなら、相手のバトルポケモンに{n}ダメージ。ウラなら、このポケモンに{n}ダメージ。（値 30、30）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンに30ダメージ。\
              ウラなら、このポケモンに30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Active(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(30)),
            ))
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(30)),
            ))
            .and(unprinted()))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモン1匹にも、10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(before_damage(Effect::when(
                Cond::heads(Var(1)),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            )))
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              そのポケモンにも20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(before_damage(Effect::when(
                Cond::heads(Var(1)),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            )))
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}にも、それぞれ{n}ダメージ。（値 30、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモン全員にも、\
              それぞれ30ダメージ。［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Bench(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(30)),
            )))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを1回投げオモテなら、相手のポケモン1匹に、10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(1),
            })
            .and(before_damage(Effect::when(
                Cond::heads(Var(1)),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            )))
            .and(also_damage(Target::Chosen(Var(0)), 10))
            .and(unprinted()))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}に、それぞれ{n}ダメージ。（値 10、自分のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを1回投げオモテなら、相手のポケモン全員に、それぞれ10ダメージ。\
              ウラなら、自分のポケモン全員に、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Field(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(10)),
            ))
            .and(also_damage_by(
                Target::Field(PlayerSpec::You),
                mul(Expr::Tails(Var(0)), n(10)),
            ))
            .and(unprinted()))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを1回投げオモテなら、相手のポケモン全員に、それぞれ10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Field(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(10)),
            ))
            .and(unprinted()))
        },
    },
    // 全体 コインを1回投げオモテなら、{count}×{n}ダメージ。（値 10、自分のベンチポケモンにのっているダメカンの数）
    Entry {
        key: "コインを1回投げオモテなら、\
              自分のベンチポケモン全員にのっているダメカンの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(times_damage(
                mul(
                    Expr::Heads(Var(0)),
                    Expr::DamageCounters(Target::Bench(PlayerSpec::You)),
                ),
                10,
            )))
        },
    },
    // 全体 コインを{n}回投げ、1回でもウラなら、このワザは失敗。（値 2）
    Entry {
        key: "コインを2回投げ、1回でもウラなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::FailAttack,
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてウラなら、（値 2） ＋ 句 このポケモンにも{n}ダメージ。（値 80）
    Entry {
        key: "コインを2回投げ、すべてウラなら、このポケモンにも80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(min(sub(add(Expr::Tails(Var(0)), n(1)), n(2)), n(1)), n(80)),
            )))
        },
    },
    // 規則 コインを{n}回投げ、すべてウラなら、（値 2） ＋ 句 このポケモンにも{n}ダメージ。（値 90）
    Entry {
        key: "コインを2回投げ、すべてウラなら、このポケモンにも90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(min(sub(add(Expr::Tails(Var(0)), n(1)), n(2)), n(1)), n(90)),
            )))
        },
    },
    // 規則 コインを{n}回投げ、すべてウラなら、（値 2） ＋ 句 このワザは失敗。
    Entry {
        key: "コインを2回投げ、すべてウラなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(2)),
                Effect::FailAttack,
            ))))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Heads(Var(0)), n(1)), n(2)), n(1)),
                n(100),
            ))))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、150ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Heads(Var(0)), n(1)), n(2)), n(1)),
                n(150),
            ))))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、160ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Heads(Var(0)), n(1)), n(2)), n(1)),
                n(160),
            ))))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、20ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Heads(Var(0)), n(1)), n(2)), n(1)),
                n(20),
            ))))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Heads(Var(0)), n(1)), n(2)), n(1)),
                n(30),
            ))))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Heads(Var(0)), n(1)), n(2)), n(1)),
                n(40),
            ))))
        },
    },
    // 全体 コインを{n}回投げ、すべてオモテなら、相手のバトルポケモンを{condition}にする。すべてウラなら、このワザは失敗。（値 2、マヒ）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、相手のバトルポケモンをマヒにする。\
              すべてウラなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(2)),
                    Effect::FailAttack,
                ),
            ]))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Ge, n(2)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、100）
    Entry {
        key: "コインを2回投げ、オモテの数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 100)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、10）
    Entry {
        key: "コインを2回投げ、オモテの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 10)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、10）
    Entry {
        key: "コインを2回投げ、オモテの数×10ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(10)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、120）
    Entry {
        key: "コインを2回投げ、オモテの数×120ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 120)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、20）
    Entry {
        key: "コインを2回投げ、オモテの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 20)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、20）
    Entry {
        key: "コインを2回投げ、オモテの数×20ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、20）
    Entry {
        key: "コインを2回投げ、オモテの数×20ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(20)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、30）
    Entry {
        key: "コインを2回投げ、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、30）
    Entry {
        key: "コインを2回投げ、オモテの数×30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、30）
    Entry {
        key: "コインを2回投げ、オモテの数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、40）
    Entry {
        key: "コインを2回投げ、オモテの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、40）
    // 規則 （同じコインの）1回でもオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを2回投げ、オモテの数×40ダメージ。\
              1回でもオモテなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、40）
    // 句 相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。
    Entry {
        key: "コインを2回投げ、オモテの数×40ダメージ。\
              相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40))
            .and(effects(Effect::Heal {
                target: Target::This,
                amount: Expr::DamageDealt,
            })))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、40）
    Entry {
        key: "コインを2回投げ、オモテの数×40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、40）
    Entry {
        key: "コインを2回投げ、オモテの数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、50）
    Entry {
        key: "コインを2回投げ、オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、50）
    Entry {
        key: "コインを2回投げ、オモテの数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、60）
    Entry {
        key: "コインを2回投げ、オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、60）
    Entry {
        key: "コインを2回投げ、オモテの数×60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(60)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、70）
    Entry {
        key: "コインを2回投げ、オモテの数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 70)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、70）
    // 規則 （同じコインの）1回でもオモテなら、 ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "コインを2回投げ、オモテの数×70ダメージ。\
              1回でもオモテなら、相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 70))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、80）
    Entry {
        key: "コインを2回投げ、オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、90）
    Entry {
        key: "コインを2回投げ、オモテの数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、90）
    // 規則 （同じコインの）1回でもオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを2回投げ、オモテの数×90ダメージ。\
              1回でもオモテなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90))
            .and(effects(Effect::when(
                Cond::heads(Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 2、90）
    // 規則 （同じコインの）すべてウラなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを2回投げ、オモテの数×90ダメージ。\
              すべてウラなら、相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 90))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Eq, n(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、90）
    Entry {
        key: "コインを2回投げ、オモテの数×90ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(90)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、100）
    Entry {
        key: "コインを3回投げ、オモテの数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 100)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、10）
    Entry {
        key: "コインを3回投げ、オモテの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 10)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージを、相手のポケモン全員に、それぞれ与える。（値 3、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを3回投げ、オモテの数×10ダメージを、相手のポケモン全員に、\
              それぞれ与える。［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Field(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(10)),
            ))
            .and(unprinted()))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージを、相手のポケモン全員に、それぞれ与える。（値 3、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを3回投げ、オモテの数×10ダメージを、\
              相手のポケモン全員にそれぞれ与える。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Field(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(10)),
            ))
            .and(unprinted()))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージを、相手のポケモン全員に、それぞれ与える。（値 3、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを3回投げ、オモテの数×10ダメージを、\
              相手のポケモン全員にそれぞれ与える。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Field(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(10)),
            ))
            .and(unprinted()))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、120）
    Entry {
        key: "コインを3回投げ、オモテの数×120ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 120)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、150）
    Entry {
        key: "コインを3回投げ、オモテの数×150ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 150)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、20）
    Entry {
        key: "コインを3回投げ、オモテの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 20)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージを、相手のポケモン1匹に与える。（値 3、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを3回投げ、オモテの数×20ダメージを、\
              相手のポケモン1匹に与える。［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
            ]))
            .and(also_damage_by(
                Target::Chosen(Var(1)),
                mul(Expr::Heads(Var(0)), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージを、相手のポケモン全員に、それぞれ与える。（値 3、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "コインを3回投げ、オモテの数×20ダメージを、\
              相手のポケモン全員にそれぞれ与える。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Field(PlayerSpec::Opponent),
                mul(Expr::Heads(Var(0)), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、30）
    Entry {
        key: "コインを3回投げ、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、30）
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "コインを3回投げ、オモテの数×30ダメージ。\
              このポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30))
            .and(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Confused,
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、40）
    Entry {
        key: "コインを3回投げ、オモテの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、40）
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "コインを3回投げ、オモテの数×40ダメージ。\
              このポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40))
            .and(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Confused,
            ))))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数×{n}ダメージ。すべてオモテなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。（値 3、40）
    Entry {
        key: "コインを3回投げ、オモテの数×40ダメージ。\
              すべてオモテなら、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Eq, n(3)),
                Effect::seq([
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                ]),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 3、40）
    Entry {
        key: "コインを3回投げ、オモテの数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(40)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、50）
    Entry {
        key: "コインを3回投げ、オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、50）
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "コインを3回投げ、オモテの数×50ダメージ。\
              このポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50))
            .and(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Confused,
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、60）
    Entry {
        key: "コインを3回投げ、オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、60）
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "コインを3回投げ、オモテの数×60ダメージ。\
              このポケモンをこんらんにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60))
            .and(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Confused,
            ))))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数×{n}ダメージ。すべてオモテなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。（値 3、60）
    Entry {
        key: "コインを3回投げ、オモテの数×60ダメージ。\
              すべてオモテなら、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Eq, n(3)),
                Effect::seq([
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                ]),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 3、60）
    Entry {
        key: "コインを3回投げ、オモテの数×60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(60)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、70）
    Entry {
        key: "コインを3回投げ、オモテの数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 70)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、80）
    Entry {
        key: "コインを3回投げ、オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、80）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "コインを3回投げ、オモテの数×80ダメージ。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80))
            .and(effects(Effect::switch_own_active(Var(1)))))
        },
    },
    // 全体 コインを3回投げる。オモテが1回なら、{n}ダメージ追加。オモテが2回なら、{n}ダメージ追加。すべてオモテなら、{n}ダメージ追加。（値 10、30、60）
    Entry {
        key: "コインを3回投げる。オモテが1回なら、10ダメージを追加。\
              オモテが2回なら、30ダメージを追加。\
              すべてオモテなら、60ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(add(
                add(
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(1)), n(1)),
                                    min(sub(n(1), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(10),
                    ),
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(2)), n(1)),
                                    min(sub(n(2), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(30),
                    ),
                ),
                mul(
                    sub(
                        n(1),
                        min(
                            add(
                                min(sub(Expr::Heads(Var(0)), n(3)), n(1)),
                                min(sub(n(3), Expr::Heads(Var(0))), n(1)),
                            ),
                            n(1),
                        ),
                    ),
                    n(60),
                ),
            ))))
        },
    },
    // 全体 コインを3回投げる。オモテが1回なら、{n}ダメージ追加。オモテが2回なら、{n}ダメージ追加。すべてオモテなら、{n}ダメージ追加。（値 20、50、70）
    Entry {
        key: "コインを3回投げる。オモテが1回なら、20ダメージ追加。\
              オモテが2回なら、50ダメージ追加。すべてオモテなら、70ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(add(
                add(
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(1)), n(1)),
                                    min(sub(n(1), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(20),
                    ),
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(2)), n(1)),
                                    min(sub(n(2), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(50),
                    ),
                ),
                mul(
                    sub(
                        n(1),
                        min(
                            add(
                                min(sub(Expr::Heads(Var(0)), n(3)), n(1)),
                                min(sub(n(3), Expr::Heads(Var(0))), n(1)),
                            ),
                            n(1),
                        ),
                    ),
                    n(70),
                ),
            ))))
        },
    },
    // 全体 コインを3回投げる。オモテが1回なら、{n}ダメージ追加。オモテが2回なら、{n}ダメージ追加。すべてオモテなら、{n}ダメージ追加。（値 20、50、80）
    Entry {
        key: "コインを3回投げる。オモテが1回なら、20ダメージ追加。\
              オモテが2回なら、50ダメージ追加。すべてオモテなら、80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(add(
                add(
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(1)), n(1)),
                                    min(sub(n(1), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(20),
                    ),
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(2)), n(1)),
                                    min(sub(n(2), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(50),
                    ),
                ),
                mul(
                    sub(
                        n(1),
                        min(
                            add(
                                min(sub(Expr::Heads(Var(0)), n(3)), n(1)),
                                min(sub(n(3), Expr::Heads(Var(0))), n(1)),
                            ),
                            n(1),
                        ),
                    ),
                    n(80),
                ),
            ))))
        },
    },
    // 全体 コインを3回投げる。オモテが1回なら、{n}ダメージ追加。オモテが2回なら、{n}ダメージ追加。すべてオモテなら、{n}ダメージ追加。（値 20、60、120）
    Entry {
        key: "コインを3回投げる。オモテが1回なら、20ダメージ追加。\
              オモテが2回なら、60ダメージ追加。\
              すべてオモテなら、120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(add(
                add(
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(1)), n(1)),
                                    min(sub(n(1), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(20),
                    ),
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(2)), n(1)),
                                    min(sub(n(2), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(60),
                    ),
                ),
                mul(
                    sub(
                        n(1),
                        min(
                            add(
                                min(sub(Expr::Heads(Var(0)), n(3)), n(1)),
                                min(sub(n(3), Expr::Heads(Var(0))), n(1)),
                            ),
                            n(1),
                        ),
                    ),
                    n(120),
                ),
            ))))
        },
    },
    // 全体 コインを3回投げる。オモテが1回なら、{n}ダメージ追加。オモテが2回なら、{n}ダメージ追加。すべてオモテなら、{n}ダメージ追加。（値 20、70、140）
    Entry {
        key: "コインを3回投げる。オモテが1回なら、20ダメージ追加。\
              オモテが2回なら、70ダメージ追加。\
              すべてオモテなら、140ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(add(
                add(
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(1)), n(1)),
                                    min(sub(n(1), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(20),
                    ),
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(2)), n(1)),
                                    min(sub(n(2), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(70),
                    ),
                ),
                mul(
                    sub(
                        n(1),
                        min(
                            add(
                                min(sub(Expr::Heads(Var(0)), n(3)), n(1)),
                                min(sub(n(3), Expr::Heads(Var(0))), n(1)),
                            ),
                            n(1),
                        ),
                    ),
                    n(140),
                ),
            ))))
        },
    },
    // 全体 コインを3回投げる。オモテが1回なら、{n}ダメージ追加。オモテが2回なら、{n}ダメージ追加。すべてオモテなら、{n}ダメージ追加。（値 40、80、150）
    Entry {
        key: "コインを3回投げる。オモテが1回なら、40ダメージ追加。\
              オモテが2回なら、80ダメージ追加。\
              すべてオモテなら、150ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(bonus_damage(add(
                add(
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(1)), n(1)),
                                    min(sub(n(1), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(40),
                    ),
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(2)), n(1)),
                                    min(sub(n(2), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(80),
                    ),
                ),
                mul(
                    sub(
                        n(1),
                        min(
                            add(
                                min(sub(Expr::Heads(Var(0)), n(3)), n(1)),
                                min(sub(n(3), Expr::Heads(Var(0))), n(1)),
                            ),
                            n(1),
                        ),
                    ),
                    n(150),
                ),
            ))))
        },
    },
    // 全体 コインを{n}回投げる。オモテの数が1回なら{n}ダメージ、オモテの数が2回なら{n}ダメージ、すべてオモテなら{n}ダメージを、相手のバトルポケモンに与える。（値 3、10、30、60）
    Entry {
        key: "コインを3回投げる。\
              オモテの数が1回なら10ダメージ、オモテの数が2回なら30ダメージ、\
              すべてオモテなら60ダメージを、相手のバトルポケモンに与える。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Active(PlayerSpec::Opponent),
                add(
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(sub(Expr::Heads(Var(0)), n(1)), n(1)),
                                    min(sub(n(1), Expr::Heads(Var(0))), n(1)),
                                ),
                                n(1),
                            ),
                        ),
                        n(10),
                    ),
                    add(
                        mul(
                            sub(
                                n(1),
                                min(
                                    add(
                                        min(sub(Expr::Heads(Var(0)), n(2)), n(1)),
                                        min(sub(n(2), Expr::Heads(Var(0))), n(1)),
                                    ),
                                    n(1),
                                ),
                            ),
                            n(30),
                        ),
                        mul(
                            sub(
                                n(1),
                                min(
                                    add(
                                        min(sub(Expr::Heads(Var(0)), n(3)), n(1)),
                                        min(sub(n(3), Expr::Heads(Var(0))), n(1)),
                                    ),
                                    n(1),
                                ),
                            ),
                            n(60),
                        ),
                    ),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、40）
    Entry {
        key: "コインを3回投げオモテの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 3、10）
    Entry {
        key: "コインを3枚投げ、「おもて」の数×10のダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 10)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、100）
    Entry {
        key: "コインを4回投げ、オモテの数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 100)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、10）
    Entry {
        key: "コインを4回投げ、オモテの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 10)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、20）
    Entry {
        key: "コインを4回投げ、オモテの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 20)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、30）
    Entry {
        key: "コインを4回投げ、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、30）
    // 規則 （同じコインの）オモテが2回以上なら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを4回投げ、オモテの数×30ダメージ。\
              オモテが2回以上なら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Ge, n(2)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、40）
    Entry {
        key: "コインを4回投げ、オモテの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、50）
    Entry {
        key: "コインを4回投げ、オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、50）
    // 規則 （同じコインの）オモテが2回以上なら、 ＋ 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    Entry {
        key: "コインを4回投げ、オモテの数×50ダメージ。\
              オモテが2回以上なら、相手のバトルポケモンをどくにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Ge, n(2)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、50）
    // 規則 （同じコインの）オモテが2回以上なら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを4回投げ、オモテの数×50ダメージ。\
              オモテが2回以上なら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Ge, n(2)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 4、50）
    Entry {
        key: "コインを4回投げ、オモテの数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、60）
    Entry {
        key: "コインを4回投げ、オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、60）
    // 規則 （同じコインの）オモテが2回以上なら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを4回投げ、オモテの数×60ダメージ。\
              オモテが2回以上なら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Heads(Var(0)), Cmp::Ge, n(2)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、70）
    Entry {
        key: "コインを4回投げ、オモテの数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 70)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、80）
    Entry {
        key: "コインを4回投げ、オモテの数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 80)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 4、50）
    Entry {
        key: "コインを4回投げオモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 50)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 5、10）
    Entry {
        key: "コインを5回投げ、オモテの数×10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(5)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 10)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 5、20）
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "コインを5回投げ、オモテの数×20ダメージ。\
              次の自分の番、このポケモンはワザを使えない。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(5)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 20))
            .and(effects(continuous(
                Target::This,
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OwnNextTurn,
            ))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 5、30）
    Entry {
        key: "コインを5回投げ、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(5)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ。（値 5、40）
    Entry {
        key: "コインを5回投げ、オモテの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(5)),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 40)))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンにも{n}ダメージ。（値 10）
    Entry {
        key: "コインを投げて「うら」なら、自分にも10ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::This,
                mul(Expr::Tails(Var(0)), n(10)),
            )))
        },
    },
    // 全体 ダメカンがのっているおたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 40）
    Entry {
        key: "ダメカンがのっているおたがいのベンチポケモン全員にも、\
              それぞれ40ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    store: Var(1),
                },
            ]))
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(also_damage(Target::Chosen(Var(1)), 40)))
        },
    },
    // 全体 ダメカンがのっているおたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 60）
    Entry {
        key: "ダメカンがのっているおたがいのベンチポケモン全員にも、\
              それぞれ60ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    store: Var(1),
                },
            ]))
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(also_damage(Target::Chosen(Var(1)), 60)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン1匹にも、100ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 100)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン1匹にも、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 120)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン1匹にも、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、80）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン1匹にも、80ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 80)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン1匹にも、90ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 90)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン全員にも、それぞれ{n}ダメージ。（値 20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン全員にも、それぞれ{n}ダメージ。（値 20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン全員にも、それぞれ{n}ダメージ。（値 30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン全員にも、それぞれ{n}ダメージ。（値 30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 ダメカンがのっている相手のポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のポケモン1匹に、100ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 100))
            .and(unprinted()))
        },
    },
    // 句 ダメカンがのっている相手のポケモン{n}匹に、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のポケモン1匹に、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 ダメカンがのっている相手のポケモン{n}匹に、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のポケモン1匹に、90ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 90))
            .and(unprinted()))
        },
    },
    // 句 ダメカンがのっている相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 3、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のポケモン3匹に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(3)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 ダメカンがのっている相手のポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のポケモンを1匹選び、50ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 ダメカンがのっている相手のポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "ダメカンがのっている相手のポケモンを1匹選び、50ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Damaged,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、ダメカンがのっている自分のベンチポケモンの数）
    Entry {
        key: "ダメカンがのっている自分のベンチポケモンの数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、ダメカンがのっている自分のベンチポケモンの数）
    Entry {
        key: "ダメカンがのっている自分のベンチポケモンの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                },
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、ダメカンがのっている自分のベンチポケモンの数）
    Entry {
        key: "ダメカンがのっている自分のベンチポケモンの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                },
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 2、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "ダメージを与えるとき、\
              すでに相手のバトルポケモンにダメカンが2個以上のっているなら、\
              40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(2),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "ダメージを与えるとき、\
              すでに相手のバトルポケモンにダメカンがのっているなら、\
              30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "ダメージを与えるとき、\
              すでに相手のバトルポケモンにダメカンがのっているなら、\
              40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "ダメージを与えるとき、\
              すでに相手のバトルポケモンにダメカンがのっているなら、\
              50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "ダメージを与えるとき、\
              すでに相手のバトルポケモンにダメカンがのっているなら、\
              60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "ダメージを与えるとき、\
              すでに相手のバトルポケモンにダメカンがのっているなら、\
              80ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 全体 ダメージを与える前に、このポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュできないなら、このワザは失敗。
    Entry {
        key: "ダメージを与える前に、\
              このポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Not(Box::new(Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::This),
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ))),
                    Effect::FailAttack,
                ),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 全体 ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を、すべてトラッシュする。
    Entry {
        key: "ダメージを与える前に、\
              相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」\
              を、すべてトラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 全体 ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、{n}ダメージ追加。（値 120）
    Entry {
        key: "ダメージを与える前に、\
              相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュした場合、120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Cond::Not(Box::new(Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ))),
                ]))),
                n(120),
            ))))
        },
    },
    // 全体 ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、{n}ダメージ追加。（値 70）
    Entry {
        key: "ダメージを与える前に、\
              相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュした場合、70ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Cond::Not(Box::new(Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ))),
                ]))),
                n(70),
            ))))
        },
    },
    // 全体 ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、相手のバトルポケモンを{condition}にする。（値 マヒ）
    Entry {
        key: "ダメージを与える前に、\
              相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュした場合、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(before_damage(
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                )),
            ))
        },
    },
    // 規則 ダメージを与える前に、 ＋ 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ追加。（値 40、自分の場のポケモンについている「ポケモンのどうぐ」）
    Entry {
        key: "ダメージを与える前に、\
              自分の場のポケモンについている「ポケモンのどうぐ」を好きなだけトラッシュ\
              し、その枚数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40)))))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "ワザ「りんしょう」を持つ自分のポケモンの数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "ワザ「りんしょう」を持つ自分のポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "ワザ「りんしょう」を持つ自分のポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "ワザ「りんしょう」を持つ自分のポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                50,
            ))
        },
    },
    // 全体 前の相手の番に、このポケモンが受けたワザのダメージと同じダメージを、相手のバトルポケモンに与える。
    Entry {
        key: "前の相手の番に、このポケモンがワザのダメージを受けていたなら、\
              そのダメージと同じダメージを、相手のバトルポケモンに与える。",
        build: |_| {
            Ok(also_damage_by(
                Target::Active(PlayerSpec::Opponent),
                mul(Expr::AttackDamageTaken(Target::This), n(10)),
            )
            .and(unprinted()))
        },
    },
    // 全体 前の相手の番に、このポケモンが受けたワザのダメージと同じダメージを、相手のバトルポケモンに与える。
    Entry {
        key: "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージを、\
              相手のバトルポケモンに与える。",
        build: |_| {
            Ok(also_damage_by(
                Target::Active(PlayerSpec::Opponent),
                mul(Expr::AttackDamageTaken(Target::This), n(10)),
            )
            .and(unprinted()))
        },
    },
    // 全体 前の相手の番に、このポケモンが受けたワザのダメージと同じダメージ追加。
    Entry {
        key: "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::AttackDamageTaken(Target::This),
                n(10),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分の{kind}がきぜつしていた（値 「ヒビキのポケモン」） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "前の相手の番に、ワザのダメージで、\
              自分の「ヒビキのポケモン」がきぜつしていたなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::WithTag(owned_by("ヒビキ")?),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分の{kind}がきぜつしていた（値 「ホップのポケモン」） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "前の相手の番に、ワザのダメージで、\
              自分の「ホップのポケモン」がきぜつしていたなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::WithTag(owned_by("ホップ")?),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(160),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              80ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 規則 {n}ダメージ追加し、（値 90） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              90ダメージ追加し、相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(90),
            ))
            .and(effects(Effect::when(
                Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 規則 {n}ダメージ追加し、（値 90） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              90ダメージ追加し、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(90),
            ))
            .and(effects(Effect::when(
                Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ))))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分の{kind}がきぜつしていた（値 草ポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分の草ポケモンがきぜつしていたなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::OfType(EnergyType::Grass),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分の{kind}がきぜつしていた（値 超ポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分の超ポケモンがきぜつしていたなら、\
              70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::OfType(EnergyType::Psychic),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分の{kind}がきぜつしていた（値 闘ポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分の闘ポケモンがきぜつしていたなら、\
              120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::OfType(EnergyType::Fighting),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分の{kind}がきぜつしていた（値 闘ポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分の闘ポケモンがきぜつしていたなら、\
              70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::OfType(EnergyType::Fighting),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                })),
                n(70),
            )))
        },
    },
    // 全体 前の相手の番に、相手がとったサイドの枚数×{n}ダメージ追加。（値 100）
    Entry {
        key: "前の相手の番に、相手がとったサイドの枚数×100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PrizesTakenLastTurn(PlayerSpec::Opponent),
                n(100),
            )))
        },
    },
    // 全体 前の相手の番に、相手がとったサイドの枚数×{n}ダメージ追加。（値 50）
    Entry {
        key: "前の相手の番に、相手がとったサイドの枚数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PrizesTakenLastTurn(PlayerSpec::Opponent),
                n(50),
            )))
        },
    },
    // 全体 前の相手の番に、相手がとったサイドの枚数×{n}ダメージ追加。（値 60）
    Entry {
        key: "前の相手の番に、相手がとったサイドの枚数×60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PrizesTakenLastTurn(PlayerSpec::Opponent),
                n(60),
            )))
        },
    },
    // 全体 前の相手の番に、相手がとったサイドの枚数×{n}ダメージ追加。（値 80）
    Entry {
        key: "前の相手の番に、相手がとったサイドの枚数×80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PrizesTakenLastTurn(PlayerSpec::Opponent),
                n(80),
            )))
        },
    },
    // 全体 前の相手の番に、相手のバトルポケモンが、ベンチからバトル場に出ていたなら、{n}ダメージ追加。（値 120）
    Entry {
        key: "前の相手の番に、相手のバトルポケモンが、\
              ベンチからバトル場に出ていたなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::MovedFromBenchLastTurn(Target::Active(
                    PlayerSpec::Opponent,
                )))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：前の相手の番に、自分のポケモンがきぜつしていた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "前の相手の番に、自分のポケモンがきぜつしていたなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::KnockedOutLastTurn(PlayerSpec::You))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：前の自分の番、このポケモンが「{card_name}」を使っていた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "前の自分の番、このポケモンが「{card_name}」を使っていたなら、\
              120ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::This,
                    attack: Some(p.card_name(0)?.to_owned()),
                })),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：前の自分の番、このポケモンが「{card_name}」を使っていた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "前の自分の番、このポケモンが「{card_name}」を使っていたなら、\
              80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::This,
                    attack: Some(p.card_name(0)?.to_owned()),
                })),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：前の自分の番、このポケモンが「{card_name}」を使っていた ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "前の自分の番、このポケモンが「{card_name}」を使っていたなら、\
              90ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::This,
                    attack: Some(p.card_name(0)?.to_owned()),
                })),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：前の自分の番、このポケモン以外の{kind}がワザを使っていた（値 「れんげき」のポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "前の自分の番、\
              このポケモン以外の「れんげき」のポケモンがワザを使っていたなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::OtherWithTag(CardTag::RapidStrike),
                    attack: None,
                })),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：前の自分の番、このポケモン以外の{kind}がワザを使っていた（値 「れんげき」のポケモン） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、160）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "前の自分の番、\
              このポケモン以外の「れんげき」のポケモンがワザを使っていたなら、\
              相手のベンチポケモン1匹にも、160ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::OtherWithTag(CardTag::RapidStrike),
                    attack: None,
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 160)))
        },
    },
    // 規則 〜なら、：前の自分の番、このポケモン以外の{kind}がワザを使っていた（値 「古代」のポケモン） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "前の自分の番、\
              このポケモン以外の「古代」のポケモンがワザを使っていたなら、\
              150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::OtherWithTag(CardTag::Ancient),
                    attack: None,
                })),
                n(150),
            )))
        },
    },
    // 全体 前の自分の番、自分の「{card_name}」が「{card_name}」を使っていたなら、{n}ダメージ追加。（値 100）
    Entry {
        key: "前の自分の番、\
              自分の「{card_name}」が「{card_name}」を使っていた\
              なら、100ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::Named(p.card(0)?),
                    attack: Some(p.card_name(1)?.to_owned()),
                })),
                n(100),
            )))
        },
    },
    // 全体 前の自分の番、自分の「{card_name}」が「{card_name}」を使っていたなら、{n}ダメージ追加。（値 180）
    Entry {
        key: "前の自分の番、\
              自分の「{card_name}」が「{card_name}」を使っていた\
              なら、180ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::Named(p.card(0)?),
                    attack: Some(p.card_name(1)?.to_owned()),
                })),
                n(180),
            )))
        },
    },
    // 全体 前の自分の番、自分の「{card_name}」がワザを使っていたなら、{n}ダメージ追加。（値 100）
    Entry {
        key: "前の自分の番、自分の「{card_name}」がワザを使っていたなら、\
              100ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::Named(p.card(0)?),
                    attack: None,
                })),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：前の自分の番に、このポケモンが「{card_name}」を使っていた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "前の自分の番に、\
              このポケモンが「{card_name}」を使っていたなら、\
              120ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::This,
                    attack: Some(p.card_name(0)?.to_owned()),
                })),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：前の自分の番に、このポケモンが「{card_name}」を使っていた ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "前の自分の番に、\
              このポケモンが「{card_name}」を使っていたなら、\
              80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::AttackedLastTurn {
                    player: PlayerSpec::You,
                    user: LastAttacker::This,
                    attack: Some(p.card_name(0)?.to_owned()),
                })),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：名前に「伝説」とつくスタジアムが場に出ている ＋ 句 {n}ダメージ追加。（値 170）
    Entry {
        key: "名前に「伝説」とつくスタジアムが場に出ているなら、170ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::NameContains(name_part("伝説")?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(170),
            )))
        },
    },
    // 規則 〜なら、：名前に「伝説」とつくスタジアムが場に出ている ＋ 句 {who}にも、それぞれ{n}ダメージ。（値 50、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "名前に「伝説」とつくスタジアムが場に出ているなら、\
              相手のベンチポケモン全員にも、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage_by(
                Target::Bench(PlayerSpec::Opponent),
                mul(
                    min(
                        sub(
                            add(
                                Expr::CardsMatching {
                                    from: CardSource::Stadium,
                                    filter: CardFilter::NameContains(name_part("伝説")?),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(50),
                ),
            ))
        },
    },
    // 全体 名前に「古びた」とつく自分のベンチポケモンの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "名前に「古びた」とつく自分のベンチポケモンの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::NameContains(name_part("古びた")?),
                },
                n(30),
            )))
        },
    },
    // 規則 〜なら、：場に「{card_name}」が出ている ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "場に「{card_name}」が出ているなら、60ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "場に「スタジアム」が出ているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "場に「スタジアム」が出ているなら、30ダメージを追加し、\
              このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            ))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "場に「スタジアム」が出ているなら、30ダメージを追加し、\
              相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            ))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "場に「スタジアム」が出ているなら、30ダメージを追加し、\
              相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            ))))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 60）
    Entry {
        key: "場に「スタジアム」が出ているなら、60ダメージを追加。\
              その後、その「スタジアム」をトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ていない ＋ 句 このワザは失敗。
    Entry {
        key: "場にスタジアムが出ていないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 100）
    Entry {
        key: "場にスタジアムが出ているなら、100ダメージ追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 10）
    Entry {
        key: "場にスタジアムが出ているなら、10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(10),
            )))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 120）
    Entry {
        key: "場にスタジアムが出ているなら、120ダメージ追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 140）
    Entry {
        key: "場にスタジアムが出ているなら、140ダメージ追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(140),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "場にスタジアムが出ているなら、20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "場にスタジアムが出ているなら、20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "場にスタジアムが出ているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 規則 {n}ダメージ追加し、（値 30） ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "場にスタジアムが出ているなら、30ダメージを追加し、\
              このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            ))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "場にスタジアムが出ているなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "場にスタジアムが出ているなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "場にスタジアムが出ているなら、50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージを追加。その場合、このワザのダメージは、相手のバトルポケモンの抵抗力とかかっている効果の計算をしない。（値 50）
    Entry {
        key: "場にスタジアムが出ているなら、50ダメージを追加。\
              その場合、このワザのダメージは、\
              相手のバトルポケモンの抵抗力とかかっている効果の計算をしない。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    continuous(
                        Target::This,
                        ContinuousEffect::IgnoresResistance,
                        Duration::ThisTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::IgnoresOpponentsActiveEffects,
                        Duration::ThisTurn,
                    ),
                ]),
            ))
            .and(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            ))))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 50）
    Entry {
        key: "場にスタジアムが出ているなら、50ダメージ追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 60）
    Entry {
        key: "場にスタジアムが出ているなら、60ダメージを追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "場にスタジアムが出ているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 60）
    Entry {
        key: "場にスタジアムが出ているなら、60ダメージ追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 70）
    Entry {
        key: "場にスタジアムが出ているなら、70ダメージを追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "場にスタジアムが出ているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 全体 場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。（値 80）
    Entry {
        key: "場にスタジアムが出ているなら、80ダメージ追加。\
              その後、そのスタジアムをトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            ))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 全体 場にスタジアムが出ているなら、相手のベンチポケモン全員にも、それぞれ{n}ダメージを与え、そのスタジアムをトラッシュする。［ベンチは弱点・抵抗力を計算しない。］（値 30）
    Entry {
        key: "場にスタジアムが出ているなら、相手のベンチポケモン全員にも、\
              それぞれ30ダメージを与え、そのスタジアムをトラッシュする。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::CollectPokemon {
                    target: Target::Bench(PlayerSpec::Opponent),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
                    filter: CardFilter::Any,
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 全体 場に出ているスタジアムをトラッシュする。トラッシュできないなら、このワザは失敗。
    Entry {
        key: "場に出ている「スタジアム」をトラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Not(Box::new(Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ))),
                    Effect::FailAttack,
                ),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 全体 場に出ているスタジアムをトラッシュする。トラッシュできないなら、このワザは失敗。
    Entry {
        key: "場に出ているスタジアムをトラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Not(Box::new(Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ))),
                    Effect::FailAttack,
                ),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 全体 場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、次の相手の番、このポケモンはワザのダメージや効果を受けない。
    Entry {
        key: "場に出ている相手のスタジアムをトラッシュする。\
              トラッシュした場合、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::StadiumOf(PlayerSpec::Opponent),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::seq([
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                ])),
            ))
        },
    },
    // 規則 〜なら、：場に自分のスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "場に自分のスタジアムが出ているなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::StadiumOf(PlayerSpec::You),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 全体 場に自分のスタジアムが出ているなら、{n}ダメージを追加。相手のスタジアムが出ているなら、このポケモンのHPを「{n}」回復する。（値 40、40）
    Entry {
        key: "場に自分のスタジアムが出ているなら、40ダメージを追加。\
              相手のスタジアムが出ているなら、このポケモンのHPを「40」回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::StadiumOf(PlayerSpec::You),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            ))
            .and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::StadiumOf(PlayerSpec::Opponent),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(40),
                },
            ))))
        },
    },
    // 規則 〜なら、：場に自分のスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "場に自分のスタジアムが出ているなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::StadiumOf(PlayerSpec::You),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：場に自分のスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "場に自分のスタジアムが出ているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::StadiumOf(PlayerSpec::You),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：場に自分のスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "場に自分のスタジアムが出ているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::StadiumOf(PlayerSpec::You),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：場に自分のスタジアムが出ている ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "場に自分のスタジアムが出ているなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::StadiumOf(PlayerSpec::You),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：後攻プレイヤーの最初の番 ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "後攻プレイヤーの最初の番なら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::SecondPlayersFirstTurn)),
                n(60),
            )))
        },
    },
    // 全体 最大HPが「{n}」の自分のベンチポケモンの数×{n}ダメージ。（値 30、30）
    Entry {
        key: "最大HPが「30」の自分のベンチポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::MaxHpIs(Hp(30)),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、炎エネルギーがついている自分のベンチポケモンの数）
    Entry {
        key: "炎エネルギーがついている自分のベンチポケモンの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Fire,
                            count: 1,
                        }),
                        ..PokemonTraits::default()
                    }),
                },
                n(40),
            )))
        },
    },
    // 句 相手の{kind}{n}匹に、{n}ダメージ。（値 1、60、特性を持つポケモン）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "特性を持つ相手のポケモン1匹を選び、60ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::AllOf(PokemonTraits {
                    with_ability: true,
                    ..PokemonTraits::default()
                }),
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 全体 特殊エネルギーがついている相手のポケモン1匹に、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 70）
    Entry {
        key: "特殊エネルギーがついている相手のポケモン1匹に、70ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::AllOf(PokemonTraits {
                    energy: Some(EnergyFilter::Special),
                    ..PokemonTraits::default()
                }),
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 70))
            .and(unprinted()))
        },
    },
    // 規則 〜なら、：相手がすでにVSTARパワーを使っていた ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手がすでにVSTARパワーを使っていたなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::VstarPowerUsed(PlayerSpec::Opponent))),
                n(100),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手がすでにとったサイドの枚数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手がすでにとったサイドの枚数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(
                times_damage(sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)), 50)
                    .and(gx_attack()),
            )
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手がすでにとったサイドの枚数）
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    Entry {
        key: "相手がすでにとったサイドの枚数×50ダメージ追加。\
              このポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                n(50),
            ))
            .and(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(1)),
                Var(0),
            ))))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手がすでにとったサイドの枚数）
    // 句 このポケモンにも{n}ダメージ。（値 30）
    Entry {
        key: "相手がすでにとったサイドの枚数×50ダメージ追加。\
              このポケモンにも30ダメージ。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                n(50),
            ))
            .and(also_damage(Target::This, 30)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×70ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                70,
            ))
        },
    },
    // 全体 相手にダメージカウンターがのっている時、このワザのダメージは「-{n}」される。（値 30）
    Entry {
        key: "相手にダメージカウンターがのっている時、\
              このワザのダメージは「-30」される。",
        build: |_| {
            Ok(minus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 句 相手の{kind}全員に、それぞれ{n}ダメージ。（値 50、「ポケモンEX」）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手の「ポケモンEX」全員に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::OldEx),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 相手の{kind}{n}匹に、{n}ダメージ。（値 1、60、「ポケモンV」）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手の「ポケモンV」1匹に、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::V),
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 相手の{kind}{n}匹に、{n}ダメージ。（値 1、90、「ポケモンV」）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手の「ポケモンV」1匹に、90ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::V),
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 90))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 句 相手の{kind}全員に、それぞれ{n}ダメージ。（値 120、「ポケモンV」）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手の「ポケモンV」全員に、それぞれ120ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::V),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 120))
            .and(unprinted())
            .and(without_weakness())
            .and(vstar_power()))
        },
    },
    // 句 相手の{kind}全員に、それぞれ{n}ダメージ。（値 50、「ポケモンex」）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手の「ポケモンex」全員に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::Ex),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 相手の{kind}全員に、それぞれ{n}ダメージ。（値 60、「ポケモンex」）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手の「ポケモンex」全員に、それぞれ60ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::Ex),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 句 相手の{kind}全員に、それぞれ{n}ダメージ。（値 100、「ポケモンex・V」）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手の「ポケモンex・V」全員に、それぞれ100ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::ExOrV),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 100))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 1） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 1） ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(160),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 1） ＋ 句 {n}ダメージ追加。（値 200）
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、200ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(200),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 1） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 1） ＋ 規則 {n}ダメージ追加し、（値 60） ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、60ダメージを追加し、\
              相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(60),
            ))
            .and(effects(Effect::when(
                Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(1)),
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ),
            ))))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 1） ＋ 規則 {n}ダメージ追加し、（値 60） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、60ダメージ追加し、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(60),
            ))
            .and(effects(Effect::when(
                Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ))))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 1） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 2） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のサイドの残り枚数が2枚以下なら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(n(2), n(1)), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 3） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のサイドの残り枚数が3枚なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(3)), n(1)),
                            min(sub(n(3), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 3） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のサイドの残り枚数が3枚以下なら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(n(3), n(1)), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 3） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のサイドの残り枚数が3枚以下なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(n(3), n(1)), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 4） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のサイドの残り枚数が4枚なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(4)), n(1)),
                            min(sub(n(4), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 全体 相手のサイドの残り枚数が{n}枚・{n}枚なら、{n}ダメージ追加。（値 4、2、120）
    Entry {
        key: "相手のサイドの残り枚数が4枚・2枚なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(4)),
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(2)),
                ]))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚・{n}枚でない（値 4、3） ＋ 句 このワザは失敗。
    Entry {
        key: "相手のサイドの残り枚数が4枚・3枚でないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Or(vec![
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(4)),
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(3)),
                ]))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 4） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のサイドの残り枚数が4枚以下なら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(n(4), n(1)), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 4） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のサイドの残り枚数が4枚以下なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(add(n(4), n(1)), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 6） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のサイドの残り枚数が6枚なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(6)), n(1)),
                            min(sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のトラッシュにあるエネルギーの枚数）
    Entry {
        key: "相手のトラッシュにあるエネルギーの枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のトラッシュにあるエネルギーの枚数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のトラッシュにあるエネルギーの枚数×30ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                },
                30,
            )
            .and(gx_attack()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のトラッシュにあるグッズの枚数）
    Entry {
        key: "相手のトラッシュにあるグッズの枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Item),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のトラッシュにあるグッズの枚数）
    Entry {
        key: "相手のトラッシュにあるグッズの枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Item),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、相手のトラッシュにあるサポートの枚数）
    Entry {
        key: "相手のトラッシュにあるサポートの枚数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のトラッシュにある基本エネルギーの枚数）
    Entry {
        key: "相手のトラッシュにある基本エネルギーの枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のトラッシュにある特殊エネルギーの枚数）
    Entry {
        key: "相手のトラッシュにある特殊エネルギーの枚数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                },
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手のトラッシュにある特殊エネルギーの枚数）
    Entry {
        key: "相手のトラッシュにある特殊エネルギーの枚数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                },
                60,
            ))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 1進化ポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンが1進化ポケモンなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Stage1),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 2進化ポケモン） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "相手のバトルポケモンが2進化なら、20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Stage2),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 2進化ポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが2進化なら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Stage2),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 2進化ポケモン） ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "相手のバトルポケモンが2進化ポケモンなら、140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Stage2),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「アクア団」のポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンが「アクア団」のポケモンなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(owned_by("アクア団")?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「テラスタル」のポケモン） ＋ 句 {n}ダメージ追加。（値 230）
    Entry {
        key: "相手のバトルポケモンが「テラスタル」のポケモンなら、230ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Terastal),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(230),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「プラズマ団」のポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンが「プラズマ団」のポケモンなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::TeamPlasma),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「プラズマ団」のポケモン） ＋ 規則 {n}ダメージ追加し、（値 60） ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンが「プラズマ団」のポケモンなら、\
              60ダメージを追加し、相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::TeamPlasma),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            ))
            .and(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::TeamPlasma),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            ))))
        },
    },
    // 全体 相手のバトルポケモンが「プラズマ団」のポケモンなら、きぜつさせる。（「プラズマ団」のポケモンでないなら、このワザは失敗。）
    Entry {
        key: "相手のバトルポケモンが「プラズマ団」のポケモンなら、きぜつさせる。\
              （「プラズマ団」のポケモンでないなら、このワザは失敗。）",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Matches(
                    Target::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::TeamPlasma),
                ))),
                Effect::FailAttack,
            ))
            .and(effects(Effect::KnockOut {
                target: Target::Active(PlayerSpec::Opponent),
            })))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}でない（値 「ポケモンEX」） ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンが「ポケモンEX」でないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::OldEx),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンEX」） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンが「ポケモンEX」なら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::OldEx),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンEX」） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンが「ポケモンEX」なら、50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::OldEx),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンEX」） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが「ポケモンEX」なら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::OldEx),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンEX」） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンが「ポケモンEX」なら、80ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::OldEx),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンVMAX」） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンが「ポケモンVMAX」なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VMax),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンVMAX」） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "相手のバトルポケモンが「ポケモンVMAX」なら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VMax),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンVMAX」） ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "相手のバトルポケモンが「ポケモンVMAX」なら、160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VMax),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(160),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンVMAX」） ＋ 句 {n}ダメージ追加。（値 160）
    // 規則 その場合、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 3、このポケモン）
    Entry {
        key: "相手のバトルポケモンが「ポケモンVMAX」なら、160ダメージ追加。\
              その場合、このポケモンについているエネルギーを3個選び、トラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VMax),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(160),
            ))
            .and(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::VMax),
                ),
                Effect::discard_energy(Target::This, Selection::Units(n(3)), Var(0)),
            ))))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV」） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のバトルポケモンが「ポケモンV」なら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::V),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV」） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンが「ポケモンV」なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::V),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV」） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンが「ポケモンV」なら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::V),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV」） ＋ 句 {n}ダメージ追加。（値 50）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "相手のバトルポケモンが「ポケモンV」なら、50ダメージ追加。\
              このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::V),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV」） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが「ポケモンV」なら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::V),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV」） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンが「ポケモンV」なら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::V),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV・GX」） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンが「ポケモンV・GX」なら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VOrGx),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンV・GX」） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンが「ポケモンV・GX」なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VOrGx),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}でない（値 「ポケモンex」） ＋ 句 このワザは失敗。
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」でないなら、このワザは失敗。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::Ex),
                ))),
                Effect::FailAttack,
            ))
            .and(without_weakness()))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Ex),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Ex),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Ex),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Ex),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Ex),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Ex),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Ex),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex・V」） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex・V」なら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::ExOrV),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex・V」） ＋ 句 {n}ダメージ追加。（値 110）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex・V」なら、110ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::ExOrV),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(110),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex・V」） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex・V」なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::ExOrV),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex・V」） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex・V」なら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::ExOrV),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex・V」） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンが「ポケモンex・V」なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::ExOrV),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「マグマ団」のポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが「マグマ団」のポケモンなら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(owned_by("マグマ団")?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}でない（値 こんらん、相手のバトルポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンがこんらんでないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 こんらん、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンがこんらんなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 こんらん、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "相手のバトルポケモンがこんらんなら、20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ))),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 こんらん、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンがこんらんなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ))),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 こんらん、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンがこんらんなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 こんらん、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンがこんらんなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 こんらん、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンがこんらんなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 たねポケモン） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のバトルポケモンがたねポケモンなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Basic),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 たねポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンがたねポケモンなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Basic),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 たねポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンがたねポケモンなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Basic),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 たねポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンがたねポケモンなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Basic),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 たねポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンがたねポケモンなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Basic),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のバトルポケモンがどくなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンがどくなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンがどくなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンがどくなら、40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンがどくなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンがどくなら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンがどくなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンがどくなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンがどくなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンがどくなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}でない（値 ねむり、相手のバトルポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンがねむりでないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 ねむり、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンがねむりなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 ねむり、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンがねむりなら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 ねむり、相手のバトルポケモン） ＋ 規則 {n}ダメージ追加し、（値 60） ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "相手のバトルポケモンがねむりなら、60ダメージを追加し、\
              このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ))),
                n(60),
            ))
            .and(effects(Effect::when(
                Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            ))))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 ねむり、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンがねむりなら、80ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 ねむり、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンがねむりなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}でない（値 やけど、相手のバトルポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンがやけどでないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Burned),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 やけど、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "相手のバトルポケモンがやけどなら、160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Burned),
                ))),
                n(160),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 やけど、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンがやけどなら、40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Burned),
                ))),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 ドラゴンポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンがドラゴンタイプなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Dragon),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 ドラゴンポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンがドラゴンポケモンなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Dragon),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 100、相手のバトルポケモンが受けている特殊状態の数）
    Entry {
        key: "相手のバトルポケモンが受けている特殊状態の数×100ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::Active(PlayerSpec::Opponent),
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::Active(PlayerSpec::Opponent),
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                100,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手のバトルポケモンが受けている特殊状態の数）
    Entry {
        key: "相手のバトルポケモンが受けている特殊状態の数×50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::Active(PlayerSpec::Opponent),
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::Active(PlayerSpec::Opponent),
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手のバトルポケモンが受けている特殊状態の数）
    Entry {
        key: "相手のバトルポケモンが受けている特殊状態の数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::Active(PlayerSpec::Opponent),
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::Active(PlayerSpec::Opponent),
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 60、相手のバトルポケモンが受けている特殊状態の数）
    Entry {
        key: "相手のバトルポケモンが受けている特殊状態の数×60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::Active(PlayerSpec::Opponent),
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::Active(PlayerSpec::Opponent),
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                n(60),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 70、相手のバトルポケモンが受けている特殊状態の数）
    Entry {
        key: "相手のバトルポケモンが受けている特殊状態の数×70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::Active(PlayerSpec::Opponent),
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::Active(PlayerSpec::Opponent),
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                n(70),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 80、相手のバトルポケモンが受けている特殊状態の数）
    Entry {
        key: "相手のバトルポケモンが受けている特殊状態の数×80ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::Active(PlayerSpec::Opponent),
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::Active(PlayerSpec::Opponent),
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                80,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 90、相手のバトルポケモンが受けている特殊状態の数）
    Entry {
        key: "相手のバトルポケモンが受けている特殊状態の数×90ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    add(
                        add(
                            add(
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Poisoned),
                                ))),
                                Expr::Holds(Box::new(Cond::InCondition(
                                    Target::Active(PlayerSpec::Opponent),
                                    Some(SpecialCondition::Burned),
                                ))),
                            ),
                            Expr::Holds(Box::new(Cond::InCondition(
                                Target::Active(PlayerSpec::Opponent),
                                Some(SpecialCondition::Asleep),
                            ))),
                        ),
                        Expr::Holds(Box::new(Cond::InCondition(
                            Target::Active(PlayerSpec::Opponent),
                            Some(SpecialCondition::Paralyzed),
                        ))),
                    ),
                    Expr::Holds(Box::new(Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ))),
                ),
                90,
            ))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 悪ポケモン） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のバトルポケモンが悪ポケモンなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Darkness),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが抵抗力を持っている ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンが抵抗力を持っているなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Grass),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Fire),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Water),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Lightning),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Psychic),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Fighting),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Darkness),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Metal),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Dragon),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Fairy),
                    Cond::Resists(Target::Active(PlayerSpec::Opponent), EnergyType::Colorless),
                ]))),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 無色ポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが無色タイプなら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Colorless),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    // 句 相手のバトルポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、60ダメージを追加。\
              その後、相手のバトルポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(60),
            ))
            .and(effects(Effect::RecoverConditions {
                target: Target::Active(PlayerSpec::Opponent),
            })))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    // 句 相手のバトルポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、80ダメージ追加。\
              その後、相手のバトルポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(80),
            ))
            .and(effects(Effect::RecoverConditions {
                target: Target::Active(PlayerSpec::Opponent),
            })))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    // 句 相手のバトルポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、90ダメージ追加。\
              その後、相手のバトルポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    None,
                ))),
                n(90),
            ))
            .and(effects(Effect::RecoverConditions {
                target: Target::Active(PlayerSpec::Opponent),
            })))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、相手のベンチポケモン1匹にも、\
              60ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::InCondition(Target::Active(PlayerSpec::Opponent), None),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 60)))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 草ポケモン） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "相手のバトルポケモンが草タイプなら、20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Grass),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 草ポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンが草ポケモンなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Grass),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 超ポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンが超ポケモンなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Psychic),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 100）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、100ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(100),
            ))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 140）
    // 規則 その場合、 ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、140ダメージ追加。\
              その場合、このポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(140),
            ))
            .and(effects(Effect::when(
                Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 鋼ポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンが鋼ポケモンなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Metal),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 鋼ポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンが鋼ポケモンなら、40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Metal),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 鋼ポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンが鋼ポケモンなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Metal),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 闘ポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンが闘タイプなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Fighting),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 闘ポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンが闘タイプなら、70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Fighting),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 闘ポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンが闘ポケモンなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Fighting),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 闘ポケモン） ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンが闘ポケモンなら、40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Active(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Fighting),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンに、にげるためのエネルギーがない ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンに、にげるために必要なエネルギーがないなら、\
              40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(
                                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンに「ポケモンのどうぐ」がついていない ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンに「ポケモンのどうぐ」がついていないなら、\
              このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Matches(
                    Target::Active(PlayerSpec::Opponent),
                    PokemonFilter::AllOf(PokemonTraits {
                        with_tool: true,
                        ..PokemonTraits::default()
                    }),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンに「ポケモンのどうぐ」がついているなら、\
              30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンに「ポケモンのどうぐ」がついているなら、\
              60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンに「ポケモンのどうぐ」がついているなら、\
              70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンに「ポケモンのどうぐ」がついているなら、\
              70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンに「ポケモンのどうぐ」がついているなら、\
              80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 30、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×30ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| {
            Ok(minus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のバトルポケモンについているエネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(
                times_damage(Expr::Energies(Target::Active(PlayerSpec::Opponent)), 50)
                    .and(gx_attack()),
            )
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手のバトルポケモンについているエネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×50ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(50),
            ))
            .and(gx_attack()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手のバトルポケモンについているエネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×60ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(
                times_damage(Expr::Energies(Target::Active(PlayerSpec::Opponent)), 60)
                    .and(gx_attack()),
            )
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 60、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×60ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| {
            Ok(minus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(60),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 60、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(60),
            )))
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 80、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×80ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| {
            Ok(minus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(80),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 80、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(80),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 90、相手のバトルポケモンについているエネルギーの数）
    Entry {
        key: "相手のバトルポケモンについているエネルギーの数×90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
                n(90),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 炎、30、相手のバトルポケモンについている{type}エネルギーの数）
    Entry {
        key: "相手のバトルポケモンについている炎エネルギーの数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Active(PlayerSpec::Opponent), EnergyType::Fire),
                n(30),
            )))
        },
    },
    // 全体 相手のバトルポケモンについている特殊エネルギーを{n}個選び、トラッシュする。トラッシュした場合、次の相手の番、このポケモンはワザのダメージや効果を受けない。（値 1）
    Entry {
        key: "相手のバトルポケモンについている特殊エネルギーを1個選び、\
              トラッシュする。\
              トラッシュした場合、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::seq([
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                ])),
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のバトルポケモンにのっているダメカンの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                50,
            )
            .and(gx_attack()))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 60、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                n(60),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×70ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                70,
            ))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンにエネルギーがついていない ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "相手のバトルポケモンにエネルギーがついていないなら、40ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(Expr::Energies(Target::Active(PlayerSpec::Opponent)), n(1)),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 3、相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンにダメカンが3個以上のっているなら、\
              70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(3),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっていない（値 相手のバトルポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンにダメカンがのっていないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 110）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、110ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(110),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(160),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 180）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、180ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(180),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 200）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、200ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(200),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 全体 相手のバトルポケモンにダメカンがのっているなら、このワザのダメージは「{n}」になる。（値 30）
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、\
              このワザのダメージは「30」になる。",
        build: |_| {
            Ok(become_damage(
                Cond::Compare(
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                30,
            ))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 相手のバトルポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンにダメカンがのっているなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 句 相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。
    Entry {
        key: "相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: Expr::DamageDealt,
            }))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "相手のバトルポケモンに特殊エネルギーがついているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンに特殊エネルギーがついているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンに特殊エネルギーがついている ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手のバトルポケモンに特殊エネルギーがついているなら、\
              90ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるために必要なエネルギーの数×10ダメージを追\
              加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるために必要なエネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 20、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるために必要なエネルギーの数×20ダメージぶん\
              、このワザのダメージは小さくなる。",
        build: |_| {
            Ok(minus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるために必要なエネルギーの数×20ダメージを追\
              加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 全体 相手のバトルポケモンのにげるためのエネルギーが{n}個以上なら、{n}ダメージ追加。（値 2、110）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーが2個以上なら、\
              110ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(2),
                    ),
                    n(1),
                ),
                n(110),
            )))
        },
    },
    // 全体 相手のバトルポケモンのにげるためのエネルギーがないなら、{n}ダメージ追加。（値 80）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーがないなら、\
              80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(n(0), n(1)),
                        Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 20、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×20ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| {
            Ok(minus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 30、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×30ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| {
            Ok(minus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージぶん、このワザのダメージは小さくなる。（値 50、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×50ダメージぶん、\
              このワザのダメージは小さくなる。",
        build: |_| {
            Ok(minus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手のバトルポケモンのにげるためのエネルギーの数）
    Entry {
        key: "相手のバトルポケモンのにげるためのエネルギーの数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::RetreatCost(Target::Active(PlayerSpec::Opponent)),
                60,
            ))
        },
    },
    // 全体 相手のバトルポケモンの抵抗力が{type}タイプなら、{n}ダメージ追加。（値 闘、50）
    Entry {
        key: "相手のバトルポケモンの抵抗力が闘タイプなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::Resists(
                    Target::Active(PlayerSpec::Opponent),
                    EnergyType::Fighting,
                ))),
                n(50),
            )))
        },
    },
    // 全体 相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。その後、新しく出てきたポケモンに{n}ダメージ。（値 160）
    Entry {
        key: "相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモン\
              は相手が選ぶ）。その後、新しく出てきたポケモンに160ダメージ。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::switch_opponent_active(Var(0)).and_then(
                    Effect::Damage(DamageSpec::new(
                        Target::Active(PlayerSpec::Opponent),
                        n(160),
                    )),
                ))),
            )
        },
    },
    // 全体 相手のベンチの「ポケモンV」1匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 60）
    Entry {
        key: "相手のベンチの「ポケモンV」1匹にも、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::V),
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60)))
        },
    },
    // 句 相手のベンチの{kind}{n}匹に、{n}ダメージ。（値 1、60、「ポケモンex・V」）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチの「ポケモンex・V」1匹に、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::WithTag(CardTag::ExOrV),
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチの{kind}全員にも、それぞれ{n}ダメージ。（値 20、たねポケモン）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチのたねポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::OfStage(Stage::Basic),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチの{kind}全員にも、それぞれ{n}ダメージ。（値 30、たねポケモン）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチのたねポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::OfStage(Stage::Basic),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、130）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモン1匹に、130ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 130))
            .and(unprinted())
            .and(gx_attack()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、150）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモン1匹に、150ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 150))
            .and(unprinted())
            .and(gx_attack()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20))
            .and(unprinted()))
        },
    },
    // 全体 相手のベンチポケモン1匹に、{n}ダメージ。前の相手の番に、そのポケモンがバトル場からにげていたなら、このワザのダメージは「{n}」になる。［ベンチは弱点・抵抗力を計算しない。］（値 30、120）
    Entry {
        key: "相手のベンチポケモン1匹に、30ダメージ。\
              前の相手の番に、そのポケモンがバトル場からにげていたなら、\
              このワザのダメージは「120」になる。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                add(
                    n(30),
                    mul(
                        Expr::Holds(Box::new(Cond::RetreatedLastTurn(Target::Chosen(Var(0))))),
                        n(90),
                    ),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、70）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、70ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 70))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、そのポケモンにのっているダメカンの数×{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、\
              そのポケモンにのっているダメカンの数×20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{count}×{n}ダメージ。（値 1、60、相手がすでにとったサイドの枚数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、\
              相手がすでにとったサイドの枚数×60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(
                    sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(60),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{count}×{n}ダメージ。（値 1、10、自分のトラッシュにある、ワザ「だんけつのつばさ」を持つポケモンの枚数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹に、自分のトラッシュにある、\
              ワザ「だんけつのつばさ」を持つポケモンの枚数×10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::WithSkill(attack_named("だんけつのつばさ")?),
                    },
                    n(10),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹にも、10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹にも、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 120)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹にも、20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹にも、30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹にも、30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹にも、50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン1匹にも、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60)))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン2匹に、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモン2匹に、それぞれ90ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 90))
            .and(vstar_power()))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン2匹にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、130）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン2匹にも、それぞれ130ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 130)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン2匹にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン2匹にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン2匹にも、それぞれ40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 3、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン3匹にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(3)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 3、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン3匹にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(3)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチポケモンのタイプの数×{n}ダメージ。（値 20）
    Entry {
        key: "相手のベンチポケモンのタイプの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::TypesOn(Target::Bench(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のベンチポケモンの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモンの数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(
                times_damage(Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)), 50)
                    .and(gx_attack()),
            )
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×70ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                70,
            ))
        },
    },
    // 規則 〜なら、：相手のベンチポケモンの数が{n}匹以上（値 3） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "相手のベンチポケモンの数が3匹以上なら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                            n(1),
                        ),
                        n(3),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、100ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 100))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、30ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、40ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(unprinted()))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、そのポケモンにも10ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、そのポケモンにも10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、そのポケモンにも20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、そのポケモンにも20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、そのポケモンにも30ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、そのポケモンにも30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 全体 相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに{n}ダメージ。コインを1回投げオモテなら、そのポケモンを{condition}にする。（値 60、マヒ）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに60ダメージ。\
              コインを1回投げオモテなら、そのポケモンをマヒにする。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::gust_opponent(Var(0)).and_then(
                    Effect::seq([
                        Effect::Damage(DamageSpec::new(
                            Target::Active(PlayerSpec::Opponent),
                            n(60),
                        )),
                        Effect::seq([
                            Effect::FlipCoins {
                                player: PlayerSpec::You,
                                flips: Flips::Times(n(1)),
                                store: Var(1),
                            },
                            Effect::when(
                                Cond::heads(Var(1)),
                                Effect::apply_condition(
                                    Target::Active(PlayerSpec::Opponent),
                                    SpecialCondition::Paralyzed,
                                ),
                            ),
                        ]),
                    ]),
                ))),
            )
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンにも、それぞれ40ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40)))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員に、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 20).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 30、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員に、それぞれ30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 30).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 50、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 50).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 60、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモン全員に、それぞれ60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 60)
                .and(unprinted())
                .and(gx_attack()))
        },
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 10)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 10)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 10)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 20、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 20)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 30、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 30)),
    },
    // 句 相手のベンチポケモン全員にも、それぞれ、{count}×{n}ダメージ。（値 10、相手がすでにとったサイドの枚数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ、\
              相手がすでにとったサイドの枚数×10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage_by(
                Target::Bench(PlayerSpec::Opponent),
                mul(
                    sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(10),
                ),
            ))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、100ダメージ。ベンチは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 100))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、100）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、100ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 100))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、10ダメージ。ベンチは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、10ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 句 このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のポケモン1匹に、120ダメージ。\
              このワザのダメージは、弱点・抵抗力と、\
              ダメージを受けるポケモンにかかっている効果を計算しない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 120))
            .and(unprinted())
            .and(without_weakness())
            .and(ignoring_effects())
            .and(gx_attack()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のポケモン1匹に、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 120))
            .and(unprinted())
            .and(gx_attack()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、140）
    // 規則 〜なら、：自分のトラッシュに{cards}が{n}枚以上ない（値 10、「基本闘エネルギー」） ＋ 句 このワザは失敗。
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、140ダメージ。\
              自分のトラッシュに「基本闘エネルギー」が10枚以上ないなら、\
              このワザは失敗。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                    },
                    Cmp::Ge,
                    n(10),
                ))),
                Effect::FailAttack,
            )))
            .and(also_damage(Target::Chosen(Var(0)), 140))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、180）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、180ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 180))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、20ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20))
            .and(unprinted()))
        },
    },
    // 全体 相手のポケモン1匹に、{n}ダメージ。このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを{n}枚多くとる。［ベンチは弱点・抵抗力を計算しない。］（値 30、2）
    Entry {
        key: "相手のポケモン1匹に、30ダメージ。\
              このワザのダメージで、相手のポケモンがきぜつしたなら、\
              サイドを2枚多くとる。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted())
            .and(effects(Effect::when(
                Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    effect: ContinuousEffect::PrizesTaken {
                        amount: 2,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                    duration: Duration::ThisTurn,
                    per: None,
                },
            ))))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 句 このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。
    Entry {
        key: "相手のポケモン1匹に、30ダメージ。\
              このワザのダメージは、弱点・抵抗力と、\
              ダメージを受けるポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted())
            .and(without_weakness())
            .and(ignoring_effects()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、30ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、40）
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、40ダメージ。\
              このポケモンをベンチポケモンと入れ替える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(unprinted())
            .and(effects(Effect::switch_own_active(Var(1)))))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、40ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(unprinted()))
        },
    },
    // 全体 相手のポケモン1匹に、{n}ダメージ。このワザのダメージは、ベンチでも弱点・抵抗力を計算する。（値 50）
    Entry {
        key: "相手のポケモン1匹に、50ダメージ。\
              このワザのダメージは、ベンチでも弱点・抵抗力を計算する。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted())
            .and(damage_weakness(WeaknessRule::Always)))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 句 このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。
    Entry {
        key: "相手のポケモン1匹に、50ダメージ。\
              このワザのダメージは、弱点・抵抗力と、\
              ダメージを受けるポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted())
            .and(without_weakness())
            .and(ignoring_effects()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、50ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、50ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 全体 相手のポケモン1匹に、{n}ダメージ。このワザのダメージは、ベンチでも弱点・抵抗力を計算する。（値 60）
    Entry {
        key: "相手のポケモン1匹に、60ダメージ。\
              このワザのダメージは、ベンチでも弱点・抵抗力を計算する。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted())
            .and(damage_weakness(WeaknessRule::Always)))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、60ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、70）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、70ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 70))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、80）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、80ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 80))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、20、このポケモンについているエネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについているエネルギーの数×20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::Energies(Target::This), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、30、このポケモンについているエネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについているエネルギーの数×30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::Energies(Target::This), n(30)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、60、このポケモンについているエネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについているエネルギーの数×60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::Energies(Target::This), n(60)),
            ))
            .and(unprinted())
            .and(vstar_power()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、悪、30、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについている悪エネルギーの数×30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::EnergiesOf(Target::This, EnergyType::Darkness), n(30)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、水、20、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについている水エネルギーの数×20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::EnergiesOf(Target::This, EnergyType::Water), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、水、30、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについている水エネルギーの数×30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::EnergiesOf(Target::This, EnergyType::Water), n(30)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、草、20、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについている草エネルギーの数×20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::EnergiesOf(Target::This, EnergyType::Grass), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、草、30、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンについている草エネルギーの数×30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::EnergiesOf(Target::This, EnergyType::Grass), n(30)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、20、このポケモンにのっているダメカンの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              このポケモンにのっているダメカンの数×20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::DamageCounters(Target::This), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、そのポケモンについているエネルギーの数×{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              そのポケモンについているエネルギーの数×20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::Energies(Target::Chosen(Var(0))), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、そのポケモンにのっているダメカンの数×{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              そのポケモンにのっているダメカンの数×30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(30)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、そのポケモンのにげるためのエネルギーの数×{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              そのポケモンのにげるために必要なエネルギーの数×20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::RetreatCost(Target::Chosen(Var(0))), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、40、相手がすでにとったサイドの枚数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、相手がすでにとったサイドの枚数×40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(
                    sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                    n(40),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、自分の場の「{card_name}」の数×{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン1匹に、\
              自分の場の「{card_name}」の数×50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::SameName(p.card(0)?),
                    },
                    n(50),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 全体 相手のポケモン1匹に、自分の場のポケモンについている「{card_name}」の数×{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 40）
    Entry {
        key: "相手のポケモン1匹に、\
              自分の場のポケモンについている「{card_name}」の数×40ダメー\
              ジ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::SameName(p.card(0)?),
                    },
                    n(40),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン2匹に、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン2匹に、それぞれ40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、50）
    // 句 このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。
    Entry {
        key: "相手のポケモン2匹に、それぞれ50ダメージ。\
              このワザのダメージは、弱点・抵抗力と、\
              ダメージを受けるポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted())
            .and(without_weakness())
            .and(ignoring_effects()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン2匹に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン2匹に、それぞれ60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 3、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン3匹に、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(3)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、10ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、20）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、20ダメージ。\
              このワザのダメージは弱点・抵抗力の計算をしない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 句 このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、30ダメージ。\
              このワザのダメージは、弱点・抵抗力と、\
              ダメージを受けるポケモンにかかっている効果の計算をしない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted())
            .and(without_weakness())
            .and(ignoring_effects()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、30ダメージ。\
              このワザのダメージは弱点・抵抗力の計算をしない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、30ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、40ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、50ダメージ。\
              このワザのダメージは弱点・抵抗力の計算をしない。",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、50ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、60ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、10、このポケモンについているエネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、\
              このポケモンについているエネルギーの数×10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::Energies(Target::This), n(10)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、{count}×{n}ダメージ。（値 1、闘、20、このポケモンについている{type}エネルギーの数）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、\
              このポケモンについている闘エネルギーの数×20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::EnergiesOf(Target::This, EnergyType::Fighting), n(20)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、自分の場の「{card_name}」の数×{n}ダメージ。（値 1、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを1匹選び、\
              自分の場にいる「{card_name}」の数×40ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |p| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::SameName(p.card(0)?),
                    },
                    n(40),
                ),
            ))
            .and(unprinted()))
        },
    },
    // 全体 相手のポケモンを1匹選び、自分の場の、名前に「ケンタロス」とつくポケモンの数ぶんコインを投げる。選んだポケモンに、オモテの数×{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 50）
    Entry {
        key: "相手のポケモンを1匹選び、自分の場の、\
              名前に「ケンタロス」とつくポケモンの数ぶんコインを投げる。\
              選んだポケモンに、オモテの数×50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::NameContains(name_part("ケンタロス")?),
                    }),
                    store: Var(1),
                },
            ]))
            .and(also_damage_by(
                Target::Chosen(Var(0)),
                mul(Expr::Heads(Var(1)), n(50)),
            ))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを2匹選び、それぞれに20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを2匹選び、それぞれに40ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを2匹選び、それぞれに50ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 2、50）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを2匹選び、それぞれに50ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 50))
            .and(unprinted()))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 3、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモンを3匹選び、それぞれに30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(3)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(unprinted()))
        },
    },
    // 全体 相手のポケモンを{n}回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×{n}ダメージ。（1匹を2回以上選べる。）（値 4、60）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手のポケモンを4回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、\
              選んだ回数×60ダメージ。（1匹を2回以上選べる。\
              ）［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Repeated(n(4)),
                    store: Var(0),
                },
                Effect::CollectPokemon {
                    target: Target::Chosen(Var(0)),
                    store: Var(1),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(1),
                    each: Var(2),
                    body: Box::new(Effect::Damage(DamageSpec {
                        weakness: WeaknessRule::Never,
                        ..DamageSpec::new(
                            Target::Chosen(Var(2)),
                            mul(
                                Expr::TimesPicked {
                                    picked: Var(0),
                                    pokemon: Var(2),
                                },
                                n(60),
                            ),
                        )
                    })),
                },
            ]))
            .and(vstar_power()))
        },
    },
    // 全体 相手のポケモンを{n}回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×{n}ダメージ。（1匹を2回以上選べる。）（値 6、20）
    Entry {
        key: "相手のポケモンを6回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、\
              選んだ回数×20ダメージ。（1匹を2回以上選べる。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Repeated(n(6)),
                    store: Var(0),
                },
                Effect::CollectPokemon {
                    target: Target::Chosen(Var(0)),
                    store: Var(1),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(1),
                    each: Var(2),
                    body: Box::new(Effect::Damage(DamageSpec {
                        weakness: WeaknessRule::Never,
                        ..DamageSpec::new(
                            Target::Chosen(Var(2)),
                            mul(
                                Expr::TimesPicked {
                                    picked: Var(0),
                                    pokemon: Var(2),
                                },
                                n(20),
                            ),
                        )
                    })),
                },
            ])))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ10ダメージ。\
              このポケモンをベンチポケモンと入れ替える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 10)
                .and(unprinted())
                .and(effects(Effect::switch_own_active(Var(0)))))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ10ダメージ。\
              相手のバトルポケモンをこんらんにする。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 10)
                .and(unprinted())
                .and(effects(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ))))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 10).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 10).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 10).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のポケモン全員）
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ20ダメージ。\
              このポケモンをベンチポケモンと入れ替える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 20)
                .and(unprinted())
                .and(effects(Effect::switch_own_active(Var(0)))))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のポケモン全員）
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ20ダメージ。\
              相手のバトルポケモンをどくにする。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 20)
                .and(unprinted())
                .and(effects(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ))))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のポケモン全員）
    // 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ20ダメージ。\
              相手のバトルポケモンをねむりにする。［ベンチは弱点・抵抗力を計算しない。\
              ］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 20)
                .and(unprinted())
                .and(effects(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ))))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 20).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 20).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 20).and(unprinted())),
    },
    // 全体 相手のポケモン全員に、それぞれ{n}ダメージ。自分の手札が1枚でもあるなら、このワザは失敗。［ベンチは弱点・抵抗力を計算しない。］（値 30）
    Entry {
        key: "相手のポケモン全員に、それぞれ30ダメージ。\
              自分の手札が1枚でもあるなら、このワザは失敗。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::FailAttack,
            ))
            .and(also_damage(Target::Field(PlayerSpec::Opponent), 30))
            .and(unprinted()))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 30、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 30).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 30、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 30).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 30、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 30).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 40、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のポケモン全員に、それぞれ40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 40)
                .and(unprinted())
                .and(gx_attack()))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 50、相手のポケモン全員）
    // 句 このポケモンにも{n}ダメージ。（値 130）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ50ダメージ。\
              このポケモンにも130ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 50)
                .and(also_damage(Target::This, 130))
                .and(unprinted()))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 50、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 50).and(unprinted())),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 50、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のポケモン全員に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(also_damage(Target::Field(PlayerSpec::Opponent), 50)
                .and(unprinted())
                .and(gx_attack()))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 80、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ80ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 80).and(unprinted())),
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 炎、60、相手のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "相手のポケモン全員についている炎エネルギーの数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::Field(PlayerSpec::Opponent), EnergyType::Fire),
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、相手のポケモン全員についている特殊エネルギーの枚数）
    Entry {
        key: "相手のポケモン全員についている特殊エネルギーの枚数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のポケモン全員にのっているダメカンの数）
    Entry {
        key: "相手のポケモン全員にのっているダメカンの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Field(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 相手のポケモン全員に対して、それぞれ1回ずつコインを投げ、オモテが出たポケモン全員に、それぞれ{n}ダメージ。（値 150）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に対して、それぞれ1回ずつコインを投げ、\
              オモテが出たポケモン全員に、それぞれ150ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::OrderForCoins {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::FlipCoinForEach {
                    pokemon: Var(0),
                    heads: Var(1),
                },
            ]))
            .and(also_damage(Target::Chosen(Var(1)), 150))
            .and(unprinted()))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「ポケモンVMAX」） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "相手の場に「ポケモンVMAX」がいるなら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VMax),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「ポケモンVMAX」） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手の場に「ポケモンVMAX」がいるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::VMax),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「未来」のポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手の場に「未来」のポケモンがいるなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::Future),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手の場の無色ポケモンの数）
    Entry {
        key: "相手の場にいる無色ポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::OfType(EnergyType::Colorless),
                },
                20,
            ))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 水ポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手の場に水ポケモンがいるなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Water),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 超ポケモン） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手の場に超ポケモンがいるなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Psychic),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 雷ポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "相手の場に雷ポケモンがいるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfType(EnergyType::Lightning),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手の場の「ポケモンEX」の数）
    Entry {
        key: "相手の場の「ポケモンEX」の数×50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::OldEx),
                },
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手の場の「ポケモンV」の数）
    Entry {
        key: "相手の場の「ポケモンV」の数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::V),
                },
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、相手の場の「ポケモンV」の数）
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手の場の「ポケモンV」の数×70ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::V),
                },
                70,
            )
            .and(without_weakness())
            .and(vstar_power()))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手の場の「ポケモンV・GX」の数）
    Entry {
        key: "相手の場の「ポケモンV・GX」の数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::VOrGx),
                },
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手の場の「ポケモンV・GX」の数）
    Entry {
        key: "相手の場の「ポケモンV・GX」の数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::VOrGx),
                },
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手の場の「ポケモンex」の数）
    Entry {
        key: "相手の場の「ポケモンex」の数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::Ex),
                },
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手の場の「ポケモンex・V」の数）
    Entry {
        key: "相手の場の「ポケモンex・V」の数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::ExOrV),
                },
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手の場のたねポケモンの数）
    Entry {
        key: "相手の場のたねポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                },
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手の場のポケモンについているエネルギーの合計×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手の場のポケモンについているエネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手の場のポケモンについているエネルギーの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手の場のポケモンについているエネルギーの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のポケモン全員についているエネルギーの数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の場のポケモンについているエネルギーの数×50ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(
                times_damage(Expr::Energies(Target::Field(PlayerSpec::Opponent)), 50)
                    .and(gx_attack()),
            )
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手の場のポケモンについているエネルギーの数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、相手のポケモン全員についているエネルギーの数）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手の場のポケモンについているエネルギーの数×70ダメージ。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(
                times_damage(Expr::Energies(Target::Field(PlayerSpec::Opponent)), 70)
                    .and(vstar_power()),
            )
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、相手のポケモン全員についている特殊エネルギーの枚数）
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーの枚数×70ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                },
                70,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、相手のポケモン全員にのっているダメカンの数）
    Entry {
        key: "相手の場のポケモンにのっているダメカンの数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::DamageCounters(Target::Field(PlayerSpec::Opponent)),
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手のポケモン全員にのっているダメカンの数）
    Entry {
        key: "相手の場のポケモンにのっているダメカンの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Field(PlayerSpec::Opponent)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のポケモン全員にのっているダメカンの数）
    Entry {
        key: "相手の場のポケモンにのっているダメカンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::DamageCounters(Target::Field(PlayerSpec::Opponent)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手の場の特性を持つポケモンの数）
    Entry {
        key: "相手の場の特性を持つポケモンの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        with_ability: true,
                        ..PokemonTraits::default()
                    }),
                },
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手の場の特性を持つポケモンの数）
    Entry {
        key: "相手の場の特性を持つポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        with_ability: true,
                        ..PokemonTraits::default()
                    }),
                },
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、相手の場の特性を持つポケモンの数）
    Entry {
        key: "相手の場の特性を持つポケモンの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        with_ability: true,
                        ..PokemonTraits::default()
                    }),
                },
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手の場の特性を持つポケモンの数）
    Entry {
        key: "相手の場の特性を持つポケモンの数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        with_ability: true,
                        ..PokemonTraits::default()
                    }),
                },
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手の場の進化ポケモンの数）
    Entry {
        key: "相手の場の進化ポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    add(
                        add(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                                    filter: PokemonFilter::OfStage(Stage::Stage1),
                                },
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                                    filter: PokemonFilter::OfStage(Stage::Stage2),
                                },
                            ),
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::OfStage(Stage::Mega),
                            },
                        ),
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::OfStage(Stage::VMax),
                        },
                    ),
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::OfStage(Stage::VStar),
                    },
                ),
                50,
            ))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュし、そのカードが{cards}なら、{n}ダメージ追加。（値 1、60、エネルギー）
    Entry {
        key: "相手の山札を上から1枚トラッシュし、そのカードがエネルギーなら、\
              60ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: n(1),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                n(60),
            ))))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュし、そのカードが{cards}なら、{n}ダメージ追加。（値 1、80、トレーナーズ）
    Entry {
        key: "相手の山札を上から1枚トラッシュし、そのカードがトレーナーズなら、\
              80ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: n(1),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                n(80),
            ))))
        },
    },
    // 規則 〜なら、：相手の手札が{n}枚以下（値 3） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "相手の手札が3枚以下なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(n(3), n(1)),
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：相手の手札が{n}枚以下（値 3） ＋ 句 このワザは失敗。
    Entry {
        key: "相手の手札が3枚以下なら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    Cmp::Le,
                    n(3),
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：相手の手札が{n}枚以下（値 5） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "相手の手札が5枚以下なら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(n(5), n(1)),
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：相手の手札が{n}枚以下（値 5） ＋ 句 このワザは失敗。
    Entry {
        key: "相手の手札が5枚以下なら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    Cmp::Le,
                    n(5),
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                50,
            ))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 120、エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の手札を見て、その中にあるエネルギーの枚数×120ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                120,
            ))
            .and(gx_attack()))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 80、エネルギー）
    Entry {
        key: "相手の手札を見て、その中にあるエネルギーの枚数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                80,
            )))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 60、サポート）
    Entry {
        key: "相手の手札を見て、その中にあるサポートの枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::Trainer(TrainerKind::Supporter)),
                60,
            )))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 20、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中にあるトレーナーズの枚数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                20,
            )))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 30、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中にあるトレーナーズの枚数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                30,
            )))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 40、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中にあるトレーナーズの枚数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                40,
            )))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 50、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中にあるトレーナーズの枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                50,
            )))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 60、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中にあるトレーナーズの枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                60,
            )))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ。（値 70、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中にあるトレーナーズの枚数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                70,
            )))
        },
    },
    // 全体 相手の手札を見て、その中にエネルギーがあるなら、{n}ダメージ追加。（値 60）
    Entry {
        key: "相手の手札を見て、その中にエネルギーがあるなら、60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            ))))
        },
    },
    // 全体 相手の手札を見て、その中にエネルギーがあるなら、{n}ダメージ追加。（値 90）
    Entry {
        key: "相手の手札を見て、その中にエネルギーがあるなら、90ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            ))))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ追加。（値 40、エネルギー）
    Entry {
        key: "相手の手札を見て、その中のエネルギーの枚数×40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(bonus_damage(mul(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                n(40),
            ))))
        },
    },
    // 全体 相手の手札を見て、その中のポケモンを1枚選び、相手の山札の下にもどす。もどした場合、{n}ダメージを追加。（値 30）
    Entry {
        key: "相手の手札を見て、その中のポケモンを1枚選び、相手の山札の下にもどす。\
              もどした場合、30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckBottom,
                },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(30)))))
        },
    },
    // 全体 相手は相手自身のベンチポケモンの数ぶんコインを投げる。相手のバトルポケモンに、ウラの数×{n}ダメージ。このワザのダメージは弱点・抵抗力を計算しない。（値 80）
    Entry {
        key: "相手は相手自身のベンチポケモンの数ぶんコインを投げる。\
              相手のバトルポケモンに、ウラの数×80ダメージ。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::Opponent,
                flips: Flips::Times(Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent))),
                store: Var(0),
            })
            .and(times_damage(Expr::Tails(Var(0)), 80))
            .and(without_weakness()))
        },
    },
    // 全体 相手プレイヤーとジャンケンをし、自分が勝ったなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。
    Entry {
        key: "相手プレイヤーとジャンケンをし、自分が勝ったなら、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PlayRockPaperScissors { store: Var(0) },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        continuous(
                            Target::This,
                            ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                            Duration::OpponentsNextTurn,
                        ),
                        continuous(
                            Target::This,
                            ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                            Duration::OpponentsNextTurn,
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 規則 〜なら、：自分がすでにVSTARパワーを使っていた ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分がすでにVSTARパワーを使っていたなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::VstarPowerUsed(PlayerSpec::You))),
                n(120),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、自分がすでにとったサイドの枚数）
    Entry {
        key: "自分がすでにとったサイドの枚数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、自分がすでにとったサイドの枚数）
    Entry {
        key: "自分がすでにとったサイドの枚数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、自分がすでにとったサイドの枚数）
    Entry {
        key: "自分がすでにとったサイドの枚数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、自分がすでにとったサイドの枚数）
    Entry {
        key: "自分がすでにとったサイドの枚数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                n(50),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、自分がすでにとったサイドの枚数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分がすでにとったサイドの枚数×50ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                n(50),
            ))
            .and(gx_attack()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、自分がすでにとったサイドの枚数）
    Entry {
        key: "自分がすでにとったサイドの枚数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、自分がすでにとったサイドの枚数）
    Entry {
        key: "自分がすでにとったサイドの枚数×70ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                70,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 80、自分がすでにとったサイドの枚数）
    Entry {
        key: "自分がすでにとったサイドの枚数×80ダメージ。",
        build: |_| {
            Ok(times_damage(
                sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)),
                80,
            ))
        },
    },
    // 句 自分の「{card_name}」についているエネルギーの数×{n}ダメージ追加。（値 20）
    Entry {
        key: "自分の「{card_name}」についているエネルギーの数×20ダメージ\
              を追加。",
        build: |p| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::SameName(p.card(0)?),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::Energies(Target::Chosen(Var(0))),
                n(20),
            ))))
        },
    },
    // 句 自分の{kind}全員についている{type}エネルギーの数×{n}ダメージ追加。（値 雷、20、「ナンジャモのポケモン」）
    Entry {
        key: "自分の「ナンジャモのポケモン」全員についている雷エネルギーの数×20ダメ\
              ージ追加。",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::WithTag(owned_by("ナンジャモ")?),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::EnergiesOf(Target::Chosen(Var(0)), EnergyType::Lightning),
                n(20),
            ))))
        },
    },
    // 全体 自分のサイドの枚数×{n}ダメージ。（値 20）
    Entry {
        key: "自分のサイドの枚数×20ダメージ。",
        build: |_| Ok(times_damage(Expr::PrizesRemaining(PlayerSpec::You), 20)),
    },
    // 全体 自分のサイドの枚数×{n}ダメージ。（値 40）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のサイドの枚数×40ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(times_damage(Expr::PrizesRemaining(PlayerSpec::You), 40).and(gx_attack())),
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚（値 1） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分のサイドの残り枚数が1枚なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::You), n(1)), n(1)),
                            min(sub(n(1), Expr::PrizesRemaining(PlayerSpec::You)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚（値 3） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のサイドの残り枚数が3枚なら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::You), n(3)), n(1)),
                            min(sub(n(3), Expr::PrizesRemaining(PlayerSpec::You)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚（値 4） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分のサイドの残り枚数が4枚なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::You), n(4)), n(1)),
                            min(sub(n(4), Expr::PrizesRemaining(PlayerSpec::You)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚（値 6） ＋ 句 {n}ダメージ追加。（値 200）
    Entry {
        key: "自分のサイドの残り枚数が6枚なら、200ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(sub(Expr::PrizesRemaining(PlayerSpec::You), n(6)), n(1)),
                            min(sub(n(6), Expr::PrizesRemaining(PlayerSpec::You)), n(1)),
                        ),
                        n(1),
                    ),
                ),
                n(200),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚・{n}枚・{n}枚（値 6、4、2） ＋ 句 このワザは失敗。
    Entry {
        key: "自分のサイドの残り枚数が6枚・4枚・2枚なら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Or(vec![
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(6)),
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(4)),
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(2)),
                ]),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        Expr::PrizesRemaining(PlayerSpec::You),
                        Expr::PrizesRemaining(PlayerSpec::Opponent),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              80ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        Expr::PrizesRemaining(PlayerSpec::You),
                        Expr::PrizesRemaining(PlayerSpec::Opponent),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        Expr::PrizesRemaining(PlayerSpec::You),
                        Expr::PrizesRemaining(PlayerSpec::Opponent),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        Expr::PrizesRemaining(PlayerSpec::You),
                        Expr::PrizesRemaining(PlayerSpec::Opponent),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分のトラッシュに{cards}が{n}枚以上ある（値 4、、特性「ばけがくれ」を持つポケモン） ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが4枚以上あるなら、\
              140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::WithSkill(ability_named("ばけがくれ")?),
                            },
                            n(1),
                        ),
                        n(4),
                    ),
                    n(1),
                ),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：自分のトラッシュに「{card_name}」がある ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "自分のトラッシュに「{card_name}」があるなら、\
              150ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：自分のトラッシュに「{card_name}」がある ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "自分のトラッシュに「{card_name}」があるなら、\
              70ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：自分のトラッシュに「{card_name}」がある ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のトラッシュに「{card_name}」があるなら、\
              80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のトラッシュに{cards}が{n}枚以上ある（値 10、「基本炎エネルギー」） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "自分のトラッシュに「基本炎エネルギー」が10枚以上あるなら、\
              100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                            },
                            n(1),
                        ),
                        n(10),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のトラッシュにある、ワザ「だんけつのつばさ」を持つポケモンの枚数）
    Entry {
        key: "自分のトラッシュにある、\
              ワザ「だんけつのつばさ」を持つポケモンの枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::WithSkill(attack_named("だんけつのつばさ")?),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のトラッシュにある、ワザ「マッドパーティ」を持つポケモンの数）
    Entry {
        key: "自分のトラッシュにある、\
              ワザ「マッドパーティ」を持つポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::WithSkill(attack_named("マッドパーティ")?),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のトラッシュにある、名前に「ロケット団」とつくサポートの枚数）
    Entry {
        key: "自分のトラッシュにある、\
              名前に「ロケット団」とつくサポートの枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Supporter),
                        CardFilter::NameContains(name_part("ロケット団")?),
                    ]),
                },
                20,
            ))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」と「{card_name}」の枚数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分のトラッシュにある「{card_name}」と「{card_name\
              }」の枚数×30ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyOf(vec![
                        CardFilter::SameName(p.card(0)?),
                        CardFilter::SameName(p.card(1)?),
                    ]),
                },
                n(30),
            )))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」の枚数×{n}ダメージ。（値 40）
    Entry {
        key: "自分のトラッシュにある「{card_name}」の枚数×40ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                },
                40,
            ))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」の枚数×{n}ダメージ。（値 50）
    Entry {
        key: "自分のトラッシュにある「{card_name}」の枚数×50ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                },
                50,
            ))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」の枚数×{n}ダメージ追加。（値 50）
    Entry {
        key: "自分のトラッシュにある「{card_name}」の枚数×50ダメージ追加\
              。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                },
                n(50),
            )))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」の枚数×{n}ダメージ。（値 60）
    Entry {
        key: "自分のトラッシュにある「{card_name}」の枚数×60ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                },
                60,
            ))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」の枚数×{n}ダメージ追加。（値 60）
    Entry {
        key: "自分のトラッシュにある「{card_name}」の枚数×60ダメージ追加\
              。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                },
                n(60),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のトラッシュにある「いちげき」のポケモンの枚数）
    Entry {
        key: "自分のトラッシュにある「いちげき」のポケモンの枚数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonWithTag(CardTag::SingleStrike),
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、自分のトラッシュにある「ポケモンのどうぐ」の枚数）
    Entry {
        key: "自分のトラッシュにある「ポケモンのどうぐ」の枚数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Tool),
                },
                10,
            ))
        },
    },
    // 全体 自分のトラッシュにある「ポケモンのどうぐ」をすべて相手に見せて、その枚数×{n}ダメージ。その後、見せた「ポケモンのどうぐ」を山札にもどして切る。（値 30）
    Entry {
        key: "自分のトラッシュにある「ポケモンのどうぐ」をすべて相手に見せて、\
              その枚数×30ダメージ。\
              その後、見せた「ポケモンのどうぐ」を山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::Trainer(TrainerKind::Tool),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 30))
            .and(effects(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 句 自分のトラッシュにある「ポケモンのどうぐ」を好きなだけロストゾーンに置き、その枚数×{n}ダメージ追加。（値 40）
    Entry {
        key: "自分のトラッシュにある「ポケモンのどうぐ」を好きなだけロストゾーンに置き\
              、その枚数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::WholeDiscard(PlayerSpec::You),
                    filter: CardFilter::Trainer(TrainerKind::Tool),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40)))))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のトラッシュにある「古代」のカードの枚数）
    Entry {
        key: "自分のトラッシュにある「古代」のカードの枚数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::WithTag(CardTag::Ancient),
                },
                n(10),
            )))
        },
    },
    // 全体 自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せ、その枚数×{n}ダメージ。その後、見せたエネルギーを山札にもどして切る。（値 水、20）
    Entry {
        key: "自分のトラッシュにある「基本水エネルギー」をすべて相手に見せ、\
              その枚数×20ダメージ。その後、見せたエネルギーを山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 20))
            .and(effects(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 全体 自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せて、その枚数×{n}ダメージ。その後、見せたエネルギーを山札にもどして切る。（値 炎、30）
    Entry {
        key: "自分のトラッシュにある「基本炎エネルギー」をすべて相手に見せて、\
              その枚数×30ダメージ。その後、見せたエネルギーを山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 30))
            .and(effects(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、自分のトラッシュにあるエネルギーの枚数）
    Entry {
        key: "自分のトラッシュにあるエネルギーの枚数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                },
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分のトラッシュにあるエネルギーの枚数）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにあるエネルギーの枚数×30ダメージ。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                },
                30,
            )
            .and(vstar_power()))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のトラッシュにあるサポートの枚数）
    Entry {
        key: "自分のトラッシュにあるサポートの枚数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分のトラッシュにあるドラゴンポケモンの枚数）
    Entry {
        key: "自分のトラッシュにあるドラゴンポケモンの枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonOfType(EnergyType::Dragon),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のトラッシュにあるポケモンの枚数）
    Entry {
        key: "自分のトラッシュにあるポケモンの枚数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のトラッシュにあるポケモンの枚数）
    Entry {
        key: "自分のトラッシュにあるポケモンの枚数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分のトラッシュにあるポケモンの枚数）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにあるポケモンの枚数×30ダメージ。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                },
                30,
            )
            .and(vstar_power()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のトラッシュにある、ワザ「よるのこうしん」を持つポケモンの枚数）
    Entry {
        key: "自分のトラッシュにあるワザ「よるのこうしん」を持つポケモンの枚数×20ダ\
              メージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::WithSkill(attack_named("よるのこうしん")?),
                },
                20,
            ))
        },
    },
    // 全体 自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×{n}ダメージ。その後、見せたエネルギーを山札にもどして切る。（値 20）
    Entry {
        key: "自分のトラッシュにある基本エネルギーをすべて相手に見せ、\
              その枚数×20ダメージ。その後、見せたエネルギーを山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 20))
            .and(effects(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 全体 自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×{n}ダメージ追加。その後、見せたエネルギーを山札にもどして切る。（値 20）
    Entry {
        key: "自分のトラッシュにある基本エネルギーをすべて相手に見せ、\
              その枚数×20ダメージ追加。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(20))))
            .and(effects(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 全体 自分のトラッシュにある{type}エネルギーと{type}エネルギーをすべて相手に見せて、そのエネルギーの枚数×{n}ダメージ。その後、見せたエネルギーを山札にもどし、山札を切る。（値 水、雷、20）
    Entry {
        key: "自分のトラッシュにある水エネルギーと雷エネルギーをすべて相手に見せて、\
              そのエネルギーの枚数×20ダメージ。\
              その後、見せたエネルギーを山札にもどし、山札を切る。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::AnyOf(vec![
                    CardFilter::EnergyOf(EnergyType::Water),
                    CardFilter::EnergyOf(EnergyType::Lightning),
                ]),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 20))
            .and(effects(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、自分のトラッシュにある水エネルギーの枚数）
    Entry {
        key: "自分のトラッシュにある水エネルギーの枚数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                },
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のトラッシュにある炎エネルギーの枚数）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある炎エネルギーの枚数×20ダメージ。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                },
                20,
            )
            .and(gx_attack()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、自分のトラッシュにある超ポケモンの枚数）
    Entry {
        key: "自分のトラッシュにある超ポケモンの枚数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonOfType(EnergyType::Psychic),
                },
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のトラッシュにある超ポケモンの枚数）
    Entry {
        key: "自分のトラッシュにある超ポケモンの枚数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonOfType(EnergyType::Psychic),
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のトラッシュにある闘ポケモンの枚数）
    Entry {
        key: "自分のトラッシュにある闘ポケモンの枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonOfType(EnergyType::Fighting),
                },
                20,
            ))
        },
    },
    // 規則 〜なら、：自分のトラッシュに{cards}が1枚もない（値 サポート） ＋ 句 {n}ダメージ追加。（値 130）
    Entry {
        key: "自分のトラッシュにサポートが1枚もないなら、130ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(
                                Expr::CardsMatching {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(130),
            )))
        },
    },
    // 規則 〜なら、：自分のトラッシュに{cards}が{n}枚以上ない（値 10、炎エネルギー） ＋ 句 このワザは失敗。
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 10、炎エネルギー）
    Entry {
        key: "自分のトラッシュに炎エネルギーが10枚以上ないなら、このワザは失敗。\
              自分のトラッシュから炎エネルギーを10枚選び、相手に見せてから、\
              山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                    },
                    Cmp::Ge,
                    n(10),
                ))),
                Effect::FailAttack,
            ))
            .and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Exactly(n(10)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ]))))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 2進化ポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "自分のベンチに2進化ポケモンがいるなら、70ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfStage(Stage::Stage2),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 2進化ポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分のベンチに2進化ポケモンがいるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfStage(Stage::Stage2),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 M進化ポケモン） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "自分のベンチにM進化ポケモンがいるなら、50ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::WithTag(CardTag::MegaEvolution),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 、名前に「ニドキング」とつくポケモン） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分のベンチに、名前に「ニドキング」とつくポケモンがいるなら、\
              120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::NameContains(name_part("ニドキング")?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 全体 自分のベンチに「{card_name}」「{card_name}」「{card_name}」がいるなら、{n}ダメージ追加。（値 170）
    Entry {
        key: "自分のベンチに「{card_name}」「{card_name}」「{c\
              ard_name}」がいるなら、170ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(2)?),
                    ),
                ]))),
                n(170),
            )))
        },
    },
    // 全体 自分のベンチに「{card_name}」「{card_name}」「{card_name}」がいるなら、{n}ダメージ追加。（値 70）
    Entry {
        key: "自分のベンチに「{card_name}」「{card_name}」「{c\
              ard_name}」がいるなら、70ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(2)?),
                    ),
                ]))),
                n(70),
            )))
        },
    },
    // 全体 自分のベンチに「{card_name}」「{card_name}」がいないなら、このワザは失敗。
    Entry {
        key: "自分のベンチに「{card_name}」「{card_name}」がいな\
              いなら、このワザは失敗。",
        build: |p| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                ]))),
                Effect::FailAttack,
            )))
        },
    },
    // 全体 自分のベンチに「{card_name}」「{card_name}」がいるなら、{n}ダメージ追加。（値 150）
    Entry {
        key: "自分のベンチに「{card_name}」「{card_name}」がいる\
              なら、150ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                ]))),
                n(150),
            )))
        },
    },
    // 全体 自分のベンチに「{card_name}」「{card_name}」がいるなら、{n}ダメージ追加。（値 90）
    Entry {
        key: "自分のベンチに「{card_name}」「{card_name}」がいる\
              なら、90ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                ]))),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいない ＋ 句 このワザは失敗。
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチに「{card_name}」がいないなら、このワザは失敗。\
              このワザのダメージは弱点・抵抗力を計算しない。",
        build: |p| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ))),
                Effect::FailAttack,
            ))
            .and(without_weakness()))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、100ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、120ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、20ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、20ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、30ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、40ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、40ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(40),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、50ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、50ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、60ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、60ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、80ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、90ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、\
              相手のベンチポケモン1匹にも、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(before_damage(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 60)))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {who}にも、それぞれ{n}ダメージ。（値 20、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、\
              相手のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(also_damage_by(
                Target::Bench(PlayerSpec::Opponent),
                mul(
                    min(
                        sub(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::SameName(p.card(0)?),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(20),
                ),
            ))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 「テラスタル」のポケモン） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "自分のベンチに「テラスタル」のポケモンがいるなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::WithTag(CardTag::Terastal),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 全体 自分のベンチの「{card_name}」の数×{n}ダメージ追加。（値 40）
    Entry {
        key: "自分のベンチにいる「{card_name}」の数×40ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                n(40),
            )))
        },
    },
    // 全体 自分のベンチにそれぞれ、「{card_name}」がいるなら{n}ダメージ追加、「{card_name}」がいるなら{n}ダメージ追加、「{card_name}」がいるなら{n}ダメージ追加。（値 30、60、90）
    Entry {
        key: "自分のベンチにそれぞれ、\
              「{card_name}」がいるなら30ダメージを追加、\
              「{card_name}」がいるなら60ダメージを追加、\
              「{card_name}」がいるなら90ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(add(
                add(
                    mul(
                        Expr::Holds(Box::new(Cond::And(vec![Cond::has_pokemon(
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::SameName(p.card(0)?),
                        )]))),
                        n(30),
                    ),
                    mul(
                        Expr::Holds(Box::new(Cond::And(vec![Cond::has_pokemon(
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::SameName(p.card(1)?),
                        )]))),
                        n(60),
                    ),
                ),
                mul(
                    Expr::Holds(Box::new(Cond::And(vec![Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(2)?),
                    )]))),
                    n(90),
                ),
            )))
        },
    },
    // 全体 自分のベンチにそれぞれ、「{card_name}」がいるなら{n}ダメージを追加、「{card_name}」がいるなら{n}ダメージを追加。（値 30、60）
    Entry {
        key: "自分のベンチにそれぞれ、\
              「{card_name}」がいるなら30ダメージを追加、\
              「{card_name}」がいるなら60ダメージを追加。",
        build: |p| {
            Ok(bonus_damage(add(
                mul(
                    min(
                        sub(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::SameName(p.card(0)?),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(30),
                ),
                mul(
                    min(
                        sub(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::SameName(p.card(1)?),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                    n(60),
                ),
            )))
        },
    },
    // 全体 自分のベンチにそれぞれ、「{card_name}」がいるなら{n}ダメージ追加、「{card_name}」がいるなら{n}ダメージ追加、「{card_name}」がいるなら{n}ダメージ追加。（値 60、90、120）
    Entry {
        key: "自分のベンチにそれぞれ、\
              「{card_name}」がいるなら60ダメージ追加、\
              「{card_name}」がいるなら90ダメージ追加、\
              「{card_name}」がいるなら120ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(add(
                add(
                    mul(
                        Expr::Holds(Box::new(Cond::And(vec![Cond::has_pokemon(
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::SameName(p.card(0)?),
                        )]))),
                        n(60),
                    ),
                    mul(
                        Expr::Holds(Box::new(Cond::And(vec![Cond::has_pokemon(
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::SameName(p.card(1)?),
                        )]))),
                        n(90),
                    ),
                ),
                mul(
                    Expr::Holds(Box::new(Cond::And(vec![Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(2)?),
                    )]))),
                    n(120),
                ),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 フェアリーポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチにフェアリーポケモンがいるなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Fairy),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 悪タイプの2進化ポケモン） ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "自分のベンチに悪タイプの2進化ポケモンがいるなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::AllOf(PokemonTraits {
                                    energy_type: Some(EnergyType::Darkness),
                                    stage: Some(Stage::Stage2),
                                    ..PokemonTraits::default()
                                }),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 鋼ポケモン） ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のベンチに鋼ポケモンがいるなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Metal),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 雷ポケモン） ＋ 句 {n}ダメージ追加。（値 20）
    Entry {
        key: "自分のベンチに雷ポケモンがいるなら、20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Lightning),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(20),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 雷ポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチに雷ポケモンがいるなら、30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Lightning),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、自分のベンチの2進化ポケモンの数）
    Entry {
        key: "自分のベンチの2進化ポケモンの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Stage2),
                },
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のベンチの、ワザ「みんなでころがる」を持つポケモンの数）
    Entry {
        key: "自分のベンチの、\
              ワザ「みんなでころがる」を持つポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("みんなでころがる")?),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分のベンチの、名前に「タイレーツ」とつくポケモンの数）
    Entry {
        key: "自分のベンチの、名前に「タイレーツ」とつくポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::NameContains(name_part("タイレーツ")?),
                },
                30,
            ))
        },
    },
    // 規則 〜なら、：自分のベンチの「{card_name}」にダメカンがのっている ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分のベンチの「{card_name}」にダメカンがのっているなら、\
              120ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::AllOf(PokemonTraits {
                                    name: Some(p.card(0)?),
                                    damaged: true,
                                    ..PokemonTraits::default()
                                }),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチの「{card_name}」にダメカンがのっている ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分のベンチの「{card_name}」にダメカンがのっているなら、\
              90ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::AllOf(PokemonTraits {
                                    name: Some(p.card(0)?),
                                    damaged: true,
                                    ..PokemonTraits::default()
                                }),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 全体 自分のベンチの「{card_name}」の数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチの「{card_name}」の数×30ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                n(30),
            )))
        },
    },
    // 全体 自分のベンチの「{card_name}」の数×{n}ダメージ追加。（値 80）
    Entry {
        key: "自分のベンチの「{card_name}」の数×80ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                n(80),
            )))
        },
    },
    // 全体 自分のベンチの「{card_name}」を1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。山札にもどせないなら、このワザは失敗。
    Entry {
        key: "自分のベンチの「{card_name}」を1匹選び、そのポケモンと、\
              ついているすべてのカードを、山札にもどして切る。\
              山札にもどせないなら、このワザは失敗。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Not(Box::new(Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ))),
                    Effect::FailAttack,
                ),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ])))
        },
    },
    // 全体 自分のベンチの「{card_name}」を、相手の場のポケモンの数ぶんまでトラッシュし、トラッシュした数ぶん、相手のポケモンを選ぶ。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、それぞれ{n}ダメージ。（値 100）
    Entry {
        key: "自分のベンチの「{card_name}」を、\
              相手の場のポケモンの数ぶんまでトラッシュし、トラッシュした数ぶん、\
              相手のポケモンを選ぶ。\
              その後、選んだポケモン全員に、弱点・抵抗力を計算せず、\
              それぞれ100ダメージ。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                    selection: Selection::UpTo(Expr::PokemonCount(Target::Field(
                        PlayerSpec::Opponent,
                    ))),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Count(Var(0))),
                    store: Var(1),
                },
            ]))
            .and(also_damage(Target::Chosen(Var(1)), 100))
            .and(unprinted())
            .and(without_weakness()))
        },
    },
    // 全体 自分のベンチの「{card_name}」を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 60）
    Entry {
        key: "自分のベンチの「{card_name}」を好きなだけトラッシュし、\
              その枚数×60ダメージ。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 全体 自分のベンチの「{card_name}」全員にのっているダメカンの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチの「{card_name}」全員にのっているダメカンの数×3\
              0ダメージ追加。",
        build: |p| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::SameName(p.card(0)?),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::DamageCounters(Target::Chosen(Var(0))),
                n(30),
            ))))
        },
    },
    // 全体 自分のベンチの「{card_name}」全員にのっているダメカンの数×{n}ダメージ。（値 40）
    Entry {
        key: "自分のベンチの「{card_name}」全員にのっているダメカンの数×4\
              0ダメージ。",
        build: |p| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::SameName(p.card(0)?),
                store: Var(0),
            })
            .and(times_damage(
                Expr::DamageCounters(Target::Chosen(Var(0))),
                40,
            )))
        },
    },
    // 句 自分のベンチの{kind}全員にのっているダメカンの数×{n}ダメージ。（値 10、「いちげき」のポケモン）
    Entry {
        key: "自分のベンチの「いちげき」のポケモン全員にのっているダメカンの数×10ダ\
              メージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::WithTag(CardTag::SingleStrike),
                store: Var(0),
            })
            .and(times_damage(
                Expr::DamageCounters(Target::Chosen(Var(0))),
                10,
            )))
        },
    },
    // 句 自分のベンチの{kind}全員にのっているダメカンの数×{n}ダメージ。（値 10、「シロナのポケモン」）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "自分のベンチの「シロナのポケモン」全員にのっているダメカンの数×10ダメ\
              ージ。このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::WithTag(owned_by("シロナ")?),
                store: Var(0),
            })
            .and(times_damage(
                Expr::DamageCounters(Target::Chosen(Var(0))),
                10,
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のベンチの「マグマ団」のポケモンの数）
    Entry {
        key: "自分のベンチの「マグマ団」のポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(owned_by("マグマ団")?),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、自分のベンチの「メガシンカex」の数）
    Entry {
        key: "自分のベンチの「メガシンカex」の数×60ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::MegaEx),
                },
                60,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、自分のベンチのダメカンがのっているポケモンの数）
    Entry {
        key: "自分のベンチのダメカンがのっているポケモンの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                },
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、自分のベンチのダメカンがのっているポケモンの数）
    Entry {
        key: "自分のベンチのダメカンがのっているポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                },
                50,
            ))
        },
    },
    // 規則 〜なら、：自分のベンチの{type}ポケモンにダメカンがのっている（値 炎） ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "自分のベンチの炎ポケモンにダメカンがのっているなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::AllOf(PokemonTraits {
                                    energy_type: Some(EnergyType::Fire),
                                    damaged: true,
                                    ..PokemonTraits::default()
                                }),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、自分のベンチの炎ポケモンの数）
    Entry {
        key: "自分のベンチの炎ポケモンの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Fire),
                },
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、自分のベンチの草エネルギーがついているポケモンの数）
    Entry {
        key: "自分のベンチの草エネルギーがついているポケモンの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        }),
                        ..PokemonTraits::default()
                    }),
                },
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、自分のベンチの超ポケモンの数）
    Entry {
        key: "自分のベンチの超ポケモンの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Psychic),
                },
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、自分のベンチの進化ポケモンの数）
    Entry {
        key: "自分のベンチの進化ポケモンの数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    add(
                        add(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage1),
                                },
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage2),
                                },
                            ),
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfStage(Stage::Mega),
                            },
                        ),
                        Expr::PokemonMatching {
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::OfStage(Stage::VMax),
                        },
                    ),
                    Expr::PokemonMatching {
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::OfStage(Stage::VStar),
                    },
                ),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 50、自分のベンチの進化ポケモンの数）
    Entry {
        key: "自分のベンチの進化ポケモンの数×50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    add(
                        add(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage1),
                                },
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage2),
                                },
                            ),
                            Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfStage(Stage::Mega),
                            },
                        ),
                        Expr::PokemonMatching {
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::OfStage(Stage::VMax),
                        },
                    ),
                    Expr::PokemonMatching {
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::OfStage(Stage::VStar),
                    },
                ),
                n(50),
            )))
        },
    },
    // 句 自分のベンチの{kind}全員にのっているダメカンの数×{n}ダメージ。（値 20、闘ポケモン）
    Entry {
        key: "自分のベンチの闘ポケモン全員にのっているダメカンの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::OfType(EnergyType::Fighting),
                store: Var(0),
            })
            .and(times_damage(
                Expr::DamageCounters(Target::Chosen(Var(0))),
                20,
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、自分のベンチの雷ポケモンの数）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "自分のベンチの雷ポケモンの数×20ダメージ追加。\
              このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Lightning),
                },
                n(20),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、10）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン1匹にも、10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 10)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン1匹にも、20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン1匹にも、30ダメージ。\
              相手のベンチポケモン1匹にも、30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(1),
            }))
            .and(also_damage(Target::Chosen(Var(0)), 30))
            .and(also_damage(Target::Chosen(Var(1)), 30)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン1匹にも、30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン1匹にも、40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40)))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンが{n}匹以下（値 4） ＋ 句 このワザは失敗。
    Entry {
        key: "自分のベンチポケモンが4匹以下なら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Cmp::Le,
                    n(4),
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンが{n}匹いない（値 5） ＋ 句 このワザは失敗。
    Entry {
        key: "自分のベンチポケモンが5匹いないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Cmp::Ge,
                    n(5),
                ))),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンと相手のベンチポケモンの数が同じ ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分のベンチポケモンと相手のベンチポケモンの数が同じなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 全体 自分のベンチポケモンに「{card_name}」がついているなら、{n}ダメージ追加。（値 70）
    Entry {
        key: "自分のベンチポケモンに「{card_name}」がついているなら、\
              70ダメージ追加。",
        build: |p| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                                filter: CardFilter::SameName(p.card(0)?),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のベンチポケモンにのっているダメカンの数）
    Entry {
        key: "自分のベンチポケモンにのっているダメカンの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Bench(PlayerSpec::You)),
                n(10),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、100ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 110）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、110ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(110),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンにダメカンがのっている ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分のベンチポケモンにダメカンがのっているなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(1)),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 全体 自分のベンチポケモンのタイプの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチポケモンのタイプの数×30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::TypesOn(Target::Bench(PlayerSpec::You)),
                n(30),
            )))
        },
    },
    // 全体 自分のベンチポケモンのタイプの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチポケモンのタイプの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::TypesOn(Target::Bench(PlayerSpec::You)),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                n(10),
            )))
        },
    },
    // 全体 自分のベンチポケモンの数×{n}ダメージ追加。このワザのダメージは、弱点と、相手のバトルポケモンにかかっている効果を計算しない。（値 10）
    Entry {
        key: "自分のベンチポケモンの数×10ダメージ追加。\
              このワザのダメージは、弱点と、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                n(10),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness))
            .and(ignoring_effects()))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンの数が{n}匹以下（値 2） ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "自分のベンチポケモンの数が2匹以下なら、140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(n(2), n(1)),
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    ),
                    n(1),
                ),
                n(140),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 30、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数ぶんコインを投げ、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::PokemonCount(Target::Bench(PlayerSpec::You))),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモンを1匹選び、そのポケモンにも20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、40）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモンを1匹選び、そのポケモンにも40ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 40)))
        },
    },
    // 句 自分のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。（値 2、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモンを2匹選び、そのポケモンにも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(2)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 全体 自分のベンチポケモンを好きなだけトラッシュし、トラッシュしたベンチポケモンの数×{n}ダメージ追加。（値 10）
    Entry {
        key: "自分のベンチポケモンを好きなだけトラッシュし、\
              トラッシュしたベンチポケモンの数×10ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::SetNumber {
                    value: Expr::Count(Var(0)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(10)))))
        },
    },
    // 全体 自分のベンチポケモンを好きなだけトラッシュし、トラッシュしたベンチポケモンの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分のベンチポケモンを好きなだけトラッシュし、\
              トラッシュしたベンチポケモンの数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::SetNumber {
                    value: Expr::Count(Var(0)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(30)))))
        },
    },
    // 全体 自分のベンチポケモンを好きなだけトラッシュし、トラッシュしたベンチポケモンの数×{n}ダメージ追加。（値 40）
    Entry {
        key: "自分のベンチポケモンを好きなだけトラッシュし、\
              トラッシュしたベンチポケモンの数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::SetNumber {
                    value: Expr::Count(Var(0)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(40)))))
        },
    },
    // 全体 自分のベンチポケモン全員にのっているダメカンの数×{n}ダメージ。（値 10）
    Entry {
        key: "自分のベンチポケモン全員にのっているダメカンの数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::DamageCounters(Target::Bench(PlayerSpec::You)),
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分のベンチポケモンにのっているダメカンの数）
    Entry {
        key: "自分のベンチポケモン全員にのっているダメカンの数×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::DamageCounters(Target::Bench(PlayerSpec::You)),
                n(10),
            )))
        },
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、自分のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::You), 10)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、自分のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::You), 10)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、自分のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::You), 10)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 20、自分のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::You), 20)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 20、自分のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン全員にも、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::You), 20)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 30、自分のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::You), 30)),
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 自分のベンチポケモン全員） ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分のベンチポケモン全員にダメカンがのっているなら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::Compare(
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Damaged,
                        },
                        Cmp::Eq,
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    ),
                ]))),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：{who}にダメカンがのっている（値 自分のベンチポケモン全員） ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "自分のベンチポケモン全員にダメカンがのっているなら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::And(vec![
                    Cond::Compare(
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Damaged,
                        },
                        Cmp::Eq,
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    ),
                ]))),
                n(150),
            )))
        },
    },
    // 句 自分のポケモン{n}匹にも、{n}ダメージ。（値 1、60）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のポケモン1匹にも、60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 60)))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 悪、10、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分のポケモンについている悪エネルギーの合計×10ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Darkness),
                n(10),
            )))
        },
    },
    // 句 自分のポケモン{n}匹にも、{n}ダメージ。（値 1、20）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のポケモンを1匹選び、そのポケモンにも20ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 20)))
        },
    },
    // 句 自分のポケモン{n}匹にも、{n}ダメージ。（値 1、30）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のポケモンを1匹選び、そのポケモンにも30ダメージ。\
              ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        build: |_| {
            Ok(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            })
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分のポケモン全員についている「ポケモンのどうぐ」の数）
    Entry {
        key: "自分のポケモン全員についている「ポケモンのどうぐ」の数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Tools(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                },
                30,
            ))
        },
    },
    // 全体 自分のポケモン全員についている基本エネルギーのタイプの数×{n}ダメージ。（値 50）
    Entry {
        key: "自分のポケモン全員についている基本エネルギーのタイプの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(times_damage(Expr::TypesOf(Var(0)), 50)))
        },
    },
    // 全体 自分のポケモン全員についている{type}と{type}エネルギーの数×{n}ダメージ。（値 炎、雷、50）
    Entry {
        key: "自分のポケモン全員についている炎と雷エネルギーの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOfEither(
                    Target::Field(PlayerSpec::You),
                    EnergyType::Fire,
                    EnergyType::Lightning,
                ),
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 草、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分のポケモン全員についている草エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Grass),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 超、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分のポケモン全員についている超エネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Psychic),
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 超、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分のポケモン全員についている超エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Psychic),
                n(30),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 超、50、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分のポケモン全員についている超エネルギーの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Psychic),
                50,
            ))
        },
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 30、自分のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::You), 30)),
    },
    // 全体 自分の場に、相手の場のポケモンと同じタイプのポケモンがいるなら、{n}ダメージ追加。（値 120）
    Entry {
        key: "自分の場に、相手の場のポケモンと同じタイプのポケモンがいるなら、\
              120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::SharesTypeWithField(PlayerSpec::Opponent),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：自分の場に{kind}がいる（値 「プラズマ団」のポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "自分の場に「プラズマ団」のポケモンがいるなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::TeamPlasma),
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 句 自分の場の「{card_name}」の数×{n}ダメージ。（値 40）
    Entry {
        key: "自分の場にいる「{card_name}」の数×40ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の「プラズマ団」のポケモンの数）
    Entry {
        key: "自分の場にいる「プラズマ団」のポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::TeamPlasma),
                },
                30,
            ))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 20、自分の場のポケモンの数）
    Entry {
        key: "自分の場にいるポケモンの数ぶんコインを投げ、\
              「おもて」の数×20のダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::PokemonCount(Target::Field(PlayerSpec::You))),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 20)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の場の悪ポケモンの数）
    Entry {
        key: "自分の場にいる悪ポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Darkness),
                },
                20,
            ))
        },
    },
    // 句 自分の場の{type}ポケモンと{type}ポケモンの数×{n}ダメージ。（値 草、フェアリー、20）
    Entry {
        key: "自分の場にいる草ポケモンとフェアリーポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Grass),
                        or_type: Some(EnergyType::Fairy),
                        ..PokemonTraits::default()
                    }),
                },
                20,
            ))
        },
    },
    // 規則 〜なら、：自分の場にエネルギーが{n}個以上ある（値 3） ＋ 句 {n}ダメージ追加。（値 70）
    // 句 このワザのダメージは弱点を計算しない。
    Entry {
        key: "自分の場にエネルギーが3個以上あるなら、70ダメージ追加。\
              このワザのダメージは弱点を計算しない。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::Energies(Target::Field(PlayerSpec::You)), n(1)),
                        n(3),
                    ),
                    n(1),
                ),
                n(70),
            ))
            .and(damage_weakness(WeaknessRule::NoWeakness)))
        },
    },
    // 規則 〜なら、：自分の場にエネルギーが{n}個以上ある（値 5） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分の場にエネルギーが5個以上あるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(Expr::Energies(Target::Field(PlayerSpec::You)), n(1)),
                        n(5),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分の場に{type}エネルギーが{n}個以上ある（値 悪、3） ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "自分の場に悪エネルギーが3個以上あるなら、50ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Darkness),
                            n(1),
                        ),
                        n(3),
                    ),
                    n(1),
                ),
                n(50),
            )))
        },
    },
    // 規則 〜なら、：自分の場に{type}エネルギーが{n}個以上ある（値 悪、3） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分の場に悪エネルギーが3個以上あるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Darkness),
                            n(1),
                        ),
                        n(3),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分の場に{type}エネルギーが{n}個以上ある（値 水、4） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分の場に水エネルギーが4個以上あるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Water),
                            n(1),
                        ),
                        n(4),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分の場に{type}エネルギーが{n}個以上ある（値 炎、4） ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "自分の場に炎エネルギーが4個以上あるなら、60ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Fire),
                            n(1),
                        ),
                        n(4),
                    ),
                    n(1),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：自分の場に{type}エネルギーが{n}個以上ある（値 炎、4） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分の場に炎エネルギーが4個以上あるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Fire),
                            n(1),
                        ),
                        n(4),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分の場に{type}エネルギーが{n}個以上ある（値 雷、4） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分の場に雷エネルギーが4個以上あるなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Lightning),
                            n(1),
                        ),
                        n(4),
                    ),
                    n(1),
                ),
                n(90),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、自分の場の1進化ポケモンの数）
    Entry {
        key: "自分の場の1進化ポケモンの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Stage1),
                },
                40,
            ))
        },
    },
    // 全体 自分の場の、ダメカンがのっている名前に「ケンタロス」とつくポケモンの数×{n}ダメージ。（値 40）
    Entry {
        key: "自分の場の、\
              ダメカンがのっている名前に「ケンタロス」とつくポケモンの数×40ダメージ\
              。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        name_part: Some(name_part("ケンタロス")?),
                        damaged: true,
                        ..PokemonTraits::default()
                    }),
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "自分の場の、ワザ「りんしょう」を持つポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "自分の場の、ワザ「りんしょう」を持つポケモンの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "自分の場の、ワザ「りんしょう」を持つポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 70、自分の場の、ワザ「りんしょう」を持つポケモンの数）
    Entry {
        key: "自分の場の、ワザ「りんしょう」を持つポケモンの数×70ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithSkill(attack_named("りんしょう")?),
                },
                70,
            ))
        },
    },
    // 全体 自分の場の「{card_name}」と「{card_name}」の数×{n}ダメージ。自分の場の「{card_name}」と「{card_name}」全員にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 50、30）
    Entry {
        key: "自分の場の「{card_name}」と「{card_name}」の数×5\
              0ダメージ。\
              自分の場の「{card_name}」と「{card_name}」全員にも\
              、それぞれ30ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::AllOf(PokemonTraits {
                    name: Some(p.card(0)?),
                    or_name: Some(p.card(1)?),
                    ..PokemonTraits::default()
                }),
                store: Var(0),
            })
            .and(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        name: Some(p.card(0)?),
                        or_name: Some(p.card(1)?),
                        ..PokemonTraits::default()
                    }),
                },
                50,
            ))
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 自分の場の「{card_name}」の数×{n}ダメージ。（値 10）
    Entry {
        key: "自分の場の「{card_name}」の数×10ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                10,
            ))
        },
    },
    // 句 自分の場の「{card_name}」の数×{n}ダメージ。（値 70）
    Entry {
        key: "自分の場の「{card_name}」の数×70ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                70,
            ))
        },
    },
    // 全体 自分の場の「{card_name}」全員にのっているダメカンの数×{n}ダメージ。（値 20）
    Entry {
        key: "自分の場の「{card_name}」全員にのっているダメカンの数×20ダ\
              メージ。",
        build: |p| {
            Ok(before_damage(Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::SameName(p.card(0)?),
                store: Var(0),
            })
            .and(times_damage(
                Expr::DamageCounters(Target::Chosen(Var(0))),
                20,
            )))
        },
    },
    // 全体 自分の場の「{card_name}（『ポケモンex』をふくむ）」の数×{n}ダメージ。（値 110）
    Entry {
        key: "自分の場の「{card_name}（『ポケモンex』をふくむ）」の数×1\
              10ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        name: Some(p.card(0)?),
                        or_name: Some(p.ex_card(0)?),
                        ..PokemonTraits::default()
                    }),
                },
                110,
            ))
        },
    },
    // 全体 自分の場の「{card_name}（『ポケモンex』をふくむ）」の数×{n}ダメージ。（値 40）
    Entry {
        key: "自分の場の「{card_name}（『ポケモンex』をふくむ）」の数×4\
              0ダメージ。",
        build: |p| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        name: Some(p.card(0)?),
                        or_name: Some(p.ex_card(0)?),
                        ..PokemonTraits::default()
                    }),
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の場の「れんげき」のポケモンの数）
    Entry {
        key: "自分の場の「れんげき」のポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::RapidStrike),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の「れんげき」のポケモンの数）
    Entry {
        key: "自分の場の「れんげき」のポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::RapidStrike),
                },
                30,
            ))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 30、自分の場の「アクア団」のポケモンの数）
    Entry {
        key: "自分の場の「アクア団」のポケモンの数ぶんコインを投げ、\
              オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(owned_by("アクア団")?),
                }),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、自分の場の「エリカのポケモン」の数）
    Entry {
        key: "自分の場の「エリカのポケモン」の数×40ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(owned_by("エリカ")?),
                },
                40,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の「フュージョン」のポケモンの数）
    Entry {
        key: "自分の場の「フュージョン」のポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::FusionStrike),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の「ロケット団のポケモン」の数）
    Entry {
        key: "自分の場の「ロケット団のポケモン」の数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(owned_by("ロケット団")?),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の「古代」のポケモンの数）
    Entry {
        key: "自分の場の「古代」のポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::Ancient),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の場のたねポケモンの数）
    Entry {
        key: "自分の場のたねポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場のダメカンがのっているポケモンの数）
    Entry {
        key: "自分の場のダメカンがのっているポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、自分の場のダメカンがのっているポケモンの数）
    Entry {
        key: "自分の場のダメカンがのっているポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                },
                50,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 30、自分の場のフェアリーエネルギーがついているポケモンの数）
    Entry {
        key: "自分の場のフェアリーエネルギーがついているポケモンの数×30ダメージ追加\
              。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Fairy,
                            count: 1,
                        }),
                        ..PokemonTraits::default()
                    }),
                },
                n(30),
            )))
        },
    },
    // 全体 自分の場のポケモンについている「{card_name}」の数×{n}ダメージ。（値 70）
    Entry {
        key: "自分の場のポケモンについている「{card_name}」の数×70ダメー\
              ジ。",
        build: |p| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::SameName(p.card(0)?),
                },
                70,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分のポケモン全員についている「ポケモンのどうぐ」の数）
    Entry {
        key: "自分の場のポケモンについている「ポケモンのどうぐ」の数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsMatching {
                    from: CardSource::Tools(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のポケモン全員についているエネルギーの数）
    Entry {
        key: "自分の場のポケモンについているエネルギーの合計×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::You)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分のポケモン全員についているエネルギーの数）
    Entry {
        key: "自分の場のポケモンについているエネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::Energies(Target::Field(PlayerSpec::You)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 20、自分のポケモン全員についているエネルギーの数）
    Entry {
        key: "自分の場のポケモンについているエネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::Energies(Target::Field(PlayerSpec::You)),
                n(20),
            )))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 4、60、自分の場のポケモンについているエネルギー）
    Entry {
        key: "自分の場のポケモンについているエネルギーを4枚までトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::Any,
                selection: Selection::UpTo(n(4)),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 60))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ追加。（値 30、自分の場のポケモンについているエネルギー）
    Entry {
        key: "自分の場のポケモンについているエネルギーを好きなだけトラッシュし、\
              その枚数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::Any,
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(30))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ追加。（値 50、自分の場のポケモンについているエネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の場のポケモンについているエネルギーを好きなだけトラッシュし、\
              その枚数×50ダメージ追加。［対戦中、自分はGXワザを1回しか使えない。\
              ］",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::Any,
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(50))))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            }))
            .and(gx_attack()))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 60、自分の場のポケモンについているエネルギー）
    Entry {
        key: "自分の場のポケモンについているエネルギーを好きなだけトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::Any,
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 60))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 30、自分の場のポケモンについているエネルギー）
    Entry {
        key: "自分の場のポケモンについているエネルギーを好きなだけトラッシュし、\
              トラッシュしたエネルギーの枚数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::Any,
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 30))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ。（値 フェアリー、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについているフェアリーエネルギーの合計×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Fairy),
                30,
            ))
        },
    },
    // 句 自分のポケモン全員についている基本エネルギーのタイプの数×{n}ダメージ追加。（値 40）
    Entry {
        key: "自分の場のポケモンについている基本エネルギーのタイプの数×40ダメージ追\
              加。",
        build: |_| {
            Ok(before_damage(Effect::CollectCards {
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::BasicEnergy,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::TypesOf(Var(0)), n(40)))))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 70、自分の場のポケモンについている基本エネルギー）
    Entry {
        key: "自分の場のポケモンについている基本エネルギーを好きなだけトラッシュし、\
              その枚数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::BasicEnergy,
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 70))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 悪、20、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている悪エネルギーの合計×20ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Darkness),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 悪、20、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている悪エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Darkness),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 悪、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている悪エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Darkness),
                n(30),
            )))
        },
    },
    // 句 {held}を好きなだけトラッシュし、トラッシュした{type}エネルギーの数×{n}ダメージ。（値 悪、50、自分の場のポケモンについている悪エネルギー）
    Entry {
        key: "自分の場のポケモンについている悪エネルギーを好きなだけトラッシュし、\
              トラッシュした悪エネルギーの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Darkness),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(
                Expr::EnergiesAmong(Var(0), EnergyType::Darkness),
                50,
            ))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 水、20、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている水エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Water),
                n(20),
            )))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 60、自分の場のポケモンについている水エネルギー）
    Entry {
        key: "自分の場のポケモンについている水エネルギーを好きなだけトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Water),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 60))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 全体 自分の場のポケモンについている{type}エネルギーを好きなだけ山札にもどし、その枚数×{n}ダメージ。その場合、山札を切る。（値 水、40）
    Entry {
        key: "自分の場のポケモンについている水エネルギーを好きなだけ山札にもどし、\
              その枚数×40ダメージ。その場合、山札を切る。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ]))
            .and(times_damage(Expr::Count(Var(0)), 40)))
        },
    },
    // 全体 自分の場のポケモンについている{type}エネルギーを好きなだけ山札にもどし、その枚数×{n}ダメージ。その場合、山札を切る。（値 水、60）
    Entry {
        key: "自分の場のポケモンについている水エネルギーを好きなだけ山札にもどし、\
              その枚数×60ダメージ。その場合、山札を切る。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ]))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 50、自分の場のポケモンについている炎エネルギー）
    Entry {
        key: "自分の場のポケモンについている炎エネルギーを好きなだけトラッシュし、\
              その枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Fire),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 50))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 90、自分の場のポケモンについている炎エネルギー）
    Entry {
        key: "自分の場のポケモンについている炎エネルギーを好きなだけトラッシュし、\
              その枚数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Fire),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 90))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 50、自分の場のポケモンについている炎エネルギー）
    Entry {
        key: "自分の場のポケモンについている炎エネルギーを好きなだけトラッシュし、\
              トラッシュした枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Fire),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 50))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ。（値 草、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている草エネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Grass),
                30,
            ))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 3、70、自分の場のポケモンについている草エネルギー）
    Entry {
        key: "自分の場のポケモンについている草エネルギーを3枚までトラッシュし、\
              その枚数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Grass),
                selection: Selection::UpTo(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 70))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ。（値 超、20、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている超エネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Psychic),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 超、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている超エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Psychic),
                n(30),
            )))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 3、90、自分の場のポケモンについている超エネルギー）
    Entry {
        key: "自分の場のポケモンについている超エネルギーを3枚までトラッシュし、\
              その枚数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Psychic),
                selection: Selection::UpTo(n(3)),
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 90))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 50、自分の場のポケモンについている闘エネルギー）
    Entry {
        key: "自分の場のポケモンについている闘エネルギーを好きなだけトラッシュし、\
              その枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Fighting),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 50))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、トラッシュした{type}エネルギーの数×{n}ダメージ。（値 闘、40、自分の場のポケモンについている闘エネルギー）
    Entry {
        key: "自分の場のポケモンについている闘エネルギーを好きなだけトラッシュし、\
              トラッシュした闘エネルギーの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Fighting),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(
                Expr::EnergiesAmong(Var(0), EnergyType::Fighting),
                40,
            ))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ。（値 雷、20、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている雷エネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Lightning),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 雷、20、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている雷エネルギーの数×20ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Lightning),
                n(20),
            )))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 雷、30、自分のポケモン全員についている{type}エネルギーの数）
    Entry {
        key: "自分の場のポケモンについている雷エネルギーの数×30ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::EnergiesOf(Target::Field(PlayerSpec::You), EnergyType::Lightning),
                n(30),
            )))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 60、自分の場のポケモンについている雷エネルギー）
    Entry {
        key: "自分の場のポケモンについている雷エネルギーを好きなだけトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 60))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 30、自分の場のポケモンについている雷エネルギー）
    Entry {
        key: "自分の場のポケモンについている雷エネルギーを好きなだけトラッシュし、\
              トラッシュしたエネルギーの枚数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                selection: Selection::AnyNumber,
                store: Var(0),
            })
            .and(times_damage(Expr::Count(Var(0)), 30))
            .and(effects(Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            })))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の場のポケモンの数）
    Entry {
        key: "自分の場のポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場のポケモンの数）
    Entry {
        key: "自分の場のポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                30,
            ))
        },
    },
    // 全体 自分の場のポケモンの数が、相手の場のポケモンの数より少ないなら、その少ない数×{n}ダメージを追加。（値 60）
    Entry {
        key: "自分の場のポケモンの数が、相手の場のポケモンの数より少ないなら、\
              その少ない数×60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
                    Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                ),
                n(60),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 30、自分の場のポケモンの数）
    Entry {
        key: "自分の場のポケモンの数ぶんコインを投げ、オモテの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::PokemonCount(Target::Field(PlayerSpec::You))),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 30)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の悪ポケモンの数）
    Entry {
        key: "自分の場の悪ポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Darkness),
                },
                30,
            ))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数×{n}ダメージ。（値 60、自分の場の悪ポケモンの数）
    Entry {
        key: "自分の場の悪ポケモンの数ぶんコインを投げ、オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Darkness),
                }),
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)), 60)))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場の草ポケモンの数）
    Entry {
        key: "自分の場の草ポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Grass),
                },
                30,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 40、自分の場の進化ポケモンの数）
    Entry {
        key: "自分の場の進化ポケモンの数×40ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                add(
                    add(
                        add(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage1),
                                },
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage2),
                                },
                            ),
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::OfStage(Stage::Mega),
                            },
                        ),
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::OfStage(Stage::VMax),
                        },
                    ),
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfStage(Stage::VStar),
                    },
                ),
                n(40),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、自分の場の進化ポケモンの数）
    Entry {
        key: "自分の場の進化ポケモンの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(
                add(
                    add(
                        add(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage1),
                                },
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Stage2),
                                },
                            ),
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::OfStage(Stage::Mega),
                            },
                        ),
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::OfStage(Stage::VMax),
                        },
                    ),
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfStage(Stage::VStar),
                    },
                ),
                50,
            ))
        },
    },
    // 全体 自分の山札の残り枚数が1枚になるように上からトラッシュし、その中にあるエネルギーの枚数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分の山札の残り枚数が1枚になるように上からトラッシュし、\
              その中にあるエネルギーの枚数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: sub(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    n(1),
                ),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                n(30),
            ))))
        },
    },
    // 全体 自分の山札の残り枚数が{n}枚以下なら、{n}ダメージ追加。（値 3、130）
    Entry {
        key: "自分の山札の残り枚数が3枚以下なら、130ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(n(3), n(1)),
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::Any,
                        },
                    ),
                    n(1),
                ),
                n(130),
            )))
        },
    },
    // 全体 自分の山札の残り枚数が{n}枚以下なら、{n}ダメージ追加。（値 3、150）
    Entry {
        key: "自分の山札の残り枚数が3枚以下なら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(n(3), n(1)),
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::Any,
                        },
                    ),
                    n(1),
                ),
                n(150),
            )))
        },
    },
    // 全体 自分の山札の残り枚数が{n}枚以下なら、{n}ダメージ追加。（値 3、200）
    Entry {
        key: "自分の山札の残り枚数が3枚以下なら、200ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        add(n(3), n(1)),
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::Any,
                        },
                    ),
                    n(1),
                ),
                n(200),
            )))
        },
    },
    // 全体 自分の山札の残り枚数が{n}枚以下なら、相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］（値 3、2、120）
    Entry {
        key: "自分の山札の残り枚数が3枚以下なら、相手のベンチポケモン2匹にも、\
              それぞれ120ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Le,
                    n(3),
                ),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
            ))
            .and(also_damage(Target::Chosen(Var(0)), 120)))
        },
    },
    // 全体 自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、{n}ダメージ追加。その後、トラッシュしたエネルギーをこのポケモンにつける。（値 100）
    Entry {
        key: "自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、\
              100ダメージ追加。\
              その後、トラッシュしたエネルギーをこのポケモンにつける。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(1),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Chosen(Var(0)),
                                filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(100),
            )))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    store: Var(1),
                },
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
            ]))))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、そのカードが{cards}なら、{n}ダメージ追加。（値 1、30、エネルギー）
    Entry {
        key: "自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、\
              30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(1),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                n(30),
            ))))
        },
    },
    // 全体 自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、{n}ダメージ追加。その後、トラッシュしたエネルギーをこのポケモンにつける。（値 90）
    Entry {
        key: "自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、\
              90ダメージ追加。\
              その後、トラッシュしたエネルギーをこのポケモンにつける。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(1),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(
                    sub(
                        add(
                            Expr::CardsMatching {
                                from: CardSource::Chosen(Var(0)),
                                filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                            },
                            n(1),
                        ),
                        n(1),
                    ),
                    n(1),
                ),
                n(90),
            )))
            .and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    store: Var(1),
                },
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
            ]))))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、そのカードが{cards}なら、{n}ダメージ追加。（値 1、90、炎エネルギー）
    Entry {
        key: "自分の山札を上から1枚トラッシュし、そのカードが炎エネルギーなら、\
              90ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(1),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::CountOf(Var(0), CardFilter::EnergyOf(EnergyType::Fire)),
                n(90),
            ))))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ追加。（値 2、50、サポート）
    Entry {
        key: "自分の山札を上から2枚トラッシュし、\
              その中のサポートの枚数×50ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(2),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                Expr::CountOf(Var(0), CardFilter::Trainer(TrainerKind::Supporter)),
                n(50),
            ))))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 3、80、エネルギー）
    Entry {
        key: "自分の山札を上から3枚トラッシュし、\
              その中にあるエネルギーの枚数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(3),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                80,
            )))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 3、100、エネルギー）
    Entry {
        key: "自分の山札を上から3枚トラッシュし、\
              その中のエネルギーの枚数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(3),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                100,
            )))
        },
    },
    // 全体 自分の山札を上から{n}枚オモテにして、その中の{type}エネルギーの数×{n}ダメージを追加。その後、オモテにしたカードをすべて山札にもどし、山札を切る。（値 4、水、40）
    Entry {
        key: "自分の山札を上から4枚オモテにして、\
              その中の水エネルギーの数×40ダメージを追加。\
              その後、オモテにしたカードをすべて山札にもどし、山札を切る。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(bonus_damage(mul(
                Expr::CountOf(Var(0), CardFilter::EnergyOf(EnergyType::Water)),
                n(40),
            )))
            .and(effects(Effect::ShuffleDeck {
                player: PlayerSpec::You,
            })))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 4、50、炎エネルギー）
    Entry {
        key: "自分の山札を上から4枚トラッシュし、\
              その中の炎エネルギーの枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(4),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::EnergyOf(EnergyType::Fire)),
                50,
            )))
        },
    },
    // 全体 自分の山札を上から{n}枚オモテにして、その中にある「未来」のカードの枚数×{n}ダメージ。オモテにした「未来」のカードはトラッシュし、残りのカードは山札にもどして切る。（値 5、70）
    Entry {
        key: "自分の山札を上から5枚オモテにして、\
              その中にある「未来」のカードの枚数×70ダメージ。\
              オモテにした「未来」のカードはトラッシュし、\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::WithTag(CardTag::Future)),
                70,
            ))
            .and(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::WithTag(CardTag::Future),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 全体 自分の山札を上から{n}枚オモテにする。その中にあるエネルギーの枚数×{n}ダメージ。オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。（値 5、80）
    Entry {
        key: "自分の山札を上から5枚オモテにする。\
              その中にあるエネルギーの枚数×80ダメージ。\
              オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                80,
            ))
            .and(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 全体 自分の山札を上から{n}枚トラッシュし、その中にあるにげるためのエネルギーが{n}個のポケモンの枚数×{n}ダメージ。（値 5、4、80）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、\
              その中にあるにげるためのエネルギーが4個のポケモンの枚数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(5),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::RetreatCostIs(RetreatCost(4))),
                80,
            )))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 5、100、エネルギー）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、\
              その中にあるエネルギーの枚数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(5),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                100,
            )))
        },
    },
    // 全体 自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーの枚数×{n}ダメージを、相手のベンチポケモン{n}匹にそれぞれ与える。［ベンチは弱点・抵抗力を計算しない。］（値 5、50、2）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、\
              その中にあるエネルギーの枚数×50ダメージを、\
              相手のベンチポケモン2匹にそれぞれ与える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(1),
                },
            ]))
            .and(also_damage_by(
                Target::Chosen(Var(1)),
                mul(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    n(50),
                ),
            )))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 5、80、エネルギー）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、\
              その中にあるエネルギーの枚数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(5),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                80,
            )))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 5、80、エネルギー）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、\
              その中のエネルギーの枚数×80ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(5),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(
                    Var(0),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                ),
                80,
            )))
        },
    },
    // 全体 自分の山札を上から{n}枚までトラッシュする。その後、トラッシュした枚数×{n}ダメージ。（値 6、30）
    Entry {
        key: "自分の山札を上から6枚までトラッシュする。\
              その後、トラッシュした枚数×30ダメージ。",
        build: |_| {
            Ok(
                before_damage(Effect::discard_deck_top_up_to(PlayerSpec::You, 6, Var(0)))
                    .and(times_damage(Expr::Count(Var(0)), 30)),
            )
        },
    },
    // 全体 自分の山札を上から{n}枚オモテにして、その中にあるエネルギーの枚数×{n}ダメージを、相手のポケモン1匹に与える。オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。［ベンチは弱点・抵抗力を計算しない。］（値 6、60）
    Entry {
        key: "自分の山札を上から6枚オモテにして、\
              その中にあるエネルギーの枚数×60ダメージを、\
              相手のポケモン1匹に与える。\
              オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
            ]))
            .and(also_damage_by(
                Target::Chosen(Var(1)),
                mul(
                    Expr::CountOf(
                        Var(0),
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                    ),
                    n(60),
                ),
            ))
            .and(unprinted())
            .and(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 全体 自分の山札を上から{n}枚オモテにする。その中にある{type}ポケモンの数×{n}ダメージ。オモテにした{type}ポケモンは山札にもどして切る。残りのカードはトラッシュする。（値 6、超、60、超）
    Entry {
        key: "自分の山札を上から6枚オモテにする。\
              その中にある超ポケモンの数×60ダメージ。\
              オモテにした超ポケモンは山札にもどして切る。\
              残りのカードはトラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::PokemonOfType(EnergyType::Psychic)),
                60,
            ))
            .and(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::PokemonOfType(
                            EnergyType::Psychic,
                        ))),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 6、100、「基本水エネルギー」）
    Entry {
        key: "自分の山札を上から6枚トラッシュし、\
              その中にある「基本水エネルギー」の枚数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(6),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::BasicEnergyOf(EnergyType::Water)),
                100,
            )))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 6、60、「基本水エネルギー」）
    Entry {
        key: "自分の山札を上から6枚トラッシュし、\
              その中にある「基本水エネルギー」の枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(6),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::BasicEnergyOf(EnergyType::Water)),
                60,
            )))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 6、60、闘エネルギー）
    Entry {
        key: "自分の山札を上から6枚トラッシュし、\
              その中にある闘エネルギーの枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(6),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::EnergyOf(EnergyType::Fighting)),
                60,
            )))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。（値 7、70、「カスミのポケモン」）
    Entry {
        key: "自分の山札を上から7枚トラッシュし、\
              その中にある「カスミのポケモン」の枚数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(7),
                store: Var(0),
            })
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::PokemonWithTag(owned_by("カスミ")?)),
                70,
            )))
        },
    },
    // 全体 自分の山札を下から{n}枚オモテにして、その中にある、ワザ「バグパニック」を持つポケモンの枚数×{n}ダメージ。オモテにしたポケモンは山札にもどして切る。残りのカードはトラッシュする。（値 7、50）
    Entry {
        key: "自分の山札を下から7枚オモテにして、その中にある、\
              ワザ「バグパニック」を持つポケモンの枚数×50ダメージ。\
              オモテにしたポケモンは山札にもどして切る。残りのカードはトラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::LookAtDeckBottom {
                    player: PlayerSpec::You,
                    count: n(7),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(
                Expr::CountOf(Var(0), CardFilter::WithSkill(attack_named("バグパニック")?)),
                50,
            ))
            .and(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::Pokemon)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 60、自分の手札から、名前に「ロケット団」とつくサポート）
    Entry {
        key: "自分の手札から、\
              名前に「ロケット団」とつくサポートを好きなだけトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::AllOf(vec![
                    CardFilter::Trainer(TrainerKind::Supporter),
                    CardFilter::NameContains(name_part("ロケット団")?),
                ]),
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 全体 自分の手札から「{card_name}」「{card_name}」「{card_name}」を好きなだけ相手に見せて、その枚数×{n}ダメージ。（値 60）
    Entry {
        key: "自分の手札から「{card_name}」「{card_name}」「{c\
              ard_name}」を好きなだけ相手に見せて、その枚数×60ダメージ。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::AnyOf(vec![
                        CardFilter::SameName(p.card(0)?),
                        CardFilter::SameName(p.card(1)?),
                        CardFilter::SameName(p.card(2)?),
                    ]),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 全体 自分の手札から「{card_name}」を好きなだけ相手に見せて、その枚数×{n}ダメージ追加。その後、見せた「{card_name}」を山札にもどして切る。（値 100）
    Entry {
        key: "自分の手札から「{card_name}」を好きなだけ相手に見せて、\
              その枚数×100ダメージ追加。\
              その後、見せた「{card_name}」を山札にもどして切る。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(100))))
            .and(effects(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 句 自分の手札から「{card_name}」を好きなだけ相手に見せて、その枚数×{n}ダメージ。（値 60）
    Entry {
        key: "自分の手札から「{card_name}」を好きなだけ相手に見せて、\
              その枚数×60ダメージ。",
        build: |p| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SameName(p.card(0)?),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 全体 自分の手札から「れんげき」のカードを好きなだけ相手に見せて、その枚数×{n}ダメージ。その後、見せた「れんげき」のカードを山札にもどして切る。（値 40）
    Entry {
        key: "自分の手札から「れんげき」のカードを好きなだけ相手に見せて、\
              その枚数×40ダメージ。\
              その後、見せた「れんげき」のカードを山札にもどして切る。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::WithTag(CardTag::RapidStrike),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(Expr::Count(Var(0)), 40))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ))))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 50、自分の手札から「ポケモンのどうぐ」）
    Entry {
        key: "自分の手札から「ポケモンのどうぐ」を好きなだけトラッシュし、\
              その枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 50)))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 40、自分の手札から「ポケモンのどうぐ」）
    Entry {
        key: "自分の手札から「ポケモンのどうぐ」を好きなだけトラッシュし、\
              トラッシュしたカードの枚数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 40)))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 2、140、自分の手札から「基本水エネルギー」）
    Entry {
        key: "自分の手札から「基本水エネルギー」を2枚までトラッシュし、\
              その枚数×140ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::BasicEnergyOf(EnergyType::Water),
                Selection::UpTo(n(2)),
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 140)))
        },
    },
    // 全体 自分の手札から「基本{type}エネルギー」を{n}枚選び、トラッシュする。{n}枚トラッシュできないなら、このワザは失敗。（値 炎、4、4）
    Entry {
        key: "自分の手札から「基本炎エネルギー」を4枚選び、トラッシュする。\
              4枚トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        },
                        Cmp::Lt,
                        n(4),
                    ),
                    Effect::FailAttack,
                ),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    selection: Selection::Exactly(n(4)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Lt, n(4)),
                    Effect::FailAttack,
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 自分の手札から「基本{type}エネルギー」を{n}枚トラッシュする。トラッシュできないなら、このワザは失敗。（値 草、1）
    Entry {
        key: "自分の手札から「基本草エネルギー」を1枚トラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        },
                        Cmp::Lt,
                        n(1),
                    ),
                    Effect::FailAttack,
                ),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Lt, n(1)),
                    Effect::FailAttack,
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 自分の手札から「基本{type}エネルギー」を{n}枚トラッシュする。{n}枚トラッシュできないなら、このワザは失敗。（値 草、2、2）
    Entry {
        key: "自分の手札から「基本草エネルギー」を2枚トラッシュする。\
              2枚トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        },
                        Cmp::Lt,
                        n(2),
                    ),
                    Effect::FailAttack,
                ),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Lt, n(2)),
                    Effect::FailAttack,
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 自分の手札から「基本{type}エネルギー」を{n}枚トラッシュし、相手のバトルポケモンをきぜつさせる。{n}枚トラッシュできないなら、このワザは失敗。（値 草、6、6）
    Entry {
        key: "自分の手札から「基本草エネルギー」を6枚トラッシュし、\
              相手のバトルポケモンをきぜつさせる。\
              6枚トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        },
                        Cmp::Lt,
                        n(6),
                    ),
                    Effect::FailAttack,
                ),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                    selection: Selection::Exactly(n(6)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Lt, n(6)),
                    Effect::FailAttack,
                ),
                Effect::seq([
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                    Effect::KnockOut {
                        target: Target::Active(PlayerSpec::Opponent),
                    },
                ]),
            ])))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 2、40、自分の手札から「基本鋼エネルギー」）
    Entry {
        key: "自分の手札から「基本鋼エネルギー」を2枚までトラッシュし、\
              その枚数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::BasicEnergyOf(EnergyType::Metal),
                Selection::UpTo(n(2)),
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 40)))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 2、60、自分の手札からエネルギー）
    Entry {
        key: "自分の手札からエネルギーを2枚までトラッシュし、その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(2)),
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 全体 自分の手札からエネルギーを{n}枚までトラッシュし、その枚数×{n}ダメージを、相手のポケモン1匹に与える。［ベンチは弱点・抵抗力を計算しない。］（値 3、60）
    Entry {
        key: "自分の手札からエネルギーを3枚までトラッシュし、\
              その枚数×60ダメージを、相手のポケモン1匹に与える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::UpTo(n(3)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
            ]))
            .and(also_damage_by(
                Target::Chosen(Var(1)),
                mul(Expr::Count(Var(0)), n(60)),
            ))
            .and(unprinted()))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 30、自分の手札からポケモン）
    Entry {
        key: "自分の手札からポケモンを好きなだけトラッシュし、\
              トラッシュしたポケモンの枚数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Pokemon,
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 30)))
        },
    },
    // 全体 自分の手札からポケモンを好きなだけ相手に見せて、見せたポケモンのタイプの数×{n}ダメージ。（値 30）
    Entry {
        key: "自分の手札からポケモンを好きなだけ相手に見せて、\
              見せたポケモンのタイプの数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(times_damage(Expr::TypesOf(Var(0)), 30)))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ追加。（値 40、自分の手札から、名前に「ボール」とつくグッズ）
    Entry {
        key: "自分の手札から名前に「ボール」とつくグッズを好きなだけトラッシュし、\
              その枚数×40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::AllOf(vec![
                    CardFilter::Trainer(TrainerKind::Item),
                    CardFilter::NameContains(name_part("ボール")?),
                ]),
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(0)), n(40)))))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 2、60、自分の手札から基本エネルギー）
    Entry {
        key: "自分の手札から基本エネルギーを2枚までトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 50、自分の手札から基本エネルギー）
    Entry {
        key: "自分の手札から基本エネルギーを好きなだけトラッシュし、\
              その枚数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::BasicEnergy,
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 50)))
        },
    },
    // 全体 自分の手札から基本エネルギーを好きなだけトラッシュし、トラッシュした基本エネルギーのタイプの数×{n}ダメージ。（値 40）
    Entry {
        key: "自分の手札から基本エネルギーを好きなだけトラッシュし、\
              トラッシュした基本エネルギーのタイプの数×40ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::BasicEnergy,
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::TypesOf(Var(0)), 40)))
        },
    },
    // 全体 自分の手札から基本エネルギーを好きなだけ相手に見せて、見せた基本エネルギーのタイプの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "自分の手札から基本エネルギーを好きなだけ相手に見せて、\
              見せた基本エネルギーのタイプの数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ]))
            .and(bonus_damage(mul(Expr::TypesOf(Var(0)), n(30)))))
        },
    },
    // 句 {held}を{n}枚までトラッシュし、その枚数×{n}ダメージ。（値 2、60、自分の手札から水エネルギー）
    Entry {
        key: "自分の手札から水エネルギーを2枚までトラッシュし、\
              その枚数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::EnergyOf(EnergyType::Water),
                Selection::UpTo(n(2)),
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 60)))
        },
    },
    // 全体 自分の手札から「基本{type}エネルギー」を{n}枚トラッシュする。{n}枚トラッシュできないなら、このワザは失敗。（値 水、2、2）
    Entry {
        key: "自分の手札から水エネルギーを2枚トラッシュする。\
              2枚トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                        },
                        Cmp::Lt,
                        n(2),
                    ),
                    Effect::FailAttack,
                ),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Lt, n(2)),
                    Effect::FailAttack,
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {held}を好きなだけトラッシュし、その枚数×{n}ダメージ。（値 30、自分の手札から闘エネルギー）
    Entry {
        key: "自分の手札から闘エネルギーを好きなだけトラッシュし、\
              トラッシュしたエネルギーの枚数×30ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::take_cards(
                CardZone::Hand,
                CardFilter::EnergyOf(EnergyType::Fighting),
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            ))
            .and(times_damage(Expr::Count(Var(0)), 30)))
        },
    },
    // 規則 〜なら、：自分の手札が1枚もない ＋ 規則 {n}ダメージ追加し、（値 120） ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    Entry {
        key: "自分の手札が1枚もないなら、120ダメージ追加し、\
              相手のバトルポケモンをどくとマヒにする。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(120),
            ))
            .and(effects(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(1),
                ))),
                Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
                    ),
                ]),
            ))))
        },
    },
    // 規則 〜なら、：自分の手札が1枚もない ＋ 句 {n}ダメージ追加。（値 130）
    Entry {
        key: "自分の手札が1枚もないなら、130ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(130),
            )))
        },
    },
    // 規則 〜なら、：自分の手札が1枚もない ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "自分の手札が1枚もないなら、150ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(150),
            )))
        },
    },
    // 規則 〜なら、：自分の手札が1枚もない ＋ 句 {n}ダメージ追加。（値 160）
    Entry {
        key: "自分の手札が1枚もないなら、160ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(160),
            )))
        },
    },
    // 規則 〜なら、：自分の手札が1枚もない ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分の手札が1枚もないなら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        sub(
                            add(
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 規則 〜なら、：自分の手札が{n}枚でない（値 3） ＋ 句 このワザは失敗。
    Entry {
        key: "自分の手札が3枚でないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ne,
                    n(3),
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：自分の手札が{n}枚でない（値 7） ＋ 句 このワザは失敗。
    Entry {
        key: "自分の手札が7枚でないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ne,
                    n(7),
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数でない ＋ 句 このワザは失敗。
    Entry {
        key: "自分の手札と相手の手札が同じ枚数でないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ne,
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                ),
                Effect::FailAttack,
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、100ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(100),
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、120ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(120),
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、140ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(140),
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(30),
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、60ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(60),
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、70ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(70),
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(80),
            )))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、90ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                sub(
                    n(1),
                    min(
                        add(
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                            min(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                                n(1),
                            ),
                        ),
                        n(1),
                    ),
                ),
                n(90),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、自分の手札の枚数）
    Entry {
        key: "自分の手札の枚数×10ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                10,
            ))
        },
    },
    // 句 {count}×{n}ダメージ追加。（値 10、自分の手札の枚数）
    Entry {
        key: "自分の手札の枚数×10ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                n(10),
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の手札の枚数）
    Entry {
        key: "自分の手札の枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                20,
            ))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の手札の枚数）
    Entry {
        key: "自分の手札の枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                30,
            ))
        },
    },
    // 全体 自分の手札の枚数が、相手の手札の枚数より多いなら、{n}ダメージ追加。（値 30）
    Entry {
        key: "自分の手札の枚数が、相手の手札の枚数より多いなら、30ダメージを追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                    ),
                    n(1),
                ),
                n(30),
            )))
        },
    },
    // 全体 自分の手札の枚数が、相手の手札の枚数より多いなら、{n}ダメージ追加。（値 80）
    Entry {
        key: "自分の手札の枚数が、相手の手札の枚数より多いなら、80ダメージ追加。",
        build: |_| {
            Ok(bonus_damage(mul(
                min(
                    sub(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                    ),
                    n(1),
                ),
                n(80),
            )))
        },
    },
    // 全体 自分の手札を{n}枚トラッシュする。トラッシュできないなら、このワザは失敗。（値 1）
    Entry {
        key: "自分の手札を1枚トラッシュする。トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Lt,
                        n(1),
                    ),
                    Effect::FailAttack,
                ),
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                ),
            ])))
        },
    },
    // 全体 自分の手札を{n}枚トラッシュする。トラッシュできないなら、このワザは失敗。（値 1）
    Entry {
        key: "自分の手札を1枚選び、トラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::when(
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Lt,
                        n(1),
                    ),
                    Effect::FailAttack,
                ),
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                ),
            ])))
        },
    },
    // 全体 自分の手札をすべてトラッシュし、トラッシュした枚数が{n}枚以上なら、{n}ダメージ追加。（値 5、150）
    Entry {
        key: "自分の手札をすべてトラッシュし、トラッシュした枚数が5枚以上なら、\
              150ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(5)), n(1)),
                n(150),
            ))))
        },
    },
    // 句 自分の手札を好きなだけトラッシュし、その枚数×{n}ダメージぶん、このポケモンのHPを回復する。（値 10）
    Entry {
        key: "自分の手札を好きなだけトラッシュし、\
              トラッシュした枚数×10ダメージぶん、このポケモンのHPを回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::Count(Var(0)), n(10)),
                },
            ])))
        },
    },
    // 全体 自分の控えポケモンを{n}匹選ぶ。その後、自分についている「{type}」エネルギーの数ぶんのダメージカウンターを、選んだポケモンからとりのぞく。（自分に控えがいないとき、このワザは失敗する。）（値 1、水）
    Entry {
        key: "自分の控えポケモンを1匹選ぶ。\
              その後、自分についている「水」エネルギーの数ぶんのダメージカウンターを、\
              選んだポケモンからとりのぞく。\
              （自分に控えがいないとき、このワザは失敗する。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::Not(Box::new(Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::Any,
                    ))),
                    Effect::FailAttack,
                ),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::EnergiesOf(Target::This, EnergyType::Water), n(10)),
                },
            ])))
        },
    },
    // 全体 草炎水雷超闘悪鋼ドラゴンの中からタイプを1つ選ぶ。このワザを受けたポケモンの弱点は、選んだタイプになる。この効果は、このワザを受けたポケモンがバトル場をはなれるまで続く。［弱点は「×2」でダメージ計算をする。］
    Entry {
        key: "草炎水雷超闘悪鋼ドラゴンの中からタイプを1つ選ぶ。\
              このワザを受けたポケモンの弱点は、選んだタイプになる。\
              この効果は、このワザを受けたポケモンがバトル場をはなれるまで続く。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Grass),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Fire),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Water),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Lightning),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Psychic),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Fighting),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Darkness),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Metal),
                        Duration::WhileInPlay,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Dragon),
                        Duration::WhileInPlay,
                    ),
                ],
            }))
        },
    },
    // 全体 草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、このワザを受けたポケモンの弱点は選ばれたタイプになる。［弱点は「×2」でダメージ計算をする。］
    Entry {
        key: "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。\
              次の自分の番の終わりまで、\
              このワザを受けたポケモンの弱点は選ばれたタイプになる。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Grass),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Fire),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Water),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Lightning),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Psychic),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Fighting),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Darkness),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Metal),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Fairy),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::WeaknessType(EnergyType::Dragon),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                ],
            }))
        },
    },
];
