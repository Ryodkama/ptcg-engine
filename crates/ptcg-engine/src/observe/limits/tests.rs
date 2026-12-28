//! 手札から出せないものの見え方のテスト。カードは架空のもの。

use serde_json::json;

use super::*;
use crate::applied::Duration;
use crate::catalog::{
    CardTag, ContinuousEffect, EnergyType, FieldFilter, PassiveCondition, Position, TrainerKind,
    UseEffect,
};
use crate::decision::{Choice, StepResult};
use crate::effect::{Effect, Expr, PlayerSpec};
use crate::ids::{CardId, PlayerId};
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};

/// 特性が無い。ワザは、次の相手の番、相手がグッズを使えなくなる。
const PLAIN: CardId = CardId(1);
/// バトル場にいるかぎり、相手はグッズを出して使えず、どうぐも出してつけられない。
const LOCKER: CardId = CardId(2);
/// 相手は、「ルールを持つポケモン」のほかの、特性を持つポケモンを出せない。
const GLARE: CardId = CardId(3);
/// 相手は、手札のトレーナーズを使う前にコインを投げる。
const SHAKER: CardId = CardId(4);
/// 相手のバトルポケモンには、手札からエネルギーをつけられない。
const ROOTS: CardId = CardId(5);
const ENERGY: CardId = CardId(10);
const ITEM: CardId = CardId(11);
/// つけているポケモンがいるかぎり、相手は進化させられず、特殊エネルギーも出せない。
const TOOL: CardId = CardId(12);
/// おたがいに「ACE SPEC」のカードを出せない。
const STADIUM: CardId = CardId(13);
/// 場のポケモンの特性をすべてなくす。
const SILENCE: CardId = CardId(14);

fn opponents(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Players(Whose::Opponent), effect)
}

fn game(you: Side, opponent: Side) -> Game {
    let basic = || TestPokemon::basic(EnergyType::Fire, 100).attack(&[], 10);
    let in_active = PassiveCondition::Holder(FieldFilter::new(Whose::Both, Position::Active));
    let lock = |kind| opponents(ContinuousEffect::CannotPlay(kind)).only_while(in_active);
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    let their_active = Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active));
    let except = Some(CardTag::RuleBox);
    let no_items = Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::Opponent,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
        duration: Duration::OpponentsNextTurn,
        per: None,
    };
    let cards = TestCatalog::new()
        .add_pokemon(PLAIN, basic().effect(no_items))
        .add_pokemon(
            LOCKER,
            basic().ability([lock(TrainerKind::Item), lock(TrainerKind::Tool)]),
        )
        .add_pokemon(
            GLARE,
            basic().ability([opponents(ContinuousEffect::CannotPlayPokemonWithAbility {
                except,
            })]),
        )
        .add_pokemon(
            SHAKER,
            basic().ability([opponents(ContinuousEffect::TrainersNeedHeads)]),
        )
        .add_pokemon(
            ROOTS,
            basic().ability([Passive::new(
                their_active,
                ContinuousEffect::NoEnergyFromHand,
            )]),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .add_item(
            ITEM,
            UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(1),
            }),
        )
        .add_tool(
            TOOL,
            [
                opponents(ContinuousEffect::CannotEvolveFromHand),
                opponents(ContinuousEffect::CannotAttachSpecialEnergy),
            ],
        )
        .add_stadium(
            STADIUM,
            [Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec),
            )],
        )
        .add_stadium(
            SILENCE,
            [Passive::new(everyone, ContinuousEffect::NegateAbilities)],
        )
        .build();
    let side = |side: Side| side.deck([ENERGY; 5]).prizes([ENERGY; 6]);
    Scenario::new(cards)
        .you(side(you))
        .opponent(side(opponent))
        .build()
}

/// 両者の観測で同じことを確かめた、`owner` の手札の制限の効果と出どころ。
fn limits(game: &Game, owner: PlayerId) -> Vec<(ContinuousEffect, EffectSource)> {
    let [mine, theirs] = PlayerId::ALL.map(|me| {
        let seen = game.state().observe(me);
        seen.player(owner).hand_limits().to_vec()
    });
    assert_eq!(mine, theirs);
    for limit in &mine {
        assert_eq!(limit.effect().recipients, Recipients::Players(Whose::Own));
        assert_eq!(limit.period(), EffectPeriod::WhileInPlay);
    }
    let effects = mine.iter();
    effects
        .map(|limit| (limit.effect().effect, limit.source()))
        .collect()
}

fn cannot_play(kind: TrainerKind) -> ContinuousEffect {
    ContinuousEffect::CannotPlay(kind)
}

fn offers_item(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, ITEM);
    game.offers(Choice::Play { card })
}

#[test]
fn an_ability_limits_only_the_opponents_hand() {
    let you = Side::new().active(PLAIN).hand([ITEM]);
    let mut game = game(you, Side::new().active(LOCKER));
    let source = EffectSource::Ability(LOCKER);
    assert_eq!(
        limits(&game, YOU),
        [
            (cannot_play(TrainerKind::Item), source),
            (cannot_play(TrainerKind::Tool), source),
        ]
    );
    assert_eq!(limits(&game, OPPONENT), []);
    assert!(!offers_item(&mut game));
}

/// 特性がなくなったか、働く条件を満たさなくなったら消える。
#[test]
fn a_limit_ends_with_its_ability() {
    let you = || Side::new().active(PLAIN).hand([ITEM]);
    let silenced = you().stadium(SILENCE);
    for (you, opponent) in [
        (silenced, Side::new().active(LOCKER)),
        (you(), Side::new().active(PLAIN).bench(LOCKER)),
    ] {
        let mut game = game(you, opponent);
        assert_eq!(limits(&game, YOU), []);
        assert!(offers_item(&mut game));
    }
}

#[test]
fn a_stadium_limits_both_players() {
    let you = Side::new().active(PLAIN).stadium(STADIUM);
    let game = game(you, Side::new().active(PLAIN));
    let expected = (
        ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec),
        EffectSource::Trainer(STADIUM),
    );
    for player in PlayerId::ALL {
        assert_eq!(limits(&game, player), [expected]);
    }
}

#[test]
fn a_tool_limits_the_opponents_hand() {
    let opponent = Side::new().active(pokemon(PLAIN).tools([TOOL]));
    let game = game(Side::new().active(PLAIN), opponent);
    let source = EffectSource::Tool(TOOL);
    assert_eq!(
        limits(&game, YOU),
        [
            (ContinuousEffect::CannotEvolveFromHand, source),
            (ContinuousEffect::CannotAttachSpecialEnergy, source),
        ]
    );
    // 出どころは、つけているポケモンではなく、どうぐのカード。
    let seen = game.state().observe(YOU);
    let tool = game.active(OPPONENT).tools()[0];
    let limits = seen.player(YOU).hand_limits();
    assert!(limits.iter().all(|limit| limit.card().idx() == tool));
}

/// 受けている効果は `effects` だけに出す。場のカードの分が同時にあっても、混ざらない。
#[test]
fn received_effects_are_not_listed_twice() {
    let stadium = Side::new().active(PLAIN).stadium(STADIUM);
    let mut game = game(stadium, Side::new().active(PLAIN));
    game.use_attack(0);
    game.decision();
    let seen = game.state().observe(YOU);
    let view = seen.player(OPPONENT);
    let received: Vec<_> = view.effects().iter().map(|e| e.effect().effect).collect();
    assert_eq!(received, [cannot_play(TrainerKind::Item)]);
    let from_field = [(
        ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec),
        EffectSource::Trainer(STADIUM),
    )];
    assert_eq!(limits(&game, OPPONENT), from_field);
}

/// コインを投げれば出せるので、出せないものには入れない。
#[test]
fn trainers_that_need_a_coin_are_not_limited() {
    let you = Side::new().active(PLAIN).hand([ITEM]);
    let mut game = game(you, Side::new().active(SHAKER));
    assert_eq!(limits(&game, YOU), []);
    assert!(offers_item(&mut game));
}

/// つけられないポケモンが決まっている制限は、そのポケモンに出す。
#[test]
fn a_limit_on_a_pokemon_is_shown_on_it() {
    let you = Side::new().active(PLAIN).bench(PLAIN).hand([ENERGY]);
    let mut game = game(you, Side::new().active(ROOTS));
    assert_eq!(limits(&game, YOU), []);
    for me in PlayerId::ALL {
        let seen = game.state().observe(me);
        let own = seen.player(YOU);
        let on_active = own.active().unwrap().hand_limits();
        let effects: Vec<_> = on_active
            .iter()
            .map(|limit| limit.effect().clone())
            .collect();
        let expected = Passive::new(Recipients::This, ContinuousEffect::NoEnergyFromHand);
        assert_eq!(effects, [expected]);
        assert_eq!(on_active[0].source(), EffectSource::Ability(ROOTS));
        assert_eq!(own.bench()[0].hand_limits(), []);
    }
    let energy = game.in_hand(YOU, ENERGY);
    let [active, bench] = [game.active(YOU).card(), game.bench(YOU, 0).card()];
    assert!(!game.offers(Choice::Attach { energy, to: active }));
    assert!(game.offers(Choice::Attach { energy, to: bench }));
}

/// `effects` の 1 件と同じ項目に、場のカードを足した形。無ければ項目ごと出さない。
#[test]
fn the_json_has_the_same_shape_as_received_effects() {
    let json = |game: &Game| serde_json::to_value(game.state().observe(YOU)).unwrap();
    let limited = game(Side::new().active(PLAIN), Side::new().active(GLARE));
    let card = limited.active(OPPONENT).card();
    let seen = json(&limited);
    assert_eq!(
        seen["players"][0]["hand_limits"],
        json!([{
            "effect": {
                "recipients": { "Players": "Own" },
                "effect": { "CannotPlayPokemonWithAbility": { "except": "rule_box" } },
                "stacking": "Stacks",
                "condition": "Always",
            },
            "period": "WhileInPlay",
            "source": { "Ability": GLARE },
            "card": { "idx": card, "id": GLARE },
        }])
    );
    assert!(seen["players"][1].get("hand_limits").is_none());
    assert!(seen["players"][0]["active"].get("hand_limits").is_none());
}

/// 準備の間は、相手の裏向きのポケモンの特性が分からないように出さない。
#[test]
fn limits_are_hidden_during_the_setup() {
    let cards = TestCatalog::new()
        .add_pokemon(
            LOCKER,
            TestPokemon::basic(EnergyType::Fire, 100)
                .ability([opponents(cannot_play(TrainerKind::Item))]),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .build();
    let deck = [vec![LOCKER; 30], vec![ENERGY; 30]].concat();
    let mut state = GameState::new(cards, [deck.clone(), deck], [3; 32]).unwrap();
    let mut placed = 0;
    while let StepResult::Decision(decision) = state.step() {
        if !state.in_setup() {
            break;
        }
        for me in PlayerId::ALL {
            let seen = state.observe(me);
            for player in PlayerId::ALL.map(|player| seen.player(player)) {
                placed += player.active().into_iter().count();
                assert_eq!(player.hand_limits(), []);
            }
        }
        state.apply(decision.choices()[0]).unwrap();
    }
    assert!(placed > 0);
    let seen = state.observe(YOU);
    let theirs = seen.player(OPPONENT);
    let in_play = theirs.active().into_iter().count() + theirs.bench().len();
    assert_eq!(seen.player(YOU).hand_limits().len(), in_play);
}
