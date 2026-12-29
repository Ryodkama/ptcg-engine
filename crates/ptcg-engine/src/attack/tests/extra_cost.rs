//! 「追加で●エネルギーが●個ついているなら」のワザ（コストの「＋」）のテスト。根拠は公式 Q&A。GX ワザに必要な
//! エネルギーのほかに、その個数のエネルギーがついていれば働く。

use super::*;
use crate::catalog::{
    AttackerKind, ContinuousEffect, FieldFilter, Passive, Position, Recipients, Whose,
};
use crate::damage::DamageSpec;
use crate::effect::{
    AttackSource, CardFilter, CardSource, CardZone, Cmp, Cond, Destination, Expr, PlayerSpec,
    PokemonFilter, PokemonGroup, Selection, Target, Var,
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

/// 「追加で」の条件を、効果を行う前に数え、`change` のあとで満たしていれば `then` を行う。
fn remembered(cond: Cond, change: Effect, then: Effect) -> Effect {
    let met = Var(5);
    Effect::seq([
        Effect::SetNumber {
            value: Expr::Holds(Box::new(cond)),
            store: met,
        },
        change,
        Effect::If {
            cond: Cond::Compare(Expr::Count(met), Cmp::Ge, Expr::Const(1)),
            then: Box::new(then),
            otherwise: None,
        },
    ])
}

fn all_cards(from: CardSource, to: Destination) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from,
            filter: CardFilter::Any,
            store: Var(6),
        },
        Effect::MoveCards { cards: Var(6), to },
    ])
}

/// 「このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。追加で炎水エネルギーが1個ずつついて
/// いるなら、相手のポケモン2匹に、それぞれ60ダメージ。」（ファイヤー&サンダー&フリーザーGX
/// 「スカイレジェンドGX」の形）。もどす前についていた数で決まり、もどしたあとにダメージを与える。ダメージは、
/// 場を離れたポケモンのタイプで計算する（公式の記述なし）。
#[test]
fn a_departed_user_deals_damage_by_the_energies_it_had() {
    const LEGEND: CardId = CardId(20);
    const WEAK: CardId = CardId(21);
    const TOUGH: CardId = CardId(22);
    let (user, targets) = (Var(0), Var(1));
    let leave = Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: user,
        },
        Effect::MoveCards {
            cards: user,
            to: Destination::DeckTop,
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
    ]);
    let choose = Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Field(PlayerSpec::Opponent),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(2)),
        store: targets,
    };
    let extra = Cond::EnergiesOverCostOfEach(vec![FIRE, WATER]);
    let legend = TestPokemon::basic(FIRE, 200)
        .attack_without_damage(&[COLORLESS])
        .effect(remembered(extra, leave, choose))
        .damage([DamageSpec::new(Target::Chosen(targets), Expr::Const(60))])
        .order(AttackOrder::Explicit(vec![
            AttackPart::Effects,
            AttackPart::Damage,
        ]));
    let guard = ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::OfType(FIRE));
    let cards = || {
        TestCatalog::new()
            .add_pokemon(LEGEND, legend.clone())
            .add_pokemon(WEAK, TestPokemon::basic(WATER, 200).weak_to(FIRE, 2))
            .add_pokemon(TOUGH, TestPokemon::basic(WATER, 200))
            .add_pokemon(
                ANY,
                TestPokemon::basic(WATER, 200).ability([Passive::new(Recipients::This, guard)]),
            )
            .add_energy(FIRE_ENERGY, FIRE)
            .add_energy(WATER_ENERGY, WATER)
            .build()
    };
    for (energies, met) in [
        (vec![FIRES, FIRES, WATERS], true),
        (vec![FIRES, WATERS], false),
        (vec![FIRES, FIRES, FIRES], false),
    ] {
        for second in [TOUGH, ANY] {
            let side = || Side::new().prizes([TOUGH; 3]).deck([TOUGH; 3]);
            let mut game = Scenario::new(cards())
                .turn(3)
                .you(
                    side()
                        .active(pokemon(LEGEND).energies(energies.clone()))
                        .bench(TOUGH),
                )
                .opponent(side().active(WEAK).bench(second))
                .build();
            game.use_attack(0);
            if met {
                // もう場にいないところで選び、保存しても続けられる。
                let mine = game.decision();
                assert!(game.state().zones(YOU).active().is_none(), "{mine:?}");
                let saved = serde_json::to_value(game.state()).unwrap();
                let restored = GameState::restore(saved, game.catalog()).unwrap();
                assert_eq!(&restored, game.state());
                for target in [game.active(OPPONENT).card(), game.bench(OPPONENT, 0).card()] {
                    game.choose(target);
                }
            }
            // 空いたバトル場に、次のポケモンを出す。
            let next = game.bench(YOU, 0).card();
            game.choose(next);
            game.decision();
            assert!(game.ids(YOU, Zone::Deck).contains(&LEGEND));
            assert_eq!(game.id_of(game.active(YOU).card()), TOUGH);
            let bench = game.bench(OPPONENT, 0).damage_counters().0;
            // 弱点はバトル場だけで計算する。「炎ポケモンからワザのダメージを受けない」は、離れていても働く。
            let expected = match (met, second) {
                (true, TOUGH) => (12, 6),
                (true, _) => (12, 0),
                (false, _) => (0, 0),
            };
            assert_eq!((game.damage_counters(OPPONENT).0, bench), expected);
            assert_eq!(game.state().check_invariants(), Ok(()));
        }
    }
}

/// 前の文でエネルギーの数が変わっても、ワザを使ったときの数で決まる。「ぐれんのひばしらGX」と「エアロユニットGX」は、
/// 自分のトラッシュのエネルギーをこのポケモンにもつけられる（公式の記述なし）。
#[test]
fn energies_changed_by_the_attack_itself_do_not_matter() {
    let attach = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Any,
            store: Var(6),
        },
        Effect::AttachEnergy {
            cards: Var(6),
            to: Target::This,
        },
    ]);
    let discard = all_cards(CardSource::Attached(Target::This), Destination::Discard);
    let place = || Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(1),
    };
    for (change, energies, met) in [
        (&attach, vec![FIRES], 0),
        (&attach, vec![FIRES, WATERS], 1),
        (&discard, vec![FIRES], 0),
        (&discard, vec![FIRES, WATERS], 1),
    ] {
        let extra = Cond::EnergiesOverCost(1);
        let user = TestPokemon::basic(FIRE, 200)
            .attack_without_damage(&[FIRE])
            .effect(remembered(extra, change.clone(), place()));
        let cards = TestCatalog::new()
            .add_pokemon(ANY, user)
            .add_energy(FIRE_ENERGY, FIRE)
            .add_energy(WATER_ENERGY, WATER)
            .build();
        let side = || Side::new().prizes([ANY; 3]).deck([ANY; 3]);
        let attached = energies.len();
        let you = side()
            .active(pokemon(ANY).energies(energies))
            .discard([FIRES, FIRES]);
        let mut game = Scenario::new(cards)
            .turn(3)
            .you(you)
            .opponent(side().active(ANY))
            .build();
        game.use_attack(0);
        game.decision();
        assert_ne!(game.active(YOU).energies().len(), attached);
        assert_eq!(game.damage_counters(OPPONENT).0, met);
    }
}
