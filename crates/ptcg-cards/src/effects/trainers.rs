//! トレーナーズの効果文の登録。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect, Destination, Duration, Effect,
    Expr, FieldFilter, Passive, PlayerSpec, Position, Recipients, Selection, Target, Trigger,
    TriggerWhen, UseEffect, Var, Whose,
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
    // リーリエの決心
    trainer! {
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。\
         自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
        => Effect::ShuffleHandIntoDeck { player: PlayerSpec::You }.and_then(Effect::If {
            cond: Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Eq,
                Expr::Const(6),
            ),
            then: Box::new(draw(PlayerSpec::You, 8)),
            otherwise: Some(Box::new(draw(PlayerSpec::You, 6))),
        })
    },
    // ジャッジマン
    trainer! {
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
         その後、それぞれ山札を4枚引く。"
        => shuffle_both_hands_into_decks().and_then(Effect::seq([
            draw(PlayerSpec::You, 4),
            draw(PlayerSpec::Opponent, 4),
        ]))
    },
    // アンフェアスタンプ
    trainer! {
        "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。\
         おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
         その後、自分は5枚、相手は2枚、山札を引く。"
        => UseEffect::new(shuffle_both_hands_into_decks().and_then(Effect::seq([
            draw(PlayerSpec::You, 5),
            draw(PlayerSpec::Opponent, 2),
        ])))
        .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
    },
    // ゼイユ
    trainer! {
        "このカードは、先攻プレイヤーの最初の番でも使える。\
         自分の手札をすべてトラッシュし、山札を5枚引く。"
        => UseEffect::new(Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                filter: CardFilter::Any,
                store: Var(0),
            },
            Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            },
            draw(PlayerSpec::You, 5),
        ]))
        .usable_on_first_turn()
    },
    // パワープロテイン。プレイヤーが受ける効果なので、使ったあとにバトル場に出た闘ポケモンも受ける。
    trainer! {
        "この番、自分の{type}ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。"
        => |p| Effect::ApplyContinuousToPlayer {
            player: PlayerSpec::You,
            recipients: Recipients::Field(
                FieldFilter::new(Whose::Own, Position::Any).of_type(p.energy_type(0)?),
            ),
            effect: ContinuousEffect::DamageToOpponentsActive(p.signed(0)?),
            duration: Duration::ThisTurn,
        }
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

/// `player` が山札を `count` 枚引く。
fn draw(player: PlayerSpec, count: u16) -> Effect {
    Effect::Draw {
        player,
        count: Expr::Const(count),
    }
}

/// 「おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る」。
fn shuffle_both_hands_into_decks() -> Effect {
    Effect::seq([
        Effect::ShuffleHandIntoDeck {
            player: PlayerSpec::You,
        },
        Effect::ShuffleHandIntoDeck {
            player: PlayerSpec::Opponent,
        },
    ])
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, Choice, DamageCounters, DecisionKind, EffectPrompt, EnergyType, PlayerId,
        TrainerKind, Zone,
    };

    use crate::CardDb;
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

    const LILLIE: CardId = CardId(10);
    const JUDGE: CardId = CardId(11);
    const STAMP: CardId = CardId(12);
    const CARMINE: CardId = CardId(13);
    const ATTACKER: CardId = CardId(14);
    const LILLIE_TEXT: &str = "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。";
    const JUDGE_TEXT: &str = "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。";
    const STAMP_TEXT: &str = "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。\nおたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分は5枚、相手は2枚、山札を引く。";
    const CARMINE_TEXT: &str = "このカードは、先攻プレイヤーの最初の番でも使える。\n自分の手札をすべてトラッシュし、山札を5枚引く。";

    /// 手札を入れ替えるトレーナーズと、ワザで 100 ダメージを与えるポケモン。
    fn hand_refresh_cards() -> Arc<CardDb> {
        let mut attacker = basic(ATTACKER.0, "ワザを使うポケモン", 100);
        attacker.attacks.push(attack(Some((100, None)), ""));
        db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "バトルのポケモン", 100)),
            CardData::Pokemon(basic(BASIC.0, "ベンチのポケモン", 60)),
            CardData::Pokemon(attacker),
            trainer(LILLIE.0, TrainerKind::Supporter, LILLIE_TEXT),
            trainer(JUDGE.0, TrainerKind::Supporter, JUDGE_TEXT),
            trainer(STAMP.0, TrainerKind::Item, STAMP_TEXT),
            trainer(CARMINE.0, TrainerKind::Supporter, CARMINE_TEXT),
            energy(FILL.0),
        ])
    }

    /// 手札の `id` を使い、次の行動を待つところまで進める。
    fn play(game: &mut Game, id: CardId) {
        game.play(id);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    }

    fn offers_play(game: &mut Game, id: CardId) -> bool {
        let card = game.in_hand(YOU, id);
        game.offers(Choice::Play { card })
    }

    fn count(game: &Game, player: PlayerId, zone: Zone) -> usize {
        game.ids(player, zone).len()
    }

    /// サイドが `prizes` 枚、手札が `hand`、山札が `deck` 枚の自分の番。
    fn lillie_game(prizes: usize, hand: &[CardId], deck: usize) -> Game {
        Scenario::new(hand_refresh_cards())
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand(hand.iter().copied())
                    .deck(vec![FILL; deck])
                    .prizes(vec![FILL; prizes]),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
            .build()
    }

    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_draws_six_unless_six_prizes_remain() {
        let mut game = lillie_game(5, &[LILLIE, BASIC, BASIC], 10);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 6);
        assert_eq!(count(&game, YOU, Zone::Deck), 6);
        assert_eq!(game.ids(YOU, Zone::Discard), [LILLIE]);
    }

    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_draws_eight_with_six_prizes_remaining() {
        let mut game = lillie_game(6, &[LILLIE, BASIC, BASIC], 10);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 8);
        assert_eq!(count(&game, YOU, Zone::Deck), 4);
    }

    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_draws_what_is_left_when_the_deck_is_short() {
        let mut game = lillie_game(6, &[LILLIE, BASIC], 2);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 3);
        assert_eq!(count(&game, YOU, Zone::Deck), 0);
    }

    /// 公式 Q&A：手札がこのカードだけでも、山札が 1 枚以上あれば使える。
    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_alone_in_hand_needs_a_deck() {
        let mut game = lillie_game(5, &[LILLIE], 3);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 3);

        // 山札も、ほかの手札も無ければ、何も変わらないので使えない。
        let mut game = lillie_game(5, &[LILLIE], 0);
        assert!(!offers_play(&mut game, LILLIE));
        // 山札が無くても、ほかの手札があれば使える。
        let mut game = lillie_game(5, &[LILLIE, BASIC], 0);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 1);
    }

    fn judge_game(opponent_hand: usize, opponent_deck: usize) -> Game {
        Scenario::new(hand_refresh_cards())
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand([JUDGE, BASIC, BASIC, BASIC])
                    .deck([FILL; 5]),
            )
            .opponent(
                Side::new()
                    .active(ACTIVE)
                    .hand(vec![BASIC; opponent_hand])
                    .deck(vec![FILL; opponent_deck]),
            )
            .build()
    }

    #[effect_test(
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。"
    )]
    fn judge_refreshes_both_hands_to_four() {
        let mut game = judge_game(7, 5);
        play(&mut game, JUDGE);
        assert_eq!(count(&game, YOU, Zone::Hand), 4);
        assert_eq!(count(&game, YOU, Zone::Deck), 4);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 4);
        assert_eq!(count(&game, OPPONENT, Zone::Deck), 8);
        assert_eq!(game.ids(YOU, Zone::Discard), [JUDGE]);
        // もどしたカードは見せないので、切ったあとの山札はだれも知らない。
        let state = game.state();
        for &card in state.zones(OPPONENT).deck() {
            let instance = state.card(card).unwrap();
            assert!(!instance.is_known_by(YOU) && !instance.is_known_by(OPPONENT));
        }
    }

    #[effect_test(
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。"
    )]
    fn judge_draws_what_is_left_when_a_deck_is_short() {
        let mut game = judge_game(2, 0);
        play(&mut game, JUDGE);
        assert_eq!(count(&game, YOU, Zone::Hand), 4);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
        assert_eq!(count(&game, OPPONENT, Zone::Deck), 0);
    }

    /// 公式 Q&A：相手の手札が 0 枚でも使える。
    #[effect_test(
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。"
    )]
    fn judge_is_usable_when_the_opponent_has_no_hand() {
        let mut game = judge_game(0, 5);
        play(&mut game, JUDGE);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 4);
    }

    /// 自分の番 2 から始め、番 3 で相手のワザで自分のバトルポケモンをきぜつさせ、番 4 まで進める。
    fn stamp_game() -> Game {
        let mut game = Scenario::new(hand_refresh_cards())
            .you(
                Side::new()
                    .active(ACTIVE)
                    .bench(BASIC)
                    .hand([STAMP, BASIC])
                    .deck([FILL; 10])
                    .prizes([FILL; 2]),
            )
            .opponent(
                Side::new()
                    .active(ATTACKER)
                    .hand([BASIC; 3])
                    .deck([FILL; 10])
                    .prizes([FILL; 2]),
            )
            .build();
        // 番 2：前の相手の番に、自分のポケモンはきぜつしていない。
        assert!(!offers_play(&mut game, STAMP));
        game.end_turn();
        game.use_attack(0);
        game.take_prize(0);
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game
    }

    #[effect_test(
        "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分は5枚、相手は2枚、山札を引く。"
    )]
    fn unfair_stamp_after_a_knock_out_last_turn() {
        let mut game = stamp_game();
        play(&mut game, STAMP);
        assert_eq!(count(&game, YOU, Zone::Hand), 5);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
        assert!(game.ids(YOU, Zone::Discard).contains(&STAMP));
    }

    #[effect_test(
        "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分は5枚、相手は2枚、山札を引く。"
    )]
    fn unfair_stamp_needs_the_knock_out_in_the_last_turn() {
        let mut game = stamp_game();
        // 番 6：きぜつしたのは前の相手の番ではない。
        game.end_turn();
        game.end_turn();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(!offers_play(&mut game, STAMP));
    }

    fn carmine_game(turn: u32, deck: usize) -> Game {
        Scenario::new(hand_refresh_cards())
            .turn(turn)
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand([CARMINE, LILLIE, BASIC])
                    .deck(vec![FILL; deck]),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
            .build()
    }

    #[effect_test(
        "このカードは、先攻プレイヤーの最初の番でも使える。自分の手札をすべてトラッシュし、山札を5枚引く。"
    )]
    fn carmine_is_usable_on_the_first_players_first_turn() {
        let mut game = carmine_game(1, 10);
        // ほかのサポートは使えない（上級ガイド p.10）。
        assert!(!offers_play(&mut game, LILLIE));
        play(&mut game, CARMINE);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL; 5]);
        let mut discard = game.ids(YOU, Zone::Discard);
        discard.sort();
        assert_eq!(discard, [BASIC, LILLIE, CARMINE]);
    }

    #[effect_test(
        "このカードは、先攻プレイヤーの最初の番でも使える。自分の手札をすべてトラッシュし、山札を5枚引く。"
    )]
    fn carmine_draws_what_is_left_when_the_deck_is_short() {
        let mut game = carmine_game(2, 2);
        play(&mut game, CARMINE);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL; 2]);
        assert_eq!(count(&game, YOU, Zone::Deck), 0);
    }

    const PROTEIN: CardId = CardId(7);
    const FIGHTER: CardId = CardId(8);
    const PROTEIN_TEXT: &str =
        "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。";

    /// 自分のバトルポケモンが `active`、ベンチが `bench` で、手札にパワープロテインがある番。
    /// [`FIGHTER`] は闘、[`ACTIVE`] は炎のポケモンで、どちらもワザは 10 ダメージ。
    fn protein_game(active: CardId, bench: CardId) -> Game {
        let mut fighter = basic(FIGHTER.0, "闘のポケモン", 100);
        fighter.pokemon_type = EnergyType::Fighting;
        fighter.attacks.push(attack(Some((10, None)), ""));
        let mut fire = basic(ACTIVE.0, "炎のポケモン", 100);
        fire.attacks.push(attack(Some((10, None)), ""));
        let cards = db(vec![
            CardData::Pokemon(fighter),
            CardData::Pokemon(fire),
            trainer(PROTEIN.0, TrainerKind::Item, PROTEIN_TEXT),
            energy(FILL.0),
        ]);
        Scenario::new(cards)
            .you(
                Side::new()
                    .active(pokemon(active).energies([FILL]))
                    .bench(bench)
                    .hand([PROTEIN])
                    .deck([FILL; 3])
                    .prizes([FILL]),
            )
            .opponent(
                Side::new()
                    .active(ACTIVE)
                    .bench(ACTIVE)
                    .deck([FILL; 3])
                    .prizes([FILL]),
            )
            .build()
    }

    #[effect_test(
        "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
    )]
    fn protein_adds_damage_to_fighting_attacks() {
        let mut game = protein_game(FIGHTER, ACTIVE);
        game.play(PROTEIN);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
        // 次の番には働かない。
        game.use_attack(0);
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    }

    #[effect_test(
        "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
    )]
    fn protein_works_for_fighting_pokemon_that_come_in_later() {
        // 炎のポケモンのワザには働かない。
        let mut game = protein_game(ACTIVE, FIGHTER);
        game.play(PROTEIN);
        let mut fire_only = protein_game(ACTIVE, FIGHTER);
        fire_only.play(PROTEIN);
        fire_only.use_attack(0);
        assert_eq!(fire_only.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(fire_only.damage_counters(OPPONENT), DamageCounters(1));
        // 使ったあとににげて出た闘ポケモンも受ける。
        game.apply(Choice::Retreat);
        if let (YOU, DecisionKind::RetreatEnergy { .. }) = game.waiting() {
            let energy = game.active(YOU).energies()[0];
            game.choose(energy);
        }
        let fighter = game.bench(YOU, 0).card();
        game.choose(fighter);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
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

    fn hourglass_game(you: Side) -> Game {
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
