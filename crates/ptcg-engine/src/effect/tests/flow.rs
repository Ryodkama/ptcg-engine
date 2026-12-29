//! 効果を解決するフレームの進み方のテスト。保存と復元、カード固有の処理、ワザの効果。

use super::*;
use crate::damage::DamageCounters;
use crate::decision::{AbortReason, InternalError, Outcome};
use crate::state::GameState;
use crate::testing::{OPPONENT, pokemon};

/// 選択を含む効果。手札のエネルギーを 1 枚選んでトラッシュし、その後コインを 2 回投げて、
/// オモテの数だけ相手のバトルポケモンにダメカンをのせる。
fn discard_then_flip() -> Effect {
    Effect::seq([
        choose_from_hand(
            CardFilter::BasicEnergy,
            Selection::Exactly(Expr::Const(1)),
            V0,
        ),
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
    ])
    .and_then(Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(2)),
            store: V1,
        },
        Effect::PlaceDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Heads(V1),
        },
    ]))
}

/// 効果の途中の判断待ちで保存して読み込み、同じ選択を当てると同じ結果になる。
/// コインは保存した乱数の続きから投げる。
#[test]
fn saving_in_the_middle_of_an_effect_gives_the_same_result() {
    let you = Side::new()
        .active(MON)
        .hand([FIRE_ENERGY, WATER_ENERGY, OTHER]);
    let mut game = scenario(you).seed([7; 32]).build();
    game.resolve(discard_then_flip());
    let decision = effect_decision(&mut game);

    let saved = serde_json::to_value(game.state()).unwrap();
    let mut restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    assert_eq!(restored.pending_decision(), Some(decision));

    let water = game.in_hand(YOU, WATER_ENERGY);
    game.choose(water);
    restored.apply(Choice::Card(water)).unwrap();
    assert_resolved(&mut game);
    assert!(matches!(
        restored.step(),
        crate::decision::StepResult::Decision(_)
    ));
    assert_eq!(&restored, game.state());
    assert_eq!(game.ids(YOU, Zone::Discard), [WATER_ENERGY]);
}

/// カード固有の処理。段階 0 で手札を 1 枚選ばせ、段階 1 で選んだカードの枚数だけ引く。
fn draw_for_chosen(ctx: &CustomCtx<'_>, stage: CustomStage) -> CustomStep {
    match stage.0 {
        0 => CustomStep::RunThen(
            choose_from_hand(CardFilter::Any, Selection::UpTo(Expr::Const(1)), V0),
            CustomStage(1),
        ),
        _ => {
            if ctx.cards(V0).is_empty() {
                CustomStep::Done
            } else {
                CustomStep::Run(Effect::seq([
                    Effect::MoveCards {
                        cards: V0,
                        to: Destination::DeckBottom,
                    },
                    draw(2),
                ]))
            }
        }
    }
}

const DRAW_FOR_CHOSEN: CustomId = CustomId(1);

/// `Custom` はカードの定義から処理を引き、選択を挟んで段階ごとに続ける。
#[test]
fn custom_effects_run_in_stages_around_choices() {
    let catalog = catalog()
        .add_custom(DRAW_FOR_CHOSEN, draw_for_chosen)
        .build();
    let mut game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(MON)
                .hand([OTHER])
                .deck([FILLER, FIRE_ENERGY])
                .prizes([OTHER]),
        )
        .opponent(Side::new().active(MON).prizes([OTHER]))
        .build();
    game.resolve(Effect::Custom(DRAW_FOR_CHOSEN));
    let other = game.in_hand(YOU, OTHER);
    game.choose(other);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [FILLER, FIRE_ENERGY]);
    assert_eq!(game.ids(YOU, Zone::Deck), [OTHER]);
}

/// カードの定義に無いカード固有の処理は、ルールの処理の不具合として対戦を打ち切る。
#[test]
fn unknown_custom_effect_aborts() {
    let mut game = resolving(Side::new().active(MON), Effect::Custom(CustomId(99)));
    assert_eq!(
        game.outcome(),
        Outcome::Aborted(AbortReason::Internal(InternalError::NoCustomEffect(
            CustomId(99)
        )))
    );
}

/// 効果の途中では、残り HP がなくなったポケモンが場にいてもよい。きぜつの確認は効果のあと
/// （上級ガイド p.5、12）。
#[test]
fn a_knocked_out_pokemon_may_stay_while_the_effect_waits() {
    let effect = Effect::seq([
        counters_on_opponent(10),
        Effect::Optional {
            chooser: PlayerSpec::You,
            effect: Box::new(draw(1)),
        },
    ]);
    let mut game = resolving(Side::new().active(MON).deck([OTHER]), effect);
    assert_eq!(prompt(&mut game), EffectPrompt::YesNo);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(10));
    assert_eq!(game.state().check_invariants(), Ok(()));
    game.no();
    // 効果を解決し終えたら、きぜつを確かめる。相手はベンチが無いので、サイドをとって勝つ。
    game.take_prize(0);
    assert_eq!(game.outcome(), Outcome::Win(YOU));
}

/// 相手のバトルポケモンを手札に戻す効果。
fn return_opponent_active() -> Effect {
    Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Active(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ])
}

/// 効果でバトルポケモンが場を離れたら、きぜつが無くても空いたバトル場を埋めさせる。
#[test]
fn an_active_leaving_by_an_effect_is_replaced() {
    let mut game = Scenario::new(cards())
        .you(Side::new().active(MON).prizes([OTHER]))
        .opponent(Side::new().active(MON).bench(OTHER).prizes([OTHER]))
        .build();
    game.resolve(return_opponent_active());
    let active = game.active(OPPONENT).card();
    game.choose(active);
    assert!(matches!(
        game.waiting(),
        (OPPONENT, DecisionKind::NewActive { .. })
    ));
    let benched = game.bench(OPPONENT, 0).card();
    game.choose(benched);
    assert_resolved(&mut game);
    assert_eq!(game.active(OPPONENT).card(), benched);
}

/// 効果で場のポケモンがいなくなれば、きぜつが無くても負ける（上級ガイド p.13）。
#[test]
fn no_pokemon_left_by_an_effect_loses() {
    let mut game = resolving(Side::new().active(MON), return_opponent_active());
    let active = game.active(OPPONENT).card();
    game.choose(active);
    assert_eq!(game.outcome(), Outcome::Win(YOU));
}

/// 試験用のカードのワザに効果を持たせ、その効果を解決できる。
#[test]
fn a_test_card_attack_can_carry_an_effect() {
    let catalog = TestCatalog::new()
        .add_pokemon(
            MON,
            TestPokemon::basic(EnergyType::Fire, 100)
                .attack_without_damage(&[])
                .effect(counters_on_opponent(4)),
        )
        .build();
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(MON).prizes([MON]))
        .opponent(Side::new().active(pokemon(MON)).prizes([MON]))
        .build();
    game.resolve_attack_effect(0);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
}

/// 判断の出どころは、効果を持つカード。
#[test]
fn the_decision_names_the_source_card() {
    let mut game = resolving(
        Side::new().active(MON).hand([OTHER]),
        choose_from_hand(CardFilter::Any, Selection::AnyNumber, V0),
    );
    let source = game.active(YOU).card();
    assert_eq!(
        effect_decision(&mut game).kind(),
        DecisionKind::EffectChoice {
            source,
            prompt: EffectPrompt::Cards
        }
    );
}
