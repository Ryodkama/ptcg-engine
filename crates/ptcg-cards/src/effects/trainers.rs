//! トレーナーズの効果文の登録。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cond, Destination, Effect, Expr, Flips, PlayerSpec,
    PokemonFilter, PokemonGroup, PokemonTag, Selection, Target, Var,
};

use crate::registry::{Entry, TrainerText, trainer};

/// コインの結果を入れる変数。
const COINS: Var = Var(1);
/// 選んだポケモンを入れる変数。
const CHOSEN: Var = Var(2);
/// 選んだカードや、動かすカードを入れる変数。
const CARDS: Var = Var(3);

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
    // ボスの指令
    trainer! {
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
        => Effect::gust_opponent(CHOSEN)
    },
    // ポケモンいれかえ
    trainer! {
        "自分のバトルポケモンをベンチポケモンと入れ替える。"
        => Effect::switch_own_active(CHOSEN)
    },
    // クラッシュハンマー。「1個」は 1 枚と数える（docs/design-cards.md 4 章）。
    trainer! {
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
        => Effect::seq([
            Effect::FlipCoins {
                flips: Flips::Times(Expr::Const(1)),
                store: COINS,
            },
            Effect::when(
                Cond::heads(COINS),
                Effect::discard_energy(
                    Target::Field(PlayerSpec::Opponent),
                    Selection::Exactly(Expr::Const(1)),
                    CARDS,
                ),
            ),
        ])
    },
    // ミツルの思いやり。ダメカンののっていないポケモンも選べるが、回復しなければ「その後」は行わない
    // （上級ガイド p.61）。
    trainer! {
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
        => Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::Tag(PokemonTag::MegaEx),
                selection: Selection::Exactly(Expr::Const(1)),
                store: CHOSEN,
            },
            Effect::Heal {
                target: Target::Chosen(CHOSEN),
                amount: Expr::Mul(
                    Box::new(Expr::DamageCounters(Target::Chosen(CHOSEN))),
                    Box::new(Expr::Const(10)),
                ),
            }
            .and_then(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Chosen(CHOSEN)),
                    filter: CardFilter::Any,
                    store: CARDS,
                },
                Effect::MoveCards {
                    cards: CARDS,
                    to: Destination::Hand,
                },
            ])),
        ])
    },
    // ふしぎなアメ。括弧書きの制限は、選ぶ元の条件が持つ。
    trainer! {
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
        => Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                filter: CardFilter::SkipsStage1,
                selection: Selection::Exactly(Expr::Const(1)),
                store: CARDS,
            },
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::SkipsStage1Into(CARDS),
                selection: Selection::Exactly(Expr::Const(1)),
                store: CHOSEN,
            },
            Effect::Evolve {
                card: CARDS,
                pokemon: CHOSEN,
            },
        ])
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

/// 入れ替え、エネルギーのトラッシュ、回復、ふしぎなアメのテスト（#122）。
#[cfg(test)]
mod field_tests {
    use std::sync::Arc;

    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, Choice, CoinFace, DecisionKind, PokemonTag, PokemonTags, Stage, TrainerKind, Zone,
    };

    use crate::data::{CardData, Pokemon};
    use crate::db::CardDb;
    use crate::testing::{basic, db, energy, trainer};

    const ACTIVE: CardId = CardId(1);
    const BENCHED: CardId = CardId(2);
    const OTHER: CardId = CardId(3);
    const FILL: CardId = CardId(4);
    const CARD: CardId = CardId(5);
    const MEGA: CardId = CardId(6);
    const STAGE1: CardId = CardId(7);
    const STAGE2: CardId = CardId(8);

    const BOSS: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    const SWITCH: &str = "自分のバトルポケモンをベンチポケモンと入れ替える。";
    const HAMMER: &str = "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。";
    const KINDNESS: &str = "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。";
    const CANDY: &str = "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）";

    /// `text` のトレーナーズ（ID は [`CARD`]）と、試すためのポケモンとエネルギー。
    fn cards(kind: TrainerKind, text: &str) -> Arc<CardDb> {
        let mut mega = basic(MEGA.0, "メガのポケモン", 300);
        mega.tags =
            PokemonTags::new([PokemonTag::RuleBox, PokemonTag::Ex, PokemonTag::MegaEx]).unwrap();
        let stage1 = Pokemon {
            stage: Stage::Stage1,
            evolves_from: Some("バトルのポケモン".to_owned()),
            ..basic(STAGE1.0, "1進化のポケモン", 100)
        };
        let stage2 = Pokemon {
            stage: Stage::Stage2,
            evolves_from: Some("1進化のポケモン".to_owned()),
            ..basic(STAGE2.0, "2進化のポケモン", 150)
        };
        db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "バトルのポケモン", 100)),
            CardData::Pokemon(basic(BENCHED.0, "ベンチのポケモン", 60)),
            CardData::Pokemon(basic(OTHER.0, "ほかのポケモン", 60)),
            energy(FILL.0),
            trainer(CARD.0, kind, text),
            CardData::Pokemon(mega),
            CardData::Pokemon(stage1),
            CardData::Pokemon(stage2),
        ])
    }

    fn playable(game: &mut Game) -> bool {
        let card = game.in_hand(YOU, CARD);
        game.offers(Choice::Play { card })
    }

    #[effect_test("相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。")]
    fn boss_switches_in_the_chosen_opponent_bench_pokemon() {
        let mut game = Scenario::new(cards(TrainerKind::Supporter, BOSS))
            .you(Side::new().active(ACTIVE).hand([CARD]))
            .opponent(Side::new().active(ACTIVE).bench(BENCHED).bench(OTHER))
            .build();
        let old = game.active(OPPONENT).card();
        let chosen = game.bench(OPPONENT, 1).card();
        game.play(CARD);
        assert_eq!(game.waiting().0, YOU);
        game.choose(chosen);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(OPPONENT).card(), chosen);
        assert_eq!(game.bench(OPPONENT, 1).card(), old);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test("相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。")]
    fn boss_cannot_be_played_without_opponent_bench() {
        let mut game = Scenario::new(cards(TrainerKind::Supporter, BOSS))
            .you(Side::new().active(ACTIVE).bench(BENCHED).hand([CARD]))
            .opponent(Side::new().active(ACTIVE))
            .build();
        assert!(!playable(&mut game));
    }

    #[effect_test("自分のバトルポケモンをベンチポケモンと入れ替える。")]
    fn switch_puts_the_chosen_own_bench_pokemon_into_active() {
        let mut game = Scenario::new(cards(TrainerKind::Item, SWITCH))
            .you(
                Side::new()
                    .active(ACTIVE)
                    .bench(BENCHED)
                    .bench(OTHER)
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE).bench(BENCHED))
            .build();
        let old = game.active(YOU).card();
        let chosen = game.bench(YOU, 1).card();
        game.play(CARD);
        assert_eq!(game.waiting().0, YOU);
        game.choose(chosen);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).card(), chosen);
        assert_eq!(game.bench(YOU, 1).card(), old);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
        // 相手の場は変わらない。
        assert_eq!(game.id_of(game.active(OPPONENT).card()), ACTIVE);
    }

    #[effect_test("自分のバトルポケモンをベンチポケモンと入れ替える。")]
    fn switch_cannot_be_played_without_own_bench() {
        let mut game = Scenario::new(cards(TrainerKind::Item, SWITCH))
            .you(Side::new().active(ACTIVE).hand([CARD]))
            .opponent(Side::new().active(ACTIVE).bench(BENCHED))
            .build();
        assert!(!playable(&mut game));
    }

    fn hammer_game(coin: CoinFace) -> Game {
        Scenario::new(cards(TrainerKind::Item, HAMMER))
            .you(Side::new().active(ACTIVE).hand([CARD]))
            .opponent(
                Side::new()
                    .active(pokemon(ACTIVE).energies([FILL]))
                    .bench(pokemon(BENCHED).energies([FILL])),
            )
            .coins([coin])
            .build()
    }

    #[effect_test(
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
    )]
    fn hammer_discards_a_chosen_energy_from_any_opponent_pokemon_on_heads() {
        let mut game = hammer_game(CoinFace::Heads);
        let on_bench = game.bench(OPPONENT, 0).energies()[0];
        let on_active = game.active(OPPONENT).energies()[0];
        game.play(CARD);
        assert_eq!(game.waiting().0, YOU);
        assert!(game.offers(Choice::Card(on_active)));
        game.choose(on_bench);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.bench(OPPONENT, 0).energies().is_empty());
        assert_eq!(game.active(OPPONENT).energies(), [on_active]);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [FILL]);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test(
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
    )]
    fn hammer_does_nothing_on_tails() {
        let mut game = hammer_game(CoinFace::Tails);
        game.play(CARD);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(OPPONENT).energies().len(), 1);
        assert_eq!(game.bench(OPPONENT, 0).energies().len(), 1);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test(
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
    )]
    fn hammer_cannot_be_played_without_opponent_energy() {
        // 自分のポケモンのエネルギーは選べない。
        let mut game = Scenario::new(cards(TrainerKind::Item, HAMMER))
            .you(
                Side::new()
                    .active(pokemon(ACTIVE).energies([FILL]))
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE).bench(BENCHED))
            .build();
        assert!(!playable(&mut game));
    }

    fn kindness_game() -> Game {
        Scenario::new(cards(TrainerKind::Supporter, KINDNESS))
            .you(
                Side::new()
                    .active(pokemon(MEGA).energies([FILL, FILL]).counters(12))
                    .bench(pokemon(MEGA).energies([FILL]))
                    .bench(pokemon(BENCHED).counters(3))
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE))
            .build()
    }

    #[effect_test(
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
    )]
    fn kindness_heals_a_mega_ex_fully_and_returns_its_energy_to_hand() {
        let mut game = kindness_game();
        let mega = game.active(YOU).card();
        let not_mega = game.bench(YOU, 1).card();
        game.play(CARD);
        assert!(!game.offers(Choice::Card(not_mega)));
        game.choose(mega);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).damage_counters().0, 0);
        assert!(game.active(YOU).energies().is_empty());
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL, FILL]);
        // ほかのポケモンは変わらない。
        assert_eq!(game.bench(YOU, 0).energies().len(), 1);
        assert_eq!(game.bench(YOU, 1).damage_counters().0, 3);
    }

    #[effect_test(
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
    )]
    fn kindness_keeps_energy_when_nothing_is_healed() {
        let mut game = kindness_game();
        let undamaged = game.bench(YOU, 0).card();
        game.play(CARD);
        game.choose(undamaged);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).energies().len(), 1);
        assert_eq!(game.active(YOU).damage_counters().0, 12);
        assert!(game.ids(YOU, Zone::Hand).is_empty());
    }

    #[effect_test(
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
    )]
    fn kindness_cannot_be_played_without_a_damaged_mega_ex() {
        let mut game = Scenario::new(cards(TrainerKind::Supporter, KINDNESS))
            .you(
                Side::new()
                    .active(pokemon(MEGA).energies([FILL]))
                    .bench(pokemon(BENCHED).counters(3))
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE))
            .build();
        assert!(!playable(&mut game));
    }

    fn candy_game(turn: u32, you: Side) -> Game {
        Scenario::new(cards(TrainerKind::Item, CANDY))
            .you(you)
            .opponent(Side::new().active(ACTIVE))
            .turn(turn)
            .build()
    }

    fn choices(game: &mut Game) -> Vec<Choice> {
        game.decision().choices().to_vec()
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_evolves_a_basic_pokemon_into_stage2() {
        let mut game = candy_game(
            3,
            Side::new()
                .active(OTHER)
                .bench(ACTIVE)
                .hand([CARD, STAGE1, STAGE2]),
        );
        let basic = game.bench(YOU, 0).card();
        let stage2 = game.in_hand(YOU, STAGE2);
        game.play(CARD);
        // 1 進化のカードは選べない。
        assert_eq!(choices(&mut game), [Choice::Card(stage2), Choice::Done]);
        game.choose(stage2);
        assert_eq!(choices(&mut game), [Choice::Card(basic)]);
        game.choose(basic);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        let evolved = game.bench(YOU, 0);
        assert_eq!(evolved.card(), stage2);
        assert_eq!(evolved.evolved_from(), [basic]);
        assert_eq!(game.ids(YOU, Zone::Hand), [STAGE1]);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_cannot_be_played_on_the_first_turns() {
        for turn in [1, 2] {
            let mut game = candy_game(turn, Side::new().active(ACTIVE).hand([CARD, STAGE2]));
            assert!(!playable(&mut game), "{turn} 番目の番");
        }
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_skips_pokemon_put_into_play_this_turn() {
        let mut game = candy_game(4, Side::new().active(OTHER).hand([CARD, STAGE2, ACTIVE]));
        let played = game.in_hand(YOU, ACTIVE);
        game.apply(Choice::PlayBasic { card: played });
        assert!(!playable(&mut game));

        let mut game = candy_game(4, Side::new().active(ACTIVE).hand([CARD, STAGE2, ACTIVE]));
        let old = game.active(YOU).card();
        let played = game.in_hand(YOU, ACTIVE);
        game.apply(Choice::PlayBasic { card: played });
        game.play(CARD);
        game.choose(game.in_hand(YOU, STAGE2));
        assert_eq!(choices(&mut game), [Choice::Card(old)]);
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_cannot_be_played_without_a_matching_stage2() {
        // 2 進化の進化元の 1 進化は、場のたねポケモンから進化しない。
        let mut game = candy_game(3, Side::new().active(BENCHED).hand([CARD, STAGE2, STAGE1]));
        assert!(!playable(&mut game));
        // 1 進化を重ねることはできない。
        let mut game = candy_game(3, Side::new().active(ACTIVE).hand([CARD, STAGE1]));
        assert!(!playable(&mut game));
    }
}
