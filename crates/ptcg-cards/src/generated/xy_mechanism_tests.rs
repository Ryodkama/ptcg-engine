//! XY 期の新しい仕組みを使う効果文（#346）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace::Tails, DamageMark, DecisionKind, EnergyType,
    PlayerId, PokemonView, SpecialCondition, Stage, TrainerKind, Weakness, WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, EVOLVED, FIGHTER, FIRE, PLAIN, USER, WATER, ability_of, active, active_ability,
    assert_main, bench_counters, can_play, choose, count, energies, foe, offered, plain_card,
    scenario, scenario_with, side, user, with_ability, with_attack, with_card,
};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, basic, trainer};

/// 場面ごとに足すポケモン。
const EXTRA: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const DRAW: &str = "自分の番に1回使える。自分の山札を1枚引く。";

/// 50 ダメージのワザを持つ、名前が `name` のポケモン。
pub(super) fn named(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.attacks.push(attack(Some((50, None)), ""));
    pokemon
}

/// 山札を引く特性を持つポケモン。
fn drawer(id: CardId) -> Pokemon {
    let mut pokemon = named(id, "ひくポケモン");
    pokemon.abilities.push(ability(DRAW));
    pokemon
}

fn old_ex(mut pokemon: Pokemon) -> Pokemon {
    pokemon.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    pokemon
}

pub(super) fn evolves(mut pokemon: Pokemon, stage: Stage, from: &str) -> Pokemon {
    pokemon.stage = stage;
    pokemon.evolves_from = Some(from.to_owned());
    pokemon
}

/// `extra` のポケモンもいる場面。
pub(super) fn with_extra<const N: usize>(
    user: Pokemon,
    extra: [Pokemon; N],
    you: Side,
    foe: Side,
) -> Game {
    let extra = extra.map(CardData::Pokemon).to_vec();
    scenario_with(user, plain_card(), extra, you, foe).build()
}

/// `text` のワザか特性を持つ [`USER`]。どちらも、効果の無い 50 ダメージのワザも持つ。
pub(super) fn attacker(damage: Option<u16>, text: &str) -> Pokemon {
    let mark = if text.contains("追加") {
        Some(DamageMark::Plus)
    } else if text.contains("の数×20ダメージ") {
        Some(DamageMark::Times)
    } else {
        None
    };
    let mut user = user();
    user.attacks
        .push(attack(damage.map(|damage| (damage, mark)), text));
    user.attacks.push(attack(Some((50, None)), ""));
    user
}

pub(super) fn gifted(text: &str) -> Pokemon {
    let mut user = named(USER, "ためす");
    user.abilities.push(ability(text));
    user
}

/// 山札のある自分の側。
pub(super) fn mine() -> Side {
    side().deck([FIRE; 9])
}

pub(super) fn theirs() -> Side {
    side().deck([FIRE; 9])
}

fn uses_ability(game: &mut Game, player: PlayerId) -> bool {
    let ability = ability_of(game.active(player).card());
    game.offers(ability)
}

/// 次の判断まで進めたあとの、`player` のバトルポケモンのダメカンの数。
pub(super) fn counters(game: &mut Game, player: PlayerId) -> u16 {
    game.decision();
    game.damage_counters(player).0
}

/// 今の値を反映した、`player` のバトルポケモン。
pub(super) fn seen<T>(game: &Game, player: PlayerId, read: impl Fn(&PokemonView) -> T) -> T {
    let view = game.state().observe(YOU);
    read(view.player(player).active().unwrap())
}

pub(super) fn max_hp(pokemon: &PokemonView) -> u16 {
    pokemon.stats().unwrap().max_hp().unwrap().0
}

// --- 特性をなくす ---

/// おたがいの特性がなくなり、次の相手の番が終わるともどる。その間に場に出したポケモンの特性もなくなる。
#[effect_test(
    "次の相手の番の終わりまで、おたがいの場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。（新しく場に出したカードもふくむ。）"
)]
fn nobody_has_an_ability_until_the_opponents_turn_ends() {
    let text = "次の相手の番の終わりまで、おたがいの場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。（新しく場に出したカードもふくむ。）";
    let mut occult = trainer(CARD.0, TrainerKind::Supporter, text);
    if let CardData::Trainer(occult) = &mut occult {
        occult.name = "ためすサポート".to_owned();
    }
    let you = mine().active(EXTRA).hand([CARD, EXTRA]);
    let foe = theirs().active(EXTRA).hand([EXTRA]);
    let extra = vec![CardData::Pokemon(drawer(EXTRA))];
    let mut game = scenario_with(user(), occult, extra, you, foe).build();
    assert!(uses_ability(&mut game, YOU));
    game.play(CARD);
    assert!(!uses_ability(&mut game, YOU));
    game.end_turn();
    assert!(!uses_ability(&mut game, OPPONENT));
    let card = game.in_hand(OPPONENT, EXTRA);
    game.apply(Choice::PlayBasic { card });
    assert!(!game.offers(ability_of(card)));
    game.end_turn();
    assert!(uses_ability(&mut game, YOU));
}

/// なくなるのは、相手の特性だけ。
#[effect_test(
    "次の相手の番の終わりまで、相手の場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。（新しく場に出したカードもふくむ。）"
)]
fn an_attack_removes_only_the_opponents_abilities() {
    let text = "次の相手の番の終わりまで、相手の場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。（新しく場に出したカードもふくむ。）";
    let mut user = attacker(Some(50), text);
    user.abilities.push(ability(DRAW));
    let mut game = with_extra(
        user,
        [drawer(EXTRA)],
        mine().active(USER),
        theirs().active(EXTRA),
    );
    assert!(uses_ability(&mut game, YOU));
    game.use_attack(0);
    assert!(!uses_ability(&mut game, OPPONENT));
    game.end_turn();
    assert!(uses_ability(&mut game, YOU));
    game.end_turn();
    assert!(uses_ability(&mut game, OPPONENT));
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手の場・手札・トラッシュにある「ポケモンGX・EX」の特性（「いてつくひとみ」をのぞく）は、すべてなくなる。"
)]
fn a_glare_removes_the_abilities_of_ex_and_gx() {
    let text = "このポケモンがバトル場にいるかぎり、相手の場・手札・トラッシュにある「ポケモンGX・EX」の特性（「いてつくひとみ」をのぞく）は、すべてなくなる。";
    let usable = |you: Side, pokemon: Pokemon| {
        let mut game = with_extra(gifted(text), [pokemon], you, theirs().active(EXTRA));
        game.end_turn();
        uses_ability(&mut game, OPPONENT)
    };
    let front = || mine().active(USER);
    assert!(!usable(front(), old_ex(drawer(EXTRA))));
    assert!(usable(front(), drawer(EXTRA)));
    let back = mine().active(FIGHTER).bench(USER);
    assert!(usable(back, old_ex(drawer(EXTRA))));
}

/// 進化ポケモンの特性は残る。
#[effect_test(
    "このポケモンがいるかぎり、おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。"
)]
fn a_gas_removes_the_abilities_of_basic_pokemon() {
    let text = "このポケモンがいるかぎり、おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。";
    let evolved = evolves(gifted(text), Stage::Stage1, "ふつう");
    let usable = |pokemon: Pokemon| {
        let you = mine().active(EXTRA).bench(USER);
        let mut game = with_extra(evolved.clone(), [pokemon], you, theirs().active(EXTRA));
        let yours = uses_ability(&mut game, YOU);
        game.end_turn();
        [yours, uses_ability(&mut game, OPPONENT)]
    };
    assert_eq!(usable(drawer(EXTRA)), [false; 2]);
    let stage1 = evolves(drawer(EXTRA), Stage::Stage1, "ふつう");
    assert_eq!(usable(stage1), [true; 2]);
}

// --- 進化するとき ---

/// 進化する前にダメカンをのせる。使わずに進化してもよい。M進化したので、番は終わる。
#[effect_test(
    "この特性は、手札から「MフーディンEX」を出して、このポケモンが進化するとき、1回使える。進化する前に、相手のバトルポケモンにダメカンを2個のせ、相手のベンチポケモン1匹にもダメカンを3個のせる。"
)]
fn a_spoon_bends_before_the_evolution() {
    let text = "この特性は、手札から「MフーディンEX」を出して、このポケモンが進化するとき、1回使える。進化する前に、相手のバトルポケモンにダメカンを2個のせ、相手のベンチポケモン1匹にもダメカンを3個のせる。";
    let game = |hurt: u16| {
        let mega = evolves(named(EXTRA, "MフーディンEX"), Stage::Mega, "ためす");
        let you = mine().active(USER).hand([EXTRA]);
        let foe = theirs()
            .active(pokemon(FIGHTER).counters(hurt))
            .bench(PLAIN);
        let mut game = with_extra(gifted(text), [mega], you, foe);
        let card = game.in_hand(YOU, EXTRA);
        let target = game.active(YOU).card();
        game.apply(Choice::Evolve { card, target });
        game
    };
    let mut used = game(0);
    assert_eq!(active(&used, YOU), USER);
    used.yes();
    choose(&mut used, PLAIN);
    assert_eq!(used.waiting().0, OPPONENT);
    assert_eq!(active(&used, YOU), EXTRA);
    assert_eq!(used.damage_counters(OPPONENT).0, 2);
    assert_eq!(bench_counters(&used, OPPONENT, 0), 3);

    let mut skipped = game(0);
    skipped.no();
    assert_eq!(counters(&mut skipped, OPPONENT), 0);
    assert_eq!(active(&skipped, YOU), EXTRA);

    // きぜつするのは、進化したあと。
    let mut knocked_out = game(18);
    knocked_out.yes();
    choose(&mut knocked_out, PLAIN);
    knocked_out.decision();
    assert_eq!(active(&knocked_out, YOU), EXTRA);
    assert_eq!(count(&knocked_out, OPPONENT, Zone::Discard), 1);
}

// --- エネルギーとタイプ ---

/// 選んだエネルギーと違うタイプだけを、トラッシュから選べる。
#[effect_test(
    "自分のバトルポケモンについている基本エネルギーを1枚選び、自分のトラッシュにある別のタイプの基本エネルギー1枚とつけ替える。この特性は、自分の番に1回使える。"
)]
fn paint_replaces_an_energy_with_another_type() {
    let text = "自分のバトルポケモンについている基本エネルギーを1枚選び、自分のトラッシュにある別のタイプの基本エネルギー1枚とつけ替える。この特性は、自分の番に1回使える。";
    let game = |discard: &[CardId]| {
        let active = pokemon(FIGHTER).energies([FIRE]);
        let you = mine().active(active).bench(USER);
        with_ability(text, you.discard(discard.iter().copied()), foe()).build()
    };
    let mut game_ = game(&[FIRE, WATER]);
    let user = ability_of(game_.bench(YOU, 0).card());
    game_.apply(user);
    while game_.waiting().1 != DecisionKind::MainAction {
        let ids = offered(&mut game_);
        assert_eq!(ids.len(), 1, "{ids:?}");
        choose(&mut game_, ids[0]);
    }
    let attached = game_.active(YOU).energies().to_vec();
    let ids: Vec<CardId> = attached.iter().map(|&card| game_.id_of(card)).collect();
    assert_eq!(ids, [WATER]);
    assert_eq!(game_.ids(YOU, Zone::Discard), [FIRE, FIRE]);
    for discard in [&[][..], &[FIRE]] {
        let mut game = game(discard);
        let user = ability_of(game.bench(YOU, 0).card());
        assert!(!game.offers(user), "{discard:?}");
    }
}

/// 選んだタイプだけになり、次の自分の番が終わるともどる。
#[effect_test(
    "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、このポケモンは選ばれたタイプになる。"
)]
fn the_user_becomes_the_chosen_type() {
    let text = "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、このポケモンは選ばれたタイプになる。";
    let you = mine().active(USER);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    game.choose_option(2);
    let types = |game: &mut Game| {
        game.decision();
        seen(game, YOU, |p| p.stats().unwrap().types().to_vec())
    };
    assert_eq!(types(&mut game), [EnergyType::Water]);
    game.end_turn();
    assert_eq!(types(&mut game), [EnergyType::Water]);
    game.end_turn();
    assert_eq!(types(&mut game), [EnergyType::Fire]);
}

/// ついているエネルギーは、どのタイプのものも炎になり、もとのタイプではなくなる。
#[effect_test("このポケモンについているエネルギーは、すべて炎タイプになる。")]
fn every_attached_energy_becomes_fire() {
    let text = "このポケモンについているエネルギーは、すべて炎タイプになる。";
    let usable = |cost: EnergyType, energy: CardId| {
        let mut user = gifted(text);
        user.attacks[0].cost = vec![cost];
        let you = mine().active(pokemon(USER).energies([energy]));
        !scenario(user, plain_card(), you, foe())
            .build()
            .offered_attacks()
            .is_empty()
    };
    assert!(usable(EnergyType::Fire, WATER));
    assert!(!usable(EnergyType::Water, WATER));
}

/// 相手のワザではトラッシュされない。進化ポケモンのエネルギーは守らない。
#[effect_test(
    "このポケモンがいるかぎり、自分のたねポケモンについている基本エネルギーは、相手のワザ・特性・トレーナーズのトラッシュする効果を受けない。"
)]
fn basic_energy_on_basic_pokemon_is_not_discarded() {
    let text = "このポケモンがいるかぎり、自分のたねポケモンについている基本エネルギーは、相手のワザ・特性・トレーナーズのトラッシュする効果を受けない。";
    let discard = "相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。";
    let left = |bench: CardId, target: CardId| {
        let mut guard = basic(EXTRA.0, "まもる", 100);
        guard.abilities.push(ability(text));
        let foe = theirs()
            .active(pokemon(target).energies([FIRE]))
            .bench(bench);
        let mut game = with_extra(attacker(None, discard), [guard], mine().active(USER), foe);
        game.use_attack(0);
        while game.waiting().0 == YOU {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        energies(&game, OPPONENT)
    };
    assert_eq!(left(EXTRA, FIGHTER), 1);
    assert_eq!(left(EXTRA, EVOLVED), 0);
    assert_eq!(left(PLAIN, FIGHTER), 0);
}

/// 減るのはフェアリーエネルギーだけで、2 匹いれば 2 個ぶん減る（公式 Q&A のフラージェス「やすらぐかおり」）。
#[effect_test(
    "このポケモンがいるかぎり、自分のポケモンが使うワザに必要なエネルギーは、それぞれフェアリーエネルギー1個ぶん少なくなる。"
)]
fn attacks_need_less_fairy_energy() {
    let text = "このポケモンがいるかぎり、自分のポケモンが使うワザに必要なエネルギーは、それぞれフェアリーエネルギー1個ぶん少なくなる。";
    use EnergyType::{Colorless, Fairy, Fire};
    let usable = |cost: &[EnergyType], holders: usize, energies: &[CardId]| {
        let mut user = user();
        user.attacks.push(attack(Some((50, None)), ""));
        user.attacks[0].cost = cost.to_vec();
        let mut flower = basic(EXTRA.0, "かおり", 100);
        flower.abilities.push(ability(text));
        let active = pokemon(USER).energies(energies.iter().copied());
        let you = (0..holders).fold(mine().active(active), |side, _| side.bench(EXTRA));
        let mut game = with_extra(user, [flower], you, foe());
        let costs = seen(&game, YOU, |p| p.stats().unwrap().attack_costs().to_vec());
        (!game.offered_attacks().is_empty(), costs[0])
    };
    let cost = [Fairy, Fairy, Colorless];
    assert_eq!(usable(&cost, 1, &[FIRE; 2]), (false, 2));
    assert_eq!(usable(&cost, 2, &[]), (false, 1));
    assert_eq!(usable(&cost, 2, &[FIRE]), (true, 1));
    assert_eq!(usable(&[Fire, Colorless], 2, &[FIRE]), (false, 2));
}

// --- かかっている効果をなくす ---

const TIRED: &str = "次の自分の番、このポケモンはワザが使えない。";

fn tired(text: &str) -> Game {
    let you = mine().active(USER).hand([CARD]);
    let card = trainer(CARD.0, TrainerKind::Supporter, text);
    let mut game = scenario(attacker(Some(50), TIRED), card, you, foe()).build();
    assert!(!can_play(&mut game), "かかっている効果が無い");
    game.use_attack(0);
    game.end_turn();
    assert_main(&mut game, YOU);
    assert!(game.offered_attacks().is_empty());
    game
}

#[effect_test(
    "おたがいのプレイヤーと、おたがいのポケモンにかかっているワザの効果は、すべてなくなる。"
)]
fn a_ranger_ends_the_effects_of_attacks() {
    let text =
        "おたがいのプレイヤーと、おたがいのポケモンにかかっているワザの効果は、すべてなくなる。";
    let mut game = tired(text);
    game.play(CARD);
    assert_eq!(game.offered_attacks(), [0, 1]);
}

#[effect_test(
    "このカードの持ち主と、自分のポケモン全員にかかっているワザの効果は、すべてなくなる。"
)]
fn a_prayer_ends_the_effects_on_your_own_pokemon() {
    let text =
        "このカードの持ち主と、自分のポケモン全員にかかっているワザの効果は、すべてなくなる。";
    let mut game = tired(text);
    game.play(CARD);
    assert_eq!(game.offered_attacks(), [0, 1]);
}

// --- 上下の向きがあるスタジアム ---

/// `turned` の向きで [`CARD`] のスタジアムを出したところ。
fn put(game: &mut Game, turned: bool) {
    let card = game.in_hand(YOU, CARD);
    game.apply(if turned {
        Choice::PlayTurned { card }
    } else {
        Choice::Play { card }
    });
}

/// 上側のプレイヤーのベンチは 3 匹までになり、下側のプレイヤーのポケモンのワザは弱くなる。
#[effect_test(
    "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーがベンチに出せるポケモンの数は、3匹になる。（このカードが場に出たとき、ベンチに4匹以上いる場合は、こちら側のプレイヤーが、ベンチが3匹になるまでポケモンをトラッシュする。） このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場の、草炎水ポケモンが使うワザのダメージは、すべて「-20」される。"
)]
fn one_half_of_the_city_is_small_and_the_other_is_weak() {
    let text = "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーがベンチに出せるポケモンの数は、3匹になる。（このカードが場に出たとき、ベンチに4匹以上いる場合は、こちら側のプレイヤーが、ベンチが3匹になるまでポケモンをトラッシュする。） このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場の、草炎水ポケモンが使うワザのダメージは、すべて「-20」される。";
    let game = || {
        let four = |side: Side| (0..4).fold(side, |side, _| side.bench(PLAIN));
        let you = four(mine().active(FIGHTER)).hand([CARD]);
        with_card(TrainerKind::Stadium, text, you, four(foe())).build()
    };
    let bench = |game: &Game, player| {
        let view = game.state().observe(YOU);
        view.player(player).bench().len()
    };
    for (turned, sizes, dealt) in [(false, [3, 4], [50, 30]), (true, [4, 3], [30, 50])] {
        let mut game = game();
        put(&mut game, turned);
        let trimmed = game.decision();
        assert_eq!(trimmed.player(), if turned { OPPONENT } else { YOU });
        choose(&mut game, PLAIN);
        assert_main(&mut game, YOU);
        assert_eq!([YOU, OPPONENT].map(|player| bench(&game, player)), sizes);
        assert_eq!(
            game.state().observe(YOU).player(YOU).stadium_turned(),
            turned
        );
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT) * 10, dealt[0]);
        game.use_attack(0);
        assert_eq!(counters(&mut game, YOU) * 10, dealt[1]);
    }
}

/// 上側は鋼ポケモンを守り、下側は悪ポケモンのダメージを増やす。
#[effect_test(
    "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる鋼ポケモンが、相手のポケモンから受けるワザのダメージは「-10」される。 このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる悪ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+10」される。"
)]
fn one_side_of_the_valley_protects_and_the_other_strengthens() {
    let text = "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる鋼ポケモンが、相手のポケモンから受けるワザのダメージは「-10」される。 このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる悪ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+10」される。";
    let dealt = |yours: EnergyType, turned: bool| {
        let mut user = named(USER, "ためす");
        user.pokemon_type = yours;
        let you = mine().active(USER).hand([CARD]);
        let valley = trainer(CARD.0, TrainerKind::Stadium, text);
        let mut game = scenario(user, valley, you, foe()).build();
        put(&mut game, turned);
        game.use_attack(0);
        let given = counters(&mut game, OPPONENT);
        game.use_attack(0);
        [given, counters(&mut game, YOU)].map(|counters| counters * 10)
    };
    assert_eq!(dealt(EnergyType::Metal, false), [50, 40]);
    assert_eq!(dealt(EnergyType::Metal, true), [50, 50]);
    assert_eq!(dealt(EnergyType::Darkness, false), [50, 50]);
    assert_eq!(dealt(EnergyType::Darkness, true), [60, 50]);
}

#[effect_test(
    "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいるポケモンはどくとこんらんにならない。（受けているどくとこんらんは、すべて回復する。） このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいるポケモンはねむりとマヒにならない。（受けているねむりとマヒは、すべて回復する。）"
)]
fn each_side_of_the_tower_cures_two_conditions() {
    let text = "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいるポケモンはどくとこんらんにならない。（受けているどくとこんらんは、すべて回復する。） このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいるポケモンはねむりとマヒにならない。（受けているねむりとマヒは、すべて回復する。）";
    use SpecialCondition::{Asleep, Poisoned};
    let left = |condition, turned| {
        let ill = |id: CardId| pokemon(id).condition(condition);
        let you = mine().active(ill(PLAIN)).hand([CARD]);
        let foe = theirs().active(ill(FIGHTER));
        let mut game = with_card(TrainerKind::Stadium, text, you, foe).build();
        put(&mut game, turned);
        assert_main(&mut game, YOU);
        [YOU, OPPONENT].map(|player| !game.active(player).conditions().is_empty())
    };
    assert_eq!(left(Poisoned, false), [false, true]);
    assert_eq!(left(Poisoned, true), [true, false]);
    assert_eq!(left(Asleep, false), [true, false]);
    assert_eq!(left(Asleep, true), [false, true]);
}

// --- ポケモンチェックで働くスタジアム ---

/// ポケモンチェックの効果を、どれも先に行う。
fn finish_checkup(game: &mut Game) {
    while game.waiting().1 == DecisionKind::CheckupBefore {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
}

fn after_checkup(text: &str, special: Pokemon) -> Game {
    let you = mine().active(FIGHTER).bench(EXTRA).hand([CARD]);
    let stadium = trainer(CARD.0, TrainerKind::Stadium, text);
    let extra = vec![CardData::Pokemon(special)];
    let foe = theirs().active(EXTRA).bench(PLAIN);
    let mut game = scenario_with(user(), stadium, extra, you, foe).build();
    game.play(CARD);
    game.end_turn();
    finish_checkup(&mut game);
    assert_main(&mut game, OPPONENT);
    game
}

#[effect_test(
    "ポケモンチェックのたび、おたがいの「ポケモンGX・EX」全員に、それぞれダメカンを1個のせる。"
)]
fn a_shrine_hurts_every_ex() {
    let text =
        "ポケモンチェックのたび、おたがいの「ポケモンGX・EX」全員に、それぞれダメカンを1個のせる。";
    let mut game = after_checkup(text, old_ex(named(EXTRA, "たねEX")));
    assert_eq!(game.damage_counters(YOU).0, 0);
    assert_eq!(bench_counters(&game, YOU, 0), 1);
    assert_eq!(game.damage_counters(OPPONENT).0, 1);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 0);
    game.end_turn();
    finish_checkup(&mut game);
    assert_eq!(counters(&mut game, OPPONENT), 2);
}

#[effect_test(
    "ポケモンチェックのたび、おたがいのＭ進化ポケモン全員に、ダメカンをそれぞれ2個ずつのせる。"
)]
fn a_faded_town_hurts_every_mega_evolution() {
    let text =
        "ポケモンチェックのたび、おたがいのＭ進化ポケモン全員に、ダメカンをそれぞれ2個ずつのせる。";
    let mega = evolves(named(EXTRA, "MためすEX"), Stage::Mega, "ためす");
    let game = after_checkup(text, mega);
    assert_eq!(bench_counters(&game, YOU, 0), 2);
    assert_eq!(game.damage_counters(OPPONENT).0, 2);
    assert_eq!(game.damage_counters(YOU).0, 0);
}

// --- 名前で探す ---

#[effect_test(
    "自分の山札から「アマルス」または「チゴラス」を、合計2枚まで選び、ベンチに出す。そして山札を切る。"
)]
fn a_researcher_benches_two_named_pokemon() {
    let text = "自分の山札から「アマルス」または「チゴラス」を、合計2枚まで選び、ベンチに出す。そして山札を切る。";
    let extra = [named(EXTRA, "アマルス"), named(OTHER, "チゴラス")].map(CardData::Pokemon);
    let you = side().active(FIGHTER).hand([CARD]);
    let you = you.deck([EXTRA, FIRE, OTHER, PLAIN, EXTRA]);
    let card = trainer(CARD.0, TrainerKind::Supporter, text);
    let mut game = scenario_with(user(), card, extra.to_vec(), you, foe()).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [EXTRA, OTHER]);
    choose(&mut game, OTHER);
    choose(&mut game, EXTRA);
    assert_main(&mut game, YOU);
    let benched = [0, 1].map(|index| game.id_of(game.bench(YOU, index).card()));
    assert_eq!(benched, [OTHER, EXTRA]);
}

/// 「イベルタルEX」も数えるが、数えるのは相手の場だけ。
#[effect_test("相手の場に「イベルタル（EXをふくむ）」がいるなら、40ダメージを追加。")]
fn a_rival_or_its_ex_adds_damage() {
    let text = "相手の場に「イベルタル（EXをふくむ）」がいるなら、40ダメージを追加。";
    let dealt = |yours: CardId, theirs_: CardId| {
        let extra = [
            named(EXTRA, "イベルタル"),
            old_ex(named(OTHER, "イベルタルEX")),
        ];
        let you = mine().active(USER).bench(yours);
        let foe = theirs().active(FIGHTER).bench(theirs_);
        let mut game = with_extra(attacker(Some(80), text), extra, you, foe);
        game.use_attack(0);
        counters(&mut game, OPPONENT) * 10
    };
    assert_eq!(dealt(PLAIN, EXTRA), 120);
    assert_eq!(dealt(PLAIN, OTHER), 120);
    assert_eq!(dealt(EXTRA, PLAIN), 80);
}

/// 使ったポケモンも数える（公式 Q&A のケンタロス「いかりのむれ」）。
#[effect_test("自分の場の「ケンタロス（GXをふくむ）」にのっているダメカンの数×10ダメージ追加。")]
fn the_counters_on_the_whole_herd_add_damage() {
    let text = "自分の場の「ケンタロス（GXをふくむ）」にのっているダメカンの数×10ダメージ追加。";
    let mut user = attacker(Some(10), text);
    user.name = "ケンタロス".to_owned();
    let extra = [named(EXTRA, "ケンタロスGX")];
    let you = mine()
        .active(pokemon(USER).counters(3))
        .bench(pokemon(EXTRA).counters(4))
        .bench(pokemon(PLAIN).counters(5));
    let mut game = with_extra(user, extra, you, foe());
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 8);
}

#[effect_test("自分の場の「ヨワシ（GXをふくむ）」の数×20ダメージ。")]
fn each_small_fish_and_its_gx_hits() {
    let text = "自分の場の「ヨワシ（GXをふくむ）」の数×20ダメージ。";
    let mut user = attacker(Some(20), text);
    user.name = "ヨワシGX".to_owned();
    let you = mine().active(USER).bench(EXTRA).bench(EXTRA).bench(PLAIN);
    let mut game = with_extra(user, [named(EXTRA, "ヨワシ")], you, foe());
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 6);
}

#[effect_test(
    "自分の山札にある「アローラ ラッタ（GXをふくむ）」を1枚、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_boss_or_its_gx_comes_to_the_hand() {
    let text = "自分の山札にある「アローラ ラッタ（GXをふくむ）」を1枚、相手に見せてから、手札に加える。そして山札を切る。";
    let extra = [
        named(EXTRA, "アローラ ラッタ"),
        named(OTHER, "アローラ ラッタGX"),
    ];
    let you = side().active(USER).deck([EXTRA, FIRE, OTHER, PLAIN]);
    let mut game = with_extra(attacker(None, text), extra, you, foe());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [EXTRA, OTHER]);
    choose(&mut game, OTHER);
    game.decision();
    assert!(game.ids(YOU, Zone::Hand).contains(&OTHER));
}

#[effect_test(
    "自分の山札にある「イーブイ（GXをふくむ）」を好きなだけ、ベンチに出す。そして山札を切る。"
)]
fn any_number_of_friends_are_benched() {
    let text =
        "自分の山札にある「イーブイ（GXをふくむ）」を好きなだけ、ベンチに出す。そして山札を切る。";
    let mut user = attacker(None, text);
    user.name = "イーブイ".to_owned();
    let you = side().active(USER).deck([USER, FIRE, EXTRA, PLAIN]);
    let mut game = with_extra(user, [named(EXTRA, "イーブイGX")], you, foe());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [USER, EXTRA]);
    choose(&mut game, USER);
    choose(&mut game, EXTRA);
    game.decision();
    assert_eq!(game.id_of(game.bench(YOU, 1).card()), EXTRA);
}

/// 2 匹いれば、2 匹ぶん増える（公式 Q&A のジガルデ「セルカンパニー」）。ベンチからだけ働く。
#[effect_test(
    "このポケモンがベンチにいるかぎり、自分の「ジガルデ（GXをふくむ）」が使うワザの、相手のバトルポケモンへのダメージは「+20」される。"
)]
fn benched_cells_strengthen_the_named_pokemon() {
    let text = "このポケモンがベンチにいるかぎり、自分の「ジガルデ（GXをふくむ）」が使うワザの、相手のバトルポケモンへのダメージは「+20」される。";
    let mut cell = gifted(text);
    cell.name = "ジガルデ".to_owned();
    let dealt = |you: Side| {
        let extra = [named(EXTRA, "ジガルデGX"), named(OTHER, "ジガルデEX")];
        let mut game = with_extra(cell.clone(), extra, you, foe());
        game.use_attack(0);
        counters(&mut game, OPPONENT) * 10
    };
    assert_eq!(dealt(mine().active(EXTRA).bench(USER).bench(USER)), 90);
    assert_eq!(dealt(mine().active(USER).bench(USER)), 70);
    assert_eq!(dealt(mine().active(OTHER).bench(USER)), 50);
}

/// にげるエネルギーが 1 個の「ウリムー」2 匹と、2 個の使ったポケモンで 4 個（公式 Q&A のイノムー）。
#[effect_test(
    "自分の場にいる「ウリムー」「イノムー」「マンムー」のにげるために必要なエネルギーの合計×10ダメージを追加。"
)]
fn the_retreat_costs_of_a_herd_add_damage() {
    let text = "自分の場にいる「ウリムー」「イノムー」「マンムー」のにげるために必要なエネルギーの合計×10ダメージを追加。";
    let mut user = attacker(Some(30), text);
    user.name = "イノムー".to_owned();
    user.retreat = ptcg_engine::RetreatCost(2);
    let extra = [named(EXTRA, "ウリムー"), named(OTHER, "マンムー")];
    let you = mine().active(USER).bench(EXTRA).bench(EXTRA).bench(PLAIN);
    let mut game = with_extra(user, extra, you, foe());
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 7);
}

// --- 特性 ---

/// 水エネルギーを手札からつけるたび使える。
#[effect_test(
    "この特性は、自分の手札から水エネルギーをこのポケモンにつけるたび、1回使える。自分の山札から「ヌメラ」を1枚選び、ベンチに出す。そして山札を切る。"
)]
fn water_calls_a_friend() {
    let text = "この特性は、自分の手札から水エネルギーをこのポケモンにつけるたび、1回使える。自分の山札から「ヌメラ」を1枚選び、ベンチに出す。そして山札を切る。";
    let you = side().active(USER).hand([FIRE, WATER]).deck([USER, FIRE]);
    let mut slime = gifted(text);
    slime.name = "ヌメラ".to_owned();
    let mut game = scenario(slime, plain_card(), you, foe()).build();
    let target = game.active(YOU).card();
    let card = game.in_hand(YOU, WATER);
    game.apply(Choice::Attach {
        energy: card,
        to: target,
    });
    game.apply(active_ability(&game));
    choose(&mut game, USER);
    assert_main(&mut game, YOU);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), USER);
}

#[effect_test(
    "自分の手札からこのポケモンにエネルギーをつけるたび、このポケモンのHPを「20」回復する。"
)]
fn an_energy_from_the_hand_heals() {
    let text =
        "自分の手札からこのポケモンにエネルギーをつけるたび、このポケモンのHPを「20」回復する。";
    let you = mine().active(pokemon(USER).counters(5)).hand([FIRE]);
    let mut game = with_ability(text, you, foe()).build();
    let target = game.active(YOU).card();
    let card = game.in_hand(YOU, FIRE);
    game.apply(Choice::Attach {
        energy: card,
        to: target,
    });
    assert_eq!(counters(&mut game, YOU), 3);
}

/// 弱点も抵抗力も計算しない。
#[test]
fn an_attack_ignores_weakness() {
    let text = "このポケモンが使うワザのダメージは、弱点・抵抗力の計算をしない。";
    let mut weak = named(EXTRA, "よわい");
    weak.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    let dealt = |user: Pokemon| {
        let mut game = with_extra(
            user,
            [weak.clone()],
            mine().active(USER),
            theirs().active(EXTRA),
        );
        game.use_attack(0);
        counters(&mut game, OPPONENT)
    };
    assert_eq!(dealt(named(USER, "ためす")), 10);
    assert_eq!(dealt(gifted(text)), 5);
}

/// 条件を満たすあいだだけ、最大HPが決まった数になる。
#[test]
fn the_max_hp_becomes_a_number() {
    let text = "相手のサイドの残り枚数が3枚以下なら、このポケモンの最大HPは「200」になる。";
    for (left, hp) in [(4, 200), (3, 200)] {
        let foe = Side::new()
            .active(FIGHTER)
            .deck([FIRE; 9])
            .prizes(vec![FIRE; left]);
        let mut user = gifted(text);
        user.hp = ptcg_engine::Hp(100);
        let game = scenario(user, plain_card(), mine().active(USER), foe).build();
        let expected = if left <= 3 { hp } else { 100 };
        assert_eq!(seen(&game, YOU, max_hp), expected);
    }
    let text = "このポケモンがいるかぎり、自分の場の「ルナトーン」の最大HPは「130」になる。";
    let you = mine().active(EXTRA).bench(USER);
    let game = with_extra(gifted(text), [named(EXTRA, "ルナトーン")], you, foe());
    assert_eq!(seen(&game, YOU, max_hp), 130);
}

// --- ワザ ---

/// ねむりのポケモンも、このワザだけは使える。ねむりでなければ失敗するものもある。
#[test]
fn some_attacks_are_usable_while_asleep() {
    let game = |text: &str, asleep: bool| {
        let active = pokemon(USER);
        let active = if asleep {
            active.condition(SpecialCondition::Asleep)
        } else {
            active
        };
        scenario(
            attacker(Some(60), text),
            plain_card(),
            mine().active(active),
            foe(),
        )
        .coins([Tails; 4])
        .build()
    };
    let bonus =
        "このワザは、このポケモンがねむりでも使える。このポケモンがねむりなら、30ダメージを追加。";
    let only = "このワザは、このポケモンがねむりなら、使える。このポケモンがねむりでないなら、このワザは失敗。";
    for (text, asleep, dealt) in [
        (bonus, true, 9),
        (bonus, false, 6),
        (only, true, 6),
        (only, false, 0),
    ] {
        let mut game = game(text, asleep);
        let attacks: &[u8] = if asleep { &[0] } else { &[0, 1] };
        assert_eq!(game.offered_attacks(), attacks);
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), dealt, "{text} {asleep}");
    }
}

#[test]
fn retreat_costs_become_damage() {
    let mut heavy = named(EXTRA, "おもい");
    heavy.retreat = ptcg_engine::RetreatCost(3);
    for (text, damage, dealt) in [
        (
            "相手のベンチポケモン全員にも、それぞれのにげるために必要なエネルギーの数×10ダメージ。［ベンチは弱点・抵抗力の計算をしない。］",
            Some(50),
            [5, 1],
        ),
        (
            "相手のポケモン全員に、それぞれにげるために必要なエネルギーの数×10ダメージ。［ベンチは弱点・抵抗力の計算をしない。］",
            None,
            [3, 1],
        ),
    ] {
        let foe = theirs().active(EXTRA).bench(PLAIN);
        let mut game = with_extra(
            attacker(damage, text),
            [heavy.clone()],
            mine().active(USER),
            foe,
        );
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), dealt[0]);
        assert_eq!(bench_counters(&game, OPPONENT, 0), dealt[1]);
    }
}

/// 次の自分の番、ワザのダメージを受けたらきぜつする。
#[test]
fn a_marked_pokemon_falls_to_any_damage() {
    let text = "次の自分の番、このワザを受けたポケモンは、ワザのダメージを受けたらきぜつする。";
    let mut game = with_extra(
        attacker(None, text),
        [],
        mine().active(USER),
        foe().bench(PLAIN),
    );
    game.use_attack(0);
    game.end_turn();
    game.use_attack(1);
    game.decision();
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 1);
}

/// 「オノノクス」のワザだけが強くなり、使うたびには増えない。バトル場をはなれると終わる。
#[effect_test(
    "この「オノノクス」が使うワザのダメージは「+100」される。この効果は、このポケモンがバトル場をはなれるまで続き、重ならない。"
)]
fn a_dance_strengthens_the_dancer() {
    let text = "この「オノノクス」が使うワザのダメージは「+100」される。この効果は、このポケモンがバトル場をはなれるまで続き、重ならない。";
    let dealt = |name: &str, dances: usize| {
        let mut user = attacker(None, text);
        user.name = name.to_owned();
        let extra = [named(EXTRA, "オノノクス")];
        let mut game = with_extra(user, extra, mine().active(USER), foe());
        for _ in 0..dances {
            game.use_attack(0);
            game.end_turn();
        }
        game.use_attack(1);
        counters(&mut game, OPPONENT)
    };
    assert_eq!(dealt("オノノクス", 1), 15);
    assert_eq!(dealt("オノノクス", 2), 15);
    assert_eq!(dealt("ためす", 1), 5);
}

/// 相手のポケモンが使うワザに必要な無色エネルギーが増える。
#[test]
fn a_slow_beam_raises_the_attack_cost() {
    let text = "次の相手の番、このワザを受けたポケモンが使うワザに必要なエネルギーは、無色エネルギー1個ぶん多くなる。";
    let mut game = with_extra(attacker(Some(70), text), [], mine().active(USER), foe());
    game.use_attack(0);
    assert!(game.offered_attacks().is_empty());
    game.end_turn();
    game.end_turn();
    assert_eq!(game.offered_attacks(), [0]);
}

// --- どうぐ ---

/// 自身のワザのダメージは受けないが、ダメカンはのる（公式 Q&A のプロテクトキューブ）。
#[test]
fn a_cube_blocks_the_damage_of_its_own_attack() {
    let text = "このカードをつけているポケモンは、そのポケモン自身が使うワザのダメージを受けない。";
    let you = mine().active(pokemon(USER).tools([CARD]));
    let card = trainer(CARD.0, TrainerKind::Tool, text);
    let user = attacker(Some(50), "このポケモンにも30ダメージ。");
    let mut game = scenario(user, card, you, foe()).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 5);
    assert_eq!(game.damage_counters(YOU).0, 0);
}

/// 闘エネルギーが 1 個ぶん少なくなるのは、サイドの残り枚数が相手より多いあいだだけ。
#[test]
fn a_belt_lowers_the_cost_while_behind() {
    let text = "自分のサイドの残り枚数が、相手より多いなら、このカードをつけているポケモンが使うワザに必要なエネルギーは、闘エネルギー1個ぶん少なくなる。";
    let usable = |cost: EnergyType, theirs_left: usize| {
        let mut user = named(USER, "ためす");
        user.attacks[0].cost = vec![cost];
        let you = mine().active(pokemon(USER).tools([CARD]));
        let foe = Side::new().active(FIGHTER).deck([FIRE; 9]);
        let foe = foe.prizes(vec![FIRE; theirs_left]);
        let mut game = scenario(user, trainer(CARD.0, TrainerKind::Tool, text), you, foe).build();
        !game.offered_attacks().is_empty()
    };
    assert!(usable(EnergyType::Fighting, 5));
    assert!(!usable(EnergyType::Fighting, 6));
    assert!(!usable(EnergyType::Water, 5));
}

/// 名前の合うポケモンにだけ働く。
#[test]
fn a_wall_sets_the_max_hp_of_the_named_pokemon() {
    let text = "このカードをつけている「ブラックキュレムEX」の最大HPは「300」になる。";
    for (name, hp) in [("ブラックキュレムEX", 300), ("ためす", 200)] {
        let user = named(USER, name);
        let named = named(EXTRA, "ブラックキュレムEX");
        let you = mine().active(pokemon(USER).tools([CARD]));
        let card = trainer(CARD.0, TrainerKind::Tool, text);
        let extra = vec![CardData::Pokemon(named)];
        let game = scenario_with(user, card, extra, you, foe()).build();
        assert_eq!(seen(&game, YOU, max_hp), hp);
    }
}

/// 弱点を計算しないのは、自分へのダメージだけ（公式 Q&A のニドクイン「ダイナマイトパンチ」）。
#[effect_test("弱点の計算をせずに、このポケモンにも20ダメージ。")]
fn the_recoil_ignores_the_weakness_of_the_user() {
    let mut user = attacker(Some(70), "弱点の計算をせずに、このポケモンにも20ダメージ。");
    let weakness = Some(Weakness {
        energy_type: user.pokemon_type,
        modifier: WeaknessModifier::Times(2),
    });
    user.weakness = weakness;
    let mut target = named(EXTRA, "うけるポケモン");
    target.weakness = weakness;
    let mut game = with_extra(user, [target], mine().active(USER), theirs().active(EXTRA));
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 14);
    assert_eq!(counters(&mut game, YOU), 2);
}

/// 種類の言葉の「サポート」を選ぶ文とは別に、名前のカードだけを選ぶ。
#[effect_test(
    "自分の山札から「MレックウザEX」を1枚選び、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_named_mega_pokemon_comes_to_the_hand() {
    let text = "自分の山札から「MレックウザEX」を1枚選び、相手に見せてから、手札に加える。そして山札を切る。";
    let extra = [named(EXTRA, "MレックウザEX"), named(OTHER, "レックウザEX")];
    let you = side().active(USER).deck([EXTRA, FIRE, OTHER, PLAIN]);
    let mut game = with_extra(attacker(None, text), extra, you, foe());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [EXTRA]);
    choose(&mut game, EXTRA);
    game.decision();
    assert!(game.ids(YOU, Zone::Hand).contains(&EXTRA));
}

#[effect_test("相手のバトルポケモンが「アイアント」なら、50ダメージを追加。")]
fn a_named_opponent_takes_more_damage() {
    let text = "相手のバトルポケモンが「アイアント」なら、50ダメージを追加。";
    let dealt = |target: CardId| {
        let extra = [named(EXTRA, "アイアント"), named(OTHER, "クイタラン")];
        let foe = theirs().active(target).bench(EXTRA);
        let user = attacker(Some(20), text);
        let mut game = with_extra(user, extra, mine().active(USER), foe);
        game.use_attack(0);
        counters(&mut game, OPPONENT) * 10
    };
    assert_eq!(dealt(EXTRA), 70);
    assert_eq!(dealt(OTHER), 20);
}

// --- エネルギーのタイプを変える特性 ---

/// 選ぶ効果も、変わったあとのタイプで判定する（公式 Q&A のサザンドラ「ダークオーラ」と「ダークトランス」、
/// フレフワン「フェアリートランス」）。
#[test]
fn an_energy_is_chosen_by_its_changed_type() {
    let aura = "このポケモンについているエネルギーは、すべて悪タイプになる。";
    let shift = "自分のポケモンについている悪エネルギーを1個選び、自分の別のポケモンにつけ替える。この特性は、自分の番に何回でも使える。";
    let back = "のぞむなら、このポケモンについている水エネルギーを1個選び、手札にもどしてよい。その場合、20ダメージを追加。";
    let game = |changed: bool| {
        let mut user = attacker(Some(60), back);
        if changed {
            user.abilities.push(ability(aura));
        }
        let mut mover = named(EXTRA, "うつすポケモン");
        mover.abilities.push(ability(shift));
        let you = mine().active(pokemon(USER).energies([WATER])).bench(EXTRA);
        with_extra(user, [mover], you, theirs().active(FIGHTER))
    };
    let mover = |game: &Game| ability_of(game.bench(YOU, 0).card());
    // ワザで水エネルギーを手札にもどせるか。
    let returns = |game: &mut Game| {
        game.use_attack(0);
        while game.waiting().0 == YOU {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        game.ids(YOU, Zone::Hand).contains(&WATER)
    };
    let mut plain = game(false);
    let ability = mover(&plain);
    assert!(!plain.offers(ability));
    assert!(returns(&mut plain));

    let mut changed = game(true);
    let ability = mover(&changed);
    assert!(changed.offers(ability));
    assert!(!returns(&mut changed));

    // つけ替えると、もとの水にもどるので、もう選べない。
    let mut moved = game(true);
    moved.apply(ability);
    while moved.waiting() != (YOU, DecisionKind::MainAction) {
        let first = moved.decision().choices()[0];
        moved.apply(first);
    }
    assert_eq!(energies(&moved, YOU), 0);
    assert!(!moved.offers(ability));
}

/// 「基本●●エネルギー」と書いた文も、変わったあとのタイプで判定する（公式 Q&A のサザンドラ「ダークオーラ」と、
/// ダークライLV.X「ダークシャドー」）。
#[test]
fn a_basic_energy_is_chosen_by_its_changed_type() {
    let shift = "自分の番に何回でも使える。自分の場のポケモンについている基本悪エネルギーを1個、自分の別のポケモンにつけ替える。";
    for (aura, movable) in [("悪", true), ("炎", false)] {
        let aura = format!("このポケモンについているエネルギーは、すべて{aura}タイプになる。");
        let mut mover = named(EXTRA, "うつすポケモン");
        mover.abilities.push(ability(shift));
        let you = mine().active(pokemon(USER).energies([WATER])).bench(EXTRA);
        let mut game = with_extra(gifted(&aura), [mover], you, theirs().active(FIGHTER));
        let ability = ability_of(game.bench(YOU, 0).card());
        assert_eq!(game.offers(ability), movable);
    }
}

// --- 「かげぬい」と「かぜのまもり」 ---

const SHADOW: &str = "次の相手の番の終わりまで、相手の場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。（新しく場に出したカードもふくむ。）";
const WIND: &str = "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果はなくならない。）";

/// [`WIND`] の [`EXTRA`] が 1 匹ずつバトル場とベンチにいて、[`OTHER`] がベンチにいる相手に、[`SHADOW`] を使った
/// あとの相手の番。
fn shadowed_behind_the_wind() -> Game {
    let mut wind = named(EXTRA, "かぜのポケモン");
    wind.abilities.push(ability(WIND));
    let switch = "自分のバトルポケモンをベンチポケモンと入れ替える。";
    let switch = trainer(CARD.0, TrainerKind::Item, switch);
    let extra = vec![CardData::Pokemon(wind), CardData::Pokemon(drawer(OTHER))];
    let foe = theirs().active(EXTRA).bench(OTHER).bench(EXTRA);
    let foe = foe.hand([CARD, CARD, OTHER]);
    let user = attacker(Some(40), SHADOW);
    let mut game = scenario_with(user, switch, extra, mine().active(USER), foe).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    game
}

/// 場の [`OTHER`] が特性を使えるか。すべて同じはず。
fn others_work(game: &mut Game) -> bool {
    let view = game.state().observe(OPPONENT);
    let bench = view.player(OPPONENT).bench().len();
    let mut field = vec![game.active(OPPONENT).card()];
    field.extend((0..bench).map(|index| game.bench(OPPONENT, index).card()));
    field.retain(|&card| game.id_of(card) == OTHER);
    let works = field.into_iter().map(|card| game.offers(ability_of(card)));
    let works: Vec<bool> = works.collect();
    assert!(!works.is_empty() && works.iter().all(|&one| one == works[0]));
    works[0]
}

fn switch_to(game: &mut Game, id: CardId) {
    game.play(CARD);
    choose(game, id);
    assert_main(game, OPPONENT);
}

/// 守る特性のポケモンがベンチに下がると、「かげぬい」が働き始め、もどっても守られない（公式 Q&A のスイクンと
/// ゲッコウガ）。守られている間に出したポケモンも同じ。
#[test]
fn abilities_go_away_once_the_wind_no_longer_guards() {
    let mut game = shadowed_behind_the_wind();
    assert!(others_work(&mut game));
    let card = game.in_hand(OPPONENT, OTHER);
    game.apply(Choice::PlayBasic { card });
    assert!(others_work(&mut game));
    switch_to(&mut game, OTHER);
    assert!(!others_work(&mut game));
    switch_to(&mut game, EXTRA);
    assert!(!others_work(&mut game));
}

/// 守る特性を持つ別のポケモンと入れ替えたら、守られたまま（公式 Q&A のスイクンとゲッコウガ）。
#[test]
fn abilities_stay_when_another_wind_takes_over() {
    let mut game = shadowed_behind_the_wind();
    switch_to(&mut game, EXTRA);
    assert!(others_work(&mut game));
    let card = game.in_hand(OPPONENT, OTHER);
    game.apply(Choice::PlayBasic { card });
    assert!(others_work(&mut game));
}
