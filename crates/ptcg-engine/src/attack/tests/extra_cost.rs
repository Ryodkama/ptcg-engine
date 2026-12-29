//! 「追加で●エネルギーが●個ついているなら」のワザ（コストの「＋」）のテスト。根拠は公式 Q&A。GX ワザに必要な
//! エネルギーのほかに、その個数のエネルギーがついていれば働く。

use super::*;
use crate::catalog::{ContinuousEffect, FieldFilter, Passive, Position, Recipients, Whose};
use crate::damage::DamageSpec;
use crate::effect::{
    AttackSource, Cmp, Cond, Expr, PlayerSpec, PokemonFilter, PokemonGroup, Target, Var,
};

/// 【炎】【無】のワザ。追加でエネルギーが 1 個ついているなら、ダメージが 10 から 50 になる。
const ANY: CardId = CardId(1);
/// 【炎】【無】のワザ。追加で炎エネルギーが 2 個ついているなら、同じく。
const TWO_FIRE: CardId = CardId(2);
/// 【炎】【無】のワザ。追加で炎と水のエネルギーが 1 個ずつついているなら、同じく。
const ONE_EACH: CardId = CardId(3);
/// 【無】で、相手のバトルポケモンのワザを使う。
const COPIER: CardId = CardId(4);
/// 自分のポケモンのワザに必要なエネルギーを、1 個多くする。
const MORE: CardId = CardId(10);
/// 自分のポケモンのワザに必要な【無】エネルギーを、1 個少なくする。
const LESS: CardId = CardId(11);
/// すべてのタイプのエネルギー 1 個ぶん。
const RAINBOW: CardId = CardId(203);

const FIRES: CardId = FIRE_ENERGY;
const WATERS: CardId = WATER_ENERGY;

fn extra_cards() -> Arc<dyn CardCatalog> {
    let holds = |cond| {
        let more = Expr::Mul(
            Box::new(Expr::Holds(Box::new(cond))),
            Box::new(Expr::Const(40)),
        );
        let damage = Expr::Add(Box::new(Expr::Const(10)), Box::new(more));
        TestPokemon::basic(FIRE, 200)
            .attack(&[FIRE, COLORLESS], 10)
            .damage([DamageSpec::new(
                Target::Active(PlayerSpec::Opponent),
                damage,
            )])
    };
    let spare_fires = Expr::EnergiesOverCostOf(FIRE);
    let copy = Effect::seq([
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::Any,
            ),
            optional: false,
            store: Var(0),
        },
        Effect::UseAttack(Var(0)),
    ]);
    let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    let cost = |more| [Passive::new(own, ContinuousEffect::AttackCost(more))];
    TestCatalog::new()
        .add_pokemon(ANY, holds(Cond::EnergiesOverCost(1)))
        .add_pokemon(
            TWO_FIRE,
            holds(Cond::Compare(spare_fires, Cmp::Ge, Expr::Const(2))),
        )
        .add_pokemon(
            ONE_EACH,
            holds(Cond::EnergiesOverCostOfEach(vec![FIRE, WATER])),
        )
        .add_pokemon(
            COPIER,
            TestPokemon::basic(FIRE, 200)
                .attack_without_damage(&[COLORLESS])
                .effect(copy),
        )
        .add_stadium(MORE, cost(1))
        .add_stadium(LESS, cost(-1))
        .add_energy(FIRE_ENERGY, FIRE)
        .add_energy(WATER_ENERGY, WATER)
        .add_special_energy(RAINBOW, Provides::AllTypes, 1)
        .build()
}

/// `energies` をつけた `user` が、`target` にワザを使ったときに、追加の効果が働くか。
fn works(user: CardId, target: CardId, stadium: Option<CardId>, energies: &[CardId]) -> bool {
    let side = || Side::new().deck([ANY; 3]).prizes([ANY; 3]);
    let mut you = side().active(pokemon(user).energies(energies.iter().copied()));
    if let Some(stadium) = stadium {
        you = you.stadium(stadium);
    }
    let mut game = Scenario::new(extra_cards())
        .turn(3)
        .you(you)
        .opponent(side().active(target))
        .build();
    game.use_attack(0);
    if user == COPIER {
        let copied = game.decision().choices()[0];
        game.apply(copied);
    }
    game.decision();
    match game.damage_counters(OPPONENT).0 {
        1 => false,
        5 => true,
        other => panic!("ダメカンが {other} 個"),
    }
}

/// タイプの指定が無ければ、どのエネルギーでもよい。多くついていてもよい（イーブイ&カビゴンGX）。
#[test]
fn any_energy_beyond_the_cost_counts() {
    let with = |energies: &[CardId]| works(ANY, ANY, None, energies);
    assert!(!with(&[FIRES, WATERS]));
    assert!(with(&[FIRES, WATERS, WATERS]));
    assert!(with(&[FIRES; 5]));
}

/// コストの【無】には、ほかのタイプから充てる（ピカチュウ&ゼクロムGX「タッグボルトGX」）。
#[test]
fn typed_extra_energies_are_counted_apart_from_the_cost() {
    let with = |energies: &[CardId]| works(TWO_FIRE, ANY, None, energies);
    assert!(!with(&[FIRES, FIRES, FIRES]));
    assert!(!with(&[FIRES, WATERS, WATERS, WATERS]));
    assert!(with(&[FIRES, FIRES, FIRES, WATERS]));
    assert!(with(&[FIRES; 4]));
    assert!(with(&[FIRES, WATERS, RAINBOW, RAINBOW]));
}

/// 複数のタイプが 1 個ずつなら、どのエネルギーも 1 つの指定だけを満たす（ファイヤー&サンダー&フリーザーGX
/// 「スカイレジェンドGX」の形）。
#[test]
fn one_extra_energy_of_each_type_is_needed() {
    let with = |energies: &[CardId]| works(ONE_EACH, ANY, None, energies);
    assert!(with(&[FIRES, FIRES, WATERS, WATERS]));
    assert!(with(&[FIRES, FIRES, FIRES, WATERS]));
    assert!(!with(&[FIRES, WATERS, WATERS, WATERS]));
    assert!(!with(&[FIRES; 5]));
    assert!(!with(&[FIRES, FIRES, WATERS]));
    // すべてのタイプのエネルギーは、足りないところに充てる。1 個で 2 つは満たさない。
    assert!(with(&[RAINBOW, WATERS, FIRES, WATERS]));
    assert!(!with(&[RAINBOW, WATERS, WATERS, WATERS]));
    assert!(with(&[RAINBOW, WATERS, RAINBOW, WATERS]));
}

/// 必要なエネルギーが増減していれば、増減したあとと比べる（「タッグボルトGX」とサンダーマウンテン◇、
/// 「エバーグリーンGX」とカウンターゲイン）。
#[test]
fn extra_energies_are_counted_from_the_changed_cost() {
    let three = [FIRES, FIRES, WATERS];
    for (user, needed) in [
        (ANY, vec![FIRES, WATERS, WATERS]),
        (TWO_FIRE, vec![FIRES, FIRES, FIRES, FIRES]),
        (ONE_EACH, vec![FIRES, FIRES, WATERS, WATERS]),
    ] {
        assert!(works(user, ANY, None, &needed));
        assert!(!works(user, ANY, Some(MORE), &needed));
        assert!(
            works(user, ANY, Some(LESS), &needed[..needed.len() - 1]),
            "{user:?}"
        );
    }
    assert!(!works(ONE_EACH, ANY, None, &three));
}

/// ほかのポケモンのワザとして使うときは、宣言したワザに必要なエネルギーと比べる（メタモン「どこでもコピー」、
/// ゾロアークGX「トリックスターGX」と、キュウコンV「きゅうびへんげ」で選んだ「オルタージェネシスGX」）。
#[test]
fn a_copied_attack_is_compared_with_the_declared_cost() {
    assert!(!works(COPIER, ANY, None, &[FIRES]));
    assert!(works(COPIER, ANY, None, &[FIRES, FIRES]));
    assert!(!works(COPIER, ONE_EACH, None, &[FIRES, WATERS]));
    assert!(works(COPIER, ONE_EACH, None, &[FIRES, WATERS, WATERS]));
}
