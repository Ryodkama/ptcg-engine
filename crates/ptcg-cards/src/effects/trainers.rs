//! トレーナーズの効果文の登録。

use ptcg_engine::{CardFilter, Destination, Effect, Expr, Selection, Var};

use crate::registry::{Entry, TrainerText, trainer};

pub(crate) const TRAINERS: &[Entry<TrainerText>] = &[
    // ネストボール
    trainer! {
        "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。"
        => Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::Exactly(Expr::Const(1)),
            Destination::Bench,
            Var(0),
        )
    },
];

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Scenario, Side, YOU};
    use ptcg_engine::{CardId, DecisionKind, TrainerKind, Zone};

    use crate::data::CardData;
    use crate::testing::{basic, db, energy, trainer};

    const ACTIVE: CardId = CardId(1);
    const BASIC: CardId = CardId(2);
    const NEST_BALL: CardId = CardId(3);
    const FILL: CardId = CardId(4);
    const TEXT: &str = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。";

    #[effect_test("自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。")]
    fn puts_a_basic_pokemon_from_deck_onto_bench() {
        let cards = db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "バトルのポケモン", 100)),
            CardData::Pokemon(basic(BASIC.0, "山札のポケモン", 60)),
            trainer(NEST_BALL.0, TrainerKind::Item, TEXT),
            energy(FILL.0),
        ]);
        let mut game = Scenario::new(cards)
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand([NEST_BALL])
                    .deck([FILL, BASIC, FILL]),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
            .build();
        game.play(NEST_BALL);
        let basic = game
            .state()
            .zones(YOU)
            .deck()
            .iter()
            .copied()
            .find(|&card| game.id_of(card) == BASIC)
            .unwrap();
        game.choose(basic);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).card(), basic);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 2);
        assert_eq!(game.ids(YOU, Zone::Discard), [NEST_BALL]);
    }
}
