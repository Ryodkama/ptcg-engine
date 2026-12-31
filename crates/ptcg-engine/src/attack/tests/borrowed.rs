//! ほかのカードに書かれているワザを使うときのテスト。根拠は公式 Q&A。

use super::*;
use crate::applied::Duration;
use crate::catalog::{AttackLender, CardTag, ContinuousEffect, FieldFilter, Passive, Position};
use crate::catalog::{Recipients, UseEffect, Whose};
use crate::condition::SpecialCondition;
use crate::determinize::DeterminizeError;
use crate::effect::{
    AttackSource, CardFilter, CardSource, CardZone, EvolveTiming, Expr, Flips, LastAttacker,
    PlayerSpec, PokemonFilter, PokemonGroup, Selection, Target, Var,
};
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};

/// 炎。ワザは、0：相手のバトルポケモンのワザを使う、1：50 ダメージ（名前は「まね」）。
const COPIER: CardId = CardId(1);
/// 水、弱点は炎 ×2、HP 200。ワザは [`source`] の並び。
const SOURCE: CardId = CardId(2);
/// ワザは [`COPIER`] の 0 と同じもの 1 つだけ。
const ONLY_COPY: CardId = CardId(3);
/// 自分の山札を上から 1 枚トラッシュし、そのポケモンのワザを使う。
const DISCARDER: CardId = CardId(4);
/// 相手の山札を上から 2 枚オモテにし、のぞむなら、その中のポケモンのワザを使う。
const REVEALER: CardId = CardId(5);
/// 相手が、自身の場のポケモンのワザを選ぶ。
const LET_CHOOSE: CardId = CardId(6);
/// [`COPIER`] から進化する。ワザは無い。
const EVOLVED: CardId = CardId(7);
/// コインを投げ、オモテなら相手のバトルポケモンのワザを使う。
const FLIPPER: CardId = CardId(8);
/// 自分の進化しているポケモンは、進化前のワザを使える。
const TEACHER: CardId = CardId(9);
/// 自分のベンチポケモンのワザを使える。【炎】ワザ「まね」10 ダメージを持つ。
const BORROWER: CardId = CardId(10);
const FILLER: CardId = CardId(11);
/// 前の自分の番に「まね」を使っていたなら使えないワザを持つ。
const ONCE: CardId = CardId(12);
/// 変数 V0 に入れたものの数だけ、相手のバトルポケモンにダメカンをのせる。V0 には何も入れない。
const COUNTER: CardId = CardId(13);
/// 相手のバトルポケモンのワザを 1 つ使えなくするワザを持つ。
const FORBIDDER: CardId = CardId(14);

const V0: Var = Var(0);
const V1: Var = Var(1);

/// [`SOURCE`] のワザ。
const NO_REPEAT: u8 = 0;
const UNUSABLE: u8 = 1;
const EVOLVE: u8 = 2;
const PARTS: u8 = 3;
const KNOCK_OUT_USER: u8 = 4;
const SWITCH_USER: u8 = 5;

fn use_chosen(chooser: PlayerSpec, from: AttackSource) -> Effect {
    Effect::seq([
        Effect::ChooseAttack {
            chooser,
            from,
            optional: false,
            store: V1,
        },
        Effect::UseAttack(V1),
    ])
}

fn opponents_active() -> AttackSource {
    AttackSource::Pokemon(
        PokemonGroup::Active(PlayerSpec::Opponent),
        PokemonFilter::Any,
    )
}

fn counters(target: Target, count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(count),
    }
}

fn choose_one(from: PokemonGroup, store: Var) -> Effect {
    Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from,
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store,
    }
}

fn source() -> TestPokemon {
    let evolve = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Deck,
            },
            filter: CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime),
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::CollectPokemon {
            target: Target::This,
            store: V1,
        },
        Effect::Evolve {
            card: V0,
            pokemon: V1,
        },
        choose_one(PokemonGroup::Field(PlayerSpec::Opponent), V0),
        counters(Target::Chosen(V0), 1),
    ]);
    TestPokemon::basic(WATER, 200)
        .weak_to(FIRE, 2)
        .attack(&[], 10)
        .effect(Effect::ApplyContinuous {
            target: Target::This,
            effect: ContinuousEffect::CannotUseAttack(AttackIndex(NO_REPEAT)),
            duration: Duration::OwnNextTurn,
        })
        .attack_name("一度だけ")
        .attack(&[], 90)
        .usable_when(Cond::Evolved(Target::This))
        .attack_without_damage(&[])
        .effect(evolve)
        .attack(&[WATER, WATER, WATER], 20)
        .before_damage(counters(Target::Active(PlayerSpec::Opponent), 1))
        .effect(counters(Target::This, 2))
        .attack_without_damage(&[])
        .effect(Effect::KnockOut {
            target: Target::This,
        })
        .attack_without_damage(&[])
        .effect(Effect::seq([
            choose_one(PokemonGroup::Bench(PlayerSpec::You), V0),
            Effect::Switch {
                player: PlayerSpec::You,
                with: V0,
                receiver: crate::effect::SwitchReceiver::Active,
            },
        ]))
}

fn cards() -> Arc<dyn CardCatalog> {
    let copy = || use_chosen(PlayerSpec::You, opponents_active());
    let basic = |hp| TestPokemon::basic(FIRE, hp);
    let this = |effect| Passive::new(Recipients::This, effect);
    let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    let without_rule = CardFilter::AllOf(vec![
        CardFilter::Pokemon,
        CardFilter::Not(Box::new(CardFilter::WithTag(CardTag::RuleBox))),
    ]);
    let discard = Effect::seq([
        Effect::DiscardDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(1),
            store: V0,
        },
        use_chosen(PlayerSpec::You, AttackSource::Cards(V0, without_rule)),
    ]);
    let reveal = Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::Opponent,
            count: Expr::Const(2),
            store: V0,
        },
        Effect::Reveal { cards: V0 },
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Cards(V0, CardFilter::Pokemon),
            optional: true,
            store: V1,
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::Opponent,
        },
        Effect::UseAttack(V1),
    ]);
    let their_field = AttackSource::Pokemon(
        PokemonGroup::Field(PlayerSpec::Opponent),
        PokemonFilter::Any,
    );
    let flip = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V0,
        },
        Effect::when(Cond::heads(V0), copy()),
    ]);
    let used = Cond::AttackedLastTurn {
        player: PlayerSpec::You,
        user: LastAttacker::Any,
        attack: Some("まね".to_owned()),
    };
    TestCatalog::new()
        .add_pokemon(
            COPIER,
            basic(100)
                .attack_without_damage(&[FIRE])
                .effect(copy())
                .attack_name("ゆび")
                .attack(&[], 50)
                .attack_name("まね"),
        )
        .add_pokemon(SOURCE, source())
        .add_pokemon(
            ONLY_COPY,
            basic(200).attack_without_damage(&[]).effect(copy()),
        )
        .add_pokemon(
            DISCARDER,
            basic(100).attack_without_damage(&[]).effect(discard),
        )
        .add_pokemon(
            REVEALER,
            basic(100).attack_without_damage(&[]).effect(reveal),
        )
        .add_pokemon(
            LET_CHOOSE,
            basic(100)
                .attack_without_damage(&[])
                .effect(use_chosen(PlayerSpec::Opponent, their_field)),
        )
        .add_pokemon(EVOLVED, basic(120).evolves_from(Stage::Stage1, COPIER))
        .add_pokemon(FLIPPER, basic(100).attack_without_damage(&[]).effect(flip))
        .add_pokemon(
            TEACHER,
            basic(100).ability([Passive::new(
                own,
                ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom),
            )]),
        )
        .add_pokemon(
            BORROWER,
            basic(100)
                .attack(&[FIRE], 10)
                .attack_name("まね")
                .ability([this(ContinuousEffect::UseAttacksOf(AttackLender::OwnBench))]),
        )
        .add_pokemon(FILLER, basic(60))
        .add_pokemon(
            ONCE,
            basic(100)
                .attack(&[], 30)
                .usable_when(Cond::Not(Box::new(used))),
        )
        .add_pokemon(
            COUNTER,
            basic(100)
                .attack_without_damage(&[])
                .effect(Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(V0),
                }),
        )
        .add_pokemon(
            FORBIDDER,
            basic(100)
                .attack(&[], 10)
                .attack_without_damage(&[])
                .effect(Effect::seq([
                    Effect::ChooseAttack {
                        chooser: PlayerSpec::You,
                        from: opponents_active(),
                        optional: false,
                        store: V0,
                    },
                    Effect::ForbidAttack {
                        target: Target::Active(PlayerSpec::Opponent),
                        attack: V0,
                        others: false,
                        duration: Duration::OpponentsNextTurn,
                    },
                ])),
        )
        .add_energy(FIRE_ENERGY, FIRE)
        .add_energy(WATER_ENERGY, WATER)
        .build()
}

fn with_fire(card: CardId) -> crate::testing::PokemonSpec {
    pokemon(card).energies([FIRE_ENERGY])
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    Scenario::new(cards())
        .turn(3)
        .you(you.prizes([FILLER; 3]))
        .opponent(opponent.prizes([FILLER; 3]).deck([FILLER; 4]))
}

fn game(you: Side, opponent: CardId) -> Game {
    scenario(you, Side::new().active(opponent).bench(FILLER)).build()
}

/// 選べるワザを、書かれているカードの ID と並び順で並べたもの。
fn offered(game: &mut Game) -> Vec<(CardId, u8)> {
    let choices = game.decision().choices().to_vec();
    let mut attacks = Vec::new();
    for choice in choices {
        if let Choice::AttackOf { card, attack } = choice {
            attacks.push((game.id_of(card), attack.0));
        }
    }
    attacks
}

/// `card` の `attack` 番目のワザを選ぶ。
fn pick(game: &mut Game, card: CardId, attack: u8) {
    let choices = game.decision().choices().to_vec();
    let choice = choices.into_iter().find(|&choice| {
        matches!(choice, Choice::AttackOf { card: of, attack: index }
            if game.id_of(of) == card && index.0 == attack)
    });
    game.apply(choice.unwrap_or_else(|| panic!("{card:?} の {attack} を選べない")));
}

/// 待っている判断のまま、保存して復元でき、どちらのプレイヤーからも作り直せる。
fn assert_can_be_rebuilt(game: &mut Game) {
    let deciding = game.decision().player();
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, game.catalog()).unwrap(), state);
    let mut sampler = GameRng::from_seed([5; 32]);
    for viewer in PlayerId::ALL {
        let deck: Vec<CardId> = state
            .cards()
            .iter()
            .filter(|card| card.owner() != viewer)
            .map(|card| card.id())
            .collect();
        match check_information_set(state, viewer, &deck, &mut sampler) {
            Checked::Ok => {}
            Checked::Unsupported(error) => {
                // 相手が山札から選んでいる途中だけは、選べる数から見えないカードが分かるので扱わない。
                assert_eq!(error, DeterminizeError::HiddenChoice);
                assert_ne!(viewer, deciding);
            }
        }
    }
}

fn using(game: &Game, viewer: PlayerId) -> Option<AttackRef> {
    game.state().observe(viewer).resolving().first()?.using()
}

/// 必要なエネルギーがついていなくても使え（公式 Q&A のピッピ「ゆびをふる」）、「このポケモン」と弱点の
/// タイプはワザを使っているポケモンになる（公式 Q&A のミュウexとパワープロテイン）。
#[test]
fn a_copied_attack_is_used_by_the_copier() {
    let mut game = game(Side::new().active(with_fire(COPIER)), SOURCE);
    game.use_attack(0);
    let kind = game.waiting();
    assert!(matches!(
        kind,
        (
            YOU,
            DecisionKind::EffectChoice {
                prompt: crate::decision::EffectPrompt::Attack,
                ..
            }
        )
    ));
    assert_can_be_rebuilt(&mut game);
    pick(&mut game, SOURCE, PARTS);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    // 前に 1 個、20 ダメージの弱点で 4 個。
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert_eq!(game.damage_counters(YOU), DamageCounters(2));
}

/// 使える条件を満たさないワザも選べるが、何もせずに終わる（公式 Q&A のギラティナ「カオスクローラー」）。
#[test]
fn a_copied_attack_without_its_condition_does_nothing() {
    let mut game = game(Side::new().active(with_fire(COPIER)), SOURCE);
    game.use_attack(0);
    pick(&mut game, SOURCE, UNUSABLE);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 選んだワザで、ワザを使ったポケモンが進化しても、続きを行い、途中を作り直せる（公式 Q&A のピッピ
/// 「ちいさくゆびをふる」とナミイルカ）。相手にも、何のワザを使っているかが見える。
#[test]
fn the_copier_can_evolve_in_the_middle() {
    let you = Side::new().active(with_fire(COPIER));
    let mut game = game(you.deck([EVOLVED, FILLER]), SOURCE);
    game.use_attack(0);
    pick(&mut game, SOURCE, EVOLVE);
    assert_can_be_rebuilt(&mut game);
    let evolved = game.decision().choices()[0];
    game.apply(evolved);
    assert_eq!(game.waiting().0, YOU);
    assert_eq!(game.id_of(game.active(YOU).card()), EVOLVED);
    assert_can_be_rebuilt(&mut game);
    let expected = AttackRef {
        card: SOURCE,
        attack: AttackIndex(EVOLVE),
    };
    assert_eq!(PlayerId::ALL.map(|p| using(&game, p)), [Some(expected); 2]);
    let target = game.active(OPPONENT).card();
    game.choose(target);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 選んだワザで、ワザを使ったポケモンがきぜつするか、ベンチにもどっても、番が終わる。
#[test]
fn the_copier_can_leave_the_active_spot() {
    for (attack, prizes) in [(KNOCK_OUT_USER, 1), (SWITCH_USER, 0)] {
        let you = Side::new().active(with_fire(COPIER)).bench(FILLER);
        let mut game = game(you, SOURCE);
        game.use_attack(0);
        pick(&mut game, SOURCE, attack);
        let benched = game.state().zones(YOU).bench()[0].card();
        if prizes > 0 {
            game.take_prize(0);
        }
        assert_eq!(game.waiting().0, YOU);
        assert_can_be_rebuilt(&mut game);
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.id_of(game.active(YOU).card()), FILLER);
    }
}

/// 「次の自分の番、「●●」が使えない」は、使ったワザが「ゆびをふる」なので、次の番にもう一度選べて、
/// 自分のほかのワザも使える（公式 Q&A のスリーパー「ふりこであやつる」とファントムストライク）。
#[test]
fn a_copied_restriction_does_not_stop_copying_again() {
    let you = Side::new().active(with_fire(COPIER)).deck([FILLER; 4]);
    let mut game = game(you, SOURCE);
    for _ in 0..2 {
        assert_eq!(game.offered_attacks(), [0, 1]);
        game.use_attack(0);
        pick(&mut game, SOURCE, NO_REPEAT);
        game.end_turn();
    }
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
}

/// 前の番に使ったワザは、選んだワザではなく「ゆびをふる」（公式 Q&A のゾロアーク「イカサマ」）。
#[test]
fn the_copying_attack_is_the_last_attack() {
    let used = |name: &str| Cond::AttackedLastTurn {
        player: PlayerSpec::You,
        user: LastAttacker::Any,
        attack: Some(name.to_owned()),
    };
    let you = Side::new().active(with_fire(COPIER)).deck([FILLER; 4]);
    let mut game = game(you, SOURCE);
    game.use_attack(0);
    pick(&mut game, SOURCE, NO_REPEAT);
    game.end_turn();
    game.decision();
    let holds = |game: &Game, name| holds_now(game.state(), &used(name), YOU, None);
    assert!(holds(&game, "ゆび"));
    assert!(!holds(&game, "一度だけ"));
}

/// 同じ選択をくり返すだけのワザは選べない。ほかに無ければ、何もせずに終わる（ガイドと Q&A に記述なし）。
#[test]
fn copying_the_same_choice_again_is_not_offered() {
    let mut only = game(Side::new().active(with_fire(COPIER)), ONLY_COPY);
    only.use_attack(0);
    assert_eq!(only.waiting(), (OPPONENT, DecisionKind::MainAction));

    let mut other = game(Side::new().active(ONLY_COPY), COPIER);
    other.use_attack(0);
    assert_eq!(offered(&mut other), [(COPIER, 1)]);
}

/// 使えなくするワザを選ぶときは、今使っているワザも選べる（効果文は、選べるワザを限っていない）。
#[test]
fn the_copied_attack_itself_can_be_forbidden() {
    for compatible in [false, true] {
        let you = Side::new().active(with_fire(COPIER));
        let opponent = Side::new().active(FORBIDDER).deck([FILLER; 2]);
        let scenario = scenario(you, opponent);
        let mut game = if compatible {
            scenario.cabt_compatible().build()
        } else {
            scenario.build()
        };
        game.use_attack(0);
        pick(&mut game, FORBIDDER, 1);
        assert_eq!(offered(&mut game), [(FORBIDDER, 0), (FORBIDDER, 1)]);
        pick(&mut game, FORBIDDER, 1);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.offered_attacks(), [0]);
    }
}

/// 盤面が変わってからなら、同じワザももう一度選べる（公式 Q&A のヤドキングとピクシー、ペルシアンex）。
#[test]
fn a_changed_board_allows_the_same_attack_again() {
    let you = Side::new().active(DISCARDER).deck([COPIER, COPIER, FILLER]);
    let mut game = game(you, DISCARDER);
    game.use_attack(0);
    pick(&mut game, COPIER, 0);
    assert_eq!(offered(&mut game), [(DISCARDER, 0)]);
    pick(&mut game, DISCARDER, 0);
    assert_eq!(offered(&mut game), [(COPIER, 0), (COPIER, 1)]);
    assert_eq!(game.ids(YOU, Zone::Discard), [COPIER; 2]);
}

/// 選んだワザは、選ぶまでの効果が変数に入れたものを引き継がない。
#[test]
fn a_copied_attack_starts_with_empty_variables() {
    let mut game = game(
        Side::new().active(DISCARDER).deck([COUNTER, FILLER]),
        FILLER,
    );
    game.use_attack(0);
    pick(&mut game, COUNTER, 0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// オモテにしたカードは両者に見え、山札にもどして切ってからワザを使う。選ばなくてもよい（公式 Q&A の
/// ロケット団のペルシアンex「こうまんしれい」）。
#[test]
fn an_attack_can_be_chosen_from_revealed_cards() {
    let start = || {
        let opponent = Side::new().active(FILLER);
        let deck = [SOURCE, FILLER, FILLER, SOURCE, FIRE_ENERGY];
        let mut game = Scenario::new(cards())
            .turn(3)
            .you(Side::new().active(REVEALER).prizes([FILLER; 3]))
            .opponent(opponent.prizes([FILLER; 3]).deck(deck))
            .build();
        game.use_attack(0);
        game
    };
    let mut game = start();
    let source: Vec<(CardId, u8)> = (0..6).map(|index| (SOURCE, index)).collect();
    assert_eq!(offered(&mut game), source);
    for viewer in PlayerId::ALL {
        let view = game.state().observe(viewer);
        assert_eq!(view.player(OPPONENT).deck().known().len(), 2, "{viewer:?}");
    }
    assert_can_be_rebuilt(&mut game);
    pick(&mut game, SOURCE, PARTS);
    game.decision();
    for viewer in PlayerId::ALL {
        let view = game.state().observe(viewer);
        assert!(view.player(OPPONENT).deck().known().is_empty());
    }
    // 前に 1 個、20 ダメージで 2 個。
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));

    let mut none = start();
    none.done();
    assert_eq!(none.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(none.damage_counters(OPPONENT), DamageCounters(0));
}

/// 相手が選ぶワザは、相手の場のポケモンのもので、使うのは自分（公式 Q&A のマネネ「マネマネごっこ」）。
#[test]
fn the_opponent_can_choose_the_attack() {
    let opponent = Side::new().active(SOURCE).bench(COPIER).bench(COPIER);
    let mut game = scenario(Side::new().active(LET_CHOOSE), opponent).build();
    game.use_attack(0);
    assert_eq!(game.waiting().0, OPPONENT);
    // 同じカードは 1 つにまとめる。
    let copier = [(COPIER, 0), (COPIER, 1)];
    let source = (0..6).map(|index| (SOURCE, index));
    let expected: Vec<(CardId, u8)> = source.chain(copier).collect();
    assert_eq!(offered(&mut game), expected);
    assert_can_be_rebuilt(&mut game);
    pick(&mut game, COPIER, 1);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    // 使うのは炎のポケモンなので、弱点で 2 倍。
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(10));
}

/// こんらんのコインは宣言したときに 1 回だけ投げ、ウラなら選ばない。ワザのコインはその後に投げる。
#[test]
fn confusion_is_checked_once() {
    use CoinFace::{Heads, Tails};
    for (coins, attacks) in [
        (vec![Heads, Heads], 6),
        (vec![Heads, Tails], 0),
        (vec![Tails], 0),
    ] {
        let flipper = pokemon(FLIPPER).condition(SpecialCondition::Confused);
        let opponent = Side::new().active(SOURCE);
        let mut game = scenario(Side::new().active(flipper), opponent)
            .coins(coins.clone())
            .build();
        game.use_attack(0);
        assert_eq!(offered(&mut game).len(), attacks, "{coins:?}");
        if attacks > 0 {
            pick(&mut game, SOURCE, NO_REPEAT);
            game.decision();
        }
        assert_eq!(game.coins_left(), 0, "{coins:?}");
    }
}

/// 進化前のカードのワザを、必要なエネルギーがついていれば使える（公式 Q&A のジーランス
/// 「きおくにもぐる」）。
#[test]
fn an_evolved_pokemon_can_use_attacks_from_below() {
    for (energies, teacher, expected) in [
        (vec![FIRE_ENERGY], TEACHER, vec![(COPIER, 0), (COPIER, 1)]),
        (vec![], TEACHER, vec![(COPIER, 1)]),
        (vec![FIRE_ENERGY], FILLER, vec![]),
    ] {
        let you = Side::new()
            .active(with_fire(COPIER))
            .bench(teacher)
            .hand([EVOLVED])
            .deck([FILLER; 4]);
        let mut game = game(you, SOURCE);
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, EVOLVED),
            target: game.active(YOU).card(),
        };
        game.apply(evolve);
        if energies.is_empty() {
            game.decision();
            let energy = game.active(YOU).energies()[0];
            let state = game.state_mut();
            state
                .detach_energy(energy, crate::zones::Pile::Discard)
                .unwrap();
        }
        assert_eq!(offered(&mut game), expected, "{energies:?} {teacher:?}");
        if !expected.is_empty() {
            pick(&mut game, COPIER, 1);
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            let used = game.state().observe(OPPONENT);
            let used = used.player(YOU).last_attack().unwrap();
            assert_eq!((used.card(), used.of()), (EVOLVED, COPIER));
        }
    }
}

/// 効果で使えるワザは、持っているワザではないので、相手は選べない（公式 Q&A のカラマネロ
/// 「スキルコントロール」）。
#[test]
fn borrowed_attacks_are_not_the_pokemons_own() {
    let opponent = Side::new().active(BORROWER).bench(SOURCE);
    let mut game = scenario(Side::new().active(with_fire(COPIER)), opponent).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [(BORROWER, 0)]);
}

/// ベンチのポケモンのワザは、使える条件も「このポケモン」もワザを使うポケモンで見る（公式 Q&A のミュウex
/// 「きおくのらせん」）。同じカードと、自分と同じカードのワザは、もう一度は並べない。
#[test]
fn attacks_of_the_bench_can_be_used() {
    let you = Side::new()
        .active(BORROWER)
        .bench(SOURCE)
        .bench(BORROWER)
        .bench(SOURCE)
        .deck([FILLER; 4]);
    let mut game = game(you, FILLER);
    let usable = [NO_REPEAT, EVOLVE, KNOCK_OUT_USER, SWITCH_USER];
    assert_eq!(offered(&mut game), usable.map(|index| (SOURCE, index)));
    pick(&mut game, SOURCE, NO_REPEAT);
    game.end_turn();
    // 名前の同じワザだけが使えない。
    let usable = [EVOLVE, KNOCK_OUT_USER, SWITCH_USER];
    assert_eq!(offered(&mut game), usable.map(|index| (SOURCE, index)));
}

/// 前の番に使ったワザの名前は、書かれているカードのもの（公式 Q&A のミュウexとギラティナ
/// 「カオスクローラー」）。
#[test]
fn a_borrowed_attack_counts_as_the_last_attack_by_its_name() {
    for (borrowed, usable) in [(true, false), (false, true)] {
        let you = Side::new()
            .active(BORROWER)
            .bench(COPIER)
            .bench(ONCE)
            .deck([FILLER; 4]);
        let mut game = game(you, SOURCE);
        if borrowed {
            pick(&mut game, COPIER, 1);
        } else {
            game.end_turn();
        }
        game.end_turn();
        let once = offered(&mut game).contains(&(ONCE, 0));
        assert_eq!(once, usable, "{borrowed}");
    }
}

/// 互換モードでは、C++ 版が宣言するときに選ばせないワザを選べず、1 つも無ければ宣言できない。
#[test]
fn the_compatible_mode_offers_only_attacks_that_can_be_declared() {
    let you = || Side::new().active(with_fire(COPIER));
    let mut compatible = scenario(you(), Side::new().active(SOURCE))
        .cabt_compatible()
        .build();
    compatible.use_attack(0);
    // 自分のベンチがいないので、入れ替えるワザは選べない。
    let expected = [NO_REPEAT, UNUSABLE, EVOLVE, PARTS, KNOCK_OUT_USER];
    assert_eq!(
        offered(&mut compatible),
        expected.map(|index| (SOURCE, index))
    );

    let mut nothing = scenario(you(), Side::new().active(FILLER))
        .cabt_compatible()
        .build();
    assert_eq!(nothing.offered_attacks(), [1]);
    let mut official = game(you(), FILLER);
    assert_eq!(official.offered_attacks(), [0, 1]);
}

/// 「「●●」が使えない」は、ワザの名前で禁じるので、ほかのカードに書かれている同じ名前のワザも使えない（上級ガイド
/// p.33）。
#[test]
fn a_ban_covers_borrowed_attacks_of_the_same_name() {
    let borrowed = AttackRef {
        card: COPIER,
        attack: AttackIndex(1),
    };
    for ban in [
        ContinuousEffect::CannotUseAttack(AttackIndex(0)),
        ContinuousEffect::CannotUseAttackOf(borrowed),
    ] {
        let you = Side::new().active(with_fire(BORROWER)).bench(COPIER);
        let mut game = game(you, FILLER);
        assert_eq!(game.offered_attacks(), [0]);
        assert_eq!(offered(&mut game), [(COPIER, 0), (COPIER, 1)]);
        game.resolve(Effect::ApplyContinuous {
            target: Target::Active(PlayerSpec::You),
            effect: ban,
            duration: Duration::WhileInPlay,
        });
        assert!(game.offered_attacks().is_empty(), "{ban:?}");
        assert_eq!(offered(&mut game), [(COPIER, 0)], "{ban:?}");
    }
}

/// 「次の自分の番、このポケモンの「●●」のダメージは「+●●」」は、効果で使えるようになったほかのカードのワザでも、
/// 同じ名前なら働き、「このワザとして使う」で選んだワザには働かない（公式 Q&A のミュウex「オールマイティー」と
/// ピクシー「ゆびをふる」が使う「コメットパンチ」）。
#[test]
fn a_stronger_next_attack_is_recognized_by_name() {
    const PUNCHER: CardId = CardId(20);
    const SAME_NAME: CardId = CardId(21);
    const MIMIC: CardId = CardId(22);
    let basic = || TestPokemon::basic(FIRE, 300);
    let punch = |pokemon: TestPokemon, damage| {
        let stronger = Effect::ApplyContinuous {
            target: Target::This,
            effect: ContinuousEffect::AttackDamage {
                attack: AttackIndex(0),
                change: crate::catalog::BaseDamageChange::More(50),
            },
            duration: Duration::OwnNextTurn,
        };
        pokemon
            .attack(&[], damage)
            .effect(stronger)
            .attack_name("パンチ")
    };
    let lends = Passive::new(
        Recipients::This,
        ContinuousEffect::UseAttacksOf(AttackLender::OwnBench),
    );
    let copy = use_chosen(PlayerSpec::You, opponents_active());
    let mimic = basic().ability([lends]).attack_without_damage(&[]);
    let cards = TestCatalog::new()
        .add_pokemon(PUNCHER, punch(basic(), 10))
        .add_pokemon(SAME_NAME, punch(basic(), 20))
        .add_pokemon(MIMIC, mimic.effect(copy).attack(&[], 30))
        .build();
    let start = || {
        let you = Side::new().active(MIMIC).bench(PUNCHER).bench(SAME_NAME);
        let side = |side: Side| side.prizes([MIMIC]).deck([MIMIC; 4]);
        Scenario::new(Arc::clone(&cards))
            .turn(3)
            .you(side(you))
            .opponent(side(Side::new().active(PUNCHER)))
            .build()
    };
    let mut borrowed = start();
    pick(&mut borrowed, PUNCHER, 0);
    borrowed.end_turn();
    pick(&mut borrowed, SAME_NAME, 0);
    borrowed.decision();
    assert_eq!(borrowed.damage_counters(OPPONENT), DamageCounters(1 + 7));

    let mut copied = start();
    for _ in 0..2 {
        copied.use_attack(0);
        pick(&mut copied, PUNCHER, 0);
        copied.end_turn();
    }
    assert_eq!(copied.damage_counters(OPPONENT), DamageCounters(2));

    // 書かれているほかのワザにも働かない。
    let mut other = start();
    other.use_attack(0);
    pick(&mut other, PUNCHER, 0);
    other.end_turn();
    other.use_attack(1);
    other.decision();
    assert_eq!(other.damage_counters(OPPONENT), DamageCounters(1 + 3));
}

/// いちばん上のカードが入れ替わっても、「「●●」が使えない」「「●●」のダメージは「+●●」」は残り、同じ名前のワザに
/// だけ働く。並び順が同じでも、別のワザには働かない（「効果などは、すべて引きつぐ」、上級ガイド p.33）。
#[test]
fn a_replaced_pokemon_keeps_effects_on_attacks_by_name() {
    const BEFORE: CardId = CardId(20);
    const OTHER: CardId = CardId(21);
    const SAME_NAME: CardId = CardId(22);
    const CHANGER: CardId = CardId(23);
    let pokemon = |attacks: [(&str, u16); 2]| {
        let add = |card: TestPokemon, (name, damage)| card.attack(&[], damage).attack_name(name);
        attacks.into_iter().fold(TestPokemon::basic(FIRE, 300), add)
    };
    let applied = |effect| Effect::ApplyContinuous {
        target: Target::Active(PlayerSpec::You),
        effect,
        duration: Duration::OwnNextTurn,
    };
    let ban = ContinuousEffect::CannotUseAttack(AttackIndex(1));
    let more = ContinuousEffect::AttackDamage {
        attack: AttackIndex(1),
        change: crate::catalog::BaseDamageChange::More(50),
    };
    let change = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::BasicPokemon,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::ReplaceCard {
            card: V0,
            pokemon: Target::Active(PlayerSpec::You),
        },
    ]);
    let cards = TestCatalog::new()
        .add_pokemon(BEFORE, pokemon([("ひっかく", 10), ("ふぶき", 20)]))
        .add_pokemon(OTHER, pokemon([("つつく", 30), ("やみのいちげき", 40)]))
        .add_pokemon(SAME_NAME, pokemon([("ふぶき", 60), ("たいあたり", 70)]))
        .add_item(CHANGER, UseEffect::new(change))
        .build();
    let replaced = |with: CardId, effect: ContinuousEffect| {
        let side = |side: Side| side.prizes([BEFORE]).deck([BEFORE; 4]);
        let you = Side::new().active(BEFORE).hand([CHANGER]).discard([with]);
        let mut game = Scenario::new(Arc::clone(&cards))
            .turn(3)
            .you(side(you))
            .opponent(side(Side::new().active(BEFORE)))
            .build();
        game.resolve(applied(effect));
        game.end_turn();
        game.end_turn();
        game.play(CHANGER);
        if game.waiting().1 != DecisionKind::MainAction {
            let only = game.decision().choices()[0];
            game.apply(only);
            game.decision();
        }
        let active = game.state().zones(YOU).active().unwrap().card();
        assert_eq!(game.id_of(active), with);
        let saved = serde_json::to_value(game.state()).unwrap();
        let restored = GameState::restore(saved, game.catalog()).unwrap();
        assert_eq!(&restored, game.state());
        game
    };
    assert_eq!(replaced(OTHER, ban).offered_attacks(), [0, 1]);
    assert_eq!(replaced(SAME_NAME, ban).offered_attacks(), [1]);
    for (with, attack, counters) in [(OTHER, 1, 4), (SAME_NAME, 0, 11), (SAME_NAME, 1, 7)] {
        let mut game = replaced(with, more);
        game.use_attack(attack);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// 「このポケモンが「●●」を使うためのエネルギー」は、使うポケモンにかかる。ほかのポケモンが同じワザを使うときは
/// 働かず（公式 Q&A のミュウexとガチグマ アカツキex「ろうれんのわざ」）、このポケモンが同じ名前のほかのカードの
/// ワザを使うときは働く。
#[test]
fn a_cheaper_attack_is_cheaper_only_for_its_pokemon() {
    const CHEAPER: CardId = CardId(20);
    const SAME_NAME: CardId = CardId(21);
    const BORROWS: CardId = CardId(22);
    let basic = || TestPokemon::basic(FIRE, 300);
    let costly = |pokemon: TestPokemon| pokemon.attack(&[COLORLESS], 10).attack_name("ムーン");
    let this = |effect| Passive::new(Recipients::This, effect);
    let lends = || this(ContinuousEffect::UseAttacksOf(AttackLender::OwnBench));
    let cheaper = this(ContinuousEffect::AttackCostOf {
        attack: AttackIndex(1),
        amount: -1,
    });
    let first = basic().attack(&[COLORLESS], 20);
    let cards = TestCatalog::new()
        .add_pokemon(CHEAPER, costly(first).ability([cheaper, lends()]))
        .add_pokemon(SAME_NAME, costly(basic()).attack(&[COLORLESS], 30))
        .add_pokemon(BORROWS, basic().ability([lends()]))
        .build();
    let start = |active, bench| {
        let you = Side::new().active(active).bench(bench);
        Scenario::new(Arc::clone(&cards))
            .turn(3)
            .you(you.prizes([BORROWS]))
            .opponent(Side::new().active(BORROWS).prizes([BORROWS]))
            .build()
    };
    let mut own = start(CHEAPER, SAME_NAME);
    assert_eq!(own.offered_attacks(), [1]);
    assert_eq!(offered(&mut own), [(SAME_NAME, 0)]);
    assert!(offered(&mut start(BORROWS, CHEAPER)).is_empty());
}
