//! ワザを 2 回連続で使うときのテスト。根拠は公式 Q&A のカミッチュ「おまつりおんど」とパーモット
//! 「にれんげき」。

use super::*;
use crate::catalog::{AttackLender, ContinuousEffect, Passive, PassiveCondition, Recipients};
use crate::condition::SpecialCondition;
use crate::effect::{
    CardFilter, CardSource, Destination, Expr, PlayerSpec, PokemonFilter, PokemonGroup, Selection,
    SwitchReceiver, Target, Var,
};
use crate::testing::PokemonSpec;

/// 場に [`FESTIVAL`] が出ているなら、持っているワザを 2 回使える。ワザは [`attacks`] の順。
const DANCER: CardId = CardId(1);
/// [`DANCER`] から進化し、同じ特性を持つ。進化前のワザも使える。
const EVOLVED: CardId = CardId(2);
/// [`DANCER`] から進化し、使えるワザのどれでも 2 回使える。進化前のワザも使える。
const ANY_TWICE: CardId = CardId(3);
/// HP 60。
const WEAK: CardId = CardId(4);
/// HP 200。バトル場にいるかぎり、相手の特性をなくす。
const NEGATER: CardId = CardId(5);
const TOUGH: CardId = CardId(6);
const FESTIVAL: CardId = CardId(7);
/// 前の相手の番に使われたワザを使う。
const MIMIC: CardId = CardId(8);

/// 【炎】60 ダメージ。
const HIT: u8 = 0;
/// 自分をきぜつさせる。
const FAINT: u8 = 1;
/// 自分をベンチポケモンと入れ替える。
const SWITCH: u8 = 2;
/// 自分についているエネルギーをすべてトラッシュする。
const SPEND: u8 = 3;

fn attacks(pokemon: TestPokemon) -> TestPokemon {
    let one = Selection::Exactly(Expr::Const(1));
    let discard = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Attached(Target::This),
            filter: CardFilter::Any,
            store: Var(0),
        },
        Effect::MoveCards {
            cards: Var(0),
            to: Destination::Discard,
        },
    ]);
    pokemon
        .attack(&[FIRE], 60)
        .attack_without_damage(&[])
        .effect(Effect::KnockOut {
            target: Target::This,
        })
        .attack_without_damage(&[])
        .effect(Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: one,
                store: Var(0),
            },
            Effect::Switch {
                player: PlayerSpec::You,
                with: Var(0),
                receiver: SwitchReceiver::Active,
            },
        ]))
        .attack_without_damage(&[])
        .effect(discard)
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(COLORLESS, hp);
    let this = |effect| Passive::new(Recipients::This, effect);
    let twice = |own_only| this(ContinuousEffect::AttackTwice { own_only });
    let festival = || twice(true).only_while(PassiveCondition::StadiumInPlay(FESTIVAL));
    let below = || this(ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom));
    let theirs = Recipients::Field(crate::catalog::FieldFilter::new(
        crate::catalog::Whose::Opponent,
        crate::catalog::Position::Any,
    ));
    let active = crate::catalog::FieldFilter::new(
        crate::catalog::Whose::Own,
        crate::catalog::Position::Active,
    );
    TestCatalog::new()
        .add_pokemon(DANCER, attacks(basic(100)).ability([festival()]))
        .add_pokemon(
            EVOLVED,
            basic(100)
                .evolves_from(Stage::Stage1, DANCER)
                .attack(&[], 10)
                .ability([festival(), below()]),
        )
        .add_pokemon(
            ANY_TWICE,
            basic(100)
                .evolves_from(Stage::Stage1, DANCER)
                .attack(&[], 10)
                .ability([twice(false), below()]),
        )
        .add_pokemon(WEAK, basic(60))
        .add_pokemon(
            NEGATER,
            basic(200).ability([Passive::new(theirs, ContinuousEffect::NegateAbilities)
                .only_while(PassiveCondition::Holder(active))]),
        )
        .add_pokemon(TOUGH, basic(200))
        .add_pokemon(
            MIMIC,
            basic(200)
                .attack_without_damage(&[])
                .effect(Effect::UseRecordedAttack {
                    player: PlayerSpec::Opponent,
                    except_gx: false,
                    order: None,
                }),
        )
        .add_stadium(FESTIVAL, [])
        .add_energy(FIRE_ENERGY, FIRE)
        .build()
}

fn dancer() -> PokemonSpec {
    pokemon(DANCER).energies([FIRE_ENERGY])
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    let deck = [WEAK; 4];
    Scenario::new(cards())
        .turn(3)
        .you(you.prizes([WEAK; 3]).deck(deck).stadium(FESTIVAL))
        .opponent(opponent.prizes([WEAK; 3]).deck(deck))
}

fn next(game: &mut Game) -> (PlayerId, DecisionKind) {
    let waiting = game.waiting();
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, game.catalog()).unwrap(), state);
    waiting
}

const SECOND: (PlayerId, DecisionKind) = (YOU, DecisionKind::SecondAttack);
const OVER: (PlayerId, DecisionKind) = (OPPONENT, DecisionKind::MainAction);

/// 1 回目できぜつさせたら、サイドをとり、次のバトルポケモンが出たあとに 2 回目を使う。3 回目は使えない。
#[test]
fn the_second_attack_follows_the_knock_out() {
    let opponent = Side::new().active(WEAK).bench(TOUGH);
    let mut game = scenario(Side::new().active(dancer()), opponent).build();
    assert!(!game.state().observe(OPPONENT).first_attack());
    game.use_attack(HIT);
    assert_eq!(next(&mut game), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert!(game.state().observe(OPPONENT).first_attack());
    game.take_prize(0);
    assert_eq!(next(&mut game).0, OPPONENT);
    let benched = game.bench(OPPONENT, 0).card();
    game.choose(benched);
    assert_eq!(next(&mut game), SECOND);
    game.use_attack(HIT);
    assert_eq!(next(&mut game), OVER);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(6));
}

/// 2 回目を使わずに番を終えられる。
#[test]
fn the_second_attack_can_be_declined() {
    let mut game = scenario(Side::new().active(dancer()), Side::new().active(TOUGH)).build();
    game.use_attack(HIT);
    assert_eq!(next(&mut game), SECOND);
    game.done();
    assert_eq!(next(&mut game), OVER);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(6));
}

/// 2 回目も、いつもどおり宣言する。きぜつしたか、バトル場を離れたか、特性がなくなれば使えない。
#[test]
fn the_second_attack_is_declared_after_the_first() {
    let mut knocked_out = scenario(
        Side::new().active(dancer()).bench(dancer()),
        Side::new().active(TOUGH),
    )
    .build();
    knocked_out.use_attack(FAINT);
    knocked_out.take_prize(0);
    let benched = knocked_out.bench(YOU, 0).card();
    knocked_out.choose(benched);
    assert_eq!(next(&mut knocked_out), OVER);

    let mut switched = scenario(
        Side::new().active(dancer()).bench(dancer()),
        Side::new().active(TOUGH),
    )
    .build();
    switched.use_attack(SWITCH);
    let benched = switched.bench(YOU, 0).card();
    switched.choose(benched);
    assert_eq!(next(&mut switched), OVER);

    let opponent = Side::new().active(WEAK).bench(NEGATER);
    let mut negated = scenario(Side::new().active(dancer()), opponent).build();
    negated.use_attack(HIT);
    negated.take_prize(0);
    let benched = negated.bench(OPPONENT, 0).card();
    negated.choose(benched);
    assert_eq!(next(&mut negated), OVER);
}

/// 必要なエネルギーが無いワザは、2 回目には選べない（公式 Q&A のカミッチュとハンディサーキュレーター）。
#[test]
fn the_second_attack_needs_its_energy() {
    let mut game = scenario(Side::new().active(dancer()), Side::new().active(TOUGH)).build();
    assert_eq!(game.offered_attacks(), [HIT, FAINT, SWITCH, SPEND]);
    game.use_attack(SPEND);
    assert_eq!(next(&mut game), SECOND);
    assert_eq!(game.offered_attacks(), [FAINT, SWITCH, SPEND]);
}

/// 1 回目のワザで対戦が終われば、2 回目は聞かない。
#[test]
fn a_finished_game_has_no_second_attack() {
    let mut game = scenario(Side::new().active(dancer()), Side::new().active(WEAK)).build();
    game.use_attack(HIT);
    game.take_prize(0);
    assert_eq!(game.outcome(), Outcome::Win(YOU));
}

/// こんらんのコインは 2 回目にも投げる（公式 Q&A のチャーレムと「Ω連打」）。1 回目がウラなら、ワザを使った
/// ことにならず番を終える（上級ガイド p.5、39）。C++ 版は、1 回目がウラでも 2 回目を使える。
#[test]
fn confusion_is_checked_for_each_attack() {
    use CoinFace::{Heads, Tails};
    let start = |coins: &[CoinFace]| {
        let confused = dancer().condition(SpecialCondition::Confused);
        scenario(Side::new().active(confused), Side::new().active(TOUGH))
            .coins(coins.iter().copied())
    };
    let mut both = start(&[Heads, Tails]).build();
    both.use_attack(HIT);
    assert_eq!(both.waiting(), SECOND);
    both.use_attack(HIT);
    assert_eq!(both.waiting(), OVER);
    assert_eq!(both.damage_counters(OPPONENT), DamageCounters(6));
    assert_eq!(both.damage_counters(YOU), DamageCounters(3));

    let mut failed = start(&[Tails]).build();
    failed.use_attack(HIT);
    assert_eq!(failed.waiting(), OVER);

    let mut compatible = start(&[Tails]).cabt_compatible().build();
    compatible.use_attack(HIT);
    assert_eq!(compatible.waiting(), SECOND);
}

/// 「持っているワザ」に、効果で使えるようになったワザは入らない。1 回目に使っても、2 回目に選んでもいけない。
/// 「ワザを2回連続で」なら、どちらにも使える。
#[test]
fn only_own_attacks_count_as_attacks_it_has() {
    let start = |evolution| {
        let you = Side::new().active(dancer()).hand([evolution]);
        let mut game = scenario(you, Side::new().active(TOUGH)).build();
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, evolution),
            target: game.active(YOU).card(),
        };
        game.apply(evolve);
        let borrowed = Choice::AttackOf {
            card: game.active(YOU).evolved_from()[0],
            attack: AttackIndex(HIT),
        };
        assert!(game.offers(borrowed));
        (game, borrowed)
    };
    let (mut own, borrowed) = start(EVOLVED);
    own.use_attack(0);
    assert_eq!(next(&mut own), SECOND);
    assert!(!own.offers(borrowed));

    let (mut first, borrowed) = start(EVOLVED);
    first.apply(borrowed);
    assert_eq!(next(&mut first), OVER);

    let (mut any, borrowed) = start(ANY_TWICE);
    any.apply(borrowed);
    assert_eq!(next(&mut any), SECOND);
    any.apply(borrowed);
    assert_eq!(next(&mut any), OVER);
    assert_eq!(any.damage_counters(OPPONENT), DamageCounters(12));
}

/// スタジアムが場になければ働かない。
#[test]
fn the_stadium_must_be_in_play() {
    let mut game = Scenario::new(cards())
        .turn(3)
        .you(Side::new().active(dancer()).prizes([WEAK]).deck([WEAK]))
        .opponent(Side::new().active(TOUGH).prizes([WEAK]).deck([WEAK; 2]))
        .build();
    game.use_attack(HIT);
    assert_eq!(next(&mut game), OVER);
}

/// 「持っているワザ」だけの効果と、使えるワザのどれでもよい効果を両方受けていれば、広いほうが働く。
#[test]
fn the_wider_of_two_effects_applies() {
    for own_only in [[true, false], [false, true]] {
        let you = Side::new().active(dancer()).hand([EVOLVED]);
        let mut game = scenario(you, Side::new().active(TOUGH)).build();
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, EVOLVED),
            target: game.active(YOU).card(),
        };
        game.apply(evolve);
        game.decision();
        for own_only in own_only {
            game.resolve(Effect::ApplyContinuous {
                target: Target::Active(PlayerSpec::You),
                effect: ContinuousEffect::AttackTwice { own_only },
                duration: crate::applied::Duration::WhileInPlay,
            });
            game.decision();
        }
        let borrowed = Choice::AttackOf {
            card: game.active(YOU).evolved_from()[0],
            attack: AttackIndex(HIT),
        };
        game.apply(borrowed);
        assert_eq!(next(&mut game), SECOND, "{own_only:?}");
        assert!(game.offers(borrowed));
    }
}

/// 前の相手の番にワザを 2 回使っていたら、どちらを使うかを選ぶ（公式 Q&A のミミッキュ「まねっこ」と「Ω連打」）。
/// どちらも、保存、復元、見えるものからの作り直しで残る。
#[test]
fn either_of_two_attacks_can_be_repeated() {
    use crate::rng::GameRng;
    use crate::testing::{Checked, check_information_set};
    let used = |game: &Game| {
        let seen = game.state().observe(OPPONENT);
        let you = seen.player(YOU);
        let earlier = you.earlier_attacks().iter().map(|used| used.attack().0);
        let last = you.last_attack().map(|used| used.attack().0);
        (earlier.collect::<Vec<_>>(), last)
    };
    for choice in [0, 1] {
        let you = Side::new().active(dancer()).bench(WEAK);
        let mimic = pokemon(MIMIC).energies([FIRE_ENERGY]);
        let mut game = scenario(you, Side::new().active(mimic).bench(WEAK)).build();
        game.use_attack(SPEND);
        game.use_attack(SWITCH);
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        assert_eq!(next(&mut game), OVER);
        assert_eq!(used(&game), (vec![SPEND], Some(SWITCH)));
        let state = game.state();
        let mut sampler = GameRng::from_seed([5; 32]);
        for viewer in PlayerId::ALL {
            let cards = state.cards().iter();
            let theirs = cards.filter(|card| card.owner() != viewer);
            let deck: Vec<CardId> = theirs.map(|card| card.id()).collect();
            let checked = check_information_set(state, viewer, &deck, &mut sampler);
            assert!(matches!(checked, Checked::Ok));
        }
        game.use_attack(0);
        assert_eq!(game.waiting().0, OPPONENT);
        game.choose_option(choice);
        if choice == 0 {
            assert_eq!(next(&mut game), (YOU, DecisionKind::MainAction));
            assert_eq!(game.active(OPPONENT).energies(), []);
        } else {
            let benched = game.bench(OPPONENT, 0).card();
            game.choose(benched);
            assert_eq!(next(&mut game), (YOU, DecisionKind::MainAction));
            assert_eq!(game.id_of(game.active(OPPONENT).card()), WEAK);
        }
    }
}
