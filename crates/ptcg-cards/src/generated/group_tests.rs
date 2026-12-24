//! ポケモンのまとまり（持ち主、「古代」「未来」、ポケモンV）と、名前に含まれる言葉を使う効果文が、
//! 対戦で働くことのテスト（#173、#168）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, PokemonSpec, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, CardIdx, CardTag, CardTags, Choice, CoinFace::Heads, CoinFace::Tails,
    DamageCounters, DamageMark, DecisionKind, EnergyType, SpecialCondition, Stage, TrainerKind,
    Zone,
};

use crate::data::{BasicEnergy, CardData, Pokemon};
use crate::testing::{ability, attack, basic, db, energy, trainer};

/// どのまとまりにも入らないポケモン。
const PLAIN: CardId = CardId(1);
const ROCKET: CardId = CardId(2);
/// [`ROCKET`] の 1 進化。
const ROCKET_STAGE1: CardId = CardId(3);
const ANCIENT: CardId = CardId(4);
const FUTURE: CardId = CardId(5);
const EX: CardId = CardId(6);
const V: CardId = CardId(7);
const FIRE: CardId = CardId(8);
/// 確かめる効果文のトレーナーズ。
const CARD: CardId = CardId(9);
/// 確かめる効果文のワザか特性を持つ、「未来」の「ナンジャモのポケモン」。名前は効果文の「」に合う。
const HOLDER: CardId = CardId(10);
/// 「未来」のグッズ。
const FUTURE_ITEM: CardId = CardId(11);
/// 「ブーストエナジー 古代」という名前のどうぐ。
const BOOSTER: CardId = CardId(12);
const TAUROS: CardId = CardId(13);
const PALDEAN_TAUROS: CardId = CardId(14);
const ARVEN: CardId = CardId(15);
const HOP: CardId = CardId(16);
const LILLIE: CardId = CardId(17);
const LIGHTNING: CardId = CardId(18);
const FALINKS: CardId = CardId(19);
const FIGHTING: CardId = CardId(20);
const N: CardId = CardId(21);
const ETHAN: CardId = CardId(22);
const LARRY: CardId = CardId(23);

const HOLDER_NAME: &str = "ナンジャモのテツノカシラex";

fn fighter(id: CardId, name: &str, tags: &[CardTag]) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.attacks.push(attack(Some((50, None)), ""));
    pokemon.tags = CardTags::new(tags.iter().copied()).unwrap();
    pokemon
}

fn named_trainer(id: CardId, name: &str, kind: TrainerKind, tags: &[CardTag]) -> CardData {
    let mut card = trainer(id.0, kind, "");
    if let CardData::Trainer(trainer) = &mut card {
        name.clone_into(&mut trainer.name);
        trainer.tags = CardTags::new(tags.iter().copied()).unwrap();
    }
    card
}

fn basic_energy(id: CardId, name: &str, energy_type: EnergyType) -> CardData {
    CardData::BasicEnergy(BasicEnergy {
        id,
        name: name.to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        energy_type,
    })
}

/// `holder` と `card` を足したカードの場面。サイドは 3 枚ずつ。
fn scenario(holder: Pokemon, card: CardData, you: Side, opponent: Side) -> Scenario {
    let mut stage1 = fighter(ROCKET_STAGE1, "ロケット団のラッタ", &[]);
    stage1.stage = Stage::Stage1;
    stage1.evolves_from = Some("ロケット団のコラッタ".to_owned());
    let pokemon = [
        fighter(PLAIN, "コラッタ", &[]),
        fighter(ROCKET, "ロケット団のコラッタ", &[]),
        stage1,
        fighter(ANCIENT, "むかしのポケモン", &[CardTag::Ancient]),
        fighter(FUTURE, "みらいのポケモン", &[CardTag::Future]),
        fighter(EX, "コラッタex", &[CardTag::Ex, CardTag::RuleBox]),
        fighter(V, "コラッタV", &[CardTag::V, CardTag::RuleBox]),
        fighter(TAUROS, "ケンタロス", &[]),
        fighter(PALDEAN_TAUROS, "パルデア ケンタロス", &[]),
        fighter(ARVEN, "ペパーのコラッタ", &[]),
        fighter(HOP, "ホップのコラッタ", &[]),
        fighter(LILLIE, "リーリエのコラッタ", &[]),
        fighter(FALINKS, "タイレーツex", &[]),
        fighter(N, "Nのコラッタ", &[]),
        fighter(ETHAN, "ヒビキのコラッタ", &[]),
        fighter(LARRY, "アオキのコラッタ", &[]),
        holder,
    ];
    let mut cards: Vec<CardData> = pokemon.into_iter().map(CardData::Pokemon).collect();
    cards.extend([
        energy(FIRE.0),
        basic_energy(LIGHTNING, "基本雷エネルギー", EnergyType::Lightning),
        basic_energy(FIGHTING, "基本闘エネルギー", EnergyType::Fighting),
        card,
        named_trainer(
            FUTURE_ITEM,
            "みらいのグッズ",
            TrainerKind::Item,
            &[CardTag::Future],
        ),
        named_trainer(BOOSTER, "ブーストエナジー 古代", TrainerKind::Tool, &[]),
    ]);
    let deck = |side: Side| side.prizes([FIRE; 3]);
    Scenario::new(db(cards))
        .you(deck(you))
        .opponent(deck(opponent))
}

fn holder() -> Pokemon {
    fighter(HOLDER, HOLDER_NAME, &[CardTag::Future])
}

fn plain_card() -> CardData {
    trainer(CARD.0, TrainerKind::Item, "")
}

fn with_card(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Scenario {
    scenario(holder(), trainer(CARD.0, kind, text), you, opponent)
}

fn with_ability(text: &str, you: Side, opponent: Side) -> Game {
    let mut holder = holder();
    holder.abilities.push(ability(text));
    scenario(holder, plain_card(), you, opponent).build()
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
    scenario(holder, plain_card(), you.active(HOLDER), opponent)
}

fn deck(side: Side) -> Side {
    side.deck([FIRE; 10])
}

fn active(id: impl Into<PokemonSpec>) -> Side {
    deck(Side::new().active(id))
}

fn can_play(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

fn assert_main(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

fn assert_attack_done(game: &mut Game) {
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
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
    let mut ids: Vec<CardId> = choices
        .into_iter()
        .filter_map(|choice| card_of(choice).map(|card| game.id_of(card)))
        .collect();
    ids.sort();
    ids
}

/// 選べるカードのうち、ID が `id` の最初の 1 枚を選ぶ。
fn choose(game: &mut Game, id: CardId) {
    let choices = game.decision().choices().to_vec();
    let card = (choices.into_iter().filter_map(card_of)).find(|&card| game.id_of(card) == id);
    game.choose(card.unwrap_or_else(|| panic!("{id:?} を選べない")));
}

fn energies(game: &Game, bench: usize) -> usize {
    game.bench(YOU, bench).energies().len()
}

fn use_ability(game: &mut Game, pokemon: CardIdx) {
    game.apply(Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    });
}

fn offers_ability(game: &mut Game, pokemon: CardIdx) -> bool {
    game.offers(Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    })
}

/// バトル場とベンチの両方に「ロケット団のポケモン」がいなければ使えない（公式 Q&A）。
#[effect_test(
    "自分のバトル場の「ロケット団のポケモン」を、ベンチの「ロケット団のポケモン」と入れ替える。その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
)]
fn switching_within_an_owner_needs_both_pokemon() {
    let text = "自分のバトル場の「ロケット団のポケモン」を、ベンチの「ロケット団のポケモン」と入れ替える。その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    let game = |own, benched| {
        let you = active(own).bench(PLAIN).bench(benched).hand([CARD]);
        with_card(TrainerKind::Supporter, text, you, active(PLAIN).bench(EX)).build()
    };
    assert!(!can_play(&mut game(PLAIN, ROCKET)));
    assert!(!can_play(&mut game(ROCKET, PLAIN)));
    let mut game = game(ROCKET, ROCKET_STAGE1);
    game.play(CARD);
    if game.waiting().1 != DecisionKind::MainAction {
        assert_eq!(offered(&mut game), [ROCKET_STAGE1]);
        choose(&mut game, ROCKET_STAGE1);
    }
    if game.waiting().1 != DecisionKind::MainAction {
        choose(&mut game, EX);
    }
    assert_main(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), ROCKET_STAGE1);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), EX);
}

/// トラッシュに基本エネルギーが無いか、「古代」のポケモンがいなければ使えず、山札が無くても使える
/// （公式 Q&A）。
#[effect_test(
    "自分の「古代」のポケモンを2匹まで選び、トラッシュから基本エネルギーを1枚ずつつける。その後、自分の山札を3枚引く。"
)]
fn up_to_two_ancient_pokemon_get_one_energy_each() {
    let text = "自分の「古代」のポケモンを2匹まで選び、トラッシュから基本エネルギーを1枚ずつつける。その後、自分の山札を3枚引く。";
    let game = |own, energies, cards| {
        let you = Side::new()
            .active(PLAIN)
            .bench(own)
            .bench(own)
            .bench(FUTURE)
            .hand([CARD])
            .deck(vec![FIRE; cards])
            .discard(vec![FIRE; energies]);
        with_card(TrainerKind::Supporter, text, you, active(PLAIN)).build()
    };
    assert!(!can_play(&mut game(FUTURE, 2, 10)));
    assert!(!can_play(&mut game(ANCIENT, 0, 10)));
    assert!(can_play(&mut game(ANCIENT, 1, 0)));

    // 2 匹目は選ばなくてもよい
    for second in [true, false] {
        let mut game = game(ANCIENT, 3, 10);
        game.play(CARD);
        // 1 匹目は必ず選ぶ（上級ガイド p.41）
        assert!(!game.offers(Choice::Done));
        assert_eq!(offered(&mut game), [ANCIENT, ANCIENT]);
        let first = game.bench(YOU, 0).card();
        game.choose(first);
        while offered(&mut game) == [FIRE] {
            choose(&mut game, FIRE);
        }
        assert_eq!(offered(&mut game), [ANCIENT]);
        if second {
            choose(&mut game, ANCIENT);
            while game.waiting().1 != DecisionKind::MainAction {
                choose(&mut game, FIRE);
            }
        } else {
            game.done();
        }
        assert_main(&mut game);
        let attached = [energies(&game, 0), energies(&game, 1), energies(&game, 2)];
        assert_eq!(attached, [1, usize::from(second), 0]);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 3);
    }
}

/// つけられるだけつける（公式 Q&A）。エネルギーが足りなければ、つけるポケモンを選ぶ。
#[effect_test("自分の「未来」のポケモン全員に、トラッシュから基本エネルギーを1枚ずつつける。")]
fn every_future_pokemon_gets_one_energy() {
    let text = "自分の「未来」のポケモン全員に、トラッシュから基本エネルギーを1枚ずつつける。";
    for (discarded, total) in [(4, 2), (1, 1)] {
        let you = active(PLAIN)
            .bench(FUTURE)
            .bench(ANCIENT)
            .bench(FUTURE)
            .hand([CARD])
            .discard(vec![FIRE; discarded]);
        let mut game = with_card(TrainerKind::Item, text, you, active(PLAIN)).build();
        game.play(CARD);
        while game.waiting().1 != DecisionKind::MainAction {
            assert!(!game.offers(Choice::Done));
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(energies(&game, 0) + energies(&game, 2), total);
        assert!(energies(&game, 0) <= 1 && energies(&game, 1) == 0);
    }
    // 「未来」のポケモンか、トラッシュの基本エネルギーがなければ使えない（上級ガイド p.7）
    for (own, discarded) in [(ANCIENT, 1), (FUTURE, 0)] {
        let you = active(own).hand([CARD]).discard(vec![FIRE; discarded]);
        let mut game = with_card(TrainerKind::Item, text, you, active(PLAIN)).build();
        assert!(!can_play(&mut game), "{own:?}");
    }
}

/// ベンチにポケモンがいなければ、上の効果は選べない（公式 Q&A）。
#[effect_test(
    "このカードは、2つの効果から1つを選んで使う。◆自分のバトルポケモンをベンチポケモンと入れ替える。◆この番、自分のポケモンが使うワザの、相手のバトル場の「ポケモンex・V」へのダメージは「+30」される。"
)]
fn one_of_two_effects_is_chosen() {
    let text = "このカードは、2つの効果から1つを選んで使う。\n◆自分のバトルポケモンをベンチポケモンと入れ替える。\n◆この番、自分のポケモンが使うワザの、相手のバトル場の「ポケモンex・V」へのダメージは「+30」される。";
    let game = |you: Side, target| {
        let you = you.hand([CARD]);
        with_card(TrainerKind::Supporter, text, you, active(target)).build()
    };
    for (target, counters) in [(EX, 8), (V, 8), (PLAIN, 5)] {
        let mut game = game(active(PLAIN), target);
        game.play(CARD);
        assert_main(&mut game);
        game.use_attack(0);
        assert_attack_done(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
    let mut game = game(active(PLAIN).bench(ROCKET), EX);
    game.play(CARD);
    game.choose_option(0);
    if game.waiting().1 != DecisionKind::MainAction {
        choose(&mut game, ROCKET);
    }
    assert_main(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), ROCKET);
}

/// 手札がこのカードだけなら上を、相手のベンチに「ポケモンV」がいなければ下を選べず、上では 1 枚以上を
/// トラッシュする（公式 Q&A）。
#[effect_test(
    "このカードは、2つの効果から1つを選んで使う。◆自分の手札を3枚まで選び、トラッシュする。（必ず1枚は選ぶ。）その後、自分の手札が5枚になるように、山札を引く。◆相手のベンチの「ポケモンV」を1匹選び、バトルポケモンと入れ替える。"
)]
fn discarding_to_refresh_or_pulling_a_pokemon_v() {
    let text = "このカードは、2つの効果から1つを選んで使う。\n◆自分の手札を3枚まで選び、トラッシュする。（必ず1枚は選ぶ。）その後、自分の手札が5枚になるように、山札を引く。\n◆相手のベンチの「ポケモンV」を1匹選び、バトルポケモンと入れ替える。";
    let game = |hand: &[CardId], benched| {
        let you = active(PLAIN).hand(hand.iter().copied());
        let opponent = active(PLAIN).bench(benched).bench(EX);
        with_card(TrainerKind::Supporter, text, you, opponent).build()
    };
    assert!(!can_play(&mut game(&[CARD], PLAIN)));

    // 上だけ。1 枚を選ぶまで終われず、そのあとは 2 枚まで
    for more in 0..=2 {
        let mut game = game(&[CARD, FIRE, ROCKET, HOP, V], PLAIN);
        game.play(CARD);
        assert!(!game.offers(Choice::Done));
        choose(&mut game, FIRE);
        for id in [ROCKET, HOP].into_iter().take(more) {
            choose(&mut game, id);
        }
        if game.waiting().1 != DecisionKind::MainAction {
            game.done();
        }
        assert_main(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 5);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), more + 2);
    }

    // 下だけ
    let mut only_pull = game(&[CARD], V);
    only_pull.play(CARD);
    assert_main_after_choosing_v(&mut only_pull);
    // 両方
    let mut both = game(&[CARD, FIRE], V);
    both.play(CARD);
    both.choose_option(1);
    assert_main_after_choosing_v(&mut both);
}

fn assert_main_after_choosing_v(game: &mut Game) {
    if game.waiting().1 != DecisionKind::MainAction {
        assert_eq!(offered(game), [V]);
        choose(game, V);
    }
    assert_main(game);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), V);
}

#[effect_test(
    "自分のバトルポケモンのHPを「30」回復する。そのポケモンが「ペパーのポケモン」なら、回復するHPは「100」になる。"
)]
fn healing_depends_on_the_owner_of_the_active() {
    let text = "自分のバトルポケモンのHPを「30」回復する。そのポケモンが「ペパーのポケモン」なら、回復するHPは「100」になる。";
    for (own, left) in [(PLAIN, 9), (ARVEN, 2)] {
        let you = active(pokemon(own).counters(12)).hand([CARD]);
        let mut game = with_card(TrainerKind::Item, text, you, active(PLAIN)).build();
        game.play(CARD);
        assert_main(&mut game);
        assert_eq!(game.damage_counters(YOU), DamageCounters(left));
    }
    let undamaged = active(ARVEN).hand([CARD]);
    let mut game = with_card(TrainerKind::Item, text, undamaged, active(PLAIN)).build();
    assert!(!can_play(&mut game));
}

#[effect_test(
    "コインを1回投げる。オモテなら進化ポケモンの「ロケット団のポケモン」、ウラならたねポケモンの「ロケット団のポケモン」を自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn a_coin_decides_which_stage_is_searched() {
    let text = "コインを1回投げる。オモテなら進化ポケモンの「ロケット団のポケモン」、ウラならたねポケモンの「ロケット団のポケモン」を自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    for (face, found) in [(Heads, ROCKET_STAGE1), (Tails, ROCKET)] {
        let you = Side::new()
            .active(PLAIN)
            .hand([CARD])
            .deck([PLAIN, ROCKET, ROCKET_STAGE1, FIRE]);
        let mut game = with_card(TrainerKind::Item, text, you, active(PLAIN))
            .coins([face])
            .build();
        game.play(CARD);
        assert_eq!(offered(&mut game), [found]);
        choose(&mut game, found);
        assert_main(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), [found]);
    }
}

/// 「ロケット団のポケモン」はポケモンだけで、名前に「ロケット団」とつくトレーナーズは含まない。
#[effect_test(
    "自分の手札が5枚になるように、山札を引く。自分の場のポケモン全員が「ロケット団のポケモン」なら、8枚になるように引く。"
)]
fn drawing_more_when_every_pokemon_has_the_owner() {
    let text = "自分の手札が5枚になるように、山札を引く。自分の場のポケモン全員が「ロケット団のポケモン」なら、8枚になるように引く。";
    for (benched, drawn) in [(ROCKET_STAGE1, 8), (PLAIN, 5)] {
        let you = active(ROCKET).bench(benched).hand([CARD]);
        let mut game = with_card(TrainerKind::Supporter, text, you, active(PLAIN)).build();
        game.play(CARD);
        assert_main(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), drawn);
    }
}

#[effect_test(
    "このポケモンに「ブーストエナジー 古代」がついているなら、自分の番に1回使える。おたがいのバトルポケモンを、それぞれどくにする。"
)]
fn an_ability_can_need_a_named_tool() {
    let text = "このポケモンに「ブーストエナジー 古代」がついているなら、自分の番に1回使える。おたがいのバトルポケモンを、それぞれどくにする。";
    let mut without = with_ability(text, active(HOLDER), active(PLAIN));
    let holder = without.active(YOU).card();
    assert!(!offers_ability(&mut without, holder));

    let you = active(PLAIN).bench(pokemon(HOLDER).tools([BOOSTER]));
    let mut game = with_ability(text, you, active(PLAIN));
    let holder = game.bench(YOU, 0).card();
    use_ability(&mut game, holder);
    assert_main(&mut game);
    for player in [YOU, OPPONENT] {
        let conditions = game.active(player).conditions();
        assert!(conditions.has(SpecialCondition::Poisoned), "{player:?}");
    }
    assert!(!offers_ability(&mut game, holder));
}

/// 「未来」のカードは、ポケモンもトレーナーズも数える。
#[effect_test(
    "自分の山札を上から5枚オモテにして、その中にある「未来」のカードの枚数×70ダメージ。オモテにした「未来」のカードはトラッシュし、残りのカードは山札にもどして切る。"
)]
fn revealed_future_cards_are_counted_then_discarded() {
    let text = "自分の山札を上から5枚オモテにして、その中にある「未来」のカードの枚数×70ダメージ。オモテにした「未来」のカードはトラッシュし、残りのカードは山札にもどして切る。";
    let top = [FUTURE, FIRE, FUTURE_ITEM, ANCIENT, PLAIN];
    let you = Side::new().deck(top.into_iter().chain([FUTURE, FIRE]));
    let damage = Some((70, Some(DamageMark::Times)));
    let mut game = with_attack(damage, text, you, active(PLAIN)).build();
    game.use_attack(0);
    assert_attack_done(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(14));
    let mut discarded = game.ids(YOU, Zone::Discard);
    discarded.sort();
    assert_eq!(discarded, [FUTURE, FUTURE_ITEM]);
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 5);
}

/// 「パルデア ケンタロス」も、名前に「ケンタロス」とつく（公式 Q&A）。
#[effect_test(
    "相手のポケモンを1匹選び、自分の場の、名前に「ケンタロス」とつくポケモンの数ぶんコインを投げる。選んだポケモンに、オモテの数×50ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn coins_are_flipped_for_each_pokemon_with_the_name() {
    let text = "相手のポケモンを1匹選び、自分の場の、名前に「ケンタロス」とつくポケモンの数ぶんコインを投げる。選んだポケモンに、オモテの数×50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = deck(Side::new())
        .bench(TAUROS)
        .bench(PALDEAN_TAUROS)
        .bench(PLAIN);
    // ワザを使うケンタロス自身も、場のポケモンとして数える
    let mut user = fighter(HOLDER, "ケンタロス", &[]);
    user.attacks = vec![attack(None, text)];
    let opponent = active(PLAIN).bench(EX);
    let mut game = scenario(user, plain_card(), you.active(HOLDER), opponent)
        .coins([Heads, Heads, Heads])
        .build();
    game.use_attack(0);
    choose(&mut game, EX);
    assert_attack_done(&mut game);
    assert_eq!(game.coins_left(), 0);
    assert_eq!(
        game.bench(OPPONENT, 0).damage_counters(),
        DamageCounters(15)
    );
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

#[effect_test("相手のバトルポケモンが「ポケモンex・V」なら、90ダメージ追加。")]
fn bonus_damage_against_pokemon_ex_and_v() {
    let text = "相手のバトルポケモンが「ポケモンex・V」なら、90ダメージ追加。";
    let damage = Some((10, Some(DamageMark::Plus)));
    for (target, counters) in [(EX, 10), (V, 10), (PLAIN, 1)] {
        let mut game = with_attack(damage, text, deck(Side::new()), active(target)).build();
        game.use_attack(0);
        assert_attack_done(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

#[effect_test(
    "相手の「ポケモンex・V」全員に、それぞれ100ダメージ。このワザのダメージは弱点・抵抗力を計算しない。"
)]
fn every_pokemon_of_a_group_is_hit() {
    let text = "相手の「ポケモンex・V」全員に、それぞれ100ダメージ。このワザのダメージは弱点・抵抗力を計算しない。";
    let opponent = active(PLAIN).bench(V).bench(PLAIN).bench(EX);
    let mut game = with_attack(None, text, deck(Side::new()), opponent).build();
    game.use_attack(0);
    assert_attack_done(&mut game);
    let benched = [0, 1, 2].map(|i| game.bench(OPPONENT, i).damage_counters().0);
    assert_eq!(
        (game.damage_counters(OPPONENT).0, benched),
        (0, [10, 0, 10])
    );
}

/// 自分の場だけを数え、使うポケモン自身も入る（公式 Q&A のロケット団のミュウツーex）。
#[effect_test(
    "自分の場の「ロケット団のポケモン」が4匹以上のときにしか、このポケモンはワザが使えない。"
)]
fn an_attacker_can_need_pokemon_of_its_owner() {
    let text =
        "自分の場の「ロケット団のポケモン」が4匹以上のときにしか、このポケモンはワザが使えない。";
    for (benched, attacks) in [(2, vec![]), (3, vec![0])] {
        let mut user = fighter(HOLDER, "ロケット団のミュウツーex", &[]);
        user.abilities.push(ability(text));
        let mut you = active(HOLDER);
        for _ in 0..benched {
            you = you.bench(ROCKET);
        }
        let opponent = active(ROCKET).bench(ROCKET);
        let mut game = scenario(user, plain_card(), you, opponent).build();
        assert_eq!(game.offered_attacks(), attacks, "{benched}");
    }
}

#[effect_test("相手の場に「ポケモンex・V」がいないなら、このポケモンはワザが使えない。")]
fn an_attacker_can_need_an_opponent_of_a_group() {
    let text = "相手の場に「ポケモンex・V」がいないなら、このポケモンはワザが使えない。";
    for (benched, attacks) in [(PLAIN, vec![]), (V, vec![0]), (EX, vec![0])] {
        // 自分の「ポケモンex」は数えない
        let you = active(HOLDER).bench(EX);
        let mut game = with_ability(text, you, active(PLAIN).bench(benched));
        assert_eq!(game.offered_attacks(), attacks, "{benched:?}");
    }
}

#[effect_test(
    "このポケモンがいるかぎり、自分の「未来」のポケモン（「ナンジャモのテツノカシラex」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+20」される。"
)]
fn a_named_pokemon_is_excluded_from_the_group() {
    let text = "このポケモンがいるかぎり、自分の「未来」のポケモン（「ナンジャモのテツノカシラex」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+20」される。";
    for (own, counters) in [(FUTURE, 9), (ANCIENT, 5), (HOLDER, 5)] {
        // 2 匹いれば「+40」（公式 Q&A）
        let you = active(own).bench(HOLDER).bench(HOLDER);
        let mut game = with_ability(text, you, active(PLAIN));
        game.use_attack(0);
        assert_attack_done(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// 「別のポケモン」がいなければ使えない。
#[effect_test(
    "自分の番に何回でも使える。自分の場の「ロケット団のポケモン」にのっているダメカンを1個選び、自分の別のポケモンにのせ替える。"
)]
fn counters_move_from_an_owned_pokemon_to_another() {
    let text = "自分の番に何回でも使える。自分の場の「ロケット団のポケモン」にのっているダメカンを1個選び、自分の別のポケモンにのせ替える。";
    let you = active(pokemon(PLAIN).counters(1))
        .bench(HOLDER)
        .bench(pokemon(ROCKET).counters(2));
    let mut game = with_ability(text, you, active(PLAIN));
    let holder = game.bench(YOU, 0).card();
    for _ in 0..2 {
        use_ability(&mut game, holder);
        if offered(&mut game) == [ROCKET] {
            choose(&mut game, ROCKET);
        }
        assert_eq!(offered(&mut game), [PLAIN, HOLDER]);
        choose(&mut game, PLAIN);
        assert_main(&mut game);
    }
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));
    assert_eq!(game.bench(YOU, 1).damage_counters(), DamageCounters(0));
    // ダメカンののっている「ロケット団のポケモン」がいない
    assert!(!offers_ability(&mut game, holder));

    let mut alone = fighter(HOLDER, "ロケット団のイオルブ", &[]);
    alone.abilities.push(ability(text));
    let you = active(pokemon(HOLDER).counters(2));
    let mut game = scenario(alone, plain_card(), you, active(PLAIN)).build();
    let holder = game.active(YOU).card();
    assert!(!offers_ability(&mut game, holder));
}

#[effect_test(
    "自分の番に何回でも使える。自分の手札から「基本雷エネルギー」を1枚選び、自分の「ナンジャモのポケモン」につける。"
)]
fn energy_can_be_attached_to_owned_pokemon_any_number_of_times() {
    let text = "自分の番に何回でも使える。自分の手札から「基本雷エネルギー」を1枚選び、自分の「ナンジャモのポケモン」につける。";
    let you = active(PLAIN).bench(HOLDER).hand([LIGHTNING, LIGHTNING]);
    let mut game = with_ability(text, you, active(PLAIN));
    let holder = game.bench(YOU, 0).card();
    for attached in 1..=2 {
        use_ability(&mut game, holder);
        while game.waiting().1 != DecisionKind::MainAction {
            let ids = offered(&mut game);
            assert!(ids == [LIGHTNING] || ids == [HOLDER], "{ids:?}");
            choose(&mut game, ids[0]);
        }
        assert_eq!(energies(&game, 0), attached);
    }
    assert!(!offers_ability(&mut game, holder));
}

#[effect_test(
    "このカードをつけている「ホップのポケモン」は、ワザを使うためのエネルギーが無色エネルギー1個ぶん少なくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
)]
fn a_tool_works_only_on_pokemon_of_the_owner() {
    let text = "このカードをつけている「ホップのポケモン」は、ワザを使うためのエネルギーが無色エネルギー1個ぶん少なくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。";
    for (own, counters) in [(HOP, 8), (PLAIN, 5)] {
        let you = active(pokemon(own).tools([CARD]));
        let mut game = with_card(TrainerKind::Tool, text, you, active(PLAIN)).build();
        game.use_attack(0);
        assert_attack_done(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

#[effect_test(
    "このカードをつけている「リーリエのポケモン」が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。"
)]
fn fewer_prizes_are_taken_for_pokemon_of_the_owner() {
    let text = "このカードをつけている「リーリエのポケモン」が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。";
    for (defender, prizes) in [(LILLIE, 3), (PLAIN, 2)] {
        let target = pokemon(defender).tools([CARD]).counters(15);
        let opponent = active(target).bench(PLAIN);
        let mut game = with_card(TrainerKind::Tool, text, active(PLAIN), opponent).build();
        game.use_attack(0);
        while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.state().zones(YOU).prizes().len(), prizes);
    }
}

#[effect_test(
    "自分のベンチの「古代」のポケモンを1匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。"
)]
fn all_counters_move_from_a_benched_pokemon_of_a_group() {
    let text = "自分のベンチの「古代」のポケモンを1匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。";
    let you = deck(Side::new())
        .bench(pokemon(ANCIENT).counters(7))
        .bench(pokemon(FUTURE).counters(9));
    let mut game = with_attack(None, text, you, active(PLAIN)).build();
    game.use_attack(0);
    if offered(&mut game) == [ANCIENT] {
        choose(&mut game, ANCIENT);
    }
    assert_attack_done(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(7));
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(0));
    assert_eq!(game.bench(YOU, 1).damage_counters(), DamageCounters(9));
}

/// 山札から選ぶので、足りていても少なく選べる（上級ガイド p.16）。そのときは、つけるポケモンも選ぶ。
#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。名前に「タイレーツ」とつく自分のベンチポケモン全員に、山札から「基本闘エネルギー」を1枚ずつつける。そして山札を切る。"
)]
fn benched_pokemon_with_the_name_get_one_energy_from_the_deck() {
    let text = "このポケモンがバトル場にいるなら、自分の番に1回使える。名前に「タイレーツ」とつく自分のベンチポケモン全員に、山札から「基本闘エネルギー」を1枚ずつつける。そして山札を切る。";
    for taken in [1, 2] {
        let you = Side::new()
            .active(HOLDER)
            .bench(FALINKS)
            .bench(PLAIN)
            .bench(FALINKS)
            .deck([FIGHTING, FIRE, FIGHTING, FIGHTING]);
        // バトル場のポケモンの名前にも「タイレーツ」とつくが、ベンチポケモンではない
        let mut holder = fighter(HOLDER, "タイレーツ", &[]);
        holder.abilities.push(ability(text));
        let mut game = scenario(holder, plain_card(), you, active(PLAIN)).build();
        let holder = game.active(YOU).card();
        use_ability(&mut game, holder);
        for _ in 0..taken {
            assert_eq!(offered(&mut game), [FIGHTING]);
            choose(&mut game, FIGHTING);
        }
        if taken == 1 {
            game.done();
            assert_eq!(offered(&mut game), [FALINKS, FALINKS]);
        }
        while game.waiting().1 != DecisionKind::MainAction {
            choose(&mut game, FALINKS);
        }
        assert_eq!(energies(&game, 0) + energies(&game, 2), taken);
        assert!(energies(&game, 0) <= 1 && energies(&game, 1) == 0);
        assert!(game.active(YOU).energies().is_empty());
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 4 - taken);
    }
}

/// 場所の違う 2 匹のうち、効果文の場所のポケモンにだけつけられる。
fn assert_attaches_only(game: &mut Game, energy: CardId, active: usize, benched: usize) {
    while game.waiting().1 != DecisionKind::MainAction {
        let ids = offered(game);
        assert!(!ids.is_empty(), "{:?}", game.decision());
        let id = ids[0];
        assert!(ids.iter().all(|&other| other == id));
        if id != energy {
            assert_eq!(ids.len(), 1);
        }
        choose(game, id);
    }
    let attached = (game.active(YOU).energies().len(), energies(game, 0));
    assert_eq!(attached, (active, benched));
}

#[effect_test("自分のトラッシュから基本エネルギーを1枚選び、ベンチの「Nのポケモン」につける。")]
fn energy_from_the_discard_goes_to_a_benched_pokemon_of_the_owner() {
    let text = "自分のトラッシュから基本エネルギーを1枚選び、ベンチの「Nのポケモン」につける。";
    let you = |side: Side| side.hand([CARD]).discard([FIRE]);
    let game = |side| with_card(TrainerKind::Item, text, you(side), active(PLAIN)).build();
    let mut both = game(active(N).bench(N));
    both.play(CARD);
    assert_attaches_only(&mut both, FIRE, 0, 1);
    assert!(!can_play(&mut game(active(N).bench(PLAIN))));
}

#[effect_test(
    "自分の番に1回使える。自分の手札から「基本炎エネルギー」を2枚まで選び、ベンチの「ヒビキのポケモン」1匹につける。"
)]
fn energy_from_the_hand_goes_to_a_benched_pokemon_of_the_owner() {
    let text = "自分の番に1回使える。自分の手札から「基本炎エネルギー」を2枚まで選び、ベンチの「ヒビキのポケモン」1匹につける。";
    let game = |own, benched| {
        let mut holder = fighter(HOLDER, "ヒビキのホウオウex", &[]);
        holder.abilities.push(ability(text));
        let you = active(own).bench(benched).bench(HOLDER).hand([FIRE; 2]);
        scenario(holder, plain_card(), you, active(PLAIN)).build()
    };
    let mut game = game(ETHAN, PLAIN);
    let holder = game.bench(YOU, 1).card();
    use_ability(&mut game, holder);
    assert_attaches_only(&mut game, FIRE, 0, 0);
    assert_eq!(energies(&game, 1), 2);
}

#[effect_test(
    "このポケモンがベンチにいるなら、自分の番に1回使える。自分の手札からエネルギーを1枚選び、バトル場の「アオキのポケモン」につける。"
)]
fn energy_from_the_hand_goes_to_the_active_pokemon_of_the_owner() {
    let text = "このポケモンがベンチにいるなら、自分の番に1回使える。自分の手札からエネルギーを1枚選び、バトル場の「アオキのポケモン」につける。";
    let game = |own| {
        let mut holder = fighter(HOLDER, "アオキのネッコアラ", &[]);
        holder.abilities.push(ability(text));
        let you = active(own).bench(LARRY).bench(HOLDER).hand([FIRE]);
        scenario(holder, plain_card(), you, active(PLAIN)).build()
    };
    let mut both = game(LARRY);
    let holder = both.bench(YOU, 1).card();
    use_ability(&mut both, holder);
    assert_attaches_only(&mut both, FIRE, 1, 0);
    let mut other = game(PLAIN);
    let holder = other.bench(YOU, 1).card();
    assert!(!offers_ability(&mut other, holder));
}

/// バトルポケモンは選べない。
#[effect_test(
    "相手のベンチの「ポケモンex・V」1匹に、60ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn only_benched_pokemon_of_a_group_can_be_hit() {
    let text =
        "相手のベンチの「ポケモンex・V」1匹に、60ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let opponent = active(EX).bench(PLAIN).bench(V).bench(EX);
    let mut game = with_attack(None, text, deck(Side::new()), opponent).build();
    let theirs = game.active(OPPONENT).card();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [EX, V]);
    assert!(!game.offers(Choice::Card(theirs)));
    choose(&mut game, V);
    assert_attack_done(&mut game);
    let benched = [0, 1, 2].map(|i| game.bench(OPPONENT, i).damage_counters().0);
    assert_eq!((game.damage_counters(OPPONENT).0, benched), (0, [0, 6, 0]));
}

#[effect_test(
    "このポケモンについているエネルギーをすべてトラッシュし、相手のベンチの「ポケモンex」1匹に、210ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn the_active_pokemon_ex_is_not_on_the_bench() {
    let text = "このポケモンについているエネルギーをすべてトラッシュし、相手のベンチの「ポケモンex」1匹に、210ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let opponent = active(EX).bench(V);
    let mut game = with_attack(None, text, deck(Side::new()), opponent).build();
    game.use_attack(0);
    assert_attack_done(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));
}

#[effect_test(
    "自分の山札から「ヒビキのポケモン」と「基本炎エネルギー」を合計3枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn only_pokemon_of_the_owner_or_the_energy_are_searched() {
    let text = "自分の山札から「ヒビキのポケモン」と「基本炎エネルギー」を合計3枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = Side::new()
        .active(PLAIN)
        .hand([CARD])
        .deck([ETHAN, PLAIN, ROCKET, FIRE, LIGHTNING]);
    let mut game = with_card(TrainerKind::Supporter, text, you, active(PLAIN)).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIRE, ETHAN]);
}

/// 「山札を引く」のは自分。「古代」のポケモンがいなければ使えない（公式 Q&A の覚醒のドラム）。
#[effect_test("自分の場の「古代」のポケモンの数ぶん、山札を引く。")]
fn the_player_draws_for_each_ancient_pokemon() {
    let text = "自分の場の「古代」のポケモンの数ぶん、山札を引く。";
    let game = |own| {
        let you = active(own).bench(own).bench(PLAIN).hand([CARD]);
        with_card(TrainerKind::Item, text, you, active(ANCIENT)).build()
    };
    let mut drawing = game(ANCIENT);
    drawing.play(CARD);
    assert_main(&mut drawing);
    assert_eq!(drawing.ids(YOU, Zone::Hand).len(), 2);
    assert!(drawing.ids(OPPONENT, Zone::Hand).is_empty());
    assert!(!can_play(&mut game(FUTURE)));
}

/// 「たね」と書かれていないので、進化ポケモンも選べる（公式 Q&A のロトム「ロトコール」とロトムVSTAR）。
#[effect_test(
    "自分の山札から、名前に「ロトム」とつくポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。"
)]
fn evolved_pokemon_with_the_name_can_be_benched() {
    let text = "自分の山札から、名前に「ロトム」とつくポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。";
    let mut evolved = fighter(HOLDER, "しんかロトム", &[]);
    evolved.stage = Stage::Stage1;
    evolved.evolves_from = Some("コラッタ".to_owned());
    let mut user = fighter(CARD, "ロトム", &[]);
    user.attacks = vec![attack(None, text)];
    let you = Side::new().active(CARD).deck([HOLDER, PLAIN, CARD, FIRE]);
    let mut game = scenario(evolved, CardData::Pokemon(user), you, active(PLAIN)).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [CARD, HOLDER]);
    choose(&mut game, HOLDER);
    game.done();
    assert_attack_done(&mut game);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), HOLDER);
}

/// どうぐがついていなければ、「ACE SPEC」のカードも使える。「ACE SPEC」でないカードは、いつも使える。
#[effect_test(
    "このポケモンに「ポケモンのどうぐ」がついているなら、相手は手札から「ACE SPEC」のカードを出して使えない。"
)]
fn a_tool_on_the_holder_stops_the_opponents_ace_specs() {
    let text = "このポケモンに「ポケモンのどうぐ」がついているなら、相手は手札から「ACE SPEC」のカードを出して使えない。";
    let switch = "自分のバトルポケモンをベンチポケモンと入れ替える。";
    let game = |tags: &[CardTag], tools: Vec<CardId>| {
        let mut locker = fighter(HOLDER, "ゲノセクト", &[]);
        locker.abilities.push(ability(text));
        let mut item = trainer(CARD.0, TrainerKind::Item, switch);
        if let CardData::Trainer(item) = &mut item {
            item.tags = CardTags::new(tags.iter().copied()).unwrap();
        }
        let you = active(PLAIN).bench(PLAIN).hand([CARD]);
        let opponent = active(pokemon(HOLDER).tools(tools));
        scenario(locker, item, you, opponent).build()
    };
    let ace = [CardTag::AceSpec];
    assert!(!can_play(&mut game(&ace, vec![BOOSTER])));
    assert!(can_play(&mut game(&ace, vec![])));
    assert!(can_play(&mut game(&[], vec![BOOSTER])));
}
