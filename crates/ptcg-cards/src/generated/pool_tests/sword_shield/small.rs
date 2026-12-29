//! 小さな仕組みが要る効果文のテスト（#293）。

use super::*;

/// サイドの残りが `prizes`（自分、相手）枚の場面。
fn left(
    prizes: (usize, usize),
    more: Vec<CardData>,
    holder: Pokemon,
    card: CardData,
    (you, opponent): (Side, Side),
) -> Game {
    let scenario = place(more, holder, card, Side::new(), Side::new());
    let you = you.prizes(vec![FIRE; prizes.0]);
    let opponent = opponent.prizes(vec![FIRE; prizes.1]).deck([FIRE; 6]);
    scenario.you(you).opponent(opponent).build()
}

/// 特性 `text` を持ち、ワザに無色エネルギーが 2 個要る [`HOLDER`]。
fn needy(text: &str) -> Pokemon {
    let mut holder = with_ability(text);
    holder.attacks[0].cost = vec![EnergyType::Colorless; 2];
    holder
}

fn attacks(game: &mut Game) -> usize {
    game.offered_attacks().len()
}

/// 山札を 3 枚引く、名前が `name` のサポート。
fn supporter(id: CardId, name: &str) -> CardData {
    let mut card = drawer(id);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
    }
    card
}

/// 相手のポケモンを選んで呼び出すサポート。
fn caller(id: CardId) -> CardData {
    const TEXT: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    trainer(id.0, TrainerKind::Supporter, TEXT)
}

fn stadium_card(text: &str) -> CardData {
    trainer(CARD.0, TrainerKind::Stadium, text)
}

/// 進化元が `from` の [`FIRST`]。
fn evolution_of(from: &str) -> CardData {
    CardData::Pokemon(evolution(FIRST, "しんかしたポケモン", Stage::Stage1, from))
}

/// 名前が `name` の化石。
fn fossil(id: CardId, name: &str) -> CardData {
    let mut card = trainer(id.0, TrainerKind::Item, NOT_TESTED);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
        card.fossil = Some(Fossil {
            hp: Hp(60),
            pokemon_type: EnergyType::Colorless,
            abilities: Vec::new(),
        });
    }
    card
}

fn weak_to(id: CardId, energy_type: EnergyType) -> Pokemon {
    let mut pokemon = weak_to_fire(id, "よわいポケモン");
    pokemon.weakness = Some(Weakness {
        energy_type,
        modifier: WeaknessModifier::Times(2),
    });
    pokemon
}

fn play_energy(game: &mut Game, energy: CardId) {
    let player = game.decision().player();
    let active = game.active(player).card();
    attach(game, player, energy, active);
}

fn bench_from_hand(game: &mut Game, id: CardId) {
    let player = game.decision().player();
    let card = game.in_hand(player, id);
    game.apply(Choice::PlayBasic { card });
    game.decision();
}

// --- ワザ ---

#[effect_test(
    "「イーブイ」から進化するカードを、自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn an_evolution_of_a_named_pokemon_is_searched() {
    const TEXT: &str = "「イーブイ」から進化するカードを、自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = deck(&[STAGE1, FIRST, FIRE]);
    let game = with([evolution_of("イーブイ"), named_card(SECOND, "イーブイ")]).attack(
        NONE,
        TEXT,
        you,
        plain(),
        &[FIRST],
    );
    assert_eq!(hand(&game, YOU), [FIRST]);
    assert_eq!(deck_size(&game, YOU), 2);
}

#[effect_test(
    "自分の山札から、名前に「化石」とつくグッズから進化するポケモンを2枚まで選び、ベンチに出す。そして山札を切る。"
)]
fn restored_pokemon_come_from_the_deck() {
    const TEXT: &str = "自分の山札から、名前に「化石」とつくグッズから進化するポケモンを2枚まで選び、ベンチに出す。そして山札を切る。";
    let more = [evolution_of("なぞの化石"), fossil(SECOND, "なぞの化石")];
    let you = deck(&[FIRST, STAGE1, FIRST, FIRE]);
    let game = with(more).attack(NONE, TEXT, you, plain(), &[FIRST, FIRST]);
    assert_eq!(bench_ids(&game, YOU), [FIRST, FIRST]);
}

#[effect_test(
    "このポケモンに「ポケモンのどうぐ」がついているなら、90ダメージ追加。その場合、このワザのダメージは抵抗力を計算しない。"
)]
fn a_tool_adds_damage_and_ignores_resistance() {
    const TEXT: &str = "このポケモンに「ポケモンのどうぐ」がついているなら、90ダメージ追加。その場合、このワザのダメージは抵抗力を計算しない。";
    let mut tough = named(FIRST, "かたいポケモン", 300);
    tough.resistance = Some(Resistance {
        energy_type: EnergyType::Fire,
        minus: 30,
    });
    let more = [CardData::Pokemon(tough)];
    for (tools, damage) in [(vec![TOOL], 18), (vec![], 6)] {
        let you = Side::new().active(pokemon(HOLDER).tools(tools));
        let opponent = Side::new().active(FIRST);
        let game = with(more.clone()).attack(plus(90), TEXT, you, opponent, &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "「ポケモンのどうぐ」がついている相手のポケモン全員に、それぞれ90ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn every_pokemon_with_a_tool_is_hit() {
    const TEXT: &str = "「ポケモンのどうぐ」がついている相手のポケモン全員に、それぞれ90ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let tooled = |id| pokemon(id).tools([TOOL]);
    let opponent = Side::new()
        .active(tooled(PLAIN))
        .bench(EX)
        .bench(tooled(SPARK));
    let game = with([]).attack(NONE, TEXT, me(), opponent, &[]);
    assert_eq!(counters(&game, OPPONENT), 9);
    assert_eq!(on_bench(&game, OPPONENT), [0, 9]);
}

/// 公式 Q&A のゴルダック「まきこみダイブ」。
#[effect_test(
    "おたがいのバトルポケモンと、ついているすべてのカードを、トラッシュする。［バトル場に次のポケモンを出すのは自分から。］"
)]
fn both_active_pokemon_are_discarded() {
    const TEXT: &str = "おたがいのバトルポケモンと、ついているすべてのカードを、トラッシュする。［バトル場に次のポケモンを出すのは自分から。］";
    let you = me().bench(PLAIN).bench(LEAF);
    let opponent = plain().bench(EX).bench(TERA);
    let mut game = with([]).attack(NONE, TEXT, you, opponent, &[LEAF]);
    assert_eq!(active_id(&game, YOU), LEAF);
    assert_eq!(game.waiting().0, OPPONENT);
    pick_by(&mut game, OPPONENT, TERA);
    assert_eq!(active_id(&game, OPPONENT), TERA);
    assert_eq!(discard(&game, YOU), [HOLDER]);
    assert_eq!(discard(&game, OPPONENT), [PLAIN]);
    assert_eq!((prizes(&game, YOU), prizes(&game, OPPONENT)), (6, 6));

    let mut game = with([]).game(with_text(NONE, TEXT), no_card(), me().bench(LEAF), plain());
    game.use_attack(0);
    pick(&mut game, LEAF);
    assert_eq!(game.outcome(), Outcome::Win(YOU));

    let hidden = Side::new().active(HIDER).bench(EX);
    let game = with([]).attack(NONE, TEXT, me().bench(LEAF), hidden, &[]);
    assert_eq!(active_id(&game, YOU), LEAF);
    assert_eq!(active_id(&game, OPPONENT), HIDER);
}

#[effect_test(
    "おたがいの手札を見せ合い、その中にそれぞれ同じ名前のカードがあるなら、90ダメージ追加。"
)]
fn a_card_in_both_hands_adds_damage() {
    const TEXT: &str =
        "おたがいの手札を見せ合い、その中にそれぞれ同じ名前のカードがあるなら、90ダメージ追加。";
    for (theirs, damage) in [(GRASS, 9), (LEAF, 0)] {
        let you = me().hand([FIRE, GRASS]);
        let game = with([]).attack(plus(0), TEXT, you, plain().hand([theirs, EX]), &[]);
        assert_eq!(counters(&game, OPPONENT), damage);
        let shown = |viewer, owner| {
            let seen = game.state().observe(viewer);
            seen.player(owner).hand().known().len()
        };
        assert_eq!((shown(YOU, OPPONENT), shown(OPPONENT, YOU)), (2, 2));
    }
}

#[effect_test("このポケモンが進化前に持っていたワザを1つ選び、このワザとして使う。")]
fn an_attack_of_the_previous_stage_is_used() {
    const TEXT: &str = "このポケモンが進化前に持っていたワザを1つ選び、このワザとして使う。";
    let mut user = with_text(NONE, TEXT);
    user.stage = Stage::Stage1;
    user.evolves_from = Some("ふつうのポケモン".to_owned());
    let you = plain().hand([HOLDER]);
    let mut game = with([]).game(user, no_card(), you, plain());
    evolve(&mut game, HOLDER);
    game.use_attack(0);
    let attacks = game.decision().choices().to_vec();
    assert_eq!(attacks.len(), 1);
    game.apply(attacks[0]);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 10);
}

/// バトル場の `user` がワザを使った次の自分の番、にげた [`HOLDER`] が `text` のワザを使えるか。
fn after_attack_of(user: CardData, holder: Pokemon) -> Game {
    let you = Side::new().active(FIRST).bench(HOLDER);
    let you = you.hand([FIRE]).deck([FIRE; 3]);
    let opponent = plain().bench(EX);
    let partner = named_card(SECOND, "マイナン");
    let mut game = with([user, partner]).game(holder, no_card(), you, opponent);
    game.use_attack(0);
    game.decision();
    game.end_turn();
    game.decision();
    retreat_freely(&mut game, HOLDER);
    game
}

fn attacker(name: &str, skill: &str) -> CardData {
    let mut user = named(FIRST, name, 300);
    user.attacks[0] = attack(Some((10, None)), "");
    user.attacks[0].name = skill.to_owned();
    CardData::Pokemon(user)
}

#[effect_test("前の自分の番、自分の「マイナン」がワザを使っていたなら、100ダメージ追加。")]
fn an_attack_of_a_named_pokemon_last_turn_adds_damage() {
    const TEXT: &str = "前の自分の番、自分の「マイナン」がワザを使っていたなら、100ダメージ追加。";
    for (name, damage) in [("マイナン", 12), ("プラスル", 2)] {
        let holder = with_text(plus(10), TEXT);
        let mut game = after_attack_of(attacker(name, "ワザ"), holder);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "前の自分の番、自分の「デデンネ」が「デデショート」を使っていたなら、180ダメージ追加。"
)]
fn a_named_attack_last_turn_adds_damage() {
    const TEXT: &str =
        "前の自分の番、自分の「デデンネ」が「デデショート」を使っていたなら、180ダメージ追加。";
    for (skill, damage) in [("デデショート", 20), ("ワザ", 2)] {
        let holder = with_text(plus(10), TEXT);
        let mut game = after_attack_of(attacker("デデンネ", skill), holder);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このワザは、前の自分の番に「デデンネ」が「デデショート」を使っていなければ使えない。相手のポケモン全員に、それぞれ60ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn everyone_is_hit_after_a_named_attack() {
    const TEXT: &str = "このワザは、前の自分の番に「デデンネ」が「デデショート」を使っていなければ使えない。相手のポケモン全員に、それぞれ60ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for (skill, usable) in [("デデショート", true), ("ワザ", false)] {
        let holder = with_text(NONE, TEXT);
        let mut game = after_attack_of(attacker("デデンネ", skill), holder);
        assert_eq!(attacks(&mut game), usize::from(usable));
        if usable {
            hit(&mut game);
            assert_eq!(counters(&game, OPPONENT), 7);
            assert_eq!(on_bench(&game, OPPONENT), [6]);
        }
    }
}

#[effect_test(
    "このワザは、前の自分の番に「トゲデマル」が「トゲダッシュ」を使っていなければ使えない。相手のバトルポケモンをマヒにする。"
)]
fn a_condition_follows_a_named_attack() {
    const TEXT: &str = "このワザは、前の自分の番に「トゲデマル」が「トゲダッシュ」を使っていなければ使えない。相手のバトルポケモンをマヒにする。";
    for (skill, usable) in [("トゲダッシュ", true), ("ワザ", false)] {
        let holder = with_text(NONE, TEXT);
        let mut game = after_attack_of(attacker("トゲデマル", skill), holder);
        assert_eq!(attacks(&mut game), usize::from(usable));
        if usable {
            hit(&mut game);
            assert!(is(&game, OPPONENT, SpecialCondition::Paralyzed));
        }
    }
}

// --- 特性：継続効果 ---

#[effect_test(
    "自分のトラッシュに「スタジアム」が8枚以上あるなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。"
)]
fn discarded_stadiums_make_attacks_free() {
    const TEXT: &str = "自分のトラッシュに「スタジアム」が8枚以上あるなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。";
    for (count, usable) in [(7, 0), (8, 1)] {
        let you = me().discard(vec![FIELD; count]);
        let mut game = with([]).game(needy(TEXT), no_card(), you, plain());
        assert_eq!(attacks(&mut game), usable);
    }
}

/// 公式 Q&A のモクロー：前の番に使ったものは数えない。
#[effect_test(
    "この番、自分の手札から「とりつかい」を出して使っていたなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。"
)]
fn a_named_supporter_makes_attacks_free_this_turn() {
    const TEXT: &str = "この番、自分の手札から「とりつかい」を出して使っていたなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。";
    let you = deck(&[FIRE; 6]).hand([FIRST]);
    let more = with([supporter(FIRST, "とりつかい")]);
    let mut game = more.game(needy(TEXT), no_card(), you, plain());
    assert_eq!(attacks(&mut game), 0);
    game.play(FIRST);
    assert_eq!(attacks(&mut game), 1);
    game.end_turn();
    game.end_turn();
    assert_eq!(attacks(&mut game), 0);
}

#[effect_test(
    "相手のサイドの残り枚数が2枚以下なら、はたらく。このポケモンがいるかぎり、自分のベンチの「ポケモンV」全員は、相手が手札からサポートを出して使ったとき、その効果を受けない。"
)]
fn benched_pokemon_v_are_safe_from_supporters_late_in_the_game() {
    const TEXT: &str = "相手のサイドの残り枚数が2枚以下なら、はたらく。このポケモンがいるかぎり、自分のベンチの「ポケモンV」全員は、相手が手札からサポートを出して使ったとき、その効果を受けない。";
    for (mine, target, called) in [(2, FIRST, false), (3, FIRST, true), (2, EX, true)] {
        let more = vec![v(FIRST, "ためすV"), caller(SECOND)];
        let sides = (plain().hand([SECOND]), me().bench(target));
        let mut game = left((mine, 6), more, with_ability(TEXT), no_card(), sides);
        let card = game.in_hand(YOU, SECOND);
        if game.offers(Choice::Play { card }) {
            game.play(SECOND);
            answer(&mut game, &[target]);
        }
        let active = if called { target } else { HOLDER };
        assert_eq!(active_id(&game, OPPONENT), active);
    }
}

#[effect_test("相手のサイドの残り枚数が3枚以下なら、このポケモンの最大HPは「150」大きくなる。")]
fn hp_grows_late_in_the_game() {
    const TEXT: &str =
        "相手のサイドの残り枚数が3枚以下なら、このポケモンの最大HPは「150」大きくなる。";
    for (theirs, active) in [(3, HOLDER), (4, LEAF)] {
        let you = Side::new().active(pokemon(HOLDER).counters(15)).bench(LEAF);
        let you = you.deck([FIRE; 3]);
        let sides = (you, plain());
        let mut game = left((6, theirs), vec![], with_ability(TEXT), no_card(), sides);
        struck(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, YOU), active);
    }
}

#[effect_test("自分のサイドの残り枚数が6枚・4枚・2枚なら、このポケモンはワザが使えない。")]
fn the_pokemon_rests_on_even_prizes() {
    const TEXT: &str = "自分のサイドの残り枚数が6枚・4枚・2枚なら、このポケモンはワザが使えない。";
    for mine in 1..=6 {
        let sides = (me(), plain());
        let mut game = left((mine, 6), vec![], with_ability(TEXT), no_card(), sides);
        assert_eq!(attacks(&mut game), mine % 2);
    }
}

#[effect_test(
    "場にスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、すべてなくなる。"
)]
fn any_stadium_makes_retreating_free() {
    const TEXT: &str =
        "場にスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、すべてなくなる。";
    for (yours, theirs, free) in [
        (Some(FIELD), None, true),
        (None, Some(FIELD), true),
        (None, None, false),
    ] {
        let mut game = beside_a_stadium(TEXT, yours, theirs);
        assert_eq!(game.offers(Choice::Retreat), free);
    }
}

/// スタジアムを出しているプレイヤーを決めて、特性 `text` の [`HOLDER`] が自分の番を行う場面。
fn beside_a_stadium(text: &str, yours: Option<CardId>, theirs: Option<CardId>) -> Game {
    let put = |side: Side, card: Option<CardId>| match card {
        Some(card) => side.stadium(card),
        None => side,
    };
    let you = put(me().bench(LEAF), yours);
    with([]).ability(text, you, put(plain(), theirs))
}

#[effect_test(
    "場に自分のスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、すべてなくなる。"
)]
fn only_ones_own_stadium_makes_retreating_free() {
    const TEXT: &str = "場に自分のスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、すべてなくなる。";
    for (yours, theirs, free) in [
        (Some(FIELD), None, true),
        (None, Some(FIELD), false),
        (None, None, false),
    ] {
        let mut game = beside_a_stadium(TEXT, yours, theirs);
        assert_eq!(game.offers(Choice::Retreat), free);
    }
}

#[effect_test("場にスタジアムが出ているなら、このポケモンはワザが使えない。")]
fn a_stadium_stops_the_attack() {
    const TEXT: &str = "場にスタジアムが出ているなら、このポケモンはワザが使えない。";
    for (theirs, usable) in [(Some(FIELD), 0), (None, 1)] {
        let mut game = beside_a_stadium(TEXT, None, theirs);
        assert_eq!(attacks(&mut game), usable);
    }
}

/// 公式 Q&A のナゲツケサル：2 匹いても重ならない。
#[effect_test(
    "このポケモンがいるかぎり、自分の「れんげき」のポケモンが使うワザの、相手のベンチの「ポケモンV・GX」へのダメージは「+30」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn rapid_strike_pokemon_hurt_benched_pokemon_v() {
    const TEXT: &str = "このポケモンがいるかぎり、自分の「れんげき」のポケモンが使うワザの、相手のベンチの「ポケモンV・GX」へのダメージは「+30」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    const SNIPE: &str =
        "相手のベンチポケモン1匹に、50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let mut user = tagged(
        named(SECOND, "れんげきポケモン", 300),
        [CardTag::RapidStrike],
    );
    user.attacks[0] = attack(None, SNIPE);
    let more = [v(FIRST, "ためすV"), CardData::Pokemon(user)];
    for (target, damage) in [(FIRST, [8, 0]), (EX, [0, 5])] {
        let you = Side::new().active(SECOND).bench(HOLDER).bench(HOLDER);
        let opponent = plain().bench(FIRST).bench(EX);
        let mut game = with(more.clone()).ability(TEXT, you, opponent);
        game.use_attack(0);
        answer(&mut game, &[target]);
        assert_eq!(on_bench(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、自分のたねポケモンが使うワザの、相手のバトル場の悪ポケモンへのダメージは「+30」される。"
)]
fn basics_hurt_active_dark_pokemon() {
    const TEXT: &str = "このポケモンがいるかぎり、自分のたねポケモンが使うワザの、相手のバトル場の悪ポケモンへのダメージは「+30」される。";
    for (target, damage) in [(FIRST, 16), (PLAIN, 10)] {
        let more = with([typed(FIRST, EnergyType::Darkness)]);
        let you = me().bench(HOLDER);
        let mut game = more.ability(TEXT, you, Side::new().active(target));
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("このポケモンが使うワザの、相手の草ポケモンへのダメージは「+60」される。")]
fn grass_pokemon_take_more() {
    const TEXT: &str = "このポケモンが使うワザの、相手の草ポケモンへのダメージは「+60」される。";
    for (target, damage) in [(FIRST, 16), (PLAIN, 10)] {
        let more = with([typed(FIRST, EnergyType::Grass)]);
        let mut game = more.ability(TEXT, me(), Side::new().active(target));
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このカードは、テッカニンの特性「からぬけ」の効果によってしか場に出せない。（このカードは、対戦準備でも場に出せない。）"
)]
fn the_pokemon_cannot_be_played_from_the_hand() {
    const TEXT: &str = "このカードは、テッカニンの特性「からぬけ」の効果によってしか場に出せない。（このカードは、対戦準備でも場に出せない。）";
    let you = plain().hand([HOLDER, LEAF]);
    let mut game = with([]).ability(TEXT, you, plain());
    let card = game.in_hand(YOU, HOLDER);
    assert!(!game.offers(Choice::PlayBasic { card }));
    let card = game.in_hand(YOU, LEAF);
    assert!(game.offers(Choice::PlayBasic { card }));
}

/// 公式 Q&A のテッカニン「からぬけ」とヌケニン：からぬけでは出せ、ほかの特性では出せない。
#[test]
fn only_the_named_ability_puts_the_shell_on_the_bench() {
    const CALL: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札から「ヌケニン」を1枚選び、ベンチに出す。そして山札を切る。";
    const ONLY: &str = "このカードは、テッカニンの特性「からぬけ」の効果によってしか場に出せない。（このカードは、対戦準備でも場に出せない。）";
    for (name, benched) in [("からぬけ", vec![FIRST]), ("よびだす", vec![])] {
        let mut shell = with_ability(ONLY);
        shell.id = FIRST;
        shell.name = "ヌケニン".to_owned();
        let mut caller = with_ability(CALL);
        caller.abilities[0].name = name.to_owned();
        caller.stage = Stage::Stage1;
        caller.evolves_from = Some("ふつうのポケモン".to_owned());
        let you = plain().hand([HOLDER]).deck([FIRST, LEAF]);
        let more = with([CardData::Pokemon(shell)]);
        let mut game = more.game(caller, no_card(), you, plain());
        evolve(&mut game, HOLDER);
        activate(&mut game);
        assert_eq!(offered(&mut game), benched);
        answer(&mut game, &benched);
        assert_eq!(bench_ids(&game, YOU), benched);
    }
}

/// 公式 Q&A の大口の沼とベロリンガ「ベロでひきこむ」：相手の番に手札から出されても、ダメカンがのる。
#[test]
fn the_swamp_hurts_basics_pulled_from_the_other_hand() {
    const PULL: &str =
        "相手の手札を見て、その中からたねポケモンを2枚まで選び、相手のベンチに出す。";
    const SWAMP: &str = "おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    let you = me().stadium(CARD);
    let opponent = plain().hand([LEAF, EX]).deck([FIRE; 3]);
    let mut game = with([]).game(with_text(NONE, PULL), stadium_card(SWAMP), you, opponent);
    game.use_attack(0);
    answer(&mut game, &[LEAF, EX]);
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(on_bench(&game, OPPONENT), [2, 2]);
}

/// 公式 Q&A の大口の沼とスピアー「しんしゅつきぼつ」、エンペルト「きんきゅうふじょう」：特性でベンチに出した
/// 進化ポケモンには、ダメカンをのせない。
#[test]
fn the_swamp_spares_evolved_pokemon_benched_by_their_own_ability() {
    const SWAMP: &str = "おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    const FROM_HAND: &str = "自分の番に、自分の手札がこのカード1枚だけなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。";
    const FROM_DISCARD: &str = "自分の番に、このカードがトラッシュにあり、自分の手札が1枚もないなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。";
    for (text, you) in [
        (FROM_HAND, plain().hand([HOLDER])),
        (FROM_DISCARD, plain().discard([HOLDER])),
    ] {
        let mut holder = with_ability(text);
        holder.stage = Stage::Stage2;
        holder.evolves_from = Some("いちしんか".to_owned());
        let you = you.stadium(CARD).deck([FIRE; 4]);
        let mut game = with([]).game(holder, stadium_card(SWAMP), you, plain());
        activate(&mut game);
        main_phase(&mut game);
        assert_eq!(bench_ids(&game, YOU), [HOLDER]);
        assert_eq!(on_bench(&game, YOU), [0]);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、相手のやけどのポケモンは、ポケモンチェックのときに投げるコインがオモテでも、やけどは回復しない。"
)]
fn heads_do_not_cure_a_burn() {
    const TEXT: &str = "このポケモンがいるかぎり、相手のやけどのポケモンは、ポケモンチェックのときに投げるコインがオモテでも、やけどは回復しない。";
    let burned = |id| pokemon(id).condition(SpecialCondition::Burned);
    for (you, kept) in [(me(), true), (plain(), false)] {
        let opponent = Side::new().active(burned(PLAIN));
        let mut game = flips([Heads]).ability(TEXT, you, opponent);
        game.end_turn();
        game.decision();
        assert_eq!(is(&game, OPPONENT, SpecialCondition::Burned), kept);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、つける前にコインを1回投げる。ウラなら、そのエネルギーはつけたことにならず、トラッシュする。"
)]
fn the_opponent_flips_to_attach_energies() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、つける前にコインを1回投げる。ウラなら、そのエネルギーはつけたことにならず、トラッシュする。";
    for (coin, energies) in [(Heads, 1), (Tails, 0)] {
        let you = plain().hand([FIRE]);
        let mut game = flips([coin]).ability(TEXT, you, me());
        play_energy(&mut game, FIRE);
        assert_eq!(attached(&game, YOU), [energies]);
        assert_eq!(discard(&game, YOU).len(), 1 - energies);
        assert_eq!(game.coins_left(), 0);
    }
    let you = plain().hand([FIRE]);
    let mut game = with([]).ability(TEXT, you, plain().bench(HOLDER));
    play_energy(&mut game, FIRE);
    assert_eq!(attached(&game, YOU), [1]);
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、自分の「マスター」を使っても、自分の番は終わらない。"
)]
fn a_named_card_does_not_end_the_turn() {
    const TEXT: &str =
        "このポケモンがバトル場にいるかぎり、自分の「マスター」を使っても、自分の番は終わらない。";
    let mut card = trainer(
        FIRST.0,
        TrainerKind::Supporter,
        "このカードを使ったら、自分の番は終わる。自分のベンチポケモンを3匹まで選び、山札から、それぞれちがうタイプの基本エネルギーを1枚ずつつける。そして山札を切る。",
    );
    if let CardData::Trainer(card) = &mut card {
        card.name = "マスター".to_owned();
    }
    for (you, player) in [(me().bench(LEAF), YOU), (plain().bench(HOLDER), OPPONENT)] {
        let you = you.deck([FIRE; 4]).hand([FIRST]);
        let mut game = with([card.clone()]).ability(TEXT, you, plain());
        game.play(FIRST);
        answer(&mut game, &[]);
        assert_eq!(game.waiting(), (player, DecisionKind::MainAction));
    }
}

#[effect_test(
    "このポケモンは、自分のトラッシュにあるたねポケモン（「ルールを持つポケモン」をのぞく）が持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］"
)]
fn attacks_of_discarded_basics_are_used() {
    const TEXT: &str = "このポケモンは、自分のトラッシュにあるたねポケモン（「ルールを持つポケモン」をのぞく）が持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］";
    let you = me().discard([PLAIN, EX, STAGE1, TERA]);
    let mut game = with([]).ability(TEXT, you, plain());
    // 自分のワザと、PLAIN のワザ。TERA のワザはエネルギーが足りない
    assert_eq!(borrowed_attacks(&mut game), 1);
}

/// ほかのカードのワザで、今使えるものの数。
fn borrowed_attacks(game: &mut Game) -> usize {
    let choices = game.decision().choices().to_vec();
    let borrowed = |choice: &&Choice| matches!(choice, Choice::AttackOf { .. });
    choices.iter().filter(borrowed).count()
}

#[effect_test(
    "このポケモンは、自分の場のたねポケモンが持つワザをすべて使える。［ワザを使うためのエネルギーは必要。］"
)]
fn attacks_of_basics_in_play_are_used() {
    const TEXT: &str = "このポケモンは、自分の場のたねポケモンが持つワザをすべて使える。［ワザを使うためのエネルギーは必要。］";
    let you = me().bench(PLAIN).bench(STAGE1).bench(TERA);
    let mut game = with([]).ability(TEXT, you, plain());
    assert_eq!(borrowed_attacks(&mut game), 1);
}

/// 公式 Q&A のカクレオン「いろいろへんげ」。
#[effect_test(
    "このポケモンは、このポケモンについている基本エネルギーと同じタイプになる。（2種類以上のタイプの基本エネルギーがついているなら、それぞれのタイプになる。）"
)]
fn the_type_follows_basic_energies() {
    const TEXT: &str = "このポケモンは、このポケモンについている基本エネルギーと同じタイプになる。（2種類以上のタイプの基本エネルギーがついているなら、それぞれのタイプになる。）";
    for (energies, weak, damage) in [
        (vec![WATER, GRASS], EnergyType::Water, 20),
        (vec![WATER, GRASS], EnergyType::Grass, 20),
        (vec![WATER], EnergyType::Fire, 10),
        (vec![], EnergyType::Fire, 20),
    ] {
        let you = Side::new().active(pokemon(HOLDER).energies(energies));
        let more = with([CardData::Pokemon(weak_to(FIRST, weak))]);
        let mut game = more.ability(TEXT, you, Side::new().active(FIRST));
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

// --- 特性：出来事 ---

#[effect_test(
    "自分の番に、自分の手札から水エネルギーをこのポケモンにつけるたび、このポケモンのHPを「30」回復する。"
)]
fn water_energies_heal_the_pokemon() {
    const TEXT: &str = "自分の番に、自分の手札から水エネルギーをこのポケモンにつけるたび、このポケモンのHPを「30」回復する。";
    for (energy, after) in [(WATER, 2), (FIRE, 5)] {
        let you = Side::new().active(pokemon(HOLDER).counters(5));
        let mut game = with([]).ability(TEXT, you.hand([energy]), plain());
        play_energy(&mut game, energy);
        assert_eq!(counters(&game, YOU), after);
    }
}

/// 公式 Q&A のモロバレル「どくどくばくだん」。
#[effect_test(
    "相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で手札からトラッシュされたとき、相手の手札をすべてトラッシュする。"
)]
fn a_card_discarded_by_the_opponent_empties_their_hand() {
    const TEXT: &str = "相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で手札からトラッシュされたとき、相手の手札をすべてトラッシュする。";
    const DISCARD: &str = "相手の手札からオモテを見ないで1枚選び、トラッシュする。";
    for (card, kept) in [(HOLDER, 0), (LEAF, 2)] {
        let mut user = named(FIRST, "いたずらポケモン", 300);
        user.attacks[0] = attack(None, DISCARD);
        let you = Side::new().active(FIRST).hand([FIRE, GRASS]);
        let more = with([CardData::Pokemon(user)]);
        let mut game = more.ability(TEXT, you, plain().hand([card]));
        hit(&mut game);
        assert_eq!(discard(&game, OPPONENT), [card]);
        assert_eq!(hand(&game, YOU).len(), kept);
    }
}

#[effect_test(
    "このポケモンがいるかぎり、おたがいのプレイヤーは、手札からエネルギーを「ポケモンV」につけるたび、そのポケモンにダメカンを2個のせる。"
)]
fn energies_hurt_pokemon_v() {
    const TEXT: &str = "このポケモンがいるかぎり、おたがいのプレイヤーは、手札からエネルギーを「ポケモンV」につけるたび、そのポケモンにダメカンを2個のせる。";
    for (active, damage) in [(FIRST, 2), (EX, 0)] {
        let you = Side::new().active(active).hand([FIRE]);
        let more = with([v(FIRST, "ためすV")]);
        let mut game = more.ability(TEXT, you, plain().bench(HOLDER));
        play_energy(&mut game, FIRE);
        assert_eq!(counters(&game, YOU), damage);
    }
}

/// ワザが 300 ダメージの [`FOURTH`]。
fn strong() -> CardData {
    let mut strong = named(FOURTH, "とてもつよいポケモン", 300);
    strong.attacks[0] = attack(Some((300, None)), "");
    CardData::Pokemon(strong)
}

#[effect_test(
    "このポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたとき、ワザを使ったポケモンにダメカンを8個のせる。"
)]
fn a_knock_out_at_full_hp_hurts_the_attacker() {
    const TEXT: &str = "このポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたとき、ワザを使ったポケモンにダメカンを8個のせる。";
    for (before, after) in [(0, 8), (1, 0)] {
        let target = pokemon(HOLDER).counters(before);
        let opponent = Side::new().active(target).bench(LEAF);
        let you = Side::new().active(FOURTH);
        let mut game = with([strong()]).ability(TEXT, you, opponent);
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(counters(&game, YOU), after);
    }
}

/// 公式 Q&A のジラーチV「ほしのみちびき」。
#[effect_test(
    "自分のたねポケモンの「ポケモンV」が、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている基本エネルギーを1枚選び、自分の別のポケモンにつけ替える。"
)]
fn a_basic_energy_moves_from_a_knocked_out_pokemon_v() {
    const TEXT: &str = "自分のたねポケモンの「ポケモンV」が、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている基本エネルギーを1枚選び、自分の別のポケモンにつけ替える。";
    for (target, moved) in [(FIRST, true), (EX, false)] {
        let active = pokemon(target).energies([SPECIAL, FIRE]);
        let opponent = Side::new().active(active).bench(HOLDER);
        let more = with([strong(), v(FIRST, "ためすV")]);
        let mut game = more.ability(TEXT, Side::new().active(FOURTH), opponent);
        hit(&mut game);
        if moved {
            assert_eq!(game.decision().player(), OPPONENT);
            game.yes();
            answer(&mut game, &[]);
        }
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, OPPONENT), HOLDER);
        assert_eq!(attached(&game, OPPONENT), [usize::from(moved)]);
    }
}

#[effect_test(
    "自分の番に、自分の別の「イーブイ」が手札から出したポケモンに進化したなら、1回使える。このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。"
)]
fn the_pokemon_evolves_with_another() {
    const TEXT: &str = "自分の番に、自分の別の「イーブイ」が手札から出したポケモンに進化したなら、1回使える。このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。";
    let mut holder = with_ability(TEXT);
    holder.name = "イーブイ".to_owned();
    let more = [evolution_of("イーブイ"), named_card(SECOND, "イーブイ")];
    let you = Side::new().active(SECOND).bench(HOLDER).bench(PLAIN);
    let you = you.hand([FIRST, STAGE1]).deck([FIRE, FIRST, GRASS]);
    let mut game = with(more).game(holder, no_card(), you, plain());
    evolve(&mut game, FIRST);
    game.yes();
    answer(&mut game, &[FIRST]);
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), FIRST);
    assert_eq!(bench_ids(&game, YOU), [FIRST, PLAIN]);
    assert_eq!(deck_size(&game, YOU), 2);
}

// --- 特性：宣言して使うもの ---

#[effect_test(
    "自分の番に1回使える。ウラになっている相手のサイドを1枚選び、相手の山札の一番上のカードと、ウラのまま入れ替える。"
)]
fn a_prize_is_swapped_with_the_top_of_the_deck() {
    const TEXT: &str = "自分の番に1回使える。ウラになっている相手のサイドを1枚選び、相手の山札の一番上のカードと、ウラのまま入れ替える。";
    let holder = with_ability(TEXT);
    let you = me().prizes([FIRE; 6]);
    let opponent = plain().prizes([GRASS; 6]).deck([LEAF, EX]);
    let scenario = place(vec![], holder, no_card(), Side::new(), Side::new());
    let mut game = scenario.you(you).opponent(opponent).build();
    activate(&mut game);
    let choice = game.decision().choices()[0];
    game.apply(choice);
    main_phase(&mut game);
    assert_eq!(from_top(&game, OPPONENT), [GRASS, EX]);
    let prizes = game.ids(OPPONENT, Zone::Prizes);
    assert_eq!(prizes.iter().filter(|&&id| id == LEAF).count(), 1);
    // 何と入れ替わったかは、どちらにも見えない
    for viewer in [YOU, OPPONENT] {
        let seen = game.state().observe(viewer);
        assert!(seen.player(OPPONENT).prizes().known().is_empty());
    }
    assert!(ability_offered(&mut game).is_none());
}

#[effect_test(
    "自分の番に何回でも使える。自分の場の超ポケモンにのっているダメカンを1個選び、自分の別の超ポケモンにのせ替える。"
)]
fn counters_move_between_psychic_pokemon() {
    const TEXT: &str = "自分の番に何回でも使える。自分の場の超ポケモンにのっているダメカンを1個選び、自分の別の超ポケモンにのせ替える。";
    let you = me()
        .bench(pokemon(STAGE1).counters(2))
        .bench(STAGE2)
        .bench(LEAF);
    let mut game = with([]).ability(TEXT, you, plain());
    for (picks, after) in [
        (&[STAGE1, STAGE2], [1, 1, 0]),
        (&[STAGE1, STAGE2], [0, 2, 0]),
    ] {
        activate(&mut game);
        answer(&mut game, picks);
        main_phase(&mut game);
        assert_eq!(on_bench(&game, YOU), after);
    }
    let alone = me().bench(pokemon(STAGE1).counters(2)).bench(LEAF);
    assert!(ability_offered(&mut with([]).ability(TEXT, alone, plain())).is_none());
}

#[effect_test(
    "自分の番に1回使える。自分の手札から「ギルガルド」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。このカードは、手札にもどす。"
)]
fn the_pokemon_is_replaced_from_the_hand() {
    const TEXT: &str = "自分の番に1回使える。自分の手札から「ギルガルド」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。このカードは、手札にもどす。";
    let active = pokemon(HOLDER).counters(3).energies([FIRE]);
    let you = Side::new().active(active).hand([FIRST, FIRE]);
    let more = with([named_card(FIRST, "ギルガルド")]);
    let mut game = more.used(TEXT, you, plain(), &[]);
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), FIRST);
    assert_eq!((counters(&game, YOU), attached(&game, YOU)), (3, vec![1]));
    assert_eq!(hand(&game, YOU), [HOLDER, FIRE]);
}

#[effect_test(
    "自分の番に、自分の手札がこのカード1枚だけなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。"
)]
fn the_last_card_in_hand_is_benched() {
    const TEXT: &str = "自分の番に、自分の手札がこのカード1枚だけなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。";
    let you = plain().hand([HOLDER]).deck([LEAF; 4]);
    let mut game = with([]).used(TEXT, you, plain(), &[]);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), [HOLDER]);
    assert_eq!(hand(&game, YOU), [LEAF; 3]);
    let you = plain().hand([HOLDER, FIRE]).deck([LEAF; 4]);
    assert!(ability_offered(&mut with([]).ability(TEXT, you, plain())).is_none());
}

/// 場に出せないなら、山札を引くこともできない（公式 Q&A のロケット団のアーボックとムゲンダイナVMAX）。
#[test]
fn a_card_kept_out_of_play_does_not_draw() {
    const TEXT: &str = "自分の番に、自分の手札がこのカード1枚だけなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。";
    const GLARE: &str = "このポケモンがバトル場にいるかぎり、相手は手札から特性を持つポケモン（「ロケット団のポケモン」をのぞく）を場に出せない。";
    const DARK_ONLY: &str = "自分の場のポケモン全員が悪タイプならはたらく。自分のベンチに出せる悪ポケモンの数は8匹になり、別のタイプは場に出せない。（この特性がはたらかなくなったとき、ベンチが5匹になるまでトラッシュする。）";
    let typed = |id, text, energy_type| {
        let mut pokemon = with_ability(text);
        pokemon.id = id;
        pokemon.pokemon_type = energy_type;
        pokemon
    };
    let offered = |own_type, active, opponent: CardId| {
        let bee = typed(HOLDER, TEXT, own_type);
        let more = [
            CardData::Pokemon(typed(FIRST, DARK_ONLY, EnergyType::Darkness)),
            CardData::Pokemon(typed(SECOND, GLARE, EnergyType::Darkness)),
        ];
        let you = Side::new().active(active).hand([HOLDER]).deck([LEAF; 4]);
        let mut game = with(more).game(bee, no_card(), you, Side::new().active(opponent));
        ability_offered(&mut game).is_some()
    };
    let (grass, dark) = (EnergyType::Grass, EnergyType::Darkness);
    assert!(offered(grass, PLAIN, PLAIN));
    assert!(!offered(grass, PLAIN, SECOND));
    assert!(!offered(grass, FIRST, PLAIN));
    assert!(offered(dark, FIRST, PLAIN));
}

// --- スタジアム ---

/// 公式 Q&A の格闘道場。
#[effect_test(
    "おたがいの基本闘エネルギーがついているポケモン（「ウルトラビースト」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+10」され、自分のサイドの残り枚数が、相手より多いなら「+40」になる。"
)]
fn fighting_energies_add_damage() {
    const TEXT: &str = "おたがいの基本闘エネルギーがついているポケモン（「ウルトラビースト」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+10」され、自分のサイドの残り枚数が、相手より多いなら「+40」になる。";
    for (prizes, energies, damage) in [
        ((6, 6), vec![FIGHTING], 11),
        ((6, 5), vec![FIGHTING], 14),
        ((5, 6), vec![FIGHTING], 11),
        ((6, 5), vec![FIRE], 10),
    ] {
        for mine in [true, false] {
            let you = Side::new().active(pokemon(PLAIN).energies(energies.clone()));
            let (you, opponent) = if mine {
                (you.stadium(CARD), plain())
            } else {
                (you, plain().stadium(CARD))
            };
            let card = stadium_card(TEXT);
            let mut game = left(prizes, vec![], holder(), card, (you, opponent));
            hit(&mut game);
            assert_eq!(counters(&game, OPPONENT), damage);
        }
    }
}

#[effect_test(
    "おたがいの水または闘エネルギーがついているポケモンが、相手のポケモンから受けるワザのダメージは「-20」される。"
)]
fn water_or_fighting_energies_reduce_damage() {
    const TEXT: &str = "おたがいの水または闘エネルギーがついているポケモンが、相手のポケモンから受けるワザのダメージは「-20」される。";
    for (energy, damage) in [(WATER, 8), (FIGHTING, 8), (FIRE, 10)] {
        let opponent = Side::new().active(pokemon(PLAIN).energies([energy]));
        let you = plain().stadium(CARD);
        let mut game = with([]).game(holder(), stadium_card(TEXT), you, opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、そのポケモンにダメカンを2個のせる。"
)]
fn basics_from_the_hand_are_hurt() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    let you = plain().stadium(CARD).hand([LEAF]).deck([FIRE; 2]);
    let mut game = with([]).game(holder(), stadium_card(TEXT), you, plain().hand([EX]));
    bench_from_hand(&mut game, LEAF);
    assert_eq!(on_bench(&game, YOU), [2]);
    game.end_turn();
    bench_from_hand(&mut game, EX);
    assert_eq!(on_bench(&game, OPPONENT), [2]);
}

/// 公式 Q&A のスパイクタウン。
#[effect_test(
    "おたがいのプレイヤーは、自分の番に、自分のバトルポケモンがベンチにもどるたび、ベンチにもどったポケモンにダメカンを2個のせる。"
)]
fn a_pokemon_going_to_the_bench_is_hurt() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番に、自分のバトルポケモンがベンチにもどるたび、ベンチにもどったポケモンにダメカンを2個のせる。";
    let you = plain().bench(EX).stadium(CARD).hand([FIRE]);
    let mut game = with([]).game(holder(), stadium_card(TEXT), you, plain());
    retreat_freely(&mut game, EX);
    assert_eq!(on_bench(&game, YOU), [2]);

    let you = plain().stadium(CARD).hand([FIRST]);
    let called = plain().bench(EX);
    let mut game = with([caller(FIRST)]).game(holder(), stadium_card(TEXT), you, called);
    game.play(FIRST);
    answer(&mut game, &[EX]);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, OPPONENT), [0]);
}

/// 公式 Q&A のいにしえの墓地。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをポケモン（超ポケモンをのぞく）につけるたび、そのポケモンにダメカンを2個のせる。"
)]
fn energies_hurt_pokemon_of_other_types() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをポケモン（超ポケモンをのぞく）につけるたび、そのポケモンにダメカンを2個のせる。";
    for (active, damage) in [(PLAIN, 2), (STAGE1, 0)] {
        let you = Side::new().active(active).stadium(CARD).hand([FIRE]);
        let mut game = with([]).game(holder(), stadium_card(TEXT), you, plain());
        play_energy(&mut game, FIRE);
        assert_eq!(counters(&game, YOU), damage);
    }
}

#[effect_test(
    "おたがいのバトルポケモンがにげるとき、トラッシュするエネルギーが基本エネルギーなら、そのエネルギーはトラッシュせず、自分の手札にもどす。"
)]
fn basic_energies_for_retreating_return_to_the_hand() {
    const TEXT: &str = "おたがいのバトルポケモンがにげるとき、トラッシュするエネルギーが基本エネルギーなら、そのエネルギーはトラッシュせず、自分の手札にもどす。";
    const TWIN: &str = "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。「ポケモン【V】・【GX】」についているなら、無色エネルギー1個ぶんとしてはたらく。";
    for (energy, to_hand) in [(FIRE, true), (THIRD, false)] {
        let you = Side::new().active(pokemon(PLAIN).energies([energy]));
        let you = you.bench(EX).stadium(CARD);
        let more = with([special(THIRD, "ツインエネルギー", TWIN)]);
        let mut game = more.game(holder(), stadium_card(TEXT), you, plain());
        retreat(&mut game, EX);
        let kept = |yes| if yes { vec![energy] } else { vec![] };
        assert_eq!(hand(&game, YOU), kept(to_hand));
        assert_eq!(discard(&game, YOU), kept(!to_hand));
    }
}

// --- ポケモンのどうぐ ---

/// [`CARD`] をつけた `user` が、`target` を攻撃したあとのダメカン。
fn damage_with_tool(text: &str, more: &[CardData], user: CardId, target: CardId) -> u16 {
    let you = Side::new().active(pokemon(user).tools([CARD]));
    let mut game = with(more.to_vec()).tool(text, you, Side::new().active(target));
    hit(&mut game);
    counters(&game, OPPONENT)
}

#[effect_test(
    "このカードをつけているポケモンが使うワザの、相手のベンチの「ポケモンV・GX」へのダメージは「+30」される。"
)]
fn benched_pokemon_v_take_more() {
    const TEXT: &str = "このカードをつけているポケモンが使うワザの、相手のベンチの「ポケモンV・GX」へのダメージは「+30」される。";
    const SNIPE: &str =
        "相手のベンチポケモン1匹に、50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
    for (target, damage) in [(FIRST, [8, 0]), (EX, [0, 5])] {
        let you = Side::new().active(pokemon(HOLDER).tools([CARD]));
        let opponent = plain().bench(FIRST).bench(EX);
        let more = with([v(FIRST, "ためすV")]);
        let mut game = more.game(with_text(NONE, SNIPE), card.clone(), you, opponent);
        game.use_attack(0);
        answer(&mut game, &[target]);
        assert_eq!(on_bench(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このカードをつけているポケモンが使うワザの、相手のバトル場のドラゴンポケモンへのダメージは「+30」される。"
)]
fn a_glove_hurts_one_type() {
    const TEXT: &str = "このカードをつけているポケモンが使うワザの、相手のバトル場のドラゴンポケモンへのダメージは「+30」される。";
    let more = [typed(FIRST, EnergyType::Dragon)];
    assert_eq!(damage_with_tool(TEXT, &more, PLAIN, FIRST), 13);
    assert_eq!(damage_with_tool(TEXT, &more, PLAIN, EX), 10);
}

#[effect_test(
    "このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
)]
fn a_glove_hurts_the_type_of_the_weakness() {
    const TEXT: &str = "このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。";
    let more = [
        CardData::Pokemon(weak_to(FIRST, EnergyType::Darkness)),
        typed(SECOND, EnergyType::Darkness),
    ];
    assert_eq!(damage_with_tool(TEXT, &more, FIRST, SECOND), 13);
    assert_eq!(damage_with_tool(TEXT, &more, FIRST, PLAIN), 10);
    assert_eq!(damage_with_tool(TEXT, &more, PLAIN, SECOND), 10);
}

#[effect_test(
    "このカードをつけているポケモン（特性を持つポケモンをのぞく）が、相手のポケモンから受けるワザのダメージは「-20」される。"
)]
fn a_pokemon_without_abilities_takes_less() {
    const TEXT: &str = "このカードをつけているポケモン（特性を持つポケモンをのぞく）が、相手のポケモンから受けるワザのダメージは「-20」される。";
    for (target, damage) in [(PLAIN, 8), (GIFTED, 10)] {
        let opponent = Side::new().active(pokemon(target).tools([CARD]));
        let mut game = with([]).tool(TEXT, plain(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

/// 公式 Q&A のパニックマスク。
#[effect_test(
    "このカードをつけているポケモンは、残りHPが「40」以下の相手のポケモンから、ワザのダメージを受けない。"
)]
fn weakened_pokemon_do_no_damage() {
    const TEXT: &str = "このカードをつけているポケモンは、残りHPが「40」以下の相手のポケモンから、ワザのダメージを受けない。";
    for (before, damage) in [(26, 0), (25, 10)] {
        let opponent = Side::new().active(pokemon(EX).tools([CARD]));
        let you = Side::new().active(pokemon(PLAIN).counters(before));
        let mut game = with([]).tool(TEXT, you, opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("このカードをつけているポケモンは、ねむりまたはマヒでも、ワザが使える。")]
fn a_sleeping_pokemon_attacks() {
    const TEXT: &str = "このカードをつけているポケモンは、ねむりまたはマヒでも、ワザが使える。";
    for (condition, tools, usable) in [
        (SpecialCondition::Asleep, vec![CARD], 1),
        (SpecialCondition::Paralyzed, vec![CARD], 1),
        (SpecialCondition::Asleep, vec![], 0),
    ] {
        let active = pokemon(PLAIN).tools(tools).condition(condition);
        let you = Side::new().active(active).bench(LEAF);
        let mut game = with([]).tool(TEXT, you, plain());
        assert_eq!(attacks(&mut game), usable);
        assert!(!game.offers(Choice::Retreat));
    }
}

/// 公式 Q&A のツールジャマー。
#[effect_test(
    "このカードをつけているポケモンがバトル場にいるかぎり、相手のバトルポケモンについている「ポケモンのどうぐ」（「ツールジャマー」をのぞく）の効果は、すべてなくなる。"
)]
fn the_opponents_tool_does_not_work() {
    const TEXT: &str = "このカードをつけているポケモンがバトル場にいるかぎり、相手のバトルポケモンについている「ポケモンのどうぐ」（「ツールジャマー」をのぞく）の効果は、すべてなくなる。";
    const HELMET: &str = "このカードをつけているポケモンは、ねむりまたはマヒでも、ワザが使える。";
    for (jammer, usable) in [(vec![CARD], 0), (vec![], 1)] {
        let active = pokemon(PLAIN).tools([FIRST]);
        let you = Side::new().active(active.condition(SpecialCondition::Asleep));
        let opponent = Side::new().active(pokemon(EX).tools(jammer));
        let more = with([trainer(FIRST.0, TrainerKind::Tool, HELMET)]);
        let mut tool = trainer(CARD.0, TrainerKind::Tool, TEXT);
        if let CardData::Trainer(card) = &mut tool {
            card.name = "ツールジャマー".to_owned();
        }
        let mut game = more.game(holder(), tool, you, opponent);
        assert_eq!(attacks(&mut game), usable);
    }
}

#[effect_test(
    "このカードをつけている「ポケモンV」のHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたとき、ワザを使ったポケモンにダメカンを8個のせる。"
)]
fn a_pokemon_v_takes_revenge_at_full_hp() {
    const TEXT: &str = "このカードをつけている「ポケモンV」のHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたとき、ワザを使ったポケモンにダメカンを8個のせる。";
    for (target, before, after) in [(FIRST, 0, 8), (FIRST, 1, 0), (EX, 0, 0)] {
        let target = pokemon(target).counters(before).tools([CARD]);
        let opponent = Side::new().active(target).bench(LEAF);
        let more = with([strong(), v(FIRST, "ためすV")]);
        let mut game = more.tool(TEXT, Side::new().active(FOURTH), opponent);
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(counters(&game, YOU), after);
    }
}

// --- グッズとサポート ---

#[effect_test(
    "自分の山札を上から1枚見て、もとにもどす。のぞむなら、ウラになっている自分のサイドを1枚選び、自分の山札の上のカードと、ウラのまま入れ替える。"
)]
fn a_prize_may_be_swapped_after_looking() {
    const TEXT: &str = "自分の山札を上から1枚見て、もとにもどす。のぞむなら、ウラになっている自分のサイドを1枚選び、自分の山札の上のカードと、ウラのまま入れ替える。";
    for swaps in [true, false] {
        let you = plain().hand([CARD]).deck([LEAF, EX]).prizes([GRASS; 6]);
        let card = trainer(CARD.0, TrainerKind::Item, TEXT);
        let scenario = place(vec![], holder(), card, Side::new(), Side::new());
        let opponent = plain().prizes([FIRE; 6]).deck([FIRE; 6]);
        let mut game = scenario.you(you).opponent(opponent).build();
        game.play(CARD);
        if swaps {
            game.yes();
            let choice = game.decision().choices()[0];
            game.apply(choice);
        } else {
            game.no();
        }
        main_phase(&mut game);
        let top = if swaps { GRASS } else { LEAF };
        assert_eq!(from_top(&game, YOU), [top, EX]);
    }
}

/// 公式 Q&A のボールガイ：同じ名前は 1 枚だけ。3 枚より少なくてもよい。
#[effect_test(
    "自分の山札から、名前に「ボール」とつく、それぞれちがう名前のグッズを3枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn balls_of_different_names_are_searched() {
    const TEXT: &str = "自分の山札から、名前に「ボール」とつく、それぞれちがう名前のグッズを3枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let ball = |id, name| named_trainer(id, TrainerKind::Item, name);
    let more = [
        ball(FIRST, "スーパーボール"),
        ball(SECOND, "ハイパーボール"),
        ball(THIRD, "スーパーボール"),
    ];
    let you = plain().deck([FIRST, SECOND, THIRD, ITEM]);
    let mut game = with(more).item(TEXT, you, plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIRST, SECOND, THIRD]);
    pick(&mut game, FIRST);
    assert_eq!(offered(&mut game), [SECOND]);
    pick(&mut game, SECOND);
    game.decision();
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [FIRST, SECOND]);
}

#[effect_test(
    "自分の山札から、自分のトラッシュにあるポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn a_pokemon_named_like_a_discarded_one_is_searched() {
    const TEXT: &str = "自分の山札から、自分のトラッシュにあるポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    let more = [named_card(FIRST, "ふつうのポケモン")];
    let you = || plain().deck([FIRST, LEAF, FIRE]);
    let mut game = with(more.clone()).item(TEXT, you().discard([PLAIN, FIRE]), plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIRST]);
    answer(&mut game, &[FIRST]);
    assert_eq!(hand(&game, YOU), [FIRST]);
    let mut game = with(more).item(TEXT, you().discard([FIRE]), plain());
    assert!(!playable(&mut game));
}

/// 公式 Q&A のすごいきずぐすり。
#[effect_test(
    "自分のポケモンを1匹選び、HPを「120」回復する。その後、そのポケモンについているエネルギーを2個選び、トラッシュする。（エネルギーが2個ついていないポケモンには使えない。）"
)]
fn healing_costs_two_energies() {
    const TEXT: &str = "自分のポケモンを1匹選び、HPを「120」回復する。その後、そのポケモンについているエネルギーを2個選び、トラッシュする。（エネルギーが2個ついていないポケモンには使えない。）";
    let hurt = |count| {
        pokemon(PLAIN)
            .counters(count)
            .energies([FIRE, GRASS, WATER])
    };
    let you = Side::new().active(hurt(15));
    let game = with([]).played(TEXT, you, plain(), &[FIRE, WATER]);
    assert_eq!((counters(&game, YOU), attached(&game, YOU)), (3, vec![1]));
    let one = pokemon(PLAIN).counters(3).energies([FIRE]);
    for active in [hurt(0), one] {
        let mut game = with([]).item(TEXT, Side::new().active(active), plain());
        assert!(!playable(&mut game));
    }
}

#[effect_test(
    "このカードは、自分のサイドの残り枚数が、相手より多いときにしか使えない。 この番、自分が使えるサポートの枚数は3枚になる。（このカードをふくむ。）"
)]
fn three_supporters_are_used_in_a_turn() {
    const TEXT: &str = "このカードは、自分のサイドの残り枚数が、相手より多いときにしか使えない。 この番、自分が使えるサポートの枚数は3枚になる。（このカードをふくむ。）";
    let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
    let you = || plain().hand([CARD, FIRST, FIRST, FIRST]).deck([FIRE; 12]);
    let more = || vec![drawer(FIRST)];
    let mut game = left((6, 5), more(), holder(), card.clone(), (you(), plain()));
    game.play(CARD);
    game.play(FIRST);
    game.play(FIRST);
    let last = game.in_hand(YOU, FIRST);
    assert!(!game.offers(Choice::Play { card: last }));
    let mut game = left((6, 6), more(), holder(), card, (you(), plain()));
    assert!(!playable(&mut game));
}

// --- 特殊エネルギー ---

/// 公式 Q&A のリゲインエネルギー：2 枚なら 200。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。 このカードをつけている「ポケモンV」を、手札から出したポケモンに進化させるたび、そのポケモンのHPを「100」回復する。"
)]
fn a_pokemon_v_recovers_when_it_evolves() {
    const TEXT: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。 このカードをつけている「ポケモンV」を、手札から出したポケモンに進化させるたび、そのポケモンのHPを「100」回復する。";
    let tags = [CardTag::V, CardTag::VMax, CardTag::RuleBox];
    let vmax = tagged(
        evolution(SECOND, "ためすVMAX", Stage::Stage1, "ためすV"),
        tags,
    );
    let more = [
        v(FIRST, "ためすV"),
        CardData::Pokemon(vmax),
        special(THIRD, "リゲインエネルギー", TEXT),
    ];
    for (energies, after) in [(1, 15), (2, 5)] {
        let active = pokemon(FIRST).counters(25).energies(vec![THIRD; energies]);
        let you = Side::new().active(active).hand([SECOND]);
        let mut game = with(more.clone()).ability(NOT_TESTED, you, plain());
        evolve(&mut game, SECOND);
        // 2 枚なら、はたらく順番を選ぶ
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(counters(&game, YOU), after);
    }
    let active = pokemon(PLAIN).counters(25).energies([THIRD]);
    let you = Side::new().active(active).hand([STAGE1]);
    let mut game = with(more).ability(NOT_TESTED, you, plain());
    evolve(&mut game, STAGE1);
    assert_eq!(counters(&game, YOU), 25);
}
