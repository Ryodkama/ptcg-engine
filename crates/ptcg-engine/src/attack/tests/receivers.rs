//! 受けるポケモンで決まるダメージの増減、写せるワザの元、特殊状態でのワザのテスト。根拠は公式 Q&A。

use super::*;
use crate::catalog::{
    AttackLender, CardTag, ContinuousEffect, DamageReceiver, Passive, Position, Recipients,
};
use crate::condition::SpecialCondition;
use crate::effect::{AttackSource, Effect, PlayerSpec, Target, Var};

/// 相手のバトル場の【水】ポケモンへのダメージは「+30」される。50 ダメージ。
const HATES_WATER: CardId = CardId(1);
/// 自身の弱点と同じタイプの相手へのダメージは「+30」される。弱点は【水】。50 ダメージ。
const HATES_WEAKNESS: CardId = CardId(2);
/// 相手のベンチの「ポケモンV」へのダメージは「+30」される。50 ダメージ。
const HATES_BENCHED_V: CardId = CardId(3);
const WATER_V: CardId = CardId(4);
const PLAIN: CardId = CardId(5);
/// ねむりかマヒでも、ワザが使える。
const AWAKE: CardId = CardId(6);
/// 自分のトラッシュのたねポケモンのワザを使える。
const DITTO: CardId = CardId(7);
/// 自分の場のたねポケモンのワザを使える。
const MEW: CardId = CardId(8);
/// [`PLAIN`] から進化する。進化前のワザを 1 つ選んで使う。
const EVOLVED: CardId = CardId(9);
const RULED: CardId = CardId(10);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |energy_type| TestPokemon::basic(energy_type, 300);
    let this = |effect| Passive::new(Recipients::This, effect);
    let more = |to, receiver| {
        this(ContinuousEffect::DamageToOpponents {
            amount: 30,
            to,
            receiver,
        })
    };
    let hater = |passive| basic(FIRE).attack(&[], 50).ability([passive]);
    let copy = Effect::seq([
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::EvolvedFrom(Target::This),
            optional: false,
            store: Var(0),
        },
        Effect::UseAttack(Var(0)),
    ]);
    let borrows = |lender| basic(FIRE).ability([this(ContinuousEffect::UseAttacksOf(lender))]);
    let active = Position::Active;
    TestCatalog::new()
        .add_pokemon(
            HATES_WATER,
            hater(more(active, DamageReceiver::OfType(WATER))),
        )
        .add_pokemon(
            HATES_WEAKNESS,
            hater(more(active, DamageReceiver::OfAttackersWeakness)).weak_to(WATER, 2),
        )
        .add_pokemon(
            HATES_BENCHED_V,
            hater(more(Position::Bench, DamageReceiver::WithTag(CardTag::V))),
        )
        .add_pokemon(WATER_V, basic(WATER).tags([CardTag::V, CardTag::RuleBox]))
        .add_pokemon(PLAIN, basic(FIRE).attack(&[], 20).attack(&[FIRE], 40))
        .add_pokemon(
            AWAKE,
            hater(this(ContinuousEffect::AttackAsleepOrParalyzed)),
        )
        .add_pokemon(DITTO, borrows(AttackLender::OwnDiscardedBasics))
        .add_pokemon(MEW, borrows(AttackLender::OwnBasics))
        .add_pokemon(
            EVOLVED,
            basic(FIRE)
                .evolves_from(Stage::Stage1, PLAIN)
                .attack_without_damage(&[])
                .effect(copy),
        )
        .add_pokemon(RULED, basic(FIRE).attack(&[], 90).tags([CardTag::RuleBox]))
        .build()
}

fn game(you: Side, opponent: Side) -> Game {
    let fill = |side: Side| side.prizes([PLAIN; 3]).deck([PLAIN; 3]);
    let scenario = Scenario::new(cards()).turn(3).you(fill(you));
    scenario.opponent(fill(opponent)).build()
}

#[test]
fn the_receiver_decides_the_increase() {
    for (user, target, damage) in [
        (HATES_WATER, WATER_V, 8),
        (HATES_WATER, PLAIN, 5),
        (HATES_WEAKNESS, WATER_V, 8),
        (HATES_WEAKNESS, PLAIN, 5),
        // ベンチへのダメージだけ
        (HATES_BENCHED_V, WATER_V, 5),
    ] {
        let mut game = game(Side::new().active(user), Side::new().active(target));
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(damage));
    }
}

#[test]
fn a_sleeping_pokemon_attacks_but_does_not_retreat() {
    for (active, condition, attacks) in [
        (AWAKE, SpecialCondition::Asleep, 1),
        (AWAKE, SpecialCondition::Paralyzed, 1),
        (HATES_WATER, SpecialCondition::Asleep, 0),
    ] {
        let you = Side::new().active(pokemon(active).condition(condition));
        let mut game = game(you.bench(PLAIN), Side::new().active(PLAIN));
        assert_eq!(game.offered_attacks().len(), attacks);
        assert!(!game.offers(Choice::Retreat));
    }
}

fn borrowed(game: &mut Game) -> Vec<CardId> {
    let choices = game.decision().choices().to_vec();
    let from = choices.iter().filter_map(|&choice| {
        if let Choice::AttackOf { card, .. } = choice {
            Some(game.id_of(card))
        } else {
            None
        }
    });
    from.collect()
}

/// メタモン「いきなりへんげ」：進化ポケモンと「ルールを持つポケモン」のワザは使えない。
#[test]
fn attacks_of_discarded_basics_can_be_used() {
    let you = Side::new()
        .active(DITTO)
        .discard([PLAIN, PLAIN, EVOLVED, RULED]);
    let mut game = game(you, Side::new().active(PLAIN));
    assert_eq!(borrowed(&mut game), [PLAIN]);
    let choices = game.decision().choices().to_vec();
    let borrowed = |choice: &&Choice| matches!(choice, Choice::AttackOf { .. });
    game.apply(*choices.iter().find(borrowed).unwrap());
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
}

/// ミュウ：場にいる「ルールを持つポケモン」のワザも使える。
#[test]
fn attacks_of_basics_in_play_can_be_used() {
    let you = Side::new().active(MEW).bench(RULED).bench(EVOLVED);
    let mut game = game(you, Side::new().active(PLAIN));
    assert_eq!(borrowed(&mut game), [RULED]);
}

#[test]
fn an_attack_of_the_cards_under_the_pokemon_is_chosen() {
    let you = Side::new().active(PLAIN).hand([EVOLVED]);
    let mut game = game(you, Side::new().active(PLAIN));
    let (card, target) = (game.in_hand(YOU, EVOLVED), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    game.use_attack(0);
    // このワザとして使うので、選んだワザのエネルギーは要らない
    assert_eq!(game.decision().choices().len(), 2);
    let second = game.decision().choices()[1];
    game.apply(second);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));

    // 進化前のカードが無ければ、何もしない
    let mut game = game_with_direct(EVOLVED);
    game.use_attack(0);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

fn game_with_direct(active: CardId) -> Game {
    game(Side::new().active(active), Side::new().active(PLAIN))
}
