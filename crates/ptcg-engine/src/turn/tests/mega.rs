//! M進化で番が終わるルールのテスト。カードは架空のもの。
//!
//! カードのルール：「M進化ポケモンになったとき、自分の番は終わる。」ソウルリンクの効果文：「このカードをつけている
//! ポケモンが「●●」になっても、自分の番は終わらない。」

use std::sync::Arc;

use crate::catalog::{
    CardCatalog, CardTag, ContinuousEffect, EnergyType, FieldFilter, Passive, Position, Recipients,
    Stage, Whose,
};
use crate::decision::{Choice, DecisionKind};
use crate::effect::{
    CardFilter, CardSource, CardZone, Destination, Effect, Expr, PlayerSpec, PokemonFilter,
    PokemonGroup, Selection, Var,
};
use crate::ids::{CardId, PlayerId};
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::zones::Zone;

const EX: CardId = CardId(1);
const MEGA: CardId = CardId(2);
/// [`EX`] から進化する、別の「M進化ポケモン」。
const OTHER_MEGA: CardId = CardId(3);
/// ゲンシカイキ。これも「M進化ポケモン」。
const PRIMAL: CardId = CardId(4);
const BASIC: CardId = CardId(5);
const STAGE1: CardId = CardId(6);
/// 名前が [`MEGA`] と同じカード。
const REPRINT: CardId = CardId(7);

/// [`MEGA`] のソウルリンク。
const LINK: CardId = CardId(11);
/// どうぐの効果をなくすスタジアム。
const JAMMER: CardId = CardId(12);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Darkness, 100);
    let mega = || {
        basic().evolves_from(Stage::Mega, EX).tags([
            CardTag::RuleBox,
            CardTag::OldEx,
            CardTag::MegaEvolution,
        ])
    };
    let link = ContinuousEffect::TurnContinuesOnEvolvingInto(MEGA);
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    TestCatalog::new()
        .add_pokemon(EX, basic().tags([CardTag::RuleBox, CardTag::OldEx]))
        .add_pokemon(MEGA, mega())
        .add_pokemon(OTHER_MEGA, mega())
        .add_pokemon(
            PRIMAL,
            basic().evolves_from(Stage::Mega, EX).tags([
                CardTag::RuleBox,
                CardTag::OldEx,
                CardTag::MegaEvolution,
                CardTag::Primal,
            ]),
        )
        .add_pokemon(REPRINT, mega().named_as(MEGA))
        .add_pokemon(BASIC, basic())
        .add_pokemon(STAGE1, basic().evolves_from(Stage::Stage1, BASIC))
        .add_tool(LINK, [Passive::new(Recipients::This, link)])
        .add_stadium(
            JAMMER,
            [Passive::new(everyone, ContinuousEffect::NegateTools)],
        )
        .build()
}

fn scenario(you: Side) -> Scenario {
    Scenario::new(cards())
        .turn(3)
        .you(you.deck([BASIC; 3]).prizes([BASIC]))
        .opponent(Side::new().active(EX).deck([BASIC; 3]).prizes([BASIC]))
}

fn evolve(game: &mut Game, id: CardId) {
    let card = game.in_hand(YOU, id);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
}

/// 自分の番が続くプレイヤー。
fn turn_player(game: &mut Game) -> PlayerId {
    let (player, kind) = game.waiting();
    assert_eq!(kind, DecisionKind::MainAction);
    player
}

#[test]
fn evolving_into_a_mega_pokemon_ends_the_turn() {
    for (mega, next) in [(MEGA, OPPONENT), (PRIMAL, OPPONENT)] {
        let mut game = scenario(Side::new().active(EX).hand([mega])).build();
        evolve(&mut game, mega);
        assert_eq!(turn_player(&mut game), next);
        assert_eq!(game.id_of(game.active(YOU).card()), mega);
    }
}

#[test]
fn other_evolutions_do_not_end_the_turn() {
    let mut game = scenario(Side::new().active(BASIC).hand([STAGE1])).build();
    evolve(&mut game, STAGE1);
    assert_eq!(turn_player(&mut game), YOU);
}

/// ソウルリンクは、書かれた名前のポケモンになるときだけ働く。名前で見るので、別の刷りでもよい。
#[test]
fn a_soul_link_keeps_the_turn_for_its_own_name() {
    for (mega, next) in [(MEGA, YOU), (REPRINT, YOU), (OTHER_MEGA, OPPONENT)] {
        let you = Side::new().active(pokemon(EX).tools([LINK])).hand([mega]);
        let mut game = scenario(you).build();
        evolve(&mut game, mega);
        assert_eq!(turn_player(&mut game), next);
    }
}

/// どうぐの効果がなくなっていれば、番は終わる（公式 Q&A のフーディンソウルリンクとジュペッタ「どうぐかくし」）。
#[test]
fn a_negated_soul_link_does_not_keep_the_turn() {
    let you = Side::new().active(pokemon(EX).tools([LINK])).hand([MEGA]);
    let mut game = scenario(you.stadium(JAMMER)).build();
    evolve(&mut game, MEGA);
    assert_eq!(turn_player(&mut game), OPPONENT);
}

/// 効果で進化しても番は終わる。残りの効果は、終わる前に行う（公式 Q&A のポケモンブリーダーの育成）。
#[test]
fn the_rest_of_the_effect_is_done_before_the_turn_ends() {
    let (card, on) = (Var(0), Var(1));
    let you = Side::new().active(EX).hand([MEGA]);
    let mut game = scenario(you).build();
    let one = || Selection::Exactly(Expr::Const(1));
    let before = game.ids(YOU, Zone::Deck).len();
    game.resolve(Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Any,
            selection: one(),
            store: card,
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: one(),
            store: on,
        },
        Effect::Evolve { card, pokemon: on },
        Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Const(1),
        },
    ]));
    let mega = game.in_hand(YOU, MEGA);
    game.choose(mega);
    let target = game.active(YOU).card();
    game.choose(target);
    assert_eq!(turn_player(&mut game), OPPONENT);
    assert_eq!(game.id_of(game.active(YOU).card()), MEGA);
    assert_eq!(game.ids(YOU, Zone::Deck).len(), before - 1);
}

/// 終わるのは、進化したプレイヤーの番だけ。
#[test]
fn a_mega_pokemon_of_the_other_player_does_not_end_the_turn() {
    let mut game = scenario(Side::new().active(EX))
        .opponent(Side::new().active(MEGA).prizes([BASIC]))
        .build();
    let evolved = game.active(OPPONENT).card();
    let state = game.state_mut();
    state.end_turn_by_mega_evolution(evolved).unwrap();
    assert_eq!(turn_player(&mut game), YOU);
}

/// 進化させずに、効果でトラッシュから直接ベンチに出しても、番は終わらない（海外の裁定。docs/design-cards.md）。
#[test]
fn a_mega_pokemon_put_on_the_bench_does_not_end_the_turn() {
    let card = Var(0);
    let you = Side::new().active(EX).discard([MEGA]);
    let mut game = scenario(you).build();
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Any,
            store: card,
        },
        Effect::MoveCards {
            cards: card,
            to: Destination::Bench,
        },
    ]));
    assert_eq!(turn_player(&mut game), YOU);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), MEGA);
}
