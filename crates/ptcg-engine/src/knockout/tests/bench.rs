//! ベンチの数を変える効果と、サイドの枚数を変えるきぜつしたときの効果のテスト。

use std::sync::Arc;

use crate::catalog::{
    AbilityLimit, CardCatalog, CardTag, ContinuousEffect, EnergyType, FieldFilter,
    KnockOutCondition, Passive, Position, Recipients, Stage, TriggerPokemon, TriggerWhen,
    UseEffect, Whose,
};
use crate::decision::{Choice, DecisionKind, NewActiveReason, Outcome};
use crate::effect::{
    CardFilter, CardSource, Cond, Destination, Effect, Expr, Flips, PlayerSpec, PokemonFilter,
    PokemonGroup, PrizeChange, Target, Var,
};
use crate::ids::{CardId, OwnerId, PlayerId};
use crate::rng::CoinFace::{Heads, Tails};
use crate::state::GameState;
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::zones::{Location, Zone};

/// HP 200。ワザは 100 ダメージ。
const ATTACKER: CardId = CardId(1);
/// HP 100。
const PLAIN: CardId = CardId(2);
/// HP 100 のテラスタル。
const TERA: CardId = CardId(3);
/// 相手のバトルポケモンがきぜつするたび、コインを投げ、オモテならサイドを 1 枚多くとる。重ならない。
const KISS: CardId = CardId(4);
/// きぜつしたとき、相手はサイドをとれない。
const DENIES: CardId = CardId(5);
/// 場にテラスタルのいるプレイヤーは、ベンチを 8 匹まで出せるスタジアム。
const WIDE: CardId = CardId(10);
/// おたがいのベンチは 3 匹まで。
const NARROW: CardId = CardId(11);
/// 何もしないスタジアム。
const EMPTY: CardId = CardId(12);
/// ワザの効果で、相手のバトルポケモンを手札にもどす。
const BOUNCER: CardId = CardId(13);
/// テラスタルで、ワザの効果で自分を山札にもどす。
const LEAVER: CardId = CardId(14);
/// 相手の「ロケット団の」ポケモンからワザのダメージを受けてきぜつしたとき、サイドを 1 枚少なくする。
const WARY: CardId = CardId(15);
/// 「ロケット団の」ポケモン。ワザは 100 ダメージ。
const ROCKET_MON: CardId = CardId(16);
/// バトルポケモンを手札にもどすグッズ。相手のものと、自分のもの。
const BOUNCE_ITEM: CardId = CardId(17);
const LEAVE_ITEM: CardId = CardId(18);
/// テラスタルで、特性で自分のバトルポケモンを手札にもどす。
const ESCAPER: CardId = CardId(19);
/// `PLAIN` から進化する、HP 200 のテラスタル。
const EVOLVED_TERA: CardId = CardId(20);

/// 自分のポケモン全員が「ポケモンのどうぐ」を 2 枚までつけられる特性を持ち、ワザの効果で自分を山札にもどす。
const ADAPTER: CardId = CardId(21);
const TOOL: CardId = CardId(22);

const ROCKET: OwnerId = OwnerId(0);

const V0: Var = Var(0);

/// `player` のバトルポケモンを `to` にもどす。
fn leaves(player: PlayerSpec, to: Destination) -> Effect {
    let target = Target::Active(player);
    Effect::seq([
        Effect::CollectPokemon { target, store: V0 },
        Effect::MoveCards { cards: V0, to },
    ])
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp).attack(&[], 100);
    let change = |change| Effect::ChangePrizes {
        target: Target::EventPokemon,
        change,
    };
    let kiss = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V0,
        },
        Effect::when(Cond::heads(V0), change(PrizeChange::More(1))),
    ]);
    let when = |pokemon| TriggerWhen::KnockedOut {
        pokemon,
        when: KnockOutCondition::Any,
    };
    let capacity = |recipients, count| {
        [Passive::new(
            recipients,
            ContinuousEffect::BenchCapacity(count),
        )]
    };
    let tera = Recipients::PlayersWith(Whose::Both, CardTag::Terastal);
    let effect_attack = |effect| {
        TestPokemon::basic(EnergyType::Colorless, 100)
            .attack_without_damage(&[])
            .effect(effect)
    };
    let wary = Passive::new(
        Recipients::This,
        ContinuousEffect::PrizesTaken {
            amount: -1,
            when: KnockOutCondition::AttackDamageFromOpponentsWithTag(CardTag::OwnedBy(ROCKET)),
        },
    );
    TestCatalog::new()
        .add_pokemon(
            BOUNCER,
            effect_attack(leaves(PlayerSpec::Opponent, Destination::Hand)),
        )
        .add_pokemon(
            LEAVER,
            effect_attack(leaves(PlayerSpec::You, Destination::DeckBottom))
                .tags([CardTag::Terastal]),
        )
        .add_pokemon(
            ADAPTER,
            effect_attack(leaves(PlayerSpec::You, Destination::DeckBottom)).ability([
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::ToolCapacity(2),
                ),
            ]),
        )
        .add_tool(TOOL, [])
        .add_pokemon(WARY, basic(100).prizes(2).ability([wary]))
        .add_pokemon(
            EVOLVED_TERA,
            basic(200)
                .evolves_from(Stage::Stage1, PLAIN)
                .tags([CardTag::Terastal]),
        )
        .add_pokemon(ROCKET_MON, basic(200).owned_by(ROCKET))
        .add_pokemon(
            ESCAPER,
            basic(100).tags([CardTag::Terastal]).activated_ability(
                "もどす",
                AbilityLimit::OncePerTurn,
                UseEffect::new(leaves(PlayerSpec::You, Destination::Hand)),
            ),
        )
        .add_item(
            BOUNCE_ITEM,
            UseEffect::new(leaves(PlayerSpec::Opponent, Destination::Hand)),
        )
        .add_item(
            LEAVE_ITEM,
            UseEffect::new(leaves(PlayerSpec::You, Destination::Hand)),
        )
        .add_pokemon(ATTACKER, basic(200))
        .add_pokemon(PLAIN, basic(100))
        .add_pokemon(TERA, basic(100).tags([CardTag::Terastal]))
        .add_pokemon(
            KISS,
            basic(100)
                .trigger(when(TriggerPokemon::Active(Whose::Opponent)), kiss)
                .triggers_once(),
        )
        .add_pokemon(
            DENIES,
            basic(100).trigger(when(TriggerPokemon::This), change(PrizeChange::NoPrizes)),
        )
        .add_stadium(WIDE, capacity(tera, 8))
        .add_stadium(NARROW, capacity(Recipients::Players(Whose::Both), 3))
        .add_stadium(EMPTY, [])
        .build()
}

fn side(active: CardId, bench: &[CardId]) -> Side {
    let side = Side::new()
        .active(active)
        .deck([PLAIN; 8])
        .prizes([PLAIN; 6]);
    bench.iter().fold(side, |side, &id| side.bench(id))
}

fn game(you: Side, opponent: Side) -> Game {
    let scenario = Scenario::new(cards()).turn(3).you(you).opponent(opponent);
    scenario.build()
}

/// 状態が壊れておらず、保存してもどせる。
fn check_saved(game: &mut Game) {
    game.decision();
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, game.catalog()).unwrap(), state);
}

fn benches(game: &Game) -> [usize; 2] {
    [YOU, OPPONENT].map(|player| game.state().zones(player).bench().len())
}

/// ゼロの大空洞：テラスタルのいるプレイヤーだけ、ベンチを 8 匹まで出せる。
#[test]
fn a_stadium_widens_the_bench_of_players_with_a_tagged_pokemon() {
    let full = [PLAIN; 5];
    let you = side(TERA, &full).hand([WIDE, PLAIN, PLAIN, PLAIN, PLAIN]);
    let mut game = game(you, side(PLAIN, &full).hand([PLAIN]));
    let playable = |game: &mut Game| {
        let decision = game.decision();
        let mut choices = decision.choices().iter();
        choices.any(|choice| matches!(choice, Choice::PlayBasic { .. }))
    };
    assert!(!playable(&mut game));
    game.play(WIDE);
    for _ in 0..3 {
        assert!(playable(&mut game));
        let card = game.in_hand(YOU, PLAIN);
        game.apply(Choice::PlayBasic { card });
    }
    assert!(!playable(&mut game));
    assert_eq!(benches(&game), [8, 5]);
    check_saved(&mut game);
    game.end_turn();
    assert!(!playable(&mut game));
}

/// スタジアムがなくなると、出していたプレイヤーから、5 匹になるまでトラッシュする。選ぶのは持ち主。
#[test]
fn losing_the_stadium_trims_both_benches_from_its_owner() {
    let wide = [PLAIN, TERA, PLAIN, PLAIN, PLAIN, PLAIN, PLAIN];
    for owner in [YOU, OPPONENT] {
        let [you, opponent] = [YOU, OPPONENT].map(|player| {
            let side = side(PLAIN, &[]).hand([EMPTY]);
            if player == owner {
                side.stadium(WIDE)
            } else {
                side
            }
        });
        let add = |side: Side| wide.iter().fold(side, |side, &id| side.bench(id));
        let mut game = game(add(you), add(opponent));
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(benches(&game), [7, 7]);
        game.play(EMPTY);
        for player in [owner, owner.opponent()] {
            for _ in 0..2 {
                check_saved(&mut game);
                let trim = DecisionKind::TrimBench { count: 2 };
                assert_eq!(game.waiting(), (player, trim));
                let last = *game.decision().choices().last().unwrap();
                game.apply(last);
            }
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(benches(&game), [5, 5]);
        // トラッシュされたのは、きぜつではない。
        assert_eq!(game.state().zones(YOU).prizes().len(), 6);
    }
}

/// テラスタルがいなくなったプレイヤーだけが減らす。きぜつしたポケモンのサイドと、次のバトルポケモンより先に行う。
#[test]
fn losing_the_tagged_pokemon_trims_before_choosing_the_new_active() {
    let opponent = side(TERA, &[PLAIN; 6]);
    let mut game = game(side(ATTACKER, &[]).stadium(WIDE), opponent);
    game.use_attack(0);
    let mut seen = Vec::new();
    for _ in 0..3 {
        let (player, kind) = game.waiting();
        seen.push((player, kind));
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    let reason = NewActiveReason::KnockedOut;
    assert_eq!(
        seen,
        [
            (OPPONENT, DecisionKind::TrimBench { count: 1 }),
            (YOU, DecisionKind::TakePrize { count: 1 }),
            (OPPONENT, DecisionKind::NewActive { reason }),
        ]
    );
}

/// `player` が 8 匹のベンチを 5 匹に減らしてから、次のバトルポケモンを出す。
fn trims_before_the_new_active(game: &mut Game, player: PlayerId) {
    let trim = DecisionKind::TrimBench { count: 3 };
    for _ in 0..3 {
        check_saved(game);
        assert_eq!(game.waiting(), (player, trim));
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    check_saved(game);
    let reason = NewActiveReason::KnockedOut;
    assert_eq!(game.waiting(), (player, DecisionKind::NewActive { reason }));
    let first = game.decision().choices()[0];
    game.apply(first);
    game.decision();
    assert_eq!(game.state().zones(player).bench().len(), 4);
}

/// ワザの効果で、ただ 1 匹のテラスタルがバトル場を離れても、次のバトルポケモンより先に減らす。
#[test]
fn an_attack_removing_the_tagged_active_trims_before_the_new_active() {
    let you = side(BOUNCER, &[]).stadium(WIDE);
    let mut bounced = game(you, side(TERA, &[PLAIN; 8]));
    bounced.use_attack(0);
    trims_before_the_new_active(&mut bounced, OPPONENT);

    let you = side(LEAVER, &[PLAIN; 8]).stadium(WIDE);
    let mut left = game(you, side(PLAIN, &[PLAIN]));
    left.use_attack(0);
    trims_before_the_new_active(&mut left, YOU);
}

/// どうぐを 2 枚つけられる特性のポケモンが、ワザの効果でバトル場を離れたときも、多いどうぐを、次のバトルポケモンを
/// 出すより先にトラッシュする。
#[test]
fn an_attack_removing_the_active_trims_tools_before_the_new_active() {
    let holding = pokemon(PLAIN).tools([TOOL, TOOL]);
    let you = side(ADAPTER, &[]).bench(holding).bench(PLAIN);
    let mut game = game(you, side(PLAIN, &[]));
    game.use_attack(0);
    check_saved(&mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TrimTools { count: 1 }));
    let first = game.decision().choices()[0];
    game.apply(first);
    let reason = NewActiveReason::KnockedOut;
    assert_eq!(game.waiting(), (YOU, DecisionKind::NewActive { reason }));
    assert_eq!(game.bench(YOU, 0).tools().len(), 1);
}

/// 退化でテラスタルがいなくなり、同時に残り HP も無くなったら、ベンチを先に減らす。退化したポケモンを
/// トラッシュすれば、きぜつしない（公式 Q&A のワザマシン デヴォリューション）。
#[test]
fn devolving_the_tagged_pokemon_trims_before_the_knock_out() {
    for discards_devolved in [true, false] {
        let opponent = side(PLAIN, &[PLAIN]).stadium(WIDE).hand([EVOLVED_TERA]);
        let mut game = game(side(PLAIN, &[]), opponent);
        game.end_turn();
        let card = game.in_hand(OPPONENT, EVOLVED_TERA);
        let target = game.bench(OPPONENT, 0).card();
        game.apply(Choice::Evolve { card, target });
        game.decision();
        for _ in 0..7 {
            let card = game.state().zones(OPPONENT).deck()[0];
            let from = Location::new(OPPONENT, Zone::Deck);
            let to = Location::new(OPPONENT, Zone::Bench);
            game.state_mut().move_card(card, from, to).unwrap();
        }
        game.end_turn();
        game.decision();
        assert_eq!(benches(&game), [0, 8]);
        let evolved = game.bench(OPPONENT, 0).card();
        game.place_damage_counters(evolved, 10);
        game.resolve(Effect::seq([
            Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Evolved,
                store: V0,
            },
            Effect::Devolve {
                target: Target::Chosen(V0),
                to: Destination::Hand,
            },
        ]));
        for _ in 0..3 {
            check_saved(&mut game);
            let trim = DecisionKind::TrimBench { count: 3 };
            assert_eq!(game.waiting(), (OPPONENT, trim));
            let choices = game.decision().choices().to_vec();
            let choice = if discards_devolved {
                choices.first()
            } else {
                choices.last()
            };
            game.apply(*choice.unwrap());
        }
        let next = if discards_devolved {
            (YOU, DecisionKind::MainAction)
        } else {
            (YOU, DecisionKind::TakePrize { count: 1 })
        };
        assert_eq!(game.waiting(), next);
    }
}

/// トレーナーズや特性でバトル場が空いたときも、同じ順に行う。
#[test]
fn an_item_or_ability_removing_the_tagged_active_trims_before_the_new_active() {
    let you = side(PLAIN, &[]).stadium(WIDE).hand([BOUNCE_ITEM]);
    let mut bounced = game(you, side(TERA, &[PLAIN; 8]));
    bounced.play(BOUNCE_ITEM);
    trims_before_the_new_active(&mut bounced, OPPONENT);

    let you = side(TERA, &[PLAIN; 8]).stadium(WIDE).hand([LEAVE_ITEM]);
    let mut left = game(you, side(PLAIN, &[]));
    left.play(LEAVE_ITEM);
    trims_before_the_new_active(&mut left, YOU);

    let you = side(ESCAPER, &[PLAIN; 8]).stadium(WIDE);
    let mut escaped = game(you, side(PLAIN, &[]));
    let choices = escaped.decision().choices().to_vec();
    let mut choices = choices.into_iter();
    let ability = choices.find(|choice| matches!(choice, Choice::UseAbility { .. }));
    escaped.apply(ability.unwrap());
    trims_before_the_new_active(&mut escaped, YOU);
}

/// 「ロケット団の」ポケモンできぜつさせたことは、保存してもどしても残る。
#[test]
fn the_owner_of_the_attacker_survives_saving() {
    for (attacker, prizes) in [(ROCKET_MON, 1), (ATTACKER, 2)] {
        let opponent = side(WARY, &[PLAIN]);
        let mut game = game(side(attacker, &[]), opponent);
        game.use_attack(0);
        check_saved(&mut game);
        let take = DecisionKind::TakePrize { count: prizes };
        assert_eq!(game.waiting(), (YOU, take));
    }
}

/// 残り HP の無いポケモンがいても、先にベンチを減らす。きぜつの処理はそのあと。
#[test]
fn the_bench_is_trimmed_before_knocked_out_pokemon_leave() {
    let you = side(ATTACKER, &[]).stadium(WIDE);
    let mut game = game(you, side(PLAIN, &[TERA, PLAIN, PLAIN, PLAIN, PLAIN, PLAIN]));
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Stadium,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
        Effect::PlaceDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Const(10),
        },
    ]));
    check_saved(&mut game);
    let trim = DecisionKind::TrimBench { count: 1 };
    assert_eq!(game.waiting(), (OPPONENT, trim));
    assert_eq!(game.active(OPPONENT).damage_counters().0, 10);
    let first = game.decision().choices()[0];
    game.apply(first);
    let take = DecisionKind::TakePrize { count: 1 };
    assert_eq!(game.waiting(), (YOU, take));
}

/// 少ない数を優先する。
#[test]
fn the_smallest_capacity_wins() {
    let mut game = game(
        side(TERA, &[PLAIN; 5]).hand([NARROW]),
        side(PLAIN, &[PLAIN; 2]),
    );
    game.play(NARROW);
    let trim = DecisionKind::TrimBench { count: 2 };
    assert_eq!(game.waiting(), (YOU, trim));
}

/// ワンダーキッス：何匹いてもコインは 1 回。ベンチのきぜつでは働かない。
#[test]
fn an_ability_that_does_not_stack_works_once_for_each_knock_out() {
    for (coin, prizes) in [(Heads, 2), (Tails, 1)] {
        let you = side(ATTACKER, &[KISS, KISS]);
        let scenario = Scenario::new(cards()).turn(3).you(you);
        let mut game = scenario
            .opponent(side(PLAIN, &[PLAIN]))
            .coins([coin])
            .build();
        game.use_attack(0);
        let take = DecisionKind::TakePrize { count: prizes };
        assert_eq!(game.waiting(), (YOU, take));
        assert_eq!(game.coins_left(), 0);
    }
    let mut game = game(side(ATTACKER, &[KISS]), side(PLAIN, &[PLAIN]));
    let benched = game.bench(OPPONENT, 0).card();
    game.place_damage_counters(benched, 10);
    game.resolve(Effect::seq([]));
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
}

/// サイドをとれないきぜつでは、多くとる効果も働かない。どちらを先に行っても同じ。
#[test]
fn no_prizes_wins_over_more_prizes() {
    for first in [0, 1] {
        let you = side(ATTACKER, &[KISS]);
        let scenario = Scenario::new(cards()).turn(3).you(you);
        let mut game = scenario
            .opponent(side(DENIES, &[PLAIN]))
            .coins([Heads])
            .build();
        game.use_attack(0);
        let order = game.decision();
        assert!(matches!(order.kind(), DecisionKind::TriggerOrder { .. }));
        game.apply(order.choices()[first]);
        let reason = NewActiveReason::KnockedOut;
        assert_eq!(
            game.waiting(),
            (OPPONENT, DecisionKind::NewActive { reason })
        );
        assert_eq!(game.state().zones(YOU).prizes().len(), 6);
    }
}

/// 効果でサイドをとる。とったあとの命令は続けて行い、最後の 1 枚なら勝つ。
#[test]
fn an_effect_can_take_prizes() {
    let take = |count| {
        Effect::seq([
            Effect::TakePrizes {
                player: PlayerSpec::You,
                count,
            },
            Effect::PlaceDamageCounters {
                target: Target::This,
                count: Expr::Const(1),
            },
        ])
    };
    let mut resolved = game(side(ATTACKER, &[]), side(PLAIN, &[]));
    resolved.resolve(take(2));
    check_saved(&mut resolved);
    assert_eq!(
        resolved.waiting(),
        (YOU, DecisionKind::TakePrize { count: 2 })
    );
    resolved.take_prize(5);
    resolved.take_prize(0);
    assert_eq!(resolved.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(resolved.ids(YOU, Zone::Hand), [PLAIN; 2]);
    assert_eq!(resolved.damage_counters(YOU).0, 1);

    let last = Side::new().active(pokemon(ATTACKER)).prizes([PLAIN]);
    let mut won = game(last, side(PLAIN, &[]));
    won.resolve(take(3));
    assert_eq!(won.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    won.take_prize(0);
    assert_eq!(won.outcome(), Outcome::Win(YOU));
}
