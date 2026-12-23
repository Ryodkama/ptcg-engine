//! 自動で組み立てたワザの登録：ダメージの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    CardZone, Cmp, Cond, ContinuousEffect, DamageCondition, Duration, Effect, EnergyType, Expr,
    Flips, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, Selection, SpecialCondition,
    Target, Var,
};

use super::{add, continuous, min, mul, n, sub};
use crate::registry::{
    AttackText, Entry, also_damage, before_damage, bonus_damage, effects, ignoring_effects,
    times_damage, without_weakness,
};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 句 {count}×{n}ダメージ。（値 30、おたがいのバトルポケモンについているエネルギーの数）
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(add(
                Expr::Energies(Target::Active(PlayerSpec::You)),
                Expr::Energies(Target::Active(PlayerSpec::Opponent)),
            )))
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
    // 句 {count}×{n}ダメージ。（値 30、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×30ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::This))),
    },
    // 句 {count}×{n}ダメージ。（値 40、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×40ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::This))),
    },
    // 句 {count}×{n}ダメージ。（値 50、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×50ダメージ。",
        build: |_| Ok(times_damage(Expr::Energies(Target::This))),
    },
    // 句 {count}×{n}ダメージ追加。（値 50、このポケモンについているエネルギーの数）
    Entry {
        key: "このポケモンについているエネルギーの数×50ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::Energies(Target::This), n(50)))),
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
                times_damage(Expr::EnergiesOf(Target::This, EnergyType::Water))
                    .and(effects(Effect::switch_own_active(Var(0)))),
            )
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
    // 句 {count}×{n}ダメージ。（値 超、30、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::EnergiesOf(
                Target::This,
                EnergyType::Psychic,
            )))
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
            Ok(times_damage(Expr::EnergiesOf(
                Target::This,
                EnergyType::Lightning,
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 10、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×10ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This))),
    },
    // 句 {count}×{n}ダメージ追加。（値 10、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×10ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(10)))),
    },
    // 句 {count}×{n}ダメージ。（値 20、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×20ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This))),
    },
    // 句 {count}×{n}ダメージ。（値 30、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×30ダメージ。",
        build: |_| Ok(times_damage(Expr::DamageCounters(Target::This))),
    },
    // 句 {count}×{n}ダメージ追加。（値 30、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×30ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(30)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 40、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×40ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(40)))),
    },
    // 句 {count}×{n}ダメージ追加。（値 70、このポケモンにのっているダメカンの数）
    Entry {
        key: "このポケモンにのっているダメカンの数×70ダメージ追加。",
        build: |_| Ok(bonus_damage(mul(Expr::DamageCounters(Target::This), n(70)))),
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
    // 句 このワザのダメージは、弱点・抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このワザのダメージは、弱点・抵抗力と、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| Ok(without_weakness().and(ignoring_effects())),
    },
    // 句 このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| Ok(ignoring_effects()),
    },
    // 句 このワザのダメージは弱点・抵抗力を計算しない。
    Entry {
        key: "このワザのダメージは弱点・抵抗力を計算しない。",
        build: |_| Ok(without_weakness()),
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 100）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×100ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 100）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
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
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 20）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×20ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 20）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×20ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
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
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 30）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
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
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 50）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×50ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ追加。（値 50）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 60）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×60ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 70）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×70ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 句 ウラが出るまでコインを投げ、オモテの数×{n}ダメージ。（値 90）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×90ダメージ。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::UntilTails,
                store: Var(0),
            })
            .and(times_damage(Expr::Heads(Var(0)))))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このワザは失敗。
    Entry {
        key: "コインを1回投げウラなら、このワザは失敗。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 {n}ダメージ追加。（値 140）
    // 規則 （同じコインの）ウラなら、 ＋ 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "コインを1回投げオモテなら、140ダメージ追加。\
              ウラなら、次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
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
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、30）
    Entry {
        key: "コインを2回投げ、オモテの数×30ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(30)))))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}ダメージ追加。（値 2、50）
    Entry {
        key: "コインを2回投げ、オモテの数×50ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::FlipCoins {
                flips: Flips::Times(n(2)),
                store: Var(0),
            })
            .and(bonus_damage(mul(Expr::Heads(Var(0)), n(50)))))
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
            Ok(times_damage(Expr::Energies(Target::Active(
                PlayerSpec::Opponent,
            ))))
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
            Ok(times_damage(Expr::DamageCounters(Target::Active(
                PlayerSpec::Opponent,
            ))))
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
    // 句 {count}×{n}ダメージ。（値 70、相手のバトルポケモンにのっているダメカンの数）
    Entry {
        key: "相手のバトルポケモンにのっているダメカンの数×70ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::DamageCounters(Target::Active(
                PlayerSpec::Opponent,
            ))))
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
            Ok(times_damage(Expr::PokemonCount(Target::Bench(
                PlayerSpec::Opponent,
            ))))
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
    // 句 {count}×{n}ダメージ。（値 70、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×70ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::PokemonCount(Target::Bench(
                PlayerSpec::Opponent,
            ))))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 50、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員に、それぞれ50ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 50)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 10)),
    },
    // 句 {who}にも、それぞれ{n}ダメージ。（値 30、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のベンチポケモン全員にも、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::Opponent), 30)),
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
            .and(also_damage(Target::Chosen(Var(0)), 50)))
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
            .and(also_damage(Target::Chosen(Var(0)), 60)))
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
            .and(also_damage(Target::Chosen(Var(0)), 30)))
        },
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 10、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 10)),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 20、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ20ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 20)),
    },
    // 句 {who}に、それぞれ{n}ダメージ。（値 30、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "相手のポケモン全員に、それぞれ30ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Field(PlayerSpec::Opponent), 30)),
    },
    // 句 {count}×{n}ダメージ。（値 20、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::Energies(Target::Field(
                PlayerSpec::Opponent,
            ))))
        },
    },
    // 句 {count}×{n}ダメージ。（値 40、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×40ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::Energies(Target::Field(
                PlayerSpec::Opponent,
            ))))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×50ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::Energies(Target::Field(
                PlayerSpec::Opponent,
            ))))
        },
    },
    // 句 {count}×{n}ダメージ。（値 60、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数×60ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::Energies(Target::Field(
                PlayerSpec::Opponent,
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
    // 句 {count}×{n}ダメージ。（値 20、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::CardsIn {
                player: PlayerSpec::Opponent,
                zone: CardZone::Hand,
            }))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::CardsIn {
                player: PlayerSpec::Opponent,
                zone: CardZone::Hand,
            }))
        },
    },
    // 句 {count}×{n}ダメージ。（値 50、相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数×50ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::CardsIn {
                player: PlayerSpec::Opponent,
                zone: CardZone::Hand,
            }))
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
    // 句 {count}×{n}ダメージ。（値 20、自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::PokemonCount(Target::Bench(
                PlayerSpec::You,
            ))))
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
    // 句 {who}にも、それぞれ{n}ダメージ。（値 10、自分のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "自分のベンチポケモン全員にも、それぞれ10ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| Ok(also_damage(Target::Bench(PlayerSpec::You), 10)),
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
            Ok(times_damage(Expr::EnergiesOf(
                Target::Field(PlayerSpec::You),
                EnergyType::Psychic,
            )))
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
            Ok(times_damage(Expr::EnergiesOf(
                Target::Field(PlayerSpec::You),
                EnergyType::Psychic,
            )))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の場のポケモンの数）
    Entry {
        key: "自分の場のポケモンの数×20ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::PokemonCount(Target::Field(
                PlayerSpec::You,
            ))))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の場のポケモンの数）
    Entry {
        key: "自分の場のポケモンの数×30ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::PokemonCount(Target::Field(
                PlayerSpec::You,
            ))))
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
            Ok(times_damage(Expr::CardsIn {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            }))
        },
    },
    // 句 {count}×{n}ダメージ。（値 20、自分の手札の枚数）
    Entry {
        key: "自分の手札の枚数×20ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::CardsIn {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            }))
        },
    },
    // 句 {count}×{n}ダメージ。（値 30、自分の手札の枚数）
    Entry {
        key: "自分の手札の枚数×30ダメージ。",
        build: |_| {
            Ok(times_damage(Expr::CardsIn {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            }))
        },
    },
];
