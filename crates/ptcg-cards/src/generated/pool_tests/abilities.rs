//! 特性。

use ptcg_engine::AbilityIndex;

use super::*;

/// `mine` が [`PLAIN`] などの自分のバトルポケモン、`theirs` が相手のバトルポケモンで、
/// 自分が 1 番目のワザを使ったあとの場面。
fn attacked(
    cards: Vec<CardData>,
    holder: Pokemon,
    coins: &[CoinFace],
    mine: impl Into<PokemonSpec>,
    opponent: Side,
) -> Game {
    let you = Side::new().active(mine).bench(PLAIN);
    let scenario = place(cards, holder, no_card(), you, opponent);
    let mut game = scenario.coins(coins.iter().copied()).build();
    hit(&mut game);
    game
}

fn theirs(active: impl Into<PokemonSpec>) -> Side {
    Side::new().active(active)
}

/// 残り HP が 50 の [`HOLDER`]。
fn worn() -> PokemonSpec {
    pokemon(HOLDER).counters(15)
}

fn use_ability(game: &mut Game) {
    let ability = ability_offered(game).unwrap();
    game.apply(ability);
    game.decision();
}

/// 手札の `id` を、バトルポケモンにのせて進化させる行動。
fn evolving(game: &Game, id: CardId) -> Choice {
    Choice::Evolve {
        card: game.in_hand(YOU, id),
        target: game.active(YOU).card(),
    }
}

fn play_basic(game: &mut Game, id: CardId) {
    let card = game.in_hand(YOU, id);
    game.apply(Choice::PlayBasic { card });
    game.decision();
}

/// [`PLAIN`] から進化する、確かめる特性を持つポケモン。
fn evolved_with(text: &str) -> Pokemon {
    let mut holder = with_ability(text);
    holder.stage = Stage::Stage1;
    holder.evolves_from = Some("ふつうのポケモン".to_owned());
    holder
}

fn of_type(id: CardId, name: &str, hp: u16, energy_type: EnergyType) -> Pokemon {
    let mut pokemon = named(id, name, hp);
    pokemon.pokemon_type = energy_type;
    pokemon
}

fn knocked_out_active(game: &mut Game, player: PlayerId) -> bool {
    let (waiting, kind) = game.waiting();
    waiting == player && matches!(kind, DecisionKind::NewActive { .. })
}

// --- ワザのダメージを受けるとき ---

#[effect_test(
    "このポケモンがこんらんなら、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。"
)]
fn a_confused_pokemon_may_dodge() {
    const TEXT: &str = "このポケモンがこんらんなら、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。";
    let confused = || pokemon(HOLDER).condition(SpecialCondition::Confused);
    for (active, coin, damage) in [
        (confused(), Heads, 0),
        (confused(), Tails, 10),
        (HOLDER.into(), Heads, 10),
    ] {
        let game = attacked(
            Vec::new(),
            with_ability(TEXT),
            &[coin],
            PLAIN,
            theirs(active),
        );
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

/// ベンチで受けるダメージでも投げる（公式 Q&A のチラチーノex）。
#[effect_test(
    "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。"
)]
fn heads_avoid_attack_damage() {
    const TEXT: &str = "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。";
    for (coin, damage) in [(Heads, 0), (Tails, 10)] {
        let game = attacked(
            Vec::new(),
            with_ability(TEXT),
            &[coin],
            PLAIN,
            theirs(HOLDER),
        );
        assert_eq!(counters(&game, OPPONENT), damage);
    }
    let mut holder = with_ability(TEXT);
    holder.attacks[0] = attack(
        Some((10, None)),
        "おたがいのベンチポケモン全員にも、それぞれ10ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
    );
    for (coin, damage) in [(Heads, 0), (Tails, 1)] {
        let opponent = theirs(PLAIN).bench(HOLDER);
        let you = Side::new();
        let scenario = scenario(holder.clone(), no_card(), you.active(HOLDER), opponent);
        let mut game = scenario.coins([coin]).build();
        hit(&mut game);
        assert_eq!(on_bench(&game, OPPONENT), [damage]);
    }
}

#[effect_test(
    "このポケモンに悪エネルギーがついているなら、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。"
)]
fn heads_avoid_damage_with_a_dark_energy() {
    const TEXT: &str = "このポケモンに悪エネルギーがついているなら、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。";
    for (energy, damage) in [(DARK, 0), (FIRE, 10)] {
        let active = pokemon(HOLDER).energies([energy]);
        let game = attacked(
            Vec::new(),
            with_ability(TEXT),
            &[Heads],
            PLAIN,
            theirs(active),
        );
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンが、ワザのダメージを受けてきぜつするとき、自分はコインを1回投げる。オモテなら、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。"
)]
fn heads_keep_the_pokemon_in_play() {
    const TEXT: &str = "このポケモンが、ワザのダメージを受けてきぜつするとき、自分はコインを1回投げる。オモテなら、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。";
    for (coin, stays) in [(Heads, true), (Tails, false)] {
        let mut game = attacked(
            Vec::new(),
            with_ability(TEXT),
            &[coin],
            PLAIN,
            theirs(worn()),
        );
        if stays {
            assert_eq!(counters(&game, OPPONENT), 19);
        }
        let (player, _) = game.waiting();
        assert_eq!(player == OPPONENT, stays);
    }
}

#[effect_test("このポケモンが、相手の炎または水ポケモンから受けるワザのダメージは「-30」される。")]
fn damage_from_two_types_is_reduced() {
    const TEXT: &str =
        "このポケモンが、相手の炎または水ポケモンから受けるワザのダメージは「-30」される。";
    for (attacker, damage) in [(PLAIN, 7), (LEAF, 10), (SPARK, 10)] {
        let game = attacked(
            Vec::new(),
            with_ability(TEXT),
            &[],
            attacker,
            theirs(HOLDER),
        );
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("このポケモンは、相手のポケモンから「200」以上のワザのダメージを受けない。")]
fn heavy_attack_damage_is_not_taken() {
    const TEXT: &str = "このポケモンは、相手のポケモンから「200」以上のワザのダメージを受けない。";
    for (index, damage) in [(0, 19), (1, 0)] {
        let mut holder = with_ability(TEXT);
        holder.hp = Hp(300);
        holder.attacks = [190, 200].map(|n| attack(Some((n, None)), "")).to_vec();
        let mut game = holder_game(holder, HOLDER.into(), Side::new(), theirs(HOLDER));
        game.use_attack(index);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、「ポケモンのどうぐ」がついている相手のバトルポケモンが使うワザのダメージは「-20」される。"
)]
fn an_attacker_with_a_tool_deals_less() {
    const TEXT: &str = "このポケモンがいるかぎり、「ポケモンのどうぐ」がついている相手のバトルポケモンが使うワザのダメージは「-20」される。";
    for (tools, damage) in [(vec![TOOL], 8), (vec![], 10)] {
        let attacker = pokemon(PLAIN).tools(tools);
        let opponent = theirs(PLAIN).bench(HOLDER);
        let game = attacked(Vec::new(), with_ability(TEXT), &[], attacker, opponent);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

// --- ワザのダメージを受けたとき ---

#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、このポケモンについている草エネルギーの数×3個ぶんのダメカンを、ワザを使ったポケモンにのせる。"
)]
fn each_grass_energy_hurts_the_attacker() {
    const TEXT: &str = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、このポケモンについている草エネルギーの数×3個ぶんのダメカンを、ワザを使ったポケモンにのせる。";
    let active = pokemon(HOLDER).energies([GRASS, GRASS, FIRE]);
    let game = attacked(Vec::new(), with_ability(TEXT), &[], PLAIN, theirs(active));
    assert_eq!(counters(&game, YOU), 6);
}

#[effect_test(
    "このポケモンが、相手のポケモンからワザのダメージを受けたとき、このポケモンについている鋼エネルギーの数×2個ぶんのダメカンを、ワザを使ったポケモンにのせる。"
)]
fn each_metal_energy_hurts_the_attacker_even_from_the_bench() {
    const TEXT: &str = "このポケモンが、相手のポケモンからワザのダメージを受けたとき、このポケモンについている鋼エネルギーの数×2個ぶんのダメカンを、ワザを使ったポケモンにのせる。";
    let metal = named_energy(FIRST, "基本鋼エネルギー", EnergyType::Metal);
    let mut holder = with_ability(TEXT);
    holder.attacks[0] = attack(
        Some((10, None)),
        "おたがいのベンチポケモン全員にも、それぞれ10ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
    );
    for benched in [false, true] {
        let active = pokemon(HOLDER).energies([FIRST, FIRST, FIRE]);
        let opponent = if benched {
            theirs(PLAIN).bench(active)
        } else {
            theirs(active)
        };
        let game = attacked(vec![metal.clone()], holder.clone(), &[], HOLDER, opponent);
        assert_eq!(counters(&game, YOU), 4);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、自分のバトル場の悪ポケモンが、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを1個のせる。"
)]
fn damage_to_a_dark_active_pokemon_hurts_the_attacker() {
    const TEXT: &str = "このポケモンがいるかぎり、自分のバトル場の悪ポケモンが、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを1個のせる。";
    let dark = || {
        vec![CardData::Pokemon(of_type(
            FIRST,
            "あく",
            300,
            EnergyType::Darkness,
        ))]
    };
    for (active, hurt) in [(FIRST, 1), (PLAIN, 0)] {
        let opponent = theirs(active).bench(HOLDER);
        let game = attacked(dark(), with_ability(TEXT), &[], PLAIN, opponent);
        assert_eq!(counters(&game, YOU), hurt);
    }
}

// --- きぜつしたとき ---

#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、このポケモンについている「基本雷エネルギー」を2枚まで選び、ベンチポケモン1匹につけ替える。"
)]
fn a_knocked_out_pokemon_gives_two_energies_to_the_bench() {
    const TEXT: &str = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、このポケモンについている「基本雷エネルギー」を2枚まで選び、ベンチポケモン1匹につけ替える。";
    let active = worn().energies([LIGHTNING, LIGHTNING, LIGHTNING, FIRE]);
    let opponent = theirs(active).bench(LEAF).bench(EX);
    let mut game = attacked(Vec::new(), with_ability(TEXT), &[], PLAIN, opponent);
    attach_everything(&mut game, OPPONENT, EX);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    let bench = game.state().zones(OPPONENT).bench().iter();
    let energies: Vec<usize> = bench.map(|pokemon| pokemon.energies().len()).collect();
    assert_eq!(energies, [0, 2]);
}

#[effect_test(
    "このポケモンが、相手の「ポケモンex」からワザのダメージを受けてきぜつしても、相手はサイドをとれない。"
)]
fn an_ex_takes_no_prize_for_it() {
    const TEXT: &str = "このポケモンが、相手の「ポケモンex」からワザのダメージを受けてきぜつしても、相手はサイドをとれない。";
    for (attacker, taken) in [(EX, false), (PLAIN, true)] {
        let opponent = theirs(worn()).bench(LEAF);
        let mut game = attacked(Vec::new(), with_ability(TEXT), &[], attacker, opponent);
        assert_eq!(knocked_out_active(&mut game, OPPONENT), !taken);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、自分の悪ポケモンが、相手の「ポケモンex」からワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。この特性の効果は重ならない。"
)]
fn an_ex_takes_one_prize_fewer_for_a_dark_pokemon() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の悪ポケモンが、相手の「ポケモンex」からワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。この特性の効果は重ならない。";
    let dark = || {
        let mut dark = of_type(FIRST, "あくex", 60, EnergyType::Darkness);
        dark.prizes = PrizeCount(2);
        vec![CardData::Pokemon(tagged(
            dark,
            [CardTag::Ex, CardTag::RuleBox],
        ))]
    };
    for (attacker, count) in [(EX, 1), (PLAIN, 2)] {
        let opponent = theirs(FIRST).bench(HOLDER).bench(HOLDER);
        let mut game = attacked(dark(), with_ability(TEXT), &[], attacker, opponent);
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count }));
    }
}

#[effect_test(
    "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせず、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）"
)]
fn a_knocked_out_pokemon_returns_to_the_hand() {
    const TEXT: &str = "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせず、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）";
    let opponent = theirs(worn().energies([FIRE])).bench(LEAF);
    let mut game = attacked(Vec::new(), with_ability(TEXT), &[], PLAIN, opponent);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [HOLDER]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIRE]);
}

#[effect_test(
    "自分の水ポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている「基本水エネルギー」はトラッシュせず、すべて手札にもどす。"
)]
fn energies_of_a_knocked_out_water_pokemon_return_to_the_hand() {
    const TEXT: &str = "自分の水ポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている「基本水エネルギー」はトラッシュせず、すべて手札にもどす。";
    let water = of_type(FIRST, "みず", 60, EnergyType::Water);
    for wish in [true, false] {
        let active = pokemon(FIRST).energies([WATER, WATER, FIRE]);
        let opponent = theirs(active).bench(HOLDER);
        let cards = vec![CardData::Pokemon(water.clone())];
        let mut game = attacked(cards, with_ability(TEXT), &[], PLAIN, opponent);
        assert_eq!(game.decision().player(), OPPONENT);
        if wish {
            game.yes();
        } else {
            game.no();
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
        let returned = if wish { vec![WATER; 2] } else { vec![] };
        assert_eq!(game.ids(OPPONENT, Zone::Hand), returned);
    }
}

/// 進化させたときに使わなくても、きぜつしたときに使える（公式 Q&A のフライゴン）。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手の山札を上から2枚トラッシュする。"
)]
fn the_deck_is_milled_on_evolving_and_on_a_knock_out() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手の山札を上から2枚トラッシュする。";
    let you = Side::new().active(PLAIN).bench(PLAIN).hand([HOLDER]);
    let mut game = scenario(evolved_with(TEXT), no_card(), you, plain()).build();
    let evolve = evolving(&game, HOLDER);
    game.apply(evolve);
    use_ability(&mut game);
    main_phase(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), 4);
    for wish in [true, false] {
        let you = Side::new().active(PLAIN).deck([FIRE; 5]);
        let opponent = theirs(worn()).bench(LEAF);
        let mut game = scenario(evolved_with(TEXT), no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(game.decision().player(), OPPONENT);
        if wish {
            game.yes();
        } else {
            game.no();
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
        assert_eq!(game.ids(YOU, Zone::Deck).len(), if wish { 3 } else { 5 });
    }
}

// --- 与えるダメージ ---

/// 重なる。
#[effect_test(
    "このポケモンがいるかぎり、自分の草または炎ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。"
)]
fn grass_and_fire_attacks_deal_more() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の草または炎ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。";
    for (attacker, holders, damage) in [(PLAIN, 1, 12), (LEAF, 2, 14), (SPARK, 1, 10)] {
        let you = (0..holders).fold(theirs(attacker), |side, _| side.bench(HOLDER));
        let mut game = scenario(with_ability(TEXT), no_card(), you, plain()).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、自分の炎タイプの進化ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+10」される。"
)]
fn fire_evolutions_deal_more() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の炎タイプの進化ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+10」される。";
    let mut fire = evolution(FIRST, "ほのおしんか", Stage::Stage1, "ふつうのポケモン");
    fire.pokemon_type = EnergyType::Fire;
    for (attacker, damage) in [(FIRST, 11), (STAGE1, 10), (PLAIN, 10)] {
        let cards = vec![CardData::Pokemon(fire.clone())];
        let you = theirs(attacker).bench(HOLDER);
        let mut game = place(cards, with_ability(TEXT), no_card(), you, plain()).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンがベンチにいるかぎり、自分の「ガラガラ」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
)]
fn a_named_pokemon_deals_more_with_support_from_the_bench() {
    const TEXT: &str = "このポケモンがベンチにいるかぎり、自分の「ガラガラ」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。";
    for (attacker, damage) in [(FIRST, 13), (PLAIN, 10)] {
        let cards = vec![named_card(FIRST, "ガラガラ")];
        let you = theirs(attacker).bench(HOLDER);
        let mut game = place(cards, with_ability(TEXT), no_card(), you, plain()).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンが使うワザの、相手のバトル場の特性を持つポケモンへのダメージは「+50」される。"
)]
fn a_pokemon_with_an_ability_takes_more() {
    const TEXT: &str =
        "このポケモンが使うワザの、相手のバトル場の特性を持つポケモンへのダメージは「+50」される。";
    for (target, damage) in [(GIFTED, 15), (PLAIN, 10)] {
        let game = attacked(Vec::new(), with_ability(TEXT), &[], HOLDER, theirs(target));
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "自分の番に1回使える。このポケモンにダメカンを5個のせる。その場合、この番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+120」される。"
)]
fn counters_raise_the_damage_this_turn() {
    const TEXT: &str = "自分の番に1回使える。このポケモンにダメカンを5個のせる。その場合、この番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+120」される。";
    let mut game = holder_game(with_ability(TEXT), HOLDER.into(), Side::new(), plain());
    use_ability(&mut game);
    main_phase(&mut game);
    assert_eq!(counters(&game, YOU), 5);
    assert!(ability_offered(&mut game).is_none());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 22);
    // 残り HP が 50 でも使える（公式 Q&A のオーダイル）。
    let mut game = holder_game(with_ability(TEXT), worn(), Side::new(), plain());
    assert!(ability_offered(&mut game).is_some());
}

#[effect_test(
    "自分の場に「テラスタル」のポケモンがいるなら、このポケモンが「すてみタックル」を使うためのエネルギーは、超エネルギー1個になる。"
)]
fn a_terastal_pokemon_makes_the_attack_cheaper() {
    const TEXT: &str = "自分の場に「テラスタル」のポケモンがいるなら、このポケモンが「すてみタックル」を使うためのエネルギーは、超エネルギー1個になる。";
    for (bench, usable) in [(TERA, true), (PLAIN, false)] {
        let mut holder = with_ability(TEXT);
        holder.attacks[0].name = "すてみタックル".to_owned();
        holder.attacks[0].cost = vec![EnergyType::Colorless; 3];
        let active = pokemon(HOLDER).energies([PSYCHIC]);
        let mut game = holder_game(holder, active, Side::new().bench(bench), plain());
        assert_eq!(game.offered_attacks().contains(&0), usable);
    }
}

// --- 相手の行動に合わせて働く ---

/// 何匹いても、重ならない。
#[effect_test(
    "このポケモンがいるかぎり、相手が手札からポケモンを出して進化させるたび、そのポケモンにダメカンを4個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn evolving_from_the_hand_hurts() {
    const TEXT: &str = "このポケモンがいるかぎり、相手が手札からポケモンを出して進化させるたび、そのポケモンにダメカンを4個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    let you = Side::new().active(PLAIN).hand([STAGE1]);
    let opponent = theirs(HOLDER).bench(HOLDER);
    let mut game = scenario(with_ability(TEXT), no_card(), you, opponent).build();
    let evolve = evolving(&game, STAGE1);
    game.apply(evolve);
    main_phase(&mut game);
    assert_eq!(counters(&game, YOU), 4);
}

#[effect_test(
    "このポケモンがいるかぎり、相手のどくのポケモンは、進化・退化してもどくが回復しない。"
)]
fn poison_stays_after_evolving() {
    const TEXT: &str =
        "このポケモンがいるかぎり、相手のどくのポケモンは、進化・退化してもどくが回復しない。";
    for (opponent, poisoned) in [(plain(), false), (theirs(HOLDER), true)] {
        let active = pokemon(PLAIN)
            .condition(SpecialCondition::Poisoned)
            .condition(SpecialCondition::Burned);
        let you = Side::new().active(active).hand([STAGE1]);
        let mut game = scenario(with_ability(TEXT), no_card(), you, opponent).build();
        let evolve = evolving(&game, STAGE1);
        game.apply(evolve);
        main_phase(&mut game);
        let conditions = game.active(YOU).conditions();
        assert_eq!(conditions.has(SpecialCondition::Poisoned), poisoned);
        assert!(!conditions.has(SpecialCondition::Burned));
    }
}

#[effect_test(
    "このポケモンがいるかぎり、相手のバトル場の進化ポケモンのにげるためのエネルギーは、1個ぶん多くなる。"
)]
fn active_evolutions_retreat_for_one_more() {
    const TEXT: &str = "このポケモンがいるかぎり、相手のバトル場の進化ポケモンのにげるためのエネルギーは、1個ぶん多くなる。";
    for (active, energies, possible) in [(STAGE1, 1, false), (STAGE1, 2, true), (PLAIN, 1, true)] {
        let active = pokemon(active).energies(vec![FIRE; energies]);
        let you = Side::new().active(active).bench(LEAF);
        let opponent = plain().bench(HOLDER);
        let mut game = scenario(with_ability(TEXT), no_card(), you, opponent).build();
        assert_eq!(game.offers(Choice::Retreat), possible);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、相手の場のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。"
)]
fn the_opponents_pokemon_do_not_return_to_the_hand() {
    const TEXT: &str = "このポケモンがいるかぎり、相手の場のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。";
    for (bench, stays) in [(HOLDER, true), (PLAIN, false)] {
        let mut holder = with_ability(TEXT);
        holder.attacks[0] = attack(
            Some((120, None)),
            "のぞむなら、このポケモンを手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）",
        );
        let you = Side::new().bench(PLAIN);
        let mut game = holder_game(holder, HOLDER.into(), you, plain().bench(bench));
        game.use_attack(0);
        if game.offers(Choice::Yes) {
            game.yes();
        }
        assert_eq!(knocked_out_active(&mut game, YOU), !stays);
        assert_eq!(game.ids(YOU, Zone::Hand).is_empty(), stays);
    }
}

/// 自分がエネルギーを 1 個トラッシュしてにげ、[`LEAF`] と入れ替わった場面。
fn retreated(text: &str, opponent: Side) -> Game {
    let you = Side::new()
        .active(pokemon(PLAIN).energies([FIRE]))
        .bench(LEAF);
    let mut game = scenario(with_ability(text), no_card(), you, opponent).build();
    retreat(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), LEAF);
    game
}

#[effect_test(
    "このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、そのポケモンにダメカンを2個のせる。"
)]
fn the_pokemon_that_goes_to_the_bench_is_hurt() {
    const TEXT: &str = "このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、そのポケモンにダメカンを2個のせる。";
    let game = retreated(TEXT, plain().bench(HOLDER));
    assert_eq!((counters(&game, YOU), on_bench(&game, YOU)), (0, vec![2]));
}

#[effect_test(
    "このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、新しく出てきたポケモンをやけどにする。"
)]
fn the_new_active_pokemon_is_burned() {
    const TEXT: &str = "このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、新しく出てきたポケモンをやけどにする。";
    let game = retreated(TEXT, plain().bench(HOLDER));
    assert!(game.active(YOU).conditions().has(SpecialCondition::Burned));
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、新しく出てきたポケモンをこんらんにする。"
)]
fn the_new_active_pokemon_is_confused() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、新しく出てきたポケモンをこんらんにする。";
    for (opponent, confused) in [(theirs(HOLDER), true), (plain().bench(HOLDER), false)] {
        let game = retreated(TEXT, opponent);
        let conditions = game.active(YOU).conditions();
        assert_eq!(conditions.has(SpecialCondition::Confused), confused);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。"
)]
fn attaching_from_the_hand_hurts() {
    const TEXT: &str = "このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。";
    let you = plain().hand([FIRE]);
    let mut game = scenario(with_ability(TEXT), no_card(), you, plain().bench(HOLDER)).build();
    let active = game.active(YOU).card();
    attach(&mut game, YOU, FIRE, active);
    assert_eq!(counters(&game, YOU), 2);
}

#[effect_test(
    "自分の場に「プラスル」がいるなら、はたらく。このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn attaching_hurts_with_the_partner_in_play() {
    const TEXT: &str = "自分の場に「プラスル」がいるなら、はたらく。このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    for (bench, hurt) in [(vec![HOLDER], 0), (vec![HOLDER, HOLDER, FIRST], 2)] {
        let cards = vec![named_card(FIRST, "プラスル")];
        let opponent = bench.into_iter().fold(plain(), Side::bench);
        let you = plain().hand([FIRE]);
        let mut game = place(cards, with_ability(TEXT), no_card(), you, opponent).build();
        let active = game.active(YOU).card();
        attach(&mut game, YOU, FIRE, active);
        assert_eq!(counters(&game, YOU), hurt);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、相手のたねポケモン全員に、それぞれダメカンを2個のせる。"
)]
fn a_sandstorm_hurts_the_opponents_basics() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、相手のたねポケモン全員に、それぞれダメカンを2個のせる。";
    for (opponent, hurt) in [(theirs(HOLDER), 2), (plain().bench(HOLDER), 0)] {
        let you = plain().bench(STAGE1).bench(LEAF);
        let mut game = scenario(with_ability(TEXT), no_card(), you, opponent).build();
        game.end_turn();
        if let (_, DecisionKind::CheckupBefore) = game.waiting() {
            game.done();
        }
        game.decision();
        let own = (counters(&game, YOU), on_bench(&game, YOU));
        assert_eq!(own, (hurt, vec![0, hurt]));
        assert_eq!(counters(&game, OPPONENT), 0);
    }
}

// --- 相手が出せない ---

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手は手札から「グッズ」を出して使えず、「ポケモンのどうぐ」も出してつけられない。"
)]
fn items_and_tools_are_locked() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手は手札から「グッズ」を出して使えず、「ポケモンのどうぐ」も出してつけられない。";
    for (opponent, free) in [(theirs(HOLDER), false), (plain().bench(HOLDER), true)] {
        let item = trainer(
            CARD.0,
            TrainerKind::Item,
            "自分の山札を2枚引く。その後、自分の手札が10枚以上あるなら、さらに2枚引く。",
        );
        let you = plain().hand([CARD, TOOL]).deck([FIRE; 5]);
        let mut game = scenario(with_ability(TEXT), item, you, opponent).build();
        let card = game.in_hand(YOU, CARD);
        assert_eq!(game.offers(Choice::Play { card }), free);
        let (tool, to) = (game.in_hand(YOU, TOOL), game.active(YOU).card());
        assert_eq!(game.offers(Choice::AttachTool { tool, to }), free);
    }
}

/// 進化させることも、場に出すことにふくむ（公式 Q&A のロケット団のアーボック）。
#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手は手札から特性を持つポケモン（「ロケット団のポケモン」をのぞく）を場に出せない。"
)]
fn pokemon_with_abilities_cannot_be_played() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手は手札から特性を持つポケモン（「ロケット団のポケモン」をのぞく）を場に出せない。";
    let mut rocket = named(FIRST, "ロケット団のねずみ", 60);
    rocket.abilities.push(ability(NOT_TESTED));
    let mut gifted = evolution(SECOND, "とくせいしんか", Stage::Stage1, "ふつうのポケモン");
    gifted.abilities.push(ability(NOT_TESTED));
    for (opponent, free) in [(theirs(HOLDER), false), (plain().bench(HOLDER), true)] {
        let cards = [&rocket, &gifted].map(|card| CardData::Pokemon(card.clone()));
        let you = plain().hand([GIFTED, LEAF, FIRST, SECOND, STAGE1]);
        let mut game = place(cards.to_vec(), with_ability(TEXT), no_card(), you, opponent).build();
        for (id, playable) in [(GIFTED, free), (LEAF, true), (FIRST, true)] {
            let card = game.in_hand(YOU, id);
            assert_eq!(game.offers(Choice::PlayBasic { card }), playable, "{id:?}");
        }
        for (id, playable) in [(SECOND, free), (STAGE1, true)] {
            let evolve = evolving(&game, id);
            assert_eq!(game.offers(evolve), playable, "{id:?}");
        }
    }
}

/// 「ロケット団のポケモン」の特性は、相手のベンチの 2 進化ポケモンでもなくなる。
#[effect_test(
    "このポケモンがベンチにいるかぎり、おたがいのベンチの2進化ポケモンの特性は、すべてなくなる。"
)]
fn benched_stage_two_abilities_are_negated() {
    const TEXT: &str = "このポケモンがベンチにいるかぎり、おたがいのベンチの2進化ポケモンの特性は、すべてなくなる。";
    let mut sunny = evolution(FIRST, "はれのポケモン", Stage::Stage2, "いちしんか");
    sunny.abilities.push(ability("このポケモンがいるかぎり、自分の草または炎ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。"));
    for (side, damage) in [
        (plain().bench(FIRST).bench(HOLDER), 10),
        (plain().bench(FIRST), 12),
        (theirs(HOLDER).bench(FIRST), 12),
    ] {
        let cards = vec![CardData::Pokemon(sunny.clone())];
        let mut game = place(cards, with_ability(TEXT), no_card(), side, plain()).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

// --- 自分の番に使う ---

#[effect_test(
    "このポケモンがバトル場にいるかぎり、自分の手札からエネルギーをポケモンにつけるたび、そのポケモンのHPを「90」回復する。"
)]
fn attaching_from_the_hand_heals() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、自分の手札からエネルギーをポケモンにつけるたび、そのポケモンのHPを「90」回復する。";
    for (active, bench, left) in [(HOLDER, PLAIN, 3), (PLAIN, HOLDER, 12)] {
        let you = Side::new()
            .active(pokemon(active).counters(12))
            .bench(pokemon(bench).counters(12))
            .hand([FIRE]);
        let mut game = scenario(with_ability(TEXT), no_card(), you, plain()).build();
        let to = game.bench(YOU, 0).card();
        attach(&mut game, YOU, FIRE, to);
        assert_eq!(on_bench(&game, YOU), [left]);
        assert_eq!(counters(&game, YOU), 12);
    }
}

#[effect_test(
    "このポケモンがベンチにいて、自分の場に「メガシンカex」がいるなら、自分の番に1回使える。このポケモンをバトルポケモンと入れ替える。"
)]
fn a_mega_lets_this_pokemon_switch_in() {
    const TEXT: &str = "このポケモンがベンチにいて、自分の場に「メガシンカex」がいるなら、自分の番に1回使える。このポケモンをバトルポケモンと入れ替える。";
    for (active, usable) in [(MEGA, true), (EX, false)] {
        let you = theirs(active).bench(HOLDER);
        let mut game = scenario(with_ability(TEXT), no_card(), you, plain()).build();
        assert_eq!(ability_offered(&mut game).is_some(), usable);
        if usable {
            use_ability(&mut game);
            assert_eq!(game.id_of(game.active(YOU).card()), HOLDER);
        }
    }
    let you = theirs(HOLDER).bench(MEGA);
    let mut active = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    assert!(ability_offered(&mut active).is_none());
}

#[effect_test(
    "このポケモンがベンチにいるなら、自分の番に1回使える。自分の山札を下から1枚トラッシュする。その後、このポケモンについているカードをすべてトラッシュし、このポケモンを山札の上にもどす。"
)]
fn a_benched_pokemon_jumps_onto_the_deck() {
    const TEXT: &str = "このポケモンがベンチにいるなら、自分の番に1回使える。自分の山札を下から1枚トラッシュする。その後、このポケモンについているカードをすべてトラッシュし、このポケモンを山札の上にもどす。";
    let bench = || pokemon(HOLDER).energies([FIRE]).tools([TOOL]);
    let you = plain().bench(bench()).deck([GRASS, LEAF, EX]);
    let mut game = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    use_ability(&mut game);
    main_phase(&mut game);
    assert_eq!(sorted(game.ids(YOU, Zone::Discard)), [EX, FIRE, TOOL]);
    let deck = game.state().zones(YOU).deck();
    assert_eq!(game.id_of(*deck.last().unwrap()), HOLDER);
    // 山札が無ければ使えない（公式 Q&A のカスミのコダック）。
    let you = plain().bench(bench());
    let mut empty = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    assert!(ability_offered(&mut empty).is_none());
    let you = theirs(bench()).bench(PLAIN).deck([GRASS]);
    let mut active = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    assert!(ability_offered(&mut active).is_none());
}

#[effect_test(
    "このポケモンは、「イーブイ」から進化する「ポケモンex」を手札から出して、このポケモンにのせて進化できる。（最初の自分の番や、出したばかりの番には進化できない。）"
)]
fn an_ex_evolves_from_the_named_pokemon_on_this_one() {
    const TEXT: &str = "このポケモンは、「イーブイ」から進化する「ポケモンex」を手札から出して、このポケモンにのせて進化できる。（最初の自分の番や、出したばかりの番には進化できない。）";
    let from = |id, name: &str| evolution(id, name, Stage::Stage1, "イーブイ");
    let ex = tagged(from(FIRST, "しんかex"), [CardTag::Ex, CardTag::RuleBox]);
    let cards = vec![
        CardData::Pokemon(ex),
        CardData::Pokemon(from(SECOND, "しんか")),
        named_card(THIRD, "イーブイ"),
    ];
    let you = theirs(HOLDER).hand([FIRST, SECOND]);
    let mut game = place(cards, with_ability(TEXT), no_card(), you, plain()).build();
    let (ex, other) = (evolving(&game, FIRST), evolving(&game, SECOND));
    assert!(!game.offers(other));
    game.apply(ex);
    main_phase(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), FIRST);
}

#[effect_test(
    "自分の番に1回使える。自分の山札から「基本超エネルギー」と「基本鋼エネルギー」をそれぞれ1枚まで選び、自分の超または鋼ポケモンに好きなようにつける。そして山札を切る。"
)]
fn two_types_of_energy_are_attached_from_the_deck() {
    const TEXT: &str = "自分の番に1回使える。自分の山札から「基本超エネルギー」と「基本鋼エネルギー」をそれぞれ1枚まで選び、自分の超または鋼ポケモンに好きなようにつける。そして山札を切る。";
    let metal = || vec![named_energy(FIRST, "基本鋼エネルギー", EnergyType::Metal)];
    let you = plain().bench(HOLDER).bench(STAGE1);
    let you = you.deck([PSYCHIC, FIRE, FIRST, FIRST]);
    let mut game = place(metal(), with_ability(TEXT), no_card(), you, plain()).build();
    use_ability(&mut game);
    attach_everything(&mut game, YOU, STAGE1);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 0, 2]);
    let you = plain().bench(HOLDER).deck([PSYCHIC, FIRST]);
    let mut alone = place(metal(), with_ability(TEXT), no_card(), you, plain()).build();
    assert!(ability_offered(&mut alone).is_none());
}

#[effect_test("自分の番に1回使える。自分の手札を1枚選び、山札の上のカードと入れ替える。")]
fn a_card_in_hand_is_swapped_with_the_top_of_the_deck() {
    const TEXT: &str = "自分の番に1回使える。自分の手札を1枚選び、山札の上のカードと入れ替える。";
    let game = |hand: &[CardId], deck: &[CardId]| {
        let you = Side::new().hand(hand.iter().copied());
        let you = you.deck(deck.iter().copied());
        holder_game(with_ability(TEXT), HOLDER.into(), you, plain())
    };
    let mut swap = game(&[FIRE, EX], &[LEAF, GRASS]);
    use_ability(&mut swap);
    must_pick(&mut swap, FIRE);
    main_phase(&mut swap);
    assert_eq!(sorted(swap.ids(YOU, Zone::Hand)), [EX, LEAF]);
    let deck = swap.state().zones(YOU).deck();
    assert_eq!(swap.id_of(*deck.last().unwrap()), FIRE);
    assert!(ability_offered(&mut game(&[], &[LEAF])).is_none());
    assert!(ability_offered(&mut game(&[FIRE], &[])).is_none());
}

#[effect_test(
    "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分のバトルポケモンのHPを「30」回復し、特殊状態も1つ回復する。"
)]
fn entering_heals_the_active_pokemon_and_a_condition() {
    const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分のバトルポケモンのHPを「30」回復し、特殊状態も1つ回復する。";
    let active = pokemon(PLAIN)
        .counters(5)
        .condition(SpecialCondition::Poisoned)
        .condition(SpecialCondition::Burned);
    let you = theirs(active).hand([HOLDER]);
    let mut game = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    play_basic(&mut game, HOLDER);
    use_ability(&mut game);
    game.choose_option(0);
    main_phase(&mut game);
    assert_eq!(counters(&game, YOU), 2);
    let conditions = game.active(YOU).conditions();
    let left = [SpecialCondition::Poisoned, SpecialCondition::Burned];
    assert_eq!(left.into_iter().filter(|&c| conditions.has(c)).count(), 1);
}

#[effect_test(
    "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札から「ポケモンのどうぐ」を1枚選び、このポケモンにつける。そして山札を切る。"
)]
fn entering_attaches_a_tool_from_the_deck() {
    const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札から「ポケモンのどうぐ」を1枚選び、このポケモンにつける。そして山札を切る。";
    let you = plain().hand([HOLDER]).deck([TOOL, ITEM, FIRE]);
    let mut game = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    play_basic(&mut game, HOLDER);
    use_ability(&mut game);
    assert_eq!(offered(&mut game), [TOOL]);
    pick(&mut game, TOOL);
    main_phase(&mut game);
    assert_eq!(game.bench(YOU, 0).tools().len(), 1);
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のトラッシュから「スパイクエネルギー」を2枚まで選び、このポケモンにつける。"
)]
fn evolving_attaches_named_energies_from_the_discard() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のトラッシュから「スパイクエネルギー」を2枚まで選び、このポケモンにつける。";
    let spike = vec![named_energy(
        FIRST,
        "スパイクエネルギー",
        EnergyType::Colorless,
    )];
    let you = plain().hand([HOLDER]).discard([FIRST, FIRST, FIRST, FIRE]);
    let mut game = place(spike, evolved_with(TEXT), no_card(), you, plain()).build();
    let evolve = evolving(&game, HOLDER);
    game.apply(evolve);
    use_ability(&mut game);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    pick(&mut game, FIRST);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [2]);
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札から「ヌケニン」を1枚選び、ベンチに出す。そして山札を切る。"
)]
fn evolving_calls_the_named_pokemon() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札から「ヌケニン」を1枚選び、ベンチに出す。そして山札を切る。";
    let shell = vec![named_card(FIRST, "ヌケニン")];
    let you = plain().hand([HOLDER]).deck([FIRST, LEAF]);
    let mut game = place(shell, evolved_with(TEXT), no_card(), you, plain()).build();
    let evolve = evolving(&game, HOLDER);
    game.apply(evolve);
    use_ability(&mut game);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, YOU).len(), 1);
}

#[effect_test(
    "自分の番に、自分の手札から「のんびりじゃらし」を1枚トラッシュするなら、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
)]
fn discarding_the_named_card_drags_a_pokemon_out() {
    const TEXT: &str = "自分の番に、自分の手札から「のんびりじゃらし」を1枚トラッシュするなら、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    for (hand, usable) in [(FIRST, true), (ITEM, false)] {
        let mut toy = trainer(FIRST.0, TrainerKind::Tool, NOT_TESTED);
        if let CardData::Trainer(toy) = &mut toy {
            toy.name = "のんびりじゃらし".to_owned();
        }
        let you = theirs(HOLDER).hand([hand]);
        let opponent = plain().bench(EX);
        let mut game = place(vec![toy], with_ability(TEXT), no_card(), you, opponent).build();
        assert_eq!(ability_offered(&mut game).is_some(), usable);
        if usable {
            use_ability(&mut game);
            while game.waiting() != (YOU, DecisionKind::MainAction) {
                let id = offered(&mut game)[0];
                pick(&mut game, id);
            }
            assert_eq!(game.ids(YOU, Zone::Discard), [FIRST]);
            assert_eq!(game.id_of(game.active(OPPONENT).card()), EX);
        }
    }
}

#[effect_test(
    "自分の番に何回でも使える。自分の場のポケモンについているエネルギーを1個選び、このポケモンにつけ替える。"
)]
fn energies_are_gathered_one_at_a_time() {
    const TEXT: &str = "自分の番に何回でも使える。自分の場のポケモンについているエネルギーを1個選び、このポケモンにつけ替える。";
    let you = Side::new().bench(pokemon(PLAIN).energies([FIRE, GRASS]));
    let mut game = holder_game(with_ability(TEXT), HOLDER.into(), you, plain());
    for id in [GRASS, FIRE] {
        use_ability(&mut game);
        if game.waiting() != (YOU, DecisionKind::MainAction) {
            must_pick(&mut game, id);
        }
        main_phase(&mut game);
    }
    assert_eq!(attached(&game, YOU), [2, 0]);
    assert!(ability_offered(&mut game).is_none());
}

/// ワザ「ネコにこばん」のポケモンが 2 匹いれば使える。進化して下に重なったカードのワザは数えない。
#[effect_test(
    "自分の場に、ワザ「ネコにこばん」を持つポケモンが2匹以上いるなら、自分の番に1回使える。自分の山札を2枚引く。"
)]
fn two_pokemon_with_the_attack_let_it_draw() {
    const TEXT: &str = "自分の場に、ワザ「ネコにこばん」を持つポケモンが2匹以上いるなら、自分の番に1回使える。自分の山札を2枚引く。";
    let mut cat = named(FIRST, "ニャース", 60);
    cat.attacks[0].name = "ネコにこばん".to_owned();
    let mut persian = evolution(SECOND, "ペルシアン", Stage::Stage1, "ニャース");
    persian.abilities.push(ability(TEXT));
    let cards = || {
        vec![
            CardData::Pokemon(cat.clone()),
            CardData::Pokemon(persian.clone()),
        ]
    };
    let scene = |you: Side, opponent: Side| {
        place(cards(), holder(), no_card(), you.deck([FIRE; 5]), opponent).build()
    };
    let used = |game: &mut Game| {
        let pokemon = game.active(YOU).card();
        let choice = Choice::UseAbility {
            pokemon,
            ability: AbilityIndex(0),
        };
        let offered = game.offers(choice);
        if offered {
            game.apply(choice);
            main_phase(game);
            assert_eq!(game.ids(YOU, Zone::Hand), [FIRE; 2]);
            assert!(!game.offers(choice), "番に 1 回だけ");
        }
        offered
    };
    let you = |cats: usize| {
        let side = Side::new().active(SECOND);
        (0..cats).fold(side, |side, _| side.bench(FIRST))
    };
    assert!(used(&mut scene(you(2), plain())));
    // 相手の場のポケモンは数えない。
    assert!(!used(&mut scene(you(1), plain().bench(FIRST))));

    let mut game = scene(you(2).hand([SECOND]), plain());
    let (card, target) = (game.in_hand(YOU, SECOND), game.bench(YOU, 0).card());
    game.apply(Choice::Evolve { card, target });
    main_phase(&mut game);
    assert!(!used(&mut game));
}
