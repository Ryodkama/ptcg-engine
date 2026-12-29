//! 実際のデッキで使われるカードの、全体の型で書いた効果文が、対戦で働くことのテスト（#226）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, PokemonSpec, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace::Heads, CoinFace::Tails, DamageMark, DecisionKind,
    EnergyType, Event, PlayerId, RetreatCost, SpecialCondition, Stage, TrainerKind, Weakness,
    WeaknessModifier, Zone,
};

use crate::data::{BasicEnergy, CardData, Pokemon, PokemonAttack};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, energy, trainer};

/// HP 300 のたねポケモン。ワザは 100 ダメージ。
pub(super) const PLAIN: CardId = CardId(1);
/// 確かめる効果文を持つポケモン。HP 200。
pub(super) const HOLDER: CardId = CardId(2);
/// HP 300 の「ポケモンex」。ワザは 100 ダメージ。
pub(super) const EX: CardId = CardId(3);
/// HP 300 のテラスタル。ワザは、炎、水、無色で 100 ダメージ。
pub(super) const TERA: CardId = CardId(4);
/// 特性「ばけがくれ」を持つポケモン。HP 100。
pub(super) const HIDER: CardId = CardId(5);
/// [`PLAIN`] の 1 進化。超タイプ。
pub(super) const STAGE1: CardId = CardId(6);
/// [`STAGE1`] の 2 進化。超タイプ。
pub(super) const STAGE2: CardId = CardId(7);
/// 確かめるトレーナーズ。
pub(super) const CARD: CardId = CardId(8);
pub(super) const FIRE: CardId = CardId(9);
pub(super) const GRASS: CardId = CardId(10);
/// 「ロケット団エネルギー」という名前のエネルギー。
pub(super) const ROCKET: CardId = CardId(11);
/// 効果を試さないスタジアム。
pub(super) const FIELD: CardId = CardId(12);
/// 「アクロマの実験」。
pub(super) const COLRESS: CardId = CardId(13);
/// 草のたねポケモン。HP 60。
pub(super) const LEAF: CardId = CardId(14);
/// 「スピアー」と「スピアーex」。
pub(super) const BEE: CardId = CardId(15);
pub(super) const BEE_EX: CardId = CardId(16);
/// かがやくポケモン。
pub(super) const FIRST: CardId = CardId(17);
pub(super) const SECOND: CardId = CardId(18);

pub(super) const PLUS: Option<DamageMark> = Some(DamageMark::Plus);
pub(super) const TIMES: Option<DamageMark> = Some(DamageMark::Times);

pub(super) fn named_energy(id: CardId, name: &str, energy_type: EnergyType) -> CardData {
    CardData::BasicEnergy(BasicEnergy {
        id,
        name: name.to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        energy_type,
    })
}

pub(super) fn named(id: CardId, name: &str, hp: u16) -> Pokemon {
    let mut pokemon = basic(id.0, name, hp);
    pokemon.attacks.push(attack(Some((100, None)), ""));
    pokemon
}

pub(super) fn tagged(mut pokemon: Pokemon, tags: impl IntoIterator<Item = CardTag>) -> Pokemon {
    pokemon.tags = CardTags::new(tags).unwrap();
    pokemon
}

pub(super) fn evolution(id: CardId, name: &str, stage: Stage, from: &str) -> Pokemon {
    let mut pokemon = named(id, name, 300);
    pokemon.stage = stage;
    pokemon.pokemon_type = EnergyType::Psychic;
    pokemon.evolves_from = Some(from.to_owned());
    pokemon
}

pub(super) fn holder() -> Pokemon {
    basic(HOLDER.0, "ためすポケモン", 200)
}

pub(super) fn with_text(damage: Option<(u16, Option<DamageMark>)>, text: &str) -> Pokemon {
    let mut holder = holder();
    holder.attacks.push(attack(damage, text));
    holder
}

pub(super) fn with_ability(text: &str) -> Pokemon {
    let mut holder = holder();
    holder.abilities.push(ability(text));
    holder.attacks.push(attack(Some((100, None)), ""));
    holder
}

/// どの場面でも使うカード。
pub(super) fn cards(holder: Pokemon, card: CardData) -> Vec<CardData> {
    let mut hider = named(HIDER, "かくれるポケモン", 100);
    hider.abilities.push(ability(
        "このポケモンは、相手のワザや特性の効果を受けない。",
    ));
    hider.abilities[0].name = "ばけがくれ".to_owned();
    let mut tera = tagged(
        named(TERA, "テラスタルのポケモン", 300),
        [CardTag::Terastal],
    );
    tera.attacks[0].cost = vec![EnergyType::Fire, EnergyType::Water, EnergyType::Colorless];
    let mut leaf = named(LEAF, "はっぱポケモン", 60);
    leaf.pokemon_type = EnergyType::Grass;
    let ex = [CardTag::Ex, CardTag::RuleBox];
    let mut colress = trainer(COLRESS.0, TrainerKind::Supporter, NOT_TESTED);
    if let CardData::Trainer(card) = &mut colress {
        card.name = "アクロマの実験".to_owned();
    }
    vec![
        CardData::Pokemon(named(PLAIN, "ふつうのポケモン", 300)),
        CardData::Pokemon(holder),
        CardData::Pokemon(tagged(named(EX, "つよいポケモンex", 300), ex)),
        CardData::Pokemon(tera),
        CardData::Pokemon(hider),
        CardData::Pokemon(evolution(
            STAGE1,
            "いちしんか",
            Stage::Stage1,
            "ふつうのポケモン",
        )),
        CardData::Pokemon(evolution(STAGE2, "にしんか", Stage::Stage2, "いちしんか")),
        card,
        energy(FIRE.0),
        named_energy(GRASS, "基本草エネルギー", EnergyType::Grass),
        named_energy(ROCKET, "ロケット団エネルギー", EnergyType::Darkness),
        trainer(FIELD.0, TrainerKind::Stadium, NOT_TESTED),
        colress,
        CardData::Pokemon(leaf),
        CardData::Pokemon(named(BEE, "スピアー", 100)),
        CardData::Pokemon(tagged(named(BEE_EX, "スピアーex", 100), ex)),
    ]
}

/// 3 ターン目の、自分の番の場面。サイドは 6 枚ずつ。
pub(super) fn scenario(holder: Pokemon, card: CardData, you: Side, opponent: Side) -> Scenario {
    scenario_of(cards(holder, card), you, opponent)
}

pub(super) fn scenario_of(cards: Vec<CardData>, you: Side, opponent: Side) -> Scenario {
    Scenario::new(db(cards))
        .turn(3)
        .you(you.prizes([FIRE; 6]))
        .opponent(opponent.prizes([FIRE; 6]).deck([FIRE; 6]))
}

pub(super) fn no_card() -> CardData {
    trainer(CARD.0, TrainerKind::Item, NOT_TESTED)
}

/// `holder` がバトル場にいる場面。
pub(super) fn holder_game(holder: Pokemon, active: PokemonSpec, you: Side, opponent: Side) -> Game {
    scenario(holder, no_card(), you.active(active), opponent).build()
}

/// `text` のトレーナーズを手札に持つ場面。
pub(super) fn card_game(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Game {
    let card = trainer(CARD.0, kind, text);
    scenario(holder(), card, you.hand([CARD]), opponent).build()
}

/// `text` のどうぐをつけた相手のバトルポケモン `active` を、[`PLAIN`] か `user` で攻撃する場面。
pub(super) fn tool_game(
    text: &str,
    user: PokemonSpec,
    active: PokemonSpec,
    bench: &[PokemonSpec],
) -> Game {
    let card = trainer(CARD.0, TrainerKind::Tool, text);
    let opponent = Side::new().active(active.tools([CARD]));
    let opponent = bench
        .iter()
        .fold(opponent, |side, spec| side.bench(spec.clone()));
    let you = Side::new().active(user).bench(PLAIN).bench(LEAF);
    let you = you.deck([FIRE; 3]);
    scenario(holder(), card, you, opponent).build()
}

pub(super) fn play(game: &mut Game) {
    game.play(CARD);
    game.decision();
}

pub(super) fn hit(game: &mut Game) {
    game.use_attack(0);
    game.decision();
}

pub(super) fn counters(game: &Game, player: PlayerId) -> u16 {
    game.damage_counters(player).0
}

pub(super) fn on_bench(game: &Game, player: PlayerId) -> Vec<u16> {
    let bench = game.state().zones(player).bench().iter();
    bench.map(|pokemon| pokemon.damage_counters().0).collect()
}

/// 自分が、選択肢のうち `id` の最初の 1 枚を選ぶ。
pub(super) fn pick(game: &mut Game, id: CardId) {
    pick_by(game, YOU, id);
}

/// 選ばずに終えられない選択で、自分が `id` を選ぶ。
pub(super) fn must_pick(game: &mut Game, id: CardId) {
    assert!(!game.offers(Choice::Done));
    pick(game, id);
}

pub(super) fn pick_by(game: &mut Game, player: PlayerId, id: CardId) {
    assert_eq!(game.decision().player(), player);
    let choices = game.decision().choices().to_vec();
    let found = choices
        .iter()
        .find(|&&choice| matches!(choice, Choice::Card(card) if game.id_of(card) == id));
    game.apply(*found.unwrap_or_else(|| panic!("{id:?} を選べない：{choices:?}")));
}

pub(super) fn offered(game: &mut Game) -> Vec<CardId> {
    let choices = game.decision().choices().to_vec();
    let mut ids = Vec::new();
    for choice in choices {
        if let Choice::Card(card) = choice {
            ids.push(game.id_of(card));
        }
    }
    ids.sort_unstable();
    ids
}

pub(super) fn sorted(mut ids: Vec<CardId>) -> Vec<CardId> {
    ids.sort_unstable();
    ids
}

pub(super) fn main_phase(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

pub(super) fn plain() -> Side {
    Side::new().active(PLAIN)
}

// --- ワザ ---

#[effect_test("自分の手札の枚数×2個ぶんのダメカンを、相手のバトルポケモンにのせる。")]
fn counters_for_each_card_in_hand() {
    const TEXT: &str = "自分の手札の枚数×2個ぶんのダメカンを、相手のバトルポケモンにのせる。";
    let holder = with_text(None, TEXT);
    let you = Side::new().hand([FIRE, GRASS, FIRE]);
    let mut game = holder_game(holder, HOLDER.into(), you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 6);
}

#[effect_test(
    "場にスタジアムが出ているなら、60ダメージ追加。その後、そのスタジアムをトラッシュする。"
)]
fn a_stadium_adds_damage_and_is_discarded() {
    const TEXT: &str =
        "場にスタジアムが出ているなら、60ダメージ追加。その後、そのスタジアムをトラッシュする。";
    for (stadium, damage) in [(false, 6), (true, 12)] {
        let opponent = plain();
        let opponent = if stadium {
            opponent.stadium(FIELD)
        } else {
            opponent
        };
        let holder = with_text(Some((60, PLUS)), TEXT);
        let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
        let discarded = if stadium { vec![FIELD] } else { Vec::new() };
        assert_eq!(game.ids(OPPONENT, Zone::Discard), discarded);
    }
}

#[effect_test(
    "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、130ダメージ追加。"
)]
fn energies_beyond_the_cost_add_damage() {
    const TEXT: &str =
        "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、130ダメージ追加。";
    for (energies, damage) in [(2, 10), (3, 23)] {
        let mut holder = with_text(Some((100, PLUS)), TEXT);
        holder.attacks[0].cost = vec![EnergyType::Fire];
        let active = pokemon(HOLDER).energies(vec![FIRE; energies]);
        let mut game = holder_game(holder, active, Side::new(), plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("このポケモンに「ロケット団エネルギー」がついているなら、60ダメージ追加。")]
fn a_named_card_attached_adds_damage() {
    const TEXT: &str = "このポケモンに「ロケット団エネルギー」がついているなら、60ダメージ追加。";
    for (energies, damage) in [
        ([FIRE, FIRE], 6),
        ([ROCKET, FIRE], 12),
        ([ROCKET, ROCKET], 12),
    ] {
        let holder = with_text(Some((60, PLUS)), TEXT);
        let active = pokemon(HOLDER).energies(energies);
        let mut game = holder_game(holder, active, Side::new(), plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("前の相手の番に、このポケモンが受けたワザのダメージと同じダメージ追加。")]
fn damage_taken_last_turn_is_added() {
    const TEXT: &str = "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージ追加。";
    let holder = with_text(Some((50, PLUS)), TEXT);
    let opponent = Side::new().active(HOLDER);
    let you = Side::new().deck([FIRE; 3]);
    let mut game = holder_game(holder, PLAIN.into(), you, opponent);
    hit(&mut game);
    // 50 と、前の番に受けた 100。
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 15);
    game.end_turn();
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 20);
}

#[effect_test(
    "相手のバトルポケモンが持つワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。"
)]
fn the_chosen_attack_is_forbidden() {
    const TEXT: &str = "相手のバトルポケモンが持つワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。";
    let mut holder = with_text(Some((30, None)), TEXT);
    holder.attacks.push(PokemonAttack {
        name: "ほかのワザ".to_owned(),
        ..attack(Some((10, None)), "")
    });
    let you = Side::new().deck([FIRE; 3]);
    let opponent = Side::new().active(HOLDER);
    let mut game = holder_game(holder, HOLDER.into(), you, opponent);
    game.use_attack(0);
    assert_eq!(game.decision().player(), YOU);
    assert_eq!(game.decision().choices().len(), 2);
    let second = game.decision().choices()[1];
    game.apply(second);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.offered_attacks(), [0]);
    game.end_turn();
    game.end_turn();
    assert_eq!(game.offered_attacks(), [0, 1]);
    // 選ぶのは、相手のポケモンが持つワザ。
    let mut game = holder_game(with_text(None, TEXT), HOLDER.into(), Side::new(), plain());
    game.use_attack(0);
    let choices = game.decision().choices().to_vec();
    assert_eq!(choices.len(), 1);
    let theirs = game.active(OPPONENT).card();
    let is_theirs = |choice| matches!(choice, Choice::AttackOf { card, .. } if card == theirs);
    assert!(is_theirs(choices[0]));
}

#[effect_test(
    "自分の山札の残り枚数が3枚以下なら、相手のベンチポケモン2匹にも、それぞれ120ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_small_deck_spreads_damage() {
    const TEXT: &str = "自分の山札の残り枚数が3枚以下なら、相手のベンチポケモン2匹にも、それぞれ120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for deck in [3, 4] {
        let holder = with_text(Some((20, None)), TEXT);
        let opponent = plain().bench(PLAIN).bench(PLAIN).bench(PLAIN);
        let you = Side::new().deck(vec![FIRE; deck]);
        let mut game = holder_game(holder, HOLDER.into(), you, opponent);
        game.use_attack(0);
        if deck == 3 {
            must_pick(&mut game, PLAIN);
            must_pick(&mut game, PLAIN);
        }
        game.decision();
        let mut bench = on_bench(&game, OPPONENT);
        bench.sort_unstable();
        assert_eq!(bench, if deck == 3 { [0, 12, 12] } else { [0; 3] });
        assert_eq!(counters(&game, OPPONENT), 2);
    }
}

#[effect_test(
    "自分の手札を1枚選び、トラッシュする。その後、相手は相手自身の手札を1枚選び、トラッシュする。"
)]
fn both_players_discard_a_card_of_their_choice() {
    const TEXT: &str = "自分の手札を1枚選び、トラッシュする。その後、相手は相手自身の手札を1枚選び、トラッシュする。";
    let holder = || with_text(None, TEXT);
    let you = Side::new().hand([FIRE, GRASS]);
    let mut game = holder_game(holder(), HOLDER.into(), you, plain().hand([LEAF, EX]));
    game.use_attack(0);
    must_pick(&mut game, GRASS);
    assert!(!game.offers(Choice::Done));
    pick_by(&mut game, OPPONENT, EX);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Discard), [GRASS]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [EX]);
    // 自分の手札が無ければ、「その後」は行わない。
    let mut game = holder_game(holder(), HOLDER.into(), Side::new(), plain().hand([LEAF]));
    hit(&mut game);
    assert!(game.ids(OPPONENT, Zone::Discard).is_empty());
}

#[effect_test(
    "自分の山札から草ポケモンとスタジアムを合計3枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn grass_pokemon_and_stadiums_are_searched_together() {
    const TEXT: &str = "自分の山札から草ポケモンとスタジアムを合計3枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let holder = with_text(None, TEXT);
    let you = Side::new().deck([LEAF, FIELD, PLAIN, GRASS, LEAF, FIELD]);
    let mut game = holder_game(holder, HOLDER.into(), you, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIELD, LEAF]);
    assert!(game.offers(Choice::Done));
    for id in [LEAF, FIELD, LEAF] {
        pick(&mut game, id);
    }
    game.decision();
    assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [FIELD, LEAF, LEAF]);
}

#[effect_test(
    "ダメカンがのっているおたがいのベンチポケモン全員にも、それぞれ40ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn only_damaged_benched_pokemon_are_hit() {
    const TEXT: &str = "ダメカンがのっているおたがいのベンチポケモン全員にも、それぞれ40ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let holder = with_text(Some((150, None)), TEXT);
    let benches = |side: Side| side.bench(PLAIN).bench(pokemon(PLAIN).counters(1));
    let opponent = benches(Side::new().active(pokemon(PLAIN).counters(1)));
    let active = pokemon(HOLDER).counters(1);
    let mut game = holder_game(holder, active, benches(Side::new()), opponent);
    hit(&mut game);
    assert_eq!(on_bench(&game, YOU), [0, 5]);
    assert_eq!(on_bench(&game, OPPONENT), [0, 5]);
    let active = (counters(&game, YOU), counters(&game, OPPONENT));
    assert_eq!(active, (1, 16));
}

#[effect_test(
    "自分の手札からエネルギーを3枚までトラッシュし、その枚数×60ダメージを、相手のポケモン1匹に与える。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn discarded_energies_damage_a_chosen_pokemon() {
    const TEXT: &str = "自分の手札からエネルギーを3枚までトラッシュし、その枚数×60ダメージを、相手のポケモン1匹に与える。［ベンチは弱点・抵抗力を計算しない。］";
    let holder = with_text(None, TEXT);
    let four = Side::new().hand([FIRE; 4]);
    let opponent = plain().bench(EX);
    let mut game = holder_game(holder.clone(), HOLDER.into(), four, opponent.clone());
    game.use_attack(0);
    for _ in 0..3 {
        pick(&mut game, FIRE);
    }
    must_pick(&mut game, PLAIN);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 18);
    let you = Side::new().hand([FIRE, GRASS, LEAF, FIRE]);
    let mut game = holder_game(holder, HOLDER.into(), you, opponent);
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRE, GRASS]);
    pick(&mut game, FIRE);
    pick(&mut game, GRASS);
    game.done();
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(on_bench(&game, OPPONENT), [12]);
    assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [FIRE, LEAF]);
}

/// のせ替えの出来事の、取り除いたポケモン、のせる先、取り除いた数、のせた数。
pub(super) fn moves(game: &mut Game) -> Vec<(CardId, CardId, u16, u16)> {
    let log = game.state_mut().take_events();
    log.view(OPPONENT)
        .into_iter()
        .filter_map(|event| {
            if let Event::DamageCountersMoved {
                from,
                to,
                counters,
                placed,
            } = event
            {
                Some((from.card().id(), to.card().id(), counters.0, placed.0))
            } else {
                None
            }
        })
        .collect()
}

#[effect_test(
    "相手のバトルポケモンをこんらんにする。相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。"
)]
fn counters_are_moved_freely_among_the_opponents_pokemon() {
    const TEXT: &str = "相手のバトルポケモンをこんらんにする。相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。";
    let holder = || with_text(None, TEXT);
    let opponent = || {
        Side::new()
            .active(pokemon(PLAIN).counters(2))
            .bench(EX)
            .bench(HIDER)
    };
    let mut game = holder_game(holder(), HOLDER.into(), Side::new(), opponent());
    game.use_attack(0);
    pick(&mut game, PLAIN);
    pick(&mut game, EX);
    pick(&mut game, PLAIN);
    // ばけがくれのポケモンには、のせ替えられず、なくなる。
    pick(&mut game, HIDER);
    game.decision();
    assert_eq!(moves(&mut game), [(PLAIN, EX, 1, 1), (PLAIN, HIDER, 1, 0)]);
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(on_bench(&game, OPPONENT), [1, 0]);
    let confused = game.active(OPPONENT).conditions();
    assert!(confused.has(SpecialCondition::Confused));
    // 途中でやめると、残りは聞かれない。
    let mut game = holder_game(holder(), HOLDER.into(), Side::new(), opponent());
    game.use_attack(0);
    game.done();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&game, OPPONENT), 2);
    // ダメカンがのっているポケモンだけから選び、バトルポケモンにものせ替えられる。
    let opponent = plain().bench(pokemon(EX).counters(1));
    let mut game = holder_game(holder(), HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    assert_eq!(offered(&mut game), [EX]);
    pick(&mut game, EX);
    must_pick(&mut game, PLAIN);
    game.decision();
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (1, vec![0])
    );
}

#[effect_test("相手の手札を見て、その中からカードを1枚選び、相手の山札の下にもどす。")]
fn a_card_in_the_opponents_hand_goes_under_the_deck() {
    const TEXT: &str = "相手の手札を見て、その中からカードを1枚選び、相手の山札の下にもどす。";
    let holder = with_text(Some((30, None)), TEXT);
    let mut game = holder_game(holder, HOLDER.into(), Side::new(), plain().hand([LEAF, EX]));
    game.use_attack(0);
    game.decision();
    let view = game.state().observe(YOU);
    assert_eq!(view.player(OPPONENT).hand().known().len(), 2);
    must_pick(&mut game, EX);
    game.decision();
    // もどしたあと、相手の番のはじめに山札の上を 1 枚引いている。
    let hand = game.ids(OPPONENT, Zone::Hand);
    assert_eq!((hand.len(), hand[0]), (2, LEAF));
    assert!(!hand.contains(&EX));
    let bottom = game.state().zones(OPPONENT).deck()[0];
    assert_eq!(game.id_of(bottom), EX);
}

#[effect_test(
    "相手のポケモンを6回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×20ダメージ。（1匹を2回以上選べる。）"
)]
fn each_pick_adds_damage_to_the_chosen_pokemon() {
    const TEXT: &str = "相手のポケモンを6回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×20ダメージ。（1匹を2回以上選べる。）";
    let mut holder = with_text(None, TEXT);
    holder.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    let opponent = Side::new().active(HOLDER).bench(EX).bench(LEAF);
    let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    for id in [HOLDER, EX, HOLDER, HOLDER, EX, HOLDER] {
        pick(&mut game, id);
    }
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 8);
    assert_eq!(on_bench(&game, OPPONENT), [4, 0]);
}

#[effect_test(
    "このポケモンについている「ロケット団エネルギー」を1枚選び、トラッシュする。その場合、相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。"
)]
fn the_opponents_active_pokemon_is_discarded_without_prizes() {
    const TEXT: &str = "このポケモンについている「ロケット団エネルギー」を1枚選び、トラッシュする。その場合、相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。";
    let holder = || with_text(None, TEXT);
    let opponent = || {
        Side::new()
            .active(pokemon(PLAIN).energies([FIRE]))
            .bench(EX)
    };
    let active = pokemon(HOLDER).energies([ROCKET, ROCKET, FIRE]);
    let mut game = holder_game(holder(), active, Side::new(), opponent());
    game.use_attack(0);
    must_pick(&mut game, ROCKET);
    let (player, kind) = game.waiting();
    assert!(player == OPPONENT && matches!(kind, DecisionKind::NewActive { .. }));
    assert_eq!(sorted(game.ids(OPPONENT, Zone::Discard)), [PLAIN, FIRE]);
    assert_eq!(game.ids(YOU, Zone::Discard), [ROCKET]);
    assert_eq!(game.ids(YOU, Zone::Prizes).len(), 6);
    assert_eq!(game.active(YOU).energies().len(), 2);
    // トラッシュするエネルギーが無ければ、何も起きない。
    let active = pokemon(HOLDER).energies([FIRE]);
    let mut game = holder_game(holder(), active, Side::new(), opponent());
    hit(&mut game);
    assert!(game.ids(OPPONENT, Zone::Discard).is_empty());
}

#[effect_test("相手のバトルポケモンにダメカンがのっているなら、このワザのダメージは「30」になる。")]
fn damage_becomes_smaller_against_a_damaged_pokemon() {
    const TEXT: &str =
        "相手のバトルポケモンにダメカンがのっているなら、このワザのダメージは「30」になる。";
    for (before, after) in [(0, 26), (1, 4), (2, 5)] {
        let holder = with_text(Some((260, None)), TEXT);
        let opponent = Side::new().active(pokemon(PLAIN).counters(before));
        let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), after);
    }
}

#[effect_test("自分の場の「スピアー（『ポケモンex』をふくむ）」の数×110ダメージ。")]
fn both_forms_of_a_pokemon_are_counted() {
    const TEXT: &str = "自分の場の「スピアー（『ポケモンex』をふくむ）」の数×110ダメージ。";
    let mut holder = with_text(Some((110, TIMES)), TEXT);
    holder.name = "スピアー".to_owned();
    let you = Side::new().bench(BEE_EX).bench(PLAIN);
    let mut game = holder_game(holder, HOLDER.into(), you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 22);
}

#[effect_test(
    "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが13枚以上あるなら、相手のポケモンを2匹選び、それぞれのっているダメカンの数が4倍になるように、ダメカンをのせる。"
)]
fn enough_hiders_in_the_discard_quadruple_counters() {
    const TEXT: &str = "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが13枚以上あるなら、相手のポケモンを2匹選び、それぞれのっているダメカンの数が4倍になるように、ダメカンをのせる。";
    for discarded in [12, 13] {
        let holder = with_text(None, TEXT);
        let active = pokemon(PLAIN).counters(3);
        let opponent = Side::new()
            .active(active)
            .bench(pokemon(TERA).counters(2))
            .bench(EX);
        let you = Side::new().discard(vec![HIDER; discarded]);
        let mut game = holder_game(holder, HOLDER.into(), you, opponent);
        game.use_attack(0);
        if discarded == 13 {
            must_pick(&mut game, PLAIN);
            must_pick(&mut game, TERA);
            game.decision();
            assert_eq!(counters(&game, OPPONENT), 12);
            assert_eq!(on_bench(&game, OPPONENT), [8, 0]);
        } else {
            game.decision();
            assert_eq!(counters(&game, OPPONENT), 3);
        }
    }
}

// --- 特性 ---

#[effect_test(
    "対戦準備でポケモンをバトル場に出すとき、このカードが手札にあるなら、ウラにしてバトル場に出してよい。"
)]
fn a_card_that_may_start_in_the_active_spot() {
    const TEXT: &str = "対戦準備でポケモンをバトル場に出すとき、このカードが手札にあるなら、ウラにしてバトル場に出してよい。";
    let ability = ability(TEXT);
    let mut holder = holder();
    holder.stage = Stage::Stage2;
    holder.evolves_from = Some("いちしんか".to_owned());
    holder.abilities.push(ability);
    let mut deck = vec![HOLDER; 59];
    deck.push(PLAIN);
    let cards = scenario(holder, no_card(), plain(), plain())
        .build()
        .catalog();
    let mut asked = 0;
    for seed in 0..20 {
        let decks = [deck.clone(), deck.clone()];
        let state = ptcg_engine::GameState::new(cards.clone(), decks, [seed; 32]);
        let mut state = state.unwrap();
        while let ptcg_engine::StepResult::Decision(decision) = state.step() {
            let kind = decision.kind();
            if kind == DecisionKind::MainAction {
                break;
            }
            asked += u32::from(kind == DecisionKind::Mulligan);
            let last = *decision.choices().last().unwrap();
            state.apply(last).unwrap();
        }
        let active = state.zones(YOU).active().unwrap().card();
        assert!([HOLDER, PLAIN].contains(&state.card(active).unwrap().id()));
    }
    assert!(asked > 20, "{asked}");
}

#[effect_test(
    "このポケモンがいるかぎり、自分のポケモン全員についている「基本草エネルギー」は、それぞれ草エネルギー2個ぶんとしてはたらく。この特性の効果は重ならない。"
)]
fn basic_grass_energy_counts_as_two() {
    const TEXT: &str = "このポケモンがいるかぎり、自分のポケモン全員についている「基本草エネルギー」は、それぞれ草エネルギー2個ぶんとしてはたらく。この特性の効果は重ならない。";
    let active = pokemon(TERA).energies([GRASS, FIRE]);
    let you = Side::new().bench(HOLDER).bench(HOLDER);
    let opponent = Side::new().active(pokemon(PLAIN).energies([GRASS]));
    let game = holder_game(with_ability(TEXT), active, you, opponent);
    let view = game.state().observe(YOU);
    for (player, expected) in [(YOU, vec![2, 1]), (OPPONENT, vec![1])] {
        let provided = view.player(player).active().unwrap().provided().to_vec();
        let units: Vec<u8> = provided.iter().map(|energy| energy.units()).collect();
        assert_eq!(units, expected);
    }
}

#[effect_test("このポケモンは、相手のワザや特性の効果を受けない。")]
fn a_hiding_pokemon_ignores_the_opponents_attack_effects() {
    const TEXT: &str = "このポケモンは、相手のワザや特性の効果を受けない。";
    let holder = with_ability(TEXT);
    let mut game = holder_game(holder, HOLDER.into(), Side::new().deck([FIRE; 3]), plain());
    game.end_turn();
    let target = ptcg_engine::Target::Active(ptcg_engine::PlayerSpec::You);
    let count = ptcg_engine::Expr::Const(2);
    // 効果は、いつもプレイヤー 0 のバトルポケモンのワザとして行う。自分の効果は受ける。
    game.resolve(ptcg_engine::Effect::PlaceDamageCounters { target, count });
    game.decision();
    assert_eq!(counters(&game, YOU), 2);
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 12);
}

#[effect_test(
    "このポケモンがいるかぎり、相手のバトルポケモンがきぜつするたび、自分はコインを1回投げる。オモテなら、サイドを1枚多くとる。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn a_coin_may_give_one_more_prize() {
    const TEXT: &str = "このポケモンがいるかぎり、相手のバトルポケモンがきぜつするたび、自分はコインを1回投げる。オモテなら、サイドを1枚多くとる。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    for (coin, count) in [(Heads, 2), (Tails, 1)] {
        let you = Side::new().active(PLAIN).bench(HOLDER).bench(HOLDER);
        let opponent = Side::new().active(LEAF).bench(PLAIN);
        let scenario = scenario(with_ability(TEXT), no_card(), you, opponent);
        let mut game = scenario.coins([coin]).build();
        game.use_attack(0);
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count }));
    }
}

#[effect_test(
    "このポケモンがいるかぎり、おたがいのポケモン全員にのっているダメカンは、別のポケモンにのせ替えられない。"
)]
fn damage_counters_stay_where_they_are() {
    const TEXT: &str = "このポケモンがいるかぎり、おたがいのポケモン全員にのっているダメカンは、別のポケモンにのせ替えられない。";
    let text = "相手のバトルポケモンをこんらんにする。相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。";
    let mut holder = with_ability(TEXT);
    holder.attacks[0] = attack(None, text);
    let active = pokemon(PLAIN).counters(2);
    let opponent = Side::new().active(active).bench(EX);
    let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    pick(&mut game, PLAIN);
    pick(&mut game, EX);
    game.done();
    game.decision();
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (2, vec![0])
    );
    assert_eq!(moves(&mut game), []);
}

#[effect_test(
    "自分の番に、このカードを手札からベンチに出したとき、1回使える。このポケモンをバトルポケモンと入れ替える。入れ替えた場合、自分の場のポケモンについているエネルギーを好きなだけ選び、このポケモンにつけ替える。"
)]
fn entering_can_take_the_active_spot_with_energies() {
    const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。このポケモンをバトルポケモンと入れ替える。入れ替えた場合、自分の場のポケモンについているエネルギーを好きなだけ選び、このポケモンにつけ替える。";
    let active = pokemon(PLAIN).energies([FIRE, GRASS]);
    let you = Side::new()
        .bench(pokemon(EX).energies([ROCKET]))
        .hand([HOLDER]);
    let mut game = holder_game(with_ability(TEXT), active, you, plain());
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    let choices = game.decision().choices().to_vec();
    let ability = choices
        .into_iter()
        .find(|c| matches!(c, Choice::UseAbility { .. }));
    game.apply(ability.unwrap());
    assert_eq!(offered(&mut game), [FIRE, GRASS, ROCKET]);
    pick(&mut game, ROCKET);
    pick(&mut game, FIRE);
    game.done();
    main_phase(&mut game);
    let active = game.active(YOU);
    assert_eq!(game.id_of(active.card()), HOLDER);
    assert_eq!(active.energies().len(), 2);
}

#[effect_test(
    "相手のトラッシュに、名前に「アクロマ」とつくカードがあるなら、このポケモンが「トライフロスト」を使うためのエネルギーは、無色エネルギー1個になる。"
)]
fn an_attack_gets_cheaper_with_a_name_in_the_discard() {
    const TEXT: &str = "相手のトラッシュに、名前に「アクロマ」とつくカードがあるなら、このポケモンが「トライフロスト」を使うためのエネルギーは、無色エネルギー1個になる。";
    for (discarded, usable) in [(FIELD, false), (COLRESS, true)] {
        let mut holder = with_ability(TEXT);
        holder.attacks.push(PokemonAttack {
            name: "トライフロスト".to_owned(),
            cost: vec![EnergyType::Water, EnergyType::Metal, EnergyType::Colorless],
            ..attack(Some((110, None)), "")
        });
        let active = pokemon(HOLDER).energies([FIRE]);
        let opponent = plain().discard([discarded]);
        let mut game = holder_game(holder, active, Side::new(), opponent);
        assert_eq!(game.offered_attacks().contains(&1), usable);
    }
}

// --- スタジアム ---

#[effect_test(
    "おたがいのベンチポケモン全員は、相手のワザや特性の効果で、ダメカンがのらない。［ワザのダメージは受ける。］"
)]
fn benched_pokemon_get_no_counters_from_the_opponent() {
    const TEXT: &str = "おたがいのベンチポケモン全員は、相手のワザや特性の効果で、ダメカンがのらない。［ワザのダメージは受ける。］";
    let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let text = "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが13枚以上あるなら、相手のポケモンを2匹選び、それぞれのっているダメカンの数が4倍になるように、ダメカンをのせる。";
    let you = Side::new()
        .active(HOLDER)
        .discard([HIDER; 13])
        .stadium(CARD);
    let active = pokemon(PLAIN).counters(1);
    let opponent = Side::new().active(active).bench(pokemon(EX).counters(1));
    let mut game = scenario(with_text(None, text), card, you, opponent).build();
    game.use_attack(0);
    pick(&mut game, PLAIN);
    pick(&mut game, EX);
    game.decision();
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (4, vec![1])
    );
}

#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（悪ポケモンをのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。"
)]
fn a_dangerous_place_to_enter() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（悪ポケモンをのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    let kind = TrainerKind::Stadium;
    let mut dark = holder();
    dark.pokemon_type = EnergyType::Darkness;
    let you = plain().hand([CARD, LEAF, HOLDER]);
    let mut game = scenario(dark, trainer(CARD.0, kind, TEXT), you, plain()).build();
    play(&mut game);
    for id in [LEAF, HOLDER] {
        let card = game.in_hand(YOU, id);
        game.apply(Choice::PlayBasic { card });
        main_phase(&mut game);
    }
    assert_eq!(on_bench(&game, YOU), [2, 0]);
}

#[effect_test(
    "自分の場に「テラスタル」のポケモンがいるプレイヤーが、ベンチに出せるポケモンの数は8匹になる。（このカードがトラッシュされたときか、自分の場に「テラスタル」のポケモンがいなくなったとき、ベンチが5匹になるまでトラッシュする。おたがいにトラッシュするなら、このカードの持ち主から行う。）"
)]
fn a_wider_bench_for_terastal_players() {
    const TEXT: &str = "自分の場に「テラスタル」のポケモンがいるプレイヤーが、ベンチに出せるポケモンの数は8匹になる。（このカードがトラッシュされたときか、自分の場に「テラスタル」のポケモンがいなくなったとき、ベンチが5匹になるまでトラッシュする。おたがいにトラッシュするなら、このカードの持ち主から行う。）";
    let you = (0..5).fold(Side::new().active(TERA), |side, _| side.bench(PLAIN));
    let you = you.hand([CARD, PLAIN, PLAIN, PLAIN, PLAIN]);
    let you = you.deck([FIRE; 3]);
    let opponent = (0..5).fold(Side::new().active(TERA), |side, _| side.bench(PLAIN));
    let opponent = opponent.hand([PLAIN]);
    let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let mut game = scenario(holder(), card, you, opponent).build();
    let basic = game.in_hand(YOU, PLAIN);
    assert!(!game.offers(Choice::PlayBasic { card: basic }));
    play(&mut game);
    for _ in 0..3 {
        let card = game.in_hand(YOU, PLAIN);
        game.apply(Choice::PlayBasic { card });
    }
    let ninth = game.in_hand(YOU, PLAIN);
    assert!(!game.offers(Choice::PlayBasic { card: ninth }));
    game.end_turn();
    let card = game.in_hand(OPPONENT, PLAIN);
    assert!(game.offers(Choice::PlayBasic { card }));
}

#[effect_test(
    "おたがいのポケモン（「ルールを持つポケモン」をのぞく）全員は、相手の「ポケモンex・V」からワザのダメージを受けない。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。"
)]
fn pokemon_without_rules_are_safe_from_ex() {
    const TEXT: &str = "おたがいのポケモン（「ルールを持つポケモン」をのぞく）全員は、相手の「ポケモンex・V」からワザのダメージを受けない。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。";
    for (user, target, damage) in [(EX, PLAIN, 0), (EX, EX, 10), (PLAIN, PLAIN, 10)] {
        let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
        let you = Side::new().active(user).stadium(CARD);
        let mut game = scenario(holder(), card, you, Side::new().active(target)).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage, "{user:?} {target:?}");
    }
}

#[effect_test(
    "おたがいの場の「テラスタル」のポケモン全員は、ワザを使うためのエネルギーが、それぞれ無色エネルギー1個ぶん多くなる。"
)]
fn terastal_attacks_cost_more() {
    const TEXT: &str = "おたがいの場の「テラスタル」のポケモン全員は、ワザを使うためのエネルギーが、それぞれ無色エネルギー1個ぶん多くなる。";
    let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let you = Side::new().active(TERA).bench(PLAIN).stadium(CARD);
    let game = scenario(holder(), card, you, Side::new().active(TERA)).build();
    let view = game.state().observe(YOU);
    let cost = |pokemon: &ptcg_engine::PokemonView| pokemon.stats().unwrap().attack_costs()[0];
    let own = view.player(YOU);
    assert_eq!(cost(own.active().unwrap()), 4);
    assert_eq!(cost(&own.bench()[0]), 0);
    assert_eq!(cost(view.player(OPPONENT).active().unwrap()), 4);
}

fn use_stadium(game: &mut Game) {
    play(game);
    game.apply(Choice::UseStadium);
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を1枚選び、山札の上にもどしてよい。"
)]
fn a_card_in_hand_can_go_on_top_of_the_deck() {
    const TEXT: &str =
        "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を1枚選び、山札の上にもどしてよい。";
    let kind = TrainerKind::Stadium;
    let mut game = card_game(
        kind,
        TEXT,
        plain().hand([LEAF, FIRE]).deck([GRASS; 2]),
        plain(),
    );
    use_stadium(&mut game);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    let deck = game.state().zones(YOU).deck();
    assert_eq!(game.id_of(*deck.last().unwrap()), LEAF);
    assert!(!game.offers(Choice::UseStadium));
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札からたねポケモンを1枚選び、ベンチに出してよい。そして山札を切る。この効果を使ったなら、自分の番は終わる。"
)]
fn a_search_that_ends_the_turn() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札からたねポケモンを1枚選び、ベンチに出してよい。そして山札を切る。この効果を使ったなら、自分の番は終わる。";
    for found in [true, false] {
        let you = (0..4).fold(plain(), |side, _| side.bench(PLAIN));
        let you = you.deck([FIRE, LEAF, LEAF, STAGE1]);
        let opponent = (0..5).fold(plain(), |side, _| side.bench(PLAIN));
        let mut game = card_game(TrainerKind::Stadium, TEXT, you, opponent);
        use_stadium(&mut game);
        assert_eq!(offered(&mut game), [LEAF]);
        if found {
            pick(&mut game, LEAF);
        } else {
            game.done();
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(on_bench(&game, YOU).len(), 4 + usize::from(found));
    }
}

// --- グッズとサポート ---

#[effect_test(
    "おたがいのプレイヤーは、それぞれ自分の手札が5枚になるようにトラッシュする。（トラッシュは相手から行う。手札が5枚以下のプレイヤーはトラッシュしない。）"
)]
fn hands_are_trimmed_to_five() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ自分の手札が5枚になるようにトラッシュする。（トラッシュは相手から行う。手札が5枚以下のプレイヤーはトラッシュしない。）";
    let you = || plain().hand([FIRE; 6]);
    let mut game = card_game(TrainerKind::Item, TEXT, you(), plain().hand([FIRE; 7]));
    game.play(CARD);
    for player in [OPPONENT, OPPONENT, YOU] {
        assert!(!game.offers(Choice::Done));
        pick_by(&mut game, player, FIRE);
    }
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 5);
    assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 5);
    // このカードを除いて 5 枚なら、使えない（公式 Q&A）。
    let you = plain().hand([FIRE; 5]);
    let mut game = card_game(TrainerKind::Item, TEXT, you, plain().hand([FIRE; 5]));
    let card = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::Play { card }));
}

#[effect_test(
    "自分のポケモン1匹のHPを「60」回復する。その後、回復したポケモンについているエネルギーを1個選び、トラッシュする。"
)]
fn healing_costs_an_energy() {
    const TEXT: &str = "自分のポケモン1匹のHPを「60」回復する。その後、回復したポケモンについているエネルギーを1個選び、トラッシュする。";
    let active = pokemon(PLAIN).counters(8).energies([FIRE, GRASS]);
    let you = || {
        Side::new()
            .active(active.clone())
            .bench(pokemon(EX).counters(1))
            .bench(LEAF)
    };
    let mut game = card_game(TrainerKind::Item, TEXT, you(), plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLAIN, EX]);
    must_pick(&mut game, PLAIN);
    must_pick(&mut game, GRASS);
    main_phase(&mut game);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (2, vec![1, 0])
    );
    assert_eq!(game.active(YOU).energies().len(), 1);
}

#[effect_test(
    "自分の進化している超ポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］"
)]
fn a_pokemon_can_be_devolved_once_or_twice() {
    const TEXT: &str = "自分の進化している超ポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］";
    for twice in [false, true] {
        let you = plain().hand([STAGE1, STAGE2]).bench(STAGE1).deck([FIRE; 4]);
        let mut game = card_game(TrainerKind::Item, TEXT, you, plain());
        let card = game.in_hand(YOU, CARD);
        // 直接場に出た進化ポケモンは、進化していない。
        assert!(!game.offers(Choice::Play { card }));
        for id in [STAGE1, STAGE2] {
            let (card, target) = (game.in_hand(YOU, id), game.active(YOU).card());
            game.apply(Choice::Evolve { card, target });
            game.end_turn();
            game.end_turn();
        }
        game.play(CARD);
        assert_eq!(offered(&mut game), [STAGE2]);
        must_pick(&mut game, STAGE2);
        if twice {
            game.yes();
        } else {
            game.no();
        }
        main_phase(&mut game);
        let (left, hand) = if twice {
            (PLAIN, vec![STAGE1, STAGE2])
        } else {
            (STAGE1, vec![STAGE2])
        };
        assert_eq!(game.id_of(game.active(YOU).card()), left);
        let mut returned = sorted(game.ids(YOU, Zone::Hand));
        returned.retain(|&id| id != FIRE);
        assert_eq!(returned, hand);
        let card = game.in_hand(YOU, *hand.last().unwrap());
        let target = game.active(YOU).card();
        assert!(!game.offers(Choice::Evolve { card, target }));
    }
}

#[test]
fn only_one_pokemon_is_devolved() {
    const TEXT: &str = "自分の進化している超ポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］";
    let you = plain().bench(PLAIN).hand([STAGE1, STAGE1]).deck([FIRE; 4]);
    let mut game = card_game(TrainerKind::Item, TEXT, you, plain());
    game.end_turn();
    game.end_turn();
    let bench = game.state().zones(YOU).bench()[0].card();
    for target in [game.active(YOU).card(), bench] {
        let card = game.in_hand(YOU, STAGE1);
        game.apply(Choice::Evolve { card, target });
    }
    game.play(CARD);
    must_pick(&mut game, STAGE1);
    main_phase(&mut game);
    let hand = game.ids(YOU, Zone::Hand);
    assert_eq!(hand.iter().filter(|&&id| id == STAGE1).count(), 1);
}

#[effect_test(
    "自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn a_pokemon_the_opponent_has_in_play_is_searched() {
    const TEXT: &str = "自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = plain().deck([LEAF, EX, PLAIN, FIRE]);
    let opponent = Side::new().active(EX).bench(LEAF);
    let mut game = card_game(TrainerKind::Item, TEXT, you, opponent);
    game.play(CARD);
    assert_eq!(offered(&mut game), [EX, LEAF]);
    pick(&mut game, EX);
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [EX]);
}

/// デッキに入れられる枚数が、すべて自分の場とトラッシュとロストゾーンにあれば使えない（公式 Q&A）。
#[test]
fn a_pokemon_that_cannot_be_in_the_deck_is_not_searched() {
    const TEXT: &str = "自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    let usable = |bench: usize, discard: usize, lost: usize, other: bool| {
        let you = (0..bench).fold(plain(), |side, _| side.bench(LEAF));
        let you = you.discard(vec![LEAF; discard]).deck([FIRE; 3]);
        let you = you.lost_zone(vec![LEAF; lost]);
        let opponent = Side::new().active(LEAF);
        let opponent = if other { opponent.bench(EX) } else { opponent };
        let mut game = card_game(TrainerKind::Item, TEXT, you, opponent);
        let card = game.in_hand(YOU, CARD);
        game.offers(Choice::Play { card })
    };
    assert!(usable(3, 0, 0, false));
    assert!(!usable(4, 0, 0, false));
    assert!(!usable(2, 2, 0, false));
    assert!(!usable(1, 1, 2, false));
    assert!(usable(1, 1, 1, false));
    assert!(usable(4, 0, 0, true));
}

/// かがやくポケモンは、名前が違っても合わせて 1 枚なので、場に 1 匹いれば残っていない（公式 Q&A）。
#[test]
fn another_radiant_pokemon_cannot_be_in_the_deck() {
    const TEXT: &str = "自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    let radiant = |id, name| tagged(named(id, name, 100), [CardTag::Radiant, CardTag::RuleBox]);
    for (active, usable) in [(FIRST, false), (PLAIN, true)] {
        let cards = db(vec![
            CardData::Pokemon(radiant(FIRST, "かがやくポケモン")),
            CardData::Pokemon(radiant(SECOND, "かがやくほかのポケモン")),
            CardData::Pokemon(named(PLAIN, "ふつうのポケモン", 300)),
            trainer(CARD.0, TrainerKind::Item, TEXT),
            energy(FIRE.0),
        ]);
        let you = Side::new().active(active).hand([CARD]).deck([FIRE; 3]);
        let mut game = Scenario::new(cards)
            .turn(3)
            .you(you)
            .opponent(Side::new().active(SECOND))
            .build();
        let card = game.in_hand(YOU, CARD);
        assert_eq!(game.offers(Choice::Play { card }), usable);
    }
}

#[effect_test(
    "自分の山札から、それぞれちがうタイプの基本エネルギーを好きなだけ選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn one_basic_energy_of_each_type_is_searched() {
    const TEXT: &str = "自分の山札から、それぞれちがうタイプの基本エネルギーを好きなだけ選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = plain().deck([FIRE, FIRE, GRASS, ROCKET, LEAF]);
    let mut game = card_game(TrainerKind::Item, TEXT, you, plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIRE, GRASS, ROCKET]);
    pick(&mut game, FIRE);
    assert_eq!(offered(&mut game), [GRASS, ROCKET]);
    pick(&mut game, GRASS);
    game.done();
    main_phase(&mut game);
    assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [FIRE, GRASS]);
}

#[effect_test(
    "自分のサイドを数えたあと、すべてウラにして切り、山札の下にもどす。その後、もどした枚数ぶん、山札を上からサイドとして置く。"
)]
fn prizes_are_exchanged_for_the_top_of_the_deck() {
    const TEXT: &str = "自分のサイドを数えたあと、すべてウラにして切り、山札の下にもどす。その後、もどした枚数ぶん、山札を上からサイドとして置く。";
    let you = plain().deck([GRASS, GRASS, GRASS, GRASS, GRASS, GRASS, LEAF]);
    let mut game = card_game(TrainerKind::Item, TEXT, you, plain());
    play(&mut game);
    assert_eq!(game.ids(YOU, Zone::Prizes), [GRASS; 6]);
    let mut deck = game.ids(YOU, Zone::Deck);
    deck.retain(|&id| id != FIRE);
    assert_eq!(deck, [LEAF]);
}

#[effect_test("自分の山札を2枚引く。その後、自分の手札が10枚以上あるなら、さらに2枚引く。")]
fn a_large_hand_draws_more() {
    const TEXT: &str = "自分の山札を2枚引く。その後、自分の手札が10枚以上あるなら、さらに2枚引く。";
    for (before, after) in [(7, 9), (8, 12)] {
        let you = plain().hand(vec![FIRE; before]).deck([GRASS; 6]);
        let mut game = card_game(TrainerKind::Supporter, TEXT, you, plain());
        play(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), after);
    }
}

#[effect_test(
    "このカードは、相手のサイドの残り枚数が2枚以下のときにしか使えない。自分の場のポケモンを1匹選ぶ。次の相手の番、そのポケモンは相手の「ポケモンex」からワザのダメージや効果を受けない。"
)]
fn a_chosen_pokemon_is_safe_from_ex_for_a_turn() {
    const TEXT: &str = "このカードは、相手のサイドの残り枚数が2枚以下のときにしか使えない。自分の場のポケモンを1匹選ぶ。次の相手の番、そのポケモンは相手の「ポケモンex」からワザのダメージや効果を受けない。";
    let kind = TrainerKind::Supporter;
    let game_of = |user: Pokemon, active, prizes: usize| {
        let card = trainer(CARD.0, kind, TEXT);
        let you = plain().bench(LEAF).hand([CARD]).deck([FIRE; 3]);
        let opponent = Side::new().active(active).hand([FIRE]);
        let opponent = opponent.prizes(vec![FIRE; prizes]).deck([FIRE; 3]);
        scenario(user, card, you, Side::new())
            .opponent(opponent)
            .build()
    };
    let mut early = game_of(holder(), EX, 3);
    let card = early.in_hand(YOU, CARD);
    assert!(!early.offers(Choice::Play { card }));

    let text = "自分の手札の枚数×2個ぶんのダメカンを、相手のバトルポケモンにのせる。";
    let effect = with_text(None, text);
    let effect_of_ex = tagged(effect.clone(), [CardTag::Ex, CardTag::RuleBox]);
    // 手札は、番のはじめに引いて 2 枚。
    for (user, active, damage) in [
        (holder(), EX, 0),
        (holder(), PLAIN, 10),
        (effect_of_ex, HOLDER, 0),
        (effect, HOLDER, 4),
    ] {
        let mut game = game_of(user, active, 2);
        game.play(CARD);
        must_pick(&mut game, PLAIN);
        main_phase(&mut game);
        game.end_turn();
        hit(&mut game);
        assert_eq!(counters(&game, YOU), damage);
    }
}

#[effect_test(
    "自分の手札が5枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。"
)]
fn a_hand_is_refilled_after_an_optional_discard() {
    const TEXT: &str = "自分の手札が5枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。";
    let kind = TrainerKind::Supporter;
    // 1 枚もトラッシュしないで引く。
    let mut game = card_game(
        kind,
        TEXT,
        plain().hand([FIRE; 4]).deck([GRASS; 6]),
        plain(),
    );
    game.play(CARD);
    game.done();
    main_phase(&mut game);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Hand)),
        [FIRE, FIRE, FIRE, FIRE, GRASS]
    );
    // 残りが 4 枚以下になるまでは、終えられない。
    let mut game = card_game(
        kind,
        TEXT,
        plain().hand([FIRE; 6]).deck([GRASS; 6]),
        plain(),
    );
    game.play(CARD);
    pick(&mut game, FIRE);
    assert!(!game.offers(Choice::Done));
    pick(&mut game, FIRE);
    game.done();
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 5);
    // 山札が 1 枚でもあれば使えて、無ければ使えない。
    let mut game = card_game(kind, TEXT, plain().hand([FIRE; 6]).deck([GRASS]), plain());
    let card = game.in_hand(YOU, CARD);
    assert!(game.offers(Choice::Play { card }));
    let mut game = card_game(kind, TEXT, plain().hand([FIRE; 6]), plain());
    let card = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::Play { card }));
}

// --- ポケモンのどうぐ ---

#[effect_test(
    "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。"
)]
fn the_attackers_energy_is_blown_to_the_bench() {
    const TEXT: &str = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。";
    for energies in [vec![FIRE, GRASS], vec![GRASS]] {
        let left = energies.len() - 1;
        let user = pokemon(PLAIN).energies(energies);
        let mut game = tool_game(TEXT, user, EX.into(), &[]);
        game.use_attack(0);
        assert!(!game.offers(Choice::Done));
        pick_by(&mut game, OPPONENT, GRASS);
        assert_eq!(offered(&mut game), [PLAIN, LEAF]);
        assert!(!game.offers(Choice::Done));
        pick_by(&mut game, OPPONENT, PLAIN);
        game.decision();
        assert_eq!(game.active(YOU).energies().len(), left);
        assert_eq!(game.bench(YOU, 0).energies().len(), 1);
    }
}

#[effect_test(
    "このカードをつけているポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつするとき、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。"
)]
fn a_tool_saves_a_healthy_pokemon_once() {
    const TEXT: &str = "このカードをつけているポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつするとき、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。";
    let mut game = tool_game(TEXT, PLAIN.into(), LEAF.into(), &[]);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 5);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);
}

#[effect_test(
    "このカードをつけているにげるためのエネルギーが4個のポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを3枚まで選び、自分のベンチポケモンに好きなようにつけ替える。"
)]
fn a_heavy_pokemon_passes_its_energies() {
    const TEXT: &str = "このカードをつけているにげるためのエネルギーが4個のポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを3枚まで選び、自分のベンチポケモンに好きなようにつけ替える。";
    for (retreat, asked) in [(4, true), (3, false), (5, false)] {
        let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
        let mut heavy = with_text(Some((10, None)), "");
        heavy.retreat = RetreatCost(retreat);
        let active = pokemon(HOLDER).counters(15).tools([CARD]);
        let active = active.energies([FIRE, GRASS, FIRE, FIRE]);
        let opponent = Side::new().active(active).bench(EX).bench(LEAF);
        let mut game = scenario(heavy, card, plain(), opponent).build();
        game.use_attack(0);
        if asked {
            // 1 枚もつけ替えないことはできない（公式 Q&A）。
            assert!(!game.offers(Choice::Done));
            pick_by(&mut game, OPPONENT, FIRE);
            assert!(game.offers(Choice::Done));
            pick_by(&mut game, OPPONENT, GRASS);
            game.done();
            for (energy, to) in [(FIRE, EX), (GRASS, LEAF)] {
                let ids = offered(&mut game);
                if ids.contains(&energy) {
                    pick_by(&mut game, OPPONENT, energy);
                }
                pick_by(&mut game, OPPONENT, to);
            }
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
        let bench = game.state().zones(OPPONENT).bench().iter();
        let energies: Vec<usize> = bench.map(|pokemon| pokemon.energies().len()).collect();
        assert_eq!(energies, if asked { [1, 1] } else { [0, 0] });
    }
}

/// ワザを使ったポケモンがベンチにもどっていれば、新しいバトルポケモンにはつけ替えられない。
#[test]
fn the_energy_is_not_blown_to_the_active_spot() {
    const TEXT: &str = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。";
    let user = with_text(
        Some((10, None)),
        "このポケモンをベンチポケモンと入れ替える。",
    );
    let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
    let you = Side::new().active(pokemon(HOLDER).energies([GRASS]));
    let you = you.bench(PLAIN).bench(LEAF);
    let opponent = Side::new().active(pokemon(EX).tools([CARD]));
    let mut game = scenario(user, card, you, opponent).build();
    game.use_attack(0);
    pick(&mut game, LEAF);
    pick_by(&mut game, OPPONENT, GRASS);
    assert_eq!(offered(&mut game), [PLAIN]);
}

/// ベンチできぜつしたときは、つけ替えない。
#[test]
fn a_heavy_pokemon_on_the_bench_keeps_its_energy() {
    const TOOL: &str = "このカードをつけているにげるためのエネルギーが4個のポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを3枚まで選び、自分のベンチポケモンに好きなようにつけ替える。";
    const ATTACK: &str = "自分の手札からエネルギーを3枚までトラッシュし、その枚数×60ダメージを、相手のポケモン1匹に与える。［ベンチは弱点・抵抗力を計算しない。］";
    let mut heavy = with_text(None, ATTACK);
    heavy.retreat = RetreatCost(4);
    let bench = pokemon(HOLDER).counters(15).tools([CARD]).energies([FIRE]);
    let opponent = plain().bench(bench).bench(EX);
    let you = Side::new().active(HOLDER).hand([FIRE]);
    let card = trainer(CARD.0, TrainerKind::Tool, TOOL);
    let mut game = scenario(heavy, card, you, opponent).build();
    game.use_attack(0);
    pick(&mut game, FIRE);
    if game.offers(Choice::Done) {
        game.done();
    }
    pick(&mut game, HOLDER);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
}

#[test]
fn a_heavy_pokemon_passes_its_only_energy() {
    const TEXT: &str = "このカードをつけているにげるためのエネルギーが4個のポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを3枚まで選び、自分のベンチポケモンに好きなようにつけ替える。";
    let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
    let mut heavy = with_text(Some((10, None)), "");
    heavy.retreat = RetreatCost(4);
    let active = pokemon(HOLDER).counters(15).tools([CARD]).energies([FIRE]);
    let opponent = Side::new().active(active).bench(EX).bench(LEAF);
    let mut game = scenario(heavy, card, plain(), opponent).build();
    game.use_attack(0);
    if offered(&mut game) == [FIRE] {
        pick_by(&mut game, OPPONENT, FIRE);
    }
    if offered(&mut game) == [FIRE] {
        pick_by(&mut game, OPPONENT, FIRE);
    }
    assert_eq!(offered(&mut game), [EX, LEAF]);
    assert!(!game.offers(Choice::Done));
    pick_by(&mut game, OPPONENT, EX);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(game.state().zones(OPPONENT).bench()[0].energies().len(), 1);
}

#[effect_test(
    "このカードをつけている「テラスタル」のポケモンがワザを使うとき、そのワザを使うためのエネルギーは、1個ぶん少なくなる。（少なくなるのは、どのタイプのエネルギーでもよい。）"
)]
fn a_terastal_attack_costs_one_less_of_any_type() {
    const TEXT: &str = "このカードをつけている「テラスタル」のポケモンがワザを使うとき、そのワザを使うためのエネルギーは、1個ぶん少なくなる。（少なくなるのは、どのタイプのエネルギーでもよい。）";
    for (energies, usable) in [(vec![FIRE, FIRE], true), (vec![GRASS, GRASS], false)] {
        let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
        let active = pokemon(TERA).tools([CARD]).energies(energies);
        let mut game = scenario(holder(), card, Side::new().active(active), plain()).build();
        assert_eq!(game.offered_attacks() == [0], usable);
    }
}

#[effect_test(
    "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを12個のせる。その後、このカードをトラッシュする。"
)]
fn a_bomb_hurts_the_attacker_and_is_discarded() {
    const TEXT: &str = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを12個のせる。その後、このカードをトラッシュする。";
    let mut game = tool_game(TEXT, PLAIN.into(), EX.into(), &[]);
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 12);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);
}

/// 「バトル場で」受けたときの効果は、ベンチで受けても働かない。
#[test]
fn tools_for_the_active_spot_are_silent_on_the_bench() {
    let bomb = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを12個のせる。その後、このカードをトラッシュする。";
    let fan = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。";
    let text = "自分の山札の残り枚数が3枚以下なら、相手のベンチポケモン2匹にも、それぞれ120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for tool in [bomb, fan] {
        let card = trainer(CARD.0, TrainerKind::Tool, tool);
        let active = pokemon(HOLDER).energies([FIRE]);
        let you = Side::new().active(active).bench(PLAIN);
        let opponent = plain().bench(pokemon(EX).tools([CARD]));
        let holder = with_text(Some((20, None)), text);
        let mut game = scenario(holder, card, you, opponent).build();
        game.use_attack(0);
        pick(&mut game, EX);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(on_bench(&game, OPPONENT), [12]);
        assert_eq!((counters(&game, YOU), on_bench(&game, YOU)), (0, vec![0]));
        assert_eq!(game.active(YOU).energies().len(), 1);
    }
}
