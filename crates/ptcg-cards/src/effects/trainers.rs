//! トレーナーズの効果文の登録。

use ptcg_engine::{
    CardFilter, CardZone, DeckEnd, Destination, Effect, EnergyType, Expr, PokemonTag, Selection,
    TrainerKind, UseCost, UseEffect, Var,
};

use crate::registry::{Entry, TrainerText, trainer};

/// 山札の上か下から見たカードを入れる変数。
const LOOKED: Var = Var(1);

/// 1 枚。
fn one() -> Selection {
    Selection::Exactly(Expr::Const(1))
}

/// 自分の山札から `filter` のカードを `selection` の数だけ選び、相手に見せて、手札に加える。そして山札を切る。
fn search_to_hand(filter: CardFilter, selection: Selection) -> Effect {
    Effect::search_deck_revealed(filter, selection, Destination::Hand, Var(0))
}

/// 自分の山札の `end` から `count` 枚見て、その中から `filter` のカードを `selection` の数だけ選び、
/// 相手に見せて、手札に加える。残りのカードは山札にもどして切る。
fn look_to_hand(end: DeckEnd, count: u16, filter: CardFilter, selection: Selection) -> Effect {
    Effect::look_and_take_revealed(
        end,
        Expr::Const(count),
        filter,
        selection,
        Destination::Hand,
        LOOKED,
        Var(0),
    )
}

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
    // ハイパーボール
    trainer! {
        "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
         自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
        => UseEffect::new(search_to_hand(CardFilter::Pokemon, one()))
            .cost(UseCost::discard_from_hand(2))
    },
    // ポケパッド
    trainer! {
        "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。\
         そして山札を切る。"
        => search_to_hand(
            CardFilter::Pokemon.except(CardFilter::PokemonWithTag(PokemonTag::RuleBox)),
            one(),
        )
    },
    // ファイトゴング
    trainer! {
        "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び、相手に見せて、\
         手札に加える。そして山札を切る。"
        => search_to_hand(
            CardFilter::BasicPokemon
                .and(CardFilter::PokemonOfType(EnergyType::Fighting))
                .or(CardFilter::BasicEnergyOf(EnergyType::Fighting)),
            one(),
        )
    },
    // メガシグナル
    trainer! {
        "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。そして山札を切る。"
        => search_to_hand(CardFilter::PokemonWithTag(PokemonTag::MegaEx), one())
    },
    // ダークボール
    trainer! {
        "自分の山札を下から7枚見て、その中からポケモンを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
        => look_to_hand(DeckEnd::Bottom, 7, CardFilter::Pokemon, one())
    },
    // ポケギア3.0
    trainer! {
        "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
        => look_to_hand(DeckEnd::Top, 7, CardFilter::Trainer(TrainerKind::Supporter), one())
    },
    // むしとりセット
    trainer! {
        "自分の山札を上から7枚見て、その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、\
         相手に見せて、手札に加える。残りのカードは山札にもどして切る。"
        => look_to_hand(
            DeckEnd::Top,
            7,
            CardFilter::PokemonOfType(EnergyType::Grass)
                .or(CardFilter::BasicEnergyOf(EnergyType::Grass)),
            Selection::UpTo(Expr::Const(2)),
        )
    },
    // 夜のタンカ
    trainer! {
        "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。"
        => Effect::take_cards(
            CardZone::Discard,
            CardFilter::Pokemon.or(CardFilter::BasicEnergy),
            one(),
            Destination::Hand,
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

/// 山札やトラッシュから選んで手札に加えるグッズのテスト。
#[cfg(test)]
mod search_tests {
    use std::sync::Arc;

    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU};
    use ptcg_engine::{
        CardId, CardIdx, Choice, DecisionKind, EnergyType, Event, PokemonTag, PokemonTags, Stage,
        TrainerKind, Zone,
    };

    use crate::data::{BasicEnergy, CardData, Regulation};
    use crate::db::CardDb;
    use crate::testing::{basic, db, energy, trainer};

    const ACTIVE: CardId = CardId(1);
    /// ルールを持たない炎のたねポケモン。
    const MON: CardId = CardId(2);
    /// ポケモンex。
    const EX: CardId = CardId(3);
    /// メガシンカex。
    const MEGA: CardId = CardId(4);
    const FIGHTING: CardId = CardId(5);
    /// 闘の 1 進化ポケモン。
    const FIGHTING_STAGE1: CardId = CardId(6);
    const FIGHTING_ENERGY: CardId = CardId(7);
    const GRASS: CardId = CardId(8);
    const GRASS_ENERGY: CardId = CardId(9);
    const SUPPORTER: CardId = CardId(10);
    /// 基本炎エネルギー。
    const FILL: CardId = CardId(11);
    const ITEM: CardId = CardId(20);

    const HYPER_BALL: &str = "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
                              自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";

    fn pokemon(id: CardId, energy_type: EnergyType, tags: &[PokemonTag]) -> CardData {
        let mut card = basic(id.0, &format!("ポケモン{}", id.0), 100);
        card.pokemon_type = energy_type;
        card.tags = PokemonTags::new(tags.iter().copied()).unwrap();
        CardData::Pokemon(card)
    }

    fn basic_energy(id: CardId, energy_type: EnergyType, name: &str) -> CardData {
        CardData::BasicEnergy(BasicEnergy {
            id,
            name: name.to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: vec![Regulation::Standard],
            energy_type,
        })
    }

    /// 効果文 `text` のグッズ [`ITEM`] と、条件の違うカードを集めたデータベース。
    fn cards(text: &str) -> Arc<CardDb> {
        let mut stage1 = basic(FIGHTING_STAGE1.0, "闘の1進化", 100);
        stage1.pokemon_type = EnergyType::Fighting;
        stage1.stage = Stage::Stage1;
        stage1.evolves_from = Some(format!("ポケモン{}", FIGHTING.0));
        db(vec![
            pokemon(ACTIVE, EnergyType::Fire, &[]),
            pokemon(MON, EnergyType::Fire, &[]),
            pokemon(EX, EnergyType::Fire, &[PokemonTag::Ex, PokemonTag::RuleBox]),
            pokemon(
                MEGA,
                EnergyType::Fire,
                &[PokemonTag::Ex, PokemonTag::MegaEx, PokemonTag::RuleBox],
            ),
            pokemon(FIGHTING, EnergyType::Fighting, &[]),
            CardData::Pokemon(stage1),
            basic_energy(FIGHTING_ENERGY, EnergyType::Fighting, "基本闘エネルギー"),
            pokemon(GRASS, EnergyType::Grass, &[]),
            basic_energy(GRASS_ENERGY, EnergyType::Grass, "基本草エネルギー"),
            trainer(SUPPORTER.0, TrainerKind::Supporter, "サポートの効果文"),
            energy(FILL.0),
            trainer(ITEM.0, TrainerKind::Item, text),
        ])
    }

    /// 手札に [`ITEM`] と `hand`、山札に `deck`（最初が上）、トラッシュに `discard` を置いた対戦。
    fn setup(text: &str, hand: &[CardId], deck: &[CardId], discard: &[CardId]) -> Game {
        let hand = [ITEM].into_iter().chain(hand.iter().copied());
        Scenario::new(cards(text))
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand(hand)
                    .deck(deck.iter().copied())
                    .discard(discard.iter().copied()),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
            .build()
    }

    /// 今の判断で選べるカードの ID。
    fn offered(game: &mut Game) -> Vec<CardId> {
        let mut ids: Vec<CardId> = game
            .decision()
            .choices()
            .iter()
            .filter_map(|choice| {
                if let Choice::Card(card) = *choice {
                    Some(game.id_of(card))
                } else {
                    None
                }
            })
            .collect();
        ids.sort();
        ids
    }

    /// 選べるカードのうち、ID が `id` の最初の 1 枚。
    fn offered_card(game: &mut Game, id: CardId) -> CardIdx {
        game.decision()
            .choices()
            .iter()
            .find_map(|choice| {
                if let Choice::Card(card) = *choice {
                    (game.id_of(card) == id).then_some(card)
                } else {
                    None
                }
            })
            .unwrap()
    }

    fn can_play(game: &mut Game) -> bool {
        let card = game.in_hand(YOU, ITEM);
        game.offers(Choice::Play { card })
    }

    /// 山札を切った数。
    fn shuffles(game: &mut Game) -> usize {
        game.state_mut()
            .take_events()
            .events()
            .filter(|event| matches!(event, Event::DeckShuffled { .. }))
            .count()
    }

    /// `id` の手札のカードを、相手が知っているか。
    fn opponent_knows(game: &Game, id: CardId) -> bool {
        let card = game.in_hand(YOU, id);
        game.state().card(card).unwrap().is_known_by(OPPONENT)
    }

    /// `game` でグッズを使い、選べるカードが `choices` であることを確かめて `take` を選ぶ。
    fn play_and_take(game: &mut Game, choices: &[CardId], take: CardId) {
        game.play(ITEM);
        assert_eq!(offered(game), choices);
        let card = offered_card(game, take);
        game.choose(card);
    }

    #[effect_test(
        "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
         自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn hyper_ball_discards_two_then_searches_a_pokemon() {
        let mut game = setup(HYPER_BALL, &[FILL, GRASS_ENERGY], &[FILL, EX, FILL], &[]);
        game.state_mut().take_events();
        game.play(ITEM);
        assert!(matches!(
            game.waiting(),
            (YOU, DecisionKind::UseCost { .. })
        ));
        for id in [FILL, GRASS_ENERGY] {
            let card = game.in_hand(YOU, id);
            game.choose(card);
        }
        assert_eq!(offered(&mut game), [EX]);
        let ex = offered_card(&mut game, EX);
        game.choose(ex);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [EX]);
        assert!(opponent_knows(&game, EX));
        let mut discard = game.ids(YOU, Zone::Discard);
        discard.sort();
        assert_eq!(discard, [GRASS_ENERGY, FILL, ITEM]);
        assert_eq!(game.ids(YOU, Zone::Deck), [FILL, FILL]);
        assert_eq!(shuffles(&mut game), 1);

        // 手札がほかに 1 枚では払えない。
        let mut game = game_with(HYPER_BALL, &[FILL], &[MON]);
        assert!(!can_play(&mut game));
        // 山札が無ければ、何も変わらないので使えない（上級ガイド p.9）。
        let mut game = game_with(HYPER_BALL, &[FILL, FILL], &[]);
        assert!(!can_play(&mut game));
    }

    fn game_with(text: &str, hand: &[CardId], deck: &[CardId]) -> Game {
        setup(text, hand, deck, &[])
    }

    /// 山札に条件に合うカードが無くても、山札の中身は見えないので使え、0 枚を選んで山札を切って終わる
    /// （上級ガイド p.16）。
    #[test]
    fn deck_search_is_playable_without_a_match_and_may_take_nothing() {
        let mut game = game_with(HYPER_BALL, &[FILL, FILL], &[FILL, FILL]);
        game.state_mut().take_events();
        assert!(can_play(&mut game));
        game.play(ITEM);
        for _ in 0..2 {
            let card = game.in_hand(YOU, FILL);
            game.choose(card);
        }
        // 選べるカードが無いので、判断を出さずに終える。
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.ids(YOU, Zone::Hand).is_empty());
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。\
         そして山札を切る。"
    )]
    fn poke_pad_takes_a_pokemon_without_a_rule() {
        let text = "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、\
                    手札に加える。そして山札を切る。";
        let mut game = game_with(text, &[], &[EX, MEGA, MON, FILL, FIGHTING_STAGE1]);
        play_and_take(&mut game, &[MON, FIGHTING_STAGE1], MON);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [MON]);
        assert!(opponent_knows(&game, MON));
    }

    #[effect_test(
        "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び、相手に見せて、\
         手札に加える。そして山札を切る。"
    )]
    fn fight_gong_takes_a_basic_fighting_pokemon_or_energy() {
        let text = "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び、相手に見せて、\
                    手札に加える。そして山札を切る。";
        let deck = [FIGHTING, FIGHTING_STAGE1, FIGHTING_ENERGY, MON, FILL];
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[FIGHTING, FIGHTING_ENERGY], FIGHTING_ENERGY);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [FIGHTING_ENERGY]);
        assert!(opponent_knows(&game, FIGHTING_ENERGY));
    }

    #[effect_test(
        "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn mega_signal_takes_a_mega_evolution_ex() {
        let text = "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。そして山札を切る。";
        let mut game = game_with(text, &[], &[EX, MON, MEGA]);
        play_and_take(&mut game, &[MEGA], MEGA);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [MEGA]);
        assert!(opponent_knows(&game, MEGA));
    }

    #[effect_test(
        "自分の山札を下から7枚見て、その中からポケモンを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
    )]
    fn dark_ball_looks_at_the_bottom_seven() {
        let text = "自分の山札を下から7枚見て、その中からポケモンを1枚選び、相手に見せて、手札に加える。\
                    残りのカードは山札にもどして切る。";
        // いちばん上の EX は見ない。
        let deck = [EX, GRASS, FILL, FILL, FILL, FILL, FILL, MON];
        let mut game = game_with(text, &[], &deck);
        game.state_mut().take_events();
        play_and_take(&mut game, &[MON, GRASS], GRASS);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [GRASS]);
        assert!(opponent_knows(&game, GRASS));
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 7);
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
    )]
    fn poke_gear_takes_a_supporter_from_the_top_seven() {
        let text = "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。\
                    残りのカードは山札にもどして切る。";
        let deck = [MON, FILL, FILL, SUPPORTER, FILL, FILL, FILL];
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[SUPPORTER], SUPPORTER);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [SUPPORTER]);
        assert!(opponent_knows(&game, SUPPORTER));

        // 8 枚目のサポートは見ない。見た中に無ければ、選ばずに終え、山札を切る。
        let deck = [MON, FILL, FILL, FILL, FILL, FILL, FILL, SUPPORTER];
        let mut game = game_with(text, &[], &deck);
        game.state_mut().take_events();
        game.play(ITEM);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.ids(YOU, Zone::Hand).is_empty());
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札を上から7枚見て、その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、\
         相手に見せて、手札に加える。残りのカードは山札にもどして切る。"
    )]
    fn bug_catching_set_takes_up_to_two_grass_cards() {
        let text = "自分の山札を上から7枚見て、その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、\
                    相手に見せて、手札に加える。残りのカードは山札にもどして切る。";
        let deck = [GRASS_ENERGY, MON, GRASS, FILL];
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[GRASS, GRASS_ENERGY], GRASS);
        let energy = offered_card(&mut game, GRASS_ENERGY);
        game.choose(energy);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        let mut hand = game.ids(YOU, Zone::Hand);
        hand.sort();
        assert_eq!(hand, [GRASS, GRASS_ENERGY]);
        assert!(opponent_knows(&game, GRASS) && opponent_knows(&game, GRASS_ENERGY));

        // 2 枚までなので、1 枚で終えてもよい。
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[GRASS, GRASS_ENERGY], GRASS);
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [GRASS]);
    }

    #[effect_test(
        "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。"
    )]
    fn night_stretcher_takes_a_pokemon_or_basic_energy_from_discard() {
        let text = "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。";
        let mut game = setup(text, &[], &[FILL], &[SUPPORTER, MON, FIGHTING_ENERGY]);
        game.state_mut().take_events();
        play_and_take(&mut game, &[MON, FIGHTING_ENERGY], MON);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [MON]);
        assert!(opponent_knows(&game, MON));
        // 山札は見ないので切らない。
        assert_eq!(shuffles(&mut game), 0);

        // トラッシュは見えるので、合うカードが無ければ使えない。
        let mut game = setup(text, &[], &[FILL], &[SUPPORTER]);
        assert!(!can_play(&mut game));
    }
}
