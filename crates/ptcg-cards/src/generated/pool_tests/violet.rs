//! スカーレット＆バイオレットの初めのカード（SV1〜SV2、#271）。

use ptcg_engine::PokemonStatsView;

use super::*;

const NO_COINS: &[CoinFace] = &[];

fn fight(holder: Pokemon, coins: &[CoinFace], you: Side, opponent: Side) -> Game {
    fight_with(Vec::new(), holder, coins, you, opponent)
}

fn fight_with(
    cards: Vec<CardData>,
    holder: Pokemon,
    coins: &[CoinFace],
    you: Side,
    opponent: Side,
) -> Game {
    let scenario = place(cards, holder, no_card(), you, opponent);
    scenario.coins(coins.iter().copied()).build()
}

/// `text` のワザを持つ [`HOLDER`] がバトル場にいて、そのワザを使った場面。
fn attack_with(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    coins: &[CoinFace],
    you: Side,
    opponent: Side,
) -> Game {
    let mut game = fight(with_text(damage, text), coins, you.active(HOLDER), opponent);
    game.use_attack(0);
    game
}

fn use_card(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Game {
    let card = trainer(CARD.0, kind, text);
    place(Vec::new(), holder(), card, you.hand([CARD]), opponent).build()
}

/// `text` のスタジアムが場に出ている場面。
fn under(text: &str, holder: Pokemon, coins: &[CoinFace], you: Side) -> Game {
    let card = trainer(CARD.0, TrainerKind::Stadium, text);
    let scenario = place(Vec::new(), holder, card, you.stadium(CARD), plain());
    scenario.coins(coins.iter().copied()).build()
}

fn playable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

/// `text` の特性を持つ 1 進化ポケモンを、手札から出してバトルポケモンを進化させた場面。
fn evolve_into(text: &str, you: Side, opponent: Side) -> Game {
    let mut holder = with_ability(text);
    holder.stage = Stage::Stage1;
    holder.evolves_from = Some("ふつうのポケモン".to_owned());
    let you = you.active(PLAIN).hand([HOLDER]);
    let mut game = fight(holder, NO_COINS, you, opponent);
    let card = game.in_hand(YOU, HOLDER);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    game
}

fn use_ability(game: &mut Game) {
    let ability = ability_offered(game).unwrap();
    game.apply(ability);
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

fn active_id(game: &Game, player: PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

fn bench_ids(game: &Game, player: PlayerId) -> Vec<CardId> {
    let bench = game.state().zones(player).bench().iter();
    bench.map(|pokemon| game.id_of(pokemon.card())).collect()
}

fn count(game: &Game, player: PlayerId, zone: Zone) -> usize {
    game.ids(player, zone).len()
}

fn sorted_ids(game: &Game, player: PlayerId, zone: Zone) -> Vec<CardId> {
    sorted(game.ids(player, zone))
}

fn stats(game: &Game, player: PlayerId) -> PokemonStatsView {
    let view = game.state().observe(YOU);
    let active = view.player(player).active().unwrap();
    active.stats().unwrap().clone()
}

/// `player` が `to` を新しいバトルポケモンにする。
fn send_out(game: &mut Game, player: PlayerId, to: CardId) {
    let (waiting, kind) = game.waiting();
    assert_eq!(waiting, player);
    assert!(matches!(kind, DecisionKind::NewActive { .. }), "{kind:?}");
    pick_by(game, player, to);
}

fn named_trainer(kind: TrainerKind, name: &str, text: &str) -> CardData {
    let mut card = trainer(CARD.0, kind, text);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
    }
    card
}

// --- ワザ ---

/// 1 個しかトラッシュできなくても、山札にもどす（公式 Q&A のサダイジャ）。
#[effect_test(
    "このポケモンについているエネルギーを2個選び、トラッシュする。その後、相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。"
)]
fn the_opponents_active_pokemon_is_shuffled_away() {
    const TEXT: &str = "このポケモンについているエネルギーを2個選び、トラッシュする。その後、相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。";
    for (energies, returned) in [(3, true), (1, true), (0, false)] {
        let user = with_text(None, TEXT);
        let you = Side::new().active(pokemon(HOLDER).energies(vec![FIRE; energies]));
        let opponent = Side::new().active(pokemon(EX).energies([GRASS]));
        let mut game = fight(user, NO_COINS, you, opponent.bench(PLAIN).bench(LEAF));
        game.use_attack(0);
        while game.waiting().0 == YOU {
            must_pick(&mut game, FIRE);
        }
        if returned {
            send_out(&mut game, OPPONENT, PLAIN);
        }
        game.decision();
        assert_eq!(attached(&game, YOU), [energies.saturating_sub(2)]);
        // 番の始めに 1 枚引いている。
        let deck = if returned { 7 } else { 5 };
        assert_eq!(count(&game, OPPONENT, Zone::Deck), deck);
        assert_eq!(
            active_id(&game, OPPONENT),
            if returned { PLAIN } else { EX }
        );
    }
}

/// ベンチポケモンがいなければ、ねむりにもしない（公式 Q&A のスリープ）。
#[effect_test(
    "相手は相手自身のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをねむりにする。"
)]
fn the_new_active_pokemon_falls_asleep() {
    const TEXT: &str = "相手は相手自身のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをねむりにする。";
    let opponent = plain().bench(EX).bench(LEAF);
    let mut game = attack_with(None, TEXT, &[Tails], Side::new(), opponent);
    pick_by(&mut game, OPPONENT, EX);
    game.decision();
    assert_eq!(active_id(&game, OPPONENT), EX);
    assert!(has(&game, OPPONENT, SpecialCondition::Asleep));
    let mut alone = attack_with(None, TEXT, &[Tails], Side::new(), plain());
    alone.decision();
    assert!(!has(&alone, OPPONENT, SpecialCondition::Asleep));
    assert_eq!(alone.coins_left(), 1);
}

#[effect_test(
    "コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。"
)]
fn heads_return_the_active_pokemon_to_the_hand() {
    const TEXT: &str = "コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。";
    for coin in [Heads, Tails] {
        let opponent = Side::new().active(pokemon(EX).energies([GRASS]));
        let opponent = opponent.bench(PLAIN);
        let mut game = attack_with(None, TEXT, &[coin], Side::new(), opponent);
        if coin == Heads {
            send_out(&mut game, OPPONENT, PLAIN);
        }
        game.decision();
        let hand = sorted_ids(&game, OPPONENT, Zone::Hand);
        if coin == Heads {
            assert_eq!(hand, [EX, FIRE, GRASS]);
        } else {
            assert_eq!(hand, [FIRE]);
        }
    }
}

/// 次のバトルポケモンは、自分が先に出す。
#[effect_test(
    "おたがいのバトルポケモンと、ついているすべてのカードを、それぞれの山札にもどして切る。［バトル場に次のポケモンを出すのは自分から。］"
)]
fn both_active_pokemon_are_shuffled_away() {
    const TEXT: &str = "おたがいのバトルポケモンと、ついているすべてのカードを、それぞれの山札にもどして切る。［バトル場に次のポケモンを出すのは自分から。］";
    let you = Side::new().bench(LEAF).bench(EX);
    let opponent = Side::new().active(pokemon(EX).energies([GRASS]));
    let mut game = attack_with(None, TEXT, NO_COINS, you, opponent.bench(PLAIN).bench(LEAF));
    must_pick(&mut game, EX);
    send_out(&mut game, OPPONENT, LEAF);
    game.decision();
    assert_eq!(active_id(&game, YOU), EX);
    assert_eq!(bench_ids(&game, YOU), [LEAF]);
    assert_eq!(game.ids(YOU, Zone::Deck), [HOLDER]);
    assert_eq!(active_id(&game, OPPONENT), LEAF);
    assert_eq!(count(&game, OPPONENT, Zone::Deck), 7);
}

#[effect_test("このポケモンについている闘エネルギーの数ぶん、相手の山札を上からトラッシュする。")]
fn each_energy_of_the_type_mills_a_card() {
    const TEXT: &str =
        "このポケモンについている闘エネルギーの数ぶん、相手の山札を上からトラッシュする。";
    let you = Side::new().active(pokemon(HOLDER).energies([FIGHTING, FIRE, FIGHTING]));
    let mut game = fight(with_text(None, TEXT), NO_COINS, you, plain());
    hit(&mut game);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 2);
}

#[effect_test(
    "自分の手札から基本エネルギーを好きなだけトラッシュし、トラッシュした基本エネルギーのタイプの数×40ダメージ。"
)]
fn each_discarded_type_of_basic_energy_adds_damage() {
    const TEXT: &str = "自分の手札から基本エネルギーを好きなだけトラッシュし、トラッシュした基本エネルギーのタイプの数×40ダメージ。";
    for (discarded, damage) in [
        (vec![], 0),
        (vec![FIRE, FIRE], 4),
        (vec![FIRE, GRASS, FIRE], 8),
    ] {
        let you = Side::new().hand([FIRE, GRASS, SPECIAL, FIRE]);
        let mut game = attack_with(Some((40, TIMES)), TEXT, NO_COINS, you, plain());
        assert_eq!(offered(&mut game), [FIRE, GRASS]);
        for &id in &discarded {
            pick(&mut game, id);
        }
        if game.waiting().0 == YOU {
            game.done();
        }
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(count(&game, YOU, Zone::Discard), discarded.len());
    }
}

#[effect_test(
    "自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべて山札にもどして切る。その後、選ばれたプレイヤーは山札を4枚引く。"
)]
fn the_chosen_player_renews_the_hand() {
    const TEXT: &str = "自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべて山札にもどして切る。その後、選ばれたプレイヤーは山札を4枚引く。";
    for (option, hands) in [(0, (4, 2)), (1, (1, 5))] {
        let you = Side::new().hand([GRASS]).deck([FIRE; 6]);
        let mut game = attack_with(None, TEXT, NO_COINS, you, plain().hand([GRASS]));
        game.choose_option(option);
        game.decision();
        // 相手は番の始めに 1 枚引いている。
        let counted = [YOU, OPPONENT].map(|player| count(&game, player, Zone::Hand));
        assert_eq!((counted[0], counted[1]), hands);
    }
}

#[effect_test(
    "自分の場の「イッカネズミ」の数ぶんのダメカンを、相手のポケモン全員に、それぞれのせる。"
)]
fn pokemon_of_the_name_place_counters_on_everyone() {
    const TEXT: &str =
        "自分の場の「イッカネズミ」の数ぶんのダメカンを、相手のポケモン全員に、それぞれのせる。";
    let mut user = with_text(None, TEXT);
    user.name = "イッカネズミ".to_owned();
    let you = Side::new().active(HOLDER).bench(HOLDER).bench(PLAIN);
    let opponent = plain().bench(EX).bench(PLAIN);
    let mut game = fight(user, NO_COINS, you, opponent);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 2);
    assert_eq!(on_bench(&game, OPPONENT), [2, 2]);
    assert_eq!(on_bench(&game, YOU), [0, 0]);
}

#[effect_test(
    "自分のベンチの「ミツハニー」を1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。山札にもどせないなら、このワザは失敗。"
)]
fn a_benched_pokemon_returns_to_the_deck_for_the_attack() {
    const TEXT: &str = "自分のベンチの「ミツハニー」を1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。山札にもどせないなら、このワザは失敗。";
    for (benched, damage) in [(FIRST, 12), (LEAF, 0)] {
        let cards = vec![named_card(FIRST, "ミツハニー")];
        let user = with_text(Some((120, None)), TEXT);
        let you = Side::new().active(HOLDER).bench(PLAIN);
        let you = you.bench(pokemon(benched).energies([GRASS]));
        let mut game = fight_with(cards, user, NO_COINS, you, plain());
        game.use_attack(0);
        if damage > 0 {
            assert_eq!(offered(&mut game), [FIRST]);
            must_pick(&mut game, FIRST);
        }
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
        let deck = if damage > 0 { 2 } else { 0 };
        assert_eq!(count(&game, YOU, Zone::Deck), deck);
    }
}

#[effect_test("次の相手の番、このワザを受けたポケモンは、手札から出すポケモンに進化できない。")]
fn the_damaged_pokemon_cannot_evolve_from_the_hand() {
    const TEXT: &str =
        "次の相手の番、このワザを受けたポケモンは、手札から出すポケモンに進化できない。";
    let you = Side::new().deck([FIRE; 3]);
    let opponent = plain().bench(PLAIN).hand([STAGE1]);
    let mut game = attack_with(Some((60, None)), TEXT, NO_COINS, you, opponent);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 6);
    let card = game.in_hand(OPPONENT, STAGE1);
    let active = game.active(OPPONENT).card();
    let benched = game.bench(OPPONENT, 0).card();
    let evolve = |target| Choice::Evolve { card, target };
    assert!(!game.offers(evolve(active)));
    assert!(game.offers(evolve(benched)));
    // その次の相手の番には、進化できる。
    game.end_turn();
    game.end_turn();
    assert!(game.offers(evolve(active)));
}

#[effect_test("このワザは、自分の手札が1枚もないなら、水エネルギー1個で使える。")]
fn an_empty_hand_lowers_the_cost() {
    const TEXT: &str = "このワザは、自分の手札が1枚もないなら、水エネルギー1個で使える。";
    let water = EnergyType::Water;
    let colorless = EnergyType::Colorless;
    for (energy, hand, usable) in [
        (WATER, vec![], true),
        (WATER, vec![FIRE], false),
        (FIRE, vec![], false),
    ] {
        let mut user = with_text(Some((120, None)), TEXT);
        user.attacks[0].cost = vec![water, colorless, colorless, colorless];
        let you = Side::new().active(pokemon(HOLDER).energies([energy]));
        let mut game = fight(user, NO_COINS, you.hand(hand), plain());
        assert_eq!(!game.offered_attacks().is_empty(), usable);
    }
}

#[effect_test(
    "コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。ウラなら、自分の手札を1枚選び、トラッシュする。"
)]
fn heads_search_and_tails_discard() {
    const TEXT: &str = "コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。ウラなら、自分の手札を1枚選び、トラッシュする。";
    let you = || Side::new().hand([FIRE, GRASS]).deck([LEAF, EX]);
    let mut heads = attack_with(None, TEXT, &[Heads], you(), plain());
    pick(&mut heads, EX);
    heads.decision();
    assert_eq!(sorted_ids(&heads, YOU, Zone::Hand), [EX, FIRE, GRASS]);
    let mut tails = attack_with(None, TEXT, &[Tails], you(), plain());
    must_pick(&mut tails, GRASS);
    tails.decision();
    assert_eq!(tails.ids(YOU, Zone::Hand), [FIRE]);
    assert_eq!(tails.ids(YOU, Zone::Discard), [GRASS]);
}

#[effect_test(
    "自分のトラッシュから「グッズ」と「ポケモンのどうぐ」を合計2枚まで選び、相手に見せて、手札に加える。"
)]
fn items_and_tools_return_from_the_discard_pile() {
    const TEXT: &str = "自分のトラッシュから「グッズ」と「ポケモンのどうぐ」を合計2枚まで選び、相手に見せて、手札に加える。";
    let you = Side::new().discard([ITEM, SUPPORTER, TOOL, FIRE, ITEM]);
    let mut game = attack_with(None, TEXT, NO_COINS, you, plain());
    assert_eq!(offered(&mut game), [TOOL, ITEM]);
    pick(&mut game, TOOL);
    pick(&mut game, ITEM);
    game.decision();
    assert_eq!(sorted_ids(&game, YOU, Zone::Hand), [TOOL, ITEM]);
    assert_eq!(count(&game, YOU, Zone::Discard), 3);
}

#[effect_test("自分の手札を1枚トラッシュする。トラッシュできないなら、このワザは失敗。")]
fn the_attack_needs_a_card_to_discard() {
    const TEXT: &str = "自分の手札を1枚トラッシュする。トラッシュできないなら、このワザは失敗。";
    let you = Side::new().hand([FIRE, GRASS]);
    let mut game = attack_with(Some((140, None)), TEXT, NO_COINS, you, plain());
    must_pick(&mut game, GRASS);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Discard), [GRASS]);
    assert_eq!(counters(&game, OPPONENT), 14);
    let mut empty = attack_with(Some((140, None)), TEXT, NO_COINS, Side::new(), plain());
    empty.decision();
    assert_eq!(counters(&empty, OPPONENT), 0);
}

#[effect_test("自分の手札が、相手の手札と同じ枚数になるように、山札を引く。")]
fn the_hand_grows_to_the_opponents() {
    const TEXT: &str = "自分の手札が、相手の手札と同じ枚数になるように、山札を引く。";
    for (own, theirs, after) in [(1, 4, 4), (3, 1, 3), (2, 2, 2)] {
        let you = Side::new().hand(vec![GRASS; own]).deck([FIRE; 6]);
        let opponent = plain().hand(vec![GRASS; theirs]);
        let mut game = attack_with(None, TEXT, NO_COINS, you, opponent);
        game.decision();
        assert_eq!(count(&game, YOU, Zone::Hand), after);
    }
}

#[effect_test(
    "このポケモンと、相手のベンチポケモンを1匹選び、それぞれのポケモンと、ついているすべてのカードを、山札にもどして切る。相手のベンチポケモンがいないなら、このワザは失敗。"
)]
fn the_user_and_a_benched_pokemon_return_to_the_decks() {
    const TEXT: &str = "このポケモンと、相手のベンチポケモンを1匹選び、それぞれのポケモンと、ついているすべてのカードを、山札にもどして切る。相手のベンチポケモンがいないなら、このワザは失敗。";
    let you = || Side::new().bench(LEAF);
    let opponent = plain().bench(EX).bench(LEAF);
    let mut game = attack_with(None, TEXT, NO_COINS, you(), opponent);
    must_pick(&mut game, EX);
    send_out(&mut game, YOU, LEAF);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Deck), [HOLDER]);
    assert_eq!(bench_ids(&game, OPPONENT), [LEAF]);
    assert_eq!(count(&game, OPPONENT, Zone::Deck), 6);
    let mut fails = attack_with(None, TEXT, NO_COINS, you(), plain());
    fails.decision();
    assert_eq!(active_id(&fails, YOU), HOLDER);
}

/// 進化ポケモンも、ベンチに出せる（公式 Q&A のパラセクト）。
#[effect_test(
    "コインを2回投げ、オモテの数ぶんまで、自分の山札から草ポケモンを選び、ベンチに出す。そして山札を切る。"
)]
fn heads_call_pokemon_of_the_type_to_the_bench() {
    const TEXT: &str = "コインを2回投げ、オモテの数ぶんまで、自分の山札から草ポケモンを選び、ベンチに出す。そして山札を切る。";
    let mut grown = evolution(FIRST, "くさのしんか", Stage::Stage1, "ふつうのポケモン");
    grown.pokemon_type = EnergyType::Grass;
    for coins in [[Heads, Heads], [Tails, Heads], [Tails, Tails]] {
        let heads = coins.iter().filter(|&&coin| coin == Heads).count();
        let cards = vec![CardData::Pokemon(grown.clone())];
        let you = Side::new().active(HOLDER).deck([LEAF, PLAIN, FIRST, LEAF]);
        let mut game = fight_with(cards, with_text(None, TEXT), &coins, you, plain());
        game.use_attack(0);
        for &id in &[FIRST, LEAF][..heads] {
            assert!(!offered(&mut game).contains(&PLAIN));
            pick(&mut game, id);
        }
        game.decision();
        assert_eq!(bench_ids(&game, YOU), [FIRST, LEAF][..heads]);
    }
}

/// 相手がワザで投げるコインは、投げずにウラになる。
#[effect_test("次の相手の番、相手が投げるコインは、すべてウラとしてあつかう。")]
fn the_opponents_coins_are_all_tails() {
    const TEXT: &str = "次の相手の番、相手が投げるコインは、すべてウラとしてあつかう。";
    const FLIP: &str = "コインを1回投げオモテなら、30ダメージ追加。";
    let mut user = with_text(None, TEXT);
    user.attacks.push(PokemonAttack {
        name: "コインのワザ".to_owned(),
        ..attack(Some((10, PLUS)), FLIP)
    });
    let you = Side::new().active(HOLDER).deck([FIRE; 3]);
    let mut game = fight(user, &[Heads], you, Side::new().active(HOLDER));
    hit(&mut game);
    game.use_attack(1);
    game.decision();
    assert_eq!(counters(&game, YOU), 1);
    assert_eq!(game.coins_left(), 1);
    // 自分が投げるコインは、そのまま。
    game.use_attack(1);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 4);
}

/// 相手の番でも、自分が投げるコインはウラにならない。
#[test]
fn only_the_opponents_own_coins_are_tails() {
    const TEXT: &str = "次の相手の番、相手が投げるコインは、すべてウラとしてあつかう。";
    const RIVAL_FLIPS: &str = "相手は相手自身のベンチポケモンの数ぶんコインを投げる。相手のバトルポケモンに、ウラの数×80ダメージ。このワザのダメージは弱点・抵抗力を計算しない。";
    const BOTH_FLIP: &str = "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。その後、おたがいのプレイヤーは、それぞれコインを1回投げ、オモテなら6枚、ウラなら3枚、山札を引く。";
    let game = |coins: &[CoinFace]| {
        let mut user = with_text(None, TEXT);
        user.attacks.push(PokemonAttack {
            name: "相手が投げるワザ".to_owned(),
            ..attack(Some((80, Some(DamageMark::Times))), RIVAL_FLIPS)
        });
        let you = Side::new().active(HOLDER).bench(LEAF).bench(LEAF);
        let opponent = Side::new().active(HOLDER).hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Supporter, BOTH_FLIP);
        let sides = [you, opponent].map(|side| side.deck([FIRE; 10]));
        let [you, opponent] = sides;
        let scenario = place(Vec::new(), user, card, you, opponent);
        let mut game = scenario.coins(coins.iter().copied()).build();
        hit(&mut game);
        game
    };
    let mut attacked = game(&[Heads, Tails]);
    attacked.use_attack(1);
    attacked.decision();
    assert_eq!(counters(&attacked, YOU), 8);
    assert_eq!(attacked.coins_left(), 0);

    let mut drawn = game(&[Heads]);
    drawn.play(CARD);
    drawn.decision();
    let hands = [YOU, OPPONENT].map(|player| count(&drawn, player, Zone::Hand));
    assert_eq!(hands, [6, 3]);
    assert_eq!(drawn.coins_left(), 0);
}

/// ポケモンチェックは相手の番に入らないので、そこで投げるコインはウラにならない（公式 Q&A のダーテング
/// 「ふきつなかぜ」）。
#[test]
fn the_coins_of_the_checkup_are_not_tails() {
    const TEXT: &str = "次の相手の番、相手が投げるコインは、すべてウラとしてあつかう。";
    let opponent = pokemon(HOLDER).condition(SpecialCondition::Asleep);
    let opponent = Side::new().active(opponent).deck([FIRE; 3]);
    let you = Side::new().active(HOLDER).deck([FIRE; 3]);
    let coins = [Tails, Heads];
    let mut game = fight(with_text(None, TEXT), &coins, you, opponent);
    hit(&mut game);
    assert!(has(&game, OPPONENT, SpecialCondition::Asleep));
    game.end_turn();
    game.decision();
    assert!(!has(&game, OPPONENT, SpecialCondition::Asleep));
    assert_eq!(game.coins_left(), 0);
}

#[effect_test("このワザは、このポケモンがベンチにいても使える。")]
fn a_benched_pokemon_uses_the_attack() {
    const TEXT: &str = "このワザは、このポケモンがベンチにいても使える。";
    let mut user = with_text(Some((120, None)), TEXT);
    user.attacks[0].cost = vec![EnergyType::Psychic];
    for (energy, usable) in [(PSYCHIC, true), (FIRE, false)] {
        let you = plain().bench(pokemon(HOLDER).energies([energy]));
        let mut game = fight(user.clone(), NO_COINS, you, plain());
        let from_bench = Choice::BenchAttack {
            pokemon: game.bench(YOU, 0).card(),
            of: None,
            attack: AttackIndex(0),
        };
        assert_eq!(game.offers(from_bench), usable);
        if usable {
            game.apply(from_bench);
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            assert_eq!(counters(&game, OPPONENT), 12);
            assert_eq!(bench_ids(&game, YOU), [HOLDER]);
        }
    }
    // バトル場からも使える。
    let you = Side::new().active(pokemon(HOLDER).energies([PSYCHIC]));
    let mut game = fight(user, NO_COINS, you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 12);
}

#[effect_test(
    "次の相手の番、このワザを受けたポケモンは、にげるためのエネルギーが、1個ぶん多くなる。"
)]
fn retreating_costs_one_more() {
    const TEXT: &str =
        "次の相手の番、このワザを受けたポケモンは、にげるためのエネルギーが、1個ぶん多くなる。";
    let you = Side::new().deck([FIRE; 3]);
    let mut game = attack_with(Some((10, None)), TEXT, NO_COINS, you, plain());
    game.decision();
    assert_eq!(stats(&game, OPPONENT).retreat_cost(), Some(RetreatCost(2)));
    game.end_turn();
    game.decision();
    assert_eq!(stats(&game, OPPONENT).retreat_cost(), Some(RetreatCost(1)));
}

#[effect_test(
    "自分の山札を上から5枚トラッシュし、その中にあるにげるためのエネルギーが4個のポケモンの枚数×80ダメージ。"
)]
fn heavy_pokemon_from_the_deck_add_damage() {
    const TEXT: &str = "自分の山札を上から5枚トラッシュし、その中にあるにげるためのエネルギーが4個のポケモンの枚数×80ダメージ。";
    let mut heavy = named(FIRST, "おもいポケモン", 300);
    heavy.retreat = RetreatCost(4);
    let mut light = named(SECOND, "すこしおもいポケモン", 300);
    light.retreat = RetreatCost(3);
    let cards = vec![CardData::Pokemon(heavy), CardData::Pokemon(light)];
    let you = Side::new()
        .active(HOLDER)
        .deck([FIRST, SECOND, FIRE, FIRST, PLAIN, FIRST]);
    let user = with_text(Some((80, TIMES)), TEXT);
    let mut game = fight_with(cards, user, NO_COINS, you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 16);
    assert_eq!(game.ids(YOU, Zone::Deck), [FIRST]);
}

/// もとの弱点が「+30」なら、「+30」のまま（公式 Q&A のポリゴン）。
#[effect_test(
    "草炎水雷超闘悪鋼ドラゴンの中からタイプを1つ選ぶ。このワザを受けたポケモンの弱点は、選んだタイプになる。この効果は、このワザを受けたポケモンがバトル場をはなれるまで続く。［弱点は「×2」でダメージ計算をする。］"
)]
fn the_weakness_becomes_the_chosen_type() {
    const TEXT: &str = "草炎水雷超闘悪鋼ドラゴンの中からタイプを1つ選ぶ。このワザを受けたポケモンの弱点は、選んだタイプになる。この効果は、このワザを受けたポケモンがバトル場をはなれるまで続く。［弱点は「×2」でダメージ計算をする。］";
    let weak = |id: CardId, modifier| {
        let mut pokemon = named(id, "よわいポケモン", 300);
        pokemon.weakness = Some(Weakness {
            energy_type: EnergyType::Water,
            modifier,
        });
        CardData::Pokemon(pokemon)
    };
    for (modifier, damage) in [
        (WeaknessModifier::Times(2), 4),
        (WeaknessModifier::Plus(30), 5),
    ] {
        let mut user = with_text(None, TEXT);
        user.attacks.push(PokemonAttack {
            name: "ほのおのワザ".to_owned(),
            ..attack(Some((20, None)), "")
        });
        let you = Side::new().active(HOLDER).deck([FIRE; 3]);
        let opponent = Side::new().active(FIRST);
        let cards = vec![weak(FIRST, modifier)];
        let mut game = fight_with(cards, user, NO_COINS, you, opponent);
        game.use_attack(0);
        assert_eq!(game.decision().choices().len(), 9);
        game.choose_option(1);
        game.decision();
        let weakness = stats(&game, OPPONENT).weakness().unwrap();
        assert_eq!(weakness.energy_type, EnergyType::Fire);
        // 番をまたいでも続く。
        game.end_turn();
        game.use_attack(1);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "自分の山札を上から3枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を3枚引く。"
)]
fn the_top_cards_are_kept_or_redrawn() {
    const TEXT: &str = "自分の山札を上から3枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を3枚引く。";
    let you = || Side::new().deck([LEAF, EX, PLAIN, FIRE, FIRE, FIRE, FIRE]);
    let mut kept = attack_with(None, TEXT, NO_COINS, you(), plain());
    kept.choose_option(0);
    kept.decision();
    assert_eq!(sorted_ids(&kept, YOU, Zone::Hand), [PLAIN, EX, LEAF]);
    assert_eq!(count(&kept, YOU, Zone::Deck), 4);
    let mut redrawn = attack_with(None, TEXT, NO_COINS, you(), plain());
    redrawn.choose_option(1);
    redrawn.decision();
    assert_eq!(redrawn.ids(YOU, Zone::Hand), [FIRE; 3]);
    assert_eq!(sorted_ids(&redrawn, YOU, Zone::Discard), [PLAIN, EX, LEAF]);
}

#[effect_test("自分の手札の枚数が、相手の手札の枚数より多いなら、80ダメージ追加。")]
fn a_larger_hand_adds_damage() {
    const TEXT: &str = "自分の手札の枚数が、相手の手札の枚数より多いなら、80ダメージ追加。";
    for (own, theirs, damage) in [(2, 1, 15), (1, 1, 7), (0, 1, 7)] {
        let you = Side::new().hand(vec![GRASS; own]);
        let opponent = plain().hand(vec![GRASS; theirs]);
        let mut game = attack_with(Some((70, PLUS)), TEXT, NO_COINS, you, opponent);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

/// 1 匹に 2 枚はつけられない（公式 Q&A のボルケニオン）。
#[effect_test(
    "自分のベンチポケモンを2匹まで選び、トラッシュから「基本炎エネルギー」を1枚ずつつける。"
)]
fn two_benched_pokemon_are_charged() {
    const TEXT: &str =
        "自分のベンチポケモンを2匹まで選び、トラッシュから「基本炎エネルギー」を1枚ずつつける。";
    let you = Side::new().bench(PLAIN).bench(LEAF).bench(EX);
    let you = you.discard([FIRE, GRASS, FIRE, FIRE]);
    let mut game = attack_with(Some((20, None)), TEXT, NO_COINS, you, plain());
    let mut targets = vec![LEAF, EX];
    while game.waiting().0 == YOU {
        let ids = offered(&mut game);
        let id = if ids.contains(&FIRE) {
            FIRE
        } else {
            targets.remove(0)
        };
        pick(&mut game, id);
    }
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 0, 1, 1]);
    assert_eq!(sorted_ids(&game, YOU, Zone::Discard), [FIRE, GRASS]);
    assert_eq!(counters(&game, OPPONENT), 2);
}

// --- 特性 ---

#[effect_test("自分の番に1回使える。自分のバトルポケモンの特殊状態を、すべて回復する。")]
fn the_active_pokemon_recovers_from_all_conditions() {
    const TEXT: &str = "自分の番に1回使える。自分のバトルポケモンの特殊状態を、すべて回復する。";
    let active = pokemon(PLAIN).condition(SpecialCondition::Confused);
    let you = Side::new().active(active).bench(HOLDER);
    let mut game = fight(with_ability(TEXT), NO_COINS, you, plain());
    use_ability(&mut game);
    main_phase(&mut game);
    assert!(!has(&game, YOU, SpecialCondition::Confused));
    assert_eq!(ability_offered(&mut game), None);
}

#[effect_test(
    "自分の番に1回使える。自分の手札から「セラピーエネルギー」を1枚選び、自分のポケモンにつける。"
)]
fn the_named_energy_is_attached_from_the_hand() {
    const TEXT: &str = "自分の番に1回使える。自分の手札から「セラピーエネルギー」を1枚選び、自分のポケモンにつける。";
    let cards = || {
        vec![CardData::SpecialEnergy(SpecialEnergy {
            id: FIRST,
            name: "セラピーエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: NOT_TESTED.to_owned(),
        })]
    };
    let game = |hand: Vec<CardId>| {
        let you = plain().bench(HOLDER).hand(hand);
        fight_with(cards(), with_ability(TEXT), NO_COINS, you, plain())
    };
    let mut charged = game(vec![FIRE, FIRST]);
    use_ability(&mut charged);
    assert_eq!(offered(&mut charged), [FIRST]);
    must_pick(&mut charged, FIRST);
    must_pick(&mut charged, HOLDER);
    main_phase(&mut charged);
    assert_eq!(attached(&charged, YOU), [0, 1]);
    assert_eq!(ability_offered(&mut charged), None);
    assert_eq!(ability_offered(&mut game(vec![FIRE])), None);
}

#[effect_test(
    "自分の番に1回使える。相手の山札を上から2枚見て、どちらか1枚を選び、山札の上にもどす。残りのカードは、山札の下にもどす。"
)]
fn the_opponents_next_card_is_chosen() {
    const TEXT: &str = "自分の番に1回使える。相手の山札を上から2枚見て、どちらか1枚を選び、山札の上にもどす。残りのカードは、山札の下にもどす。";
    let opponent = plain().deck([LEAF, EX]);
    let mut game = fight(
        with_ability(TEXT),
        NO_COINS,
        plain().bench(HOLDER),
        opponent,
    );
    use_ability(&mut game);
    assert_eq!(offered(&mut game), [EX, LEAF]);
    must_pick(&mut game, EX);
    main_phase(&mut game);
    let deck = game.ids(OPPONENT, Zone::Deck);
    assert_eq!((deck.first(), deck.last()), (Some(&EX), Some(&LEAF)));
    assert_eq!(deck.len(), 8);
}

#[effect_test(
    "このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれない。"
)]
fn heads_deny_the_prize() {
    const TEXT: &str = "このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれない。";
    for (coin, prizes) in [(Heads, 6), (Tails, 5)] {
        let opponent = Side::new().active(pokemon(HOLDER).counters(15));
        let mut game = fight(with_ability(TEXT), &[coin], plain(), opponent.bench(PLAIN));
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(count(&game, YOU, Zone::Prizes), prizes);
        assert_eq!(game.coins_left(), 0);
    }
}

/// トラッシュにサポートが無ければ、山札だけを選ぶ（公式 Q&A のペリッパー）。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札またはトラッシュのどちらかを選ぶ。その中からサポートを1枚選び、相手に見せて、手札に加える。山札を見たなら、山札を切る。"
)]
fn a_supporter_comes_from_the_deck_or_the_discard_pile() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札またはトラッシュのどちらかを選ぶ。その中からサポートを1枚選び、相手に見せて、手札に加える。山札を見たなら、山札を切る。";
    let you = || Side::new().deck([SUPPORTER, FIRE, ITEM]);
    for (option, deck, discard) in [(0, 2, 1), (1, 3, 0)] {
        let mut game = evolve_into(TEXT, you().discard([SUPPORTER]), plain());
        use_ability(&mut game);
        game.choose_option(option);
        assert_eq!(offered(&mut game), [SUPPORTER]);
        pick(&mut game, SUPPORTER);
        main_phase(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), [SUPPORTER]);
        assert_eq!(count(&game, YOU, Zone::Deck), deck);
        assert_eq!(count(&game, YOU, Zone::Discard), discard);
    }
    let mut game = evolve_into(TEXT, you().discard([ITEM]), plain());
    use_ability(&mut game);
    pick(&mut game, SUPPORTER);
    main_phase(&mut game);
    assert_eq!(count(&game, YOU, Zone::Deck), 2);
}

#[effect_test(
    "ポケモンチェックのとき、このポケモンのねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。"
)]
fn waking_up_takes_two_heads() {
    const TEXT: &str = "ポケモンチェックのとき、このポケモンのねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。";
    for (coins, asleep) in [([Heads, Heads], false), ([Heads, Tails], true)] {
        let you = Side::new().active(pokemon(HOLDER).condition(SpecialCondition::Asleep));
        let mut game = fight(with_ability(TEXT), &coins, you, plain());
        game.end_turn();
        game.decision();
        assert_eq!(has(&game, YOU, SpecialCondition::Asleep), asleep);
        assert_eq!(game.coins_left(), 0);
    }
}

/// ついている雷エネルギーだけをつけ替える。このポケモン自身がきぜつしたときは働かない。
#[effect_test(
    "自分のポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている雷エネルギーを1枚選び、このポケモンにつけ替える。"
)]
fn an_energy_of_the_knocked_out_pokemon_moves_to_this_pokemon() {
    const TEXT: &str = "自分のポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている雷エネルギーを1枚選び、このポケモンにつけ替える。";
    let game = |active: CardId, benched: CardId| {
        let damage = if active == HOLDER { 15 } else { 25 };
        let active = pokemon(active).counters(damage).energies([LIGHTNING, FIRE]);
        let you = Side::new().active(active).bench(benched).deck([FIRE; 3]);
        let mut game = fight(with_ability(TEXT), NO_COINS, you, plain());
        game.end_turn();
        game.use_attack(0);
        game
    };
    let mut moved = game(PLAIN, HOLDER);
    moved.yes();
    assert_eq!(offered(&mut moved), [LIGHTNING]);
    must_pick(&mut moved, LIGHTNING);
    finish_knock_outs(&mut moved);
    assert_eq!(attached(&moved, YOU), [1]);
    let mut itself = game(HOLDER, PLAIN);
    finish_knock_outs(&mut itself);
    assert_eq!(attached(&itself, YOU), [0]);
}

/// 相手がトレーナーズでないカードをもどすことは、さまたげない。
#[effect_test(
    "このポケモンがいるかぎり、相手のトラッシュにあるトレーナーズは、相手のグッズまたはサポートの効果で、山札にもどせない。"
)]
fn trainers_stay_in_the_opponents_discard_pile() {
    const TEXT: &str = "このポケモンがいるかぎり、相手のトラッシュにあるトレーナーズは、相手のグッズまたはサポートの効果で、山札にもどせない。";
    const BACK: &str =
        "自分のトラッシュからサポートを2枚まで選び、相手に見せて、山札にもどして切る。";
    const POKEMON_BACK: &str = "自分のトラッシュからポケモンと基本エネルギーを合計3枚まで選び、相手に見せて、山札にもどして切る。";
    let game = |text: &str, guard: CardId| {
        let you = plain().hand([CARD]).discard([SUPPORTER, FIRE]);
        let card = trainer(CARD.0, TrainerKind::Item, text);
        let holder = with_ability(TEXT);
        let mut game = place(Vec::new(), holder, card, you, plain().bench(guard)).build();
        if playable(&mut game) {
            game.play(CARD);
            while game.waiting().1 != DecisionKind::MainAction {
                let id = offered(&mut game)[0];
                pick(&mut game, id);
            }
        }
        game.ids(YOU, Zone::Deck)
    };
    assert_eq!(game(BACK, PLAIN), [SUPPORTER]);
    assert!(game(BACK, HOLDER).is_empty());
    assert_eq!(game(POKEMON_BACK, HOLDER), [FIRE]);
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のトラッシュからサポートを1枚選び、相手の手札にもどす。"
)]
fn a_supporter_returns_to_the_opponents_hand() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のトラッシュからサポートを1枚選び、相手の手札にもどす。";
    let opponent = plain().discard([SUPPORTER, ITEM]);
    let mut game = evolve_into(TEXT, Side::new(), opponent);
    use_ability(&mut game);
    assert_eq!(offered(&mut game), [SUPPORTER]);
    must_pick(&mut game, SUPPORTER);
    main_phase(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [SUPPORTER]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ITEM]);
}

/// 相手のバトルポケモンを倒して、2 番目の位置の、特性を持つサイドをとった場面。
fn lucky(text: &str, coins: &[CoinFace], benched: usize) -> Game {
    let bench = vec![LEAF; benched];
    let you = bench.into_iter().fold(plain(), Side::bench);
    let opponent = Side::new().active(pokemon(PLAIN).counters(25)).bench(PLAIN);
    let scenario = place(
        Vec::new(),
        with_ability(text),
        no_card(),
        Side::new(),
        opponent,
    );
    let you = you.prizes([FIRE, HOLDER, FIRE, FIRE, FIRE, FIRE]);
    let mut game = scenario.you(you).coins(coins.iter().copied()).build();
    game.use_attack(0);
    game.take_prize(1);
    game
}

/// 使わなければ手札に加え、ベンチに空きが無ければ使えない（上級ガイド G51）。
#[effect_test(
    "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出す。その後、コインを1回投げオモテなら、さらにサイドを1枚とる。"
)]
fn the_taken_prize_goes_to_the_bench() {
    const TEXT: &str = "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出す。その後、コインを1回投げオモテなら、さらにサイドを1枚とる。";
    for (coin, prizes) in [(Heads, 4), (Tails, 5)] {
        let mut game = lucky(TEXT, &[coin], 4);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        use_ability(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(bench_ids(&game, YOU).last(), Some(&HOLDER));
        assert_eq!(count(&game, YOU, Zone::Prizes), prizes);
        assert!(!game.ids(YOU, Zone::Hand).contains(&HOLDER));
        assert_eq!(game.coins_left(), 0);
    }
    let mut kept = lucky(TEXT, &[Heads], 0);
    kept.done();
    finish_knock_outs(&mut kept);
    assert_eq!(kept.ids(YOU, Zone::Hand), [HOLDER]);
    let mut full = lucky(TEXT, &[Heads], 5);
    finish_knock_outs(&mut full);
    assert_eq!(full.ids(YOU, Zone::Hand), [HOLDER]);
    assert_eq!(full.coins_left(), 1);
}

/// ワザを使った相手のバトルポケモンと、エネルギーの数を比べる（公式 Q&A のバリヤード）。
#[effect_test(
    "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、このポケモンは、相手のポケモンからワザのダメージを受けない。"
)]
fn matching_energies_prevent_the_damage() {
    const TEXT: &str = "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、このポケモンは、相手のポケモンからワザのダメージを受けない。";
    for (own, theirs, damage) in [(1, 1, 0), (0, 0, 0), (1, 0, 10), (0, 2, 10)] {
        let you = Side::new().active(pokemon(PLAIN).energies(vec![FIRE; own]));
        let guard = pokemon(HOLDER).energies(vec![GRASS; theirs]);
        let opponent = Side::new().active(guard);
        let mut game = fight(with_ability(TEXT), NO_COINS, you, opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。自分の山札を上から5枚トラッシュする。"
)]
fn evolving_always_mills_the_own_deck() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。自分の山札を上から5枚トラッシュする。";
    let mut game = evolve_into(TEXT, Side::new().deck([FIRE; 7]), plain());
    main_phase(&mut game);
    assert_eq!(count(&game, YOU, Zone::Discard), 5);
    assert_eq!(ability_offered(&mut game), None);
}

/// 選ばなければ、このポケモンは場に残る（公式 Q&A のメタモン）。
#[effect_test(
    "このポケモンがバトル場にいるなら、最初の自分の番にだけ1回使える。自分の山札からたねポケモン（「メタモン」をのぞく）を1枚選ぶ。その後、このポケモンと、ついているすべてのカードをトラッシュし、このポケモンがいた場所に、選んだポケモンを出す。そして山札を切る。"
)]
fn a_basic_pokemon_takes_the_place_on_the_first_turn() {
    const TEXT: &str = "このポケモンがバトル場にいるなら、最初の自分の番にだけ1回使える。自分の山札からたねポケモン（「メタモン」をのぞく）を1枚選ぶ。その後、このポケモンと、ついているすべてのカードをトラッシュし、このポケモンがいた場所に、選んだポケモンを出す。そして山札を切る。";
    let game = |turn, benched| {
        let mut holder = with_ability(TEXT);
        holder.name = "メタモン".to_owned();
        let changing = pokemon(HOLDER).energies([GRASS]);
        let you = if benched {
            plain().bench(changing)
        } else {
            Side::new().active(changing)
        };
        let you = you.deck([LEAF, HOLDER, STAGE1, FIRE]);
        place(Vec::new(), holder, no_card(), you, plain())
            .turn(turn)
            .build()
    };
    let mut changed = game(1, false);
    use_ability(&mut changed);
    assert_eq!(offered(&mut changed), [LEAF]);
    pick(&mut changed, LEAF);
    main_phase(&mut changed);
    assert_eq!(active_id(&changed, YOU), LEAF);
    assert_eq!(attached(&changed, YOU), [0]);
    assert_eq!(sorted_ids(&changed, YOU, Zone::Discard), [HOLDER, GRASS]);
    let mut kept = game(1, false);
    use_ability(&mut kept);
    kept.done();
    main_phase(&mut kept);
    assert_eq!(active_id(&kept, YOU), HOLDER);
    assert_eq!(ability_offered(&mut game(3, false)), None);
    assert_eq!(ability_offered(&mut game(1, true)), None);
}

#[effect_test(
    "自分の番に1回使える。ベンチにいるこのポケモンを、バトルポケモンと入れ替える。または、バトル場にいるこのポケモンを、ベンチポケモンと入れ替える。"
)]
fn this_pokemon_comes_and_goes() {
    const TEXT: &str = "自分の番に1回使える。ベンチにいるこのポケモンを、バトルポケモンと入れ替える。または、バトル場にいるこのポケモンを、ベンチポケモンと入れ替える。";
    let game = |active: CardId, bench: &[CardId]| {
        let you = Side::new().active(active);
        let you = bench.iter().fold(you, |you, &id| you.bench(id));
        fight(with_ability(TEXT), NO_COINS, you, plain())
    };
    let mut comes = game(PLAIN, &[LEAF, HOLDER]);
    use_ability(&mut comes);
    main_phase(&mut comes);
    assert_eq!(active_id(&comes, YOU), HOLDER);
    assert_eq!(ability_offered(&mut comes), None);
    let mut goes = game(HOLDER, &[LEAF, EX]);
    use_ability(&mut goes);
    must_pick(&mut goes, EX);
    main_phase(&mut goes);
    assert_eq!(active_id(&goes, YOU), EX);
    assert_eq!(ability_offered(&mut game(HOLDER, &[])), None);
}

// --- トレーナーズ ---

/// つけ替えなくてもよい。このカードをつけているポケモンがきぜつしたときは、つけ替えない。
#[effect_test(
    "自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、そのポケモンについている基本エネルギーを1枚選び、このカードをつけているポケモンにつけ替えてよい。"
)]
fn an_energy_of_the_knocked_out_active_moves_to_the_holder() {
    const TEXT: &str = "自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、そのポケモンについている基本エネルギーを1枚選び、このカードをつけているポケモンにつけ替えてよい。";
    let game = |on_active: bool| {
        let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
        let active = pokemon(PLAIN).counters(25).energies([GRASS, SPECIAL]);
        let bench = pokemon(LEAF);
        let (active, bench) = if on_active {
            (active.tools([CARD]), bench)
        } else {
            (active, bench.tools([CARD]))
        };
        let you = Side::new().active(active).bench(bench).deck([FIRE; 3]);
        let mut game = place(Vec::new(), holder(), card, you, plain()).build();
        game.end_turn();
        game.use_attack(0);
        game
    };
    let mut moved = game(false);
    moved.yes();
    assert_eq!(offered(&mut moved), [GRASS]);
    must_pick(&mut moved, GRASS);
    finish_knock_outs(&mut moved);
    assert_eq!(attached(&moved, YOU), [1]);
    let mut kept = game(false);
    kept.no();
    finish_knock_outs(&mut kept);
    assert_eq!(attached(&kept, YOU), [0]);
    let mut itself = game(true);
    finish_knock_outs(&mut itself);
    assert_eq!(attached(&itself, YOU), [0]);
}

/// 山札が 1 枚も無ければ使えない（公式 Q&A のテーブルシティ）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。オモテなら、自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn heads_search_a_pokemon_once_each_turn() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。オモテなら、自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = || plain().deck([LEAF, FIRE]);
    let mut heads = under(TEXT, holder(), &[Heads], you());
    heads.apply(Choice::UseStadium);
    assert_eq!(offered(&mut heads), [LEAF]);
    pick(&mut heads, LEAF);
    main_phase(&mut heads);
    assert_eq!(heads.ids(YOU, Zone::Hand), [LEAF]);
    assert!(!heads.offers(Choice::UseStadium));
    let mut tails = under(TEXT, holder(), &[Tails], you());
    tails.apply(Choice::UseStadium);
    main_phase(&mut tails);
    assert_eq!(count(&tails, YOU, Zone::Hand), 0);
    assert!(!under(TEXT, holder(), &[Heads], plain()).offers(Choice::UseStadium));
}

/// 山札かベンチポケモンが無ければ使えない（公式 Q&A のガッツのつるはし）。
#[effect_test(
    "自分の山札を上から1枚オモテにして、そのカードが闘エネルギーなら、自分のベンチポケモンにつける。闘エネルギーでないなら、相手に見せて、手札に加える。"
)]
fn the_top_card_is_attached_or_kept() {
    const TEXT: &str = "自分の山札を上から1枚オモテにして、そのカードが闘エネルギーなら、自分のベンチポケモンにつける。闘エネルギーでないなら、相手に見せて、手札に加える。";
    let game = |top: Option<CardId>, bench: Option<CardId>| {
        let you = plain().deck(top);
        let you = bench.into_iter().fold(you, Side::bench);
        use_card(TrainerKind::Item, TEXT, you, plain())
    };
    let mut attaches = game(Some(FIGHTING), Some(EX));
    attaches.play(CARD);
    must_pick(&mut attaches, EX);
    main_phase(&mut attaches);
    assert_eq!(attached(&attaches, YOU), [0, 1]);
    for top in [FIRE, SPECIAL, LEAF] {
        let mut keeps = game(Some(top), Some(EX));
        play(&mut keeps);
        main_phase(&mut keeps);
        assert_eq!(keeps.ids(YOU, Zone::Hand), [top]);
    }
    assert!(!playable(&mut game(None, Some(EX))));
    assert!(!playable(&mut game(Some(FIGHTING), None)));
}

/// 選ばなければ、このカードはトラッシュする（公式 Q&A のヒスイのヘビーボール）。
#[effect_test(
    "ウラになっている自分のサイドのオモテをすべて見る。その中からたねポケモンを1枚選び、相手に見せて、この「ヒスイのヘビーボール」と入れ替えて、手札に加える。見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。"
)]
fn a_basic_pokemon_is_swapped_out_of_the_prizes() {
    const TEXT: &str = "ウラになっている自分のサイドのオモテをすべて見る。その中からたねポケモンを1枚選び、相手に見せて、この「ヒスイのヘビーボール」と入れ替えて、手札に加える。見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。";
    let game = || {
        let card = named_trainer(TrainerKind::Item, "ヒスイのヘビーボール", TEXT);
        let scenario = place(Vec::new(), holder(), card, Side::new(), plain());
        let you = plain().hand([CARD]).prizes([FIRE, STAGE1, LEAF, FIRE]);
        let mut game = scenario.you(you).build();
        game.play(CARD);
        assert_eq!(offered(&mut game), [LEAF]);
        game
    };
    let mut swapped = game();
    pick(&mut swapped, LEAF);
    main_phase(&mut swapped);
    assert_eq!(swapped.ids(YOU, Zone::Hand), [LEAF]);
    let prizes = sorted_ids(&swapped, YOU, Zone::Prizes);
    assert_eq!(prizes, [STAGE1, CARD, FIRE, FIRE]);
    assert_eq!(count(&swapped, YOU, Zone::Discard), 0);
    for viewer in [YOU, OPPONENT] {
        let view = swapped.state().observe(viewer);
        assert!(view.player(YOU).prizes().face_up().is_empty());
    }
    let mut declined = game();
    declined.done();
    main_phase(&mut declined);
    assert_eq!(count(&declined, YOU, Zone::Hand), 0);
    assert_eq!(declined.ids(YOU, Zone::Discard), [CARD]);
    let prizes = sorted_ids(&declined, YOU, Zone::Prizes);
    assert_eq!(prizes, [STAGE1, FIRE, FIRE, LEAF]);
}

/// どちらか一方だけでもよい（公式 Q&A のクララ）。
#[effect_test(
    "自分のトラッシュからポケモンを2枚までと、基本エネルギーを2枚まで選び、相手に見せて、手札に加える。（ポケモンまたは基本エネルギーのどちらかだけでもよい。）"
)]
fn pokemon_and_basic_energies_return_together() {
    const TEXT: &str = "自分のトラッシュからポケモンを2枚までと、基本エネルギーを2枚まで選び、相手に見せて、手札に加える。（ポケモンまたは基本エネルギーのどちらかだけでもよい。）";
    let game = || {
        let you = plain().discard([LEAF, STAGE1, EX, FIRE, GRASS, SPECIAL]);
        let mut game = use_card(TrainerKind::Supporter, TEXT, you, plain());
        game.play(CARD);
        assert_eq!(offered(&mut game), [EX, STAGE1, LEAF]);
        game
    };
    let mut both = game();
    pick(&mut both, STAGE1);
    pick(&mut both, LEAF);
    assert_eq!(offered(&mut both), [FIRE, GRASS]);
    pick(&mut both, FIRE);
    pick(&mut both, GRASS);
    main_phase(&mut both);
    let hand = sorted_ids(&both, YOU, Zone::Hand);
    assert_eq!(hand, [STAGE1, FIRE, GRASS, LEAF]);
    let mut energy = game();
    energy.done();
    pick(&mut energy, GRASS);
    energy.done();
    main_phase(&mut energy);
    assert_eq!(energy.ids(YOU, Zone::Hand), [GRASS]);
}

#[effect_test(
    "自分の手札を数えたあと、すべて山札にもどして切る。その後、もどした枚数より1枚多くなるように、山札を引く。"
)]
fn one_more_card_than_returned_is_drawn() {
    const TEXT: &str = "自分の手札を数えたあと、すべて山札にもどして切る。その後、もどした枚数より1枚多くなるように、山札を引く。";
    let you = plain().hand([GRASS, GRASS]).deck([FIRE; 4]);
    let mut game = use_card(TrainerKind::Supporter, TEXT, you, plain());
    play(&mut game);
    assert_eq!(count(&game, YOU, Zone::Hand), 3);
    assert_eq!(count(&game, YOU, Zone::Deck), 3);
}

#[effect_test(
    "おたがいのたねポケモン（闘ポケモンをのぞく）全員のにげるためのエネルギーは、それぞれ1個ぶん多くなる。"
)]
fn basic_pokemon_of_other_types_retreat_for_more() {
    const TEXT: &str = "おたがいのたねポケモン（闘ポケモンをのぞく）全員のにげるためのエネルギーは、それぞれ1個ぶん多くなる。";
    let mut fighting = holder();
    fighting.pokemon_type = EnergyType::Fighting;
    for (id, cost) in [(PLAIN, 2), (STAGE1, 1), (HOLDER, 1)] {
        let game = under(TEXT, fighting.clone(), NO_COINS, Side::new().active(id));
        let own = stats(&game, YOU).retreat_cost();
        assert_eq!(own, Some(RetreatCost(cost)));
        let theirs = stats(&game, OPPONENT).retreat_cost();
        assert_eq!(theirs, Some(RetreatCost(2)));
    }
}

/// おたがいの番に働く。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをたねポケモン（水ポケモンをのぞく）につけるたび、そのポケモンにダメカンを2個のせる。"
)]
fn attaching_an_energy_hurts_basic_pokemon() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをたねポケモン（水ポケモンをのぞく）につけるたび、そのポケモンにダメカンを2個のせる。";
    let mut water = holder();
    water.pokemon_type = EnergyType::Water;
    for (id, placed) in [(PLAIN, 2), (STAGE1, 0), (HOLDER, 0)] {
        let you = Side::new().active(id).hand([GRASS]);
        let mut game = under(TEXT, water.clone(), NO_COINS, you);
        let to = game.active(YOU).card();
        attach(&mut game, YOU, GRASS, to);
        assert_eq!(counters(&game, YOU), placed);
        game.end_turn();
        let to = game.active(OPPONENT).card();
        game.decision();
        attach(&mut game, OPPONENT, FIRE, to);
        assert_eq!(counters(&game, OPPONENT), 2);
    }
}

/// 山札が無くても使える（公式 Q&A のナナミの手助け）。見たサイドは、相手には見せない。
#[effect_test(
    "自分の山札を2枚引く。ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。"
)]
fn two_cards_are_drawn_and_the_prizes_are_seen() {
    const TEXT: &str =
        "自分の山札を2枚引く。ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。";
    for (deck, drawn) in [(3, 2), (0, 0)] {
        let you = plain().deck(vec![GRASS; deck]);
        let mut game = use_card(TrainerKind::Supporter, TEXT, you, plain());
        play(&mut game);
        main_phase(&mut game);
        assert_eq!(count(&game, YOU, Zone::Hand), drawn);
        for viewer in [YOU, OPPONENT] {
            let view = game.state().observe(viewer);
            assert!(view.player(YOU).prizes().face_up().is_empty());
        }
    }
}

#[effect_test(
    "自分の山札を上から5枚見て、その中からカードを好きなだけ選び、トラッシュする。残りのカードは好きな順番に入れ替えて、山札の上にもどす。"
)]
fn cards_from_the_top_are_discarded_and_the_rest_reordered() {
    const TEXT: &str = "自分の山札を上から5枚見て、その中からカードを好きなだけ選び、トラッシュする。残りのカードは好きな順番に入れ替えて、山札の上にもどす。";
    let you = plain().deck([LEAF, EX, FIRE, GRASS, PLAIN, WATER]);
    let mut game = use_card(TrainerKind::Supporter, TEXT, you, plain());
    game.play(CARD);
    pick(&mut game, LEAF);
    pick(&mut game, EX);
    game.done();
    for id in [PLAIN, FIRE, GRASS] {
        must_pick(&mut game, id);
    }
    main_phase(&mut game);
    assert_eq!(sorted_ids(&game, YOU, Zone::Discard), [EX, CARD, LEAF]);
    // あとに選んだカードが上になる。
    assert_eq!(game.ids(YOU, Zone::Deck), [GRASS, FIRE, PLAIN, WATER]);
}
