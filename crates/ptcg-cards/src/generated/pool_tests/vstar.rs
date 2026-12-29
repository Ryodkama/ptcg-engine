//! ポケモン VMAX、ポケモン VSTAR と VSTAR パワー（#282）。

use super::*;

const NOTE: &str = "［対戦中、自分はVSTARパワーを1回しか使えない。］";

const SECOND_COLORLESS: CardId = CardId(54);

/// 「つよいV」。HP 200。
fn v(id: CardId) -> Pokemon {
    let mut v = tagged(named(id, "つよいV", 200), [CardTag::V, CardTag::RuleBox]);
    v.prizes = PrizeCount(2);
    v
}

/// 「つよいV」から進化する「つよいVMAX」。
fn vmax(id: CardId) -> Pokemon {
    let mut vmax = evolution(id, "つよいVMAX", Stage::VMax, "つよいV");
    vmax.prizes = PrizeCount(3);
    tagged(vmax, [CardTag::V, CardTag::VMax, CardTag::RuleBox])
}

/// 「つよいV」から進化する「つよいVSTAR」。
fn vstar(id: CardId) -> Pokemon {
    let mut vstar = evolution(id, "つよいVSTAR", Stage::VStar, "つよいV");
    vstar.prizes = PrizeCount(2);
    tagged(vstar, [CardTag::V, CardTag::VStar, CardTag::RuleBox])
}

fn v_line() -> Vec<CardData> {
    vec![
        CardData::Pokemon(v(FIRST)),
        CardData::Pokemon(vmax(SECOND)),
        CardData::Pokemon(vstar(THIRD)),
    ]
}

/// `text` のトレーナーズと、[`v_line`] を使う場面。
fn trainer_game(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Game {
    let card = trainer(CARD.0, kind, text);
    place(v_line(), holder(), card, you.hand([CARD]), opponent).build()
}

/// `ability` を持つ「封印石」。
fn seal(ability_text: &str) -> CardData {
    let mut card = trainer(
        CARD.0,
        TrainerKind::Tool,
        "このカードをつけている「ポケモンV」は、このVSTARパワーを使える。",
    );
    if let CardData::Trainer(card) = &mut card {
        card.abilities.push(ability(ability_text));
    }
    card
}

// --- 進化とサイド ---

/// 出したばかりの番は進化できず、次の番からは進化できる。ダメカンとエネルギーは引きつぐ。
#[test]
fn a_v_evolves_into_vmax_or_vstar() {
    for into in [SECOND, THIRD] {
        let you = Side::new().active(pokemon(FIRST).energies([FIRE]).counters(4));
        let you = you.hand([FIRST, into, into]).deck([FIRE; 3]);
        let mut game = place(v_line(), holder(), no_card(), you, plain()).build();
        let card = game.in_hand(YOU, FIRST);
        game.apply(Choice::PlayBasic { card });
        game.decision();
        let (card, active) = (game.in_hand(YOU, into), game.active(YOU).card());
        let benched = game.bench(YOU, 0).card();
        assert!(!game.offers(Choice::Evolve {
            card,
            target: benched
        }));
        game.apply(Choice::Evolve {
            card,
            target: active,
        });
        game.decision();
        assert_eq!(game.id_of(game.active(YOU).card()), into);
        assert_eq!(counters(&game, YOU), 4);
        assert_eq!(attached(&game, YOU), [1, 0]);
    }
}

#[test]
fn a_knocked_out_vmax_gives_three_prizes_and_a_vstar_two() {
    for (id, prizes) in [(FIRST, 2), (SECOND, 3), (THIRD, 2)] {
        let you = Side::new().active(PLAIN);
        let opponent = Side::new().active(pokemon(id).counters(29)).bench(PLAIN);
        let opponent = if id == FIRST {
            Side::new().active(pokemon(id).counters(19)).bench(PLAIN)
        } else {
            opponent
        };
        let mut game = place(v_line(), holder(), no_card(), you, opponent).build();
        game.use_attack(0);
        assert_eq!(
            game.waiting().1,
            DecisionKind::TakePrize { count: prizes },
            "{id:?}"
        );
    }
}

/// 公式 Q&A のしんかのおこう、ハイパーアロマ、ジニア：「進化ポケモン」にふくみ、「1進化ポケモン」や
/// 「たねポケモン」にはふくまない。
#[effect_test(
    "自分の山札から進化ポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn evolution_pokemon_include_vmax_and_vstar() {
    for (text, expected) in [
        (
            "自分の山札から進化ポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。",
            vec![STAGE1, SECOND, THIRD],
        ),
        (
            "自分の山札から1進化ポケモンを3枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
            vec![STAGE1],
        ),
        (
            "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。",
            vec![FIRST],
        ),
    ] {
        let you = plain().deck([STAGE1, FIRST, SECOND, THIRD, FIRE]);
        let mut game = trainer_game(TrainerKind::Item, text, you, plain());
        play(&mut game);
        assert_eq!(sorted(offered(&mut game)), sorted(expected), "{text}");
    }
}

// --- VSTAR パワー ---

/// 公式 Q&A の森の封印石：「ポケモンV」が使え、VSTAR と VMAX もふくむ。使えば、ほかの封印石のものも使えない。
#[effect_test("このカードをつけている「ポケモンV」は、このVSTARパワーを使える。")]
fn a_tool_lends_its_vstar_power_to_a_v() {
    let text = format!(
        "自分の番に使える。自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。{NOTE}"
    );
    for (user, usable) in [(PLAIN, false), (FIRST, true), (SECOND, true), (THIRD, true)] {
        let you = Side::new().active(pokemon(user).tools([CARD]));
        let you = you
            .bench(pokemon(FIRST).tools([CARD]))
            .deck([GRASS, FIRE, FIRE]);
        let mut game = place(v_line(), holder(), seal(&text), you, plain()).build();
        let choices = game.decision().choices().to_vec();
        let uses = |choices: &[Choice]| {
            let uses = choices
                .iter()
                .filter(|choice| matches!(choice, Choice::UseAbility { .. }));
            uses.count()
        };
        assert_eq!(uses(&choices), if usable { 2 } else { 1 }, "{user:?}");
        activate(&mut game);
        pick(&mut game, GRASS);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU), [GRASS]);
        let choices = game.decision().choices().to_vec();
        assert_eq!(uses(&choices), 0);
        // どうぐは残る
        assert_eq!(game.active(YOU).tools().len(), 1);
    }
}

/// 公式 Q&A の森の封印石と頂への雪道、ミカルゲ：ポケモンの特性がなくなっていても使える。
#[test]
fn the_vstar_power_of_a_tool_is_not_an_ability_of_the_pokemon() {
    let text = format!(
        "自分の番に使える。自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。{NOTE}"
    );
    let road = trainer(
        FOURTH.0,
        TrainerKind::Stadium,
        "おたがいの場の「ルールを持つポケモン」の特性は、すべてなくなる。",
    );
    let mut more = v_line();
    more.push(road);
    let you = Side::new().active(pokemon(THIRD).tools([CARD]));
    let you = you.stadium(FOURTH).deck([GRASS; 3]);
    let mut game = place(more, holder(), seal(&text), you, plain()).build();
    assert!(ability_offered(&mut game).is_some());
}

/// 特性の VSTAR パワーを使うと、ワザの VSTAR パワーも使えない。
#[test]
fn attacks_and_abilities_share_the_vstar_power() {
    let mut user = holder();
    let draw = format!("自分の番に使える。自分の手札が8枚になるように、山札を引く。{NOTE}");
    user.abilities.push(ability(&draw));
    let recoil = format!("このポケモンにも30ダメージ。{NOTE}");
    user.attacks.push(attack(Some((200, None)), &recoil));
    user.attacks.push(attack(Some((30, None)), ""));
    let you = Side::new().deck([FIRE; 4]);
    let mut game = holder_game(user, HOLDER.into(), you, plain());
    assert_eq!(game.offered_attacks(), [0, 1]);
    activate(&mut game);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU).len(), 4);
    assert_eq!(game.offered_attacks(), [1]);
    assert_eq!(ability_offered(&mut game), None);
}

// --- ワザ ---

/// [`HOLDER`] が `text` のワザを使える場面。
fn attacker(damage: Option<(u16, Option<DamageMark>)>, text: &str, you: Side, on: Side) -> Game {
    let holder = with_text(damage, text);
    place(v_line(), holder, no_card(), you, on).build()
}

fn holding(energies: impl IntoIterator<Item = CardId>) -> Side {
    Side::new().active(pokemon(HOLDER).energies(energies))
}

/// 公式 Q&A のレックウザVMAX「ダイバースト」：1 枚もトラッシュしなくてよく、両方のタイプは選べない。
#[effect_test(
    "このポケモンについている炎または雷タイプのどちらかの基本エネルギーを好きなだけトラッシュし、その枚数×80ダメージ追加。"
)]
fn energies_of_one_of_two_types_are_discarded_for_damage() {
    const TEXT: &str = "このポケモンについている炎または雷タイプのどちらかの基本エネルギーを好きなだけトラッシュし、その枚数×80ダメージ追加。";
    let game = |energies: &[CardId]| {
        let you = holding(energies.iter().copied());
        attacker(Some((20, PLUS)), TEXT, you, plain())
    };
    let mut both = game(&[FIRE, LIGHTNING, FIRE, GRASS]);
    both.use_attack(0);
    both.choose_option(0);
    assert_eq!(offered(&mut both), [FIRE, FIRE]);
    pick(&mut both, FIRE);
    pick(&mut both, FIRE);
    both.decision();
    assert_eq!(counters(&both, OPPONENT), 18);
    assert_eq!(discard(&both, YOU), [FIRE, FIRE]);

    let mut one = game(&[LIGHTNING, GRASS]);
    one.use_attack(0);
    assert_eq!(offered(&mut one), [LIGHTNING]);
    one.done();
    one.decision();
    assert_eq!(counters(&one, OPPONENT), 2);
}

#[effect_test(
    "のぞむなら、このポケモンについている炎または雷タイプのどちらかの基本エネルギーを2枚までトラッシュし、その枚数×80ダメージ追加。"
)]
fn up_to_two_energies_of_one_of_two_types_are_discarded_for_damage() {
    const TEXT: &str = "のぞむなら、このポケモンについている炎または雷タイプのどちらかの基本エネルギーを2枚までトラッシュし、その枚数×80ダメージ追加。";
    let mut game = attacker(Some((20, PLUS)), TEXT, holding([FIRE; 3]), plain());
    hit(&mut game);
    answer(&mut game, &[FIRE, FIRE]);
    assert_eq!(counters(&game, OPPONENT), 18);
    assert_eq!(attached(&game, YOU), [1]);
}

/// 公式 Q&A のマルヤクデVMAX「キョダイヒャッカ」：ダメージを与えられなければ、つけられない。
#[effect_test(
    "このポケモンについている炎エネルギーの数×40ダメージ追加。のぞむなら、ダメージを与えたあとに、自分のトラッシュから炎エネルギーを1枚選び、このポケモンにつける。"
)]
fn an_energy_is_attached_only_after_dealing_damage() {
    const TEXT: &str = "このポケモンについている炎エネルギーの数×40ダメージ追加。のぞむなら、ダメージを与えたあとに、自分のトラッシュから炎エネルギーを1枚選び、このポケモンにつける。";
    let mut immune = named(FOURTH, "うけないポケモン", 300);
    immune.abilities.push(ability(
        "このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。",
    ));
    for (target, added) in [(PLAIN, 1), (FOURTH, 0)] {
        let you = holding([FIRE, SPECIAL]).discard([FIRE, GRASS]);
        let holder = with_text(Some((40, PLUS)), TEXT);
        let more = vec![CardData::Pokemon(immune.clone())];
        let opponent = Side::new().active(target);
        let mut game = place(more, holder, no_card(), you, opponent).build();
        hit(&mut game);
        if added == 1 {
            assert_eq!(offered(&mut game), [FIRE]);
            pick(&mut game, FIRE);
        }
        game.decision();
        assert_eq!(counters(&game, OPPONENT), added * 8);
        assert_eq!(attached(&game, YOU), [2 + usize::from(added)]);
    }
}

#[effect_test(
    "この番が終わったら、もう1回自分の番を始める。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn another_turn_of_yours_follows() {
    let text = format!("この番が終わったら、もう1回自分の番を始める。{NOTE}");
    let mut holder = with_text(Some((220, None)), &text);
    holder.attacks.push(attack(Some((10, None)), ""));
    let you = Side::new().deck([GRASS, GRASS]);
    let mut game = place(Vec::new(), holder, no_card(), you.active(HOLDER), plain()).build();
    hit(&mut game);
    main_phase(&mut game);
    assert_eq!(counters(&game, OPPONENT), 22);
    assert_eq!(hand(&game, YOU), [GRASS]);
    assert_eq!(game.offered_attacks(), [1]);
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

/// 公式 Q&A のチャーレムV「ヨガループ」：きぜつしたときだけ番を続け、続けた番には使えない。
#[effect_test(
    "相手のポケモン1匹に、ダメカンを2個のせる。このワザで相手のポケモンがきぜつしたなら、この番が終わったら、もう1回自分の番を始める。前の自分の番に、自分のポケモンが「ヨガループ」を使っていたなら、このワザは使えない。"
)]
fn knocking_out_a_pokemon_gives_another_turn() {
    const TEXT: &str = "相手のポケモン1匹に、ダメカンを2個のせる。このワザで相手のポケモンがきぜつしたなら、この番が終わったら、もう1回自分の番を始める。前の自分の番に、自分のポケモンが「ヨガループ」を使っていたなら、このワザは使えない。";
    let mut holder = with_text(None, TEXT);
    holder.attacks[0].name = "ヨガループ".to_owned();
    for (before, again) in [(28, true), (27, false)] {
        let you = Side::new().active(HOLDER).deck([GRASS; 3]);
        let opponent = plain().bench(pokemon(PLAIN).counters(before));
        let mut game = place(Vec::new(), holder.clone(), no_card(), you, opponent).build();
        game.use_attack(0);
        let hurt = game.bench(OPPONENT, 0).card();
        game.choose(hurt);
        finish_knock_outs(&mut game);
        if again {
            main_phase(&mut game);
            assert_eq!(game.offered_attacks(), Vec::<u8>::new());
            game.end_turn();
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        if again {
            game.end_turn();
            main_phase(&mut game);
            assert_eq!(game.offered_attacks(), [0]);
        }
    }
}

#[effect_test(
    "のぞむなら、このポケモンについているエネルギーを2枚まで選び、トラッシュする。その場合、トラッシュした枚数×120ダメージ追加。"
)]
fn up_to_two_energies_are_discarded_for_damage() {
    const TEXT: &str = "のぞむなら、このポケモンについているエネルギーを2枚まで選び、トラッシュする。その場合、トラッシュした枚数×120ダメージ追加。";
    for count in 0..=2 {
        let you = holding([SPECIAL, FIRE, GRASS]);
        let mut game = attacker(Some((10, PLUS)), TEXT, you, plain());
        hit(&mut game);
        let picks = [SPECIAL, FIRE];
        answer(&mut game, &picks[..count]);
        assert_eq!(usize::from(counters(&game, OPPONENT)), 1 + 12 * count);
        assert_eq!(attached(&game, YOU), [3 - count]);
    }
}

#[effect_test(
    "自分の手札からエネルギーを1枚選び、自分のベンチポケモンにつける。その後、そのポケモンのHPを「120」回復する。"
)]
fn a_benched_pokemon_is_healed_after_attaching() {
    const TEXT: &str = "自分の手札からエネルギーを1枚選び、自分のベンチポケモンにつける。その後、そのポケモンのHPを「120」回復する。";
    let you = holding([]).bench(pokemon(PLAIN).counters(15));
    let you = you.hand([PLAIN, GRASS]);
    let mut game = attacker(None, TEXT, you, plain());
    hit(&mut game);
    assert_eq!(offered(&mut game), [GRASS]);
    pick(&mut game, GRASS);
    assert_eq!(offered(&mut game), [PLAIN]);
    pick(&mut game, PLAIN);
    game.decision();
    assert_eq!(on_bench(&game, YOU), [3]);
    assert_eq!(attached(&game, YOU), [0, 1]);
}

#[effect_test(
    "自分の手札から闘エネルギーを1枚選び、自分のポケモンにつける。その後、そのポケモンのHPを「120」回復する。"
)]
fn any_own_pokemon_is_healed_after_attaching() {
    const TEXT: &str = "自分の手札から闘エネルギーを1枚選び、自分のポケモンにつける。その後、そのポケモンのHPを「120」回復する。";
    let you = Side::new().active(pokemon(HOLDER).counters(5)).bench(PLAIN);
    let mut game = attacker(None, TEXT, you.hand([FIGHTING, GRASS]), plain());
    hit(&mut game);
    assert_eq!(offered(&mut game), [FIGHTING]);
    pick(&mut game, FIGHTING);
    assert_eq!(offered(&mut game), sorted(vec![HOLDER, PLAIN]));
    pick(&mut game, HOLDER);
    game.decision();
    assert_eq!(counters(&game, YOU), 0);
}

#[effect_test(
    "相手のベンチの「ポケモンV」1匹にも、60ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_benched_v_is_hit() {
    const TEXT: &str =
        "相手のベンチの「ポケモンV」1匹にも、60ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let opponent = plain().bench(PLAIN).bench(SECOND).bench(THIRD);
    let mut game = attacker(Some((100, None)), TEXT, holding([]), opponent);
    hit(&mut game);
    assert_eq!(offered(&mut game), [SECOND, THIRD]);
    pick(&mut game, THIRD);
    game.decision();
    assert_eq!(on_bench(&game, OPPONENT), [0, 0, 6]);
}

/// 公式 Q&A のバシャーモVMAX「ダイブレイズ」：エネルギーが 1 枚なら、1 匹につける。
#[effect_test(
    "自分のベンチの「れんげき」のポケモンを2匹まで選び、自分のトラッシュからエネルギーを1枚ずつつける。"
)]
fn rapid_strike_pokemon_get_an_energy_each() {
    const TEXT: &str = "自分のベンチの「れんげき」のポケモンを2匹まで選び、自分のトラッシュからエネルギーを1枚ずつつける。";
    let rapid = tagged(named(FOURTH, "れんげき", 300), [CardTag::RapidStrike]);
    let holder = with_text(None, TEXT);
    let you = holding([]).bench(FOURTH).bench(FOURTH).bench(PLAIN);
    let you = you.discard([FIRE, SPECIAL, PLAIN]);
    let more = vec![CardData::Pokemon(rapid)];
    let mut game = place(more, holder, no_card(), you, plain()).build();
    hit(&mut game);
    assert_eq!(offered(&mut game), [FOURTH, FOURTH]);
    answer(&mut game, &[FOURTH, FOURTH, SPECIAL, FIRE]);
    assert_eq!(attached(&game, YOU), [0, 1, 1, 0]);
}

#[effect_test(
    "自分のベンチの「フュージョン」のポケモンが持っているワザを1つ選び、このワザとして使う。"
)]
fn an_attack_of_a_benched_fusion_strike_pokemon_is_used() {
    const TEXT: &str =
        "自分のベンチの「フュージョン」のポケモンが持っているワザを1つ選び、このワザとして使う。";
    let fusion = tagged(named(FOURTH, "フュージョン", 300), [CardTag::FusionStrike]);
    let holder = with_text(None, TEXT);
    let you = holding([]).bench(FOURTH).bench(PLAIN);
    let more = vec![CardData::Pokemon(fusion)];
    let mut game = place(more, holder, no_card(), you, plain()).build();
    game.use_attack(0);
    let choices = game.decision().choices().to_vec();
    assert_eq!(choices.len(), 1);
    game.apply(choices[0]);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 10);
}

/// 公式 Q&A のレジドラゴVSTAR「レガシースター」：進化ポケモンのワザも選べる。
#[effect_test(
    "自分のトラッシュにあるドラゴンポケモンが持っているワザを1つ選び、このワザとして使う。"
)]
fn an_attack_of_a_dragon_pokemon_in_the_discard_pile_is_used() {
    const TEXT: &str =
        "自分のトラッシュにあるドラゴンポケモンが持っているワザを1つ選び、このワザとして使う。";
    let mut dragon = named(FOURTH, "ドラゴン", 300);
    dragon.pokemon_type = EnergyType::Dragon;
    let holder = with_text(None, TEXT);
    let you = holding([]).discard([FOURTH, PLAIN]);
    let more = vec![CardData::Pokemon(dragon)];
    let mut game = place(more, holder, no_card(), you, plain()).build();
    game.use_attack(0);
    let choices = game.decision().choices().to_vec();
    assert_eq!(choices.len(), 1);
    game.apply(choices[0]);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 10);
}

/// 盤面が変わらないので、トラッシュにある同じワザを選ぶと、同じ選択をくり返すだけになる（公式の記述なし）。
#[test]
fn the_same_attack_in_the_discard_pile_is_not_repeated() {
    const TEXT: &str =
        "自分のトラッシュにあるドラゴンポケモンが持っているワザを1つ選び、このワザとして使う。";
    let mut holder = with_text(None, TEXT);
    holder.pokemon_type = EnergyType::Dragon;
    let you = holding([]).discard([HOLDER]);
    let mut game = place(Vec::new(), holder, no_card(), you, plain()).build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&game, OPPONENT), 0);
}

#[effect_test(
    "このワザを使うためのエネルギーより、多くついている悪エネルギーの数×50ダメージ追加。追加できるダメージは悪エネルギー2個ぶんまで。"
)]
fn spare_energies_add_damage() {
    const TEXT: &str = "このワザを使うためのエネルギーより、多くついている悪エネルギーの数×50ダメージ追加。追加できるダメージは悪エネルギー2個ぶんまで。";
    let mut holder = with_text(Some((100, PLUS)), TEXT);
    holder.attacks[0].cost = vec![EnergyType::Darkness, EnergyType::Colorless];
    for (energies, damage) in [
        (vec![DARK, DARK], 100),
        (vec![DARK, DARK, DARK], 150),
        // 無色のぶんは、悪でないエネルギーでまかなう
        (vec![DARK, FIRE, DARK], 150),
        (vec![DARK, FIRE, FIRE], 100),
        (vec![DARK; 6], 200),
    ] {
        let you = holding(energies.clone());
        let mut game = place(Vec::new(), holder.clone(), no_card(), you, plain()).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT) * 10, damage, "{energies:?}");
    }
}

/// 公式 Q&A のシャワーズVMAX「ダイスタイト」：進化ポケモンもベンチに出せる。
#[effect_test(
    "自分のトラッシュから水ポケモンを1枚選び、ベンチに出す。その後、自分のトラッシュから水エネルギーを3枚まで選び、出したポケモンにつける。"
)]
fn a_pokemon_comes_back_with_energies() {
    const TEXT: &str = "自分のトラッシュから水ポケモンを1枚選び、ベンチに出す。その後、自分のトラッシュから水エネルギーを3枚まで選び、出したポケモンにつける。";
    let mut water = evolution(FOURTH, "みず", Stage::Stage1, "ふつうのポケモン");
    water.pokemon_type = EnergyType::Water;
    let game = |discard: Vec<CardId>| {
        let you = holding([]).bench(PLAIN).discard(discard);
        let holder = with_text(None, TEXT);
        let more = vec![CardData::Pokemon(water.clone())];
        place(more, holder, no_card(), you, plain()).build()
    };
    let mut found = game(vec![FOURTH, PLAIN, WATER, WATER, WATER, WATER, FIRE]);
    hit(&mut found);
    assert_eq!(offered(&mut found), [FOURTH]);
    answer(&mut found, &[FOURTH, WATER, WATER, WATER]);
    assert_eq!(attached(&found, YOU), [0, 0, 3]);

    let mut none = game(vec![PLAIN, WATER]);
    hit(&mut none);
    assert_eq!(none.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(attached(&none, YOU), [0, 0]);
}

/// 公式 Q&A のルガルガンVMAX「ダイハント」：効果を受けないポケモンも選べるが、きぜつしない。
#[effect_test("相手の場の残りHPが「60」以下のポケモンを1匹選び、きぜつさせる。")]
fn a_weakened_pokemon_is_knocked_out() {
    const TEXT: &str = "相手の場の残りHPが「60」以下のポケモンを1匹選び、きぜつさせる。";
    for (target, prize) in [(PLAIN, true), (HIDER, false)] {
        let opponent = plain()
            .bench(pokemon(PLAIN).counters(24))
            .bench(pokemon(HIDER).counters(4))
            .bench(pokemon(PLAIN).counters(23));
        let mut game = attacker(None, TEXT, holding([]), opponent);
        hit(&mut game);
        assert_eq!(offered(&mut game), sorted(vec![PLAIN, HIDER]));
        pick(&mut game, target);
        let expected = if prize {
            (YOU, DecisionKind::TakePrize { count: 1 })
        } else {
            (OPPONENT, DecisionKind::MainAction)
        };
        assert_eq!(game.waiting(), expected);
    }
}

/// 公式 Q&A のミミッキュVMAX「ダイホロウ」：4 個に足すのではなく、13 個になる。
#[effect_test(
    "ダメカン4個を、相手のポケモンに好きなようにのせる。この番、自分の手札から「アセロラの予感」を出して使っていたなら、のせるダメカンの数は13個になる。"
)]
fn more_counters_after_playing_a_supporter() {
    const TEXT: &str = "ダメカン4個を、相手のポケモンに好きなようにのせる。この番、自分の手札から「アセロラの予感」を出して使っていたなら、のせるダメカンの数は13個になる。";
    for (played, count) in [(false, 4), (true, 13)] {
        let mut card = trainer(CARD.0, TrainerKind::Supporter, "自分の山札を3枚引く。");
        if let CardData::Trainer(card) = &mut card {
            card.name = "アセロラの予感".to_owned();
        }
        let you = holding([]).hand([CARD]).deck([FIRE; 5]);
        let holder = with_text(None, TEXT);
        let mut game = place(Vec::new(), holder, card, you, plain().bench(PLAIN)).build();
        if played {
            play(&mut game);
        }
        game.use_attack(0);
        while let (_, DecisionKind::EffectChoice { .. }) = game.waiting() {
            let benched = game.bench(OPPONENT, 0).card();
            game.choose(benched);
        }
        assert_eq!(on_bench(&game, OPPONENT), [count]);
    }
}

#[effect_test(
    "次の相手の番、相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられない。"
)]
fn the_opponent_cannot_attach_tools_or_special_energies() {
    const TEXT: &str = "次の相手の番、相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられない。";
    let opponent = plain().hand([TOOL, SPECIAL, FIRE]);
    let mut game = attacker(Some((10, None)), TEXT, holding([]), opponent);
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    let to = game.active(OPPONENT).card();
    let [tool, special, fire] = [TOOL, SPECIAL, FIRE].map(|id| game.in_hand(OPPONENT, id));
    assert!(!game.offers(Choice::AttachTool { tool, to }));
    let attach = |energy| Choice::Attach { energy, to };
    assert!(!game.offers(attach(special)));
    assert!(game.offers(attach(fire)));
}

#[effect_test(
    "のぞむなら、自分の山札を上から5枚までトラッシュする。その後、トラッシュした枚数×40ダメージ追加。"
)]
fn cards_discarded_from_the_deck_add_damage() {
    const TEXT: &str = "のぞむなら、自分の山札を上から5枚までトラッシュする。その後、トラッシュした枚数×40ダメージ追加。";
    // 山札が足りなければ、トラッシュした枚数だけ足す
    for (option, discarded) in [(0, 0), (2, 2), (5, 4)] {
        let you = holding([]).deck([FIRE; 4]);
        let mut game = attacker(Some((40, PLUS)), TEXT, you, plain());
        game.use_attack(0);
        game.decision();
        game.choose_option(option);
        game.step();
        assert_eq!(counters(&game, OPPONENT), 4 + 4 * discarded);
        assert_eq!(discard(&game, YOU).len(), usize::from(discarded));
    }
}

/// 公式 Q&A のセキタンザンVMAX「キョダイフンセキ」：特殊エネルギーもつける。
#[effect_test(
    "自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、90ダメージ追加。その後、トラッシュしたエネルギーをこのポケモンにつける。"
)]
fn a_discarded_energy_adds_damage_and_is_attached() {
    const TEXT: &str = "自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、90ダメージ追加。その後、トラッシュしたエネルギーをこのポケモンにつける。";
    for (top, damage, energies) in [(SPECIAL, 21, 1), (FIRE, 21, 1), (PLAIN, 12, 0)] {
        let you = holding([]).deck([top, GRASS]);
        let mut game = attacker(Some((120, PLUS)), TEXT, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(attached(&game, YOU), [energies]);
    }
}

#[effect_test(
    "相手の「ポケモンV」全員に、それぞれ残りHPが「100」になるように、ダメカンをのせる。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn every_v_is_left_with_the_same_hp() {
    let text = format!(
        "相手の「ポケモンV」全員に、それぞれ残りHPが「100」になるように、ダメカンをのせる。{NOTE}"
    );
    let opponent = Side::new().active(FIRST).bench(PLAIN);
    let opponent = opponent.bench(pokemon(SECOND).counters(5));
    let opponent = opponent.bench(pokemon(THIRD).counters(25));
    let mut game = attacker(None, &text, holding([]), opponent);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 10);
    assert_eq!(on_bench(&game, OPPONENT), [0, 20, 25]);
}

// --- 特性 ---

/// [`HOLDER`] が特性 `text` を持つ場面。
fn ability_game(more: Vec<CardData>, text: &str, you: Side, opponent: Side) -> Game {
    let mut all = v_line();
    all.extend(more);
    place(all, with_ability(text), no_card(), you, opponent).build()
}

/// 公式 Q&A のムゲンダイナVMAX「ムゲンゾーン」：悪でないポケモンは場に出せず、働かなくなればベンチを 5 匹にする。
#[effect_test(
    "自分の場のポケモン全員が悪タイプならはたらく。自分のベンチに出せる悪ポケモンの数は8匹になり、別のタイプは場に出せない。（この特性がはたらかなくなったとき、ベンチが5匹になるまでトラッシュする。）"
)]
fn eight_benched_pokemon_of_one_type() {
    const TEXT: &str = "自分の場のポケモン全員が悪タイプならはたらく。自分のベンチに出せる悪ポケモンの数は8匹になり、別のタイプは場に出せない。（この特性がはたらかなくなったとき、ベンチが5匹になるまでトラッシュする。）";
    let mut dark = named(FOURTH, "あく", 100);
    dark.pokemon_type = EnergyType::Darkness;
    let mut holder = with_ability(TEXT);
    holder.pokemon_type = EnergyType::Darkness;
    holder.hp = Hp(50);
    let more = vec![CardData::Pokemon(dark)];
    let bench = |side: Side, id: CardId, count: usize| (0..count).fold(side, |s, _| s.bench(id));
    let you = bench(holding([]), FOURTH, 7).hand([FOURTH, FOURTH, PLAIN]);
    let you = you.deck([FIRE; 3]);
    let mut game = place(more.clone(), holder.clone(), no_card(), you, plain()).build();
    let [dark_card, plain_card] = [FOURTH, PLAIN].map(|id| game.in_hand(YOU, id));
    assert!(!game.offers(Choice::PlayBasic { card: plain_card }));
    game.apply(Choice::PlayBasic { card: dark_card });
    game.decision();
    assert_eq!(game.state().zones(YOU).bench().len(), 8);
    let rest = game.in_hand(YOU, FOURTH);
    assert!(!game.offers(Choice::PlayBasic { card: rest }));
    // 特性を持つポケモンがきぜつすると、ベンチを 5 匹にしてから新しいバトルポケモンを出す
    game.end_turn();
    game.use_attack(0);
    while game.waiting().0 == YOU || matches!(game.waiting().1, DecisionKind::TakePrize { .. }) {
        let choice = game.decision().choices()[0];
        game.apply(choice);
        if game.waiting().1 == DecisionKind::MainAction {
            break;
        }
    }
    assert_eq!(game.state().zones(YOU).bench().len(), 4);

    // 効果でも、ほかのタイプは場に出せない
    let ball = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。";
    let ball = trainer(CARD.0, TrainerKind::Item, ball);
    let you = holding([]).hand([CARD]).deck([PLAIN, FOURTH, LEAF]);
    let mut game = place(more.clone(), holder.clone(), ball, you, plain()).build();
    play(&mut game);
    assert_eq!(offered(&mut game), [FOURTH]);

    // ほかのタイプがいれば働かない
    let you = bench(holding([]), FOURTH, 4).bench(PLAIN).hand([FOURTH]);
    let mut game = place(more, holder, no_card(), you, plain()).build();
    let card = game.in_hand(YOU, FOURTH);
    assert!(!game.offers(Choice::PlayBasic { card }));
}

#[effect_test(
    "このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。"
)]
fn no_damage_from_pokemon_with_a_special_energy() {
    const TEXT: &str =
        "このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。";
    for (energy, damage) in [(SPECIAL, 0), (FIRE, 10)] {
        let you = Side::new().active(pokemon(PLAIN).energies([energy]));
        let opponent = Side::new().active(HOLDER);
        let mut game = ability_game(Vec::new(), TEXT, you, opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンは、相手の「ポケモンVMAX」（「グレイシアVMAX」をのぞく）からワザのダメージを受けない。"
)]
fn no_damage_from_vmax_except_one() {
    const TEXT: &str = "このポケモンは、相手の「ポケモンVMAX」（「グレイシアVMAX」をのぞく）からワザのダメージを受けない。";
    let mut glaceon = vmax(FOURTH);
    glaceon.name = "グレイシアVMAX".to_owned();
    for (user, damage) in [(SECOND, 0), (THIRD, 10), (FOURTH, 10)] {
        let more = vec![CardData::Pokemon(glaceon.clone())];
        let (you, opponent) = (Side::new().active(user), Side::new().active(HOLDER));
        let mut game = ability_game(more, TEXT, you, opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、自分の場にいるワザ「みんなでころがる」を持つポケモン全員は、相手の「ポケモンVMAX」からワザのダメージを受けない。"
)]
fn pokemon_with_a_named_attack_are_safe_from_vmax() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の場にいるワザ「みんなでころがる」を持つポケモン全員は、相手の「ポケモンVMAX」からワザのダメージを受けない。";
    let mut rolls = named(FOURTH, "ころがるポケモン", 300);
    rolls.attacks[0].name = "みんなでころがる".to_owned();
    for (user, target, damage) in [
        (SECOND, FOURTH, 0),
        (SECOND, PLAIN, 10),
        (PLAIN, FOURTH, 10),
    ] {
        let more = vec![CardData::Pokemon(rolls.clone())];
        let opponent = Side::new().active(target).bench(HOLDER);
        let mut game = ability_game(more, TEXT, Side::new().active(user), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "自分の場のポケモン全員が「フュージョン」のポケモンなら、はたらく。このポケモンがいるかぎり、相手の場の「ポケモンVMAX」全員の最大HPは、それぞれ「30」小さくなる。"
)]
fn vmax_have_less_hp_against_fusion_strike() {
    const TEXT: &str = "自分の場のポケモン全員が「フュージョン」のポケモンなら、はたらく。このポケモンがいるかぎり、相手の場の「ポケモンVMAX」全員の最大HPは、それぞれ「30」小さくなる。";
    let holder = tagged(with_ability(TEXT), [CardTag::FusionStrike]);
    let hp = |you: Side| {
        let opponent = Side::new().active(SECOND).bench(THIRD);
        let game = place(v_line(), holder.clone(), no_card(), you, opponent).build();
        let cards = [game.active(OPPONENT), game.bench(OPPONENT, 0)].map(|p| p.card());
        cards.map(|card| game.state().max_hp(card).unwrap().0)
    };
    assert_eq!(hp(holding([])), [270, 300]);
    assert_eq!(hp(holding([]).bench(HOLDER)), [240, 300]);
    assert_eq!(hp(holding([]).bench(PLAIN)), [300, 300]);
}

#[effect_test(
    "このポケモンがいるかぎり、自分の雷タイプのたねポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
)]
fn basics_of_a_type_deal_more_damage() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の雷タイプのたねポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。";
    let mut evolved = evolution(FOURTH, "でんきしんか", Stage::Stage1, "でんきポケモン");
    evolved.pokemon_type = EnergyType::Lightning;
    for (user, damage) in [(SPARK, 16), (FOURTH, 10), (PLAIN, 10)] {
        let you = Side::new().active(user).bench(HOLDER).bench(HOLDER);
        let more = vec![CardData::Pokemon(evolved.clone())];
        let mut game = ability_game(more, TEXT, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手は手札から「ポケモンのどうぐ」を出してつけられない。"
)]
fn an_active_pokemon_stops_tools() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手は手札から「ポケモンのどうぐ」を出してつけられない。";
    for (opponent, allowed) in [
        (Side::new().active(HOLDER), false),
        (plain().bench(HOLDER), true),
    ] {
        let mut game = ability_game(Vec::new(), TEXT, plain().hand([TOOL]), opponent);
        let (tool, to) = (game.in_hand(YOU, TOOL), game.active(YOU).card());
        assert_eq!(game.offers(Choice::AttachTool { tool, to }), allowed);
    }
}

/// 公式 Q&A のガラル デスバーン：残りHPより多くダメージを受けても、受けたダメージぶんのせる。
#[effect_test(
    "このポケモンが、バトル場で相手の「ポケモンVMAX」からワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。"
)]
fn damage_from_a_vmax_is_returned() {
    const TEXT: &str = "このポケモンが、バトル場で相手の「ポケモンVMAX」からワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。";
    for (user, returned) in [(SECOND, 10), (THIRD, 0)] {
        let opponent = Side::new()
            .active(pokemon(HOLDER).counters(15))
            .bench(PLAIN);
        let mut game = ability_game(Vec::new(), TEXT, Side::new().active(user), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, YOU), returned);
    }
}

#[effect_test(
    "自分の番に使える。自分のトラッシュから無色ポケモン（「ルールを持つポケモン」をのぞく）を2枚まで選び、ベンチに出す。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn pokemon_without_a_rule_come_back_to_the_bench() {
    let text = format!(
        "自分の番に使える。自分のトラッシュから無色ポケモン（「ルールを持つポケモン」をのぞく）を2枚まで選び、ベンチに出す。{NOTE}"
    );
    let mut colorless = named(FOURTH, "むしょく", 100);
    colorless.pokemon_type = EnergyType::Colorless;
    let mut with_rule = colorless.clone();
    with_rule.id = SECOND_COLORLESS;
    let more = || {
        let with_rule = tagged(with_rule.clone(), [CardTag::V, CardTag::RuleBox]);
        vec![
            CardData::Pokemon(colorless.clone()),
            CardData::Pokemon(with_rule),
        ]
    };
    let you = holding([]).discard([FOURTH, SECOND_COLORLESS, FOURTH, FOURTH, LEAF]);
    let mut game = ability_game(more(), &text, you, plain());
    activate(&mut game);
    assert_eq!(offered(&mut game), [FOURTH]);
    answer(&mut game, &[FOURTH, FOURTH]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 0, 0]);

    let you = holding([]).discard([SECOND_COLORLESS, LEAF]);
    let mut game = ability_game(more(), &text, you, plain());
    assert_eq!(ability_offered(&mut game), None);
}

#[effect_test(
    "自分の番に使える。自分のベンチの草ポケモン全員のHPを、それぞれ「120」回復する。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn benched_pokemon_of_a_type_are_healed() {
    let text = format!(
        "自分の番に使える。自分のベンチの草ポケモン全員のHPを、それぞれ「120」回復する。{NOTE}"
    );
    let you = holding([])
        .bench(pokemon(LEAF).counters(5))
        .bench(pokemon(PLAIN).counters(5));
    let mut game = ability_game(Vec::new(), &text, you, plain());
    activate(&mut game);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, YOU), [0, 5]);
}

/// 公式 Q&A のドラピオンVSTAR「ハザードスター」：もう同じどくとマヒなら使えない。
#[effect_test(
    "自分の番に使える。相手のバトルポケモンをどくとマヒにする。このどくでのせるダメカンの数は3個になる。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn the_opponents_active_is_badly_poisoned_and_paralyzed() {
    let text = format!(
        "自分の番に使える。相手のバトルポケモンをどくとマヒにする。このどくでのせるダメカンの数は3個になる。{NOTE}"
    );
    let mut game = ability_game(Vec::new(), &text, holding([]), plain());
    activate(&mut game);
    main_phase(&mut game);
    for condition in [SpecialCondition::Poisoned, SpecialCondition::Paralyzed] {
        assert!(is(&game, OPPONENT, condition));
    }
    game.end_turn();
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 3);
}

/// 公式 Q&A のクチートVSTAR「スターロンド」：相手のベンチにポケモンがいなくても使える。
#[effect_test(
    "このポケモンがベンチにいるなら、自分の番に使える。このポケモンを自分のバトルポケモンと入れ替える。その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn both_active_pokemon_are_switched() {
    let text = format!(
        "このポケモンがベンチにいるなら、自分の番に使える。このポケモンを自分のバトルポケモンと入れ替える。その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。{NOTE}"
    );
    for benched in [true, false] {
        let opponent = if benched { plain().bench(EX) } else { plain() };
        let mut game = ability_game(Vec::new(), &text, plain().bench(HOLDER), opponent);
        activate(&mut game);
        if benched {
            pick(&mut game, EX);
        }
        main_phase(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), HOLDER);
        let theirs = game.id_of(game.active(OPPONENT).card());
        assert_eq!(theirs, if benched { EX } else { PLAIN });
    }
    let mut active = ability_game(Vec::new(), &text, holding([]).bench(PLAIN), plain());
    assert_eq!(ability_offered(&mut active), None);
}

#[effect_test(
    "相手のサイドの残り枚数が1枚なら、自分の番に使える。相手のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、トラッシュする。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn a_benched_pokemon_is_discarded_at_the_last_prize() {
    let text = format!(
        "相手のサイドの残り枚数が1枚なら、自分の番に使える。相手のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、トラッシュする。{NOTE}"
    );
    for (left, usable) in [(1, true), (2, false)] {
        let opponent = plain().bench(pokemon(STAGE1).energies([GRASS]).tools([TOOL]));
        let cards = cards(
            with_ability(&text),
            trainer(TOOL.0, TrainerKind::Tool, NOT_TESTED),
        );
        let mut game = Scenario::new(crate::testing::db(cards))
            .turn(3)
            .you(holding([]).prizes([FIRE; 6]))
            .opponent(opponent.prizes(vec![FIRE; left]).deck([FIRE; 6]))
            .build();
        assert_eq!(ability_offered(&mut game).is_some(), usable);
        if usable {
            activate(&mut game);
            pick(&mut game, STAGE1);
            main_phase(&mut game);
            assert_eq!(attached(&game, OPPONENT), [0]);
            assert_eq!(discard(&game, OPPONENT), sorted(vec![STAGE1, GRASS, TOOL]));
        }
    }
}

#[effect_test(
    "自分の番に使える。自分の手札を好きなだけトラッシュし、その枚数ぶん、山札を引く。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn cards_in_hand_are_exchanged() {
    let text = format!(
        "自分の番に使える。自分の手札を好きなだけトラッシュし、その枚数ぶん、山札を引く。{NOTE}"
    );
    let you = holding([]).hand([PLAIN, FIRE, FIRE]).deck([GRASS; 5]);
    let mut game = ability_game(Vec::new(), &text, you, plain());
    activate(&mut game);
    answer(&mut game, &[FIRE, FIRE]);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [PLAIN, GRASS, GRASS]);

    let you = holding([]).deck([GRASS; 5]);
    let mut game = ability_game(Vec::new(), &text, you, plain());
    assert_eq!(ability_offered(&mut game), None);
}

/// 公式 Q&A の空の封印石：VSTAR と VMAX がきぜつしたときだけ多くとり、使うのはたねの「ポケモンV」。
#[effect_test(
    "自分の番に使える。この番、自分のたねポケモンの「ポケモンV」が使うワザのダメージで、相手のバトル場の「ポケモンVSTAR・VMAX」がきぜつしたなら、サイドを1枚多くとる。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn a_basic_v_takes_one_more_prize() {
    let text = format!(
        "自分の番に使える。この番、自分のたねポケモンの「ポケモンV」が使うワザのダメージで、相手のバトル場の「ポケモンVSTAR・VMAX」がきぜつしたなら、サイドを1枚多くとる。{NOTE}"
    );
    for (user, target, count) in [
        (FIRST, SECOND, 4),
        (FIRST, THIRD, 3),
        (FIRST, FIRST, 2),
        (THIRD, SECOND, 3),
    ] {
        let hp = if target == FIRST { 19 } else { 29 };
        let you = Side::new().active(pokemon(user).tools([CARD]));
        let opponent = Side::new()
            .active(pokemon(target).counters(hp))
            .bench(PLAIN);
        let mut game = place(v_line(), holder(), seal(&text), you, opponent).build();
        activate(&mut game);
        main_phase(&mut game);
        game.use_attack(0);
        assert_eq!(game.waiting().1, DecisionKind::TakePrize { count });
    }
}

#[effect_test(
    "自分の番に1回使える。自分の山札を上から1枚トラッシュし、そのカードが水エネルギーなら、自分のポケモンにつける。"
)]
fn a_discarded_water_energy_is_attached() {
    const TEXT: &str = "自分の番に1回使える。自分の山札を上から1枚トラッシュし、そのカードが水エネルギーなら、自分のポケモンにつける。";
    for (top, count) in [(WATER, 1), (FIRE, 0)] {
        let you = holding([]).bench(PLAIN).deck([top, GRASS]);
        let mut game = ability_game(Vec::new(), TEXT, you, plain());
        activate(&mut game);
        if count == 1 {
            must_pick(&mut game, PLAIN);
        }
        main_phase(&mut game);
        assert_eq!(attached(&game, YOU), [0, count]);
        assert_eq!(discard(&game, YOU).len(), 1 - count);
    }
}

#[effect_test(
    "自分の番に1回使える。自分の場のポケモンにのっているダメカンを2個まで選び、相手のバトルポケモンにのせ替える。"
)]
fn counters_are_moved_from_different_pokemon() {
    const TEXT: &str = "自分の番に1回使える。自分の場のポケモンにのっているダメカンを2個まで選び、相手のバトルポケモンにのせ替える。";
    for (picks, left, moved) in [
        (vec![PLAIN, LEAF], vec![1, 0], 2),
        (vec![PLAIN, PLAIN], vec![0, 1], 2),
        (vec![LEAF], vec![2, 0], 1),
    ] {
        let you = holding([])
            .bench(pokemon(PLAIN).counters(2))
            .bench(pokemon(LEAF).counters(1));
        let mut game = ability_game(Vec::new(), TEXT, you, plain());
        activate(&mut game);
        answer(&mut game, &picks);
        main_phase(&mut game);
        assert_eq!(on_bench(&game, YOU), left);
        assert_eq!(counters(&game, OPPONENT), moved);
    }
    let mut unhurt = ability_game(Vec::new(), TEXT, holding([]), plain());
    assert_eq!(ability_offered(&mut unhurt), None);
}

#[effect_test(
    "自分の番に、このカードを手札からベンチに出したとき、1回使えて、使ったなら、自分の番は終わる。自分の山札から「ポケモンVMAX」を2枚まで選び、ベンチに出す。そして山札を切る。"
)]
fn vmax_come_from_the_deck_and_the_turn_ends() {
    const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使えて、使ったなら、自分の番は終わる。自分の山札から「ポケモンVMAX」を2枚まで選び、ベンチに出す。そして山札を切る。";
    let you = plain()
        .hand([HOLDER])
        .deck([SECOND, SECOND, SECOND, THIRD, FIRST]);
    let mut game = ability_game(Vec::new(), TEXT, you, plain());
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    activate(&mut game);
    assert_eq!(offered(&mut game), [SECOND]);
    answer(&mut game, &[SECOND, SECOND]);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(attached(&game, YOU).len(), 4);
}

/// 番が終わっても、スタジアムのダメカンはのる。順番は、結果が変わるときに持ち主が選ぶ（公式 Q&A のかがやく
/// ムゲンダイナ「クライマックスゲート」と大口の沼）。
#[test]
fn the_stadium_works_even_if_the_ability_ends_the_turn() {
    const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使えて、使ったなら、自分の番は終わる。自分の山札から「ポケモンVMAX」を2枚まで選び、ベンチに出す。そして山札を切る。";
    const SWAMP: &str = "おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    const CURSE: &str = "このポケモンがバトル場にいるかぎり、相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、すべてなくなる。";
    for (against, asked) in [(FOURTH, true), (PLAIN, false)] {
        let mut lock = named(FOURTH, "ロック", 100);
        lock.abilities.push(ability(CURSE));
        let mut all = v_line();
        all.push(CardData::Pokemon(lock));
        let field = trainer(CARD.0, TrainerKind::Stadium, SWAMP);
        let you = plain().hand([HOLDER]).deck([SECOND, FIRE]).stadium(CARD);
        let opponent = Side::new().active(against).deck([FIRE; 3]);
        let mut game = place(all, with_ability(TEXT), field, you, opponent).build();
        let card = game.in_hand(YOU, HOLDER);
        game.apply(Choice::PlayBasic { card });
        assert_eq!(game.waiting().1 == DecisionKind::DeclaredAbility, asked);
        activate(&mut game);
        answer(&mut game, &[SECOND]);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(on_bench(&game, YOU), [2, 0]);
    }
}

// --- トレーナーズ ---

/// 公式 Q&A のローズ：手札がこのカードだけでも使え、基本エネルギーか「ポケモンVMAX」が無ければ使えない。
#[effect_test(
    "自分のトラッシュから基本エネルギーを2枚まで選び、自分の「ポケモンVMAX」1匹につける。その後、自分の手札をすべてトラッシュする。"
)]
fn energies_go_to_a_vmax_and_the_hand_is_discarded() {
    const TEXT: &str = "自分のトラッシュから基本エネルギーを2枚まで選び、自分の「ポケモンVMAX」1匹につける。その後、自分の手札をすべてトラッシュする。";
    let game = |you: Side| trainer_game(TrainerKind::Supporter, TEXT, you, plain());
    let playable = |game: &mut Game| {
        let card = game.in_hand(YOU, CARD);
        game.offers(Choice::Play { card })
    };
    let you = Side::new().active(SECOND).hand([PLAIN, GRASS]);
    let mut used = game(you.discard([FIRE, SPECIAL, GRASS]));
    play(&mut used);
    answer(&mut used, &[FIRE, GRASS, SECOND]);
    main_phase(&mut used);
    assert_eq!(attached(&used, YOU), [2]);
    assert_eq!(
        discard(&used, YOU),
        sorted(vec![SPECIAL, PLAIN, GRASS, CARD])
    );

    assert!(playable(&mut game(
        Side::new().active(SECOND).discard([FIRE])
    )));
    assert!(!playable(&mut game(
        Side::new().active(SECOND).discard([SPECIAL])
    )));
    assert!(!playable(&mut game(
        Side::new().active(THIRD).discard([FIRE])
    )));
}

#[effect_test(
    "このカードをつけている「ポケモンVSTAR・VMAX」は、相手が手札からサポートを出して使ったとき、その効果を受けない。"
)]
fn vstar_and_vmax_are_safe_from_supporters() {
    const TEXT: &str = "このカードをつけている「ポケモンVSTAR・VMAX」は、相手が手札からサポートを出して使ったとき、その効果を受けない。";
    let tool = trainer(CARD.0, TrainerKind::Tool, TEXT);
    let boss = trainer(
        FOURTH.0,
        TrainerKind::Supporter,
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
    );
    for (id, safe) in [(FIRST, false), (SECOND, true), (THIRD, true)] {
        let mut more = v_line();
        more.push(boss.clone());
        let opponent = plain().bench(pokemon(id).tools([CARD]));
        let you = plain().hand([FOURTH]);
        let mut game = place(more, holder(), tool.clone(), you, opponent).build();
        let card = game.in_hand(YOU, FOURTH);
        if game.offers(Choice::Play { card }) {
            game.apply(Choice::Play { card });
            if matches!(game.waiting().1, DecisionKind::EffectChoice { .. }) {
                pick(&mut game, id);
            }
            main_phase(&mut game);
        }
        let active = game.id_of(game.active(OPPONENT).card());
        assert_eq!(active == PLAIN, safe, "{id:?}");
    }
}

/// 公式 Q&A の英雄のメダル：つけるときぜつするなら、手札からはつけられない。
#[effect_test(
    "このカードをつけている「ポケモンVMAX」の最大HPは「100」小さくなり、そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。（このカードを手札からつけるとき、そのポケモンがきぜつするなら、つけられない。）"
)]
fn a_vmax_gives_up_hp_for_a_prize() {
    const TEXT: &str = "このカードをつけている「ポケモンVMAX」の最大HPは「100」小さくなり、そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。（このカードを手札からつけるとき、そのポケモンがきぜつするなら、つけられない。）";
    let tool = trainer(CARD.0, TrainerKind::Tool, TEXT);
    for (counters, allowed) in [(19, true), (20, false)] {
        let you = Side::new().active(pokemon(SECOND).counters(counters));
        let you = you.hand([CARD]).bench(pokemon(FIRST).counters(19));
        let mut game = place(v_line(), holder(), tool.clone(), you, plain()).build();
        let (card, to) = (game.in_hand(YOU, CARD), game.active(YOU).card());
        let benched = game.bench(YOU, 0).card();
        let onto = |to| Choice::AttachTool { tool: card, to };
        assert_eq!(game.offers(onto(to)), allowed);
        assert!(game.offers(onto(benched)));
    }
    // どうぐの効果がなくなっていても、小さくなるぶんできぜつするならつけられない（公式 Q&A のジャミングタワー）
    let tower = "おたがいのポケモン全員についている「ポケモンのどうぐ」の効果は、すべてなくなる。";
    for (counters, allowed) in [(19, true), (20, false)] {
        let you = Side::new().active(pokemon(SECOND).counters(counters));
        let you = you.hand([CARD]).bench(pokemon(FIRST).counters(19));
        let mut more = v_line();
        more.push(trainer(FOURTH.0, TrainerKind::Stadium, tower));
        let you = you.stadium(FOURTH);
        let mut game = place(more, holder(), tool.clone(), you, plain()).build();
        let (card, to) = (game.in_hand(YOU, CARD), game.active(YOU).card());
        let benched = game.bench(YOU, 0).card();
        let onto = |to| Choice::AttachTool { tool: card, to };
        assert_eq!(game.offers(onto(to)), allowed);
        assert!(game.offers(onto(benched)));
    }
    let opponent = Side::new().active(pokemon(SECOND).tools([CARD]).counters(10));
    let mut game = place(v_line(), holder(), tool, plain(), opponent.bench(PLAIN)).build();
    game.use_attack(0);
    assert_eq!(game.waiting().1, DecisionKind::TakePrize { count: 2 });
}

#[effect_test(
    "おたがいのプレイヤーが、自分の番に、手札から「ポケモンVMAX」を出して「ポケモンV」を進化させるたび、そのポケモンのHPを「100」回復する。"
)]
fn evolving_into_vmax_heals() {
    const TEXT: &str = "おたがいのプレイヤーが、自分の番に、手札から「ポケモンVMAX」を出して「ポケモンV」を進化させるたび、そのポケモンのHPを「100」回復する。";
    let stadium = trainer(FOURTH.0, TrainerKind::Stadium, TEXT);
    let mut more = v_line();
    more.push(stadium);
    let side = |id| {
        let side = Side::new().active(pokemon(FIRST).counters(12));
        side.hand([id])
    };
    let you = side(SECOND).bench(pokemon(FIRST).counters(12));
    let you = you.hand([THIRD]).deck([FIRE; 3]).stadium(FOURTH);
    let mut game = place(more, holder(), no_card(), you, side(SECOND)).build();
    let evolve = |game: &mut Game, player, id| {
        let (card, target) = (game.in_hand(player, id), game.active(player).card());
        game.apply(Choice::Evolve { card, target });
        game.decision();
        counters(game, player)
    };
    assert_eq!(evolve(&mut game, YOU, SECOND), 2);
    let (card, target) = (game.in_hand(YOU, THIRD), game.bench(YOU, 0).card());
    game.apply(Choice::Evolve { card, target });
    game.decision();
    assert_eq!(on_bench(&game, YOU), [12]);
    game.end_turn();
    game.decision();
    assert_eq!(evolve(&mut game, OPPONENT, SECOND), 2);
}

// --- ワザの効果で持つ特性（#286） ---

const CIPHER: &str = "このポケモンは、場をはなれるまで「相手の場のポケモン全員の弱点は、すべて超タイプになる。」という効果の特性を持つ。［弱点は「×2」で計算する。］［対戦中、自分はVSTARパワーを1回しか使えない。］";
const FUSION_ENERGY: &str = "このカードは「フュージョン」のポケモンにしかつけられず、「フュージョン」のポケモン以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらき、このカードをつけているポケモンは、相手のポケモンから特性の効果を受けない。";

/// 0 番が `text`、1 番が 30 ダメージのワザの、超タイプの VSTAR。
fn granting(text: &str) -> CardData {
    let mut user = vstar(THIRD);
    user.attacks = vec![attack(None, text), attack(Some((30, None)), "")];
    CardData::Pokemon(user)
}

/// 自分の番に 0 番のワザを使い、次の自分の番まで進める。
fn grant(game: &mut Game) {
    hit(game);
    game.end_turn();
    main_phase(game);
}

/// 弱点が超タイプになり、「×2」で計算する。特性の効果なので、「フュージョンエネルギー」のついたポケモンには
/// 届かない（公式 Q&A のアンノーンVSTAR）。
#[effect_test(
    "このポケモンは、場をはなれるまで「相手の場のポケモン全員の弱点は、すべて超タイプになる。」という効果の特性を持つ。［弱点は「×2」で計算する。］［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn an_attack_gives_an_ability_that_changes_weaknesses() {
    for (energy, damage) in [(None, 6), (Some(FOURTH), 3)] {
        let mut target = named(SECOND, "ねらわれるポケモン", 300);
        target.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        let target = tagged(target, [CardTag::FusionStrike]);
        let cards = vec![
            CardData::Pokemon(v(FIRST)),
            granting(CIPHER),
            CardData::Pokemon(target),
            super::attaching::special(FOURTH, "フュージョンエネルギー", FUSION_ENERGY),
        ];
        let opponent = Side::new().active(pokemon(SECOND).energies(energy));
        let you = Side::new().active(THIRD).deck([FIRE; 6]);
        let mut game = place(cards, holder(), no_card(), you, opponent).build();
        grant(&mut game);
        assert_eq!(game.offered_attacks(), [1]);
        game.use_attack(1);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

/// 相手のワザを写して使っても、特性を持つのは使ったポケモン（公式 Q&A のアンノーンVSTAR とプテラVSTAR の、
/// 「ダイヘンシン」との組み合わせ）。
#[test]
fn a_copied_attack_gives_the_ability_to_its_user() {
    let mut copier = with_text(
        None,
        "相手のバトルポケモンが持っているワザを1つ選び、このワザとして使う。",
    );
    copier.pokemon_type = EnergyType::Psychic;
    copier.attacks.push(attack(Some((30, None)), ""));
    let CardData::Pokemon(mut lender) = granting(CIPHER) else {
        unreachable!()
    };
    lender.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    let more = vec![CardData::Pokemon(v(FIRST)), CardData::Pokemon(lender)];
    let you = Side::new().active(HOLDER).deck([FIRE; 6]);
    let opponent = Side::new().active(THIRD);
    let mut game = place(more, copier, no_card(), you, opponent).build();
    game.use_attack(0);
    let copied = game.decision().choices()[0];
    game.apply(copied);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game.end_turn();
    game.use_attack(1);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 6);
}

/// 効果で特性を持ったポケモンは「特性を持つポケモン」（公式 Q&A のアップリュー「きょうさんねんえき」と
/// プテラVSTAR）。
#[test]
fn a_pokemon_given_an_ability_counts_as_having_one() {
    for (grants, damage) in [(true, 5), (false, 0)] {
        let counter = with_text(
            Some((50, TIMES)),
            "相手の場の特性を持つポケモンの数×50ダメージ。",
        );
        let more = vec![CardData::Pokemon(v(FIRST)), granting(CIPHER)];
        let you = Side::new().active(THIRD).deck([FIRE; 6]);
        let opponent = Side::new().active(HOLDER);
        let mut game = place(more, counter, no_card(), you, opponent).build();
        if grants {
            hit(&mut game);
        } else {
            game.end_turn();
        }
        hit(&mut game);
        assert_eq!(counters(&game, YOU), damage);
    }
}

const ANCIENT: &str = "このポケモンは、場をはなれるまで「相手の場の『ポケモンV』（『プテラVSTAR』をのぞく）の特性は、すべてなくなる。」という効果の特性を持つ。［対戦中、自分はVSTARパワーを1回しか使えない。］";

/// 特性がなくなるのは「ポケモンV」だけで、「プテラVSTAR」はのぞく。「フュージョンエネルギー」のついたポケモンには
/// 届かない（公式 Q&A のゲノセクトV）。ラブトロスV「あいのしゅごしん」は、自身を守らない。
#[effect_test(
    "このポケモンは、場をはなれるまで「相手の場の『ポケモンV』（『プテラVSTAR』をのぞく）の特性は、すべてなくなる。」という効果の特性を持つ。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn an_attack_gives_an_ability_that_negates_the_abilities_of_v() {
    for (name, is_v, energy, damage) in [
        ("ねらわれるポケモン", true, None, 3),
        ("ねらわれるポケモン", false, None, 1),
        ("プテラVSTAR", true, None, 1),
        ("ねらわれるポケモン", true, Some(FOURTH), 1),
        ("ラブトロスV", true, None, 3),
    ] {
        let mut target = named(SECOND, name, 300);
        if name == "ラブトロスV" {
            target.abilities.push(ability(super::rulings::GUARDIAN));
        }
        target.abilities.push(ability(
            "このポケモンが受けるワザのダメージは「-20」される。",
        ));
        let mut tags = vec![CardTag::FusionStrike];
        if is_v {
            tags.extend([CardTag::V, CardTag::RuleBox]);
        }
        let mut user = granting(ANCIENT);
        if let CardData::Pokemon(user) = &mut user {
            user.name = "プテラVSTAR".to_owned();
        }
        let cards = vec![
            CardData::Pokemon(v(FIRST)),
            user,
            CardData::Pokemon(tagged(target, tags)),
            super::attaching::special(FOURTH, "フュージョンエネルギー", FUSION_ENERGY),
        ];
        let opponent = Side::new().active(pokemon(SECOND).energies(energy));
        let you = Side::new().active(THIRD).deck([FIRE; 6]);
        let mut game = place(cards, holder(), no_card(), you, opponent).build();
        grant(&mut game);
        game.use_attack(1);
        game.decision();
        assert_eq!(
            counters(&game, OPPONENT),
            damage,
            "{name} {is_v} {energy:?}"
        );
    }
}
