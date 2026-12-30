//! 進化のしかたと退化のしかたを決めるカード（#344）。

use super::sun_moon::{
    active_id, attacker, bench_ids, can_play, gifted, gx, lost, me, renamed_scene, trainer_scene,
};
use super::*;

/// `name` から進化する、`stage` の `energy_type` のポケモン。
fn next(id: CardId, name: &str, from: &str, stage: Stage, energy_type: EnergyType) -> Pokemon {
    let mut pokemon = evolution(id, name, stage, from);
    pokemon.pokemon_type = energy_type;
    pokemon
}

/// `id` の手札のカードで、`target` を進化させる選択。
fn evolving(game: &Game, player: PlayerId, id: CardId, target: CardIdx) -> Choice {
    let card = game.in_hand(player, id);
    Choice::Evolve { card, target }
}

/// 番のプレイヤーが、手札の `id` でバトルポケモンを進化させる。
fn evolve_active(game: &mut Game, id: CardId) {
    let player = game.decision().player();
    let choice = evolving(game, player, id, game.active(player).card());
    game.apply(choice);
    game.decision();
}

/// 自分のバトルポケモンを、番をまたいで [`STAGE1`]、[`STAGE2`] に進化させ終えた、自分の番。
fn grown_to_stage2(game: &mut Game) {
    evolve_active(game, STAGE1);
    game.end_turn();
    game.end_turn();
    evolve_active(game, STAGE2);
}

// --- ワザ ---

#[effect_test(
    "コインを1回投げオモテなら、このポケモンから進化するカードを、自分のトラッシュから1枚選び、このポケモンにのせて進化させる。"
)]
fn a_pokemon_evolves_from_the_discard_pile() {
    const TEXT: &str = "コインを1回投げオモテなら、このポケモンから進化するカードを、自分のトラッシュから1枚選び、このポケモンにのせて進化させる。";
    let after = next(
        FIRST,
        "しんかさき",
        "ためすポケモン",
        Stage::Stage1,
        EnergyType::Water,
    );
    let scene = |coin| {
        let you = me().discard([STAGE1, FIRST, FIRE]);
        let more = vec![CardData::Pokemon(after.clone())];
        let scene = place(more, with_text(None, TEXT), no_card(), you, plain());
        scene.coins([coin]).build()
    };
    let mut game = scene(Heads);
    game.use_attack(0);
    must_pick(&mut game, FIRST);
    game.decision();
    assert_eq!(active_id(&game, YOU), FIRST);
    assert_eq!(game.active(YOU).evolved_from().len(), 1);
    assert_eq!(discard(&game, YOU), [STAGE1, FIRE]);
    let mut game = scene(Tails);
    hit(&mut game);
    assert_eq!(active_id(&game, YOU), HOLDER);
}

#[effect_test(
    "コインを1回投げオモテなら、自分の山札にある「ビビヨン」を1枚、この「コフキムシ」にのせて進化させる。そして山札を切る。"
)]
fn a_basic_pokemon_becomes_a_stage_2_pokemon() {
    const TEXT: &str = "コインを1回投げオモテなら、自分の山札にある「ビビヨン」を1枚、この「コフキムシ」にのせて進化させる。そして山札を切る。";
    let cards = |name: &str| {
        let mut user = with_text(None, TEXT);
        name.clone_into(&mut user.name);
        let butterfly = next(
            FIRST,
            "ビビヨン",
            "コフーライ",
            Stage::Stage2,
            EnergyType::Grass,
        );
        (
            user,
            vec![
                CardData::Pokemon(butterfly),
                named_card(SECOND, "コフキムシ"),
                CardData::Pokemon(evolution(THIRD, "コフーライ", Stage::Stage1, "コフキムシ")),
            ],
        )
    };
    for (name, picks, active) in [
        ("コフキムシ", &[FIRST][..], FIRST),
        ("べつのポケモン", &[], HOLDER),
    ] {
        let (user, more) = cards(name);
        let you = me().deck([FIRST, FIRE]);
        let mut game = place(more, user, no_card(), you, plain())
            .coins([Heads])
            .build();
        game.use_attack(0);
        answer(&mut game, picks);
        game.decision();
        assert_eq!(active_id(&game, YOU), active);
    }
}

#[effect_test(
    "相手の進化しているバトルポケモンから、「進化カード」をすべてはがして退化させる。はがしたカードは、相手の手札にもどす。"
)]
fn the_active_pokemon_devolves_completely() {
    const TEXT: &str = "相手の進化しているバトルポケモンから、「進化カード」をすべてはがして退化させる。はがしたカードは、相手の手札にもどす。";
    let on = plain().hand([STAGE1, STAGE2]).deck([FIRE; 6]);
    let you = me().deck([FIRE; 6]);
    let mut game = attacker(None, TEXT, you, on);
    game.end_turn();
    evolve_active(&mut game, STAGE1);
    game.end_turn();
    game.end_turn();
    evolve_active(&mut game, STAGE2);
    game.end_turn();
    hit(&mut game);
    assert_eq!(active_id(&game, OPPONENT), PLAIN);
    let mut returned = hand(&game, OPPONENT);
    returned.retain(|&id| id != FIRE);
    assert_eq!(returned, [STAGE1, STAGE2]);
}

#[effect_test(
    "相手の進化しているポケモン1匹から、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の山札にもどして切る。"
)]
fn one_evolution_card_returns_to_the_deck() {
    const TEXT: &str = "相手の進化しているポケモン1匹から、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の山札にもどして切る。";
    let on = plain().bench(STAGE1).hand([STAGE1]);
    let mut game = attacker(None, TEXT, me().deck([FIRE; 3]), on);
    game.end_turn();
    evolve_active(&mut game, STAGE1);
    game.end_turn();
    let seen = |game: &Game| {
        let zones = [Zone::Deck, Zone::Hand].map(|zone| game.ids(OPPONENT, zone));
        zones.concat().iter().filter(|&&id| id == STAGE1).count()
    };
    assert_eq!(seen(&game), 0);
    game.use_attack(0);
    // 直接場に出た [`STAGE1`] は、進化していない。
    must_pick(&mut game, STAGE1);
    game.decision();
    assert_eq!(active_id(&game, OPPONENT), PLAIN);
    assert_eq!(bench_ids(&game, OPPONENT), [STAGE1]);
    assert_eq!(seen(&game), 1);
}

/// 何匹進化させるかは選べる。
#[effect_test(
    "自分のベンチの「タマタマ」の数ぶん、自分の山札にある「アローラナッシー」または「アローラナッシーGX」を選び、ベンチの「タマタマ」それぞれにのせて進化させる。そして山札を切る。"
)]
fn every_benched_pokemon_with_the_name_evolves() {
    const TEXT: &str = "自分のベンチの「タマタマ」の数ぶん、自分の山札にある「アローラナッシー」または「アローラナッシーGX」を選び、ベンチの「タマタマ」それぞれにのせて進化させる。そして山札を切る。";
    let tree = |id, name| {
        let tree = next(id, name, "タマタマ", Stage::Stage1, EnergyType::Dragon);
        CardData::Pokemon(tree)
    };
    let more = vec![
        named_card(FIRST, "タマタマ"),
        tree(SECOND, "アローラ ナッシー"),
        tree(THIRD, "アローラ ナッシーGX"),
    ];
    let you = me().bench(FIRST).bench(FIRST).bench(LEAF);
    let you = you.deck([SECOND, THIRD, SECOND, FIRE]);
    let mut game = place(more, with_text(None, TEXT), no_card(), you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [SECOND, THIRD]);
    pick(&mut game, SECOND);
    pick(&mut game, THIRD);
    game.decision();
    assert_eq!(bench_ids(&game, YOU), sorted(vec![SECOND, THIRD, LEAF]));
}

#[effect_test(
    "自分のベンチの進化しているポケモンを好きなだけ選ぶ。その後、選んだポケモン全員の上から、それぞれ「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。"
)]
fn chosen_benched_pokemon_devolve_freely() {
    const TEXT: &str = "自分のベンチの進化しているポケモンを好きなだけ選ぶ。その後、選んだポケモン全員の上から、それぞれ「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。";
    let you = me().bench(PLAIN).bench(PLAIN).deck([FIRE; 6]);
    let you = you.hand([STAGE1, STAGE1, STAGE2]);
    let mut game = attacker(None, TEXT, you, plain());
    let evolve = |game: &mut Game, id, index| {
        let target = game.bench(YOU, index).card();
        let choice = evolving(game, YOU, id, target);
        game.apply(choice);
    };
    evolve(&mut game, STAGE1, 0);
    evolve(&mut game, STAGE1, 1);
    game.end_turn();
    game.end_turn();
    evolve(&mut game, STAGE2, 0);
    game.use_attack(0);
    assert_eq!(offered(&mut game), [STAGE1, STAGE2]);
    pick(&mut game, STAGE2);
    game.done();
    game.yes();
    game.decision();
    assert_eq!(bench_ids(&game, YOU), [PLAIN, STAGE1]);
    let mut returned = hand(&game, YOU);
    returned.retain(|&id| id != FIRE);
    assert_eq!(returned, [STAGE1, STAGE2]);
}

// --- 特性 ---

const ENERGY_EVOLUTION: &str = "自分の番に、自分の手札から基本エネルギーをこのポケモンにつけたとき、1回使える。つけたエネルギーと同じタイプの、このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。";

fn many_ways(you: Side) -> Game {
    let kinds = [
        (FIRST, EnergyType::Water),
        (SECOND, EnergyType::Fire),
        (THIRD, EnergyType::Fire),
    ];
    let mut more = Vec::new();
    for (id, energy_type) in kinds {
        let from = if id == THIRD {
            "ふつうのポケモン"
        } else {
            "ためすポケモン"
        };
        let after = next(id, "しんかさき", from, Stage::Stage1, energy_type);
        more.push(CardData::Pokemon(after));
    }
    place(
        more,
        with_ability(ENERGY_EVOLUTION),
        no_card(),
        you,
        plain(),
    )
    .build()
}

/// 出したばかりでも進化できる。
#[effect_test(
    "自分の番に、自分の手札から基本エネルギーをこのポケモンにつけたとき、1回使える。つけたエネルギーと同じタイプの、このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。"
)]
fn the_attached_energy_decides_the_evolution() {
    let you = || plain().deck([FIRST, SECOND, THIRD, FIRE]);
    let bench = |game: &mut Game, energy| {
        let card = game.in_hand(YOU, HOLDER);
        game.apply(Choice::PlayBasic { card });
        assert_eq!(ability_offered(game), None);
        let to = game.bench(YOU, 0).card();
        attach(game, YOU, energy, to);
    };
    for (energy, after) in [(WATER, FIRST), (FIRE, SECOND)] {
        let mut game = many_ways(you().hand([HOLDER, energy]));
        bench(&mut game, energy);
        activate(&mut game);
        assert_eq!(offered(&mut game), [after]);
        answer(&mut game, &[after]);
        main_phase(&mut game);
        assert_eq!(bench_ids(&game, YOU), [after]);
        assert_eq!(attached(&game, YOU), [0, 1]);
    }
    // 特殊エネルギーでは使えない。
    let mut game = many_ways(you().hand([HOLDER, SPECIAL]));
    bench(&mut game, SPECIAL);
    assert_eq!(ability_offered(&mut game), None);
}

/// 「イーブイ」から進化するカードで進化し、その前に回復する。
#[effect_test(
    "このポケモンは、自分の番に、「イーブイ」から進化するカードを手札から出して、このポケモンに重ねて進化できる（最初の自分の番と、このポケモンを場に出した番はのぞく）。進化する前に、このポケモンのHPを、すべて回復する。"
)]
fn a_pokemon_evolves_as_another_one_and_heals() {
    const TEXT: &str = "このポケモンは、自分の番に、「イーブイ」から進化するカードを手札から出して、このポケモンに重ねて進化できる（最初の自分の番と、このポケモンを場に出した番はのぞく）。進化する前に、このポケモンのHPを、すべて回復する。";
    let more = || {
        let after = next(
            FIRST,
            "ブースター",
            "イーブイ",
            Stage::Stage1,
            EnergyType::Fire,
        );
        vec![CardData::Pokemon(after), named_card(SECOND, "イーブイ")]
    };
    let you = || {
        let you = Side::new().active(pokemon(HOLDER).counters(9));
        you.hand([FIRST, STAGE1, HOLDER])
    };
    let mut game = place(more(), with_ability(TEXT), no_card(), you(), plain()).build();
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    let (active, new) = (game.active(YOU).card(), game.bench(YOU, 0).card());
    let refused = [
        evolving(&game, YOU, STAGE1, active),
        evolving(&game, YOU, FIRST, new),
    ];
    for choice in refused {
        assert!(!game.offers(choice));
    }
    evolve_active(&mut game, FIRST);
    assert_eq!((active_id(&game, YOU), counters(&game, YOU)), (FIRST, 0));
    // 最初の番には進化できない。
    let scene = place(more(), with_ability(TEXT), no_card(), you(), plain());
    let mut game = scene.turn(1).build();
    let choice = evolving(&game, YOU, FIRST, game.active(YOU).card());
    assert!(!game.offers(choice));
}

#[effect_test(
    "このポケモンは、自分の番に、1進化ポケモンを手札から出して、このポケモンに重ねて進化できる。（最初の自分の番と、このポケモンを場に出した番はのぞく。）"
)]
fn a_pokemon_evolves_into_any_stage_1_pokemon() {
    const TEXT: &str = "このポケモンは、自分の番に、1進化ポケモンを手札から出して、このポケモンに重ねて進化できる。（最初の自分の番と、このポケモンを場に出した番はのぞく。）";
    let you = Side::new().active(pokemon(HOLDER).counters(4));
    let you = you.hand([STAGE1, STAGE2, HOLDER]);
    let mut game = gifted(TEXT, you, plain());
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    let (active, new) = (game.active(YOU).card(), game.bench(YOU, 0).card());
    let refused = [
        evolving(&game, YOU, STAGE2, active),
        evolving(&game, YOU, STAGE1, new),
    ];
    for choice in refused {
        assert!(!game.offers(choice));
    }
    evolve_active(&mut game, STAGE1);
    // 回復はしない。
    assert_eq!((active_id(&game, YOU), counters(&game, YOU)), (STAGE1, 4));
}

#[effect_test(
    "自分の番に1回使える。自分の山札から「ワタッコ」を1枚選ぶ。その後、このポケモンと、ついているすべてのカードを、ロストゾーンに置き、このポケモンがいた場所に、選んだ「ワタッコ」を出す。そして山札を切る。"
)]
fn a_pokemon_leaves_its_place_to_another() {
    const TEXT: &str = "自分の番に1回使える。自分の山札から「ワタッコ」を1枚選ぶ。その後、このポケモンと、ついているすべてのカードを、ロストゾーンに置き、このポケモンがいた場所に、選んだ「ワタッコ」を出す。そして山札を切る。";
    let scene = |you: Side| {
        let flower = next(
            FIRST,
            "ワタッコ",
            "ためすポケモン",
            Stage::Stage2,
            EnergyType::Grass,
        );
        let more = vec![CardData::Pokemon(flower)];
        place(more, with_ability(TEXT), no_card(), you, plain()).build()
    };
    let user = || pokemon(HOLDER).energies([FIRE]).tools([TOOL]).counters(5);
    // バトル場でも、ベンチでも、その場所に出る。
    for active in [true, false] {
        let you = Side::new().deck([FIRST, GRASS]);
        let you = if active {
            you.active(user()).bench(LEAF)
        } else {
            you.active(LEAF).bench(user())
        };
        let mut game = scene(you);
        activate(&mut game);
        pick(&mut game, FIRST);
        main_phase(&mut game);
        assert_eq!(lost(&game, YOU), sorted(vec![HOLDER, FIRE, TOOL]));
        let (front, back) = if active { (FIRST, LEAF) } else { (LEAF, FIRST) };
        assert_eq!(active_id(&game, YOU), front);
        assert_eq!(bench_ids(&game, YOU), [back]);
        assert_eq!((counters(&game, YOU), on_bench(&game, YOU)), (0, vec![0]));
        assert_eq!(game.state().zones(YOU).prizes().len(), 6);
    }
    // 山札に無ければ、このポケモンは残る。
    let mut game = scene(me().deck([GRASS]));
    activate(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), HOLDER);
    // 4 枚とも見えていれば使えない。
    let mut game = scene(me().deck([GRASS]).discard([FIRST; 4]));
    assert_eq!(ability_offered(&mut game), None);
}

#[effect_test(
    "自分の番に1回使える。自分の手札にある「ヨワシGX」を1枚、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。"
)]
fn a_pokemon_is_swapped_with_a_card_in_hand() {
    const TEXT: &str = "自分の番に1回使える。自分の手札にある「ヨワシGX」を1枚、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。";
    const KEEPER: &str = "このポケモンがいるかぎり、ダメカンがのっている相手のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。";
    let scene = |on: Side| {
        let mut keeper = named(SECOND, "ふうじるポケモン", 300);
        keeper.abilities.push(ability(KEEPER));
        let fish = tagged(
            named(FIRST, "ヨワシGX", 250),
            [CardTag::Gx, CardTag::RuleBox],
        );
        let more = vec![CardData::Pokemon(fish), CardData::Pokemon(keeper)];
        let active = pokemon(HOLDER).energies([FIRE]).counters(3);
        let active = active.condition(SpecialCondition::Poisoned);
        let you = Side::new().active(active).hand([FIRST]);
        place(more, with_ability(TEXT), no_card(), you, on).build()
    };
    let mut game = scene(plain());
    activate(&mut game);
    answer(&mut game, &[FIRST]);
    main_phase(&mut game);
    assert_eq!((active_id(&game, YOU), counters(&game, YOU)), (FIRST, 3));
    assert_eq!(
        (attached(&game, YOU), hand(&game, YOU)),
        (vec![1], vec![HOLDER])
    );
    assert!(is(&game, YOU, SpecialCondition::Poisoned));
    // 手札にもどせなければ、入れ替わらない（公式 Q&A のバリヤード「かいしゅうふうじ」）。
    let mut game = scene(plain().bench(SECOND));
    if ability_offered(&mut game).is_some() {
        activate(&mut game);
        answer(&mut game, &[]);
        main_phase(&mut game);
    }
    assert_eq!(
        (active_id(&game, YOU), hand(&game, YOU)),
        (HOLDER, vec![FIRST])
    );
}

/// 進化したばかりのこのポケモンが、続けて進化できる。
#[effect_test(
    "このポケモンは、相手のバトル場に「ポケモンGX・EX」がいるなら、出したばかりでも進化できる。"
)]
fn a_new_pokemon_evolves_against_a_gx() {
    const TEXT: &str = "このポケモンは、相手のバトル場に「ポケモンGX・EX」がいるなら、出したばかりでも進化できる。";
    for (turn, foe, evolves) in [(3, FIRST, true), (3, PLAIN, false), (1, FIRST, false)] {
        let mut user = with_ability(TEXT);
        user.stage = Stage::Stage1;
        user.evolves_from = Some("ふつうのポケモン".to_owned());
        let after = next(
            SECOND,
            "しんかさき",
            "ためすポケモン",
            Stage::Stage2,
            EnergyType::Dragon,
        );
        let more = vec![gx(FIRST), CardData::Pokemon(after)];
        let you = plain().hand([HOLDER, SECOND]);
        let on = Side::new().active(foe);
        let mut game = place(more, user, no_card(), you, on).turn(turn).build();
        if turn == 1 {
            let choice = evolving(&game, YOU, HOLDER, game.active(YOU).card());
            assert!(!game.offers(choice));
            continue;
        }
        evolve_active(&mut game, HOLDER);
        let choice = evolving(&game, YOU, SECOND, game.active(YOU).card());
        assert_eq!(game.offers(choice), evolves);
    }
}

/// 出したばかりのたねポケモンも進化できる。
#[effect_test(
    "自分の番に1回使える。自分の手札にある2進化ポケモンを1枚、そのポケモンへと進化する自分の場のたねポケモンにのせて進化させる。"
)]
fn a_basic_pokemon_skips_stage_1() {
    const TEXT: &str = "自分の番に1回使える。自分の手札にある2進化ポケモンを1枚、そのポケモンへと進化する自分の場のたねポケモンにのせて進化させる。";
    let you = me().bench(LEAF).hand([PLAIN, STAGE2]);
    let mut game = gifted(TEXT, you, plain());
    assert_eq!(ability_offered(&mut game), None);
    let card = game.in_hand(YOU, PLAIN);
    game.apply(Choice::PlayBasic { card });
    activate(&mut game);
    answer(&mut game, &[STAGE2, PLAIN]);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), sorted(vec![LEAF, STAGE2]));
    assert!(hand(&game, YOU).is_empty());
}

// --- トレーナーズ ---

#[effect_test(
    "自分の場のポケモン1匹から進化する「ポケモンGX」を、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。） 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、進化させたポケモンに、自分の山札にある基本エネルギーを2枚までつける。"
)]
fn a_gx_from_the_deck_gets_energies_for_two_cards() {
    const TEXT: &str = "自分の場のポケモン1匹から進化する「ポケモンGX」を、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。） 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、進化させたポケモンに、自分の山札にある基本エネルギーを2枚までつける。";
    let scene = |turn| {
        let from = "ふつうのポケモン";
        let after = next(FIRST, "しんかさきGX", from, Stage::Stage1, EnergyType::Fire);
        let more = vec![CardData::Pokemon(tagged(
            after,
            [CardTag::Gx, CardTag::RuleBox],
        ))];
        let you = plain().hand([CARD, LEAF, ITEM]);
        let you = you.deck([STAGE1, FIRST, FIRE, GRASS, SPECIAL]);
        let scene = place(
            more,
            holder(),
            trainer(CARD.0, TrainerKind::Supporter, TEXT),
            you,
            plain(),
        );
        scene.turn(turn).build()
    };
    let mut game = scene(3);
    play(&mut game);
    game.yes();
    answer(&mut game, &[LEAF, ITEM, FIRST, FIRE, GRASS]);
    main_phase(&mut game);
    assert_eq!(
        (active_id(&game, YOU), attached(&game, YOU)),
        (FIRST, vec![2])
    );
    assert_eq!(discard(&game, YOU), sorted(vec![CARD, LEAF, ITEM]));
    let mut game = scene(3);
    play(&mut game);
    game.no();
    answer(&mut game, &[FIRST]);
    main_phase(&mut game);
    assert_eq!(
        (active_id(&game, YOU), attached(&game, YOU)),
        (FIRST, vec![0])
    );
    assert_eq!(hand(&game, YOU), sorted(vec![LEAF, ITEM]));
    assert!(!can_play(&mut scene(1)));
}

/// 進化先の「ポケモンGX」がカードの一覧に無いポケモンしかいなければ使えない（公式 Q&A のレッド&グリーンとイーブイGX
/// 「かくせいDNA」）。山札に無いだけなら使える。
#[test]
fn a_gx_evolution_must_exist_to_use_the_trainer() {
    const TEXT: &str = "自分の場のポケモン1匹から進化する「ポケモンGX」を、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。） 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、進化させたポケモンに、自分の山札にある基本エネルギーを2枚までつける。";
    for (from, tags, usable) in [
        (
            "ふつうのポケモン",
            vec![CardTag::Gx, CardTag::RuleBox],
            true,
        ),
        // 「ポケモンGX」でない進化先だけがある。
        ("ふつうのポケモン", Vec::new(), false),
        // ほかのポケモンの進化先だけがある。
        ("ためすポケモン", vec![CardTag::Gx, CardTag::RuleBox], false),
    ] {
        let after = next(FIRST, "しんかさきGX", from, Stage::Stage1, EnergyType::Fire);
        let more = vec![CardData::Pokemon(tagged(after, tags))];
        let you = plain().hand([CARD]).deck([FIRE; 4]);
        let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
        let mut game = place(more, holder(), card, you, plain()).build();
        assert_eq!(can_play(&mut game), usable, "{from}");
    }
}

/// 山札からの進化では、のせない。
#[effect_test(
    "おたがいのプレイヤーが、それぞれ手札からポケモンを出して進化させるたび、そのポケモンにダメカンを3個のせる。"
)]
fn evolving_from_the_hand_places_counters() {
    const TEXT: &str = "おたがいのプレイヤーが、それぞれ手札からポケモンを出して進化させるたび、そのポケモンにダメカンを3個のせる。";
    let you = plain().hand([CARD, STAGE1]).deck([FIRE; 4]);
    let on = plain().hand([STAGE1]);
    let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let mut game = scenario(holder(), card, you, on).build();
    play(&mut game);
    for player in [YOU, OPPONENT] {
        evolve_active(&mut game, STAGE1);
        assert_eq!(counters(&game, player), 3);
        game.end_turn();
    }
}

/// 最初の番の、出したばかりの草ポケモンも進化できる。
#[effect_test("おたがいの草ポケモンは、最初の自分の番や出したばかりの番でも進化できる。")]
fn grass_pokemon_evolve_at_once() {
    const TEXT: &str = "おたがいの草ポケモンは、最初の自分の番や出したばかりの番でも進化できる。";
    let from = "はっぱポケモン";
    let after = next(FIRST, "くさのいち", from, Stage::Stage1, EnergyType::Grass);
    let you = plain().hand([CARD, LEAF, FIRST, STAGE1]);
    let kind = TrainerKind::Stadium;
    let more = vec![CardData::Pokemon(after)];
    let scene = renamed_scene("ためすカード", kind, TEXT, more, you, plain());
    let scene = scene.you(plain().hand([CARD, LEAF, FIRST, STAGE1]).prizes([FIRE; 6]));
    let mut game = scene.turn(1).build();
    let card = game.in_hand(YOU, LEAF);
    game.apply(Choice::PlayBasic { card });
    let leaf = evolving(&game, YOU, FIRST, game.bench(YOU, 0).card());
    assert!(!game.offers(leaf));
    play(&mut game);
    let other = evolving(&game, YOU, STAGE1, game.active(YOU).card());
    assert!(!game.offers(other));
    game.apply(leaf);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), [FIRST]);
}

#[effect_test(
    "自分の場に「ムウマージ」「ドンカラス」「シャンデラ」「ギルガルド」（GXをふくむ）に進化できるポケモンがいるなら、その進化カードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）"
)]
fn a_named_evolution_is_searched_for_a_new_pokemon() {
    const TEXT: &str = "自分の場に「ムウマージ」「ドンカラス」「シャンデラ」「ギルガルド」（GXをふくむ）に進化できるポケモンがいるなら、その進化カードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）";
    let stage1 =
        |id, name: &str, from: &str| next(id, name, from, Stage::Stage1, EnergyType::Darkness);
    let more = || {
        let crow_gx = stage1(FOURTH, "ドンカラスGX", "ヤミカラス");
        vec![
            named_card(FIRST, "ヤミカラス"),
            CardData::Pokemon(stage1(SECOND, "ドンカラス", "ヤミカラス")),
            CardData::Pokemon(tagged(crow_gx, [CardTag::Gx, CardTag::RuleBox])),
            named_card(CardId(63), "ムウマ"),
            named_card(CardId(64), "ランプラー"),
            named_card(CardId(65), "ニダンギル"),
            CardData::Pokemon(stage1(THIRD, "ムウマージ", "ムウマ")),
            CardData::Pokemon(stage1(CardId(60), "シャンデラ", "ランプラー")),
            CardData::Pokemon(stage1(CardId(61), "ギルガルド", "ニダンギル")),
            CardData::Pokemon(stage1(CardId(62), "ほかのしんか", "ヤミカラス")),
        ]
    };
    let scene = |active| {
        let deck = [SECOND, THIRD, FOURTH, CardId(62), STAGE1, FIRE];
        let you = Side::new().active(active).bench(PLAIN).deck(deck);
        let scene = renamed_scene("いし", TrainerKind::Item, TEXT, more(), you, plain());
        scene.turn(1).build()
    };
    for after in [SECOND, FOURTH] {
        let mut game = scene(FIRST);
        play(&mut game);
        assert_eq!(offered(&mut game), [SECOND, FOURTH]);
        answer(&mut game, &[after]);
        main_phase(&mut game);
        assert_eq!(active_id(&game, YOU), after);
    }
    assert!(!can_play(&mut scene(LEAF)));
}

#[effect_test(
    "自分の進化しているポケモンを1匹選び、そのポケモンの上から「進化カード」を好きなだけはがして退化させる。はがしたカードは、山札にもどして切る。［退化したポケモンは、その番に進化できない。］"
)]
fn a_pokemon_devolves_into_the_deck() {
    const TEXT: &str = "自分の進化しているポケモンを1匹選び、そのポケモンの上から「進化カード」を好きなだけはがして退化させる。はがしたカードは、山札にもどして切る。［退化したポケモンは、その番に進化できない。］";
    for twice in [false, true] {
        let you = plain().hand([STAGE1, STAGE2, STAGE1]).deck([FIRE; 4]);
        let mut game = trainer_scene(TrainerKind::Item, TEXT, you, plain()).build();
        assert!(!can_play(&mut game));
        grown_to_stage2(&mut game);
        play(&mut game);
        answer(&mut game, &[]);
        if twice {
            game.yes();
        } else {
            game.no();
        }
        main_phase(&mut game);
        let (left, returned) = if twice {
            (PLAIN, vec![STAGE1, STAGE2])
        } else {
            (STAGE1, vec![STAGE2])
        };
        assert_eq!(active_id(&game, YOU), left);
        let mut deck = sorted(game.ids(YOU, Zone::Deck));
        deck.retain(|&id| id != FIRE);
        assert_eq!(deck, returned);
        if twice {
            let choice = evolving(&game, YOU, STAGE1, game.active(YOU).card());
            assert!(!game.offers(choice));
        }
    }
}
