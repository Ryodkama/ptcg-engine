//! ワザの手順の段階（上級ガイド p.4〜5）と、ワザの定義のダメージ（p.5〜6、17〜23）のテスト。

use super::*;
use crate::applied::{AppliedKind, Duration};
use crate::catalog::{
    ContinuousEffect, DamageCondition, KnockOutCondition, TriggerPokemon, TriggerWhen,
};
use crate::damage::{DamageSpec, WeaknessRule};
use crate::decision::{EffectPrompt, NewActiveReason};
use crate::effect::{
    CardFilter, CardSource, CardZone, Cmp, Cond, Destination, Expr, Flips, PlayerSpec,
    PokemonFilter, PokemonGroup, Selection, Target, Var,
};
use crate::event::Event;
use crate::rng::CoinFace::{Heads, Tails};

/// ワザを使う炎のポケモン。ワザはテストごとに決める。
const USER: CardId = CardId(1);
/// 相手のバトルポケモン。テストごとに決める。
const TARGET: CardId = CardId(2);
/// ベンチの無色のポケモン。HP 100、弱点は炎 ×2。
const BENCHED: CardId = CardId(3);
/// 山札とサイドを埋める 1 進化ポケモン。
const FILL: CardId = CardId(4);

const V0: Var = Var(0);
const V1: Var = Var(1);

fn plain(hp: u16) -> TestPokemon {
    TestPokemon::basic(COLORLESS, hp)
}

/// ワザを使うポケモンが `user`、相手のバトルポケモンが `target` で、両者のベンチに [`BENCHED`] が
/// 1 匹いる場面。
fn scenario_with(user: TestPokemon, target: TestPokemon) -> Scenario {
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, target)
        .add_pokemon(BENCHED, plain(100).weak_to(FIRE, 2))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    let side = |active| {
        Side::new()
            .active(active)
            .bench(BENCHED)
            .deck([FILL; 3])
            .prizes([FILL; 2])
    };
    Scenario::new(cards).you(side(USER)).opponent(side(TARGET))
}

fn game_with(user: TestPokemon, target: TestPokemon) -> Game {
    scenario_with(user, target).build()
}

/// HP 100 の炎のポケモン。弱点と抵抗力は無い。
fn fire() -> TestPokemon {
    TestPokemon::basic(FIRE, 100)
}

/// 場のポケモン `pokemon` に、場にいるかぎり `effect` をかける。出どころは相手のバトルポケモンのワザ。
fn give(game: &mut Game, pokemon: CardIdx, effect: ContinuousEffect) {
    let owner = game.state().card(pokemon).unwrap().owner();
    let source = game.active(owner.opponent()).card();
    game.state_mut()
        .apply_owners_effect(
            pokemon,
            AppliedKind::Continuous(effect),
            Duration::WhileInPlay,
            Origin::Attack(source),
        )
        .unwrap();
}

fn counters_on(target: Target, count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(count),
    }
}

fn opponent_bench() -> Target {
    Target::Bench(PlayerSpec::Opponent)
}

fn opponent_active() -> Target {
    Target::Active(PlayerSpec::Opponent)
}

/// ワザを使い、相手の番の行動を待つところまで進める。
fn attack_and_pass(game: &mut Game, index: u8) {
    game.use_attack(index);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

fn last_attack(game: &Game) -> Option<AttackIndex> {
    game.state()
        .history()
        .last_attack(YOU)
        .map(|used| used.attack)
}

#[test]
fn stages_run_in_the_guide_order() {
    // 上級ガイド p.4〜5：失敗のコイン、ダメージを与える前に、ダメージ、ダメージ以外の効果の順。
    let user = fire()
        .attack(&[], 30)
        .before_damage(counters_on(opponent_bench(), 1))
        .effect(counters_on(opponent_bench(), 2));
    let mut game = scenario_with(user, plain(100)).coins([Heads]).build();
    let attacker = game.active(YOU).card();
    give(&mut game, attacker, ContinuousEffect::AttackNeedsHeads);
    game.state_mut().take_events();
    attack_and_pass(&mut game, 0);
    let order: Vec<(&str, u16)> = game
        .state_mut()
        .take_events()
        .events()
        .filter_map(|event| {
            if let Event::EffectCoinFlipped { .. } = event {
                Some(("coin", 0))
            } else if let Event::DamageCountersPlaced { counters, .. } = event {
                Some(("counters", counters.0))
            } else if let Event::Damaged { counters, .. } = event {
                Some(("damage", counters.0))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        order,
        [("coin", 0), ("counters", 1), ("damage", 3), ("counters", 2)]
    );
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(3));
}

#[test]
fn the_fail_coin_from_an_opponents_effect_on_tails_is_not_using_the_attack() {
    // 上級ガイド p.4〜5、39：相手の効果による失敗のコインがウラなら、ワザを使ったことにならず番が終わる。
    let user = fire()
        .attack(&[], 30)
        .before_damage(counters_on(opponent_bench(), 1));
    for (face, counters, used) in [(Tails, 0, None), (Heads, 3, Some(AttackIndex(0)))] {
        let mut game = scenario_with(user.clone(), plain(100))
            .coins([face])
            .build();
        let attacker = game.active(YOU).card();
        give(&mut game, attacker, ContinuousEffect::AttackNeedsHeads);
        attack_and_pass(&mut game, 0);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        assert_eq!(last_attack(&game), used, "{face:?}");
        assert_eq!(game.coins_left(), 0);
    }
}

#[test]
fn the_fail_coin_comes_before_confusion_and_before_damage_comes_after_it() {
    // 上級ガイド p.4〜5、39（G03）：相手の効果による失敗のコインを、こんらんのコインより先に投げる。
    // ウラならこんらんのコインを投げずに番が終わる。p.5、55（G06）：「ダメージを与える前に」の
    // 部分は、こんらんの判定のあとに行う。
    let user = fire()
        .attack(&[], 30)
        .before_damage(counters_on(opponent_bench(), 1));
    for (coins, own, bench, damage) in [
        (&[Tails][..], 0, 0, 0),
        (&[Heads, Tails][..], 3, 0, 0),
        (&[Heads, Heads][..], 0, 1, 3),
    ] {
        let mut game = scenario_with(user.clone(), plain(100))
            .coins(coins.iter().copied())
            .build();
        let attacker = game.active(YOU).card();
        give(&mut game, attacker, ContinuousEffect::AttackNeedsHeads);
        game.state_mut()
            .apply_condition(attacker, crate::SpecialCondition::Confused, None)
            .unwrap();
        attack_and_pass(&mut game, 0);
        assert_eq!(game.coins_left(), 0, "{coins:?}");
        assert_eq!(game.damage_counters(YOU), DamageCounters(own), "{coins:?}");
        assert_eq!(
            game.bench(OPPONENT, 0).damage_counters(),
            DamageCounters(bench),
            "{coins:?}"
        );
        assert_eq!(
            game.damage_counters(OPPONENT),
            DamageCounters(damage),
            "{coins:?}"
        );
    }
}

#[test]
fn an_attack_failing_by_its_own_condition_is_still_used() {
    // 上級ガイド p.39：ワザ自身に書かれた条件で失敗したときは、ワザを使ったことになる。ダメージも
    // 効果も行わず、与える側のダメージ追加の効果も加えない。
    let fails_on_tails = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V0,
        },
        Effect::when(Cond::Not(Box::new(Cond::heads(V0))), Effect::FailAttack),
    ]);
    let user = fire()
        .attack(&[], 30)
        .before_damage(fails_on_tails)
        .effect(counters_on(opponent_bench(), 2));
    for (face, damage, bench) in [(Tails, 0, 0), (Heads, 6, 2)] {
        let mut game = scenario_with(user.clone(), plain(100))
            .coins([face])
            .build();
        let attacker = game.active(YOU).card();
        let bonus = ContinuousEffect::DamageDealt {
            amount: 30,
            when: DamageCondition::Always,
        };
        give(&mut game, attacker, bonus);
        attack_and_pass(&mut game, 0);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(damage));
        assert_eq!(
            game.bench(OPPONENT, 0).damage_counters(),
            DamageCounters(bench)
        );
        assert_eq!(last_attack(&game), Some(AttackIndex(0)), "{face:?}");
    }
}

#[test]
fn an_attack_without_using_it_leaves_no_record() {
    // 宣言だけでは記録しない。番が終わってもワザを使っていなければ記録は無い。
    let mut game = game_with(fire().attack(&[], 30), plain(100));
    game.end_turn();
    assert_eq!(last_attack(&game), None);
    let mut game = game_with(fire().attack(&[], 30).attack(&[], 10), plain(100));
    attack_and_pass(&mut game, 1);
    let used = game.state().history().last_attack(YOU).unwrap();
    assert_eq!(used.attack, AttackIndex(1));
    assert_eq!(used.turn.get(), 2);
}

#[test]
fn an_explicit_order_deals_the_damage_after_the_effect() {
    // ガイドに記述なし（docs/design-effects.md 2.2）：効果のあとにダメージが書かれたワザは、効果文の順に
    // 処理し、ダメージも通常の計算を通す。入れ替えで出てきた弱点 ×2 のポケモンに 20 × 2 = 40。
    let explicit = fire()
        .attack(&[], 20)
        .effect(Effect::gust_opponent(V0))
        .order(AttackOrder::Explicit(vec![
            AttackPart::Effects,
            AttackPart::Damage,
        ]));
    let standard = fire().attack(&[], 20).effect(Effect::gust_opponent(V0));
    for (user, new_active, old_active) in [(explicit, 4, 0), (standard, 0, 2)] {
        let mut game = game_with(user, plain(100));
        game.use_attack(0);
        let benched = game.bench(OPPONENT, 0).card();
        let (player, kind) = game.waiting();
        assert_eq!(player, YOU);
        assert!(
            matches!(kind, DecisionKind::EffectChoice { .. }),
            "{kind:?}"
        );
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(new_active));
        assert_eq!(
            game.bench(OPPONENT, 0).damage_counters(),
            DamageCounters(old_active)
        );
    }
}

#[test]
fn an_attack_whose_effect_cannot_resolve_can_still_be_used() {
    // 上級ガイド p.7、9〜11（docs/design.md 7 章「効果を最後まで解決できないワザ」）：ワザは、効果を最後まで解決できなくても宣言できる。
    // 相手のベンチが空なので入れ替えは起きず、番が終わる。
    let user = fire()
        .attack_without_damage(&[])
        .effect(Effect::gust_opponent(V0));
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    let mut game = Scenario::new(cards)
        .you(Side::new().active(USER).deck([FILL]).prizes([FILL]))
        .opponent(Side::new().active(TARGET).deck([FILL]).prizes([FILL]))
        .build();
    assert_eq!(game.offered_attacks(), [0]);
    let defender = game.active(OPPONENT).card();
    attack_and_pass(&mut game, 0);
    assert_eq!(game.active(OPPONENT).card(), defender);
    assert_eq!(last_attack(&game), Some(AttackIndex(0)));
}

#[test]
fn attacks_that_bench_to_a_full_bench_or_draw_from_an_empty_deck_can_be_used() {
    // 上級ガイド p.17、31（docs/design.md 7 章「効果を最後まで解決できないワザ」）：ベンチに空きが無くても、山札が無くても宣言でき、
    // 何も起きずに番が終わる。C++ 版はこの 2 つを選べない。
    let user = fire()
        .attack_without_damage(&[])
        .effect(Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::Exactly(Expr::Const(1)),
            Destination::Bench,
            V0,
        ))
        .attack_without_damage(&[])
        .effect(Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Const(2),
        });
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(BENCHED, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    for index in [0, 1] {
        let mut game = Scenario::new(Arc::clone(&cards))
            .you(
                Side::new()
                    .active(USER)
                    .bench(BENCHED)
                    .bench(BENCHED)
                    .bench(BENCHED)
                    .bench(BENCHED)
                    .bench(BENCHED)
                    .prizes([FILL]),
            )
            .opponent(Side::new().active(TARGET).deck([FILL]).prizes([FILL]))
            .build();
        assert_eq!(game.offered_attacks(), [0, 1]);
        attack_and_pass(&mut game, index);
        assert_eq!(game.state().zones(YOU).bench().len(), 5);
        assert!(game.ids(YOU, Zone::Hand).is_empty());
        assert_eq!(last_attack(&game), Some(AttackIndex(index)));
    }
}

#[test]
fn attacks_whose_effect_cannot_resolve_are_not_offered_in_compat_mode() {
    // docs/design.md 7 章「効果を最後まで解決できないワザ」：C++ 版は、ダメージの無いワザの効果を
    // 行えないとき（ベンチに空きが無い、山札が無い、相手のベンチが無い）、そのワザを選ばせない。
    let user = fire()
        .attack_without_damage(&[])
        .effect(Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::UpTo(Expr::Const(1)),
            Destination::Bench,
            V0,
        ))
        .attack_without_damage(&[])
        .effect(Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Const(2),
        })
        .attack_without_damage(&[])
        .effect(Effect::gust_opponent(V0));
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(BENCHED, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    let game = |bench: usize, deck: Vec<CardId>, opponent_bench: bool, compat: bool| {
        let mut you = Side::new().active(USER).deck(deck).prizes([FILL]);
        for _ in 0..bench {
            you = you.bench(BENCHED);
        }
        let mut opponent = Side::new().active(TARGET).deck([FILL]).prizes([FILL]);
        if opponent_bench {
            opponent = opponent.bench(BENCHED);
        }
        let scenario = Scenario::new(Arc::clone(&cards))
            .you(you)
            .opponent(opponent);
        if compat {
            scenario.cabt_compatible().build()
        } else {
            scenario.build()
        }
    };
    let cases: [(usize, Vec<CardId>, bool, Vec<u8>); 4] = [
        (5, vec![], false, vec![]),
        (4, vec![BENCHED], true, vec![0, 1, 2]),
        // 山札があっても、ベンチに空きが無ければベンチに出すワザは選べない。
        (5, vec![BENCHED], false, vec![1]),
        // 山札に、選べるたねポケモンが無くても、山札を見るので選べる。
        (4, vec![FILL], true, vec![0, 1, 2]),
    ];
    for (bench, deck, opponent_bench, offered) in cases {
        let mut official = game(bench, deck.clone(), opponent_bench, false);
        assert_eq!(official.offered_attacks(), [0, 1, 2]);
        let mut compat = game(bench, deck, opponent_bench, true);
        assert_eq!(
            compat.offered_attacks(),
            offered,
            "{bench} {opponent_bench}"
        );
    }
}

#[test]
fn damage_attacks_are_offered_even_if_the_effect_cannot_resolve_in_compat_mode() {
    // C++ 版は、数字のダメージが書かれたワザの効果の条件は確かめない。
    let user = fire().attack(&[], 30).effect(Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(2),
    });
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    let mut game = Scenario::new(cards)
        .you(Side::new().active(USER).prizes([FILL]))
        .opponent(Side::new().active(TARGET).deck([FILL]).prizes([FILL]))
        .cabt_compatible()
        .build();
    assert_eq!(game.offered_attacks(), [0]);
}

#[test]
fn attacks_without_printed_damage_follow_the_written_conditions_in_compat_mode() {
    // C++ 版は、ダメージの無いワザに、選ぶ元（相手の手札、ベンチなど）があることだけを条件に書く。
    let coin_discard = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V0,
        },
        Effect::when(
            Cond::Compare(Expr::Heads(V0), Cmp::Ge, Expr::Const(1)),
            Effect::discard_energy(
                Target::Active(PlayerSpec::Opponent),
                Selection::Exactly(Expr::Const(1)),
                V1,
            ),
        ),
    ]);
    let choose_bench = |player| Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Bench(player),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V1,
    };
    let user = fire()
        // 0：このポケモンを回復する。ダメカンが無くても選べる。
        .attack_without_damage(&[])
        .effect(Effect::Heal {
            target: Target::This,
            amount: Expr::Const(20),
        })
        // 1：コインの結果で決まる効果。相手にエネルギーが無くても選べる。
        .attack_without_damage(&[])
        .effect(coin_discard)
        // 2：相手の手札からオモテを見ないで選び、相手の山札にもどして切る。
        .attack_without_damage(&[])
        .effect(Effect::seq([
            Effect::PickUnseen {
                player: PlayerSpec::Opponent,
                count: Expr::Const(1),
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::DeckTop,
            },
            Effect::ShuffleDeck {
                player: PlayerSpec::Opponent,
            },
        ]))
        // 3：相手のベンチポケモン 1 匹にダメージ。
        .attack_without_damage(&[])
        .before_damage(choose_bench(PlayerSpec::Opponent))
        .damage([DamageSpec::new(Target::Chosen(V1), Expr::Const(50))])
        // 4：山札からエネルギーを選び、ベンチポケモンにつける。
        .attack_without_damage(&[])
        .effect(Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                filter: CardFilter::BasicEnergy,
                selection: Selection::UpTo(Expr::Const(2)),
                store: V0,
            },
            choose_bench(PlayerSpec::You),
            Effect::AttachEnergy {
                cards: V0,
                to: Target::Chosen(V1),
            },
        ]))
        // 5：コインがオモテなら、トラッシュのポケモンを手札に加える。
        .attack_without_damage(&[])
        .effect(Effect::seq([
            Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::UntilTails,
                store: V0,
            },
            Effect::when(
                Cond::heads(V0),
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Pokemon,
                    Selection::UpTo(Expr::Heads(V0)),
                    Destination::Hand,
                    V1,
                ),
            ),
        ]));
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(BENCHED, plain(100))
        .build();
    let scenario = |full: bool| {
        let mut you = Side::new().active(USER).deck([BENCHED; 3]);
        let mut opponent = Side::new().active(TARGET).deck([BENCHED; 3]);
        if full {
            you = you.bench(BENCHED).discard([BENCHED]);
            opponent = opponent.bench(BENCHED).hand([BENCHED]);
        }
        Scenario::new(Arc::clone(&cards))
            .you(you.prizes([BENCHED]))
            .opponent(opponent.prizes([BENCHED]))
    };
    assert_eq!(
        scenario(false).build().offered_attacks(),
        [0, 1, 2, 3, 4, 5]
    );
    let mut empty = scenario(false).cabt_compatible().build();
    assert_eq!(empty.offered_attacks(), [0, 1]);
    let mut full = scenario(true).cabt_compatible().build();
    assert_eq!(full.offered_attacks(), [0, 1, 2, 3, 4, 5]);
}

#[test]
fn condition_attacks_are_offered_for_the_same_condition_in_compat_mode() {
    // C++ 版は、特殊状態にするだけのワザに条件を書いていない。
    let user = fire()
        .attack_without_damage(&[])
        .effect(Effect::apply_condition(
            Target::Active(PlayerSpec::Opponent),
            SpecialCondition::Confused,
        ));
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    let confused = pokemon(TARGET).condition(SpecialCondition::Confused);
    let mut game = Scenario::new(cards)
        .you(Side::new().active(USER).prizes([FILL]))
        .opponent(Side::new().active(confused).deck([FILL]).prizes([FILL]))
        .cabt_compatible()
        .build();
    assert_eq!(game.offered_attacks(), [0]);
}

#[test]
fn attacks_taking_up_to_any_cards_need_at_least_one_unless_in_compat_mode() {
    // 公式 Q&A のジャローダex「グラスオーダー」。C++ 版は、ワザの効果の「●●枚まで」で 0 枚を選べる。
    let user = fire()
        .attack_without_damage(&[])
        .effect(Effect::search_deck(
            CardFilter::Any,
            Selection::UpTo(Expr::Const(2)),
            Destination::Hand,
            V0,
        ));
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    for compat in [false, true] {
        let scenario = Scenario::new(Arc::clone(&cards))
            .you(Side::new().active(USER).deck([FILL; 3]).prizes([FILL]))
            .opponent(Side::new().active(TARGET).deck([FILL]).prizes([FILL]));
        let mut game = if compat {
            scenario.cabt_compatible().build()
        } else {
            scenario.build()
        };
        game.use_attack(0);
        assert_eq!(game.offers(Choice::Done), compat);
    }
}

#[test]
fn the_attacker_chooses_the_order_of_coins_for_each_pokemon() {
    // docs/design.md 7 章、メガジガルデex「ムニキスゼロ」：「相手のポケモン全員に対して、それぞれ
    // 1回ずつコインを投げ、オモテが出たポケモン全員に、それぞれ150ダメージ。」ワザを使うプレイヤーが
    // 順番を決める。C++ 版は左から右（バトルポケモンから）に投げる。
    let user = fire()
        .attack(&[], 150)
        .before_damage(Effect::flip_coin_for_each(
            PlayerSpec::You,
            PokemonGroup::Field(PlayerSpec::Opponent),
            V0,
            V1,
        ))
        .damage([DamageSpec::new(Target::Chosen(V1), Expr::Const(150))]);
    let mut game = scenario_with(user, plain(200))
        .coins([Tails, Heads])
        .build();
    let active = game.active(OPPONENT).card();
    let benched = game.bench(OPPONENT, 0).card();
    game.use_attack(0);
    let decision = game.decision();
    assert_eq!(decision.player(), YOU);
    assert_eq!(
        decision.kind(),
        DecisionKind::EffectChoice {
            source: game.active(YOU).card(),
            prompt: EffectPrompt::Order,
        }
    );
    assert_eq!(
        decision.choices(),
        [Choice::Card(active), Choice::Card(benched)]
    );
    // ベンチから投げるので、ウラはベンチ、オモテはバトルポケモンになる。
    game.choose(benched);
    game.choose(active);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(15));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));
    assert_eq!(game.coins_left(), 0);
}

#[test]
fn coins_for_each_pokemon_go_from_left_to_right_in_compat_mode() {
    // docs/design.md 7 章「メガジガルデex『ムニキスゼロ』」：C++ 版は順番を選ばせず、バトルポケモン、
    // ベンチの順に投げる。最初のオモテはバトルポケモン、次のウラはベンチ。
    let user = fire()
        .attack(&[], 150)
        .before_damage(Effect::flip_coin_for_each(
            PlayerSpec::You,
            PokemonGroup::Field(PlayerSpec::Opponent),
            V0,
            V1,
        ))
        .damage([DamageSpec::new(Target::Chosen(V1), Expr::Const(150))]);
    let mut game = scenario_with(user, plain(200))
        .coins([Heads, Tails])
        .cabt_compatible()
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(15));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));
    assert_eq!(game.coins_left(), 0);
}

#[test]
fn effects_forbidding_attacks_limit_what_can_be_declared() {
    // 上級ガイド p.4：ワザが使えない効果を受けていれば宣言できない。
    // p.33：「【ワザ名】が使えない」は、そのワザだけを禁じる。
    let user = || fire().attack(&[], 30).attack(&[], 10);
    let mut game = game_with(user(), plain(100));
    let attacker = game.active(YOU).card();
    give(
        &mut game,
        attacker,
        ContinuousEffect::Cannot(PokemonAction::Attack),
    );
    assert_eq!(game.offered_attacks(), Vec::<u8>::new());

    let mut game = game_with(user(), plain(100));
    let attacker = game.active(YOU).card();
    give(
        &mut game,
        attacker,
        ContinuousEffect::CannotUseAttack(AttackIndex(0)),
    );
    assert_eq!(game.offered_attacks(), [1]);
    let choice = use_attack(0);
    assert_eq!(
        game.state_mut().apply(choice),
        Err(ChoiceError::NotOffered(choice))
    );
}

/// オモテの数 × 20 の「×」のワザを持つポケモン。コインは 2 回投げる。
fn times_attacker() -> TestPokemon {
    let base = Expr::Mul(Box::new(Expr::Heads(V0)), Box::new(Expr::Const(20)));
    fire()
        .attack_marked(&[], 20, Some(DamageMark::Times))
        .before_damage(Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(2)),
            store: V0,
        })
        .damage([DamageSpec::new(opponent_active(), base)])
}

#[test]
fn zero_times_damage_ends_before_the_attackers_bonus() {
    // 上級ガイド p.5、18：「×」で素点が 0 になったら計算を終え、与える側の「+30」も加えない。
    for (coins, counters) in [([Tails, Tails], 0), ([Heads, Tails], 5)] {
        let mut game = scenario_with(times_attacker(), plain(100))
            .coins(coins)
            .build();
        assert_eq!(game.offered_attacks(), [0]);
        let attacker = game.active(YOU).card();
        let bonus = ContinuousEffect::DamageDealt {
            amount: 30,
            when: DamageCondition::Always,
        };
        give(&mut game, attacker, bonus);
        attack_and_pass(&mut game, 0);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

#[test]
fn bench_damage_skips_weakness_unless_told() {
    // 上級ガイド p.20、22：ベンチへのダメージは、特別な指示がないかぎり弱点・抵抗力を計算しない。
    let bench = |rule| DamageSpec::new(opponent_bench(), Expr::Const(20)).weakness(rule);
    for (rule, counters) in [(WeaknessRule::ActiveOnly, 2), (WeaknessRule::Always, 4)] {
        let user = fire()
            .attack(&[], 10)
            .damage([DamageSpec::to_opponent_active(10), bench(rule)]);
        let mut game = game_with(user, plain(100));
        attack_and_pass(&mut game, 0);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
        assert_eq!(
            game.bench(OPPONENT, 0).damage_counters(),
            DamageCounters(counters),
            "{rule:?}"
        );
    }
    // 「弱点・抵抗力を計算しない」なら、バトルポケモンにも計算しない。
    let never = DamageSpec::to_opponent_active(20).weakness(WeaknessRule::Never);
    let mut game = game_with(
        fire().attack(&[], 20).damage([never]),
        plain(100).weak_to(FIRE, 2),
    );
    attack_and_pass(&mut game, 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
}

#[test]
fn weakness_or_resistance_alone_can_be_skipped() {
    // 効果文「このワザのダメージは抵抗力を計算しない。」「〜弱点を計算しない。」。もう一方は計算する
    // （上級ガイド p.20）。弱点と抵抗力が同じタイプの架空のポケモンで、両方を確かめる。
    let target = plain(200).weak_to(FIRE, 2).resists(FIRE, 30);
    for (rule, counters) in [
        (WeaknessRule::ActiveOnly, 5),
        (WeaknessRule::NoWeakness, 1),
        (WeaknessRule::NoResistance, 8),
        (WeaknessRule::Never, 4),
    ] {
        let user = fire().attack(&[], 40).damage([
            DamageSpec::to_opponent_active(40).weakness(rule),
            DamageSpec::new(opponent_bench(), Expr::Const(40)).weakness(rule),
        ]);
        let mut game = game_with(user, target.clone());
        attack_and_pass(&mut game, 0);
        assert_eq!(
            game.damage_counters(OPPONENT),
            DamageCounters(counters),
            "{rule:?}"
        );
        // ベンチには、もともとどちらも計算しない（p.22）。
        assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(4));
    }
}

#[test]
fn damage_to_itself_uses_weakness_and_unconditional_effects_only() {
    // 上級ガイド p.22〜23：自分のポケモンへのダメージも、弱点・抵抗力と受ける側の効果を計算する。
    // 「相手のポケモンから受ける」の条件の付いた軽減は働かない。20 × 2 − 10 = 30。
    let user = fire()
        .weak_to(FIRE, 2)
        .attack(&[], 10)
        .damage([DamageSpec::new(Target::This, Expr::Const(20))]);
    let mut game = game_with(user, plain(100));
    let attacker = game.active(YOU).card();
    let reduction = |amount, when| ContinuousEffect::DamageTaken { amount, when };
    give(
        &mut game,
        attacker,
        reduction(-30, DamageCondition::OpponentsPokemon),
    );
    give(&mut game, attacker, reduction(-10, DamageCondition::Always));
    attack_and_pass(&mut game, 0);
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

#[test]
fn ignoring_effects_keeps_the_removed_weakness() {
    // 上級ガイド p.20〜21、34：「かかっている効果を計算しない」は、受ける側の効果と「ワザのダメージを
    // 受けない」を無視する。弱点をなくす効果は無視しないので、30 のまま。
    for (ignores, counters) in [(true, 3), (false, 0)] {
        let spec = DamageSpec::to_opponent_active(30);
        let spec = if ignores {
            spec.ignoring_effects()
        } else {
            spec
        };
        let user = fire().attack(&[], 30).damage([spec]);
        let mut game = game_with(user, plain(100).weak_to(FIRE, 2));
        let defender = game.active(OPPONENT).card();
        for effect in [
            ContinuousEffect::NoWeakness,
            ContinuousEffect::DamageTaken {
                amount: -20,
                when: DamageCondition::Always,
            },
            ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
        ] {
            give(&mut game, defender, effect);
        }
        attack_and_pass(&mut game, 0);
        assert_eq!(
            game.damage_counters(OPPONENT),
            DamageCounters(counters),
            "{ignores}"
        );
    }
}

#[test]
fn modifiers_go_to_steps_by_who_has_them() {
    // 上級ガイド p.19〜20：与える側の効果は手順 2、受ける側の効果は手順 5。
    // (30 − 20) × 2 + 10 = 30。手順を加算か減算かで分けると (30 + 10) × 2 − 20 = 60 になる。
    let user = fire().attack(&[], 30);
    let mut game = game_with(user, plain(100).weak_to(FIRE, 2));
    let attacker = game.active(YOU).card();
    let defender = game.active(OPPONENT).card();
    let dealt = ContinuousEffect::DamageDealt {
        amount: -20,
        when: DamageCondition::Always,
    };
    let taken = ContinuousEffect::DamageTaken {
        amount: 10,
        when: DamageCondition::Always,
    };
    give(&mut game, attacker, dealt);
    give(&mut game, defender, taken);
    attack_and_pass(&mut game, 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

#[test]
fn modifiers_in_the_same_step_are_added_up_first() {
    // 上級ガイド p.19〜20（G25）：同じ手順の修正は合計してから使う。手順 2 と 5 のそれぞれで
    // −20 と +30 を合計し、10 + 10 + 10 = 30。1 つずつ使うと、10 − 20 で 0 以下になり、そこで終える。
    let mut game = game_with(fire().attack(&[], 10), plain(100));
    let attacker = game.active(YOU).card();
    let defender = game.active(OPPONENT).card();
    for amount in [-20, 30] {
        let when = DamageCondition::Always;
        give(
            &mut game,
            attacker,
            ContinuousEffect::DamageDealt { amount, when },
        );
        give(
            &mut game,
            defender,
            ContinuousEffect::DamageTaken { amount, when },
        );
    }
    attack_and_pass(&mut game, 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

#[test]
fn on_damaged_effects_work_only_when_ten_or_more_damage_is_received() {
    // 上級ガイド p.5、51〜52：「ワザのダメージを受けたとき」の効果は段階 6 で、10 以上のダメージを
    // 受けたときだけ働く。手順 5 で 0 になったポケモンは受けたことにならない。
    let strike_back = counters_on(opponent_active(), 1);
    let target = plain(100).trigger(TriggerWhen::Damaged, strike_back);
    for (reduction, counters) in [(0, 1), (-30, 0)] {
        let mut game = game_with(fire().attack(&[], 30), target.clone());
        let defender = game.active(OPPONENT).card();
        let reduce = ContinuousEffect::DamageTaken {
            amount: reduction,
            when: DamageCondition::Always,
        };
        give(&mut game, defender, reduce);
        attack_and_pass(&mut game, 0);
        assert_eq!(
            game.damage_counters(YOU),
            DamageCounters(counters),
            "{reduction}"
        );
    }
}

#[test]
fn on_damaged_effects_work_before_the_knock_out_check() {
    // 上級ガイド p.5、51〜52：残り HP がなくなっていても、「ダメージを受けたとき」の効果を行ってから
    // きぜつする。
    let strike_back = counters_on(opponent_active(), 2);
    let target = plain(30).trigger(TriggerWhen::Damaged, strike_back);
    let mut game = game_with(fire().attack(&[], 30), target);
    game.use_attack(0);
    let (player, kind) = game.waiting();
    assert_eq!(player, YOU);
    assert!(matches!(kind, DecisionKind::TakePrize { .. }), "{kind:?}");
    assert_eq!(game.damage_counters(YOU), DamageCounters(2));
}

#[test]
fn counters_from_an_attack_effect_ignore_weakness_and_knock_out_at_the_end() {
    // 上級ガイド p.27〜28：ワザのダメカンをのせる効果は段階 5 で行い、弱点・抵抗力とダメージの修正を
    // 使わない。残り HP 以上になれば、ワザの最後にきぜつする。
    let user = fire()
        .attack_without_damage(&[])
        .effect(counters_on(opponent_active(), 7));
    let mut game = game_with(user, plain(70).weak_to(FIRE, 2));
    let defender = game.active(OPPONENT).card();
    let reduction = ContinuousEffect::DamageTaken {
        amount: -20,
        when: DamageCondition::Always,
    };
    give(&mut game, defender, reduction);
    game.use_attack(0);
    let (player, kind) = game.waiting();
    assert_eq!(player, YOU);
    assert!(matches!(kind, DecisionKind::TakePrize { .. }), "{kind:?}");
    assert!(game.ids(OPPONENT, Zone::Discard).contains(&TARGET));
}

#[test]
fn an_attack_waiting_for_a_choice_survives_save_and_restore() {
    // 判断待ちのどの時点でも、状態を保存して続きを行える（docs/design.md 3 章）。
    let user = fire()
        .attack(&[], 20)
        .effect(Effect::gust_opponent(V0))
        .order(AttackOrder::Explicit(vec![
            AttackPart::Effects,
            AttackPart::Damage,
        ]));
    let mut game = game_with(user, plain(100));
    game.use_attack(0);
    let benched = game.bench(OPPONENT, 0).card();
    game.decision();
    let value = serde_json::to_value(game.state()).unwrap();
    let mut restored = GameState::restore(value, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    restored.apply(Choice::Card(benched)).unwrap();
    assert!(matches!(restored.step(), StepResult::Decision(_)));
    let active = restored.zones(OPPONENT).active().unwrap();
    assert_eq!(active.card(), benched);
    assert_eq!(active.damage_counters(), DamageCounters(4));
}

#[test]
fn a_choice_after_lethal_damage_waits_until_the_knock_out_check() {
    // 上級ガイド p.5、12：きぜつの確認はワザの最後。残り HP がなくなったポケモンがいても、段階 5 の
    // 選択を待てる。その状態も保存して続きを行える。
    let user = fire().attack(&[], 100).effect(Effect::gust_opponent(V0));
    let mut game = game_with(user, plain(100));
    game.use_attack(0);
    let benched = game.bench(OPPONENT, 0).card();
    let defender = game.active(OPPONENT).card();
    assert!(matches!(
        game.waiting().1,
        DecisionKind::EffectChoice { .. }
    ));
    assert_eq!(game.state().check_invariants(), Ok(()));
    let value = serde_json::to_value(game.state()).unwrap();
    let mut restored = GameState::restore(value, game.catalog()).unwrap();
    restored.apply(Choice::Card(benched)).unwrap();
    let StepResult::Decision(decision) = restored.step() else {
        panic!("判断待ちではない");
    };
    // 入れ替えでベンチにもどったポケモンが、ワザの最後にきぜつする。
    assert_eq!(decision.kind(), DecisionKind::TakePrize { count: 1 });
    assert!(restored.zones(OPPONENT).discard().contains(&defender));
}

#[test]
fn a_saved_attack_frame_must_match_the_attacker_and_the_effect_source() {
    // 保存した状態のフレームは、盤面と食い違っていれば受け付けない（docs/design-decisions.md 2.12）。
    let cards = TestCatalog::new()
        .add_pokemon(USER, fire().attack(&[], 30))
        .add_pokemon(TARGET, plain(100))
        .build();
    let mut game = Scenario::new(cards)
        .you(Side::new().active(USER).bench(USER))
        .opponent(Side::new().active(TARGET))
        .build();
    game.decision();
    let active = game.active(YOU).card();
    let benched = game.bench(YOU, 0).card();
    let check = |game: &mut Game, frame: AttackFrame| {
        let mut state = game.state().clone();
        state.push_frame(Frame::Attack(frame));
        state.check_invariants()
    };
    let frame = attack_frame(game.state(), active, 0);
    assert_eq!(check(&mut game, frame.clone()), Ok(()));
    let other_card = AttackFrame {
        card: benched,
        ..frame.clone()
    };
    let other_source = AttackFrame {
        ctx: attack_frame(game.state(), benched, 0).ctx,
        ..frame.clone()
    };
    let other_attacker = AttackFrame {
        attacker: game.bench(YOU, 0).id(),
        ..frame
    };
    for frame in [other_card, other_source, other_attacker] {
        assert_eq!(
            check(&mut game, frame),
            Err(vec![InvariantViolation::InconsistentFrame])
        );
    }
}

#[test]
fn damage_after_an_effect_with_then_needs_the_effect_to_happen() {
    // 上級ガイド p.61：「入れ替える。その後、新しく出てきたポケモンに 20 ダメージ。」は、入れ替えられた
    // ときだけダメージを与える。ベンチが空のときと、選んだポケモンがワザの効果を受けないときは与えない。
    let then_damage = Effect::gust_opponent(V0).and_then(Effect::Damage(DamageSpec::new(
        opponent_active(),
        Expr::Const(20),
    )));
    let user = || {
        fire()
            .attack_without_damage(&[])
            .effect(then_damage.clone())
    };
    // 入れ替えられる。
    let mut game = game_with(user(), plain(100));
    game.use_attack(0);
    let benched = game.bench(OPPONENT, 0).card();
    game.choose(benched);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(OPPONENT).card(), benched);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
    // 選んだポケモンがワザの効果を受けない。
    let mut game = game_with(user(), plain(100));
    let benched = game.bench(OPPONENT, 0).card();
    give(
        &mut game,
        benched,
        ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
    );
    game.use_attack(0);
    game.choose(benched);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));
    // ベンチが空。
    let cards = TestCatalog::new()
        .add_pokemon(USER, user())
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    let mut game = Scenario::new(cards)
        .you(Side::new().active(USER).deck([FILL]).prizes([FILL]))
        .opponent(Side::new().active(TARGET).deck([FILL]).prizes([FILL]))
        .build();
    attack_and_pass(&mut game, 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

#[test]
fn damage_dealt_before_a_failure_still_meets_on_damaged_effects() {
    // 段階 5 で「このワザは失敗」になっても、段階 4 で受けたダメージの「受けたとき」は段階 6 で
    // 照合する。照合しないと、出来事が次のワザまで残る（docs/design-effects.md 2.4）。
    let strike_back = counters_on(opponent_active(), 1);
    let target = plain(100).trigger(TriggerWhen::Damaged, strike_back);
    let user = fire().attack(&[], 30).effect(Effect::FailAttack);
    let mut game = game_with(user, target);
    attack_and_pass(&mut game, 0);
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
}

/// 公式 Q&A（ブロロロームex「スピードブレイク」）：ワザの効果で自分のバトルポケモンが場を離れ、相手の
/// バトルポケモンがきぜつしたら、自分が次のバトルポケモンを出してから、きぜつの処理をする。
#[test]
fn a_spot_emptied_by_the_effect_is_filled_before_knock_outs() {
    let user = fire().attack(&[], 100).effect(Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ]));
    let mut game = game_with(user, plain(100));
    let bench = |game: &Game, player| game.bench(player, 0).card();
    game.use_attack(0);
    let new_active = DecisionKind::NewActive {
        reason: NewActiveReason::KnockedOut,
    };
    assert_eq!(game.waiting(), (YOU, new_active));
    // 相手のポケモンは、まだトラッシュしていない。
    assert_eq!(game.id_of(game.active(OPPONENT).card()), TARGET);
    game.choose(bench(&game, YOU));
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    game.take_prize(0);
    assert_eq!(game.waiting(), (OPPONENT, new_active));
    game.choose(bench(&game, OPPONENT));
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

/// 自分のバトル場が空いて次のバトルポケモンを出しても、相手のポケモンはワザのダメージを受けて
/// きぜつしたので、そのときの効果が働く。
#[test]
fn knock_outs_by_the_attack_are_known_after_filling_an_emptied_spot() {
    let user = fire().attack(&[], 100).effect(Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ]));
    let when = TriggerWhen::KnockedOut {
        pokemon: TriggerPokemon::This,
        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
    };
    let draw = Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(1),
    };
    let mut game = game_with(user, plain(100).trigger(when, draw));
    let hand = |game: &Game| game.ids(OPPONENT, Zone::Hand).len();
    let before = hand(&game);
    game.use_attack(0);
    let _ = game.waiting();
    game.choose(game.bench(YOU, 0).card());
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(hand(&game), before + 1);
}

/// ベンチが空なら次のバトルポケモンを出せないので、きぜつの処理のあとで勝敗を判定する。
/// 相手も残り 1 匹がきぜつし、サイドが残っているので引き分け（上級ガイド p.13）。
#[test]
fn a_spot_emptied_without_a_bench_is_judged_after_knock_outs() {
    let user = fire().attack(&[], 100).effect(Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ]));
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain(100))
        .add_pokemon(FILL, plain(50).stage(Stage::Stage1))
        .build();
    let side = |active| Side::new().active(active).deck([FILL; 3]).prizes([FILL; 2]);
    let mut game = Scenario::new(cards)
        .you(side(USER))
        .opponent(side(TARGET))
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    game.take_prize(0);
    assert_eq!(
        game.state_mut().step(),
        crate::StepResult::Finished(crate::Outcome::Draw)
    );
}

/// 互換モードで選ぶポケモンがいるかを確かめるとき、変数で決まる「別の「ポケモンex」」は、いないと決めない。
#[test]
fn a_pokemon_chosen_after_another_does_not_forbid_the_attack_in_compat_mode() {
    let choose = |filter, store| Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Field(PlayerSpec::You),
        filter,
        selection: Selection::Exactly(Expr::Const(1)),
        store,
    };
    let effect = |first| {
        Effect::seq([
            choose(first, Var(0)),
            Effect::PlaceDamageCounters {
                target: Target::Chosen(Var(0)),
                count: Expr::Const(1),
            },
            choose(
                PokemonFilter::OtherWithTag(Var(0), crate::catalog::CardTag::Ex),
                Var(1),
            ),
        ])
    };
    for (first, offered) in [
        (PokemonFilter::Any, vec![0]),
        (PokemonFilter::WithTag(crate::catalog::CardTag::Ex), vec![]),
    ] {
        let user = fire().attack_without_damage(&[]).effect(effect(first));
        let cards = TestCatalog::new().add_pokemon(CardId(1), user).build();
        let side = || {
            Side::new()
                .active(CardId(1))
                .deck([CardId(1); 3])
                .prizes([CardId(1)])
        };
        let mut game = Scenario::new(cards)
            .you(side())
            .opponent(side())
            .cabt_compatible()
            .build();
        assert_eq!(game.offered_attacks(), offered, "{first:?}");
    }
}
