//! サン＆ムーン期のカード（#327）。

use ptcg_engine::testing::Scenario;

use super::*;

pub(super) const NOTE: &str = "［対戦中、自分はGXワザを1回しか使えない。］";

/// [`HOLDER`] が `text` のワザを使う場面。
pub(super) fn attacker(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    you: Side,
    on: Side,
) -> Game {
    scenario(with_text(damage, text), no_card(), you, on).build()
}

/// `text` のトレーナーズを、手札に持つ場面。
pub(super) fn trainer_scene(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Scenario {
    renamed_scene("ためすカード", kind, text, Vec::new(), you, opponent)
}

/// `name` という名前の、`text` のトレーナーズを手札に持つ場面。
pub(super) fn renamed_scene(
    name: &str,
    kind: TrainerKind,
    text: &str,
    more: Vec<CardData>,
    you: Side,
    opponent: Side,
) -> Scenario {
    let mut card = trainer(CARD.0, kind, text);
    if let CardData::Trainer(card) = &mut card {
        name.clone_into(&mut card.name);
    }
    place(more, holder(), card, you.hand([CARD]), opponent)
}

pub(super) fn supporter(text: &str, you: Side, opponent: Side) -> Game {
    trainer_scene(TrainerKind::Supporter, text, you, opponent).build()
}

/// `text` の特性を持つ [`HOLDER`] がいる場面。
pub(super) fn gifted(text: &str, you: Side, opponent: Side) -> Game {
    scenario(with_ability(text), no_card(), you, opponent).build()
}

pub(super) fn me() -> Side {
    Side::new().active(HOLDER)
}

pub(super) fn lost(game: &Game, player: PlayerId) -> Vec<CardId> {
    sorted(game.ids(player, Zone::LostZone))
}

pub(super) fn can_play(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

/// `name` という名前の、`energy_type` のたねポケモン。HP 300。
pub(super) fn typed(id: CardId, name: &str, energy_type: EnergyType) -> Pokemon {
    let mut pokemon = named(id, name, 300);
    pokemon.pokemon_type = energy_type;
    pokemon
}

pub(super) fn gx(id: CardId) -> CardData {
    let pokemon = named(id, "つよいポケモンGX", 300);
    CardData::Pokemon(tagged(pokemon, [CardTag::Gx, CardTag::RuleBox]))
}

pub(super) fn active_id(game: &Game, player: PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

pub(super) fn bench_ids(game: &Game, player: PlayerId) -> Vec<CardId> {
    let bench = game.state().zones(player).bench().iter();
    sorted(bench.map(|pokemon| game.id_of(pokemon.card())).collect())
}

/// 手札の [`HOLDER`] をベンチに出し、その特性を使う。
pub(super) fn enter(game: &mut Game) {
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    activate(game);
}

/// とったサイドを、使わずに手札に加える。
pub(super) fn finish_taken(game: &mut Game) {
    loop {
        match game.waiting() {
            (YOU, DecisionKind::TakePrize { .. }) => game.take_prize(0),
            (YOU, DecisionKind::TakenPrizes) => game.done(),
            _ => break,
        }
    }
}

// --- ワザ ---

#[effect_test("相手は山札を1枚引く。")]
fn the_opponent_draws() {
    const TEXT: &str = "相手は山札を1枚引く。";
    let mut game = attacker(Some((90, None)), TEXT, me(), plain());
    hit(&mut game);
    // 番の始めにも 1 枚引く。
    assert_eq!(hand(&game, OPPONENT), [FIRE; 2]);
}

#[effect_test(
    "コインを2回投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーをトラッシュする。すべてウラなら、このワザは失敗。"
)]
fn all_tails_make_the_attack_fail() {
    const TEXT: &str = "コインを2回投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーをトラッシュする。すべてウラなら、このワザは失敗。";
    let scene = |coins: [CoinFace; 2]| {
        let on = Side::new().active(pokemon(PLAIN).energies([FIRE, GRASS]));
        let holder = with_text(Some((30, None)), TEXT);
        scenario(holder, no_card(), me(), on).coins(coins).build()
    };
    let mut game = scene([Heads, Tails]);
    game.use_attack(0);
    answer(&mut game, &[GRASS]);
    assert_eq!(
        (counters(&game, OPPONENT), attached(&game, OPPONENT)),
        (3, vec![1])
    );
    assert_eq!(discard(&game, OPPONENT), [GRASS]);
    let mut game = scene([Tails, Tails]);
    hit(&mut game);
    assert_eq!(
        (counters(&game, OPPONENT), attached(&game, OPPONENT)),
        (0, vec![2])
    );
}

#[effect_test(
    "相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。相手のベンチポケモンがいないなら、このワザは失敗。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_lonely_pokemon_is_not_shuffled_into_the_deck() {
    let text = "相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。相手のベンチポケモンがいないなら、このワザは失敗。";
    let text = format!("{text}{NOTE}");
    let on = || Side::new().active(pokemon(PLAIN).energies([GRASS]));
    let mut game = attacker(None, &text, me(), on().bench(LEAF));
    game.use_attack(0);
    finish_knock_outs(&mut game);
    assert_eq!(active_id(&game, OPPONENT), LEAF);
    let seen = [Zone::Deck, Zone::Hand].map(|zone| game.ids(OPPONENT, zone).len());
    assert_eq!(seen.iter().sum::<usize>(), 8);
    assert_eq!(game.state().zones(YOU).prizes().len(), 6);
    let mut game = attacker(None, &text, me(), on());
    hit(&mut game);
    assert_eq!(active_id(&game, OPPONENT), PLAIN);
}

#[effect_test(
    "自分の山札にあるたねポケモンを3枚まで、ベンチに出す。そして山札を切る。ベンチに出した場合、のぞむなら、このポケモンをベンチポケモンと入れ替える。"
)]
fn calling_pokemon_lets_the_user_switch() {
    const TEXT: &str = "自分の山札にあるたねポケモンを3枚まで、ベンチに出す。そして山札を切る。ベンチに出した場合、のぞむなら、このポケモンをベンチポケモンと入れ替える。";
    let you = || me().deck([LEAF, SPARK, FIRE, FIRE]);
    let mut game = attacker(None, TEXT, you(), plain());
    game.use_attack(0);
    answer(&mut game, &[LEAF, SPARK]);
    game.yes();
    must_pick(&mut game, SPARK);
    game.decision();
    assert_eq!(active_id(&game, YOU), SPARK);
    assert_eq!(bench_ids(&game, YOU), [HOLDER, LEAF]);
    // 出さなければ、入れ替えられない。
    let mut game = attacker(None, TEXT, you().bench(EX), plain());
    game.use_attack(0);
    game.done();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(active_id(&game, YOU), HOLDER);
}

#[effect_test(
    "自分の山札を上から5枚トラッシュし、その中のポケモンの枚数×60ダメージ追加。その後、トラッシュされた炎ポケモンを、好きなだけベンチに出す。"
)]
fn discarded_fire_pokemon_come_to_the_bench() {
    const TEXT: &str = "自分の山札を上から5枚トラッシュし、その中のポケモンの枚数×60ダメージ追加。その後、トラッシュされた炎ポケモンを、好きなだけベンチに出す。";
    let fire = CardData::Pokemon(typed(FIRST, "ほのおポケモン", EnergyType::Fire));
    let you = me().deck([FIRST, LEAF, FIRE, SPARK, GRASS, FIRST, FIRE]);
    let holder = with_text(Some((60, PLUS)), TEXT);
    let mut game = place(vec![fire], holder, no_card(), you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRST]);
    answer(&mut game, &[FIRST]);
    assert_eq!(counters(&game, OPPONENT), 24);
    assert_eq!(bench_ids(&game, YOU), [FIRST]);
    assert_eq!(discard(&game, YOU), sorted(vec![LEAF, FIRE, SPARK, GRASS]));
}

#[effect_test(
    "自分の場の草ポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。進化後が1進化なら、続けて2進化を1枚選び進化させる。そして山札を切る。"
)]
fn a_grass_pokemon_evolves_twice() {
    const TEXT: &str = "自分の場の草ポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。進化後が1進化なら、続けて2進化を1枚選び進化させる。そして山札を切る。";
    let grass = |mut pokemon: Pokemon| {
        pokemon.pokemon_type = EnergyType::Grass;
        CardData::Pokemon(pokemon)
    };
    let cards = || {
        vec![
            grass(evolution(
                FIRST,
                "くさのいち",
                Stage::Stage1,
                "はっぱポケモン",
            )),
            grass(evolution(SECOND, "くさのに", Stage::Stage2, "くさのいち")),
        ]
    };
    let scene = |bench: CardId| {
        let you = me().bench(bench).deck([SECOND, FIRST, FIRE]);
        place(cards(), with_text(None, TEXT), no_card(), you, plain()).build()
    };
    let mut game = scene(LEAF);
    game.use_attack(0);
    answer(&mut game, &[LEAF, FIRST, SECOND]);
    assert_eq!(bench_ids(&game, YOU), [SECOND]);
    assert_eq!(game.ids(YOU, Zone::Deck), [FIRE]);
    // もとが 1 進化なら、2 進化で終わる。
    let mut game = scene(FIRST);
    game.use_attack(0);
    answer(&mut game, &[FIRST, SECOND]);
    assert_eq!(bench_ids(&game, YOU), [SECOND]);
}

#[effect_test(
    "自分の手札にあるサポートを1枚トラッシュする。その後、そのサポートの効果を、このワザの効果として使う。"
)]
fn an_attack_uses_a_supporter_in_hand() {
    const TEXT: &str = "自分の手札にあるサポートを1枚トラッシュする。その後、そのサポートの効果を、このワザの効果として使う。";
    let card = trainer(CARD.0, TrainerKind::Supporter, "自分の山札を3枚引く。");
    let you = me().hand([CARD, FIRE]).deck([GRASS; 5]);
    let mut game = scenario(with_text(None, TEXT), card, you, plain()).build();
    game.use_attack(0);
    answer(&mut game, &[CARD]);
    game.decision();
    assert_eq!(hand(&game, YOU), [FIRE, GRASS, GRASS, GRASS]);
    assert_eq!(discard(&game, YOU), [CARD]);
}

#[effect_test(
    "自分の山札にある炎エネルギーを1枚、自分のポケモンにつける。そして山札を切る。後攻プレイヤーの最初の番に使ったなら、つけられる枚数は3枚までになり、自分のポケモンに好きなようにつけられる。"
)]
fn the_second_player_attaches_more_energies() {
    const TEXT: &str = "自分の山札にある炎エネルギーを1枚、自分のポケモンにつける。そして山札を切る。後攻プレイヤーの最初の番に使ったなら、つけられる枚数は3枚までになり、自分のポケモンに好きなようにつけられる。";
    for (turn, count) in [(2, 3), (4, 1)] {
        let you = me().deck([FIRE; 5]);
        let scene = scenario(with_text(None, TEXT), no_card(), you, plain());
        let mut game = scene.turn(turn).build();
        game.use_attack(0);
        attach_everything(&mut game, YOU, HOLDER);
        assert_eq!(attached(&game, YOU), [count]);
    }
}

#[effect_test(
    "のぞむなら、自分の手札にある水エネルギーを3枚まで、自分のポケモンに好きなようにつける。その後、つけたポケモンのHPを、それぞれつけた枚数×50ダメージぶん回復する。"
)]
fn attached_energies_heal() {
    const TEXT: &str = "のぞむなら、自分の手札にある水エネルギーを3枚まで、自分のポケモンに好きなようにつける。その後、つけたポケモンのHPを、それぞれつけた枚数×50ダメージぶん回復する。";
    let active = pokemon(HOLDER).counters(12);
    let you = Side::new().active(active).bench(pokemon(EX).counters(12));
    let you = you.hand([WATER, WATER, FIRE]);
    let mut game = attacker(Some((130, None)), TEXT, you, plain());
    game.use_attack(0);
    attach_everything(&mut game, YOU, HOLDER);
    assert_eq!(attached(&game, YOU), [2, 0]);
    assert_eq!((counters(&game, YOU), on_bench(&game, YOU)), (2, vec![12]));
}

#[effect_test(
    "次の相手の番、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。"
)]
fn heads_avoid_the_next_damage() {
    const TEXT: &str = "次の相手の番、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。";
    for (coin, taken) in [(Heads, 0), (Tails, 10)] {
        let holder = with_text(Some((30, None)), TEXT);
        let scene = scenario(holder, no_card(), me().deck([FIRE; 3]), plain());
        let mut game = scene.coins([coin]).build();
        hit(&mut game);
        hit(&mut game);
        assert_eq!(counters(&game, YOU), taken);
    }
}

#[effect_test(
    "自分の場のポケモンを好きなだけ選び、選んだポケモンと、ついているすべてのカードを、手札にもどす。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn any_number_of_pokemon_return_to_the_hand() {
    let text = "自分の場のポケモンを好きなだけ選び、選んだポケモンと、ついているすべてのカードを、手札にもどす。";
    let you = me().bench(pokemon(LEAF).energies([GRASS])).bench(SPARK);
    let mut game = attacker(None, &format!("{text}{NOTE}"), you, plain());
    game.use_attack(0);
    pick(&mut game, LEAF);
    game.done();
    game.decision();
    assert_eq!(hand(&game, YOU), [GRASS, LEAF]);
    assert_eq!(bench_ids(&game, YOU), [SPARK]);
}

#[effect_test("このポケモンに2種類以上のタイプの基本エネルギーがついているなら、70ダメージ追加。")]
fn two_types_of_basic_energy_add_damage() {
    const TEXT: &str =
        "このポケモンに2種類以上のタイプの基本エネルギーがついているなら、70ダメージ追加。";
    for (energies, dealt) in [([FIRE, WATER], 14), ([FIRE, FIRE], 7), ([FIRE, SPECIAL], 7)] {
        let you = Side::new().active(pokemon(HOLDER).energies(energies));
        let mut game = attacker(Some((70, PLUS)), TEXT, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test("相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。")]
fn the_opponents_active_pokemon_returns_to_the_hand() {
    const TEXT: &str = "相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。";
    let active = pokemon(PLAIN).energies([GRASS]).tools([TOOL]).counters(3);
    let on = Side::new().active(active).bench(LEAF);
    let mut game = attacker(None, TEXT, me(), on);
    game.use_attack(0);
    finish_knock_outs(&mut game);
    assert_eq!(
        hand(&game, OPPONENT),
        sorted(vec![PLAIN, GRASS, TOOL, FIRE])
    );
    assert_eq!(active_id(&game, OPPONENT), LEAF);
    assert_eq!(game.state().zones(YOU).prizes().len(), 6);
}

#[effect_test("自分の手札をすべてトラッシュする。")]
fn the_whole_hand_is_discarded() {
    const TEXT: &str = "自分の手札をすべてトラッシュする。";
    let you = me().hand([FIRE, ITEM]);
    let mut game = attacker(Some((100, None)), TEXT, you, plain());
    hit(&mut game);
    assert!(hand(&game, YOU).is_empty());
    assert_eq!(discard(&game, YOU), [FIRE, ITEM]);
}

#[effect_test(
    "自分のトラッシュにある基本エネルギーのタイプの数×20ダメージ追加。追加できるダメージはタイプ5種類ぶんまで。"
)]
fn at_most_five_types_add_damage() {
    const TEXT: &str = "自分のトラッシュにある基本エネルギーのタイプの数×20ダメージ追加。追加できるダメージはタイプ5種類ぶんまで。";
    let six = [FIRE, GRASS, WATER, LIGHTNING, PSYCHIC, DARK];
    for (count, dealt) in [(2, 6), (5, 12), (6, 12)] {
        let you = me().discard(six.into_iter().take(count).chain([FIRE, SPECIAL]));
        let mut game = attacker(Some((20, PLUS)), TEXT, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test(
    "自分のトラッシュにあるポケモンの枚数×20ダメージ。与えられるダメージはポケモン10枚ぶんまで。"
)]
fn at_most_ten_discarded_pokemon_are_counted() {
    const TEXT: &str = "自分のトラッシュにあるポケモンの枚数×20ダメージ。与えられるダメージはポケモン10枚ぶんまで。";
    for (count, dealt) in [(3, 6), (12, 20)] {
        let you = me().discard(vec![LEAF; count].into_iter().chain([FIRE]));
        let mut game = attacker(Some((20, TIMES)), TEXT, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test(
    "自分のトラッシュのサポートの枚数×10ダメージ追加。追加できるダメージはサポート10枚ぶんまで。"
)]
fn at_most_ten_discarded_supporters_add_damage() {
    const TEXT: &str = "自分のトラッシュのサポートの枚数×10ダメージ追加。追加できるダメージはサポート10枚ぶんまで。";
    for (count, dealt) in [(3, 5), (11, 12)] {
        let you = me().discard(vec![SUPPORTER; count].into_iter().chain([ITEM]));
        let mut game = attacker(Some((20, PLUS)), TEXT, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test(
    "相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。"
)]
fn the_opponents_counters_are_spread() {
    const TEXT: &str = "相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。";
    let on = Side::new().active(pokemon(PLAIN).counters(2)).bench(EX);
    let mut game = attacker(None, TEXT, me(), on);
    game.use_attack(0);
    pick(&mut game, PLAIN);
    pick(&mut game, EX);
    game.done();
    game.decision();
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (1, vec![1])
    );
}

/// どちらのプレイヤーが使ったかを、分けて見る。
#[effect_test("自分がすでにGXワザを使っていたなら、60ダメージ追加。")]
fn having_used_a_gx_attack_adds_damage() {
    const TEXT: &str = "自分がすでにGXワザを使っていたなら、60ダメージ追加。";
    let gx = format!(
        "自分の山札にあるエネルギーを5枚まで、自分のポケモンに好きなようにつける。そして山札を切る。{NOTE}"
    );
    let mut holder = with_text(Some((30, PLUS)), TEXT);
    holder.attacks.push(attack(None, &gx));
    let deck = [FIRE; 5];
    let on = plain().deck(deck).prizes([FIRE; 6]);
    let scene = scenario(holder, no_card(), me().deck(deck), plain());
    let mut game = scene.opponent(on).build();
    game.use_attack(0);
    game.end_turn();
    assert_eq!(counters(&game, OPPONENT), 3);
    game.use_attack(1);
    answer(&mut game, &[]);
    game.end_turn();
    assert_eq!(counters(&game, OPPONENT), 3);
    game.use_attack(0);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 12);
}

// --- GX ワザの「＋」 ---

/// `energies` をつけた [`HOLDER`] が、`text` の GX ワザを使う場面。ワザを使うためのエネルギーは要らない。
fn plus_game(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    energies: &[CardId],
    you: Side,
    on: Side,
) -> Scenario {
    let user = pokemon(HOLDER).energies(energies.iter().copied());
    scenario(with_text(damage, text), no_card(), you.active(user), on)
}

/// 自分が選べるあいだ、`id` を選び続ける。
pub(super) fn keep_picking(game: &mut Game, id: CardId) {
    while let (YOU, DecisionKind::EffectChoice { .. }) = game.waiting() {
        pick(game, id);
    }
}

#[effect_test(
    "ダメカン10個を、相手のポケモンに好きなようにのせる。追加でエネルギーが3個ついているなら、のせるダメカンの数は20個になる。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_place_more_counters() {
    const TEXT: &str = "ダメカン10個を、相手のポケモンに好きなようにのせる。追加でエネルギーが3個ついているなら、のせるダメカンの数は20個になる。［対戦中、自分はGXワザを1回しか使えない。］";
    for (energies, placed) in [(&[FIRE, FIRE][..], 10), (&[FIRE, FIRE, GRASS], 20)] {
        let mut game = plus_game(None, TEXT, energies, Side::new(), plain()).build();
        game.use_attack(0);
        keep_picking(&mut game, PLAIN);
        assert_eq!(counters(&game, OPPONENT), placed);
    }
}

#[effect_test(
    "相手のバトルポケモンをどくとマヒにする。追加でエネルギーが4個ついているなら、このどくでのせるダメカンの数は15個になる。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_make_a_stronger_poison() {
    const TEXT: &str = "相手のバトルポケモンをどくとマヒにする。追加でエネルギーが4個ついているなら、このどくでのせるダメカンの数は15個になる。［対戦中、自分はGXワザを1回しか使えない。］";
    for (energies, placed) in [(&[FIRE; 3][..], 1), (&[FIRE; 4], 15)] {
        let mut game = plus_game(None, TEXT, energies, Side::new(), plain()).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), placed);
        assert!(is(&game, OPPONENT, SpecialCondition::Paralyzed));
    }
}

#[effect_test(
    "コインを1回投げオモテなら、100ダメージ追加。追加で水エネルギーが6個ついているなら、このワザで投げるコインの数は10回になり、オモテの数×100ダメージ追加。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_flip_more_coins() {
    const TEXT: &str = "コインを1回投げオモテなら、100ダメージ追加。追加で水エネルギーが6個ついているなら、このワザで投げるコインの数は10回になり、オモテの数×100ダメージ追加。［対戦中、自分はGXワザを1回しか使えない。］";
    let coins = [Heads, Heads].into_iter().chain([Tails; 8]);
    for (count, dealt, left) in [(5, 20, 9), (6, 30, 0)] {
        let energies = [&vec![WATER; count][..], &[FIRE]].concat();
        let scene = plus_game(Some((100, PLUS)), TEXT, &energies, Side::new(), plain());
        let on = plain().bench(LEAF).prizes([FIRE; 6]).deck([FIRE; 6]);
        let mut game = scene.opponent(on).coins(coins.clone()).build();
        game.use_attack(0);
        if dealt < 30 {
            game.decision();
            assert_eq!(counters(&game, OPPONENT), dealt);
        } else {
            finish_knock_outs(&mut game);
            assert_eq!(active_id(&game, OPPONENT), LEAF);
        }
        assert_eq!(game.coins_left(), left);
    }
}

#[effect_test(
    "相手のポケモン1匹と、ついているすべてのカードを、トラッシュする。追加で闘エネルギーが3個ついているなら、トラッシュするポケモンの数は2匹になる。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_discard_two_pokemon() {
    const TEXT: &str = "相手のポケモン1匹と、ついているすべてのカードを、トラッシュする。追加で闘エネルギーが3個ついているなら、トラッシュするポケモンの数は2匹になる。［対戦中、自分はGXワザを1回しか使えない。］";
    for (count, gone) in [(2, 1), (3, 2)] {
        let on = plain().bench(LEAF).bench(SPARK).bench(EX);
        let energies = vec![FIGHTING; count];
        let mut game = plus_game(None, TEXT, &energies, Side::new(), on).build();
        game.use_attack(0);
        answer(&mut game, &[LEAF, SPARK][..gone]);
        assert_eq!(discard(&game, OPPONENT).len(), gone);
        assert_eq!(bench_ids(&game, OPPONENT).len(), 3 - gone);
        assert_eq!(game.state().zones(YOU).prizes().len(), 6);
    }
}

#[effect_test(
    "このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを1枚多くとる。追加でエネルギーが7個ついているなら、多くとる枚数は3枚になる。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_take_more_prizes() {
    const TEXT: &str = "このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを1枚多くとる。追加でエネルギーが7個ついているなら、多くとる枚数は3枚になる。［対戦中、自分はGXワザを1回しか使えない。］";
    for (count, taken) in [(6, 2), (7, 4)] {
        let on = Side::new().active(LEAF).bench(PLAIN);
        let energies = vec![FIRE; count];
        let mut game = plus_game(Some((300, None)), TEXT, &energies, Side::new(), on).build();
        game.use_attack(0);
        finish_knock_outs(&mut game);
        assert_eq!(6 - game.state().zones(YOU).prizes().len(), taken);
    }
}

#[effect_test(
    "自分のトラッシュにある悪タイプの「ポケモンGX・EX」を2枚、ベンチに出す。 追加でエネルギーが1個ついているなら、新しく出したポケモンに、トラッシュにあるエネルギーを2枚ずつつける。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_load_the_called_pokemon() {
    const TEXT: &str = "自分のトラッシュにある悪タイプの「ポケモンGX・EX」を2枚、ベンチに出す。 追加でエネルギーが1個ついているなら、新しく出したポケモンに、トラッシュにあるエネルギーを2枚ずつつける。［対戦中、自分はGXワザを1回しか使えない。］";
    for (energies, each) in [(&[][..], 0), (&[FIRE], 2)] {
        let mut dark = typed(FIRST, "くらいGX", EnergyType::Darkness);
        dark = tagged(dark, [CardTag::Gx, CardTag::RuleBox]);
        let user = pokemon(HOLDER).energies(energies.iter().copied());
        let you = Side::new().active(user);
        let you = you.discard([FIRST, FIRST, LEAF, DARK, FIRE, SPECIAL, GRASS, WATER]);
        let holder = with_text(None, TEXT);
        let more = vec![CardData::Pokemon(dark)];
        let mut game = place(more, holder, no_card(), you, plain()).build();
        game.use_attack(0);
        answer(&mut game, &[FIRST, FIRST]);
        assert_eq!(bench_ids(&game, YOU), [FIRST, FIRST]);
        assert_eq!(attached(&game, YOU)[1..], [each, each]);
    }
}

#[effect_test(
    "追加で炎エネルギーが3個ついているなら、100ダメージ追加。その場合、このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn extra_energies_ignore_effects_on_the_target() {
    const TEXT: &str = "追加で炎エネルギーが3個ついているなら、100ダメージ追加。その場合、このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。［対戦中、自分はGXワザを1回しか使えない。］";
    const LESS: &str = "このポケモンが受けるワザのダメージは「-30」される。";
    for (count, dealt) in [(2, 17), (3, 30)] {
        let mut tough = named(FIRST, "かたいポケモン", 400);
        tough.abilities.push(ability(LESS));
        let user = pokemon(HOLDER).energies(vec![FIRE; count]);
        let holder = with_text(Some((200, PLUS)), TEXT);
        let you = Side::new().active(user);
        let on = Side::new().active(FIRST);
        let more = vec![CardData::Pokemon(tough)];
        let mut game = place(more, holder, no_card(), you, on).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

/// ワザの効果でつけたエネルギーは、「追加で」の数に入れない。
#[effect_test(
    "自分のトラッシュにある基本エネルギーを5枚、自分のポケモンに好きなようにつける。追加でエネルギーが1個ついているなら、相手のバトルポケモンをやけどとこんらんにする。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn energies_attached_by_the_attack_are_not_extra() {
    const TEXT: &str = "自分のトラッシュにある基本エネルギーを5枚、自分のポケモンに好きなようにつける。追加でエネルギーが1個ついているなら、相手のバトルポケモンをやけどとこんらんにする。［対戦中、自分はGXワザを1回しか使えない。］";
    for (energies, burned) in [(&[][..], false), (&[FIRE], true)] {
        let you = Side::new().discard([WATER; 5]);
        let mut game = plus_game(None, TEXT, energies, you, plain()).build();
        game.use_attack(0);
        attach_everything(&mut game, YOU, HOLDER);
        assert_eq!(attached(&game, YOU), [energies.len() + 5]);
        assert_eq!(is(&game, OPPONENT, SpecialCondition::Confused), burned);
    }
}

/// 山札にもどしたあとも、始めについていた数で決まる。
#[effect_test(
    "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。追加で炎水雷エネルギーが1個ずつついているなら、相手のポケモン3匹に、それぞれ110ダメージ。［ベンチは弱点・抵抗力を計算しない。］［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn the_extra_energies_are_counted_before_returning_to_the_deck() {
    const TEXT: &str = "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。追加で炎水雷エネルギーが1個ずつついているなら、相手のポケモン3匹に、それぞれ110ダメージ。［ベンチは弱点・抵抗力を計算しない。］［対戦中、自分はGXワザを1回しか使えない。］";
    for (energies, dealt) in [
        (&[FIRE, WATER, LIGHTNING][..], 11),
        (&[FIRE, WATER, WATER], 0),
    ] {
        let on = plain().bench(EX).bench(SPARK);
        let you = Side::new().bench(PLAIN);
        let mut game = plus_game(None, TEXT, energies, you, on).build();
        game.use_attack(0);
        answer(&mut game, &[]);
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, YOU), PLAIN);
        assert_eq!(
            (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
            (dealt, vec![dealt; 2])
        );
    }
}

// --- 特性 ---

#[effect_test(
    "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、自分のトラッシュにある悪エネルギーを1枚、このカードにつける。"
)]
fn a_discarded_pokemon_comes_back_with_an_energy() {
    const TEXT: &str = "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、自分のトラッシュにある悪エネルギーを1枚、このカードにつける。";
    let you = plain().discard([HOLDER, DARK, FIRE]);
    let mut game = gifted(TEXT, you, plain());
    activate(&mut game);
    answer(&mut game, &[DARK]);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), [HOLDER]);
    assert_eq!(attached(&game, YOU), [0, 1]);
    assert_eq!(discard(&game, YOU), [FIRE]);
}

#[effect_test(
    "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、相手のベンチポケモン2匹に、それぞれダメカンを1個のせる。"
)]
fn a_discarded_pokemon_comes_back_with_counters() {
    const TEXT: &str = "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、相手のベンチポケモン2匹に、それぞれダメカンを1個のせる。";
    let on = plain().bench(LEAF).bench(SPARK).bench(EX);
    let mut game = gifted(TEXT, plain().discard([HOLDER]), on);
    activate(&mut game);
    answer(&mut game, &[LEAF, EX]);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), [HOLDER]);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (0, vec![1, 0, 1])
    );
}

/// コインは投げない。
#[effect_test(
    "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出し、さらにサイドを1枚とる。"
)]
fn a_pokemon_among_the_prizes_enters_and_takes_another() {
    const TEXT: &str = "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出し、さらにサイドを1枚とる。";
    let scene = scenario(with_ability(TEXT), no_card(), plain(), plain());
    let you = plain().prizes([HOLDER; 6]).deck([FIRE; 3]);
    let on = Side::new()
        .active(LEAF)
        .bench(PLAIN)
        .prizes([FIRE; 6])
        .deck([FIRE; 3]);
    let mut game = scene.you(you).opponent(on).coins([Tails]).build();
    game.use_attack(0);
    game.take_prize(0);
    // 1 枚目は使い、2 枚目は手札に加える。
    activate(&mut game);
    finish_taken(&mut game);
    finish_knock_outs(&mut game);
    assert_eq!(bench_ids(&game, YOU), [HOLDER]);
    assert_eq!(hand(&game, YOU), [HOLDER]);
    assert_eq!(game.state().zones(YOU).prizes().len(), 4);
    assert_eq!(game.coins_left(), 1);
}

#[effect_test(
    "このポケモンにダメカンがのっているなら、相手の番の終わりに、コインを1回投げる。ウラなら、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。"
)]
fn tails_return_a_damaged_pokemon_to_the_deck() {
    const TEXT: &str = "このポケモンにダメカンがのっているなら、相手の番の終わりに、コインを1回投げる。ウラなら、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。";
    for (hurt, coin, stays) in [(1, Tails, false), (1, Heads, true), (0, Tails, true)] {
        let user = pokemon(HOLDER).counters(hurt).energies([GRASS]);
        let you = Side::new().active(user).bench(LEAF).deck([FIRE; 3]);
        let scene = scenario(with_ability(TEXT), no_card(), you, plain());
        let mut game = scene.coins([coin]).build();
        game.end_turn();
        assert_eq!(active_id(&game, YOU), HOLDER);
        game.end_turn();
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, YOU) == HOLDER, stays);
        assert_eq!(game.state().zones(OPPONENT).prizes().len(), 6);
    }
}

#[effect_test(
    "自分の番に何回でも使える。自分の場のポケモンについている基本悪エネルギーを1個、自分の別のポケモンにつけ替える。"
)]
fn basic_dark_energies_move_freely() {
    const TEXT: &str = "自分の番に何回でも使える。自分の場のポケモンについている基本悪エネルギーを1個、自分の別のポケモンにつけ替える。";
    let you = Side::new()
        .active(pokemon(HOLDER).energies([DARK, FIRE, DARK]))
        .bench(LEAF);
    let mut game = gifted(TEXT, you, plain());
    for left in [2, 1] {
        activate(&mut game);
        answer(&mut game, &[DARK]);
        main_phase(&mut game);
        assert_eq!(attached(&game, YOU), [left, 3 - left]);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、相手がベンチに出せるポケモンの数は、4匹になる。相手のベンチに5匹以上いる場合は、相手はベンチが4匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］"
)]
fn the_opponents_bench_shrinks_to_four() {
    const TEXT: &str = "このポケモンがいるかぎり、相手がベンチに出せるポケモンの数は、4匹になる。相手のベンチに5匹以上いる場合は、相手はベンチが4匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］";
    let on = [LEAF, SPARK, EX, BEE, MEGA]
        .into_iter()
        .fold(plain(), Side::bench);
    let you = plain()
        .hand([HOLDER])
        .bench(LEAF)
        .bench(LEAF)
        .bench(LEAF)
        .bench(LEAF);
    let mut game = gifted(TEXT, you, on);
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    pick_by(&mut game, OPPONENT, SPARK);
    main_phase(&mut game);
    assert_eq!(
        bench_ids(&game, OPPONENT),
        sorted(vec![LEAF, EX, BEE, MEGA])
    );
    assert_eq!(discard(&game, OPPONENT), [SPARK]);
    assert_eq!(bench_ids(&game, YOU).len(), 5);
}

#[effect_test(
    "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の場のポケモンについている雷エネルギーを好きなだけ、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。"
)]
fn gathering_lightning_brings_the_pokemon_to_the_active_spot() {
    const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の場のポケモンについている雷エネルギーを好きなだけ、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。";
    let you = || {
        let active = pokemon(PLAIN).energies([FIRE, LIGHTNING]);
        let side = Side::new().active(active).hand([HOLDER]);
        side.bench(pokemon(SPARK).energies([LIGHTNING]))
    };
    let mut game = gifted(TEXT, you(), plain());
    enter(&mut game);
    assert_eq!(offered(&mut game), [LIGHTNING; 2]);
    pick(&mut game, LIGHTNING);
    pick(&mut game, LIGHTNING);
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), HOLDER);
    assert_eq!(attached(&game, YOU).iter().sum::<usize>(), 3);
    assert_eq!(game.active(YOU).energies().len(), 2);
}

#[effect_test(
    "このポケモンがベンチにいるなら、自分の番に1回使える。自分のバトルポケモンについているエネルギーをすべて、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。"
)]
fn a_benched_pokemon_takes_over_with_all_energies() {
    const TEXT: &str = "このポケモンがベンチにいるなら、自分の番に1回使える。自分のバトルポケモンについているエネルギーをすべて、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。";
    let active = pokemon(PLAIN).energies([FIRE, GRASS]);
    let mut game = gifted(TEXT, Side::new().active(active).bench(HOLDER), plain());
    activate(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), HOLDER);
    assert_eq!(attached(&game, YOU), [2, 0]);
    assert_eq!(ability_offered(&mut game), None);
}

#[effect_test(
    "自分の番に1回使える。自分のベンチポケモンを3匹選ぶ。その後、選んでいない自分のベンチポケモン全員と、ついているすべてのカードを、トラッシュする。"
)]
fn only_three_benched_pokemon_stay() {
    const TEXT: &str = "自分の番に1回使える。自分のベンチポケモンを3匹選ぶ。その後、選んでいない自分のベンチポケモン全員と、ついているすべてのカードを、トラッシュする。";
    let you = me().bench(LEAF).bench(pokemon(SPARK).energies([FIRE]));
    let mut game = gifted(TEXT, you.bench(EX).bench(BEE), plain());
    activate(&mut game);
    for id in [LEAF, EX, BEE] {
        must_pick(&mut game, id);
    }
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), sorted(vec![LEAF, EX, BEE]));
    assert_eq!(discard(&game, YOU), sorted(vec![SPARK, FIRE]));
}

#[effect_test(
    "自分の番に1回使える。自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、自分のポケモンにつける。"
)]
fn a_discarded_basic_energy_is_attached() {
    const TEXT: &str = "自分の番に1回使える。自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、自分のポケモンにつける。";
    let scene = |top: CardId| gifted(TEXT, me().bench(LEAF).deck([top, ITEM]), plain());
    let mut game = scene(GRASS);
    activate(&mut game);
    answer(&mut game, &[LEAF]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 1]);
    assert!(discard(&game, YOU).is_empty());
    let mut game = scene(SPECIAL);
    activate(&mut game);
    main_phase(&mut game);
    assert_eq!(discard(&game, YOU), [SPECIAL]);
}

#[effect_test(
    "このポケモンが、バトル場で相手の「ポケモンGX・EX」からワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。"
)]
fn damage_from_a_gx_is_returned() {
    const TEXT: &str = "このポケモンが、バトル場で相手の「ポケモンGX・EX」からワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。";
    for (user, returned) in [(FIRST, 10), (PLAIN, 0)] {
        let you = Side::new().active(user);
        let scene = place(vec![gx(FIRST)], with_ability(TEXT), no_card(), you, me());
        let mut game = scene.build();
        hit(&mut game);
        assert_eq!(
            (counters(&game, YOU), counters(&game, OPPONENT)),
            (returned, 10)
        );
    }
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手のバトルポケモンについているエネルギーを、1個トラッシュする。"
)]
fn evolving_and_being_knocked_out_discard_an_energy() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手のバトルポケモンについているエネルギーを、1個トラッシュする。";
    let holder = || {
        let mut holder = with_ability(TEXT);
        holder.stage = Stage::Stage1;
        holder.evolves_from = Some("ふつうのポケモン".to_owned());
        holder
    };
    let loaded = || Side::new().active(pokemon(PLAIN).energies([FIRE, GRASS]));
    let you = plain().hand([HOLDER]);
    let mut game = scenario(holder(), no_card(), you, loaded()).build();
    let card = game.in_hand(YOU, HOLDER);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    activate(&mut game);
    answer(&mut game, &[GRASS]);
    main_phase(&mut game);
    assert_eq!(discard(&game, OPPONENT), [GRASS]);

    let weak = Side::new().active(pokemon(HOLDER).counters(15)).bench(LEAF);
    let mut game = scenario(holder(), no_card(), loaded(), weak).build();
    game.use_attack(0);
    if game.offers(Choice::Yes) {
        game.yes();
    }
    pick_by(&mut game, OPPONENT, FIRE);
    finish_knock_outs(&mut game);
    assert_eq!(discard(&game, YOU), [FIRE]);
}

#[effect_test(
    "このポケモンがいるかぎり、ポケモンチェックのたび、相手のこんらんのポケモンにダメカンを2個のせる。"
)]
fn confused_pokemon_get_counters_between_turns() {
    const TEXT: &str = "このポケモンがいるかぎり、ポケモンチェックのたび、相手のこんらんのポケモンにダメカンを2個のせる。";
    for (condition, placed) in [
        (SpecialCondition::Confused, 2),
        (SpecialCondition::Asleep, 0),
    ] {
        let on = Side::new().active(pokemon(PLAIN).condition(condition));
        let mut game = gifted(TEXT, plain().bench(HOLDER), on);
        game.end_turn();
        if let (_, DecisionKind::CheckupBefore) = game.waiting() {
            game.done();
        }
        game.decision();
        assert_eq!(counters(&game, OPPONENT), placed);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、手札からこのポケモンにエネルギーをつけるたび、このポケモンをねむりにする。"
)]
fn attaching_an_energy_puts_the_pokemon_to_sleep() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、手札からこのポケモンにエネルギーをつけるたび、このポケモンをねむりにする。";
    let mut game = gifted(TEXT, me().bench(LEAF).hand([FIRE]), plain());
    let to = game.active(YOU).card();
    attach(&mut game, YOU, FIRE, to);
    assert!(is(&game, YOU, SpecialCondition::Asleep));
    let mut game = gifted(TEXT, me().bench(LEAF).hand([FIRE]), plain());
    let to = game.bench(YOU, 0).card();
    attach(&mut game, YOU, FIRE, to);
    assert!(!is(&game, YOU, SpecialCondition::Asleep));
}

#[effect_test(
    "手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態をすべて回復する。"
)]
fn attaching_an_energy_cures_the_pokemon() {
    const TEXT: &str =
        "手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態をすべて回復する。";
    let active = pokemon(HOLDER).condition(SpecialCondition::Poisoned);
    let you = Side::new().active(active.condition(SpecialCondition::Confused));
    let mut game = gifted(TEXT, you.hand([FIRE]), plain());
    let to = game.active(YOU).card();
    attach(&mut game, YOU, FIRE, to);
    assert!(!is(&game, YOU, SpecialCondition::Poisoned));
    assert!(!is(&game, YOU, SpecialCondition::Confused));
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、手札から自分のポケモンにエネルギーをつけるたび、そのポケモンのHPを「90」回復する。"
)]
fn attaching_an_energy_heals_that_pokemon() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、手札から自分のポケモンにエネルギーをつけるたび、そのポケモンのHPを「90」回復する。";
    let you = || Side::new().bench(pokemon(EX).counters(10)).hand([FIRE]);
    let active = pokemon(HOLDER).counters(10);
    let mut game = gifted(TEXT, you().active(active), plain());
    let to = game.bench(YOU, 0).card();
    attach(&mut game, YOU, FIRE, to);
    assert_eq!((counters(&game, YOU), on_bench(&game, YOU)), (10, vec![1]));
    let mut game = gifted(TEXT, you().active(PLAIN).bench(HOLDER), plain());
    let to = game.bench(YOU, 0).card();
    attach(&mut game, YOU, FIRE, to);
    assert_eq!(on_bench(&game, YOU), [10, 0]);
}

// --- トレーナーズ ---

#[effect_test(
    "自分のトラッシュにあるポケモンを1枚、相手に見せてから、手札に加える。または、自分のトラッシュにあるポケモンを3枚、相手に見せてから、山札にもどして切る。"
)]
fn one_pokemon_to_the_hand_or_three_to_the_deck() {
    const TEXT: &str = "自分のトラッシュにあるポケモンを1枚、相手に見せてから、手札に加える。または、自分のトラッシュにあるポケモンを3枚、相手に見せてから、山札にもどして切る。";
    let scene = |discard: &[CardId]| {
        let you = plain().discard(discard.iter().copied());
        trainer_scene(TrainerKind::Item, TEXT, you, plain()).build()
    };
    let pile = [LEAF, SPARK, EX, FIRE];
    let mut game = scene(&pile);
    play(&mut game);
    game.choose_option(0);
    assert_eq!(offered(&mut game), sorted(vec![LEAF, SPARK, EX]));
    must_pick(&mut game, SPARK);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [SPARK]);
    let mut game = scene(&pile);
    play(&mut game);
    game.choose_option(1);
    answer(&mut game, &[LEAF]);
    main_phase(&mut game);
    assert_eq!(deck_size(&game, YOU), 3);
    assert_eq!(discard(&game, YOU), sorted(vec![FIRE, CARD]));
    assert!(!can_play(&mut scene(&[FIRE])));
}

#[effect_test(
    "このカードは、2つの効果から1つを選んで使う。 ◆自分の手札をすべて山札にもどして切る。その後、山札を5枚引く。 ◆自分のバトルポケモンをベンチポケモンと入れ替える。"
)]
fn a_new_hand_or_a_switch() {
    const TEXT: &str = "このカードは、2つの効果から1つを選んで使う。 ◆自分の手札をすべて山札にもどして切る。その後、山札を5枚引く。 ◆自分のバトルポケモンをベンチポケモンと入れ替える。";
    let scene = || {
        supporter(
            TEXT,
            plain().bench(LEAF).hand([ITEM]).deck([FIRE; 7]),
            plain(),
        )
    };
    let mut game = scene();
    play(&mut game);
    game.choose_option(0);
    main_phase(&mut game);
    assert_eq!((hand(&game, YOU).len(), deck_size(&game, YOU)), (5, 3));
    let mut game = scene();
    play(&mut game);
    game.choose_option(1);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), LEAF);
    assert_eq!(hand(&game, YOU), [ITEM]);
}

#[effect_test(
    "このカードは、2つの効果から1つを選んで使う。 ◆自分の山札を1枚引く。 ◆自分のトラッシュにある「ジャッジマン」を1枚、相手に見せてから、手札に加える。"
)]
fn a_card_or_a_judge_from_the_discard() {
    const TEXT: &str = "このカードは、2つの効果から1つを選んで使う。 ◆自分の山札を1枚引く。 ◆自分のトラッシュにある「ジャッジマン」を1枚、相手に見せてから、手札に加える。";
    let scene = || {
        let mut judge = trainer(FIRST.0, TrainerKind::Supporter, NOT_TESTED);
        if let CardData::Trainer(judge) = &mut judge {
            "ジャッジマン".clone_into(&mut judge.name);
        }
        let you = plain().deck([FIRE, FIRE]).discard([FIRST, ITEM]);
        renamed_scene(
            "ホイッスル",
            TrainerKind::Item,
            TEXT,
            vec![judge],
            you,
            plain(),
        )
        .build()
    };
    let mut game = scene();
    play(&mut game);
    game.choose_option(0);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [FIRE]);
    let mut game = scene();
    play(&mut game);
    game.choose_option(1);
    assert_eq!(offered(&mut game), [FIRST]);
    must_pick(&mut game, FIRST);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [FIRST]);
}

#[effect_test(
    "自分の山札を上から1枚見て、もとにもどす。その後、2つの効果から1つを選んで使う。 ◆ 自分の手札をすべてトラッシュし、山札を5枚引く。 ◆ 自分の手札をすべてトラッシュし、山札を下から5枚引く。"
)]
fn five_cards_from_the_top_or_the_bottom() {
    const TEXT: &str = "自分の山札を上から1枚見て、もとにもどす。その後、2つの効果から1つを選んで使う。 ◆ 自分の手札をすべてトラッシュし、山札を5枚引く。 ◆ 自分の手札をすべてトラッシュし、山札を下から5枚引く。";
    for (option, drawn) in [(0, FIRE), (1, GRASS)] {
        let deck = [FIRE; 5].into_iter().chain([GRASS; 5]);
        let mut game = supporter(TEXT, plain().hand([ITEM]).deck(deck), plain());
        play(&mut game);
        game.choose_option(option);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU), [drawn; 5]);
        assert_eq!(discard(&game, YOU), sorted(vec![ITEM, CARD]));
    }
}

#[effect_test(
    "ウラになっている自分のサイドのオモテをすべて見て、その中にあるカードを1枚、この「グラジオ」と入れ替えて、手札に加える。その後、この「グラジオ」と残りのサイドをすべてウラにして切り、サイドとして置く。"
)]
fn a_supporter_is_exchanged_for_a_prize() {
    const TEXT: &str = "ウラになっている自分のサイドのオモテをすべて見て、その中にあるカードを1枚、この「グラジオ」と入れ替えて、手札に加える。その後、この「グラジオ」と残りのサイドをすべてウラにして切り、サイドとして置く。";
    let kind = TrainerKind::Supporter;
    let scene = renamed_scene("グラジオ", kind, TEXT, Vec::new(), plain(), plain());
    let you = plain().hand([CARD]).prizes([FIRE, FIRE, ITEM]);
    let mut game = scene.you(you).build();
    play(&mut game);
    assert_eq!(offered(&mut game), [FIRE, ITEM]);
    must_pick(&mut game, ITEM);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [ITEM]);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Prizes)),
        sorted(vec![CARD, FIRE, FIRE])
    );
    assert!(discard(&game, YOU).is_empty());
}

#[effect_test(
    "ウラになっている自分のサイドのオモテをすべて見る。その中にある「ウルトラビースト」を1枚、相手に見せてから、この「ウルトラボール」と入れ替えて、手札に加えてよい。見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。"
)]
fn an_ultra_beast_among_the_prizes_may_be_taken() {
    const TEXT: &str = "ウラになっている自分のサイドのオモテをすべて見る。その中にある「ウルトラビースト」を1枚、相手に見せてから、この「ウルトラボール」と入れ替えて、手札に加えてよい。見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。";
    let scene = |found: CardId| {
        let beast = tagged(named(FIRST, "ふしぎなビースト", 300), [CardTag::UltraBeast]);
        let more = vec![CardData::Pokemon(beast)];
        let kind = TrainerKind::Item;
        let scene = renamed_scene("ウルトラボール", kind, TEXT, more, plain(), plain());
        let you = plain().hand([CARD]).prizes([FIRE, found, LEAF]);
        scene.you(you).build()
    };
    let mut game = scene(FIRST);
    play(&mut game);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [FIRST]);
    assert!(game.ids(YOU, Zone::Prizes).contains(&CARD));
    // 入れ替えなければ、使ったカードはトラッシュする。
    let mut game = scene(ITEM);
    play(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(discard(&game, YOU), [CARD]);
    assert_eq!(game.ids(YOU, Zone::Prizes).len(), 3);
}

#[effect_test(
    "おたがいのプレイヤーは、それぞれ自分の手札を数えたあと、すべて山札にもどして切る。その後、おたがいのプレイヤーは、それぞれもどした枚数ぶん山札を引く。"
)]
fn both_players_redraw_as_many_cards() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ自分の手札を数えたあと、すべて山札にもどして切る。その後、おたがいのプレイヤーは、それぞれもどした枚数ぶん山札を引く。";
    let you = plain().hand([FIRE, ITEM]).deck([GRASS; 5]);
    let mut game = supporter(TEXT, you, plain().hand([GRASS; 4]));
    play(&mut game);
    main_phase(&mut game);
    assert_eq!(
        (hand(&game, YOU).len(), hand(&game, OPPONENT).len()),
        (2, 4)
    );
    assert_eq!((deck_size(&game, YOU), deck_size(&game, OPPONENT)), (5, 6));
}

#[effect_test("このカードを使った番の終わりに、自分の手札が8枚になるように、山札を引く。")]
fn the_hand_is_filled_at_the_end_of_the_turn() {
    const TEXT: &str = "このカードを使った番の終わりに、自分の手札が8枚になるように、山札を引く。";
    let mut game = supporter(TEXT, plain().hand([ITEM]).deck([FIRE; 20]), plain());
    play(&mut game);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [ITEM]);
    game.end_turn();
    game.decision();
    assert_eq!(hand(&game, YOU).len(), 8);
}

#[effect_test(
    "自分の山札を4枚引く。このカードを使った番の終わりに、自分の手札が3枚以上あるなら、その手札が2枚になるように、山札にもどして切る。"
)]
fn the_hand_is_cut_at_the_end_of_the_turn() {
    const TEXT: &str = "自分の山札を4枚引く。このカードを使った番の終わりに、自分の手札が3枚以上あるなら、その手札が2枚になるように、山札にもどして切る。";
    let mut game = supporter(TEXT, plain().deck([FIRE; 6]), plain());
    play(&mut game);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU).len(), 4);
    game.end_turn();
    answer(&mut game, &[]);
    assert_eq!((hand(&game, YOU).len(), deck_size(&game, YOU)), (2, 4));
}

#[effect_test(
    "自分の手札を1枚、山札にもどして切る。その後、自分の山札を3枚引く。（自分の手札をもどせないなら、このカードは使えない。）"
)]
fn a_card_goes_back_before_drawing() {
    const TEXT: &str = "自分の手札を1枚、山札にもどして切る。その後、自分の山札を3枚引く。（自分の手札をもどせないなら、このカードは使えない。）";
    assert!(!can_play(&mut supporter(
        TEXT,
        plain().deck([FIRE; 6]),
        plain()
    )));
    let you = plain().hand([ITEM, GRASS]).deck([FIRE; 6]);
    let mut game = supporter(TEXT, you, plain());
    play(&mut game);
    must_pick(&mut game, ITEM);
    main_phase(&mut game);
    assert_eq!((hand(&game, YOU).len(), deck_size(&game, YOU)), (4, 4));
}

#[effect_test(
    "自分の手札を2枚、ロストゾーンに置く。その後、自分の山札を1枚引く。（自分の手札を2枚、ロストゾーンに置けないなら、このカードは使えない。）"
)]
fn two_cards_are_lost_before_drawing() {
    const TEXT: &str = "自分の手札を2枚、ロストゾーンに置く。その後、自分の山札を1枚引く。（自分の手札を2枚、ロストゾーンに置けないなら、このカードは使えない。）";
    let few = plain().hand([ITEM]).deck([FIRE; 3]);
    assert!(!can_play(&mut supporter(TEXT, few, plain())));
    let you = plain().hand([ITEM, GRASS, TOOL]).deck([FIRE; 3]);
    let mut game = supporter(TEXT, you, plain());
    play(&mut game);
    must_pick(&mut game, ITEM);
    must_pick(&mut game, TOOL);
    main_phase(&mut game);
    assert_eq!(lost(&game, YOU), [TOOL, ITEM]);
    assert_eq!(hand(&game, YOU), sorted(vec![FIRE, GRASS]));
}

#[effect_test(
    "自分の山札を1枚引く。自分のトラッシュに「アカネ」（このカードをのぞく）があるなら、その枚数×2枚ぶん、さらに山札を引く。"
)]
fn copies_in_the_discard_draw_more() {
    const TEXT: &str = "自分の山札を1枚引く。自分のトラッシュに「アカネ」（このカードをのぞく）があるなら、その枚数×2枚ぶん、さらに山札を引く。";
    for (copies, drawn) in [(0, 1), (2, 5)] {
        let you = plain().deck([FIRE; 9]).discard(vec![CARD; copies]);
        let kind = TrainerKind::Supporter;
        let mut game = renamed_scene("アカネ", kind, TEXT, Vec::new(), you, plain()).build();
        play(&mut game);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU).len(), drawn);
    }
}

#[effect_test(
    "自分の山札にある鋼ポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。後攻プレイヤーの最初の番に使ったなら、手札に加えられる鋼ポケモンの枚数は5枚までになる。"
)]
fn the_second_player_searches_more_metal_pokemon() {
    const TEXT: &str = "自分の山札にある鋼ポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。後攻プレイヤーの最初の番に使ったなら、手札に加えられる鋼ポケモンの枚数は5枚までになる。";
    for (turn, taken) in [(2, 5), (4, 1)] {
        let metal = CardData::Pokemon(typed(FIRST, "はがねポケモン", EnergyType::Metal));
        let you = plain().deck([FIRST, FIRST, FIRST, LEAF, FIRST, FIRST, FIRST]);
        let kind = TrainerKind::Supporter;
        let scene = renamed_scene("ためすカード", kind, TEXT, vec![metal], you, plain());
        let mut game = scene.turn(turn).build();
        play(&mut game);
        answer(&mut game, &vec![FIRST; taken]);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU), vec![FIRST; taken]);
    }
}

#[effect_test(
    "自分または相手の山札を上から5枚見て、その中から好きなカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。"
)]
fn a_seen_card_goes_on_top_of_either_deck() {
    const TEXT: &str = "自分または相手の山札を上から5枚見て、その中から好きなカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。";
    let deck = || [FIRE, GRASS, WATER, ITEM, TOOL, PSYCHIC];
    let opponent = plain().deck(deck()).prizes([FIRE; 6]);
    for (option, player) in [(0, YOU), (1, OPPONENT)] {
        let scene = trainer_scene(TrainerKind::Item, TEXT, plain().deck(deck()), plain());
        let mut game = scene.opponent(opponent.clone()).build();
        play(&mut game);
        game.choose_option(option);
        assert_eq!(offered(&mut game).len(), 5);
        must_pick(&mut game, TOOL);
        main_phase(&mut game);
        assert_eq!(game.ids(player, Zone::Deck)[0], TOOL);
        assert_eq!(deck_size(&game, player), 6);
    }
}

#[effect_test(
    "相手の山札を上から3枚見て、その中から好きなカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。"
)]
fn a_seen_card_goes_on_top_of_the_opponents_deck() {
    const TEXT: &str = "相手の山札を上から3枚見て、その中から好きなカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。";
    let opponent = plain().deck([FIRE, GRASS, WATER, ITEM]).prizes([FIRE; 6]);
    let scene = trainer_scene(TrainerKind::Item, TEXT, plain(), plain());
    let mut game = scene.opponent(opponent).build();
    play(&mut game);
    assert_eq!(offered(&mut game), sorted(vec![FIRE, GRASS, WATER]));
    must_pick(&mut game, WATER);
    main_phase(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Deck)[0], WATER);
}

#[effect_test(
    "おたがいのプレイヤーは、それぞれ自分の手札を、2枚トラッシュする。（トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）"
)]
fn both_players_discard_two_cards() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ自分の手札を、2枚トラッシュする。（トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）";
    let you = plain().hand([ITEM, FIRE, TOOL]);
    let mut game = supporter(TEXT, you, plain().hand([GRASS; 3]));
    play(&mut game);
    pick_by(&mut game, OPPONENT, GRASS);
    pick_by(&mut game, OPPONENT, GRASS);
    must_pick(&mut game, ITEM);
    must_pick(&mut game, TOOL);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [FIRE]);
    assert_eq!(hand(&game, OPPONENT), [GRASS]);
}

#[effect_test(
    "自分のポケモン1匹のHPを、すべて回復する。その後、そのポケモンについているエネルギーを、すべてトラッシュする。"
)]
fn a_healed_pokemon_loses_its_energies() {
    const TEXT: &str = "自分のポケモン1匹のHPを、すべて回復する。その後、そのポケモンについているエネルギーを、すべてトラッシュする。";
    let active = pokemon(PLAIN).counters(5).energies([FIRE, GRASS]);
    let you = Side::new()
        .active(active)
        .bench(pokemon(LEAF).energies([FIRE]));
    let mut game = supporter(TEXT, you, plain());
    play(&mut game);
    assert_eq!(offered(&mut game), [PLAIN]);
    must_pick(&mut game, PLAIN);
    main_phase(&mut game);
    assert_eq!(
        (counters(&game, YOU), attached(&game, YOU)),
        (0, vec![0, 1])
    );
}

#[effect_test(
    "自分のポケモンを1匹選ぶ。コインを2回投げ、オモテの数×30ダメージぶん、そのポケモンのHPを回復する。"
)]
fn each_heads_heals_thirty() {
    const TEXT: &str = "自分のポケモンを1匹選ぶ。コインを2回投げ、オモテの数×30ダメージぶん、そのポケモンのHPを回復する。";
    let you = Side::new().active(pokemon(PLAIN).counters(8));
    let scene = trainer_scene(TrainerKind::Item, TEXT, you, plain());
    let mut game = scene.coins([Heads, Heads]).build();
    play(&mut game);
    must_pick(&mut game, PLAIN);
    main_phase(&mut game);
    assert_eq!(counters(&game, YOU), 2);
}

#[effect_test(
    "ダメカンがのっていない自分のベンチポケモンを2匹まで選び、選んだポケモンと、ついているすべてのカードを、トラッシュする。"
)]
fn healthy_benched_pokemon_are_discarded() {
    const TEXT: &str = "ダメカンがのっていない自分のベンチポケモンを2匹まで選び、選んだポケモンと、ついているすべてのカードを、トラッシュする。";
    let you = plain().bench(pokemon(LEAF).energies([FIRE]));
    let you = you.bench(pokemon(SPARK).counters(1));
    let mut game = trainer_scene(TrainerKind::Item, TEXT, you, plain()).build();
    play(&mut game);
    assert_eq!(offered(&mut game), [LEAF]);
    answer(&mut game, &[LEAF]);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), [SPARK]);
    assert_eq!(discard(&game, YOU), sorted(vec![LEAF, FIRE, CARD]));
}

#[effect_test(
    "自分のトラッシュにある悪タイプのたねポケモン1枚を、自分の場のポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。"
)]
fn a_dark_pokemon_replaces_one_in_play() {
    const TEXT: &str = "自分のトラッシュにある悪タイプのたねポケモン1枚を、自分の場のポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。";
    let dark = CardData::Pokemon(typed(FIRST, "あくのポケモン", EnergyType::Darkness));
    let active = pokemon(PLAIN).counters(5).energies([FIRE]);
    let you = Side::new().active(active).discard([FIRST, LEAF]);
    let kind = TrainerKind::Item;
    let mut game = renamed_scene("ためすカード", kind, TEXT, vec![dark], you, plain()).build();
    play(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), FIRST);
    assert_eq!((counters(&game, YOU), attached(&game, YOU)), (5, vec![1]));
    assert_eq!(discard(&game, YOU), sorted(vec![PLAIN, LEAF, CARD]));
}

#[effect_test(
    "このカードは、自分のバトル場に水または鋼ポケモンがいなければ使えない。 相手は相手自身のベンチポケモンが2匹になるまで、ポケモンとついているすべてのカードを、山札にもどして切る。"
)]
fn the_opponent_shuffles_benched_pokemon_until_two_remain() {
    const TEXT: &str = "このカードは、自分のバトル場に水または鋼ポケモンがいなければ使えない。 相手は相手自身のベンチポケモンが2匹になるまで、ポケモンとついているすべてのカードを、山札にもどして切る。";
    let on = plain().bench(pokemon(LEAF).energies([GRASS])).bench(SPARK);
    let on = on.bench(EX).bench(BEE);
    let scene = |active: CardId| {
        let water = CardData::Pokemon(typed(FIRST, "みずのポケモン", EnergyType::Water));
        let you = Side::new().active(active);
        let kind = TrainerKind::Supporter;
        renamed_scene("ためすカード", kind, TEXT, vec![water], you, on.clone()).build()
    };
    assert!(!can_play(&mut scene(PLAIN)));
    let mut game = scene(FIRST);
    play(&mut game);
    pick_by(&mut game, OPPONENT, LEAF);
    pick_by(&mut game, OPPONENT, BEE);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, OPPONENT), sorted(vec![SPARK, EX]));
    assert_eq!(deck_size(&game, OPPONENT), 9);
}

#[effect_test(
    "おたがいの山札を上から3枚ずつトラッシュする。 追加で、このカードを使うときに、自分の手札を3枚トラッシュしてよい。その場合、おたがいのプレイヤーは、それぞれ自分のベンチポケモンが3匹になるまでポケモンをトラッシュする。（トラッシュは相手から行う。）"
)]
fn three_more_cards_shrink_both_benches() {
    const TEXT: &str = "おたがいの山札を上から3枚ずつトラッシュする。 追加で、このカードを使うときに、自分の手札を3枚トラッシュしてよい。その場合、おたがいのプレイヤーは、それぞれ自分のベンチポケモンが3匹になるまでポケモンをトラッシュする。（トラッシュは相手から行う。）";
    for (paid, left) in [(true, 3), (false, 4)] {
        let full = || plain().bench(LEAF).bench(SPARK).bench(EX).bench(BEE);
        let you = full().hand([ITEM; 3]).deck([FIRE; 4]);
        let mut game = supporter(TEXT, you, full());
        play(&mut game);
        if paid {
            game.yes();
            answer(&mut game, &[]);
        } else {
            game.no();
        }
        main_phase(&mut game);
        assert_eq!(bench_ids(&game, YOU).len(), left);
        assert_eq!(bench_ids(&game, OPPONENT).len(), left);
        assert_eq!((deck_size(&game, YOU), deck_size(&game, OPPONENT)), (1, 3));
        assert_eq!(hand(&game, YOU).is_empty(), paid);
    }
}

#[effect_test(
    "相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から1枚、ロストゾーンに置く。"
)]
fn a_tool_a_special_energy_or_a_stadium_is_lost() {
    const TEXT: &str = "相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から1枚、ロストゾーンに置く。";
    let active = || pokemon(PLAIN).energies([FIRE, SPECIAL]).tools([TOOL]);
    let on = || Side::new().active(active()).stadium(OTHER_FIELD);
    for (options, gone) in [(&[0, 0][..], TOOL), (&[0, 1], SPECIAL), (&[1], OTHER_FIELD)] {
        let mut game = trainer_scene(TrainerKind::Item, TEXT, plain(), on()).build();
        play(&mut game);
        for &option in options {
            game.choose_option(option);
        }
        answer(&mut game, &[gone]);
        main_phase(&mut game);
        assert_eq!(lost(&game, OPPONENT), [gone]);
    }
    // 1 種類しかなければ、どれにするかは聞かれない。
    let on = Side::new().active(pokemon(PLAIN).energies([FIRE, SPECIAL]));
    let mut game = trainer_scene(TrainerKind::Item, TEXT, plain(), on).build();
    play(&mut game);
    answer(&mut game, &[SPECIAL]);
    main_phase(&mut game);
    assert_eq!(lost(&game, OPPONENT), [SPECIAL]);
    let mut game = trainer_scene(TrainerKind::Item, TEXT, plain(), plain()).build();
    assert!(!can_play(&mut game));
}

#[effect_test(
    "自分の山札を上から6枚トラッシュし、その中にある基本エネルギーをすべて、自分のベンチのドラゴンポケモン1匹につける。"
)]
fn discarded_energies_go_to_a_dragon() {
    const TEXT: &str = "自分の山札を上から6枚トラッシュし、その中にある基本エネルギーをすべて、自分のベンチのドラゴンポケモン1匹につける。";
    let dragon = CardData::Pokemon(typed(FIRST, "りゅうのポケモン", EnergyType::Dragon));
    let you = plain().bench(LEAF).bench(FIRST);
    let you = you.deck([FIRE, ITEM, GRASS, SPECIAL, LEAF, WATER, FIRE]);
    let kind = TrainerKind::Supporter;
    let mut game = renamed_scene("ためすカード", kind, TEXT, vec![dragon], you, plain()).build();
    play(&mut game);
    answer(&mut game, &[FIRST]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 0, 3]);
    assert_eq!(discard(&game, YOU), sorted(vec![ITEM, SPECIAL, LEAF, CARD]));
}

#[effect_test(
    "このカードは、自分の手札にある「ラジュルネ」「ルスワール」「ラニュイ」を1枚ずつトラッシュしなければ使えない。 自分の山札を上から12枚見て、その中にあるエネルギーを好きなだけ、自分のポケモンに好きなようにつける。残りのカードは、山札にもどして切る。"
)]
fn three_named_cards_pay_for_many_energies() {
    const TEXT: &str = "このカードは、自分の手札にある「ラジュルネ」「ルスワール」「ラニュイ」を1枚ずつトラッシュしなければ使えない。 自分の山札を上から12枚見て、その中にあるエネルギーを好きなだけ、自分のポケモンに好きなようにつける。残りのカードは、山札にもどして切る。";
    let names = [
        (FIRST, "ラジュルネ"),
        (SECOND, "ルスワール"),
        (THIRD, "ラニュイ"),
    ];
    let scene = |held: &[CardId]| {
        let more = names.map(|(id, name)| {
            let mut card = trainer(id.0, TrainerKind::Supporter, NOT_TESTED);
            if let CardData::Trainer(card) = &mut card {
                name.clone_into(&mut card.name);
            }
            card
        });
        let deck = [FIRE, ITEM, SPECIAL, GRASS].into_iter().chain([ITEM; 9]);
        let you = plain().bench(LEAF).hand(held.iter().copied()).deck(deck);
        let kind = TrainerKind::Supporter;
        renamed_scene("ためすカード", kind, TEXT, more.into(), you, plain()).build()
    };
    assert!(!can_play(&mut scene(&[FIRST, SECOND, SECOND])));
    let mut game = scene(&[FIRST, SECOND, THIRD, ITEM]);
    game.play(CARD);
    for id in [FIRST, SECOND, THIRD] {
        must_pick(&mut game, id);
    }
    attach_everything(&mut game, YOU, LEAF);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [ITEM]);
    assert_eq!(attached(&game, YOU).iter().sum::<usize>(), 3);
    assert_eq!(deck_size(&game, YOU), 10);
}

#[effect_test(
    "このカードをつけているポケモンが、バトル場で相手のワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを3枚まで、自分のベンチポケモン1匹につけ替える。"
)]
fn a_tool_saves_the_basic_energies() {
    const TEXT: &str = "このカードをつけているポケモンが、バトル場で相手のワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを3枚まで、自分のベンチポケモン1匹につけ替える。";
    let active = pokemon(LEAF).energies([FIRE, SPECIAL, GRASS]);
    let mut game = tool_game(TEXT, active, SPARK.into());
    attach_everything(&mut game, OPPONENT, SPARK);
    finish_knock_outs(&mut game);
    assert_eq!(attached(&game, OPPONENT), [2]);
    assert_eq!(discard(&game, OPPONENT), sorted(vec![LEAF, SPECIAL, CARD]));
}

#[effect_test(
    "自分のバトルポケモンが、相手のワザのダメージを受けてきぜつするたび、そのポケモンについていた基本エネルギーを1枚、このカードをつけているポケモンにつけ替えてよい。"
)]
fn a_benched_pokemon_with_the_tool_takes_an_energy() {
    const TEXT: &str = "自分のバトルポケモンが、相手のワザのダメージを受けてきぜつするたび、そのポケモンについていた基本エネルギーを1枚、このカードをつけているポケモンにつけ替えてよい。";
    let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
    let on = Side::new().active(pokemon(LEAF).energies([FIRE, GRASS]));
    let on = on.bench(pokemon(SPARK).tools([CARD]));
    let mut game = scenario(holder(), card, plain(), on).build();
    game.use_attack(0);
    game.yes();
    pick_by(&mut game, OPPONENT, GRASS);
    finish_knock_outs(&mut game);
    assert_eq!(active_id(&game, OPPONENT), SPARK);
    assert_eq!(attached(&game, OPPONENT), [1]);
    assert_eq!(discard(&game, OPPONENT), sorted(vec![LEAF, FIRE]));
}

/// `text` のどうぐをつけた相手のバトルポケモン `active` を、[`PLAIN`] で攻撃したところ。
fn tool_game(text: &str, active: PokemonSpec, bench: PokemonSpec) -> Game {
    let card = trainer(CARD.0, TrainerKind::Tool, text);
    let on = Side::new().active(active.tools([CARD])).bench(bench);
    let mut game = scenario(holder(), card, plain(), on).build();
    game.use_attack(0);
    game
}

#[effect_test(
    "相手のベンチポケモン1匹に、170ダメージ。追加でこの番、手札から「Nの覚悟」を出して使っていたなら、相手の別のベンチポケモン1匹にも、170ダメージ。［ベンチは弱点・抵抗力を計算しない。］［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_played_supporter_lets_the_attack_hit_two() {
    let text = "相手のベンチポケモン1匹に、170ダメージ。追加でこの番、手札から「Nの覚悟」を出して使っていたなら、相手の別のベンチポケモン1匹にも、170ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let text = format!("{text}{NOTE}");
    for played in [false, true] {
        let mut card = trainer(CARD.0, TrainerKind::Supporter, "自分の山札を3枚引く。");
        if let CardData::Trainer(card) = &mut card {
            "Nの覚悟".clone_into(&mut card.name);
        }
        let you = me().hand([CARD]).deck([FIRE; 5]);
        let on = plain().bench(PLAIN).bench(PLAIN).bench(PLAIN);
        let mut game = place(Vec::new(), with_text(None, &text), card, you, on).build();
        if played {
            play(&mut game);
        }
        game.use_attack(0);
        while let (YOU, DecisionKind::EffectChoice { .. }) = game.waiting() {
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        let mut hurt = on_bench(&game, OPPONENT);
        hurt.sort_unstable();
        assert_eq!(hurt, [0, if played { 17 } else { 0 }, 17]);
    }
}

#[effect_test(
    "自分のサイドの残り枚数が6枚なら、このポケモンにのっているダメカンの数×20ダメージ追加。"
)]
fn no_taken_prizes_add_damage_for_each_counter() {
    const TEXT: &str =
        "自分のサイドの残り枚数が6枚なら、このポケモンにのっているダメカンの数×20ダメージ追加。";
    for (left, count) in [(6, 10), (5, 4)] {
        let you = Side::new()
            .active(pokemon(HOLDER).counters(3))
            .prizes(vec![FIRE; left]);
        let holder = with_text(Some((40, Some(DamageMark::Plus))), TEXT);
        let scene = scenario(holder, no_card(), plain(), plain());
        let mut game = scene.you(you).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), count);
    }
}

#[effect_test("ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。")]
fn an_attack_looks_at_the_own_prizes() {
    const TEXT: &str = "ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。";
    let you = me().prizes([FIRE, WATER, LEAF]);
    let mut game = attacker(None, TEXT, you, plain());
    hit(&mut game);
    assert_eq!(game.state().zones(YOU).prizes().len(), 9);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

#[effect_test(
    "相手のバトルポケモンにダメカンが4個のっているなら、そのポケモンをきぜつさせる。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn exactly_four_counters_knock_the_pokemon_out() {
    let text = format!(
        "相手のバトルポケモンにダメカンが4個のっているなら、そのポケモンをきぜつさせる。{NOTE}"
    );
    for (count, left) in [(3, PLAIN), (4, LEAF), (5, PLAIN)] {
        let on = Side::new()
            .active(pokemon(PLAIN).counters(count))
            .bench(LEAF);
        let mut game = attacker(None, &text, me(), on);
        game.use_attack(0);
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, OPPONENT), left);
    }
}

#[effect_test(
    "自分の番に1回使える。自分の山札にある草エネルギーと雷エネルギーを1枚ずつ、自分のポケモンに好きなようにつける。そして山札を切る。"
)]
fn an_ability_attaches_one_energy_of_each_type() {
    const TEXT: &str = "自分の番に1回使える。自分の山札にある草エネルギーと雷エネルギーを1枚ずつ、自分のポケモンに好きなようにつける。そして山札を切る。";
    let you = me().bench(PLAIN).deck([GRASS, GRASS, LIGHTNING, FIRE]);
    let mut game = gifted(TEXT, you, plain());
    activate(&mut game);
    answer(&mut game, &[GRASS, PLAIN, LIGHTNING, PLAIN]);
    assert_eq!(attached(&game, YOU), [0, 2]);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Deck)),
        sorted([GRASS, FIRE].to_vec())
    );
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "自分の山札にある「カラサリス」または「マユルド」を合計4枚まで、ベンチに出す。そして山札を切る。"
)]
fn two_names_share_the_number_to_bench() {
    const TEXT: &str = "自分の山札にある「カラサリス」または「マユルド」を合計4枚まで、ベンチに出す。そして山札を切る。";
    let you = me().deck([FIRST, FIRST, SECOND, LEAF]);
    let more = [(FIRST, "カラサリス"), (SECOND, "マユルド")].map(|(id, name)| {
        let mut pokemon = named(id, name, 80);
        pokemon.stage = Stage::Stage1;
        pokemon.evolves_from = Some("はっぱポケモン".to_owned());
        CardData::Pokemon(pokemon)
    });
    let mut game = place(
        more.to_vec(),
        with_text(None, TEXT),
        no_card(),
        you,
        plain(),
    )
    .build();
    game.use_attack(0);
    answer(&mut game, &[FIRST, FIRST, SECOND]);
    assert_eq!(
        bench_ids(&game, YOU),
        sorted([FIRST, FIRST, SECOND].to_vec())
    );
}

// --- 残りの、1 枚ずつの文 ---

#[effect_test(
    "このポケモンについているエネルギーを、1個トラッシュする。その後、おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。"
)]
fn an_energy_is_discarded_and_counters_are_swapped() {
    const TEXT: &str = "このポケモンについているエネルギーを、1個トラッシュする。その後、おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。";
    let you = Side::new().active(pokemon(HOLDER).counters(5).energies([FIRE, GRASS]));
    let on = Side::new().active(pokemon(PLAIN).counters(2));
    let mut game = attacker(None, TEXT, you, on);
    game.use_attack(0);
    answer(&mut game, &[FIRE]);
    game.decision();
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (2, 5));
    assert_eq!(attached(&game, YOU), [1]);
}

#[effect_test(
    "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、相手のバトルポケモンをマヒにする。"
)]
fn discarding_a_stadium_paralyzes() {
    const TEXT: &str = "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、相手のバトルポケモンをマヒにする。";
    for (on, sick) in [(plain().stadium(OTHER_FIELD), true), (plain(), false)] {
        let mut game = attacker(Some((20, None)), TEXT, me(), on);
        hit(&mut game);
        let paralyzed = game
            .active(OPPONENT)
            .conditions()
            .has(SpecialCondition::Paralyzed);
        assert_eq!((counters(&game, OPPONENT), paralyzed), (2, sick));
    }
}

#[effect_test(
    "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、40ダメージ追加し、相手のバトルポケモンをマヒにする。"
)]
fn a_discarded_tool_adds_damage_and_paralyzes() {
    const TEXT: &str = "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、40ダメージ追加し、相手のバトルポケモンをマヒにする。";
    for (tools, dealt) in [(vec![TOOL], 7), (vec![], 3)] {
        let gone = !tools.is_empty();
        let on = Side::new().active(pokemon(PLAIN).tools(tools));
        let mut game = attacker(Some((30, PLUS)), TEXT, me(), on);
        hit(&mut game);
        let paralyzed = game
            .active(OPPONENT)
            .conditions()
            .has(SpecialCondition::Paralyzed);
        assert_eq!((counters(&game, OPPONENT), paralyzed), (dealt, gone));
    }
}

#[effect_test(
    "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、このポケモンのHPを、すべて回復する。"
)]
fn a_discarded_tool_heals_the_user() {
    const TEXT: &str = "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、このポケモンのHPを、すべて回復する。";
    for (tools, left) in [(vec![TOOL], 0), (vec![], 6)] {
        let you = Side::new().active(pokemon(HOLDER).counters(6));
        let on = Side::new().active(pokemon(PLAIN).tools(tools));
        let mut game = attacker(Some((30, None)), TEXT, you, on);
        hit(&mut game);
        assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (left, 3));
    }
}

#[effect_test(
    "相手のバトルポケモンをねむりにする。相手のベンチポケモン全員にも、それぞれ20ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn the_active_sleeps_and_the_bench_is_hurt() {
    const TEXT: &str = "相手のバトルポケモンをねむりにする。相手のベンチポケモン全員にも、それぞれ20ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let mut game = attacker(
        Some((20, None)),
        TEXT,
        me(),
        plain().bench(LEAF).bench(SPARK),
    );
    hit(&mut game);
    assert_eq!(on_bench(&game, OPPONENT), [2, 2]);
    assert_eq!(counters(&game, OPPONENT), 2);
}

#[effect_test(
    "相手のバトルポケモンがどくなら、相手のバトルポケモンにのっているダメカンの数×50ダメージ。"
)]
fn poison_turns_counters_into_damage() {
    const TEXT: &str =
        "相手のバトルポケモンがどくなら、相手のバトルポケモンにのっているダメカンの数×50ダメージ。";
    for (condition, dealt) in [
        (SpecialCondition::Poisoned, 10),
        (SpecialCondition::Asleep, 0),
    ] {
        let on = Side::new().active(pokemon(PLAIN).counters(2).condition(condition));
        let mut game = attacker(Some((50, Some(DamageMark::Times))), TEXT, me(), on);
        game.use_attack(0);
        // ポケモンチェックの、どくのダメカンの前に見る。
        game.waiting();
        let poison = u16::from(condition == SpecialCondition::Poisoned);
        let counters = counters(&game, OPPONENT);
        assert!(
            [2 + dealt, 2 + dealt + poison].contains(&counters),
            "{counters}"
        );
    }
}

#[effect_test(
    "コインを1回投げオモテなら、相手のバトルポケモンについているエネルギーの数×10ダメージ追加。"
)]
fn heads_add_damage_for_each_energy() {
    const TEXT: &str = "コインを1回投げオモテなら、相手のバトルポケモンについているエネルギーの数×10ダメージ追加。";
    for (coin, dealt) in [(Heads, 5), (Tails, 2)] {
        let on = Side::new().active(pokemon(PLAIN).energies([FIRE; 3]));
        let holder = with_text(Some((20, PLUS)), TEXT);
        let mut game = scenario(holder, no_card(), me(), on).coins([coin]).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test(
    "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。さらに、相手のバトルポケモンについているエネルギーを、1個トラッシュする。"
)]
fn heads_paralyze_and_discard_an_energy() {
    const TEXT: &str = "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。さらに、相手のバトルポケモンについているエネルギーを、1個トラッシュする。";
    for (coin, left) in [(Heads, 1), (Tails, 2)] {
        let on = Side::new().active(pokemon(PLAIN).energies([FIRE, GRASS]));
        let holder = with_text(Some((20, None)), TEXT);
        let mut game = scenario(holder, no_card(), me(), on).coins([coin]).build();
        game.use_attack(0);
        answer(&mut game, &[]);
        game.decision();
        assert_eq!(attached(&game, OPPONENT), [left]);
    }
}

#[effect_test("相手の手札を見て、その中にポケモンがあるなら、80ダメージ追加。")]
fn a_pokemon_in_the_opponents_hand_adds_damage() {
    const TEXT: &str = "相手の手札を見て、その中にポケモンがあるなら、80ダメージ追加。";
    for (held, dealt) in [([FIRE, LEAF], 10), ([FIRE, ITEM], 2)] {
        let mut game = attacker(Some((20, PLUS)), TEXT, me(), plain().hand(held));
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test(
    "自分のトラッシュにある水エネルギーをすべて相手に見せ、その枚数×20ダメージ追加。その後、見せたエネルギーを山札にもどして切る。"
)]
fn shown_energies_return_to_the_deck() {
    const TEXT: &str = "自分のトラッシュにある水エネルギーをすべて相手に見せ、その枚数×20ダメージ追加。その後、見せたエネルギーを山札にもどして切る。";
    let you = me().discard([WATER, WATER, FIRE]);
    let mut game = attacker(Some((20, PLUS)), TEXT, you, plain());
    let before = deck_size(&game, YOU);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 6);
    assert_eq!(discard(&game, YOU), [FIRE]);
    assert_eq!(deck_size(&game, YOU), before + 2);
}

#[effect_test(
    "おたがいのサイドの残り枚数の合計が6枚以下なら、このポケモンについているエネルギーをすべてトラッシュし、100ダメージ追加。"
)]
fn few_prizes_on_both_sides_add_damage() {
    const TEXT: &str = "おたがいのサイドの残り枚数の合計が6枚以下なら、このポケモンについているエネルギーをすべてトラッシュし、100ダメージ追加。";
    for (left, dealt, energies) in [(3, 20, 0), (4, 10, 2)] {
        let you = Side::new().active(pokemon(HOLDER).energies([FIRE, GRASS]));
        let you = you.prizes(vec![FIRE; left]).deck([FIRE; 3]);
        let on = plain().prizes([FIRE; 3]).deck([FIRE; 3]);
        let holder = with_text(Some((100, PLUS)), TEXT);
        let scene = scenario(holder, no_card(), plain(), plain());
        let mut game = scene.you(you).opponent(on).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
        assert_eq!(attached(&game, YOU), [energies]);
    }
}

#[effect_test(
    "自分の番に1回使えて、使ったなら、自分の番は終わる。コインを1回投げオモテなら、自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。"
)]
fn heads_refresh_the_hand_and_the_turn_ends() {
    const TEXT: &str = "自分の番に1回使えて、使ったなら、自分の番は終わる。コインを1回投げオモテなら、自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。";
    for (coin, held) in [(Heads, 6), (Tails, 2)] {
        let you = me().hand([FIRE; 2]).deck([GRASS; 8]);
        let mut game = scenario(with_ability(TEXT), no_card(), you, plain())
            .coins([coin])
            .build();
        activate(&mut game);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(hand(&game, YOU).len(), held);
    }
}

#[effect_test("ポケモンチェックのたび、このポケモンのHPを「10」回復する。")]
fn the_pokemon_heals_between_turns() {
    const TEXT: &str = "ポケモンチェックのたび、このポケモンのHPを「10」回復する。";
    let you = Side::new().active(pokemon(HOLDER).counters(4));
    let mut game = gifted(TEXT, you, plain());
    game.end_turn();
    if let (_, DecisionKind::CheckupBefore) = game.waiting() {
        game.done();
    }
    game.decision();
    assert_eq!(counters(&game, YOU), 3);
}

#[effect_test("手札からこのポケモンに水エネルギーをつけるたび、このポケモンのHPを「20」回復する。")]
fn attaching_a_water_energy_heals() {
    const TEXT: &str =
        "手札からこのポケモンに水エネルギーをつけるたび、このポケモンのHPを「20」回復する。";
    for (energy, left) in [(WATER, 2), (FIRE, 4)] {
        let you = Side::new()
            .active(pokemon(HOLDER).counters(4))
            .hand([energy]);
        let mut game = gifted(TEXT, you, plain());
        let energy = game.in_hand(YOU, energy);
        let to = game.active(YOU).card();
        game.apply(Choice::Attach { energy, to });
        game.decision();
        assert_eq!(counters(&game, YOU), left);
    }
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の山札を上から6枚見て、その中にあるグッズを、好きなだけトラッシュする。残りのカードは山札にもどして切る。"
)]
fn items_near_the_top_of_the_opponents_deck_are_discarded() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の山札を上から6枚見て、その中にあるグッズを、好きなだけトラッシュする。残りのカードは山札にもどして切る。";
    let mut holder = with_ability(TEXT);
    holder.stage = Stage::Stage1;
    holder.evolves_from = Some("ふつうのポケモン".to_owned());
    let on = plain().deck([ITEM, FIRE, ITEM, GRASS, FIRE, FIRE, ITEM]);
    let you = plain().hand([HOLDER]);
    let mut game = scenario(holder, no_card(), you, on).build();
    let card = game.in_hand(YOU, HOLDER);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    let before = deck_size(&game, OPPONENT);
    activate(&mut game);
    answer(&mut game, &[ITEM, ITEM]);
    main_phase(&mut game);
    assert_eq!(discard(&game, OPPONENT), [ITEM; 2]);
    assert_eq!(deck_size(&game, OPPONENT), before - 2);
}

#[effect_test(
    "自分の番に1回使える。自分の手札から水エネルギーと雷エネルギーをそれぞれ1枚まで選び、自分のポケモンに好きなようにつける。"
)]
fn a_water_and_a_lightning_energy_are_attached_from_the_hand() {
    const TEXT: &str = "自分の番に1回使える。自分の手札から水エネルギーと雷エネルギーをそれぞれ1枚まで選び、自分のポケモンに好きなようにつける。";
    let you = me().bench(PLAIN).hand([WATER, WATER, LIGHTNING, FIRE]);
    let mut game = gifted(TEXT, you, plain());
    activate(&mut game);
    answer(&mut game, &[WATER, PLAIN, LIGHTNING, PLAIN]);
    assert_eq!(attached(&game, YOU), [0, 2]);
    assert_eq!(hand(&game, YOU), sorted(vec![WATER, FIRE]));
    assert!(ability_offered(&mut game).is_none());
    let mut game = gifted(TEXT, me().hand([FIRE]), plain());
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "このポケモンがきぜつしたとき、自分の山札にある「ゴースト」を2枚まで、ベンチに出す。そして山札を切る。"
)]
fn two_named_pokemon_come_when_it_is_knocked_out() {
    const TEXT: &str = "このポケモンがきぜつしたとき、自分の山札にある「ゴースト」を2枚まで、ベンチに出す。そして山札を切る。";
    let more = vec![evolution(
        FIRST,
        "ゴースト",
        Stage::Stage1,
        "はっぱポケモン",
    )];
    let more = more.into_iter().map(CardData::Pokemon).collect();
    let on = Side::new()
        .active(HOLDER)
        .bench(PLAIN)
        .deck([FIRST, FIRST, FIRE]);
    let mut holder = with_ability(TEXT);
    holder.hp = Hp(50);
    let mut game = place(more, holder, no_card(), plain(), on).build();
    game.use_attack(0);
    while let (OPPONENT, DecisionKind::EffectChoice { .. }) = game.waiting() {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    finish_knock_outs(&mut game);
    let all = [vec![active_id(&game, OPPONENT)], bench_ids(&game, OPPONENT)].concat();
    assert_eq!(sorted(all), sorted(vec![PLAIN, FIRST, FIRST]));
}

#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を1枚引く。相手は、のぞむなら、山札を1枚引く。"
)]
fn the_opponent_may_draw_too() {
    const TEXT: &str = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を1枚引く。相手は、のぞむなら、山札を1枚引く。";
    for accepts in [true, false] {
        let mut game = gifted(TEXT, me().deck([GRASS; 3]), plain().deck([GRASS; 3]));
        activate(&mut game);
        if accepts {
            game.yes()
        } else {
            game.no()
        }
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU).len(), 1);
        assert_eq!(hand(&game, OPPONENT).len(), usize::from(accepts));
    }
    let mut game = gifted(TEXT, plain().bench(HOLDER), plain());
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "このカードは、相手のサイドの残り枚数が、4枚または3枚でなければ使えない。 自分の山札にある基本エネルギーを2枚まで、自分の「ウルトラビースト」1匹につける。そして山札を切る。"
)]
fn energies_ride_to_an_ultra_beast() {
    const TEXT: &str = "このカードは、相手のサイドの残り枚数が、4枚または3枚でなければ使えない。 自分の山札にある基本エネルギーを2枚まで、自分の「ウルトラビースト」1匹につける。そして山札を切る。";
    let scene = |left: usize| {
        let beast = tagged(named(FIRST, "ためすビースト", 300), [CardTag::UltraBeast]);
        let more = vec![CardData::Pokemon(beast)];
        let you = plain().bench(FIRST).hand([CARD]).deck([FIRE, GRASS, WATER]);
        let name = "ためすカード";
        let scene = renamed_scene(name, TrainerKind::Supporter, TEXT, more, you, plain());
        let on = plain().prizes(vec![FIRE; left]).deck([FIRE; 3]);
        scene.opponent(on).build()
    };
    for left in [2, 5] {
        assert!(!can_play(&mut scene(left)));
    }
    for left in [3, 4] {
        let mut game = scene(left);
        play(&mut game);
        answer(&mut game, &[FIRE, WATER]);
        main_phase(&mut game);
        assert_eq!(attached(&game, YOU), [0, 2]);
    }
}

#[effect_test(
    "このカードは、自分の手札にある鋼エネルギーを2枚トラッシュしなければ使えない。 自分のトラッシュにあるトレーナーズを1枚、相手に見せてから、山札にもどして切る。"
)]
fn two_metal_energies_return_a_trainer_to_the_deck() {
    const TEXT: &str = "このカードは、自分の手札にある鋼エネルギーを2枚トラッシュしなければ使えない。 自分のトラッシュにあるトレーナーズを1枚、相手に見せてから、山札にもどして切る。";
    let scene = |metals: usize| {
        let more = vec![named_energy(FIRST, "基本鋼エネルギー", EnergyType::Metal)];
        let held = [vec![FIRE], vec![FIRST; metals]].concat();
        let you = plain().hand(held).discard([ITEM, GRASS]).deck([FIRE; 2]);
        renamed_scene("ためすカード", TrainerKind::Item, TEXT, more, you, plain()).build()
    };
    assert!(!can_play(&mut scene(1)));
    let mut game = scene(2);
    play(&mut game);
    must_pick(&mut game, FIRST);
    must_pick(&mut game, FIRST);
    answer(&mut game, &[ITEM]);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [FIRE]);
    assert_eq!(discard(&game, YOU), sorted(vec![CARD, GRASS, FIRST, FIRST]));
    assert_eq!(
        sorted(game.ids(YOU, Zone::Deck)),
        sorted(vec![FIRE, FIRE, ITEM])
    );
}

#[effect_test(
    "自分の山札を上から4枚見る。そのカードを好きな順番に入れ替えて、山札の上にもどす。または、そのカードを山札にもどして切る。"
)]
fn four_cards_are_rearranged_or_shuffled() {
    const TEXT: &str = "自分の山札を上から4枚見る。そのカードを好きな順番に入れ替えて、山札の上にもどす。または、そのカードを山札にもどして切る。";
    let you = || plain().hand([CARD]).deck([FIRE, GRASS, WATER, DARK, ITEM]);
    let mut game = trainer_scene(TrainerKind::Item, TEXT, you(), plain()).build();
    play(&mut game);
    game.choose_option(0);
    // あとから選んだカードほど上になる。
    answer(&mut game, &[WATER, DARK, FIRE, GRASS]);
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Deck), [GRASS, FIRE, DARK, WATER, ITEM]);
    let mut game = trainer_scene(TrainerKind::Item, TEXT, you(), plain()).build();
    play(&mut game);
    game.choose_option(1);
    main_phase(&mut game);
    assert_eq!(deck_size(&game, YOU), 5);
}

/// `text` の特性は、`energy` が `count - 1` 枚では使えず、`count` 枚なら必ずすべて払う。
fn pays_all(text: &str, energy: CardId, count: usize, opponent: Side) -> Game {
    let you = |held| me().hand(vec![energy; held]).deck([FIRE; 3]);
    let mut game = gifted(text, you(count - 1), opponent.clone());
    assert!(ability_offered(&mut game).is_none());
    let mut game = gifted(text, you(count), opponent);
    activate(&mut game);
    for _ in 0..count {
        must_pick(&mut game, energy);
    }
    game.decision();
    assert!(hand(&game, YOU).is_empty());
    game
}

/// ベンチが空でも使える（公式 Q&A のキュウコン）。
#[effect_test(
    "自分の番に1回使える。自分の手札にある炎エネルギーを、2枚トラッシュする。その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
)]
fn two_fire_energies_are_paid_to_switch_the_opponent() {
    const TEXT: &str = "自分の番に1回使える。自分の手札にある炎エネルギーを、2枚トラッシュする。その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    let mut game = pays_all(TEXT, FIRE, 2, plain().bench(LEAF));
    answer(&mut game, &[LEAF]);
    main_phase(&mut game);
    assert_eq!(active_id(&game, OPPONENT), LEAF);
    let mut game = pays_all(TEXT, FIRE, 2, plain());
    main_phase(&mut game);
    assert_eq!(discard(&game, YOU), [FIRE; 2]);
}

/// 相手がマヒにならなくても使える（公式 Q&A のデンリュウ）。
#[effect_test(
    "自分の番に1回使える。自分の手札にある雷エネルギーを2枚、ロストゾーンに置く。その後、相手のバトルポケモンをマヒにする。"
)]
fn two_lightning_energies_are_paid_to_paralyze() {
    const TEXT: &str = "自分の番に1回使える。自分の手札にある雷エネルギーを2枚、ロストゾーンに置く。その後、相手のバトルポケモンをマヒにする。";
    let mut game = pays_all(TEXT, LIGHTNING, 2, plain());
    main_phase(&mut game);
    assert!(is(&game, OPPONENT, SpecialCondition::Paralyzed));

    let mut immune = named(FIRST, "マヒにならないポケモン", 300);
    immune
        .abilities
        .push(ability("このポケモンはマヒにならない。"));
    let you = me().hand([LIGHTNING; 2]);
    let on = Side::new().active(FIRST);
    let immune = CardData::Pokemon(immune);
    let mut game = scenario(with_ability(TEXT), immune, you, on).build();
    activate(&mut game);
    must_pick(&mut game, LIGHTNING);
    must_pick(&mut game, LIGHTNING);
    main_phase(&mut game);
    assert_eq!(lost(&game, YOU), [LIGHTNING; 2]);
    assert!(!is(&game, OPPONENT, SpecialCondition::Paralyzed));
}

/// 2 枚では使えない（公式 Q&A のヨマワル）。
#[test]
fn three_cards_are_paid_to_evolve() {
    const TEXT: &str = "自分の番に1回使える。自分の手札を3枚トラッシュする。その後、このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。";
    pays_all(TEXT, FIRE, 3, plain());
}

/// 受けたときの場所で決まる（公式 Q&A のウソッキー）。
#[effect_test(
    "前の相手の番に、このポケモンがバトル場でワザのダメージを受けていたなら、80ダメージ追加。"
)]
fn only_damage_taken_in_the_active_spot_is_returned() {
    const TEXT: &str =
        "前の相手の番に、このポケモンがバトル場でワザのダメージを受けていたなら、80ダメージ追加。";
    const BENCH: &str =
        "相手のベンチポケモン1匹に、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let scene = |opponent: Side| {
        let mut holder = with_text(Some((50, PLUS)), TEXT);
        holder.attacks.push(attack(None, BENCH));
        let on = opponent.hand([FIRE]).deck([FIRE; 3]);
        holder_game(holder, HOLDER.into(), Side::new().deck([FIRE; 3]), on)
    };
    let mut game = scene(plain().bench(HOLDER));
    game.use_attack(1);
    answer(&mut game, &[HOLDER]);
    assert_eq!(on_bench(&game, OPPONENT), [2]);
    let active = game.active(OPPONENT).card();
    attach(&mut game, OPPONENT, FIRE, active);
    retreat(&mut game, HOLDER);
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 5);

    let mut game = scene(me());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 5);
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 13);
}
