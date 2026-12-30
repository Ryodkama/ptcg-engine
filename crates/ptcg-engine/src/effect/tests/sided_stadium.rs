//! 上下の向きを選んで出すスタジアムのテスト（#346）。

use super::prizes::assert_hides;
use super::*;
use crate::catalog::{ContinuousEffect, FieldFilter, Passive, Position, Recipients, Whose};
use crate::determinize::Situation;
use crate::testing::OPPONENT;

const SIDED: CardId = CardId(90);
const FLAT: CardId = CardId(91);

/// 上側のプレイヤーのポケモンは最大HPが 30 増え、下側は 10 増える。
fn sided() -> Arc<dyn CardCatalog> {
    let more = |whose, hp| {
        let field = Recipients::Field(FieldFilter::new(whose, Position::Any));
        Passive::new(field, ContinuousEffect::MaxHp(hp))
    };
    catalog()
        .add_sided_stadium(SIDED, [more(Whose::Own, 30), more(Whose::Opponent, 10)])
        .add_stadium(FLAT, [more(Whose::Own, 30)])
        .build()
}

fn game() -> Game {
    let side = || {
        Side::new()
            .active(MON)
            .deck([FILLER; 3])
            .prizes([FILLER; 2])
    };
    let you = side().hand([SIDED, FLAT]);
    let opponent = side().hand([SIDED, FLAT]);
    Scenario::new(sided()).you(you).opponent(opponent).build()
}

/// `you` から見た、おたがいのバトルポケモンの、増えた最大HP。
fn gained(game: &Game) -> [u16; 2] {
    let view = game.state().observe(YOU);
    [YOU, OPPONENT].map(|player| {
        let active = view.player(player).active().unwrap();
        active.stats().unwrap().max_hp().unwrap().0 - 100
    })
}

/// 向きは出すときに選ぶ。向きの無いスタジアムは選べない。
#[test]
fn the_direction_is_chosen_when_the_stadium_is_played() {
    let mut game = game();
    let [card, flat] = [SIDED, FLAT].map(|id| game.in_hand(YOU, id));
    assert!(game.offers(Choice::Play { card }));
    assert!(game.offers(Choice::PlayTurned { card }));
    assert!(!game.offers(Choice::PlayTurned { card: flat }));
    let mut plain = game.clone();
    plain.apply(Choice::Play { card });
    assert_eq!(gained(&plain), [30, 10]);
    game.apply(Choice::PlayTurned { card });
    assert_eq!(gained(&game), [10, 30]);
}

/// 相手が出したなら、上側は相手。
#[test]
fn the_direction_is_seen_from_the_player_who_played_it() {
    for (turned, hp) in [(false, [10, 30]), (true, [30, 10])] {
        let mut game = game();
        game.end_turn();
        let card = game.in_hand(OPPONENT, SIDED);
        game.apply(if turned {
            Choice::PlayTurned { card }
        } else {
            Choice::Play { card }
        });
        assert_eq!(gained(&game), hp, "{turned}");
    }
}

/// 向きは、どちらのプレイヤーの観測、保存、情報集合の入力の形にも残る。
#[test]
fn both_players_see_the_direction() {
    let mut game = game();
    let card = game.in_hand(YOU, SIDED);
    game.apply(Choice::PlayTurned { card });
    game.decision();
    for viewer in [YOU, OPPONENT] {
        assert!(game.state().observe(viewer).player(YOU).stadium_turned());
        assert_hides(&mut game, viewer);
        let info = game.state().information_set(viewer).unwrap();
        let situation = info.situation().unwrap();
        let saved = serde_json::to_string(&situation).unwrap();
        assert!(saved.contains("\"stadium_turned\":true"), "{saved}");
        let read: Situation = serde_json::from_str(&saved).unwrap();
        let built = read.information_set(game.catalog()).unwrap();
        assert_eq!(built.situation().unwrap(), situation);
        // 向きの無いスタジアムに、向きは付けられない。
        let flat = saved.replace("\"stadium\":90", "\"stadium\":91");
        assert_ne!(flat, saved);
        let read: Situation = serde_json::from_str(&flat).unwrap();
        assert!(read.information_set(game.catalog()).is_err());
    }
}

/// 別のスタジアムを出すと、向きは残らない。同じ名前のスタジアムは、向きを変えても出せない。
#[test]
fn the_next_stadium_forgets_the_direction() {
    let mut game = game();
    let card = game.in_hand(YOU, SIDED);
    game.apply(Choice::PlayTurned { card });
    game.end_turn();
    let [same, flat] = [SIDED, FLAT].map(|id| game.in_hand(OPPONENT, id));
    assert!(!game.offers(Choice::Play { card: same }));
    assert!(!game.offers(Choice::PlayTurned { card: same }));
    game.apply(Choice::Play { card: flat });
    game.decision();
    let view = game.state().observe(YOU);
    assert!(
        [YOU, OPPONENT]
            .iter()
            .all(|&player| !view.player(player).stadium_turned())
    );
    assert_eq!(game.state().check_invariants(), Ok(()));
}
