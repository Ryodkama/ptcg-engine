//! 効果できぜつさせること、自身をきぜつさせる特性、サイドを多くとる効果、きぜつの記録を使う条件の
//! テスト。カードは架空のもの。

use std::sync::Arc;

use crate::applied::Duration;
use crate::catalog::{
    AbilityLimit, CardCatalog, CardTag, ContinuousEffect, DamageCondition, EnergyType, FieldFilter,
    KnockOutCondition, Passive, Position, PrizeSource, Recipients, Stage, Trigger, TriggerPokemon,
    TriggerWhen, UseCost, UseEffect, Whose,
};
use crate::condition::SpecialCondition;
use crate::damage::{DamageCounters, DamageSpec};
use crate::decision::{Choice, DecisionKind, NewActiveReason};
use crate::effect::{
    CardFilter, CardSource, CardZone, Cond, Destination, Effect, Expr, Flips, PlayerSpec,
    PokemonFilter, PokemonGroup, Selection, SwitchReceiver, Target, Var,
};
use crate::ids::{AbilityIndex, CardId, PlayerId};
use crate::rng::{CoinFace, GameRng};
use crate::testing::{
    Checked, Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, check_information_set,
    pokemon,
};
use crate::zones::Zone;

/// HP 200 のたねポケモン。ワザは [`attacks`] の順。
const ATTACKER: CardId = CardId(1);
/// HP 60。ワザは無い。
const PLAIN: CardId = CardId(2);
/// HP 60 の闘ポケモン。
const FIGHTER: CardId = CardId(3);
/// HP 60、サイド 2 枚の 1 進化。
const EVOLVED_EX: CardId = CardId(4);
/// HP 60。ワザのダメージを受けてきぜつしたときの効果をすべて持つ：とられるサイドが 1 枚減り、手札に
/// もどり、相手のバトルポケモンにダメカンを 2 個のせる。HP がまんたんなら残り HP 10 で残る。
const ONLY_BY_DAMAGE: CardId = CardId(5);
/// HP 60。ワザの効果を受けない。
const SHIELDED: CardId = CardId(6);
/// HP 60。使ったなら自身をきぜつさせ、トラッシュのエネルギーを 1 枚、自分のポケモンにつける。
const BOMB: CardId = CardId(7);
/// HP 60。自身をきぜつさせる効果の特性をなくす。
const DAMP: CardId = CardId(8);
/// HP 60。山札を 1 枚引く特性。
const DRAWER: CardId = CardId(9);
/// HP 60。バトル場でワザのダメージを受けてきぜつしたとき、ワザを使ったポケモンをきぜつさせる。
const REVENGE: CardId = CardId(10);
/// HP 60。きぜつしても、相手はサイドをとれない。
const NO_PRIZES: CardId = CardId(11);
/// HP 200。たねポケモンをワザのダメージできぜつさせると、サイドを 1 枚多くとる。
const GREEDY: CardId = CardId(12);
/// 番の間、自分のポケモンが相手のバトルポケモンをワザのダメージできぜつさせると、サイドを 1 枚多くとる。
const BRIAR: CardId = CardId(13);
/// おたがいのポケモンの最大 HP が 30 小さくなるスタジアム。
const SHRINK: CardId = CardId(14);
/// ワザは、相手のバトルポケモンにダメカンを 6 個のせてからと、60 ダメージのあとにスタジアムをトラッシュ
/// してから、「このワザのダメージで、相手のポケモンがきぜつしたなら」を判定し、自分にダメカンを 1 個のせる。
const CHECKER: CardId = CardId(15);
/// HP 60 の闘ポケモン。特性で炎タイプにもなる。
const TWO_TYPES: CardId = CardId(16);
const ENERGY: CardId = CardId(21);

const V0: Var = Var(0);
const V1: Var = Var(1);

/// [`ATTACKER`] のワザ。
const KNOCK_OUT: u8 = 0;
const HIT_60: u8 = 1;
const KNOCK_OUT_LATER: u8 = 2;
const HIT_BENCH: u8 = 3;
const COUNTERS: u8 = 4;
const HIT_AND_SWITCH: u8 = 5;
const HIT_FOR_MORE: u8 = 6;

const BY_DAMAGE: KnockOutCondition =
    KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);

fn knock_out_active() -> Effect {
    Effect::KnockOut {
        target: Target::Active(PlayerSpec::Opponent),
    }
}

/// ワザのダメージのあとの、「このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを1枚多くとる」。
fn one_more_prize() -> Effect {
    Effect::when(
        Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
        Effect::ApplyContinuousToPlayer {
            player: PlayerSpec::You,
            recipients: Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
            effect: ContinuousEffect::PrizesTaken {
                amount: 1,
                when: BY_DAMAGE,
            },
            duration: Duration::ThisTurn,
            per: None,
        },
    )
}

fn attacker() -> TestPokemon {
    let bench = Target::Bench(PlayerSpec::Opponent);
    TestPokemon::basic(EnergyType::Colorless, 200)
        .attack_without_damage(&[])
        .effect(knock_out_active().and_then(Effect::Damage(DamageSpec::new(
            Target::This,
            Expr::Const(50),
        ))))
        .attack(&[], 60)
        .attack_without_damage(&[])
        .effect(Effect::Listen {
            target: Target::Active(PlayerSpec::Opponent),
            trigger: Box::new(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Opponent),
                effect: Effect::KnockOut {
                    target: Target::This,
                },
            }),
            duration: Duration::OpponentsNextTurn,
        })
        .attack_without_damage(&[])
        .damage([DamageSpec::new(bench, Expr::Const(60))])
        .attack_without_damage(&[])
        .effect(Effect::PlaceDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Const(6),
        })
        .attack(&[], 60)
        .effect(Effect::switch_opponent_active(V0))
        .attack(&[], 60)
        .effect(one_more_prize())
}

/// 「このワザのダメージで、相手のポケモンがきぜつしたなら」、自分にダメカンを 1 個のせる。
fn mark_if_knocked_out() -> Effect {
    Effect::when(
        Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
        Effect::PlaceDamageCounters {
            target: Target::This,
            count: Expr::Const(1),
        },
    )
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp);
    let attach = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::BasicEnergy,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
        Effect::AttachEnergy {
            cards: V0,
            to: Target::Chosen(V1),
        },
    ]);
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    TestCatalog::new()
        .add_pokemon(ATTACKER, attacker())
        .add_pokemon(PLAIN, basic(60))
        .add_pokemon(FIGHTER, TestPokemon::basic(EnergyType::Fighting, 60))
        .add_pokemon(
            TWO_TYPES,
            TestPokemon::basic(EnergyType::Fighting, 60)
                .ability([this(ContinuousEffect::AddType(EnergyType::Fire))]),
        )
        .add_pokemon(
            EVOLVED_EX,
            basic(60)
                .evolves_from(Stage::Stage1, PLAIN)
                .prizes(2)
                .tags([CardTag::Ex, CardTag::RuleBox]),
        )
        .add_pokemon(
            ONLY_BY_DAMAGE,
            basic(60)
                .ability([
                    this(ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: BY_DAMAGE,
                    }),
                    this(ContinuousEffect::KnockedOutToHand(BY_DAMAGE)),
                    this(ContinuousEffect::SurviveAttack {
                        full_hp: true,
                        when: DamageCondition::OpponentsPokemon,
                    }),
                ])
                .trigger(
                    TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: BY_DAMAGE,
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: Expr::Const(2),
                    },
                ),
        )
        .add_pokemon(
            SHIELDED,
            basic(60).ability([this(ContinuousEffect::NoAttackEffects(
                DamageCondition::OpponentsPokemon,
            ))]),
        )
        .add_pokemon(
            BOMB,
            basic(60).activated_ability(
                "ばくはつ",
                AbilityLimit::OncePerTurn,
                UseEffect::new(attach).cost(UseCost::KnockOutThis),
            ),
        )
        .add_pokemon(
            DAMP,
            basic(60).ability([Passive::new(
                everyone,
                ContinuousEffect::NegateSelfKnockOutAbilities,
            )]),
        )
        .add_pokemon(
            DRAWER,
            basic(60).activated_ability(
                "ドロー",
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Const(1),
                }),
            ),
        )
        .add_pokemon(
            REVENGE,
            basic(60).trigger(
                TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(Expr::Const(1)),
                        store: V0,
                    },
                    Effect::when(
                        Cond::heads(V0),
                        Effect::KnockOut {
                            target: Target::AttackUser,
                        },
                    ),
                ]),
            ),
        )
        .add_pokemon(
            NO_PRIZES,
            basic(60).ability([this(ContinuousEffect::NoPrizesTaken(BY_DAMAGE))]),
        )
        .add_pokemon(
            GREEDY,
            basic(200)
                .attack(&[], 60)
                .attack_without_damage(&[])
                .effect(knock_out_active())
                .attack_without_damage(&[])
                .damage([DamageSpec::new(
                    Target::Bench(PlayerSpec::You),
                    Expr::Const(60),
                )])
                .ability([this(ContinuousEffect::MorePrizes {
                    count: 1,
                    from: PrizeSource::OfStage(Stage::Basic),
                })]),
        )
        .add_pokemon(
            CHECKER,
            basic(200)
                .attack_without_damage(&[])
                .effect(Effect::seq([
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: Expr::Const(6),
                    },
                    mark_if_knocked_out(),
                ]))
                .attack(&[], 60)
                .effect(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                        store: V0,
                    },
                    Effect::MoveCards {
                        cards: V0,
                        to: Destination::Discard,
                    },
                    mark_if_knocked_out(),
                ])),
        )
        .add_stadium(
            SHRINK,
            [Passive::new(everyone, ContinuousEffect::MaxHp(-30))],
        )
        .add_supporter(
            BRIAR,
            UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: own,
                effect: ContinuousEffect::MorePrizes {
                    count: 1,
                    from: PrizeSource::Active,
                },
                duration: Duration::ThisTurn,
                per: None,
            }),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .build()
}

/// プレイヤー 0 の番の行動を待つところから始める。サイドはどちらも 6 枚。
fn scenario(you: Side, opponent: Side) -> Scenario {
    Scenario::new(cards())
        .you(you.prizes([PLAIN; 6]).deck([PLAIN; 9]))
        .opponent(opponent.prizes([PLAIN; 6]).deck([PLAIN; 9]))
}

fn game(you: Side, opponent: Side) -> Game {
    scenario(you, opponent).build()
}

/// `player` がサイドを `count` 枚とる。
fn takes(game: &mut Game, player: PlayerId, count: u8) {
    for _ in 0..count {
        assert_eq!(game.waiting(), (player, DecisionKind::TakePrize { count }));
        game.take_prize(0);
    }
}

/// `player` がきぜつのあとのバトルポケモンに、ベンチの最初のポケモンを出す。
fn promotes(game: &mut Game, player: PlayerId) {
    let reason = NewActiveReason::KnockedOut;
    assert_eq!(game.waiting(), (player, DecisionKind::NewActive { reason }));
    let card = game.bench(player, 0).card();
    game.choose(card);
}

/// 相手の番を、何もせずに終える。
fn opponent_passes(game: &mut Game) {
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

/// 公式 Q&A のメガアブソルex「デスピリオド」とゲンガー「むげんのかげ」、メガダークライex「アビスアイ」、
/// トドロクツキex「くるいえぐる」とレガシーエネルギー、がんばりハート：ワザの効果によるきぜつでは、
/// 「ワザのダメージを受けてきぜつしたとき」の効果も、残り HP 10 で残る効果も働かない。サイドはとられる。
#[test]
fn a_knock_out_by_an_effect_is_not_by_damage() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(ONLY_BY_DAMAGE).bench(PLAIN),
    );
    game.use_attack(KNOCK_OUT);
    takes(&mut game, YOU, 1);
    promotes(&mut game, OPPONENT);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ONLY_BY_DAMAGE]);
    // 「その後」の 50 ダメージだけで、きぜつしたときの効果のダメカンはのらない。
    assert_eq!(game.damage_counters(YOU), DamageCounters(5));
}

/// サイドはカードの枚数だけとる。
#[test]
fn a_knock_out_by_an_effect_gives_the_printed_prizes() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(EVOLVED_EX).bench(PLAIN),
    );
    game.use_attack(KNOCK_OUT);
    takes(&mut game, YOU, 2);
}

/// 公式 Q&A のトドロクツキex とミストエネルギー、リククラゲex：ワザの効果を受けないポケモンはきぜつせず、
/// 「その後」のダメージも受けない。
#[test]
fn a_pokemon_that_takes_no_attack_effects_is_not_knocked_out() {
    let mut game = game(Side::new().active(ATTACKER), Side::new().active(SHIELDED));
    game.use_attack(KNOCK_OUT);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.id_of(game.active(OPPONENT).card()), SHIELDED);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

const USE_ABILITY: AbilityIndex = AbilityIndex(0);

fn use_ability(game: &Game, bench: usize) -> Choice {
    Choice::UseAbility {
        pokemon: game.bench(YOU, bench).card(),
        ability: USE_ABILITY,
    }
}

/// 公式 Q&A のレアコイル「かじょうほうでん」：きぜつの処理より先に特性の効果を行い、特性を使った
/// ポケモン自身にもつけられる。
#[test]
fn a_pokemon_that_knocks_itself_out_leaves_after_the_effect() {
    let mut game = game(
        Side::new().active(ATTACKER).bench(BOMB).discard([ENERGY]),
        Side::new().active(PLAIN),
    );
    let bomb = game.bench(YOU, 0).card();
    game.apply(use_ability(&game, 0));
    let energy = game.state().zones(YOU).discard()[0];
    game.choose(energy);
    assert!(game.bench(YOU, 0).is_knocked_out_by_effect());
    game.choose(bomb);
    takes(&mut game, OPPONENT, 1);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.state().zones(YOU).bench().len(), 0);
    assert_eq!(game.ids(YOU, Zone::Discard), [BOMB, ENERGY]);
}

/// 公式 Q&A のレアコイル（トラッシュに基本エネルギーが無い）、フォレトスex（山札が無い）：効果で何も
/// 変わらなければ、きぜつするだけのためには使えない。
#[test]
fn an_ability_is_not_usable_only_to_knock_itself_out() {
    let mut game = game(
        Side::new().active(ATTACKER).bench(BOMB),
        Side::new().active(PLAIN),
    );
    let choice = use_ability(&game, 0);
    assert!(!game.offers(choice));
}

/// 公式 Q&A のコダック「しめりけ」とレアコイル、サマヨール：どちらの場にいても、自身をきぜつさせる効果の
/// 特性はなくなる。ほかの特性は残る。
#[test]
fn abilities_that_knock_themselves_out_can_be_negated() {
    for damp in [YOU, OPPONENT] {
        let you = Side::new()
            .active(ATTACKER)
            .bench(BOMB)
            .bench(DRAWER)
            .discard([ENERGY]);
        let (you, opponent) = if damp == YOU {
            (you.bench(DAMP), Side::new().active(PLAIN))
        } else {
            (you, Side::new().active(DAMP))
        };
        let mut game = game(you, opponent);
        let (bomb, drawer) = (use_ability(&game, 0), use_ability(&game, 1));
        assert!(!game.offers(bomb), "{damp:?}");
        assert!(game.offers(drawer), "{damp:?}");
    }
}

/// 公式 Q&A のマタドガス「もろともボム」：同時にきぜつしたことになり、次の番を行うプレイヤーから
/// サイドをとり、バトルポケモンを出す。
#[test]
fn a_knocked_out_pokemon_can_take_the_attacker_with_it() {
    let sides = || {
        (
            Side::new().active(ATTACKER).bench(PLAIN),
            Side::new().active(REVENGE).bench(PLAIN),
        )
    };
    let (you, opponent) = sides();
    let mut game = scenario(you, opponent).coins([CoinFace::Heads]).build();
    game.use_attack(HIT_60);
    takes(&mut game, OPPONENT, 1);
    takes(&mut game, YOU, 1);
    promotes(&mut game, OPPONENT);
    promotes(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Discard), [ATTACKER]);

    let (you, opponent) = sides();
    let mut game = scenario(you, opponent).coins([CoinFace::Tails]).build();
    game.use_attack(HIT_60);
    takes(&mut game, YOU, 1);
    assert_eq!(game.id_of(game.active(YOU).card()), ATTACKER);
}

/// 「バトル場で」は、ダメージを受けたときの場所で決める。公式 Q&A のマタドガスと「マジックウィップ」：
/// ワザの効果でベンチにもどっていても働く。ベンチでダメージを受けてきぜつしたときは働かない。
#[test]
fn in_the_active_spot_is_decided_when_damaged() {
    let you = || Side::new().active(ATTACKER).bench(PLAIN);
    let mut switched = scenario(you(), Side::new().active(REVENGE).bench(FIGHTER))
        .coins([CoinFace::Heads])
        .build();
    switched.use_attack(HIT_AND_SWITCH);
    let fighter = switched.bench(OPPONENT, 0).card();
    switched.choose(fighter);
    switched.decision();
    assert_eq!(switched.coins_left(), 0);

    let mut benched = scenario(you(), Side::new().active(FIGHTER).bench(REVENGE))
        .coins([CoinFace::Heads])
        .build();
    benched.use_attack(HIT_BENCH);
    takes(&mut benched, YOU, 1);
    assert_eq!(benched.coins_left(), 1);
}

/// 「次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。」。公式 Q&A のオトスパス
/// 「じわじわおとす」：ベンチにもどれば、効果はなくなる。
#[test]
fn a_knock_out_can_wait_for_the_end_of_the_next_turn() {
    let sides = |active| Side::new().active(active).bench(FIGHTER);
    let mut stays = game(Side::new().active(ATTACKER), sides(PLAIN));
    stays.use_attack(KNOCK_OUT_LATER);
    assert_eq!(stays.waiting(), (OPPONENT, DecisionKind::MainAction));
    stays.end_turn();
    takes(&mut stays, YOU, 1);
    promotes(&mut stays, OPPONENT);
    assert_eq!(stays.waiting(), (YOU, DecisionKind::MainAction));

    let mut returned = game(
        Side::new().active(ATTACKER),
        Side::new()
            .active(pokemon(PLAIN).energies([ENERGY]))
            .bench(FIGHTER),
    );
    returned.use_attack(KNOCK_OUT_LATER);
    returned.decision();
    let bench = returned.bench(OPPONENT, 0).card();
    returned.state_mut().switch_active(OPPONENT, bench).unwrap();
    returned.end_turn();
    assert_eq!(returned.waiting(), (YOU, DecisionKind::MainAction));
}

/// 「このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを1枚多くとる。」。公式 Q&A の
/// テツノカイナex「ごっつあんプリファイ」：サイドをとれないポケモンからは 1 枚もとらない。きぜつしなければ、
/// 続くポケモンチェックでのきぜつにも働かない。
#[test]
fn an_attack_can_take_one_more_prize() {
    for (active, count) in [(PLAIN, 2), (EVOLVED_EX, 3)] {
        let opponent = Side::new().active(active).bench(PLAIN);
        let mut game = game(Side::new().active(ATTACKER), opponent);
        game.use_attack(HIT_FOR_MORE);
        takes(&mut game, YOU, count);
    }
    let opponent = Side::new().active(NO_PRIZES).bench(PLAIN);
    let mut none = game(Side::new().active(ATTACKER), opponent);
    none.use_attack(HIT_FOR_MORE);
    promotes(&mut none, OPPONENT);

    let burned = pokemon(ATTACKER)
        .counters(13)
        .condition(SpecialCondition::Poisoned);
    let opponent = Side::new().active(burned).bench(PLAIN);
    let mut later = game(Side::new().active(ATTACKER), opponent);
    later.use_attack(HIT_FOR_MORE);
    takes(&mut later, YOU, 1);
}

/// 「このワザのダメージで」は、ワザの効果でのせたダメカンによるきぜつを含まない。効果でスタジアムが
/// なくなり、残り HP ができれば、きぜつしていない（公式 Q&A のトドロクツキex「カラミティストーム」と
/// グラビティーマウンテン）。
#[test]
fn knocked_out_by_this_attack_means_by_its_damage() {
    for (attack, hurt, stadium, holds) in [
        (0, 0, false, false),
        (1, 0, false, true),
        (1, 0, true, true),
        (1, 11, true, false),
    ] {
        let active = if hurt > 0 { ATTACKER } else { PLAIN };
        let you = Side::new().active(CHECKER);
        let you = if stadium { you.stadium(SHRINK) } else { you };
        let opponent = Side::new()
            .active(pokemon(active).counters(hurt))
            .bench(PLAIN);
        let mut game = game(you, opponent);
        game.use_attack(attack);
        game.decision();
        let expected = DamageCounters(u16::from(holds));
        assert_eq!(game.damage_counters(YOU), expected, "{attack} {hurt}");
    }
}

/// 公式 Q&A のサザンドラex「グリードイーター」：このポケモンのワザのダメージで、たねポケモンが
/// きぜつしたときだけ 1 枚多くとる。効果でのきぜつには働かない。
#[test]
fn an_ability_can_take_more_prizes_for_a_basic_pokemon() {
    for (attack, active, count) in [(0, PLAIN, 2), (0, EVOLVED_EX, 2), (1, PLAIN, 1)] {
        let mut game = game(
            Side::new().active(GREEDY),
            Side::new().active(active).bench(PLAIN),
        );
        game.use_attack(attack);
        takes(&mut game, YOU, count);
    }
}

/// 自分のたねポケモンをきぜつさせても、相手がとるサイドは増えない。
#[test]
fn more_prizes_are_not_taken_for_ones_own_pokemon() {
    let mut game = game(
        Side::new().active(GREEDY).bench(PLAIN),
        Side::new().active(ATTACKER),
    );
    game.use_attack(2);
    takes(&mut game, OPPONENT, 1);
}

/// 公式 Q&A のブライア：ワザのダメージで相手のバトルポケモンがきぜつしたときだけ。ダメカンをのせた
/// ときと、ベンチポケモンがきぜつしたときは働かない。
#[test]
fn a_supporter_can_take_more_prizes_for_the_active_pokemon() {
    for (attack, count) in [(HIT_60, 2), (COUNTERS, 1), (HIT_BENCH, 1)] {
        let mut game = game(
            Side::new().active(ATTACKER).hand([BRIAR]),
            Side::new().active(PLAIN).bench(FIGHTER),
        );
        game.play(BRIAR);
        game.use_attack(attack);
        takes(&mut game, YOU, count);
    }
}

/// 相手の番に `attack` を使わせ、自分のポケモンがきぜつしたあとの、自分の番で `cond` を満たすか。
fn holds_after(attack: u8, you: Side, cond: Cond) -> bool {
    let mut game = scenario(
        you.bench(PLAIN).bench(ATTACKER),
        Side::new().active(ATTACKER),
    )
    .build();
    game.end_turn();
    game.use_attack(attack);
    loop {
        match game.waiting() {
            (_, DecisionKind::TakePrize { .. }) => game.take_prize(0),
            (YOU, DecisionKind::NewActive { .. }) => promotes(&mut game, YOU),
            (YOU, DecisionKind::MainAction) => break,
            other => panic!("{other:?}"),
        }
    }
    let counters = Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(1),
    };
    let before = game.damage_counters(OPPONENT);
    game.resolve(Effect::when(cond, counters));
    game.decision();
    game.damage_counters(OPPONENT) != before
}

fn knocked_out(filter: PokemonFilter, when: KnockOutCondition) -> Cond {
    Cond::KnockedOutLastTurnWhere {
        player: PlayerSpec::You,
        pokemon: filter,
        when,
    }
}

/// 公式 Q&A のルカリオ「アベンジナックル」、テラキオン「かたきうち」：ワザのダメージでのきぜつだけを数え、
/// ベンチでもよい。どのポケモンだったかは、きぜつしたときのタイプで決める。
#[test]
fn the_last_turns_knock_outs_remember_how_and_who() {
    let fighting = PokemonFilter::OfType(EnergyType::Fighting);
    let active = |id| Side::new().active(id);
    let any = PokemonFilter::Any;
    assert!(holds_after(
        HIT_60,
        active(FIGHTER),
        knocked_out(any, BY_DAMAGE)
    ));
    assert!(holds_after(
        HIT_60,
        active(FIGHTER),
        knocked_out(fighting, BY_DAMAGE)
    ));
    assert!(!holds_after(
        HIT_60,
        active(PLAIN),
        knocked_out(fighting, BY_DAMAGE)
    ));
    assert!(holds_after(
        HIT_BENCH,
        active(ATTACKER).bench(FIGHTER),
        knocked_out(fighting, BY_DAMAGE)
    ));
    // ダメカンと、ワザの効果でのきぜつ。
    for attack in [COUNTERS, KNOCK_OUT] {
        let by = |when| holds_after(attack, active(FIGHTER), knocked_out(fighting, when));
        assert!(!by(BY_DAMAGE), "{attack}");
        assert!(by(KnockOutCondition::Any), "{attack}");
    }
}

/// 進化ポケモンは、きぜつしたときのいちばん上のカードで決める。
#[test]
fn an_evolved_pokemon_is_remembered_as_it_was() {
    let of = |stage| knocked_out(PokemonFilter::OfStage(stage), BY_DAMAGE);
    let ex = knocked_out(PokemonFilter::WithTag(CardTag::Ex), BY_DAMAGE);
    let active = || Side::new().active(EVOLVED_EX);
    assert!(holds_after(HIT_60, active(), of(Stage::Stage1)));
    assert!(!holds_after(HIT_60, active(), of(Stage::Basic)));
    assert!(holds_after(HIT_60, active(), ex));
}

/// 公式 Q&A のルカリオ、テラキオン：ポケモンチェックでのきぜつは、前の相手の番に数えない。前の自分の番の
/// きぜつも、相手の番のことではない。
#[test]
fn knock_outs_in_a_checkup_or_an_earlier_turn_do_not_count() {
    let poisoned = pokemon(FIGHTER)
        .counters(4)
        .condition(SpecialCondition::Poisoned);
    let mut game = scenario(
        Side::new().active(poisoned).bench(ATTACKER),
        Side::new().active(PLAIN),
    )
    .build();
    // 自分の番のあとに 1 個、相手の番のあとに 1 個のり、HP 60 のポケモンがきぜつする。
    game.end_turn();
    game.end_turn();
    takes(&mut game, OPPONENT, 1);
    promotes(&mut game, YOU);
    let counters = |cond| {
        Effect::when(
            cond,
            Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Const(1),
            },
        )
    };
    let any = || knocked_out(PokemonFilter::Any, KnockOutCondition::Any);
    game.resolve(counters(any()));
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));

    // 自分の番に自分で起こしたきぜつは、次の自分の番では 2 つ前の番のこと。
    let mut game = scenario(
        Side::new().active(ATTACKER).bench(BOMB).discard([ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    game.apply(use_ability(&game, 0));
    let energy = game.state().zones(YOU).discard()[0];
    game.choose(energy);
    let active = game.active(YOU).card();
    game.choose(active);
    takes(&mut game, OPPONENT, 1);
    game.end_turn();
    opponent_passes(&mut game);
    game.resolve(counters(any()));
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// きぜつを待っているポケモンがいる間も、状態を保存して復元できる。
#[test]
fn a_waiting_knock_out_survives_saving() {
    let mut game = game(
        Side::new().active(ATTACKER).bench(BOMB).discard([ENERGY]),
        Side::new().active(PLAIN),
    );
    game.apply(use_ability(&game, 0));
    game.decision();
    let saved = serde_json::to_string(game.state()).unwrap();
    let mut deserializer = serde_json::Deserializer::from_str(&saved);
    let restored = crate::state::GameState::restore(&mut deserializer, game.catalog()).unwrap();
    assert!(restored.zones(YOU).bench()[0].is_knocked_out_by_effect());
    assert_eq!(&restored, game.state());
}

/// 入れ替えたあとも、きぜつを待っているポケモンはきぜつする。
#[test]
fn a_waiting_knock_out_follows_the_pokemon() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(PLAIN).bench(FIGHTER),
    );
    game.resolve(Effect::seq([
        knock_out_active(),
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::Switch {
            player: PlayerSpec::Opponent,
            with: V0,
            receiver: SwitchReceiver::Benched,
        },
    ]));
    let fighter = game.bench(OPPONENT, 0).card();
    game.decision();
    game.choose(fighter);
    takes(&mut game, YOU, 1);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [PLAIN]);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), FIGHTER);
}

/// 2 つのタイプを持つポケモンのきぜつは、どちらのタイプのポケモンのきぜつとしても数える。
#[test]
fn a_knock_out_remembers_every_type() {
    let both = [EnergyType::Fighting, EnergyType::Fire];
    for energy_type in both {
        let cond = knocked_out(PokemonFilter::OfType(energy_type), BY_DAMAGE);
        assert!(holds_after(HIT_60, Side::new().active(TWO_TYPES), cond));
    }
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(TWO_TYPES).bench(PLAIN),
    );
    game.use_attack(HIT_60);
    takes(&mut game, YOU, 1);
    promotes(&mut game, OPPONENT);
    game.decision();
    let view = game.state().observe(YOU);
    assert_eq!(view.player(OPPONENT).knock_outs()[0].types(), both);
}

/// 前の番のきぜつ、この番に使ったトレーナーズ、きぜつを待っているポケモンは、両者の観測に出る。
#[test]
fn what_decides_conditions_is_observed() {
    let views = |game: &Game| PlayerId::ALL.map(|viewer| game.state().observe(viewer));
    let mut hit = game(
        Side::new().active(ATTACKER).hand([BRIAR]),
        Side::new()
            .active(FIGHTER)
            .bench(EVOLVED_EX)
            .bench(ATTACKER),
    );
    hit.play(BRIAR);
    hit.decision();
    for view in views(&hit) {
        assert_eq!(view.player(YOU).played(), [BRIAR]);
        assert!(view.player(OPPONENT).played().is_empty());
        assert!(view.player(OPPONENT).knock_outs().is_empty());
    }
    let turn = hit.state().turn().unwrap().number();
    hit.use_attack(HIT_60);
    takes(&mut hit, YOU, 2);
    promotes(&mut hit, OPPONENT);
    hit.decision();
    for view in views(&hit) {
        assert!(view.player(YOU).played().is_empty());
        assert!(view.player(YOU).knock_outs().is_empty());
        let [knock_out] = view.player(OPPONENT).knock_outs() else {
            panic!("きぜつが 1 つではない");
        };
        assert_eq!((knock_out.turn(), knock_out.card()), (turn, FIGHTER));
        assert_eq!(knock_out.types(), [EnergyType::Fighting]);
        assert!(knock_out.by_attack_damage());
    }
    hit.end_turn();
    hit.decision();
    for view in views(&hit) {
        assert!(view.player(OPPONENT).knock_outs().is_empty());
    }

    let mut bomb = game(
        Side::new().active(ATTACKER).bench(BOMB).discard([ENERGY]),
        Side::new().active(PLAIN),
    );
    bomb.apply(use_ability(&bomb, 0));
    bomb.decision();
    for view in views(&bomb) {
        assert!(view.player(YOU).bench()[0].knocked_out());
        assert!(!view.player(YOU).active().unwrap().knocked_out());
    }
    let mut sampler = GameRng::from_seed([5; 32]);
    let theirs = [PLAIN; 16];
    let checked = check_information_set(bomb.state(), YOU, &theirs, &mut sampler);
    assert_eq!(checked, Checked::Ok);
}
