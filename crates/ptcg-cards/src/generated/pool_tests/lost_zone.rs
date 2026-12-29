//! ロストゾーンに置くカードと、その枚数を見るカード（#283）。

use ptcg_engine::testing::Scenario;

use super::*;

/// [`HOLDER`] が `text` のワザを使う場面。
fn attacker(damage: Option<(u16, Option<DamageMark>)>, text: &str, you: Side, on: Side) -> Game {
    scenario(with_text(damage, text), no_card(), you, on).build()
}

/// `text` のトレーナーズを、手札に持つ場面。
fn trainer_scene(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Scenario {
    let card = trainer(CARD.0, kind, text);
    scenario(holder(), card, you.hand([CARD]), opponent)
}

fn lost(game: &Game, player: PlayerId) -> Vec<CardId> {
    sorted(game.ids(player, Zone::LostZone))
}

fn me() -> Side {
    Side::new().active(HOLDER)
}

fn holding(energies: impl IntoIterator<Item = CardId>) -> Side {
    Side::new().active(pokemon(HOLDER).energies(energies))
}

fn can_play(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

// --- 山札を見て、残りをロストゾーンに置く ---

/// 残ったカードは、相手にも見える。
#[effect_test(
    "自分の山札を上から5枚見て、その中からカードを3枚選び、手札に加える。残りのカードはロストゾーンに置く。"
)]
fn the_rest_of_the_seen_cards_is_lost() {
    const TEXT: &str = "自分の山札を上から5枚見て、その中からカードを3枚選び、手札に加える。残りのカードはロストゾーンに置く。";
    let deck = [FIRE, GRASS, ITEM, TOOL, SUPPORTER, WATER];
    let you = plain().deck(deck);
    let mut game = trainer_scene(TrainerKind::Supporter, TEXT, you, plain()).build();
    play(&mut game);
    assert_eq!(offered(&mut game).len(), 5);
    for id in [FIRE, ITEM, SUPPORTER] {
        must_pick(&mut game, id);
    }
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), sorted(vec![FIRE, ITEM, SUPPORTER]));
    assert_eq!(lost(&game, YOU), sorted(vec![GRASS, TOOL]));
    assert_eq!(discard(&game, YOU), [CARD]);
    assert_eq!(game.ids(YOU, Zone::Deck), [WATER]);
    let seen = game.state().observe(OPPONENT);
    assert_eq!(seen.player(YOU).lost_zone().len(), 2);

    // 3 枚以下なら、すべて手札に加える
    let few = plain().deck([FIRE, GRASS]);
    let mut game = trainer_scene(TrainerKind::Supporter, TEXT, few, plain()).build();
    play(&mut game);
    answer(&mut game, &[FIRE, GRASS]);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), sorted(vec![FIRE, GRASS]));
    assert!(lost(&game, YOU).is_empty());
}

#[effect_test(
    "自分の山札を上から4枚見て、その中からカードを2枚選び、手札に加える。残りのカードはロストゾーンに置く。"
)]
fn an_attack_loses_the_rest_of_the_seen_cards() {
    const TEXT: &str = "自分の山札を上から4枚見て、その中からカードを2枚選び、手札に加える。残りのカードはロストゾーンに置く。";
    let you = me().deck([FIRE, GRASS, ITEM, TOOL, WATER]);
    let mut game = attacker(None, TEXT, you, plain());
    game.use_attack(0);
    must_pick(&mut game, GRASS);
    must_pick(&mut game, TOOL);
    game.decision();
    assert_eq!(hand(&game, YOU), sorted(vec![GRASS, TOOL]));
    assert_eq!(lost(&game, YOU), sorted(vec![FIRE, ITEM]));
}

#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードはロストゾーンに置く。"
)]
fn an_ability_of_the_active_pokemon_loses_the_other_card() {
    const TEXT: &str = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードはロストゾーンに置く。";
    let deck = [FIRE, GRASS, WATER];
    let mut game = holder_game(
        with_ability(TEXT),
        HOLDER.into(),
        Side::new().deck(deck),
        plain(),
    );
    activate(&mut game);
    must_pick(&mut game, GRASS);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [GRASS]);
    assert_eq!(lost(&game, YOU), [FIRE]);
    assert_eq!(ability_offered(&mut game), None);

    let you = plain().bench(HOLDER).deck(deck);
    let mut benched = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    assert_eq!(ability_offered(&mut benched), None);
}

// --- トレーナーズ ---

/// 公式 Q&A のロストスイーパー：動かすどうぐもスタジアムも無いときと、手札がこのカードだけのときは使えない。
#[effect_test(
    "このカードは、自分の手札を1枚、ロストゾーンに置かなければ使えない。 おたがいの場のポケモンについている「ポケモンのどうぐ」と場に出ている「スタジアム」の中から1枚選び、ロストゾーンに置く。"
)]
fn a_tool_or_a_stadium_is_lost_for_a_card_in_hand() {
    const TEXT: &str = "このカードは、自分の手札を1枚、ロストゾーンに置かなければ使えない。 おたがいの場のポケモンについている「ポケモンのどうぐ」と場に出ている「スタジアム」の中から1枚選び、ロストゾーンに置く。";
    let theirs = || Side::new().active(pokemon(PLAIN).tools([TOOL]));
    let scene =
        |you: Side, opponent: Side| trainer_scene(TrainerKind::Item, TEXT, you, opponent).build();
    let mut alone = scene(plain(), theirs());
    assert!(!can_play(&mut alone));
    let mut nothing = scene(plain().hand([FIRE]), plain());
    assert!(!can_play(&mut nothing));

    let mut tool = scene(plain().hand([FIRE, GRASS]), theirs());
    play(&mut tool);
    assert_eq!(offered(&mut tool), sorted(vec![FIRE, GRASS]));
    pick(&mut tool, GRASS);
    answer(&mut tool, &[TOOL]);
    main_phase(&mut tool);
    assert_eq!(lost(&tool, YOU), [GRASS]);
    assert_eq!(lost(&tool, OPPONENT), [TOOL]);
    assert_eq!(discard(&tool, YOU), [CARD]);

    // 相手のスタジアムは、相手のロストゾーンに置く
    let mut both = scene(plain().hand([FIRE]), theirs().stadium(OTHER_FIELD));
    play(&mut both);
    pick(&mut both, FIRE);
    both.choose_option(1);
    answer(&mut both, &[OTHER_FIELD]);
    main_phase(&mut both);
    assert_eq!(lost(&both, OPPONENT), [OTHER_FIELD]);
    assert_eq!(both.active(OPPONENT).tools().len(), 1);
    assert_eq!(both.state().zones(OPPONENT).stadium(), None);
}

/// 公式 Q&A のロストシティ：ポケモンのカードだけをロストゾーンに置き、サイドはとる。
#[effect_test(
    "おたがいのポケモンがきぜつするたび、そのポケモンはトラッシュせずに、ロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）"
)]
fn a_stadium_loses_the_knocked_out_pokemon_of_both_players() {
    const TEXT: &str = "おたがいのポケモンがきぜつするたび、そのポケモンはトラッシュせずに、ロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）";
    let mut user = holder();
    user.attacks
        .push(attack(Some((100, None)), "このポケモンにも30ダメージ。"));
    let stadium = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let mine = pokemon(HOLDER).energies([FIRE]).counters(19);
    let theirs = pokemon(PLAIN).energies([GRASS]).tools([TOOL]).counters(29);
    let you = Side::new().active(mine).bench(PLAIN).stadium(CARD);
    let opponent = Side::new().active(theirs).bench(PLAIN);
    let mut game = scenario(user, stadium, you, opponent).build();
    game.use_attack(0);
    finish_knock_outs(&mut game);
    assert_eq!(lost(&game, YOU), [HOLDER]);
    assert_eq!(discard(&game, YOU), [FIRE]);
    assert_eq!(lost(&game, OPPONENT), [PLAIN]);
    assert_eq!(discard(&game, OPPONENT), sorted(vec![GRASS, TOOL]));
    assert_eq!(game.state().zones(YOU).prizes().len(), 5);
}

// --- ロストゾーンの枚数 ---

/// あとから場に出たポケモンも受ける。「ポケモンV」でない相手のダメージは変わらない。
#[effect_test(
    "このカードは、自分のロストゾーンにカードが10枚以上あるときにしか使えない。 次の相手の番、自分のポケモン全員が、相手の「ポケモンV」から受けるワザのダメージは「-120」される。（新しく場に出したポケモンもふくむ。）"
)]
fn a_supporter_with_ten_lost_cards_weakens_the_attacks_of_v() {
    const TEXT: &str = "このカードは、自分のロストゾーンにカードが10枚以上あるときにしか使えない。 次の相手の番、自分のポケモン全員が、相手の「ポケモンV」から受けるワザのダメージは「-120」される。（新しく場に出したポケモンもふくむ。）";
    for (count, is_v, left) in [(9, true, None), (10, true, Some(1)), (11, false, Some(13))] {
        let mut hitter = named(FIRST, "なぐるポケモン", 200);
        hitter.attacks = vec![attack(Some((130, None)), "")];
        if is_v {
            hitter = tagged(hitter, [CardTag::V, CardTag::RuleBox]);
        }
        let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
        let you = plain()
            .hand([CARD])
            .deck([FIRE; 3])
            .lost_zone(vec![FIRE; count]);
        let opponent = Side::new().active(FIRST);
        let more = vec![CardData::Pokemon(hitter)];
        let mut game = place(more, holder(), card, you, opponent).build();
        // 相手のロストゾーンは数えない
        assert_eq!(can_play(&mut game), left.is_some(), "{count}");
        let Some(left) = left else { continue };
        play(&mut game);
        game.end_turn();
        game.decision();
        hit(&mut game);
        assert_eq!(counters(&game, YOU), left);
    }
}

/// 公式 Q&A のミラージュゲート：つける先は好きなように選べる。
#[effect_test(
    "このカードは、自分のロストゾーンにカードが7枚以上あるときにしか使えない。 自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、自分のポケモンに好きなようにつける。そして山札を切る。"
)]
fn an_item_with_seven_lost_cards_attaches_energies_of_different_types() {
    const TEXT: &str = "このカードは、自分のロストゾーンにカードが7枚以上あるときにしか使えない。 自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、自分のポケモンに好きなようにつける。そして山札を切る。";
    let scene = |yours: usize, theirs: usize| {
        let you = plain().bench(HOLDER).deck([FIRE, FIRE, GRASS, ITEM]);
        let you = you.lost_zone(vec![FIRE; yours]);
        let opponent = plain().lost_zone(vec![FIRE; theirs]);
        trainer_scene(TrainerKind::Item, TEXT, you, opponent).build()
    };
    assert!(!can_play(&mut scene(6, 10)));
    let mut game = scene(7, 0);
    play(&mut game);
    assert_eq!(offered(&mut game), sorted(vec![FIRE, GRASS]));
    pick(&mut game, FIRE);
    assert_eq!(offered(&mut game), [GRASS]);
    pick(&mut game, GRASS);
    answer(&mut game, &[FIRE, PLAIN, HOLDER]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [1, 1]);
}

#[effect_test(
    "このワザは、自分のロストゾーンにカードが10枚以上あるときにしか使えない。ダメカン12個を、相手のポケモンに好きなようにのせる。"
)]
fn an_attack_needs_ten_lost_cards() {
    const TEXT: &str = "このワザは、自分のロストゾーンにカードが10枚以上あるときにしか使えない。ダメカン12個を、相手のポケモンに好きなようにのせる。";
    let scene = |count| attacker(None, TEXT, me().lost_zone(vec![FIRE; count]), plain());
    assert!(scene(9).offered_attacks().is_empty());
    let mut game = scene(10);
    game.use_attack(0);
    while matches!(game.waiting(), (YOU, DecisionKind::EffectChoice { .. })) {
        pick(&mut game, PLAIN);
    }
    assert_eq!(counters(&game, OPPONENT), 12);
}

#[effect_test(
    "このワザは、自分のロストゾーンにカードが10枚以上あるときにしか使えない。相手のバトルポケモンをきぜつさせる。［対戦中、自分はVSTARパワーを1回しか使えない。］"
)]
fn a_vstar_power_needs_ten_lost_cards() {
    const TEXT: &str = "このワザは、自分のロストゾーンにカードが10枚以上あるときにしか使えない。相手のバトルポケモンをきぜつさせる。［対戦中、自分はVSTARパワーを1回しか使えない。］";
    let on = || plain().bench(BEE);
    let scene = |count| attacker(None, TEXT, me().lost_zone(vec![FIRE; count]), on());
    assert!(scene(9).offered_attacks().is_empty());
    let mut game = scene(10);
    game.use_attack(0);
    finish_knock_outs(&mut game);
    assert_eq!(discard(&game, OPPONENT), [PLAIN]);
}

/// 公式 Q&A のウッウ「ロストプロバイド」：無色でないエネルギーもいらない。
#[effect_test(
    "自分のロストゾーンにカードが4枚以上あるなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。"
)]
fn attacks_are_free_with_four_lost_cards() {
    const TEXT: &str = "自分のロストゾーンにカードが4枚以上あるなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。";
    let game = |yours: usize, theirs: usize| {
        let mut user = with_ability(TEXT);
        user.attacks[0].cost = vec![EnergyType::Water, EnergyType::Colorless];
        let you = Side::new().lost_zone(vec![FIRE; yours]);
        let opponent = plain().lost_zone(vec![FIRE; theirs]);
        holder_game(user, HOLDER.into(), you, opponent)
    };
    assert!(game(3, 4).offered_attacks().is_empty());
    assert_eq!(game(4, 0).offered_attacks(), [0]);
}

// --- ダメージ ---

/// 1 枚も選ばなくてもよい。置いたあとは、もう数えられない。
#[effect_test(
    "自分のトラッシュにある「ポケモンのどうぐ」を好きなだけロストゾーンに置き、その枚数×40ダメージ追加。"
)]
fn tools_in_the_discard_are_lost_for_damage() {
    const TEXT: &str = "自分のトラッシュにある「ポケモンのどうぐ」を好きなだけロストゾーンに置き、その枚数×40ダメージ追加。";
    let scene = || {
        let you = me().discard([TOOL, TOOL, TOOL, ITEM]);
        attacker(Some((40, PLUS)), TEXT, you, plain())
    };
    let mut two = scene();
    two.use_attack(0);
    assert_eq!(offered(&mut two), [TOOL]);
    pick(&mut two, TOOL);
    pick(&mut two, TOOL);
    two.done();
    two.decision();
    assert_eq!(counters(&two, OPPONENT), 12);
    assert_eq!(lost(&two, YOU), [TOOL, TOOL]);
    assert_eq!(discard(&two, YOU), sorted(vec![TOOL, ITEM]));

    let mut none = scene();
    none.use_attack(0);
    none.done();
    none.decision();
    assert_eq!(counters(&none, OPPONENT), 4);
}

#[effect_test("おたがいのロストゾーンにある「ポケモンのどうぐ」の枚数×20ダメージ。")]
fn damage_counts_the_lost_tools_of_both_players() {
    const TEXT: &str = "おたがいのロストゾーンにある「ポケモンのどうぐ」の枚数×20ダメージ。";
    let you = me().lost_zone([TOOL, FIRE, TOOL]).discard([TOOL]);
    let mut game = attacker(Some((20, TIMES)), TEXT, you, plain().lost_zone([TOOL]));
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 6);
}

/// 公式 Q&A のマフォクシーV：相手のベンチにポケモンがいなくても、エネルギーをロストゾーンに置く。
#[effect_test(
    "このポケモンについているエネルギーを2個、ロストゾーンに置き、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn two_energies_are_lost_with_a_hit_on_the_bench() {
    const TEXT: &str = "このポケモンについているエネルギーを2個、ロストゾーンに置き、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for benched in [false, true] {
        let on = if benched { plain().bench(BEE) } else { plain() };
        let you = holding([FIRE, GRASS, WATER]);
        let mut game = attacker(Some((120, None)), TEXT, you, on);
        hit(&mut game);
        answer(&mut game, &[FIRE, WATER]);
        while matches!(game.waiting(), (_, DecisionKind::TakePrize { .. })) {
            game.take_prize(0);
        }
        assert_eq!(counters(&game, OPPONENT), 12);
        assert_eq!(lost(&game, YOU), sorted(vec![FIRE, WATER]));
        assert_eq!(attached(&game, YOU), [1]);
    }
}

// --- 場のカード ---

#[effect_test("このポケモンと、ついているすべてのカードを、ロストゾーンに置く。")]
fn a_pokemon_loses_itself_with_every_attached_card() {
    const TEXT: &str = "このポケモンと、ついているすべてのカードを、ロストゾーンに置く。";
    let user = pokemon(HOLDER).energies([FIRE]).tools([TOOL]);
    let you = Side::new().active(user).bench(PLAIN);
    let mut game = attacker(Some((60, None)), TEXT, you, plain());
    game.use_attack(0);
    finish_knock_outs(&mut game);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 6);
    assert_eq!(lost(&game, YOU), sorted(vec![HOLDER, FIRE, TOOL]));
    assert!(discard(&game, YOU).is_empty());
    // きぜつではないので、サイドはとられない
    assert_eq!(game.state().zones(OPPONENT).prizes().len(), 6);
}

#[effect_test("このポケモンについているエネルギーをすべて、ロストゾーンに置く。")]
fn every_energy_of_the_user_is_lost() {
    const TEXT: &str = "このポケモンについているエネルギーをすべて、ロストゾーンに置く。";
    let you = holding([FIRE, SPECIAL]).bench(pokemon(PLAIN).energies([FIRE]));
    let mut game = attacker(Some((100, None)), TEXT, you, plain());
    hit(&mut game);
    assert_eq!(lost(&game, YOU), sorted(vec![FIRE, SPECIAL]));
    assert_eq!(attached(&game, YOU), [0, 1]);
}

#[effect_test("相手のバトルポケモンについているエネルギーを1個選び、ロストゾーンに置く。")]
fn an_energy_of_the_opponents_active_is_lost() {
    const TEXT: &str = "相手のバトルポケモンについているエネルギーを1個選び、ロストゾーンに置く。";
    let on = Side::new().active(pokemon(PLAIN).energies([FIRE, GRASS]));
    let on = on.bench(pokemon(PLAIN).energies([WATER]));
    let mut game = attacker(Some((30, None)), TEXT, me(), on);
    game.use_attack(0);
    assert_eq!(offered(&mut game), sorted(vec![FIRE, GRASS]));
    must_pick(&mut game, GRASS);
    game.decision();
    assert_eq!(lost(&game, OPPONENT), [GRASS]);
    assert_eq!(attached(&game, OPPONENT), [1, 1]);
}

#[effect_test("相手の場のポケモンについている特殊エネルギーを1個選び、ロストゾーンに置く。")]
fn a_special_energy_of_the_opponent_is_lost() {
    const TEXT: &str =
        "相手の場のポケモンについている特殊エネルギーを1個選び、ロストゾーンに置く。";
    let energy = CardData::SpecialEnergy(SpecialEnergy {
        id: FIRST,
        name: "あらしエネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: "このカードは、ポケモンについているかぎり、超エネルギー1個ぶんとしてはたらく。このカードを手札から超ポケモンにつけたとき、自分の山札から超タイプのたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。".to_owned(),
    });
    let on = Side::new().active(pokemon(PLAIN).energies([FIRE]));
    let on = on.bench(pokemon(PLAIN).energies([FIRST, GRASS]));
    let holder = with_text(Some((30, None)), TEXT);
    let mut game = place(vec![energy], holder, no_card(), me(), on).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRST]);
    must_pick(&mut game, FIRST);
    game.decision();
    assert_eq!(lost(&game, OPPONENT), [FIRST]);
    assert_eq!(attached(&game, OPPONENT), [1, 1]);
}

/// 公式 Q&A のギラティナVSTAR「ロストインパクト」：ベンチポケモンのエネルギーも選べる。
#[effect_test("自分の場のポケモンについているエネルギーを2個選び、ロストゾーンに置く。")]
fn two_energies_on_the_own_field_are_lost() {
    const TEXT: &str = "自分の場のポケモンについているエネルギーを2個選び、ロストゾーンに置く。";
    let you = holding([FIRE, GRASS]).bench(pokemon(PLAIN).energies([WATER]));
    let mut game = attacker(Some((280, None)), TEXT, you, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), sorted(vec![FIRE, GRASS, WATER]));
    must_pick(&mut game, WATER);
    must_pick(&mut game, FIRE);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 28);
    assert_eq!(lost(&game, YOU), sorted(vec![WATER, FIRE]));
    assert_eq!(attached(&game, YOU), [1, 0]);
}

// --- 山札、手札、トラッシュ ---

#[effect_test("相手の山札を上から1枚、ロストゾーンに置く。")]
fn the_top_card_of_the_opponents_deck_is_lost() {
    let text = "相手の山札を上から1枚、ロストゾーンに置く。";
    let mut game = attacker(Some((30, None)), text, me(), plain());
    hit(&mut game);
    assert_eq!(lost(&game, OPPONENT), [FIRE]);
    // 番の始めに 1 枚引いている
    assert_eq!(deck_size(&game, OPPONENT), 4);
}

/// 山札が足りなければ、あるだけ置く。
#[effect_test("自分の山札を上から3枚、ロストゾーンに置く。")]
fn the_top_cards_of_the_own_deck_are_lost() {
    const TEXT: &str = "自分の山札を上から3枚、ロストゾーンに置く。";
    for (deck, expected) in [
        (vec![FIRE, GRASS, ITEM, TOOL], vec![FIRE, GRASS, ITEM]),
        (vec![FIRE, GRASS], vec![FIRE, GRASS]),
    ] {
        let mut game = attacker(Some((30, None)), TEXT, me().deck(deck), plain());
        hit(&mut game);
        assert_eq!(lost(&game, YOU), sorted(expected));
        assert!(discard(&game, YOU).is_empty());
    }
}

#[effect_test("相手のトラッシュにある好きなカードを2枚、ロストゾーンに置く。")]
fn two_cards_of_the_opponents_discard_are_lost() {
    const TEXT: &str = "相手のトラッシュにある好きなカードを2枚、ロストゾーンに置く。";
    let on = plain().discard([ITEM, FIRE, PLAIN]);
    let mut game = attacker(Some((30, None)), TEXT, me(), on);
    game.use_attack(0);
    must_pick(&mut game, PLAIN);
    must_pick(&mut game, ITEM);
    game.decision();
    assert_eq!(lost(&game, OPPONENT), sorted(vec![PLAIN, ITEM]));
    assert_eq!(discard(&game, OPPONENT), [FIRE]);
}

/// 「手札に加えられず、山札にもどせない」カード。
const STAYS: &str = "おたがいのポケモン（「ルールを持つポケモン」をのぞく）全員は、相手の「ポケモンex・V」からワザのダメージを受けない。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。";

/// 手札にも山札にももどせないカードも選べるので、2 枚あれば必ず 2 枚を選ぶ（公式 Q&A のキリンリキ「ロストおくり」）。
#[test]
fn cards_that_stay_in_the_discard_can_be_lost() {
    const TEXT: &str = "相手のトラッシュにある好きなカードを2枚、ロストゾーンに置く。";
    let card = trainer(CARD.0, TrainerKind::Stadium, STAYS);
    let on = plain().discard([CARD, FIRE]);
    let mut game = scenario(with_text(Some((30, None)), TEXT), card, me(), on).build();
    game.use_attack(0);
    must_pick(&mut game, CARD);
    must_pick(&mut game, FIRE);
    game.decision();
    assert_eq!(lost(&game, OPPONENT), sorted(vec![CARD, FIRE]));
    assert!(discard(&game, OPPONENT).is_empty());
}

/// 選んだカードは、オモテにして置く。
#[effect_test("相手の手札からオモテを見ないで1枚選び、ロストゾーンに置く。")]
fn an_unseen_card_of_the_opponents_hand_is_lost() {
    const TEXT: &str = "相手の手札からオモテを見ないで1枚選び、ロストゾーンに置く。";
    let mut game = attacker(Some((30, None)), TEXT, me(), plain().hand([ITEM]));
    game.use_attack(0);
    while matches!(game.waiting(), (YOU, DecisionKind::EffectChoice { .. })) {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_eq!(lost(&game, OPPONENT), [ITEM]);
    let seen = game.state().observe(YOU);
    assert_eq!(seen.player(OPPONENT).lost_zone()[0].id(), ITEM);
}

// --- 特性 ---

/// 公式 Q&A のガメノデス「ロストブロック」：このポケモンがきぜつしたときのサイドは、手札に加える。
#[effect_test("このポケモンがいるかぎり、相手がとるサイドは、手札には加えず、ロストゾーンに置く。")]
fn the_prizes_the_opponent_takes_are_lost() {
    const TEXT: &str =
        "このポケモンがいるかぎり、相手がとるサイドは、手札には加えず、ロストゾーンに置く。";
    for blocked in [false, true] {
        let (weak, other) = if blocked {
            (PLAIN, HOLDER)
        } else {
            (HOLDER, PLAIN)
        };
        let counters = if blocked { 29 } else { 19 };
        let opponent = Side::new().active(pokemon(weak).counters(counters));
        let opponent = opponent.bench(other);
        let you = plain();
        let mut game = scenario(with_ability(TEXT), no_card(), you, opponent).build();
        game.use_attack(0);
        finish_knock_outs(&mut game);
        let (gone, taken) = if blocked { (1, 0) } else { (0, 1) };
        assert_eq!(lost(&game, YOU).len(), gone);
        assert_eq!(hand(&game, YOU).len(), taken);
    }
}

/// 公式 Q&A のジュペッタ「にんぎょうくよう」：進化前のカードもロストゾーンに置く。トラッシュにサポートが
/// 無ければ使えず、ベンチにポケモンがいなくても使える。
#[effect_test(
    "自分の番に1回使える。自分のトラッシュからサポートを1枚選び、相手に見せて、手札に加える。その後、このポケモンをロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）"
)]
fn a_supporter_comes_back_for_the_pokemon() {
    const TEXT: &str = "自分の番に1回使える。自分のトラッシュからサポートを1枚選び、相手に見せて、手札に加える。その後、このポケモンをロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）";
    let scene = |discard: Vec<CardId>, bench: bool| {
        let user = pokemon(HOLDER).energies([FIRE]).tools([TOOL]);
        let you = Side::new().discard(discard);
        let you = if bench { you.bench(PLAIN) } else { you };
        holder_game(with_ability(TEXT), user, you, plain())
    };
    assert_eq!(ability_offered(&mut scene(vec![ITEM], true)), None);

    let mut game = scene(vec![ITEM, SUPPORTER], true);
    activate(&mut game);
    must_pick(&mut game, SUPPORTER);
    finish_knock_outs(&mut game);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [SUPPORTER]);
    assert_eq!(lost(&game, YOU), [HOLDER]);
    assert_eq!(discard(&game, YOU), sorted(vec![ITEM, FIRE, TOOL]));

    let mut last = scene(vec![SUPPORTER], false);
    activate(&mut last);
    must_pick(&mut last, SUPPORTER);
    assert_eq!(last.outcome(), Outcome::Win(OPPONENT));
}
