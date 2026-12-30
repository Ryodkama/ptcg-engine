//! きぜつさせる、山札から進化させる、きぜつの記録、番と番の中でしたことの条件を使う効果文が、対戦で
//! 働くことのテスト（#204）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, CardIdx, Choice, CoinFace::Heads, CoinFace::Tails, DamageCounters,
    DamageMark, DecisionKind, EnergyType, SpecialCondition, Stage, TrainerKind, Zone,
};

use crate::data::{BasicEnergy, CardData, Pokemon};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, energy, trainer};

/// HP 200 のたねポケモン。ワザは 200 ダメージ。
const FIGHTER: CardId = CardId(1);
/// HP 60 のたねポケモン。
const BASIC: CardId = CardId(2);
/// [`BASIC`] の 1 進化。
const STAGE1: CardId = CardId(3);
/// [`BASIC`] の、特性を持つ 1 進化。
const WITH_ABILITY: CardId = CardId(4);
/// [`STAGE1`] の 2 進化。
const STAGE2: CardId = CardId(5);
/// 確かめる効果文のワザか特性を持つポケモン。HP 100。
const HOLDER: CardId = CardId(6);
/// 確かめる効果文のトレーナーズ。
const CARD: CardId = CardId(7);
const FIRE: CardId = CardId(8);
const GRASS: CardId = CardId(9);

fn evolution(id: CardId, name: &str, stage: Stage, from: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.stage = stage;
    pokemon.evolves_from = Some(from.to_owned());
    pokemon
}

fn scenario(holder: Pokemon, card: CardData, turn: u32, you: Side, opponent: Side) -> Scenario {
    let mut fighter = basic(FIGHTER.0, "たたかうポケモン", 200);
    fighter.attacks.push(attack(Some((200, None)), ""));
    let mut with_ability = evolution(WITH_ABILITY, "とくせいポケモン", Stage::Stage1, "たね");
    with_ability.abilities.push(ability(NOT_TESTED));
    let grass = BasicEnergy {
        id: GRASS,
        name: "基本草エネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        energy_type: EnergyType::Grass,
    };
    let cards = vec![
        CardData::Pokemon(fighter),
        CardData::Pokemon(basic(BASIC.0, "たね", 60)),
        CardData::Pokemon(evolution(STAGE1, "いちしんか", Stage::Stage1, "たね")),
        CardData::Pokemon(with_ability),
        CardData::Pokemon(evolution(STAGE2, "にしんか", Stage::Stage2, "いちしんか")),
        CardData::Pokemon(holder),
        card,
        energy(FIRE.0),
        CardData::BasicEnergy(grass),
    ];
    Scenario::new(db(cards))
        .turn(turn)
        .you(you.prizes([FIRE; 6]))
        .opponent(opponent.prizes([FIRE; 6]).deck([FIRE; 9]))
}

fn holder() -> Pokemon {
    basic(HOLDER.0, "ためすポケモン", 100)
}

fn plain_card() -> CardData {
    trainer(CARD.0, TrainerKind::Item, "")
}

/// `text` のワザだけを持つ [`HOLDER`] がバトル場にいる場面。
fn with_attack(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    you: Side,
    opponent: Side,
) -> Scenario {
    let mut holder = holder();
    holder.attacks = vec![attack(damage, text)];
    scenario(holder, plain_card(), 3, you.active(HOLDER), opponent)
}

fn with_ability(text: &str, you: Side, opponent: Side) -> Scenario {
    let mut holder = holder();
    holder.abilities.push(ability(text));
    scenario(holder, plain_card(), 3, you, opponent)
}

fn with_card(kind: TrainerKind, text: &str, turn: u32, you: Side) -> Game {
    let opponent = Side::new().active(FIGHTER);
    let card = trainer(CARD.0, kind, text);
    scenario(holder(), card, turn, you, opponent).build()
}

fn card_of(choice: Choice) -> Option<CardIdx> {
    if let Choice::Card(card) = choice {
        Some(card)
    } else {
        None
    }
}

/// 選べるカードの ID。昇順。
fn offered(game: &mut Game) -> Vec<CardId> {
    let choices = game.decision().choices().to_vec();
    let cards = choices.into_iter().filter_map(card_of);
    let mut ids: Vec<CardId> = cards.map(|card| game.id_of(card)).collect();
    ids.sort();
    ids
}

/// 選べるカードのうち、ID が `id` の最初の 1 枚を選ぶ。
fn choose(game: &mut Game, id: CardId) {
    let choices = game.decision().choices().to_vec();
    let mut cards = choices.into_iter().filter_map(card_of);
    let card = cards.find(|&card| game.id_of(card) == id);
    game.choose(card.unwrap_or_else(|| panic!("{id:?} を選べない")));
}

fn active(game: &Game, player: ptcg_engine::PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

fn assert_main(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

fn can_play(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

/// 自分のポケモンが、前の相手の番にワザのダメージできぜつしたか、きぜつしなかったあとの自分の番。
/// バトルポケモンは、`text` のワザを持つ [`HOLDER`]。
fn after_the_opponents_turn(text: &str, knocked_out: bool) -> Game {
    let plus = Some((30, Some(DamageMark::Plus)));
    let opponent = Side::new().active(FIGHTER);
    if !knocked_out {
        let mut game = with_attack(plus, text, Side::new().deck([FIRE; 9]), opponent).build();
        game.end_turn();
        game.end_turn();
        return game;
    }
    let mut holder = holder();
    holder.attacks = vec![attack(plus, text)];
    let you = Side::new().active(BASIC).bench(HOLDER).deck([FIRE; 9]);
    let mut game = scenario(holder, plain_card(), 3, you, opponent).build();
    game.end_turn();
    game.use_attack(0);
    game.take_prize(0);
    choose(&mut game, HOLDER);
    game
}

/// ダメージの追加と効果のどちらも、前の相手の番にワザのダメージできぜつしていたときだけ（公式 Q&A の
/// カプ・コケコex「リベンジショック」）。
#[effect_test(
    "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、90ダメージ追加し、相手のバトルポケモンをマヒにする。"
)]
fn a_knock_out_in_the_last_turn_adds_damage_and_paralyzes() {
    let text = "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、90ダメージ追加し、相手のバトルポケモンをマヒにする。";
    for (knocked_out, counters) in [(true, 12), (false, 3)] {
        let mut game = after_the_opponents_turn(text, knocked_out);
        assert_main(&mut game);
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        let conditions = game.active(OPPONENT).conditions();
        assert_eq!(conditions.has(SpecialCondition::Paralyzed), knocked_out);
    }
}

/// 6 枚に足りなければ、1 枚もトラッシュせずに失敗する（公式 Q&A のカミツオロチ「オロチブレス」）。
#[effect_test(
    "自分の手札から「基本草エネルギー」を6枚トラッシュし、相手のバトルポケモンをきぜつさせる。6枚トラッシュできないなら、このワザは失敗。"
)]
fn six_energies_are_needed_to_knock_out() {
    let text = "自分の手札から「基本草エネルギー」を6枚トラッシュし、相手のバトルポケモンをきぜつさせる。6枚トラッシュできないなら、このワザは失敗。";
    let game = |energies: usize| {
        let mut hand = vec![GRASS; energies];
        hand.push(FIRE);
        let opponent = Side::new().active(FIGHTER).bench(BASIC);
        with_attack(None, text, Side::new().hand(hand), opponent).build()
    };
    // 手札に足りなければ、選ばずに失敗する。
    let mut few = game(5);
    few.use_attack(0);
    assert_eq!(few.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(few.ids(YOU, Zone::Hand).len(), 6);

    // 足りても、途中でやめれば失敗する。
    let mut stopped = game(7);
    stopped.use_attack(0);
    for _ in 0..5 {
        choose(&mut stopped, GRASS);
    }
    stopped.done();
    assert_eq!(stopped.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(stopped.ids(YOU, Zone::Hand).len(), 8);

    let mut paid = game(7);
    paid.use_attack(0);
    for _ in 0..6 {
        choose(&mut paid, GRASS);
    }
    assert_eq!(paid.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(paid.ids(YOU, Zone::Discard), [GRASS; 6]);
    assert_eq!(paid.ids(OPPONENT, Zone::Discard), [FIGHTER]);
}

const GRAND_TREE: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の場のたねポケモン1匹から進化する1進化ポケモンを、自分の山札から1枚選び、そのポケモンにのせて進化させてよい。進化したなら、続けて2進化ポケモンを1枚選び、進化させてよい。そして山札を切る。（最初の自分の番や、出したばかりのたねポケモンは進化させられない。）";

/// 続けて 2 進化まで進化でき、どちらも選ばなくてよい。出したばかりのたねポケモンは進化させられない（公式
/// Q&A の偉大な大樹）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の場のたねポケモン1匹から進化する1進化ポケモンを、自分の山札から1枚選び、そのポケモンにのせて進化させてよい。進化したなら、続けて2進化ポケモンを1枚選び、進化させてよい。そして山札を切る。（最初の自分の番や、出したばかりのたねポケモンは進化させられない。）"
)]
fn a_stadium_evolves_twice_from_the_deck() {
    let you = || {
        let deck = [FIRE, STAGE2, STAGE1, WITH_ABILITY];
        Side::new()
            .active(BASIC)
            .bench(STAGE1)
            .deck(deck)
            .stadium(CARD)
    };
    let stadium = |turn, side| with_card(TrainerKind::Stadium, GRAND_TREE, turn, side);
    let mut game = stadium(3, you().hand([BASIC]));
    let new = game.in_hand(YOU, BASIC);
    game.apply(Choice::PlayBasic { card: new });
    game.apply(Choice::UseStadium);
    assert_eq!(offered(&mut game), [STAGE1, WITH_ABILITY]);
    choose(&mut game, STAGE1);
    // ベンチの出したばかりの BASIC と、もとからいる STAGE1 は選べない。
    assert_eq!(offered(&mut game), [BASIC]);
    choose(&mut game, BASIC);
    assert_eq!(offered(&mut game), [STAGE2]);
    choose(&mut game, STAGE2);
    assert_main(&mut game);
    assert_eq!(active(&game, YOU), STAGE2);
    assert!(!game.offers(Choice::UseStadium));

    // 選ばなければ、続けて選ばない。
    let mut none = stadium(3, you());
    none.apply(Choice::UseStadium);
    none.done();
    assert_main(&mut none);
    assert_eq!(active(&none, YOU), BASIC);

    // 最初の番と、たねポケモンがいないときは使えない。
    assert!(!stadium(2, you()).offers(Choice::UseStadium));
    let evolved = Side::new().active(STAGE1).deck([STAGE2]).stadium(CARD);
    assert!(!stadium(3, evolved).offers(Choice::UseStadium));

    // 1 進化ポケモンのカードが無いたねポケモンだけなら使えない。あれば、山札に無くても使える。
    let only = |basic| Side::new().active(basic).deck([FIRE]).stadium(CARD);
    assert!(!stadium(3, only(FIGHTER)).offers(Choice::UseStadium));
    assert!(stadium(3, only(BASIC)).offers(Choice::UseStadium));
}

/// 特性を持つ進化先は選べない。最初の番でも使える（公式 Q&A のセイジ）。
#[effect_test(
    "自分の場のポケモン1匹から進化するカード（特性を持つポケモンをのぞく）を、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（対戦準備で出したポケモンや、この番出したばかりのポケモンにも使える。）"
)]
fn a_supporter_evolves_into_a_pokemon_without_abilities() {
    let text = "自分の場のポケモン1匹から進化するカード（特性を持つポケモンをのぞく）を、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（対戦準備で出したポケモンや、この番出したばかりのポケモンにも使える。）";
    let you =
        Side::new()
            .active(BASIC)
            .bench(BASIC)
            .hand([CARD])
            .deck([WITH_ABILITY, STAGE1, STAGE2]);
    let mut game = with_card(TrainerKind::Supporter, text, 2, you);
    game.play(CARD);
    assert_eq!(offered(&mut game), [STAGE1]);
    choose(&mut game, STAGE1);
    assert_eq!(offered(&mut game), [BASIC, BASIC]);
    let bench = game.bench(YOU, 0).card();
    game.choose(bench);
    assert_main(&mut game);
    assert_eq!(active(&game, YOU), BASIC);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), STAGE1);
}

/// 相手のポケモンにダメカンをのせたあと、このポケモンもきぜつする。きぜつは同時に処理し、次の番を行う
/// 相手から先に次のバトルポケモンを出す（公式 Q&A のサマヨール「カースドボム」）。
#[effect_test(
    "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。相手のポケモン1匹に、ダメカンを13個のせる。"
)]
fn an_ability_knocks_out_both_pokemon() {
    let text = "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。相手のポケモン1匹に、ダメカンを13個のせる。";
    let you = Side::new().active(HOLDER).bench(BASIC);
    let opponent = Side::new().active(BASIC).bench(FIGHTER).bench(FIGHTER);
    let mut game = with_ability(text, you, opponent).build();
    let holder = game.active(YOU).card();
    game.apply(Choice::UseAbility {
        pokemon: holder,
        ability: AbilityIndex(0),
    });
    let target = game.active(OPPONENT).card();
    game.choose(target);
    assert_eq!(game.waiting().0, OPPONENT);
    game.take_prize(0);
    assert_eq!(game.waiting().0, YOU);
    game.take_prize(0);
    assert_eq!(game.waiting().0, OPPONENT);
    choose(&mut game, FIGHTER);
    choose(&mut game, BASIC);
    assert_main(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [HOLDER]);
}

/// ワザを使ったポケモンは、コインがオモテのときだけきぜつする（公式 Q&A のマタドガス「もろともボム」）。
#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、自分はコインを1回投げる。オモテなら、ワザを使ったポケモンをきぜつさせる。"
)]
fn a_coin_decides_whether_the_attacker_goes_too() {
    let text = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、自分はコインを1回投げる。オモテなら、ワザを使ったポケモンをきぜつさせる。";
    for (coin, discarded) in [(Heads, vec![FIGHTER]), (Tails, vec![])] {
        let you = Side::new().active(FIGHTER).bench(BASIC);
        let opponent = Side::new().active(HOLDER).bench(BASIC);
        let mut game = with_ability(text, you, opponent).coins([coin]).build();
        game.use_attack(0);
        game.decision();
        assert_eq!(game.ids(YOU, Zone::Discard), discarded, "{coin:?}");
    }
}

/// ベンチの順に、1 匹ずつカードを選ぶ。進化先の無いポケモンは飛ばす。のっているダメカンは残る。
#[effect_test(
    "自分のベンチポケモン全員からそれぞれ進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。"
)]
fn every_benched_pokemon_evolves() {
    let text = "自分のベンチポケモン全員からそれぞれ進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。";
    let you = Side::new()
        .bench(BASIC)
        .bench(FIGHTER)
        .bench(pokemon(STAGE1).counters(2))
        .deck([STAGE2, STAGE1, WITH_ABILITY, FIRE]);
    let mut game = with_attack(None, text, you, Side::new().active(FIGHTER)).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [STAGE1, WITH_ABILITY]);
    choose(&mut game, WITH_ABILITY);
    assert_eq!(offered(&mut game), [STAGE2]);
    choose(&mut game, STAGE2);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    let bench = [0, 1, 2].map(|index| game.id_of(game.bench(YOU, index).card()));
    assert_eq!(bench, [WITH_ABILITY, FIGHTER, STAGE2]);
    assert_eq!(game.bench(YOU, 2).damage_counters(), DamageCounters(2));
}

/// 後攻プレイヤーの最初の番にだけ使える。
#[effect_test(
    "このカードは、後攻プレイヤーの最初の番しか使えない。相手の場のポケモンについているエネルギーを1個選び、相手の手札にもどす。"
)]
fn an_item_only_for_the_second_players_first_turn() {
    let text = "このカードは、後攻プレイヤーの最初の番しか使えない。相手の場のポケモンについているエネルギーを1個選び、相手の手札にもどす。";
    for turn in 1..=4 {
        let you = Side::new().active(BASIC).hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Item, text);
        let opponent = Side::new()
            .active(FIGHTER)
            .bench(pokemon(BASIC).energies([FIRE]));
        let mut game = scenario(holder(), card, turn, you, opponent).build();
        assert_eq!(can_play(&mut game), turn == 2, "{turn}");
        if turn == 2 {
            game.play(CARD);
            choose(&mut game, FIRE);
            assert_main(&mut game);
            assert_eq!(game.ids(OPPONENT, Zone::Hand), [FIRE]);
        }
    }
}

/// 進化するカードが手札に無ければ使えず、あれば 1 枚を選ぶ。何も変わらない使い方はできない（上級ガイド
/// p.40〜41）。出したばかりでも進化できる（公式 Q&A のボクレー「うらみしんか」）。
#[effect_test(
    "自分の番に1回使える。このポケモンから進化するカードを、自分の手札から1枚選び、このポケモンにのせて進化させる。その後、進化させたポケモンに、ダメカンを2個のせる。（最初の自分の番には使えない。）"
)]
fn an_ability_that_evolves_from_the_hand_needs_a_card() {
    const EVOLVED: CardId = CardId(10);
    let text = "自分の番に1回使える。このポケモンから進化するカードを、自分の手札から1枚選び、このポケモンにのせて進化させる。その後、進化させたポケモンに、ダメカンを2個のせる。（最初の自分の番には使えない。）";
    let game = |turn, hand: &[CardId]| {
        let mut holder = holder();
        holder.abilities.push(ability(text));
        let evolved = evolution(EVOLVED, "しんか", Stage::Stage1, "ためすポケモン");
        let you = Side::new().active(FIGHTER).hand([HOLDER]);
        let you = you.hand(hand.iter().copied());
        let opponent = Side::new().active(FIGHTER);
        let mut game = scenario(holder, CardData::Pokemon(evolved), turn, you, opponent).build();
        let card = game.in_hand(YOU, HOLDER);
        game.apply(Choice::PlayBasic { card });
        let choice = Choice::UseAbility {
            pokemon: card,
            ability: AbilityIndex(0),
        };
        (game, choice)
    };
    for (turn, hand, usable) in [
        (3, &[EVOLVED][..], true),
        (3, &[STAGE1], false),
        (3, &[], false),
        (2, &[EVOLVED], false),
    ] {
        let (mut game, choice) = game(turn, hand);
        assert_eq!(game.offers(choice), usable, "{turn} {hand:?}");
    }
    let (mut game, choice) = game(3, &[STAGE1, EVOLVED, EVOLVED]);
    game.apply(choice);
    assert!(!game.offers(Choice::Done));
    // 同じカードは 1 つの選択肢にまとまる。
    assert_eq!(offered(&mut game), [EVOLVED]);
    choose(&mut game, EVOLVED);
    assert_main(&mut game);
    let evolved = game.bench(YOU, 0);
    assert_eq!(game.id_of(evolved.card()), EVOLVED);
    assert_eq!(evolved.damage_counters(), DamageCounters(2));
}

/// ワザの効果でベンチに入れ替わってからきぜつしても働く。新しいバトルポケモンにはつけ替えられず（公式 Q&A の
/// ミガルーサ「みをきるおもい」）、このポケモン自身にも「つけ替える」ことはできない。
#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、このポケモンについている水エネルギーを2枚まで選び、ベンチポケモン1匹につけ替える。"
)]
fn a_knocked_out_pokemon_moves_its_energies_to_another_benched_pokemon() {
    const WATER: CardId = CardId(10);
    let text = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、このポケモンについている水エネルギーを2枚まで選び、ベンチポケモン1匹につけ替える。";
    for (switches, bench, asks) in [
        (false, 0, false),
        (false, 1, true),
        (true, 1, false),
        (true, 2, true),
    ] {
        let mut holder = holder();
        holder.abilities.push(ability(text));
        let switch = "相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］";
        let mut fighter = basic(FIGHTER.0, "たたかうポケモン", 200);
        let effect = if switches { switch } else { "" };
        fighter.attacks.push(attack(Some((200, None)), effect));
        let water = BasicEnergy {
            id: WATER,
            name: "基本水エネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            energy_type: EnergyType::Water,
        };
        let cards = vec![
            CardData::Pokemon(holder),
            CardData::Pokemon(fighter),
            CardData::Pokemon(basic(BASIC.0, "たね", 60)),
            CardData::BasicEnergy(water),
            energy(FIRE.0),
        ];
        let hurt = pokemon(HOLDER).energies([WATER, FIRE, WATER]);
        let opponent = (0..bench).fold(Side::new().active(hurt), |side, _| side.bench(BASIC));
        let mut game = Scenario::new(db(cards))
            .turn(3)
            .you(Side::new().active(FIGHTER).prizes([FIRE; 6]))
            .opponent(opponent.prizes([FIRE; 6]).deck([FIRE; 9]))
            .build();
        game.use_attack(0);
        if switches {
            choose(&mut game, BASIC);
        }
        if asks {
            assert_eq!(offered(&mut game), [WATER, WATER], "{switches} {bench}");
            choose(&mut game, WATER);
            choose(&mut game, WATER);
            // 選べるのが 1 匹だけでも、選ぶ。
            assert_eq!(offered(&mut game), [BASIC], "{switches} {bench}");
            choose(&mut game, BASIC);
        }
        if bench > 0 {
            assert_eq!(
                game.waiting(),
                (YOU, DecisionKind::TakePrize { count: 1 }),
                "{switches} {bench}"
            );
        } else {
            game.step();
        }
        let left = if asks { 1 } else { 3 };
        let discard = game.ids(OPPONENT, Zone::Discard);
        assert_eq!(discard.len(), left + 1, "{switches} {bench}");
    }
}
