//! #218 で読めるようにした効果文が、対戦で働くことのテスト。効果文の全体の型は 1 つずつ、句の型は
//! しくみごとに確かめる。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, CardIdx, CardTag, CardTags, Choice, CoinFace, CoinFace::Heads,
    CoinFace::Tails, DamageCounters, DamageMark, DecisionKind, EnergyType, PlayerId, RetreatCost,
    SpecialCondition, Stage, TrainerKind, Zone,
};

use crate::data::{BasicEnergy, CardData, Pokemon, SpecialEnergy};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, trainer};

/// 50 ダメージのワザを持つ、HP 200 の炎ポケモン。
pub(super) const FIGHTER: CardId = CardId(1);
/// 確かめる効果文のワザか特性を持つ、HP 200 の炎ポケモン。
pub(super) const USER: CardId = CardId(2);
/// 確かめる効果文のトレーナーズ。
pub(super) const CARD: CardId = CardId(3);
/// HP 100 の炎のたねポケモン「ふつう」。
pub(super) const PLAIN: CardId = CardId(4);
/// 「ふつう」から進化する。
pub(super) const EVOLVED: CardId = CardId(5);
/// HP 100 の悪ポケモン。
pub(super) const DARK: CardId = CardId(6);
/// HP 100 の超ポケモン。
pub(super) const PSYCHIC: CardId = CardId(7);
/// HP 200 の「ポケモンex」。
pub(super) const EX: CardId = CardId(8);
/// グッズ。使わない。
pub(super) const ITEM: CardId = CardId(9);
pub(super) const FIRE: CardId = CardId(10);
pub(super) const GRASS: CardId = CardId(11);
pub(super) const LIGHTNING: CardId = CardId(12);
pub(super) const DARKNESS: CardId = CardId(13);
pub(super) const PSYCHIC_ENERGY: CardId = CardId(14);

pub(super) const WATER: CardId = CardId(15);
pub(super) const FIGHTING: CardId = CardId(16);
/// HP 100 のたねポケモン。次の 4 つも同じ。
pub(super) const DRAGON: CardId = CardId(17);
pub(super) const LIGHTNING_POKEMON: CardId = CardId(18);
pub(super) const GRASS_POKEMON: CardId = CardId(19);
pub(super) const COLORLESS: CardId = CardId(20);
/// 「テラスタル」のポケモン。
pub(super) const TERA: CardId = CardId(21);
/// 「古代」のポケモン。50 ダメージのワザを持つ。次の 3 つも同じ。
pub(super) const ANCIENT: CardId = CardId(22);
pub(super) const MEGA_DARK: CardId = CardId(23);
pub(super) const MEGA_FIRE: CardId = CardId(24);
/// 特性を持つ、HP 200 のポケモン。
pub(super) const GIFTED: CardId = CardId(25);
/// つけているポケモンが、ワザの効果を受けない特殊エネルギー。
pub(super) const MIST: CardId = CardId(26);
/// 「ポケモンのどうぐ」。
pub(super) const TOOL: CardId = CardId(27);
pub(super) const SUPPORTER: CardId = CardId(28);
pub(super) const STADIUM: CardId = CardId(29);

const MEGA: [CardTag; 3] = [CardTag::MegaEx, CardTag::Ex, CardTag::RuleBox];
const MIST_TEXT: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）";
const TOOL_TEXT: &str = "このカードをつけているポケモンが、相手の特性を持つポケモンから受けるワザのダメージは「-30」される。";

pub(super) const PLUS: Option<DamageMark> = Some(DamageMark::Plus);

pub(super) fn of_type(id: CardId, name: &str, pokemon_type: EnergyType) -> CardData {
    let mut pokemon = basic(id.0, name, 100);
    pokemon.pokemon_type = pokemon_type;
    CardData::Pokemon(pokemon)
}

fn tagged(id: CardId, name: &str, pokemon_type: EnergyType, tags: &[CardTag]) -> CardData {
    let mut pokemon = basic(id.0, name, 100);
    pokemon.pokemon_type = pokemon_type;
    pokemon.tags = CardTags::new(tags.iter().copied()).unwrap();
    pokemon.attacks.push(attack(Some((50, None)), ""));
    CardData::Pokemon(pokemon)
}

pub(super) fn basic_energy(id: CardId, name: &str, energy_type: EnergyType) -> CardData {
    CardData::BasicEnergy(BasicEnergy {
        id,
        name: format!("基本{name}エネルギー"),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        energy_type,
    })
}

pub(super) fn user() -> Pokemon {
    basic(USER.0, "ためす", 200)
}

pub(super) fn scenario(user: Pokemon, card: CardData, you: Side, opponent: Side) -> Scenario {
    scenario_with(user, card, Vec::new(), you, opponent)
}

/// `extra` のカードもある場面。効果文が名前で指すカードを足すのに使う。
pub(super) fn scenario_with(
    user: Pokemon,
    card: CardData,
    extra: Vec<CardData>,
    you: Side,
    opponent: Side,
) -> Scenario {
    use EnergyType as T;
    let mut fighter = basic(FIGHTER.0, "たたかう", 200);
    fighter.attacks.push(attack(Some((50, None)), ""));
    let mut evolved = basic(EVOLVED.0, "しんか", 200);
    evolved.stage = Stage::Stage1;
    evolved.evolves_from = Some("ふつう".to_owned());
    let mut ex = basic(EX.0, "たねex", 200);
    ex.tags = CardTags::new([CardTag::Ex, CardTag::RuleBox]).unwrap();
    let mut gifted = basic(GIFTED.0, "とくべつ", 200);
    gifted.abilities.push(ability(NOT_TESTED));
    gifted.attacks.push(attack(Some((50, None)), ""));
    let mut cards = vec![
        CardData::Pokemon(fighter),
        CardData::Pokemon(user),
        card,
        CardData::Pokemon(basic(PLAIN.0, "ふつう", 100)),
        CardData::Pokemon(evolved),
        of_type(DARK, "あく", T::Darkness),
        of_type(PSYCHIC, "ちょう", T::Psychic),
        CardData::Pokemon(ex),
        trainer(ITEM.0, TrainerKind::Item, ""),
        basic_energy(FIRE, "炎", T::Fire),
        basic_energy(GRASS, "草", T::Grass),
        basic_energy(LIGHTNING, "雷", T::Lightning),
        basic_energy(DARKNESS, "悪", T::Darkness),
        basic_energy(PSYCHIC_ENERGY, "超", T::Psychic),
        basic_energy(WATER, "水", T::Water),
        basic_energy(FIGHTING, "闘", T::Fighting),
        of_type(DRAGON, "りゅう", T::Dragon),
        of_type(LIGHTNING_POKEMON, "かみなり", T::Lightning),
        of_type(GRASS_POKEMON, "くさ", T::Grass),
        of_type(COLORLESS, "むしょく", T::Colorless),
        tagged(TERA, "けっしょう", T::Fire, &[CardTag::Terastal]),
        tagged(ANCIENT, "こだい", T::Fire, &[CardTag::Ancient]),
        tagged(MEGA_DARK, "メガあく", T::Darkness, &MEGA),
        tagged(MEGA_FIRE, "メガほのお", T::Fire, &MEGA),
        CardData::Pokemon(gifted),
        CardData::SpecialEnergy(SpecialEnergy {
            id: MIST,
            name: "まもるエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: MIST_TEXT.to_owned(),
        }),
        trainer(TOOL.0, TrainerKind::Tool, TOOL_TEXT),
        trainer(SUPPORTER.0, TrainerKind::Supporter, ""),
        trainer(STADIUM.0, TrainerKind::Stadium, NOT_TESTED),
    ];
    cards.extend(extra);
    Scenario::new(db(cards)).turn(3).you(you).opponent(opponent)
}

pub(super) fn plain_card() -> CardData {
    trainer(CARD.0, TrainerKind::Item, "")
}

/// サイドが 6 枚ある盤面。
pub(super) fn side() -> Side {
    Side::new().prizes([FIRE; 6])
}

pub(super) fn foe() -> Side {
    side().active(FIGHTER).deck([FIRE; 9])
}

/// `text` のワザだけを持つ [`USER`] がいる場面。
pub(super) fn with_attack(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    you: Side,
    opponent: Side,
) -> Scenario {
    let mut user = user();
    user.attacks.push(attack(damage, text));
    scenario(user, plain_card(), you, opponent)
}

/// `text` の特性と、50 ダメージのワザを持つ [`USER`] がいる場面。
pub(super) fn with_ability(text: &str, you: Side, opponent: Side) -> Scenario {
    let mut user = user();
    user.abilities.push(ability(text));
    user.attacks.push(attack(Some((50, None)), ""));
    scenario(user, plain_card(), you, opponent)
}

pub(super) fn with_card(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Scenario {
    scenario(user(), trainer(CARD.0, kind, text), you, opponent)
}

pub(super) fn item(text: &str, you: Side) -> Scenario {
    with_card(TrainerKind::Item, text, you, foe())
}

pub(super) fn supporter(text: &str, you: Side, opponent: Side) -> Scenario {
    with_card(TrainerKind::Supporter, text, you, opponent)
}

pub(super) fn card_of(choice: Choice) -> Option<CardIdx> {
    if let Choice::Card(card) = choice {
        Some(card)
    } else {
        None
    }
}

/// 選べるカードの ID。昇順。
pub(super) fn offered(game: &mut Game) -> Vec<CardId> {
    let choices = game.decision().choices().to_vec();
    let cards = choices.into_iter().filter_map(card_of);
    let mut ids: Vec<CardId> = cards.map(|card| game.id_of(card)).collect();
    ids.sort();
    ids
}

/// 選べるカードのうち、ID が `id` の最初の 1 枚を選ぶ。
pub(super) fn choose(game: &mut Game, id: CardId) {
    let choices = game.decision().choices().to_vec();
    let mut cards = choices.into_iter().filter_map(card_of);
    let card = cards.find(|&card| game.id_of(card) == id);
    game.choose(card.unwrap_or_else(|| panic!("{id:?} を選べない")));
}

pub(super) fn assert_main(game: &mut Game, player: PlayerId) {
    assert_eq!(game.waiting(), (player, DecisionKind::MainAction));
}

pub(super) fn can_play(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

pub(super) fn ability_of(pokemon: CardIdx) -> Choice {
    Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    }
}

pub(super) fn active_ability(game: &Game) -> Choice {
    ability_of(game.active(YOU).card())
}

pub(super) fn active(game: &Game, player: PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

pub(super) fn bench_counters(game: &Game, player: PlayerId, index: usize) -> u16 {
    game.bench(player, index).damage_counters().0
}

pub(super) fn count(game: &Game, player: PlayerId, zone: Zone) -> usize {
    game.ids(player, zone).len()
}

pub(super) fn energies(game: &Game, player: PlayerId) -> usize {
    game.active(player).energies().len()
}

/// 今の番を終え、相手の番も何もせずに終える。
pub(super) fn next_own_turn(game: &mut Game) {
    game.end_turn();
    game.end_turn();
    assert_main(game, YOU);
}

// --- 効果文の全体の型：特性 ---

/// バトル場でだけ使える。グッズだけを選べて、残りは山札にもどす。
#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から6枚見る。その中からグッズを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。"
)]
fn an_active_pokemon_finds_an_item_in_the_top_cards() {
    let text = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から6枚見る。その中からグッズを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。";
    let deck = [FIRE, ITEM, FIRE, FIRE, FIRE, FIRE, ITEM];
    let you = || side().deck(deck);
    let mut benched = with_ability(text, you().active(PLAIN).bench(USER), foe()).build();
    let pokemon = benched.bench(YOU, 0).card();
    assert!(!benched.offers(ability_of(pokemon)));

    let mut game = with_ability(text, you().active(USER), foe()).build();
    game.apply(active_ability(&game));
    // 7 枚目のグッズは見ていない。
    assert_eq!(offered(&mut game), [ITEM]);
    choose(&mut game, ITEM);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [ITEM]);
    assert_eq!(count(&game, YOU, Zone::Deck), 6);
}

/// 払えるエネルギーがあり、引けるときだけ使える。
#[effect_test(
    "自分の番に、このポケモンについている「基本雷エネルギー」を1個トラッシュするなら、1回使える。自分の手札が6枚になるように、山札を引く。"
)]
fn discarding_an_attached_energy_draws_up_to_six() {
    let text = "自分の番に、このポケモンについている「基本雷エネルギー」を1個トラッシュするなら、1回使える。自分の手札が6枚になるように、山札を引く。";
    let game = |energy: CardId, hand: usize| {
        let you = side().active(pokemon(USER).energies([energy, FIRE]));
        let you = you.hand(vec![FIRE; hand]).deck([FIRE; 9]);
        with_ability(text, you, foe()).build()
    };
    for (energy, hand, usable) in [
        (LIGHTNING, 5, true),
        (FIRE, 5, false),
        (LIGHTNING, 6, false),
    ] {
        let mut game = game(energy, hand);
        assert_eq!(
            game.offers(active_ability(&game)),
            usable,
            "{energy:?} {hand}"
        );
    }
    let mut game = game(LIGHTNING, 2);
    game.apply(active_ability(&game));
    choose(&mut game, LIGHTNING);
    assert_main(&mut game, YOU);
    assert_eq!(count(&game, YOU, Zone::Hand), 6);
    assert_eq!(game.ids(YOU, Zone::Discard), [LIGHTNING]);
}

/// 手札が 6 枚以上なら使えない（公式 Q&A のウェーニバル「アップテンポ」）。
#[effect_test(
    "自分の番に、自分の手札を1枚山札の下にもどすなら、1回使える。自分の手札が5枚になるように、山札を引く。"
)]
fn returning_a_hand_card_draws_up_to_five() {
    let text = "自分の番に、自分の手札を1枚山札の下にもどすなら、1回使える。自分の手札が5枚になるように、山札を引く。";
    let game = |hand: usize| {
        let you = side().active(USER).hand(vec![FIRE; hand]).deck([GRASS; 9]);
        with_ability(text, you, foe()).build()
    };
    for (hand, usable) in [(0, false), (1, true), (5, true), (6, false)] {
        let mut game = game(hand);
        assert_eq!(game.offers(active_ability(&game)), usable, "{hand}");
    }
    let mut game = game(5);
    game.apply(active_ability(&game));
    choose(&mut game, FIRE);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE, FIRE, FIRE, FIRE, GRASS]);
    assert_eq!(count(&game, YOU, Zone::Deck), 9);
}

/// 残り HP が 20 のポケモンは選べない（公式 Q&A のサーナイトex「サイコエンブレイス」）。
#[effect_test(
    "自分の番に何回でも使える。自分のトラッシュから「基本超エネルギー」を1枚選び、自分の超ポケモンにつける。その後、つけたポケモンにダメカンを2個のせる。（きぜつするポケモンに、この特性は使えない。）"
)]
fn energy_from_the_discard_never_knocks_out_the_receiver() {
    let text = "自分の番に何回でも使える。自分のトラッシュから「基本超エネルギー」を1枚選び、自分の超ポケモンにつける。その後、つけたポケモンにダメカンを2個のせる。（きぜつするポケモンに、この特性は使えない。）";
    let game = |counters: [u16; 2]| {
        let you = side().active(USER).discard([PSYCHIC_ENERGY; 3]);
        let you = counters
            .into_iter()
            .fold(you, |you, n| you.bench(pokemon(PSYCHIC).counters(n)));
        with_ability(text, you, foe()).build()
    };
    let mut none = game([8, 9]);
    assert!(!none.offers(active_ability(&none)));

    let mut game = game([7, 8]);
    game.apply(active_ability(&game));
    choose(&mut game, PSYCHIC_ENERGY);
    // 残り HP が 30 の 1 匹だけ。
    assert_eq!(offered(&mut game), [PSYCHIC]);
    choose(&mut game, PSYCHIC);
    assert_main(&mut game, YOU);
    assert_eq!(bench_counters(&game, YOU, 0), 9);
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);
    assert!(!game.offers(active_ability(&game)));
}

// --- 効果文の全体の型：ワザ ---

/// オモテの数ごとに、追加するダメージが決まる。
#[effect_test(
    "コインを3回投げる。オモテが1回なら、20ダメージ追加。オモテが2回なら、50ダメージ追加。すべてオモテなら、80ダメージ追加。"
)]
fn three_coins_choose_one_bonus() {
    let text = "コインを3回投げる。オモテが1回なら、20ダメージ追加。オモテが2回なら、50ダメージ追加。すべてオモテなら、80ダメージ追加。";
    for (heads, counters) in [(0, 1), (1, 3), (2, 6), (3, 9)] {
        let coins = (0..3).map(|i| if i < heads { Heads } else { Tails });
        let scenario = with_attack(Some((10, PLUS)), text, side().active(USER), foe());
        let mut game = scenario.coins(coins).build();
        game.use_attack(0);
        game.decision();
        assert_eq!(
            game.damage_counters(OPPONENT),
            DamageCounters(counters),
            "{heads}"
        );
    }
}

/// のせたあとで、見せたエネルギーを山札にもどす（公式 Q&A のヤバソチャex「せんじがえし」）。
#[effect_test(
    "自分のトラッシュにある「基本草エネルギー」をすべて相手に見せ、その枚数×2個ぶんのダメカンを、相手のポケモン1匹にのせる。その後、見せたエネルギーを山札にもどして切る。"
)]
fn revealed_energies_become_counters_and_return_to_the_deck() {
    let text = "自分のトラッシュにある「基本草エネルギー」をすべて相手に見せ、その枚数×2個ぶんのダメカンを、相手のポケモン1匹にのせる。その後、見せたエネルギーを山札にもどして切る。";
    let you = side().active(USER).discard([GRASS, FIRE, GRASS, GRASS]);
    let mut game = with_attack(None, text, you, foe().bench(FIGHTER)).build();
    game.use_attack(0);
    let target = game.bench(OPPONENT, 0).card();
    game.choose(target);
    game.decision();
    assert_eq!(bench_counters(&game, OPPONENT, 0), 6);
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRE]);
    assert_eq!(game.ids(YOU, Zone::Deck), [GRASS; 3]);
}

// --- 効果文の全体の型：トレーナーズ ---

/// 自分が投げたコインで、両者の引く枚数が決まる。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分はコインを1回投げ、オモテなら自分は5枚、相手は3枚、山札を引く。ウラなら自分は3枚、相手は5枚、山札を引く。"
)]
fn a_coin_decides_how_many_cards_both_players_draw() {
    let text = "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分はコインを1回投げ、オモテなら自分は5枚、相手は3枚、山札を引く。ウラなら自分は3枚、相手は5枚、山札を引く。";
    for (coin, own, opponents) in [(Heads, 5, 3), (Tails, 3, 5)] {
        let you = side().active(PLAIN).hand([CARD, FIRE]).deck([FIRE; 9]);
        let opponent = foe().hand([FIRE; 7]);
        let mut game = supporter(text, you, opponent).coins([coin]).build();
        game.play(CARD);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), own);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), opponents);
        assert_eq!(count(&game, OPPONENT, Zone::Deck), 16 - opponents);
    }
}

/// コストでトラッシュしたエネルギーは選べない。
#[effect_test(
    "このカードは、自分の手札を2枚トラッシュしなければ使えない。自分のトラッシュから基本エネルギーを4枚まで選び、相手に見せて、手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）"
)]
fn energies_paid_as_the_cost_stay_in_the_discard() {
    let text = "このカードは、自分の手札を2枚トラッシュしなければ使えない。自分のトラッシュから基本エネルギーを4枚まで選び、相手に見せて、手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）";
    let game = |discard: &[CardId]| {
        let you = side().active(PLAIN).hand([CARD, FIRE, FIRE]);
        item(text, you.discard(discard.iter().copied())).build()
    };
    assert!(!can_play(&mut game(&[ITEM])));
    let mut game = game(&[GRASS, LIGHTNING, ITEM]);
    game.play(CARD);
    choose(&mut game, FIRE);
    choose(&mut game, FIRE);
    assert_eq!(offered(&mut game), [GRASS, LIGHTNING]);
    // 「4枚まで」は 1 枚以上（上級ガイド p.41）。
    assert!(!game.offers(Choice::Done));
    choose(&mut game, GRASS);
    assert!(game.offers(Choice::Done));
    choose(&mut game, LIGHTNING);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [GRASS, LIGHTNING]);
    assert_eq!(game.ids(YOU, Zone::Discard).len(), 4);
}

/// 残り HP が 30 以下なら、にげるためのエネルギーはすべてなくなる。ダメカンが動けば、すぐに変わる。
#[effect_test(
    "このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなる。そのポケモンの残りHPが「30」以下なら、にげるためのエネルギーは、すべてなくなる。"
)]
fn a_weakened_holder_retreats_for_free() {
    let text = "このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなる。そのポケモンの残りHPが「30」以下なら、にげるためのエネルギーは、すべてなくなる。";
    let mut heavy = user();
    heavy.retreat = RetreatCost(3);
    let tool = trainer(CARD.0, TrainerKind::Tool, text);
    let you = side()
        .active(pokemon(USER).tools([CARD]).counters(16))
        .bench(PLAIN);
    let mut game = scenario(heavy, tool, you, foe()).build();
    assert!(!game.offers(Choice::Retreat));
    let holder = game.active(YOU).card();
    game.place_damage_counters(holder, 1);
    assert!(game.offers(Choice::Retreat));
}

#[effect_test("コインを1回投げる。オモテなら4枚、ウラなら2枚、自分の山札を引く。")]
fn a_coin_decides_how_many_cards_to_draw() {
    let text = "コインを1回投げる。オモテなら4枚、ウラなら2枚、自分の山札を引く。";
    for (coin, drawn) in [(Heads, 4), (Tails, 2)] {
        let you = side().active(PLAIN).hand([CARD]).deck([FIRE; 9]);
        let mut game = item(text, you).coins([coin]).build();
        game.play(CARD);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), drawn);
    }
}

/// たねポケモンがいれば必ず選び、出したポケモンがバトル場に出る。相手のベンチがいっぱいなら使えない（公式
/// Q&A のエリカの招待）。
#[effect_test(
    "相手の手札を見て、その中からたねポケモンを1枚選び、相手のベンチに出す。その後、そのポケモンをバトルポケモンと入れ替える。"
)]
fn a_pokemon_in_the_opponents_hand_is_dragged_out() {
    let text = "相手の手札を見て、その中からたねポケモンを1枚選び、相手のベンチに出す。その後、そのポケモンをバトルポケモンと入れ替える。";
    let game = |bench: usize| {
        let opponent = foe().hand([FIRE, PLAIN, EVOLVED]);
        let opponent = (0..bench).fold(opponent, |side, _| side.bench(FIGHTER));
        supporter(text, side().active(PLAIN).hand([CARD]), opponent).build()
    };
    assert!(!can_play(&mut game(5)));
    let mut game = game(1);
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLAIN]);
    assert!(!game.offers(Choice::Done));
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    assert_eq!(active(&game, OPPONENT), PLAIN);
    assert_eq!(game.id_of(game.bench(OPPONENT, 1).card()), FIGHTER);
}

/// つけたポケモンがバトル場にいるときだけ、どくになる。
#[effect_test(
    "自分の悪ポケモンを2匹まで選び、自分の山札から「基本悪エネルギー」を1枚ずつつける。そして山札を切る。バトルポケモンにつけた場合、そのポケモンをどくにする。"
)]
fn the_active_pokemon_is_poisoned_only_when_it_gets_energy() {
    let text = "自分の悪ポケモンを2匹まで選び、自分の山札から「基本悪エネルギー」を1枚ずつつける。そして山札を切る。バトルポケモンにつけた場合、そのポケモンをどくにする。";
    for attach in [true, false] {
        let you = side().active(DARK).bench(DARK).bench(PLAIN).hand([CARD]);
        let mut game = supporter(text, you.deck([DARKNESS; 4]), foe()).build();
        game.play(CARD);
        assert_eq!(offered(&mut game), [DARK, DARK]);
        // 最初の選択なので、1 匹以上を選ぶ。
        assert!(!game.offers(Choice::Done));
        let active = game.active(YOU).card();
        game.choose(active);
        game.done();
        if attach {
            choose(&mut game, DARKNESS);
        } else {
            game.done();
        }
        assert_main(&mut game, YOU);
        assert_eq!(energies(&game, YOU), usize::from(attach));
        let conditions = game.active(YOU).conditions();
        assert_eq!(conditions.has(SpecialCondition::Poisoned), attach);
    }
}

/// 「ポケモンex」をベンチに入れ替えたときだけ回復する。
#[effect_test(
    "自分のバトルポケモンをベンチポケモンと入れ替える。「ポケモンex」をベンチに入れ替えた場合、そのポケモンのHPを「80」回復する。"
)]
fn an_ex_switched_to_the_bench_heals() {
    let text = "自分のバトルポケモンをベンチポケモンと入れ替える。「ポケモンex」をベンチに入れ替えた場合、そのポケモンのHPを「80」回復する。";
    for (id, counters) in [(EX, 1), (PLAIN, 9)] {
        let you = side().active(pokemon(id).counters(9)).bench(FIGHTER);
        let mut game = item(text, you.hand([CARD])).build();
        game.play(CARD);
        choose(&mut game, FIGHTER);
        assert_main(&mut game, YOU);
        assert_eq!(bench_counters(&game, YOU, 0), counters);
    }
}

/// エネルギーがついていなくても使え、ついていれば必ずつけ替える（公式 Q&A のヒガナの信頼）。
#[effect_test(
    "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについているエネルギーを1個選び、新しいバトルポケモンにつけ替える。"
)]
fn one_energy_follows_the_switch() {
    let text = "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについているエネルギーを1個選び、新しいバトルポケモンにつけ替える。";
    for (before, moved) in [(0, 0), (2, 1)] {
        let you = side().active(pokemon(PLAIN).energies(vec![FIRE; before]));
        let mut game = supporter(text, you.bench(FIGHTER).hand([CARD]), foe()).build();
        game.play(CARD);
        choose(&mut game, FIGHTER);
        if moved > 0 {
            assert!(!game.offers(Choice::Done));
            choose(&mut game, FIRE);
        }
        assert_main(&mut game, YOU);
        assert_eq!(active(&game, YOU), FIGHTER);
        assert_eq!(energies(&game, YOU), moved);
    }
}

/// 1 個もつけ替えなくてよい。
#[effect_test(
    "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについているエネルギーを好きなだけ選び、新しいバトルポケモンにつけ替える。"
)]
fn any_number_of_energies_follow_the_switch() {
    let text = "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについているエネルギーを好きなだけ選び、新しいバトルポケモンにつけ替える。";
    for moved in 0..=3 {
        let you = side().active(pokemon(PLAIN).energies([FIRE; 3]));
        let mut game = item(text, you.bench(FIGHTER).hand([CARD])).build();
        game.play(CARD);
        choose(&mut game, FIGHTER);
        for _ in 0..moved {
            choose(&mut game, FIRE);
        }
        if moved < 3 {
            game.done();
        }
        assert_main(&mut game, YOU);
        assert_eq!(energies(&game, YOU), moved);
        assert_eq!(game.bench(YOU, 0).energies().len(), 3 - moved);
    }
}

/// バトルポケモンがたねポケモンのときだけ使え、ダメカンがのっていなくてもよい（公式 Q&A のいれかえカート）。
#[effect_test(
    "自分のバトル場のたねポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「30」回復する。"
)]
fn a_basic_pokemon_switches_and_heals() {
    let text = "自分のバトル場のたねポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「30」回復する。";
    let game = |id: CardId, counters: u16| {
        let you = side().active(pokemon(id).counters(counters)).bench(FIGHTER);
        item(text, you.hand([CARD])).build()
    };
    assert!(!can_play(&mut game(EVOLVED, 5)));
    assert!(can_play(&mut game(PLAIN, 0)));
    let mut game = game(PLAIN, 5);
    game.play(CARD);
    choose(&mut game, FIGHTER);
    assert_main(&mut game, YOU);
    assert_eq!(bench_counters(&game, YOU, 0), 2);
}

/// 使ったカード自身はトラッシュの枚数に数えない。
#[effect_test(
    "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。そして山札を切る。手札に加えられるポケモンの枚数は、自分のトラッシュにある「トレーナーズ3」（このカードをのぞく）の枚数ぶん多くなる。"
)]
fn copies_in_the_discard_find_more_pokemon() {
    let text = "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。そして山札を切る。手札に加えられるポケモンの枚数は、自分のトラッシュにある「トレーナーズ3」（このカードをのぞく）の枚数ぶん多くなる。";
    for copies in [0, 2] {
        let you = side()
            .active(PLAIN)
            .hand([CARD])
            .discard(vec![CARD; copies]);
        let deck = [EX, PLAIN, PLAIN, DARK, EVOLVED, FIRE];
        let mut game = supporter(text, you.deck(deck), foe()).build();
        game.play(CARD);
        for _ in 0..=copies {
            assert!(!offered(&mut game).contains(&EX));
            let id = offered(&mut game)[0];
            choose(&mut game, id);
        }
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), copies + 1);
    }
}

/// もどすのは 1 枚で、もどしたあとの手札を 5 枚にする。
#[effect_test(
    "自分の手札を1枚選び、山札の下にもどす。その後、自分の手札が5枚になるように、山札を引く。（自分の手札がこのカード1枚だけなら、このカードは使えない。）"
)]
fn a_supporter_returns_one_card_and_draws_up_to_five() {
    let text = "自分の手札を1枚選び、山札の下にもどす。その後、自分の手札が5枚になるように、山札を引く。（自分の手札がこのカード1枚だけなら、このカードは使えない。）";
    let game = |hand: &[CardId]| {
        let you = side()
            .active(PLAIN)
            .hand(hand.iter().copied())
            .deck([GRASS; 9]);
        supporter(text, you, foe()).build()
    };
    assert!(!can_play(&mut game(&[CARD])));
    let mut game = game(&[CARD, FIRE, LIGHTNING]);
    game.play(CARD);
    choose(&mut game, LIGHTNING);
    assert_main(&mut game, YOU);
    assert_eq!(count(&game, YOU, Zone::Hand), 5);
    assert_eq!(count(&game, YOU, Zone::Deck), 6);
    assert!(!game.ids(YOU, Zone::Hand).contains(&LIGHTNING));
}

/// 山札の下には、選んだ順に置く。
#[effect_test(
    "自分の手札を2枚選び、好きな順番に入れ替えて、山札の下にもどす。その後、山札を4枚引く。（自分の手札を2枚もどせないなら、このカードは使えない。）"
)]
fn a_supporter_returns_two_cards_in_any_order() {
    let text = "自分の手札を2枚選び、好きな順番に入れ替えて、山札の下にもどす。その後、山札を4枚引く。（自分の手札を2枚もどせないなら、このカードは使えない。）";
    let game = |hand: &[CardId]| {
        let you = side()
            .active(PLAIN)
            .hand(hand.iter().copied())
            .deck([GRASS; 9]);
        supporter(text, you, foe()).build()
    };
    assert!(!can_play(&mut game(&[CARD, FIRE])));
    let bottom = |first, second| {
        let mut game = game(&[CARD, FIRE, LIGHTNING]);
        game.play(CARD);
        choose(&mut game, first);
        choose(&mut game, second);
        assert_main(&mut game, YOU);
        assert_eq!(game.ids(YOU, Zone::Hand), [GRASS; 4]);
        let deck = game.ids(YOU, Zone::Deck);
        assert_eq!(deck.len(), 7);
        let others = deck.into_iter().filter(|&id| id != GRASS);
        others.collect::<Vec<_>>()
    };
    let one = bottom(FIRE, LIGHTNING);
    let mut other = bottom(LIGHTNING, FIRE);
    other.reverse();
    assert_eq!(one, other);
}

// --- 句の型：番を終える、ワザを使えなくする ---

/// 使うと番が終わる。1 枚も選ばなくても同じ。
#[effect_test(
    "このカードを使ったら、自分の番は終わる。自分の山札からグッズを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn a_trainer_ends_the_turn() {
    let text = "このカードを使ったら、自分の番は終わる。自分の山札からグッズを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    for take in [true, false] {
        let you = side().active(FIGHTER).hand([CARD]).deck([ITEM, FIRE, FIRE]);
        let mut game = supporter(text, you, foe()).build();
        game.play(CARD);
        if take {
            choose(&mut game, ITEM);
        } else {
            game.done();
        }
        assert_main(&mut game, OPPONENT);
        assert_eq!(count(&game, YOU, Zone::Hand), usize::from(take));
    }
}

/// 特性でも番が終わり、ポケモンチェックに進む。
#[effect_test(
    "自分の番に1回使えて、使ったなら、番は終わる。自分のトラッシュから「基本闘エネルギー」を2枚まで選び、自分の闘タイプのたねポケモンに好きなようにつける。"
)]
fn an_ability_ends_the_turn() {
    let text = "自分の番に1回使えて、使ったなら、番は終わる。自分のトラッシュから「基本闘エネルギー」を2枚まで選び、自分の闘タイプのたねポケモンに好きなようにつける。";
    let mut fighting = user();
    fighting.pokemon_type = EnergyType::Fighting;
    fighting.abilities.push(ability(text));
    let game = |discard: CardId| {
        let energy = basic_energy(CARD, "闘", EnergyType::Fighting);
        let you = side().active(USER).discard([discard, discard]);
        scenario(fighting.clone(), energy, you, foe()).build()
    };
    let mut none = game(FIRE);
    assert!(!none.offers(active_ability(&none)));
    let mut game = game(CARD);
    game.apply(active_ability(&game));
    // 番は終わるが、トラッシュから 1 枚以上を選ぶ（上級ガイド p.41）。
    assert!(!game.offers(Choice::Done));
    choose(&mut game, CARD);
    game.done();
    // つけるエネルギーと、つける先。
    choose(&mut game, CARD);
    choose(&mut game, USER);
    assert_main(&mut game, OPPONENT);
    assert_eq!(energies(&game, YOU), 1);
}

/// コインのあとでも、「4枚まで」は 1 枚以上（上級ガイド p.41）。
#[effect_test(
    "自分の番に1回使える。コインを1回投げオモテなら、自分のトラッシュから基本エネルギーを4枚まで選び、このポケモンにつける。ウラなら、このポケモンについているエネルギーを1個選び、トラッシュする。"
)]
fn an_ability_attaches_or_discards_after_a_coin() {
    let text = "自分の番に1回使える。コインを1回投げオモテなら、自分のトラッシュから基本エネルギーを4枚まで選び、このポケモンにつける。ウラなら、このポケモンについているエネルギーを1個選び、トラッシュする。";
    let used = |coin| {
        let mut holder = user();
        holder.abilities.push(ability(text));
        let you = side()
            .active(pokemon(USER).energies([FIRE]))
            .discard([GRASS, LIGHTNING]);
        let card = trainer(CARD.0, TrainerKind::Item, NOT_TESTED);
        let mut game = scenario(holder, card, you, foe()).coins([coin]).build();
        game.apply(active_ability(&game));
        game
    };
    let mut game = used(Heads);
    assert!(!game.offers(Choice::Done));
    choose(&mut game, GRASS);
    game.done();
    assert_main(&mut game, YOU);
    assert_eq!(energies(&game, YOU), 2);
    assert_eq!(game.ids(YOU, Zone::Discard), [LIGHTNING]);

    let mut game = used(Tails);
    choose(&mut game, FIRE);
    assert_main(&mut game, YOU);
    assert_eq!(energies(&game, YOU), 0);
}

/// 新しく場に出したポケモンも、ワザを使えない（公式 Q&A のカスミの元気）。
#[effect_test(
    "このカードを使った番の終わりまで、自分のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）自分の山札から基本エネルギーを2枚まで選び、自分のポケモン1匹につける。そして山札を切る。"
)]
fn no_own_pokemon_attacks_after_the_supporter() {
    let text = "このカードを使った番の終わりまで、自分のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）自分の山札から基本エネルギーを2枚まで選び、自分のポケモン1匹につける。そして山札を切る。";
    let you = side()
        .active(PLAIN)
        .hand([CARD, FIGHTER, FIRE])
        .deck([FIRE; 9]);
    let mut game = supporter(text, you, foe()).build();
    game.play(CARD);
    game.done();
    assert_main(&mut game, YOU);
    let card = game.in_hand(YOU, FIGHTER);
    game.apply(Choice::PlayBasic { card });
    game.apply(Choice::Attach {
        energy: game.in_hand(YOU, FIRE),
        to: game.active(YOU).card(),
    });
    game.apply(Choice::Retreat);
    while game.waiting() != (YOU, DecisionKind::MainAction) {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_eq!(active(&game, YOU), FIGHTER);
    assert!(game.offered_attacks().is_empty());
    next_own_turn(&mut game);
    assert_eq!(game.offered_attacks(), [0]);
}

// --- 句の型：選ぶ数と選ぶ順 ---

/// グッズがあれば、1 枚も選ばないことはできない（公式 Q&A のビワ）。
#[effect_test("相手の手札を見て、その中からグッズを2枚まで選び、トラッシュする。")]
fn at_least_one_item_is_discarded_from_the_opponents_hand() {
    let text = "相手の手札を見て、その中からグッズを2枚まで選び、トラッシュする。";
    let you = || side().active(PLAIN).hand([CARD]);
    let mut game = supporter(text, you(), foe().hand([ITEM, ITEM, FIRE])).build();
    game.play(CARD);
    assert!(!game.offers(Choice::Done));
    choose(&mut game, ITEM);
    game.done();
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ITEM]);
    // グッズが無くても、見るために使える。
    let mut none = supporter(text, you(), foe().hand([FIRE])).build();
    none.play(CARD);
    assert_main(&mut none, YOU);
}

/// 相手の手札から「好きなだけ」選ぶときは、1 枚も選ばなくてよい。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からたねポケモンを好きなだけ選び、相手のベンチに出す。"
)]
fn any_number_from_the_opponents_hand_may_be_none() {
    let text = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からたねポケモンを好きなだけ選び、相手のベンチに出す。";
    let mut evolution = user();
    evolution.stage = Stage::Stage1;
    evolution.evolves_from = Some("ふつう".to_owned());
    evolution.abilities.push(ability(text));
    let you = side().active(PLAIN).hand([USER]);
    let mut game = scenario(evolution, plain_card(), you, foe().hand([PLAIN, FIRE])).build();
    let (card, target) = (game.in_hand(YOU, USER), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    game.apply(active_ability(&game));
    assert_eq!(offered(&mut game), [PLAIN]);
    game.done();
    assert_main(&mut game, YOU);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
}

/// トレーナーズが最初に選ぶ「2匹まで」は、1 匹以上（上級ガイド p.41）。
#[effect_test("自分のポケモンを2匹まで選び、HPをそれぞれ「50」回復する。")]
fn the_first_up_to_two_pokemon_is_at_least_one() {
    let text = "自分のポケモンを2匹まで選び、HPをそれぞれ「50」回復する。";
    let you = side()
        .active(pokemon(FIGHTER).counters(6))
        .bench(pokemon(PLAIN).counters(1))
        .hand([CARD]);
    let mut game = item(text, you).build();
    game.play(CARD);
    assert!(!game.offers(Choice::Done));
    choose(&mut game, FIGHTER);
    game.done();
    assert_main(&mut game, YOU);
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
}

// --- 句の型：「のぞむなら」の追加ダメージ ---

/// 行うかはダメージの前に決め、エネルギーはダメージのあとでトラッシュする（公式 Q&A のデンリュウex）。
/// 「その場合」は、トラッシュできたときだけ。
#[effect_test(
    "のぞむなら、このポケモンについている悪エネルギーを1個選び、トラッシュする。その場合、140ダメージ追加。"
)]
fn discarding_a_chosen_energy_adds_damage() {
    let text = "のぞむなら、このポケモンについている悪エネルギーを1個選び、トラッシュする。その場合、140ダメージ追加。";
    for (energy, wish, counters) in [(DARKNESS, true, 15), (DARKNESS, false, 1), (FIRE, true, 1)] {
        let you = side().active(pokemon(USER).energies([energy]));
        let mut game = with_attack(Some((10, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        while game.waiting().0 == YOU {
            if game.offers(Choice::Yes) {
                if wish { game.yes() } else { game.no() }
            } else {
                choose(&mut game, energy);
            }
        }
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        let left = usize::from(!wish || energy == FIRE);
        assert_eq!(energies(&game, YOU), left, "{energy:?} {wish}");
    }
}

/// 追加したときだけ、次の自分の番にワザを使えない。
#[effect_test(
    "のぞむなら、100ダメージ追加。その場合、次の自分の番、このポケモンはワザが使えない。"
)]
fn a_wished_bonus_costs_the_next_attack() {
    let text =
        "のぞむなら、100ダメージ追加。その場合、次の自分の番、このポケモンはワザが使えない。";
    for (wish, counters) in [(true, 11), (false, 1)] {
        let you = side().active(USER).deck([FIRE; 5]);
        let mut game = with_attack(Some((10, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        if wish {
            game.yes()
        } else {
            game.no()
        }
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        game.end_turn();
        assert_main(&mut game, YOU);
        assert_eq!(game.offered_attacks().is_empty(), wish);
    }
}

/// 弱点などを計算したあとの、与えたダメージだけ回復する。
#[effect_test("相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。")]
fn the_user_heals_the_damage_dealt() {
    let text = "相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。";
    let you = side().active(pokemon(USER).counters(10));
    let mut game = with_attack(Some((30, None)), text, you, foe()).build();
    game.use_attack(0);
    game.decision();
    assert_eq!(game.damage_counters(YOU), DamageCounters(7));
}

/// オモテのときだけどくになり、のせるダメカンは 2 個。
#[effect_test(
    "コインを1回投げオモテなら、相手のバトルポケモンをどくにする。このどくでのせるダメカンの数は2個になる。"
)]
fn a_coin_inflicts_a_stronger_poison() {
    let text = "コインを1回投げオモテなら、相手のバトルポケモンをどくにする。このどくでのせるダメカンの数は2個になる。";
    for (coin, counters) in [(Heads, 2), (Tails, 0)] {
        let scenario = with_attack(None, text, side().active(USER), foe());
        let mut game = scenario.coins([coin]).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

// --- 句の型：期限のある効果 ---

/// 次の自分の番だけ、「ワザ」のダメージが変わる。
#[effect_test("次の自分の番、このポケモンの「ワザ」のダメージは「240」になる。")]
fn the_named_attack_becomes_stronger_next_turn() {
    let text = "次の自分の番、このポケモンの「ワザ」のダメージは「240」になる。";
    let you = side().active(USER).deck([FIRE; 5]);
    let mut game = with_attack(Some((10, None)), text, you, foe().bench(FIGHTER)).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    game.end_turn();
    game.use_attack(0);
    // HP 200 なので、きぜつする。
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
}

/// 弱点の無いポケモンも、雷タイプが弱点になり、「×2」で計算する。
#[effect_test(
    "次の自分の番の終わりまで、このワザを受けたポケモンの弱点は雷タイプになる。［弱点は「×2」でダメージ計算をする。］"
)]
fn the_target_becomes_weak_to_a_type() {
    let text = "次の自分の番の終わりまで、このワザを受けたポケモンの弱点は雷タイプになる。［弱点は「×2」でダメージ計算をする。］";
    for (pokemon_type, counters) in [(EnergyType::Lightning, 6), (EnergyType::Fire, 4)] {
        let mut attacker = user();
        attacker.pokemon_type = pokemon_type;
        attacker.attacks.push(attack(Some((20, None)), text));
        let you = side().active(USER).deck([FIRE; 5]);
        let mut game = scenario(attacker, plain_card(), you, foe()).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
        game.end_turn();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

// --- 句の型：盤面の数で変わる継続効果 ---

/// 相手がサイドをとるたびに、最大 HP が増える。
#[effect_test("相手がすでにとったサイド1枚につき、このポケモンの最大HPは「＋50」される。")]
fn max_hp_grows_with_the_prizes_taken() {
    let text = "相手がすでにとったサイド1枚につき、このポケモンの最大HPは「＋50」される。";
    for (prizes, knocked_out) in [(6, true), (5, false)] {
        let you = side().active(USER).bench(PLAIN).deck([FIRE; 5]);
        let opponent = Side::new().active(FIGHTER).prizes(vec![FIRE; prizes]);
        let opponent = opponent.deck([FIRE; 9]);
        let mut game = with_ability(text, you, opponent).build();
        let user = game.active(YOU).card();
        game.place_damage_counters(user, 15);
        game.end_turn();
        game.use_attack(0);
        let took = game.waiting() == (OPPONENT, DecisionKind::TakePrize { count: 1 });
        assert_eq!(took, knocked_out, "{prizes}");
    }
}

/// ダメカンがのれば、次のダメージは減らない。
#[effect_test(
    "このポケモンのHPがまんたんの状態なら、このポケモンが相手のポケモンから受けるワザのダメージは「-60」される。"
)]
fn only_an_undamaged_pokemon_takes_less() {
    let text = "このポケモンのHPがまんたんの状態なら、このポケモンが相手のポケモンから受けるワザのダメージは「-60」される。";
    for (counters, after) in [(0, 0), (1, 6)] {
        let you = side()
            .active(pokemon(USER).counters(counters))
            .deck([FIRE; 5]);
        let mut game = with_ability(text, you, foe()).build();
        game.end_turn();
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(game.damage_counters(YOU), DamageCounters(after));
    }
}

/// 手札の枚数が変われば、すぐに働かなくなる。
#[effect_test(
    "自分の手札と相手の手札が同じ枚数なら、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+80」される。"
)]
fn equal_hands_add_damage() {
    let text = "自分の手札と相手の手札が同じ枚数なら、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+80」される。";
    for (attach, opponents, counters) in [(false, 2, 13), (true, 2, 5), (false, 1, 5)] {
        let you = side().active(USER).hand([FIRE; 2]);
        let mut game = with_ability(text, you, foe().hand(vec![FIRE; opponents])).build();
        // 派生値を覚えさせてから、手札を減らす。
        assert_eq!(game.offered_attacks(), [0]);
        if attach {
            game.apply(Choice::Attach {
                energy: game.in_hand(YOU, FIRE),
                to: game.active(YOU).card(),
            });
        }
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// 「ふつう」がトラッシュに増えるごとに、必要な無色エネルギーが減る。
#[effect_test(
    "自分のトラッシュにある「ふつう」の枚数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。"
)]
fn cards_in_the_discard_reduce_the_attack_cost() {
    let text = "自分のトラッシュにある「ふつう」の枚数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。";
    for (discard, usable) in [(vec![PLAIN], false), (vec![PLAIN, DARK, PLAIN], true)] {
        let mut attacker = user();
        attacker.abilities.push(ability(text));
        let mut costly = attack(Some((50, None)), "");
        costly.cost = vec![
            EnergyType::Fire,
            EnergyType::Colorless,
            EnergyType::Colorless,
        ];
        attacker.attacks.push(costly);
        let you = side()
            .active(pokemon(USER).energies([FIRE]))
            .discard(discard);
        let mut game = scenario(attacker, plain_card(), you, foe()).build();
        assert_eq!(!game.offered_attacks().is_empty(), usable);
    }
}

/// 名前がすべてそろったときだけ働く。
#[effect_test(
    "自分の場に「ふつう」「あく」「ちょう」がいるなら、このポケモンがワザを使うための無色エネルギーは、すべてなくなる。"
)]
fn three_named_pokemon_remove_the_colorless_cost() {
    let text = "自分の場に「ふつう」「あく」「ちょう」がいるなら、このポケモンがワザを使うための無色エネルギーは、すべてなくなる。";
    for (last, usable) in [(PSYCHIC, true), (DARK, false)] {
        let mut attacker = user();
        attacker.abilities.push(ability(text));
        let mut costly = attack(Some((50, None)), "");
        costly.cost = vec![EnergyType::Colorless; 3];
        attacker.attacks.push(costly);
        let you = side().active(USER).bench(PLAIN).bench(DARK).bench(last);
        let mut game = scenario(attacker, plain_card(), you, foe()).build();
        assert_eq!(!game.offered_attacks().is_empty(), usable);
    }
}

/// トレーナーズでも回復しない。回復できないので使えない。
#[effect_test("このポケモンがいるかぎり、おたがいのポケモン全員のHPは、回復しない。")]
fn nobody_heals_while_the_pokemon_is_in_play() {
    let text = "このポケモンがいるかぎり、おたがいのポケモン全員のHPは、回復しない。";
    let heal = "自分のポケモンを2匹まで選び、HPをそれぞれ「50」回復する。";
    let mut blocker = user();
    blocker.abilities.push(ability(text));
    let card = trainer(CARD.0, TrainerKind::Item, heal);
    let you = side().active(pokemon(PLAIN).counters(6)).hand([CARD]);
    let mut game = scenario(blocker, card, you, foe().bench(USER)).build();
    if can_play(&mut game) {
        game.play(CARD);
        choose(&mut game, PLAIN);
        assert_main(&mut game, YOU);
    }
    assert_eq!(game.damage_counters(YOU), DamageCounters(6));
}

/// 特性「ばけがくれ」を持つポケモンだけを数える。
#[effect_test(
    "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが4枚以上あるなら、140ダメージ追加。"
)]
fn pokemon_with_a_named_ability_are_counted_in_the_discard() {
    let text =
        "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが4枚以上あるなら、140ダメージ追加。";
    for (named, others, counters) in [(4, 0, 15), (3, 3, 1)] {
        let mut attacker = user();
        attacker.attacks.push(attack(Some((10, PLUS)), text));
        let mut hidden = ability(NOT_TESTED);
        hidden.name = "ばけがくれ".to_owned();
        attacker.abilities.push(hidden);
        let discard = [vec![USER; named], vec![PLAIN; others]].concat();
        let you = side().active(USER).discard(discard);
        let mut game = scenario(attacker, plain_card(), you, foe()).build();
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// スタジアムを使っても、回復したあとに番が終わる（公式 Q&A のミアレシティ）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモン全員のHPを、それぞれ「10」回復してよい。その場合、自分の番は終わる。"
)]
fn a_stadium_heals_and_ends_the_turn() {
    let text = "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモン全員のHPを、それぞれ「10」回復してよい。その場合、自分の番は終わる。";
    let you = side()
        .active(pokemon(PLAIN).counters(3))
        .bench(pokemon(PLAIN).counters(1));
    let mut game = with_card(TrainerKind::Stadium, text, you.stadium(CARD), foe()).build();
    game.apply(Choice::UseStadium);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(YOU), DamageCounters(2));
    assert_eq!(bench_counters(&game, YOU, 0), 0);
}

/// 「1回でもウラなら」失敗する。
#[effect_test(
    "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを2回投げる。1回でもウラなら、そのワザは失敗。"
)]
fn one_tails_of_two_fails_the_attack() {
    let text = "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを2回投げる。1回でもウラなら、そのワザは失敗。";
    let coins: [([CoinFace; 2], u16); 3] = [
        ([Heads, Heads], 5),
        ([Heads, Tails], 0),
        ([Tails, Heads], 0),
    ];
    for (coins, counters) in coins {
        let you = side().active(USER).deck([FIRE; 5]);
        let mut game = with_attack(None, text, you, foe()).coins(coins).build();
        game.use_attack(0);
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(
            game.damage_counters(YOU),
            DamageCounters(counters),
            "{coins:?}"
        );
    }
}

/// つける先の「メガシンカex」が場にいなければ、使っても何も変わらないので使えない（上級ガイド p.40〜41）。
#[effect_test(
    "このカードは、前の相手の番に、自分の「メガシンカex」がきぜつしていなければ使えない。自分の山札から基本エネルギーを2枚まで選び、自分の「メガシンカex」1匹につける。そして山札を切る。"
)]
fn a_supporter_attaching_to_a_mega_needs_one_in_play() {
    let text = "このカードは、前の相手の番に、自分の「メガシンカex」がきぜつしていなければ使えない。自分の山札から基本エネルギーを2枚まで選び、自分の「メガシンカex」1匹につける。そして山札を切る。";
    for (benched, usable) in [(MEGA_FIRE, true), (DARK, false)] {
        let you = side()
            .active(pokemon(MEGA_DARK).counters(5))
            .bench(benched)
            .deck([FIRE; 5])
            .hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Supporter, text);
        let mut game = scenario(user(), card, you, foe()).build();
        assert!(!can_play(&mut game));
        game.end_turn();
        // 50 ダメージで、メガシンカexをきぜつさせる。
        game.use_attack(0);
        while game.waiting() != (YOU, DecisionKind::MainAction) {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert!(game.ids(YOU, Zone::Discard).contains(&MEGA_DARK));
        assert_eq!(can_play(&mut game), usable);
    }
}
