//! 回復、サイド、ワザの名前、ベンチへのダメージ、抵抗力、ベンチのタイプについての継続効果のテスト（#260）。

use super::*;
use crate::effect::{Effect, Var};
use crate::ids::SkillNameId;

const MANY_TYPES: CardId = CardId(23);
const LENDER: CardId = CardId(24);
const GRASS: EnergyType = EnergyType::Grass;
const DARK: EnergyType = EnergyType::Darkness;
const NAMED: SkillNameId = SkillNameId(3);

fn adds_bench_types() -> Passive {
    this(ContinuousEffect::AddTypesOfOwnBench)
}

/// 効果の無い、HP 60 のたねポケモン。
fn of_type(energy_type: EnergyType) -> TestPokemon {
    TestPokemon::basic(energy_type, 60).attack(&[], 10)
}

fn types(game: &Game, card: CardIdx) -> Vec<EnergyType> {
    of(&derived(game), card).types().to_vec()
}

/// 「もとのタイプに加え、自分のベンチポケモン全員と同じタイプも持つ」。2 つのタイプのポケモンなら、どちらも
/// 持つ。相手のベンチと自分のバトル場は数えない。
#[test]
fn bench_types_are_added_after_the_printed_type() {
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, of_type(COLORLESS).ability([adds_bench_types()]))
            .add_pokemon(
                MANY_TYPES,
                of_type(GRASS).ability([this(ContinuousEffect::AddType(DARK))]),
            )
    });
    let game = Scenario::new(Arc::clone(&catalog))
        .you(Side::new().active(ABILITY_A).bench(MANY_TYPES).bench(PLAIN))
        .opponent(Side::new().active(PLAIN).bench(WATER_MON))
        .build();
    let active = game.active(YOU).card();
    assert_eq!(types(&game, active), [COLORLESS, GRASS, DARK, FIRE]);
    let benched = Scenario::new(catalog)
        .you(Side::new().active(PLAIN).bench(ABILITY_A).bench(WATER_MON))
        .opponent(Side::new().active(PLAIN))
        .build();
    let card = benched.bench(YOU, 0).card();
    assert_eq!(types(&benched, card), [COLORLESS, WATER]);
}

/// ベンチにいる 2 匹が互いのタイプを持つときも、終わらない参照にならず、同じタイプになる。
#[test]
fn two_pokemon_that_add_bench_types_do_not_loop() {
    let adder = |energy_type| of_type(energy_type).ability([adds_bench_types()]);
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, adder(COLORLESS))
            .add_pokemon(ABILITY_B, adder(DARK))
    });
    let game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(ABILITY_A)
                .bench(ABILITY_A)
                .bench(ABILITY_B)
                .bench(WATER_MON),
        )
        .opponent(Side::new().active(PLAIN))
        .build();
    assert_eq!(
        types(&game, game.active(YOU).card()),
        [COLORLESS, DARK, WATER]
    );
    assert_eq!(
        types(&game, game.bench(YOU, 0).card()),
        [COLORLESS, DARK, WATER]
    );
    assert_eq!(
        types(&game, game.bench(YOU, 1).card()),
        [DARK, COLORLESS, WATER]
    );
}

/// 特性がなくなれば、もとのタイプだけになる。なくす効果は、カードのタイプで受けるポケモンを決める（公式 Q&A の
/// カクレオン「シンクロボディ」とロケット団の監視塔）。
#[test]
fn bench_types_are_lost_with_the_ability() {
    let every = FieldFilter::new(Whose::Both, Position::Any).of_type(COLORLESS);
    let tower = Passive::new(Recipients::Field(every), ContinuousEffect::NegateAbilities);
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, of_type(COLORLESS).ability([adds_bench_types()]))
            .add_stadium(STADIUM, [tower])
    });
    let game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(ABILITY_A)
                .bench(WATER_MON)
                .stadium(STADIUM),
        )
        .opponent(Side::new().active(PLAIN))
        .build();
    assert_eq!(types(&game, game.active(YOU).card()), [COLORLESS]);
}

/// 「ワザ「●●」を使うためのエネルギーが、無色エネルギー1個ぶん少なくなる」。同じ名前のワザだけに働き、効果で
/// 使えるほかのカードのワザにも働く（公式 Q&A のルチャブル「みなぎるおうえん」とミュウex「きおくのらせん」）。
#[test]
fn a_named_attack_costs_less_wherever_it_is_printed() {
    let cheaper = ContinuousEffect::AttackCostNamed {
        attack: NAMED,
        amount: -1,
    };
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            TestPokemon::basic(FIRE, 60).ability([Passive::new(own(Position::Any), cheaper)]),
        )
        .add_pokemon(
            LENDER,
            TestPokemon::basic(FIRE, 60)
                .attack(&[FIRE, COLORLESS], 10)
                .attack(&[FIRE, COLORLESS], 20)
                .attack_name_id(NAMED),
        )
        .add_pokemon(
            ABILITY_B,
            TestPokemon::basic(FIRE, 60)
                .ability([this(ContinuousEffect::UseAttacksOf(AttackLender::OwnBench))]),
        )
    });
    let offered = |active, helper: Option<CardId>| {
        let side = Side::new().active(pokemon(active).energies([FIRE_ENERGY]));
        let side = helper.into_iter().fold(side.bench(LENDER), Side::bench);
        let mut game = Scenario::new(Arc::clone(&catalog))
            .you(side)
            .opponent(Side::new().active(WATER_MON))
            .build();
        let choices = game.decision().choices().to_vec();
        let attacks = choices.into_iter().filter_map(|choice| {
            if let Choice::Attack { attack } | Choice::AttackOf { attack, .. } = choice {
                Some(attack.0)
            } else {
                None
            }
        });
        attacks.collect::<Vec<_>>()
    };
    for active in [LENDER, ABILITY_B] {
        assert!(offered(active, None).is_empty());
        assert_eq!(offered(active, Some(ABILITY_A)), [1]);
    }
    let game = Scenario::new(catalog)
        .you(Side::new().active(LENDER).bench(ABILITY_A).bench(ABILITY_A))
        .opponent(Side::new().active(LENDER))
        .build();
    let costs = |player| {
        let seen = game.state().observe(player);
        let active = seen.player(player).active().unwrap();
        active.stats().unwrap().attack_costs().to_vec()
    };
    // 2 匹いれば重なるが、減るのは【無】だけ。
    assert_eq!(costs(YOU), [2, 1]);
    assert_eq!(costs(OPPONENT), [2, 2]);
}

/// 「相手のベンチポケモンへのダメージは「+30」される」。バトルポケモンと自分のベンチへのダメージには働かず、
/// 「重ならない」なら何匹いても 1 回。ベンチの弱点は計算しない（公式 Q&A のカメックス「ぞうすいポンプ」）。
#[test]
fn damage_to_the_opponents_bench_can_change() {
    let more = ContinuousEffect::DamageToOpponentsBench(30);
    let bench = |player| DamageSpec::new(Target::Bench(player), Expr::Const(20));
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            of_type(WATER).ability([Passive::new(own(Position::Any), more).once()]),
        )
        .add_pokemon(
            ABILITY_B,
            TestPokemon::basic(WATER, 100).attack(&[], 20).damage([
                DamageSpec::to_opponent_active(20),
                bench(PlayerSpec::Opponent),
                bench(PlayerSpec::You),
            ]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(ABILITY_B)
                .bench(ABILITY_A)
                .bench(ABILITY_A)
                .prizes([PLAIN]),
        )
        .opponent(
            Side::new()
                .active(WATER_MON)
                .bench(PLAIN)
                .deck([PLAIN])
                .prizes([PLAIN]),
        )
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(5));
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(2));
}

/// 「使うワザのダメージは、抵抗力を計算しない」。弱点は計算する。
#[test]
fn an_attacker_can_ignore_resistance() {
    let hits = |effect: Option<ContinuousEffect>| {
        let target = TestPokemon::basic(WATER, 200)
            .weak_to(FIRE, 2)
            .resists(FIRE, 30);
        let catalog = catalog_with(|c| {
            c.add_pokemon(
                ABILITY_A,
                of_type(FIRE).attack(&[], 50).ability(effect.map(this)),
            )
            .add_pokemon(ABILITY_B, target)
        });
        let mut game = Scenario::new(catalog)
            .you(Side::new().active(ABILITY_A).prizes([PLAIN]))
            .opponent(Side::new().active(ABILITY_B).deck([PLAIN]).prizes([PLAIN]))
            .build();
        game.use_attack(1);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        game.damage_counters(OPPONENT)
    };
    assert_eq!(hits(None), DamageCounters(7));
    let ignores = Some(ContinuousEffect::IgnoresResistance);
    assert_eq!(hits(ignores), DamageCounters(10));
}

/// 「HPを回復するとき、回復するHPが2倍になる」。のせ替えのためにダメカンを取り除くのは回復ではない（公式 Q&A の
/// 伝説の海溝とマシマシラ「アドレナブレイン」）。回復しないポケモンは、回復しないまま。
#[test]
fn healing_can_be_doubled() {
    let heal = Effect::Heal {
        target: Target::Field(PlayerSpec::You),
        amount: Expr::Const(20),
    };
    let remove = Effect::RemoveDamageCounters {
        target: Target::Field(PlayerSpec::You),
        count: Expr::Const(2),
        store: Var(0),
    };
    let every = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    let catalog = catalog_with(|c| {
        c.add_stadium(
            STADIUM,
            [Passive::new(every, ContinuousEffect::HealsDouble)],
        )
        .add_pokemon(ABILITY_A, with_ability([this(ContinuousEffect::NoHeal)]))
    });
    let left = |stadium, effect: &Effect| {
        let side = Side::new()
            .active(pokemon(PLAIN).counters(5))
            .bench(pokemon(PLAIN).counters(3))
            .bench(pokemon(ABILITY_A).counters(5));
        let side = if stadium { side.stadium(STADIUM) } else { side };
        let mut game = Scenario::new(Arc::clone(&catalog))
            .you(side)
            .opponent(Side::new().active(WATER_MON))
            .build();
        game.resolve(effect.clone());
        game.decision();
        let bench = [0, 1].map(|index| game.bench(YOU, index).damage_counters().0);
        (game.damage_counters(YOU).0, bench)
    };
    assert_eq!(left(false, &heal), (3, [1, 5]));
    assert_eq!(left(true, &heal), (1, [0, 5]));
    assert_eq!(left(true, &remove), (3, [1, 3]));
}

/// 「自分の手札が5枚なら、このポケモンがきぜつしても、相手はサイドをとれない」。
#[test]
fn prizes_can_depend_on_the_size_of_the_own_hand() {
    let none = this(ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any))
        .only_while(PassiveCondition::Hand(HandCondition::OwnExactly(5)));
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, of_type(FIRE).ability([none]))
            .add_pokemon(ABILITY_B, of_type(FIRE).attack(&[], 60))
    });
    for (hand, prizes) in [(4, 5), (5, 6), (6, 5)] {
        let mut game = Scenario::new(Arc::clone(&catalog))
            .you(Side::new().active(ABILITY_B).prizes([PLAIN; 6]))
            .opponent(
                Side::new()
                    .active(ABILITY_A)
                    .bench(PLAIN)
                    .hand(vec![PLAIN; hand])
                    .deck([PLAIN])
                    .prizes([PLAIN]),
            )
            .build();
        game.use_attack(1);
        while let (YOU, DecisionKind::TakePrize { .. }) = game.waiting() {
            game.take_prize(0);
        }
        assert_eq!(game.state().zones(YOU).prizes().len(), prizes, "{hand}");
    }
}

/// 弱点の倍率を変える効果が 2 つ働けば、働く順によらず、大きいほうで計算する。
#[test]
fn the_larger_weakness_multiplier_wins() {
    let times = |times| {
        let theirs = FieldFilter::new(Whose::Opponent, Position::Active);
        Passive::new(
            Recipients::Field(theirs),
            ContinuousEffect::WeaknessTimes(times),
        )
    };
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, with_ability([times(4)]))
            .add_pokemon(ABILITY_B, with_ability([times(3)]))
            .add_pokemon(MANY_TYPES, of_type(GRASS).weak_to(FIRE, 2))
    });
    for [active, bench] in [[ABILITY_A, ABILITY_B], [ABILITY_B, ABILITY_A]] {
        let game = Scenario::new(Arc::clone(&catalog))
            .you(Side::new().active(active).bench(bench))
            .opponent(Side::new().active(MANY_TYPES))
            .build();
        let card = game.active(OPPONENT).card();
        let weakness = of(&derived(&game), card).weakness().unwrap();
        assert_eq!(weakness.modifier, crate::WeaknessModifier::Times(4));
    }
}
