//! トレーナーズの効果文の登録。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cond, ContinuousEffect, Destination, Effect, Expr, Passive,
    PlayerSpec, Recipients, Selection, Target, Trigger, TriggerWhen, Var, Whose,
};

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
    // ヒーローマント
    trainer! {
        "このカードをつけているポケモンの最大HPは「＋{n}」される。"
        => |p| vec![Passive::new(Recipients::This, ContinuousEffect::MaxHp(p.signed(0)?))]
    },
    // 力の砂時計。「バトル場にいるなら」は、番の終わりに効果を行うときに確かめる。
    trainer! {
        "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。"
        => Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect: Effect::when(
                Cond::IsActive(Target::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(Expr::Const(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            ),
        }
    },
];

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, Choice, DamageCounters, DecisionKind, EffectPrompt, TrainerKind, Zone,
    };

    use crate::data::CardData;
    use crate::testing::{attack, basic, db, energy, trainer};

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

    #[effect_test("このカードをつけているポケモンの最大HPは「＋100」される。")]
    fn tool_raises_max_hp() {
        const TEXT: &str = "このカードをつけているポケモンの最大HPは「＋100」される。";
        const CAPE: CardId = CardId(5);
        let mut attacker = basic(ACTIVE.0, "つかうポケモン", 100);
        attacker.attacks.push(attack(Some((190, None)), ""));
        let cards = db(vec![
            CardData::Pokemon(attacker),
            CardData::Pokemon(basic(BASIC.0, "うけるポケモン", 100)),
            trainer(CAPE.0, TrainerKind::Tool, TEXT),
            energy(FILL.0),
        ]);
        let mut game = Scenario::new(cards)
            .you(Side::new().active(ACTIVE).deck([FILL; 3]).prizes([FILL]))
            .opponent(
                Side::new()
                    .active(pokemon(BASIC).tools([CAPE]))
                    .deck([FILL; 3])
                    .prizes([FILL]),
            )
            .build();
        game.use_attack(0);
        // 最大 HP が 200 になり、190 ダメージではきぜつしない。
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(19));
    }

    const HOURGLASS: CardId = CardId(6);
    const HOURGLASS_TEXT: &str = "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。";

    fn hourglass_game(you: Side) -> ptcg_engine::testing::Game {
        let cards = db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "ポケモン", 100)),
            trainer(HOURGLASS.0, TrainerKind::Tool, HOURGLASS_TEXT),
            trainer(NEST_BALL.0, TrainerKind::Item, TEXT),
            energy(FILL.0),
        ]);
        Scenario::new(cards)
            .you(you.deck([FILL; 3]).prizes([FILL]))
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]).prizes([FILL]))
            .build()
    }

    #[effect_test(
        "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。"
    )]
    fn attaches_basic_energy_from_discard_at_end_of_turn() {
        let mut game = hourglass_game(
            Side::new()
                .active(pokemon(ACTIVE).tools([HOURGLASS]))
                .discard([NEST_BALL, FILL]),
        );
        game.end_turn();
        let (player, kind) = game.waiting();
        assert_eq!(player, YOU);
        assert!(matches!(
            kind,
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::Cards,
                ..
            }
        ));
        // 「よい」なので選ばなくてもよい。基本エネルギーでないカードは選べない。
        assert!(game.offers(Choice::Done));
        let trainer_card = game.state().zones(YOU).discard()[0];
        assert!(!game.offers(Choice::Card(trainer_card)));
        let energy_card = game.state().zones(YOU).discard()[1];
        game.choose(energy_card);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).energies(), [energy_card]);
        assert_eq!(game.ids(YOU, Zone::Discard), [NEST_BALL]);
    }

    #[effect_test(
        "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。"
    )]
    fn does_nothing_on_bench_or_on_opponents_turn() {
        let mut game = hourglass_game(
            Side::new()
                .active(ACTIVE)
                .bench(pokemon(ACTIVE).tools([HOURGLASS]))
                .discard([FILL]),
        );
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert!(game.bench(YOU, 0).energies().is_empty());
        // 相手の番の終わりにも働かない。
        let mut game = hourglass_game(
            Side::new()
                .active(pokemon(ACTIVE).tools([HOURGLASS]))
                .discard([FILL]),
        );
        game.end_turn();
        game.done();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Discard), [FILL]);
        game.end_turn();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    }
}
