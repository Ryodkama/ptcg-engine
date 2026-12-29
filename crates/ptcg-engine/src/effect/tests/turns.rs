//! 番と、番の中でしたことの条件のテスト。根拠は公式 Q&A と上級ガイド p.10、39、64。

use super::*;
use crate::attack::AttackDef;
use crate::catalog::{
    CardTag, ContinuousEffect, FieldFilter, FirstTurn, Passive, Position, Recipients, TrainerKind,
    UseEffect, Whose,
};
use crate::condition::SpecialCondition;
use crate::damage::DamageCounters;
use crate::rng::CoinFace;
use crate::testing::{OPPONENT, pokemon};

const PLAIN: CardId = CardId(1);
/// ワザは、いつでも使えるもの、先攻の最初の番でも使えるもの、後攻の最初の番に使えないもの、後攻の最初の
/// 番にだけ使えるもの。
const TURNS: CardId = CardId(2);
/// 先攻の最初の番でも、ワザが使える特性を持つ。
const DEBUT: CardId = CardId(3);
/// ワザ 0 は何もせず、ワザ 1 は前の自分の番にワザ 0 を使っていなければ使えない。
const FOLLOW_UP: CardId = CardId(4);
/// ワザ 0 を持つ「古代」のポケモン。
const ANCIENT: CardId = CardId(5);
/// [`PLAIN`] の 1 進化。
const STAGE1: CardId = CardId(6);
const SUPPORTER: CardId = CardId(10);
const ANCIENT_SUPPORTER: CardId = CardId(11);
const ITEM: CardId = CardId(12);
const TOOL: CardId = CardId(13);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Colorless, 200).retreat(0);
    let draws = || UseEffect::new(draw(1));
    let first = Cond::SecondPlayersFirstTurn;
    let used = Cond::AttackedLastTurn {
        player: PlayerSpec::You,
        user: LastAttacker::This,
        attack: Some("ワザ0".to_owned()),
    };
    TestCatalog::new()
        .add_pokemon(PLAIN, basic().attack(&[], 10))
        .add_pokemon(
            TURNS,
            basic()
                .attack(&[], 10)
                .attack(&[], 10)
                .usable_on_first_turn()
                .attack(&[], 10)
                .usable_when(Cond::Not(Box::new(first.clone())))
                .attack(&[], 10)
                .usable_when(first),
        )
        .add_pokemon(
            DEBUT,
            basic().attack(&[], 10).ability([Passive::new(
                Recipients::This,
                ContinuousEffect::AttackOnFirstTurn,
            )]),
        )
        .add_pokemon(
            FOLLOW_UP,
            basic().attack(&[], 10).attack(&[], 10).usable_when(used),
        )
        .add_pokemon(ANCIENT, basic().attack(&[], 10).tags([CardTag::Ancient]))
        .add_pokemon(STAGE1, basic().evolves_from(Stage::Stage1, PLAIN))
        .add_supporter(SUPPORTER, draws())
        .add_supporter(ANCIENT_SUPPORTER, draws())
        .tagged(ANCIENT_SUPPORTER, [CardTag::Ancient])
        .add_item(ITEM, draws())
        .add_tool(TOOL, [])
        .build()
}

fn scenario(turn: u32, you: Side) -> Scenario {
    let deck = [PLAIN; 9];
    let opponent = Side::new().active(PLAIN).bench(PLAIN);
    Scenario::new(cards())
        .turn(turn)
        .you(you.prizes([PLAIN; 6]).deck(deck))
        .opponent(opponent.prizes([PLAIN; 6]).deck(deck))
}

/// 今の盤面で `cond` を満たすか。
fn holds(game: &Game, cond: Cond) -> bool {
    let mut game = game.clone();
    let before = game.damage_counters(OPPONENT);
    game.resolve(Effect::when(cond, counters_on_opponent(1)));
    game.decision();
    game.damage_counters(OPPONENT) != before
}

/// 「先攻プレイヤーの最初の番でも使える」「後攻プレイヤーの最初の番には使えない」「〜にだけ使える」。
#[test]
fn attacks_can_depend_on_the_first_turns() {
    for (turn, expected) in [
        (1, vec![1]),
        (2, vec![0, 1, 3]),
        (3, vec![0, 1, 2]),
        (4, vec![0, 1, 2]),
    ] {
        let mut game = scenario(turn, Side::new().active(TURNS)).build();
        assert_eq!(game.offered_attacks(), expected, "{turn}");
    }
    let game = scenario(2, Side::new().active(TURNS)).build();
    assert!(holds(&game, Cond::SecondPlayersFirstTurn));
}

/// 公式 Q&A のメロエッタex「デビューライブ」。外すのは先攻の最初の番の制限だけで、ねむりのポケモンは
/// ワザを使えない。
#[test]
fn an_ability_lets_attacks_be_used_on_the_first_turn() {
    let mut game = scenario(1, Side::new().active(DEBUT)).build();
    assert_eq!(game.offered_attacks(), [0]);
    let asleep = pokemon(DEBUT).condition(SpecialCondition::Asleep);
    let mut game = scenario(1, Side::new().active(asleep)).build();
    assert!(game.offered_attacks().is_empty());
}

fn played(filter: CardFilter) -> Cond {
    Cond::PlayedThisTurn(PlayerSpec::You, filter)
}

/// 「この番、手札からサポートを出して使っていたなら」。種類、区分、名前で絞り、次の番には残らない。
#[test]
fn trainers_played_this_turn_are_remembered() {
    let supporter = || CardFilter::Trainer(TrainerKind::Supporter);
    let ancient = || supporter().and(CardFilter::WithTag(CardTag::Ancient));
    let you = Side::new()
        .active(PLAIN)
        .hand([ITEM, SUPPORTER, ANCIENT_SUPPORTER]);
    let mut game = scenario(3, you).build();
    game.play(ITEM);
    assert!(!holds(&game, played(supporter())));
    assert!(holds(&game, played(CardFilter::SameName(ITEM))));
    game.play(SUPPORTER);
    assert!(holds(&game, played(supporter())));
    assert!(holds(&game, played(CardFilter::SameName(SUPPORTER))));
    assert!(!holds(
        &game,
        played(CardFilter::SameName(ANCIENT_SUPPORTER))
    ));
    assert!(!holds(&game, played(ancient())));
    let by_opponent = Cond::PlayedThisTurn(PlayerSpec::Opponent, supporter());
    assert!(!holds(&game, by_opponent));
    game.end_turn();
    game.end_turn();
    game.decision();
    assert!(!holds(&game, played(supporter())));
    game.play(ANCIENT_SUPPORTER);
    assert!(holds(&game, played(ancient())));
}

/// 相手の番をはさみ、次の自分の番にする。
fn next_own_turn(game: &mut Game) {
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

/// 公式 Q&A のバチンウニ「ついげきバリバリ」、トゲデマルex「トゲトゲローリング」：同じポケモンが使って
/// いなければならず、ベンチにもどっていてもよい。
#[test]
fn the_attack_of_the_last_turn_belongs_to_a_pokemon() {
    let you = || Side::new().active(FOLLOW_UP).bench(FOLLOW_UP);
    let mut game = scenario(3, you()).build();
    assert_eq!(game.offered_attacks(), [0]);
    game.use_attack(0);
    next_own_turn(&mut game);
    assert_eq!(game.offered_attacks(), [0, 1]);

    let user = game.active(YOU).card();
    let other = game.bench(YOU, 0).card();
    game.apply(Choice::Retreat);
    game.choose(other);
    assert_eq!(game.offered_attacks(), [0]);
    let state = game.state_mut();
    state.switch_active(YOU, user).unwrap();
    state.interrupt_with(std::iter::empty());
    assert_eq!(game.offered_attacks(), [0, 1]);

    // ワザ 1 を使った次の番と、1 番あけた番には使えない。
    game.use_attack(1);
    next_own_turn(&mut game);
    assert_eq!(game.offered_attacks(), [0]);
    game.use_attack(0);
    next_own_turn(&mut game);
    game.end_turn();
    next_own_turn(&mut game);
    assert_eq!(game.offered_attacks(), [0]);
}

/// 公式 Q&A のコライドン「はじょうもうこう」：こんらんで失敗したワザは使っていない。「このポケモン以外の
/// 「古代」のポケモン」は、使ったときのカードで決める。
#[test]
fn the_attacker_of_the_last_turn_can_be_another_pokemon() {
    let by = |user| Cond::AttackedLastTurn {
        player: PlayerSpec::You,
        user,
        attack: None,
    };
    let ancient = LastAttacker::OtherWithTag(CardTag::Ancient);
    for (attacker, face, expected) in [
        (ANCIENT, CoinFace::Heads, true),
        (ANCIENT, CoinFace::Tails, false),
        (PLAIN, CoinFace::Heads, false),
    ] {
        let confused = pokemon(attacker).condition(SpecialCondition::Confused);
        let you = Side::new().active(confused).bench(PLAIN);
        let mut game = scenario(3, you).coins([face]).build();
        game.use_attack(0);
        next_own_turn(&mut game);
        // 使ったポケモン自身は「このポケモン以外」ではない。
        assert!(!holds(&game, by(ancient)));
        let used = face == CoinFace::Heads;
        assert_eq!(holds(&game, by(LastAttacker::This)), used);
        let bench = game.bench(YOU, 0).card();
        game.apply(Choice::Retreat);
        game.choose(bench);
        game.decision();
        assert_eq!(holds(&game, by(ancient)), expected, "{attacker:?} {face:?}");
        assert_eq!(holds(&game, by(LastAttacker::Any)), used);
        assert!(!holds(&game, by(LastAttacker::This)));
    }
}

/// 「この番、このポケモンが「●●」から進化していたなら」。公式 Q&A のエクスレッグ「アサルトキック」：
/// ほかの名前のポケモンからでは満たさない。次の番には残らない。
#[test]
fn what_a_pokemon_evolved_from_is_checked_this_turn() {
    let from = |id| Cond::EvolvedFrom(Target::This, id);
    let mut game = scenario(3, Side::new().active(PLAIN).hand([STAGE1])).build();
    assert!(!holds(&game, from(PLAIN)));
    let card = game.in_hand(YOU, STAGE1);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    game.decision();
    assert!(holds(&game, from(PLAIN)));
    assert!(!holds(&game, from(ANCIENT)));
    game.end_turn();
    next_own_turn(&mut game);
    assert!(!holds(&game, from(PLAIN)));
}

/// 公式 Q&A のコジョンド「たつじんのムチ」：つけたどうぐが、もう付いていなくてもよい。次の番には残らない。
#[test]
fn a_tool_attached_from_the_hand_is_remembered_this_turn() {
    let attached = || Cond::ToolAttachedFromHand(Target::This);
    let mut game = scenario(3, Side::new().active(PLAIN).bench(PLAIN).hand([TOOL, TOOL])).build();
    let (tool, to) = (game.in_hand(YOU, TOOL), game.bench(YOU, 0).card());
    game.apply(Choice::AttachTool { tool, to });
    game.decision();
    assert!(!holds(&game, attached()));
    let (tool, to) = (game.in_hand(YOU, TOOL), game.active(YOU).card());
    game.apply(Choice::AttachTool { tool, to });
    game.decision();
    assert!(holds(&game, attached()));
    game.state_mut().discard_tool(to, tool).unwrap();
    game.state_mut().interrupt_with(std::iter::empty());
    assert!(holds(&game, attached()));
    game.end_turn();
    next_own_turn(&mut game);
    assert!(!holds(&game, attached()));
}

/// 残り HP での絞り込み。最大 HP から、のっているダメカンのぶんを引いて比べる。
#[test]
fn pokemon_can_be_chosen_by_their_remaining_hp() {
    let you = Side::new()
        .active(pokemon(PLAIN).counters(19))
        .bench(pokemon(PLAIN).counters(3))
        .bench(PLAIN);
    let mut game = scenario(3, you).build();
    let opponents = game.active(OPPONENT).card();
    game.place_damage_counters(opponents, 3);
    let choose = |from, filter| Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from,
        filter,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V0,
    };
    let offered = |effect| {
        let mut game = game.clone();
        game.resolve(effect);
        effect_decision(&mut game).choices().to_vec()
    };
    // 公式 Q&A のインテレオン「しとめる」：同じ値なら、どちらのポケモンでも選べる。自身は除く。
    let least = PokemonFilter::LeastRemainingHpExceptThis;
    assert_eq!(
        offered(choose(PokemonGroup::BothFields, least)),
        [
            Choice::Card(game.bench(YOU, 0).card()),
            Choice::Card(opponents)
        ]
    );
    let own = PokemonGroup::Field(PlayerSpec::You);
    for (filter, count) in [
        (PokemonFilter::RemainingHpAtMost(crate::Hp(169)), 1),
        (PokemonFilter::RemainingHpAtMost(crate::Hp(170)), 2),
        (PokemonFilter::WithDamageCounters(3), 1),
        // 最大 HP は、ダメカンで変わらない。
        (PokemonFilter::MaxHpIs(crate::Hp(200)), 3),
    ] {
        assert_eq!(offered(choose(own, filter)).len(), count, "{filter:?}");
    }
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

/// 弱点をなくす効果を反映する（公式 Q&A のじゃくてんほけん）。
#[test]
fn a_weakness_is_compared_with_the_types_of_other_pokemon() {
    const WEAK: CardId = CardId(1);
    const FIRE: CardId = CardId(2);
    const NO_WEAKNESS: CardId = CardId(3);
    let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    let basic = |energy_type| TestPokemon::basic(energy_type, 100);
    let removes = Passive::new(own, ContinuousEffect::NoWeakness);
    let cards = TestCatalog::new()
        .add_pokemon(WEAK, basic(EnergyType::Grass).weak_to(EnergyType::Fire, 2))
        .add_pokemon(FIRE, basic(EnergyType::Fire))
        .add_pokemon(NO_WEAKNESS, basic(EnergyType::Colorless).ability([removes]))
        .build();
    let cond = || Cond::WeakToTypeOf(Target::This, Target::Active(PlayerSpec::Opponent));
    let mine = || Side::new().active(WEAK);
    for (you, opponent, expected) in [
        (mine(), FIRE, true),
        (mine(), WEAK, false),
        (mine().bench(NO_WEAKNESS), FIRE, false),
        (Side::new().active(FIRE), FIRE, false),
    ] {
        let opponent = Side::new().active(opponent);
        let scenario = Scenario::new(cards.clone()).turn(3);
        let game = scenario.you(you).opponent(opponent).build();
        assert_eq!(holds(&game, cond()), expected);
    }
}

/// 互換モードの近似。C++ 版は、失敗するワザ（カミツオロチ「オロチブレス」）と、コインの結果のどれかで
/// ポケモンを選ばずに済むワザ（アローラ ナッシーex「ブンブンスフェーン」）を選ばせ、どの結果でも選ぶ
/// ポケモンがいないワザ（ニンフィア「ミスティックリターン」）を選ばせない。
#[test]
fn the_compatible_mode_checks_what_the_attack_needs() {
    const CALLER: CardId = CardId(1);
    let flip = || Effect::FlipCoins {
        player: PlayerSpec::You,
        flips: Flips::Times(Expr::Const(1)),
        store: V0,
    };
    let tails = || Cond::Compare(Expr::Tails(V0), Cmp::Ge, Expr::Const(1));
    let choose = || Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Bench(PlayerSpec::Opponent),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V1,
    };
    let heads = |effect| Effect::seq([flip(), Effect::when(Cond::heads(V0), effect)]);
    let knock_out = Effect::KnockOut {
        target: Target::Active(PlayerSpec::Opponent),
    };
    let caller = TestPokemon::basic(EnergyType::Colorless, 100)
        .attack_without_damage(&[])
        .effect(Effect::FailAttack)
        .attack_without_damage(&[])
        .effect(Effect::seq([
            heads(knock_out),
            Effect::when(tails(), choose()),
        ]))
        .attack_without_damage(&[])
        .effect(heads(choose()));
    let cards = TestCatalog::new().add_pokemon(CALLER, caller).build();
    let side = || Side::new().active(CALLER).prizes([CALLER]);
    for (opponent, expected) in [(side(), vec![0, 1]), (side().bench(CALLER), vec![0, 1, 2])] {
        let mut game = Scenario::new(Arc::clone(&cards))
            .you(side())
            .opponent(opponent)
            .cabt_compatible()
            .build();
        assert_eq!(game.offered_attacks(), expected);
    }
}

/// 何も書かれていないワザは、いつでも使え、先攻の最初の番には使えない。
#[test]
fn an_attack_has_no_condition_by_default() {
    let def = AttackDef::default();
    assert_eq!(def.condition, None);
    assert_eq!(def.first_turn, FirstTurn::Forbidden);
}
