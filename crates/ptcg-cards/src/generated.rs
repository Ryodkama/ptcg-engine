//! 効果文から自動で組み立てた効果の登録（docs/design-cards.md 10 章）。
//!
//! `generated/` のファイルは `tools/assemble` の `generate` が書くので、手で直さない。誤りは
//! `tools/assemble` の型で直して生成し直す。ここには、生成したコードが使う短い書き方と、対戦の
//! テストだけを手で書く。

mod abilities;
#[cfg(test)]
mod ability_tests;
#[cfg(test)]
mod ancient_trait_tests;
#[cfg(test)]
mod attached_card_tests;
#[cfg(test)]
mod attack_tests;
#[cfg(test)]
mod black_white_mechanism_tests;
#[cfg(test)]
mod black_white_rest_tests;
#[cfg(test)]
mod black_white_tests;
#[cfg(test)]
mod bodyguard_tests;
#[cfg(test)]
mod borrowing_tests;
#[cfg(test)]
mod break_tests;
#[cfg(test)]
mod bw_xy_rest_tests;
mod cards;
#[cfg(test)]
mod covering_tests;
mod damage;
#[cfg(test)]
mod deck_tests;
mod energy;
mod field;
#[cfg(test)]
mod fossil_line_tests;
#[cfg(test)]
mod fossil_tests;
#[cfg(test)]
mod group_tests;
#[cfg(test)]
mod hand_control_tests;
#[cfg(test)]
mod mechanism_tests;
#[cfg(test)]
mod mega_tests;
#[cfg(test)]
mod more_tests;
mod next_turn;
#[cfg(test)]
mod phrase_tests;
#[cfg(test)]
mod plasma_tests;
#[cfg(test)]
mod pool_tests;
#[cfg(test)]
mod restored_tests;
#[cfg(test)]
mod shown_tests;
mod special_energy;
#[cfg(test)]
mod special_energy_tests;
mod status;
#[cfg(test)]
mod sun_moon_borrowed_tests;
#[cfg(test)]
mod sun_moon_coin_tests;
#[cfg(test)]
mod sun_moon_last_tests;
#[cfg(test)]
mod sun_moon_mechanism_tests;
#[cfg(test)]
mod sun_moon_outside_tests;
#[cfg(test)]
mod sun_moon_passive_tests;
#[cfg(test)]
mod sun_moon_single_tests;
#[cfg(test)]
mod trainer_tests;
mod trainers;
#[cfg(test)]
mod union_tests;
#[cfg(test)]
mod usage_tests;
mod wholes;
#[cfg(test)]
mod xy_mechanism_tests;
#[cfg(test)]
mod xy_tests;
#[cfg(test)]
mod xy_trainer_tests;

use ptcg_engine::{
    Ability, CardTag, ContinuousEffect, Duration, Effect, Expr, NamePartId, PlayerSpec, Skill,
    SkillNameId, SpecialEnergyDef, Target,
};

use crate::name_part::name_part_id;
use crate::owner::owner_id;
use crate::skill_name::skill_name_id;

use crate::registry::{
    AttackText, Entry, ParamError, Params, Registrations, TextKind, TrainerText,
};

/// 自動で組み立てた登録の一覧。ファイルごと。
///
/// 中身を非公開にし、ほかの場所で書いた登録から作れないようにする。効果文の定義を `tools/assemble`
/// だけにするため。
#[derive(Debug)]
pub(crate) struct GeneratedEntries<T: 'static>(&'static [&'static [Entry<T>]]);

impl<T> GeneratedEntries<T> {
    /// 登録なし。
    pub(crate) const NONE: Self = Self(&[]);

    /// 仕組みのテストのための一覧。
    #[cfg(test)]
    pub(crate) const fn of_test(files: &'static [&'static [Entry<T>]]) -> Self {
        Self(files)
    }

    /// すべての登録。
    pub(crate) fn entries(&self) -> impl Iterator<Item = &'static Entry<T>> + use<T> {
        self.0.iter().copied().flatten()
    }
}

/// このクレートの登録のすべて。
pub(crate) const REGISTRATIONS: Registrations = Registrations {
    attacks: GeneratedEntries(&[
        cards::ATTACKS,
        damage::ATTACKS,
        energy::ATTACKS,
        field::ATTACKS,
        next_turn::ATTACKS,
        status::ATTACKS,
    ]),
    abilities: GeneratedEntries(&[abilities::ABILITIES]),
    trainers: GeneratedEntries(&[trainers::TRAINERS]),
    energies: GeneratedEntries(&[special_energy::ENERGIES]),
};

/// 自動で組み立てた登録 1 つ。今の句の型で組み立てた結果と同じかを、`tools/assemble` のテストが
/// 確かめるのに使う。
#[derive(Debug)]
pub struct Generated<T: 'static>(&'static Entry<T>);

impl<T> Generated<T> {
    /// 登録の鍵。効果文か、`{card_name}` を含む型。
    #[must_use]
    pub fn key(&self) -> &'static str {
        self.0.key
    }

    /// 型の値から部品を作る。
    ///
    /// # Errors
    ///
    /// 型の値を引けないとき。
    pub fn build(&self, params: &Params) -> Result<T, ParamError> {
        (self.0.build)(params)
    }
}

/// 自動で組み立てたワザの登録のすべて。
pub fn generated_attacks() -> impl Iterator<Item = Generated<AttackText>> {
    REGISTRATIONS.attacks.entries().map(Generated)
}

/// 自動で組み立てた特性の登録のすべて。
pub fn generated_abilities() -> impl Iterator<Item = Generated<Ability>> {
    REGISTRATIONS.abilities.entries().map(Generated)
}

/// 自動で組み立てたトレーナーズの登録のすべて。
pub fn generated_trainers() -> impl Iterator<Item = Generated<TrainerText>> {
    REGISTRATIONS.trainers.entries().map(Generated)
}

/// 自動で組み立てた特殊エネルギーの登録のすべて。
pub fn generated_energies() -> impl Iterator<Item = Generated<SpecialEnergyDef>> {
    REGISTRATIONS.energies.entries().map(Generated)
}

/// 効果文の全体の型と、その型で組み立てた登録の鍵の一覧。型ごとに対戦のテストがあるかをこのクレートの
/// テストが、一覧が今の型と同じかを `tools/assemble` のテストが確かめる。
#[must_use]
pub fn generated_wholes() -> &'static [(TextKind, &'static str, &'static [&'static str])] {
    wholes::WHOLES
}

const fn n(value: u16) -> Expr {
    Expr::Const(value)
}

fn add(a: Expr, b: Expr) -> Expr {
    Expr::Add(Box::new(a), Box::new(b))
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::Sub(Box::new(a), Box::new(b))
}

fn mul(a: Expr, b: Expr) -> Expr {
    Expr::Mul(Box::new(a), Box::new(b))
}

fn min(a: Expr, b: Expr) -> Expr {
    Expr::Min(Box::new(a), Box::new(b))
}

/// 「●●のポケモン」のタグ。
fn owned_by(owner: &'static str) -> Result<CardTag, ParamError> {
    owner_id(owner)
        .map(CardTag::OwnedBy)
        .ok_or(ParamError::UnknownGroup(owner))
}

/// 「名前に「●●」とつく」の言葉。
fn name_part(part: &'static str) -> Result<NamePartId, ParamError> {
    name_part_id(part).ok_or(ParamError::UnknownGroup(part))
}

/// 名前で指すワザ。
fn attack_named(name: &str) -> Result<Skill, ParamError> {
    attack_name(name).map(Skill::Attack)
}

/// ワザの名前。
fn attack_name(name: &str) -> Result<SkillNameId, ParamError> {
    skill_name_id(name).ok_or_else(|| ParamError::UnknownName(name.to_owned()))
}

/// 名前で指す特性。
fn ability_named(name: &str) -> Result<Skill, ParamError> {
    skill_name_id(name)
        .map(Skill::Ability)
        .ok_or_else(|| ParamError::UnknownName(name.to_owned()))
}

/// 「のぞむなら、」
fn optional(effect: Effect) -> Effect {
    Effect::Optional {
        chooser: PlayerSpec::You,
        effect: Box::new(effect),
    }
}

/// 期間つきの継続効果をポケモンにかける。
fn continuous(target: Target, effect: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuous {
        target,
        effect,
        duration,
    }
}

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, CoinFace::Heads, CoinFace::Tails, DamageCounters, DamageMark, DecisionKind,
        EnergyType, SpecialCondition, TrainerKind, Weakness, WeaknessModifier, Zone,
    };

    use super::{generated_abilities, generated_attacks, generated_trainers};
    use crate::data::CardData;
    use crate::registry::Registry;
    use crate::testing::{attack, basic, db, energy, trainer};

    const USER: CardId = CardId(1);
    /// 相手のバトルポケモン。HP 200。
    const TARGET: CardId = CardId(2);
    const FIRE: CardId = CardId(3);
    /// ベンチのポケモン。HP 200、弱点は炎 ×2。
    const BENCHED: CardId = CardId(4);
    const STADIUM: CardId = CardId(5);

    /// `text` のワザだけを持つ [`USER`] と、相手の [`TARGET`] の場面を、`arrange` で変えたもの。
    fn game(
        damage: Option<(u16, Option<DamageMark>)>,
        text: &str,
        arrange: impl FnOnce(Side, Side) -> (Side, Side),
    ) -> Scenario {
        let mut user = basic(USER.0, "つかうポケモン", 200);
        user.attacks.push(attack(damage, text));
        let mut benched = basic(BENCHED.0, "ベンチのポケモン", 200);
        benched.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 200)),
            energy(FIRE.0),
            CardData::Pokemon(benched),
            trainer(STADIUM.0, TrainerKind::Stadium, ""),
        ]);
        let side = || Side::new().deck([FIRE; 5]);
        let (you, opponent) = arrange(side(), side());
        Scenario::new(cards).you(you).opponent(opponent)
    }

    fn assert_attack_done(game: &mut Game) {
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    }

    /// `tools/assemble` のテストは [`generated_attacks`] などだけを今の型と比べるので、対戦で使う登録が
    /// それと同じでなければならない。1 つの効果文が 2 か所で定義されていないことも確かめる（`Registry::new`）。
    #[test]
    fn the_registry_has_no_other_registrations() {
        fn sorted(keys: impl Iterator<Item = &'static str>) -> Vec<&'static str> {
            let mut keys: Vec<_> = keys.collect();
            keys.sort_unstable();
            keys
        }
        let registry = Registry::new(&super::REGISTRATIONS).unwrap();
        assert_eq!(
            sorted(registry.attacks.keys()),
            sorted(generated_attacks().map(|entry| entry.key()))
        );
        assert_eq!(
            sorted(registry.abilities.keys()),
            sorted(generated_abilities().map(|entry| entry.key()))
        );
        assert_eq!(
            sorted(registry.trainers.keys()),
            sorted(generated_trainers().map(|entry| entry.key()))
        );
    }

    /// 表記のダメージ、トラッシュ、ベンチへのダメージの順に行う。ベンチには弱点を計算しない。
    #[effect_test(
        "このポケモンについているエネルギーをすべてトラッシュし、相手のベンチポケモン1匹にも、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
    )]
    fn discarding_energy_then_damaging_the_bench() {
        let text = "このポケモンについているエネルギーをすべてトラッシュし、相手のベンチポケモン1匹にも、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
        for energies in [2, 0] {
            let mut game = game(Some((90, None)), text, |you, opponent| {
                (
                    you.active(pokemon(USER).energies(vec![FIRE; energies]))
                        .prizes([FIRE; 2]),
                    opponent.active(TARGET).bench(BENCHED).prizes([FIRE; 2]),
                )
            })
            .build();
            game.use_attack(0);
            let benched = game.bench(OPPONENT, 0).card();
            game.choose(benched);
            assert_attack_done(&mut game);
            assert!(game.active(YOU).energies().is_empty());
            assert_eq!(game.ids(YOU, Zone::Discard).len(), energies);
            assert_eq!(game.damage_counters(OPPONENT), DamageCounters(9));
            // トラッシュするエネルギーが無くても、ダメージは与える（上級ガイド p.37）。
            assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(9));
        }
    }

    /// 公式 Q&A：3 個に足りなくても、もどせるだけもどせばベンチにダメージを与える。1 個ももどせなければ
    /// 与えない（上級ガイド p.55）。
    #[effect_test(
        "のぞむなら、このポケモンについているエネルギーを3個選び、山札にもどして切る。その場合、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
    )]
    fn returning_fewer_energies_still_damages_the_bench() {
        let text = "のぞむなら、このポケモンについているエネルギーを3個選び、山札にもどして切る。その場合、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
        for (energies, benched) in [(3, 12), (2, 12), (0, 0)] {
            let mut game = game(Some((100, None)), text, |you, opponent| {
                (
                    you.active(pokemon(USER).energies(vec![FIRE; energies]))
                        .prizes([FIRE; 2]),
                    opponent.active(TARGET).bench(BENCHED).prizes([FIRE; 2]),
                )
            })
            .build();
            game.use_attack(0);
            game.yes();
            for card in game.active(YOU).energies().to_vec() {
                game.choose(card);
            }
            if benched > 0 {
                let target = game.bench(OPPONENT, 0).card();
                game.choose(target);
            }
            assert_attack_done(&mut game);
            assert!(game.active(YOU).energies().is_empty());
            assert_eq!(game.damage_counters(OPPONENT), DamageCounters(10));
            assert_eq!(
                game.bench(OPPONENT, 0).damage_counters(),
                DamageCounters(benched),
                "エネルギー {energies} 個"
            );
        }
    }

    /// 公式 Q&A：トラッシュする雷エネルギーが無くても、マヒにする。
    #[effect_test(
        "のぞむなら、このポケモンについている雷エネルギーを2個トラッシュし、相手のバトルポケモンをマヒにする。"
    )]
    fn paralyzes_without_energy_to_discard() {
        let text = "のぞむなら、このポケモンについている雷エネルギーを2個トラッシュし、相手のバトルポケモンをマヒにする。";
        let mut game = game(Some((50, None)), text, |you, opponent| {
            (
                you.active(pokemon(USER).energies([FIRE])).prizes([FIRE; 2]),
                opponent.active(TARGET).prizes([FIRE; 2]),
            )
        })
        .build();
        game.use_attack(0);
        game.yes();
        assert_attack_done(&mut game);
        assert_eq!(game.active(YOU).energies().len(), 1);
        assert!(
            game.active(OPPONENT)
                .conditions()
                .has(SpecialCondition::Paralyzed)
        );
    }

    /// 入れ替えたときだけ、新しいバトルポケモンに、弱点を計算したダメージを与える（上級ガイド p.61）。
    #[effect_test(
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに30ダメージ。"
    )]
    fn dragging_out_then_damaging_the_new_active() {
        let text = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに30ダメージ。";
        let mut switched = game(None, text, |you, opponent| {
            (
                you.active(USER).prizes([FIRE; 2]),
                opponent.active(TARGET).bench(BENCHED).prizes([FIRE; 2]),
            )
        })
        .build();
        switched.use_attack(0);
        let benched = switched.bench(OPPONENT, 0).card();
        switched.choose(benched);
        assert_attack_done(&mut switched);
        assert_eq!(switched.id_of(switched.active(OPPONENT).card()), BENCHED);
        assert_eq!(switched.damage_counters(OPPONENT), DamageCounters(6));
        assert_eq!(
            switched.bench(OPPONENT, 0).damage_counters(),
            DamageCounters(0)
        );

        let mut alone = game(None, text, |you, opponent| {
            (
                you.active(USER).prizes([FIRE; 2]),
                opponent.active(TARGET).prizes([FIRE; 2]),
            )
        })
        .build();
        alone.use_attack(0);
        assert_attack_done(&mut alone);
        assert_eq!(alone.damage_counters(OPPONENT), DamageCounters(0));
    }

    /// 相手のサイドが残り 4 枚なら、すでに 2 枚とっている。
    #[effect_test("相手がすでにとったサイドの枚数×60ダメージ。")]
    fn damage_for_each_prize_the_opponent_took() {
        let mut game = game(
            Some((60, Some(DamageMark::Times))),
            "相手がすでにとったサイドの枚数×60ダメージ。",
            |you, opponent| {
                (
                    you.active(USER).prizes([FIRE; 6]),
                    opponent.active(TARGET).prizes([FIRE; 4]),
                )
            },
        )
        .build();
        game.use_attack(0);
        assert_attack_done(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(12));
    }

    #[effect_test("コインを1回投げウラなら、このポケモンにも30ダメージ。")]
    fn tails_damages_this_pokemon_too() {
        for (coin, counters) in [(Heads, 0), (Tails, 3)] {
            let mut game = game(
                Some((50, None)),
                "コインを1回投げウラなら、このポケモンにも30ダメージ。",
                |you, opponent| {
                    (
                        you.active(USER).prizes([FIRE; 2]),
                        opponent.active(TARGET).prizes([FIRE; 2]),
                    )
                },
            )
            .coins([coin])
            .build();
            game.use_attack(0);
            assert_attack_done(&mut game);
            assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
            assert_eq!(game.damage_counters(YOU), DamageCounters(counters));
        }
    }

    #[effect_test("のぞむなら、場に出ているスタジアムをトラッシュする。")]
    fn the_stadium_is_discarded_only_when_wished() {
        for wished in [true, false] {
            let mut game = game(
                Some((50, None)),
                "のぞむなら、場に出ているスタジアムをトラッシュする。",
                |you, opponent| {
                    (
                        you.active(USER).prizes([FIRE; 2]),
                        opponent.active(TARGET).prizes([FIRE; 2]).stadium(STADIUM),
                    )
                },
            )
            .build();
            game.use_attack(0);
            if wished {
                game.yes();
            } else {
                game.no();
            }
            assert_attack_done(&mut game);
            let stadium = game.state().zones(OPPONENT).stadium();
            assert_eq!(stadium.is_none(), wished);
            let discard = game.ids(OPPONENT, Zone::Discard);
            assert_eq!(discard.contains(&STADIUM), wished);
        }
    }

    /// 効果の中身は句の型ごとのテスト（`tools/assemble`）で確かめる。ここでは、生成した登録が
    /// カードに当たり、対戦で働くことを確かめる。
    #[effect_test("コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。")]
    fn generated_registration_works_in_a_game() {
        let mut user = basic(1, "つかうポケモン", 100);
        user.attacks.push(attack(
            Some((30, None)),
            "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。",
        ));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(2, "うけるポケモン", 200)),
            energy(3),
        ]);
        let side = |active| {
            Side::new()
                .active(CardId(active))
                .deck([CardId(3); 3])
                .prizes([CardId(3); 2])
        };
        for (coin, paralyzed) in [(Heads, true), (Tails, false)] {
            let mut game = Scenario::new(cards.clone())
                .you(side(1))
                .opponent(side(2))
                .coins([coin])
                .build();
            game.use_attack(0);
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
            assert_eq!(
                game.active(OPPONENT)
                    .conditions()
                    .has(SpecialCondition::Paralyzed),
                paralyzed
            );
        }
    }
}
