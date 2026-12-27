//! ワザ。

use super::*;

/// [`HOLDER`] が、`text` のワザを使う場面。
fn fight(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    active: PokemonSpec,
    you: Side,
    opponent: Side,
) -> Game {
    holder_game(with_text(damage, text), active, you, opponent)
}

/// `cards` も使う [`fight`]。コインの面は `coins`。
fn fight_with(
    cards: Vec<CardData>,
    holder: Pokemon,
    active: PokemonSpec,
    coins: &[CoinFace],
    you: Side,
    opponent: Side,
) -> Game {
    let scenario = place(cards, holder, no_card(), you.active(active), opponent);
    scenario.coins(coins.iter().copied()).build()
}

/// `cards` も使い、ワザを使ったときのダメカンの数。
fn damage_with(
    cards: Vec<CardData>,
    printed: (u16, Option<DamageMark>),
    text: &str,
    active: impl Into<PokemonSpec>,
    you: Side,
    opponent: Side,
) -> u16 {
    let holder = with_text(Some(printed), text);
    let mut game = fight_with(cards, holder, active.into(), &[], you, opponent);
    hit(&mut game);
    counters(&game, OPPONENT)
}

fn damage_of(
    printed: (u16, Option<DamageMark>),
    text: &str,
    active: impl Into<PokemonSpec>,
    you: Side,
    opponent: Side,
) -> u16 {
    damage_with(Vec::new(), printed, text, active, you, opponent)
}

fn weak_to_fire(mut pokemon: Pokemon) -> Pokemon {
    pokemon.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    pokemon
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

// --- エネルギーをつける、つけ替える ---

#[effect_test(
    "おたがいのプレイヤーは、のぞむなら、それぞれ自分の手札から基本エネルギーを3枚まで選び、自分のポケモンに好きなようにつける。（相手から行う。）"
)]
fn both_players_attach_from_their_hands_starting_with_the_opponent() {
    const TEXT: &str = "おたがいのプレイヤーは、のぞむなら、それぞれ自分の手札から基本エネルギーを3枚まで選び、自分のポケモンに好きなようにつける。（相手から行う。）";
    let you = Side::new().hand([FIRE, GRASS]).bench(LEAF);
    let opponent = plain().hand([FIRE; 4]).bench(EX);
    let mut game = fight(None, TEXT, HOLDER.into(), you, opponent);
    game.use_attack(0);
    attach_everything(&mut game, OPPONENT, EX);
    assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 1);
    attach_everything(&mut game, YOU, LEAF);
    assert_eq!(attached(&game, OPPONENT), [0, 3]);
    assert_eq!(attached(&game, YOU), [0, 2]);
}

#[effect_test(
    "相手のポケモン全員についているエネルギーの数ぶんまで、自分のトラッシュから「基本雷エネルギー」を選び、自分の雷ポケモンに好きなようにつける。"
)]
fn as_many_energies_as_the_opponent_has_come_back() {
    const TEXT: &str = "相手のポケモン全員についているエネルギーの数ぶんまで、自分のトラッシュから「基本雷エネルギー」を選び、自分の雷ポケモンに好きなようにつける。";
    let you = Side::new()
        .bench(SPARK)
        .discard([LIGHTNING, LIGHTNING, LIGHTNING, FIRE]);
    let opponent = Side::new().active(pokemon(PLAIN).energies([FIRE]));
    let opponent = opponent.bench(pokemon(EX).energies([GRASS]));
    let mut game = fight(None, TEXT, HOLDER.into(), you, opponent);
    game.use_attack(0);
    attach_everything(&mut game, YOU, SPARK);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 2]);
}

#[effect_test(
    "コインを3回投げ、オモテの数ぶんまで、自分のトラッシュから「基本雷エネルギー」を選び、ベンチポケモンに好きなようにつける。"
)]
fn heads_charge_the_bench_with_one_type() {
    const TEXT: &str = "コインを3回投げ、オモテの数ぶんまで、自分のトラッシュから「基本雷エネルギー」を選び、ベンチポケモンに好きなようにつける。";
    let holder = || with_text(None, TEXT);
    let you = || Side::new().discard([LIGHTNING, LIGHTNING, LIGHTNING, FIRE]);
    let coins = [Heads, Heads, Tails];
    let bench = you().bench(LEAF);
    let mut game = fight_with(Vec::new(), holder(), HOLDER.into(), &coins, bench, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [LIGHTNING]);
    attach_everything(&mut game, YOU, LEAF);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 2]);
    // ベンチポケモンがいなければ、何も起きない。
    let mut game = fight_with(Vec::new(), holder(), HOLDER.into(), &coins, you(), plain());
    hit(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard).len(), 4);
}

#[effect_test(
    "コインを3回投げ、オモテの数ぶんまで、自分のトラッシュから基本エネルギーを選び、ベンチポケモンに好きなようにつける。"
)]
fn heads_charge_the_bench_with_any_basic_energy() {
    const TEXT: &str = "コインを3回投げ、オモテの数ぶんまで、自分のトラッシュから基本エネルギーを選び、ベンチポケモンに好きなようにつける。";
    let you = Side::new().discard([FIRE, LIGHTNING, SPECIAL]).bench(LEAF);
    let holder = with_text(None, TEXT);
    let mut game = fight_with(Vec::new(), holder, HOLDER.into(), &[Heads; 3], you, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRE, LIGHTNING]);
    attach_everything(&mut game, YOU, LEAF);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 2]);
}

#[effect_test(
    "自分の場のポケモンについている超エネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。"
)]
fn energies_of_a_type_are_rearranged() {
    const TEXT: &str = "自分の場のポケモンについている超エネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。";
    let active = pokemon(HOLDER).energies([PSYCHIC, FIRE]);
    let you = Side::new()
        .bench(pokemon(LEAF).energies([PSYCHIC]))
        .bench(EX);
    let mut game = fight(Some((170, None)), TEXT, active, you, plain());
    game.use_attack(0);
    attach_everything(&mut game, YOU, EX);
    game.decision();
    assert_eq!(attached(&game, YOU), [1, 0, 2]);
}

#[effect_test(
    "自分の場のポケモンについているエネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。"
)]
fn all_energies_are_rearranged() {
    const TEXT: &str = "自分の場のポケモンについているエネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。";
    let active = pokemon(HOLDER).energies([PSYCHIC, FIRE]);
    let you = Side::new()
        .bench(pokemon(LEAF).energies([SPECIAL]))
        .bench(EX);
    let mut game = fight(Some((110, None)), TEXT, active, you, plain());
    game.use_attack(0);
    attach_everything(&mut game, YOU, EX);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 0, 3]);
}

#[effect_test(
    "自分の手札から「基本超エネルギー」を2枚まで選び、自分のポケモンに好きなようにつける。"
)]
fn two_energies_from_the_hand_are_attached() {
    const TEXT: &str =
        "自分の手札から「基本超エネルギー」を2枚まで選び、自分のポケモンに好きなようにつける。";
    let you = Side::new()
        .hand([PSYCHIC, PSYCHIC, PSYCHIC, FIRE])
        .bench(LEAF);
    let mut game = fight(None, TEXT, HOLDER.into(), you, plain());
    game.use_attack(0);
    attach_everything(&mut game, YOU, LEAF);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 2]);
}

#[effect_test(
    "自分の山札から「基本悪エネルギー」を2枚まで選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンをどくにする。"
)]
fn attaching_from_the_deck_poisons_this_pokemon() {
    const TEXT: &str = "自分の山札から「基本悪エネルギー」を2枚まで選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンをどくにする。";
    for found in [0, 1, 2] {
        let you = Side::new().deck([DARK, FIRE, DARK]);
        let mut game = fight(None, TEXT, HOLDER.into(), you, plain());
        game.use_attack(0);
        assert_eq!(offered(&mut game), [DARK]);
        for _ in 0..found {
            pick(&mut game, DARK);
        }
        if found < 2 {
            game.done();
        }
        game.decision();
        assert_eq!(attached(&game, YOU), [found]);
        assert_eq!(has(&game, YOU, SpecialCondition::Poisoned), found > 0);
    }
}

#[effect_test(
    "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。その後、このポケモンについているエネルギーを1個選び、新しく出したポケモンにつけ替える。"
)]
fn the_called_pokemon_gets_an_energy() {
    const TEXT: &str = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。その後、このポケモンについているエネルギーを1個選び、新しく出したポケモンにつけ替える。";
    let active = || pokemon(HOLDER).energies([FIRE, GRASS]);
    let you = Side::new().deck([LEAF, STAGE1, FIRE]);
    let mut game = fight(None, TEXT, active(), you, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [LEAF]);
    pick(&mut game, LEAF);
    must_pick(&mut game, GRASS);
    game.decision();
    assert_eq!(attached(&game, YOU), [1, 1]);
    // 出さなければ、つけ替えない。
    let you = Side::new().deck([LEAF]);
    let mut game = fight(None, TEXT, active(), you, plain());
    game.use_attack(0);
    game.done();
    game.decision();
    assert_eq!(attached(&game, YOU), [2]);
}

/// つけたぶんも、ダメージに数える（公式 Q&A のサクラビス）。
#[effect_test(
    "このポケモンについている水エネルギーの数×30ダメージ。のぞむなら、ダメージを与える前に、自分の手札から「基本水エネルギー」を好きなだけ選び、このポケモンにつける。"
)]
fn energies_attached_before_the_damage_count() {
    const TEXT: &str = "このポケモンについている水エネルギーの数×30ダメージ。のぞむなら、ダメージを与える前に、自分の手札から「基本水エネルギー」を好きなだけ選び、このポケモンにつける。";
    for (added, damage) in [(2, 9), (0, 3)] {
        let you = Side::new().hand([WATER, WATER, FIRE]);
        let active = pokemon(HOLDER).energies([WATER]);
        let mut game = fight(Some((30, TIMES)), TEXT, active, you, plain());
        game.use_attack(0);
        assert_eq!(offered(&mut game), [WATER]);
        for _ in 0..added {
            pick(&mut game, WATER);
        }
        if added == 0 {
            game.done();
        }
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("このポケモンについている炎エネルギーを2個選び、手札にもどす。")]
fn energies_return_to_the_hand() {
    const TEXT: &str = "このポケモンについている炎エネルギーを2個選び、手札にもどす。";
    let active = pokemon(HOLDER).energies([FIRE, FIRE, FIRE, GRASS]);
    let mut game = fight(Some((130, None)), TEXT, active, Side::new(), plain());
    game.use_attack(0);
    must_pick(&mut game, FIRE);
    must_pick(&mut game, FIRE);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE; 2]);
    assert_eq!(attached(&game, YOU), [2]);
}

// --- ダメージの計算 ---

#[effect_test(
    "おたがいのベンチポケモン全員にも、それぞれ10ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn both_benches_take_damage() {
    const TEXT: &str = "おたがいのベンチポケモン全員にも、それぞれ10ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = Side::new().bench(LEAF);
    let opponent = plain().bench(EX).bench(LEAF);
    let mut game = fight(Some((10, None)), TEXT, HOLDER.into(), you, opponent);
    hit(&mut game);
    assert_eq!(on_bench(&game, YOU), [1]);
    assert_eq!(on_bench(&game, OPPONENT), [1, 1]);
}

/// 両方の状態でも、足すのは 1 回だけ（公式 Q&A のアオキのムクホーク）。
#[effect_test("このポケモンがどくまたはやけどなら、100ダメージ追加。")]
fn either_condition_adds_damage_once() {
    const TEXT: &str = "このポケモンがどくまたはやけどなら、100ダメージ追加。";
    const POISONED: SpecialCondition = SpecialCondition::Poisoned;
    const BURNED: SpecialCondition = SpecialCondition::Burned;
    for (conditions, damage) in [
        (vec![], 6),
        (vec![POISONED], 16),
        (vec![BURNED], 16),
        (vec![POISONED, BURNED], 16),
    ] {
        let active = conditions
            .into_iter()
            .fold(pokemon(HOLDER), |spec, condition| spec.condition(condition));
        let taken = damage_of((60, PLUS), TEXT, active, Side::new(), plain());
        assert_eq!(taken, damage);
    }
}

#[effect_test(
    "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、100ダメージ追加。"
)]
fn an_equal_number_of_energies_adds_damage() {
    const TEXT: &str =
        "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、100ダメージ追加。";
    for (own, theirs, damage) in [(0, 0, 13), (1, 2, 3), (2, 2, 13)] {
        let active = pokemon(HOLDER).energies(vec![FIRE; own]);
        let opponent = Side::new().active(pokemon(PLAIN).energies(vec![GRASS; theirs]));
        let taken = damage_of((30, PLUS), TEXT, active, Side::new(), opponent);
        assert_eq!(taken, damage);
    }
}

#[effect_test(
    "このポケモンについているエネルギーの数が、相手のバトルポケモンについているエネルギーの数より多いなら、160ダメージ追加。"
)]
fn more_energies_than_the_opponent_add_damage() {
    const TEXT: &str = "このポケモンについているエネルギーの数が、相手のバトルポケモンについているエネルギーの数より多いなら、160ダメージ追加。";
    for (own, theirs, damage) in [(2, 1, 17), (1, 1, 1), (1, 2, 1)] {
        let active = pokemon(HOLDER).energies(vec![FIRE; own]);
        let opponent = Side::new().active(pokemon(PLAIN).energies(vec![GRASS; theirs]));
        let taken = damage_of((10, PLUS), TEXT, active, Side::new(), opponent);
        assert_eq!(taken, damage);
    }
}

#[effect_test("このポケモンに草エネルギーが2個以上ついているなら、120ダメージ追加。")]
fn enough_energies_of_a_type_add_damage() {
    const TEXT: &str = "このポケモンに草エネルギーが2個以上ついているなら、120ダメージ追加。";
    for (energies, damage) in [
        (vec![GRASS], 12),
        (vec![GRASS, FIRE], 12),
        (vec![GRASS, GRASS], 24),
    ] {
        let active = pokemon(HOLDER).energies(energies);
        let taken = damage_of((120, PLUS), TEXT, active, Side::new(), plain());
        assert_eq!(taken, damage);
    }
}

#[effect_test("このポケモンに「ボルト雷エネルギー」がついていないなら、このワザは失敗。")]
fn an_attack_fails_without_the_named_energy() {
    const TEXT: &str = "このポケモンに「ボルト雷エネルギー」がついていないなら、このワザは失敗。";
    let volt = || {
        vec![named_energy(
            FIRST,
            "ボルト雷エネルギー",
            EnergyType::Lightning,
        )]
    };
    for (energy, damage) in [(LIGHTNING, 0), (FIRST, 26)] {
        let active = pokemon(HOLDER).energies([energy]);
        let taken = damage_with(volt(), (260, None), TEXT, active, Side::new(), plain());
        assert_eq!(taken, damage);
    }
}

#[effect_test("このポケモンにも、このポケモンにのっているダメカンの数×10ダメージ。")]
fn the_attacker_takes_its_own_counters_as_damage() {
    const TEXT: &str = "このポケモンにも、このポケモンにのっているダメカンの数×10ダメージ。";
    let active = pokemon(HOLDER).counters(3);
    let mut game = fight(Some((130, None)), TEXT, active, Side::new(), plain());
    hit(&mut game);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (6, 13));
}

#[effect_test("このポケモンにダメカンを12個までのせ、のせた数×20ダメージ。")]
fn chosen_counters_become_damage() {
    const TEXT: &str = "このポケモンにダメカンを12個までのせ、のせた数×20ダメージ。";
    for count in [0, 5] {
        let active = pokemon(HOLDER).counters(2);
        let mut game = fight(Some((20, TIMES)), TEXT, active, Side::new(), plain());
        game.use_attack(0);
        assert_eq!(game.decision().choices().len(), 13);
        game.choose_option(count);
        game.decision();
        let count = u16::from(count);
        let after = (counters(&game, YOU), counters(&game, OPPONENT));
        assert_eq!(after, (2 + count, 2 * count));
    }
}

#[effect_test("このポケモンの残りHPが「50」以下なら、170ダメージ追加。")]
fn low_remaining_hp_adds_damage() {
    const TEXT: &str = "このポケモンの残りHPが「50」以下なら、170ダメージ追加。";
    for (hurt, damage) in [(14, 2), (15, 19)] {
        let active = pokemon(HOLDER).counters(hurt);
        let taken = damage_of((20, PLUS), TEXT, active, Side::new(), plain());
        assert_eq!(taken, damage);
    }
}

#[effect_test("名前に「古びた」とつく自分のベンチポケモンの数×30ダメージ追加。")]
fn old_fossils_on_the_bench_add_damage() {
    const TEXT: &str = "名前に「古びた」とつく自分のベンチポケモンの数×30ダメージ追加。";
    let you = Side::new().bench(FOSSIL).bench(FOSSIL).bench(LEAF);
    assert_eq!(damage_of((10, PLUS), TEXT, HOLDER, you, plain()), 7);
}

#[effect_test("相手のバトルポケモンのにげるためのエネルギーが2個以上なら、110ダメージ追加。")]
fn a_heavy_retreat_cost_adds_damage() {
    const TEXT: &str =
        "相手のバトルポケモンのにげるためのエネルギーが2個以上なら、110ダメージ追加。";
    for (retreat, damage) in [(1, 11), (2, 22)] {
        let mut holder = with_text(Some((110, PLUS)), TEXT);
        holder.hp = Hp(300);
        holder.retreat = RetreatCost(retreat);
        let opponent = Side::new().active(HOLDER);
        let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("相手のバトルポケモンのにげるためのエネルギーがないなら、80ダメージ追加。")]
fn no_retreat_cost_adds_damage() {
    const TEXT: &str = "相手のバトルポケモンのにげるためのエネルギーがないなら、80ダメージ追加。";
    for (retreat, damage) in [(1, 8), (0, 16)] {
        let mut holder = with_text(Some((80, PLUS)), TEXT);
        holder.retreat = RetreatCost(retreat);
        let opponent = Side::new().active(HOLDER);
        let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("相手のバトルポケモンの抵抗力が闘タイプなら、50ダメージ追加。")]
fn a_resistance_adds_damage() {
    const TEXT: &str = "相手のバトルポケモンの抵抗力が闘タイプなら、50ダメージ追加。";
    for (energy_type, damage) in [(EnergyType::Fighting, 8), (EnergyType::Water, 3)] {
        let mut holder = with_text(Some((30, PLUS)), TEXT);
        holder.resistance = Some(Resistance {
            energy_type,
            minus: 30,
        });
        let opponent = Side::new().active(HOLDER);
        let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

/// 相手のコインは、相手のベンチポケモンの数だけ投げる。
#[effect_test(
    "相手は相手自身のベンチポケモンの数ぶんコインを投げる。相手のバトルポケモンに、ウラの数×80ダメージ。このワザのダメージは弱点・抵抗力を計算しない。"
)]
fn the_opponent_flips_a_coin_for_each_benched_pokemon() {
    const TEXT: &str = "相手は相手自身のベンチポケモンの数ぶんコインを投げる。相手のバトルポケモンに、ウラの数×80ダメージ。このワザのダメージは弱点・抵抗力を計算しない。";
    for (bench, damage) in [(3, 16), (0, 0)] {
        let holder = weak_to_fire(with_text(Some((80, TIMES)), TEXT));
        let opponent = (0..bench).fold(Side::new().active(HOLDER), |side, _| side.bench(LEAF));
        let coins = [Tails, Heads, Tails];
        let mut game = fight_with(
            Vec::new(),
            holder,
            HOLDER.into(),
            &coins,
            Side::new(),
            opponent,
        );
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("自分のベンチに「ユクシー」「アグノム」がいないなら、このワザは失敗。")]
fn an_attack_fails_without_both_partners() {
    const TEXT: &str = "自分のベンチに「ユクシー」「アグノム」がいないなら、このワザは失敗。";
    for (bench, damage) in [
        ([FIRST, SECOND], 16),
        ([FIRST, FIRST], 0),
        ([PLAIN, SECOND], 0),
    ] {
        let partners = vec![
            named_card(FIRST, "ユクシー"),
            named_card(SECOND, "アグノム"),
        ];
        let you = Side::new().bench(bench[0]).bench(bench[1]);
        let taken = damage_with(partners, (160, None), TEXT, HOLDER, you, plain());
        assert_eq!(taken, damage);
    }
}

/// どちらもいるときだけ（公式 Q&A のメタグロス）。
#[effect_test("自分のベンチに「ダンバル」「メタング」がいるなら、150ダメージ追加。")]
fn both_partners_add_damage() {
    const TEXT: &str = "自分のベンチに「ダンバル」「メタング」がいるなら、150ダメージ追加。";
    for (bench, damage) in [
        ([FIRST, SECOND], 28),
        ([FIRST, FIRST], 13),
        ([PLAIN, SECOND], 13),
    ] {
        let partners = vec![
            named_card(FIRST, "ダンバル"),
            named_card(SECOND, "メタング"),
        ];
        let you = Side::new().bench(bench[0]).bench(bench[1]);
        let taken = damage_with(partners, (130, PLUS), TEXT, HOLDER, you, plain());
        assert_eq!(taken, damage);
    }
}

#[effect_test("自分のベンチの「デンヂムシ」の数×80ダメージ追加。")]
fn each_named_benched_pokemon_adds_damage() {
    const TEXT: &str = "自分のベンチの「デンヂムシ」の数×80ダメージ追加。";
    let partners = vec![named_card(FIRST, "デンヂムシ")];
    let you = Side::new().bench(FIRST).bench(FIRST).bench(LEAF);
    assert_eq!(
        damage_with(partners, (120, PLUS), TEXT, HOLDER, you, plain()),
        28
    );
}

#[effect_test("自分のベンチの「コラッタ」全員にのっているダメカンの数×40ダメージ。")]
fn counters_on_named_benched_pokemon_become_damage() {
    const TEXT: &str = "自分のベンチの「コラッタ」全員にのっているダメカンの数×40ダメージ。";
    let partners = vec![named_card(FIRST, "コラッタ")];
    let you = Side::new()
        .bench(pokemon(FIRST).counters(2))
        .bench(pokemon(FIRST).counters(1))
        .bench(pokemon(LEAF).counters(3));
    assert_eq!(
        damage_with(partners, (40, TIMES), TEXT, HOLDER, you, plain()),
        12
    );
}

#[effect_test("自分の場の「アイアント」全員にのっているダメカンの数×20ダメージ。")]
fn counters_on_named_pokemon_in_play_become_damage() {
    const TEXT: &str = "自分の場の「アイアント」全員にのっているダメカンの数×20ダメージ。";
    let mut holder = with_text(Some((20, TIMES)), TEXT);
    holder.name = "アイアント".to_owned();
    let you = Side::new()
        .bench(pokemon(HOLDER).counters(1))
        .bench(pokemon(LEAF).counters(5));
    let active = pokemon(HOLDER).counters(2);
    let mut game = holder_game(holder, active, you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 6);
}

#[effect_test(
    "自分の場の、ダメカンがのっている名前に「ケンタロス」とつくポケモンの数×40ダメージ。"
)]
fn damaged_pokemon_with_a_name_become_damage() {
    const TEXT: &str =
        "自分の場の、ダメカンがのっている名前に「ケンタロス」とつくポケモンの数×40ダメージ。";
    let tauros = vec![
        named_card(FIRST, "パルデア ケンタロス"),
        named_card(SECOND, "ケンタロス"),
    ];
    let you = Side::new()
        .bench(pokemon(FIRST).counters(4))
        .bench(pokemon(SECOND).counters(1))
        .bench(SECOND)
        .bench(pokemon(LEAF).counters(1));
    assert_eq!(
        damage_with(tauros, (40, TIMES), TEXT, HOLDER, you, plain()),
        8
    );
}

#[effect_test("自分のベンチポケモンに「シャドー悪エネルギー」がついているなら、70ダメージ追加。")]
fn a_named_energy_on_the_bench_adds_damage() {
    const TEXT: &str =
        "自分のベンチポケモンに「シャドー悪エネルギー」がついているなら、70ダメージ追加。";
    let shadow = || {
        vec![named_energy(
            FIRST,
            "シャドー悪エネルギー",
            EnergyType::Darkness,
        )]
    };
    for (on_active, damage) in [(true, 10), (false, 17)] {
        let (active, bench) = (pokemon(HOLDER), pokemon(LEAF));
        let (active, bench) = if on_active {
            (active.energies([FIRST]), bench)
        } else {
            (active, bench.energies([FIRST]))
        };
        let you = Side::new().bench(bench);
        assert_eq!(
            damage_with(shadow(), (100, PLUS), TEXT, active, you, plain()),
            damage
        );
    }
}

#[effect_test("自分の場に、相手の場のポケモンと同じタイプのポケモンがいるなら、120ダメージ追加。")]
fn a_shared_type_adds_damage() {
    const TEXT: &str =
        "自分の場に、相手の場のポケモンと同じタイプのポケモンがいるなら、120ダメージ追加。";
    let taken = |you: Side, theirs: CardId| {
        damage_of((80, PLUS), TEXT, HOLDER, you, Side::new().active(theirs))
    };
    assert_eq!(taken(Side::new(), PLAIN), 20);
    assert_eq!(taken(Side::new(), SPARK), 8);
    assert_eq!(taken(Side::new().bench(SPARK), SPARK), 20);
}

#[effect_test(
    "自分の場にエネルギーが3個以上あるなら、70ダメージ追加。このワザのダメージは弱点を計算しない。"
)]
fn energies_in_play_add_damage_without_weakness() {
    const TEXT: &str = "自分の場にエネルギーが3個以上あるなら、70ダメージ追加。このワザのダメージは弱点を計算しない。";
    for (benched, damage) in [(1, 2), (2, 9)] {
        let holder = weak_to_fire(with_text(Some((20, PLUS)), TEXT));
        let you = Side::new().bench(pokemon(LEAF).energies(vec![GRASS; benched]));
        let active = pokemon(HOLDER).energies([FIRE]);
        let mut game = holder_game(holder, active, you, Side::new().active(HOLDER));
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("自分の山札の残り枚数が3枚以下なら、150ダメージ追加。")]
fn a_small_deck_adds_damage() {
    const TEXT: &str = "自分の山札の残り枚数が3枚以下なら、150ダメージ追加。";
    for (deck, damage) in [(3, 24), (4, 9)] {
        let you = Side::new().deck(vec![FIRE; deck]);
        assert_eq!(damage_of((90, PLUS), TEXT, HOLDER, you, plain()), damage);
    }
}

#[effect_test(
    "自分の手札から「ヒトツキ」「ニダンギル」「ギルガルド」を好きなだけ相手に見せて、その枚数×60ダメージ。"
)]
fn shown_cards_with_the_three_names_become_damage() {
    const TEXT: &str = "自分の手札から「ヒトツキ」「ニダンギル」「ギルガルド」を好きなだけ相手に見せて、その枚数×60ダメージ。";
    let swords = vec![
        named_card(FIRST, "ヒトツキ"),
        named_card(SECOND, "ニダンギル"),
        named_card(THIRD, "ギルガルド"),
        named_card(FOURTH, "ギルガルドex"),
    ];
    let holder = with_text(Some((60, TIMES)), TEXT);
    let you = Side::new().hand([FIRST, SECOND, THIRD, FOURTH]);
    let mut game = fight_with(swords, holder, HOLDER.into(), &[], you, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRST, SECOND, THIRD]);
    pick(&mut game, FIRST);
    pick(&mut game, THIRD);
    game.done();
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 4);
}

/// 山札にもどすのは、ワザ「バグパニック」を持たないものもふくめたポケモン（公式 Q&A のヤクデ）。
#[effect_test(
    "自分の山札を下から7枚オモテにして、その中にある、ワザ「バグパニック」を持つポケモンの枚数×50ダメージ。オモテにしたポケモンは山札にもどして切る。残りのカードはトラッシュする。"
)]
fn pokemon_at_the_bottom_of_the_deck_become_damage() {
    const TEXT: &str = "自分の山札を下から7枚オモテにして、その中にある、ワザ「バグパニック」を持つポケモンの枚数×50ダメージ。オモテにしたポケモンは山札にもどして切る。残りのカードはトラッシュする。";
    let bug = || {
        let mut bug = named(FIRST, "むしポケモン", 100);
        bug.attacks[0].name = "バグパニック".to_owned();
        vec![CardData::Pokemon(bug)]
    };
    let full = [GRASS, FIRST, LEAF, FIRE, FIRST, FIRE, FIRE, FIRE];
    for (deck, damage, left) in [
        (full.to_vec(), 10, vec![GRASS, FIRST, FIRST, LEAF]),
        (vec![FIRST, FIRE], 5, vec![FIRST]),
    ] {
        let discarded = deck.len() - left.len();
        let holder = with_text(Some((50, TIMES)), TEXT);
        let you = Side::new().deck(deck);
        let mut game = fight_with(bug(), holder, HOLDER.into(), &[], you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(sorted(game.ids(YOU, Zone::Deck)), sorted(left));
        assert_eq!(game.ids(YOU, Zone::Discard).len(), discarded);
    }
}

/// 実際にとった枚数を数える（公式 Q&A のイイネイヌ）。
#[effect_test("前の相手の番に、相手がとったサイドの枚数×60ダメージ追加。")]
fn prizes_taken_last_turn_add_damage() {
    const TEXT: &str = "前の相手の番に、相手がとったサイドの枚数×60ダメージ追加。";
    for (active, damage) in [(LEAF, 14), (EX, 8)] {
        let you = Side::new().active(active).bench(HOLDER).deck([FIRE; 3]);
        let holder = with_text(Some((80, PLUS)), TEXT);
        let mut game = scenario(holder, no_card(), you, plain()).build();
        game.end_turn();
        game.use_attack(0);
        if active == LEAF {
            finish_knock_outs(&mut game);
        } else {
            let active = game.active(YOU).card();
            game.decision();
            attach(&mut game, YOU, FIRE, active);
            retreat(&mut game, HOLDER);
        }
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

// --- ワザの必要エネルギーと、失敗するワザ ---

#[effect_test(
    "このワザは、このポケモンが特殊状態なら、このワザを使うためのエネルギーがこのポケモンについていなくても、使える。"
)]
fn a_special_condition_makes_the_attack_free() {
    const TEXT: &str = "このワザは、このポケモンが特殊状態なら、このワザを使うためのエネルギーがこのポケモンについていなくても、使える。";
    for (condition, usable) in [(None, false), (Some(SpecialCondition::Burned), true)] {
        let mut holder = with_text(Some((250, None)), TEXT);
        holder.attacks[0].cost = vec![EnergyType::Fighting; 4];
        let active = condition
            .into_iter()
            .fold(pokemon(HOLDER), |spec, condition| spec.condition(condition));
        let mut game = holder_game(holder, active, Side::new(), plain());
        assert_eq!(game.offered_attacks().contains(&0), usable);
        if usable {
            hit(&mut game);
            assert_eq!(counters(&game, OPPONENT), 25);
        }
    }
}

#[effect_test("このワザは、このポケモンにダメカンがのっているなら、闘エネルギー1個で使える。")]
fn damage_counters_make_the_attack_cheaper() {
    const TEXT: &str =
        "このワザは、このポケモンにダメカンがのっているなら、闘エネルギー1個で使える。";
    for (hurt, energies, usable) in [
        (0, vec![FIGHTING], false),
        (1, vec![FIGHTING], true),
        (1, vec![FIRE], false),
        (0, vec![FIGHTING, FIRE, FIRE], true),
        (1, vec![FIRE, FIRE], false),
    ] {
        let mut holder = with_text(Some((130, None)), TEXT);
        holder.attacks[0].cost = vec![
            EnergyType::Fighting,
            EnergyType::Colorless,
            EnergyType::Colorless,
        ];
        let active = pokemon(HOLDER).counters(hurt).energies(energies);
        let mut game = holder_game(holder, active, Side::new(), plain());
        assert_eq!(game.offered_attacks().contains(&0), usable);
    }
}

#[effect_test(
    "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn energies_beyond_the_cost_hit_the_bench() {
    const TEXT: &str = "このワザを使うためのエネルギーより、2個多くエネルギーがついているなら、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for (energies, benched) in [(2, 0), (3, 12)] {
        let mut holder = with_text(Some((120, None)), TEXT);
        holder.attacks[0].cost = vec![EnergyType::Fire];
        let active = pokemon(HOLDER).energies(vec![FIRE; energies]);
        let opponent = plain().bench(EX);
        let mut game = holder_game(holder, active, Side::new(), opponent);
        game.use_attack(0);
        if benched > 0 {
            must_pick(&mut game, EX);
        }
        game.decision();
        assert_eq!(counters(&game, OPPONENT), 12);
        assert_eq!(on_bench(&game, OPPONENT), [benched]);
    }
}

/// `count` 枚の草か炎のエネルギーを手札からトラッシュしないと失敗するワザ。
fn discard_or_fail(text: &str, printed: u16, id: CardId, count: usize) {
    let hand = |held: usize| Side::new().hand(vec![id; held]).hand([WATER]);
    let damage = Some((printed, None));
    let mut game = fight(damage, text, HOLDER.into(), hand(count + 1), plain());
    game.use_attack(0);
    for _ in 0..count {
        pick(&mut game, id);
    }
    game.decision();
    assert_eq!(counters(&game, OPPONENT) * 10, printed);
    assert_eq!(game.ids(YOU, Zone::Discard), vec![id; count]);
    // 足りなければ、1 枚もトラッシュせずに失敗する（公式 Q&A のラランテス）。
    let mut game = fight(damage, text, HOLDER.into(), hand(count - 1), plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), count);
}

#[effect_test(
    "自分の手札から「基本草エネルギー」を2枚トラッシュする。2枚トラッシュできないなら、このワザは失敗。"
)]
fn two_basics_are_discarded_or_the_attack_fails() {
    const TEXT: &str = "自分の手札から「基本草エネルギー」を2枚トラッシュする。2枚トラッシュできないなら、このワザは失敗。";
    discard_or_fail(TEXT, 130, GRASS, 2);
}

#[effect_test(
    "自分の手札から「基本草エネルギー」を1枚トラッシュする。トラッシュできないなら、このワザは失敗。"
)]
fn a_basic_is_discarded_or_the_attack_fails() {
    const TEXT: &str = "自分の手札から「基本草エネルギー」を1枚トラッシュする。トラッシュできないなら、このワザは失敗。";
    discard_or_fail(TEXT, 170, GRASS, 1);
}

#[effect_test(
    "自分の手札から「基本炎エネルギー」を4枚選び、トラッシュする。4枚トラッシュできないなら、このワザは失敗。"
)]
fn four_chosen_basics_are_discarded_or_the_attack_fails() {
    const TEXT: &str = "自分の手札から「基本炎エネルギー」を4枚選び、トラッシュする。4枚トラッシュできないなら、このワザは失敗。";
    discard_or_fail(TEXT, 220, FIRE, 4);
}

#[effect_test(
    "ダメージを与える前に、このポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュできないなら、このワザは失敗。"
)]
fn a_tool_is_discarded_or_the_attack_fails() {
    const TEXT: &str = "ダメージを与える前に、このポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュできないなら、このワザは失敗。";
    for (tools, damage) in [(vec![TOOL], 25), (vec![], 0)] {
        let active = pokemon(HOLDER).tools(tools.clone());
        let mut game = fight(Some((250, None)), TEXT, active, Side::new(), plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(game.ids(YOU, Zone::Discard), tools);
    }
}

#[effect_test("場に出ているスタジアムをトラッシュする。トラッシュできないなら、このワザは失敗。")]
fn a_stadium_is_discarded_or_the_attack_fails() {
    const TEXT: &str =
        "場に出ているスタジアムをトラッシュする。トラッシュできないなら、このワザは失敗。";
    assert_eq!(
        damage_of((230, None), TEXT, HOLDER, Side::new(), plain()),
        0
    );
    let opponent = plain().stadium(FIELD);
    let mut game = fight(
        Some((230, None)),
        TEXT,
        HOLDER.into(),
        Side::new(),
        opponent,
    );
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 23);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIELD]);
}

#[effect_test(
    "このワザを使ったとき、自分のサイドの残り枚数が1枚なら、この対戦は自分の勝ちになる。"
)]
fn the_attack_wins_with_one_prize_left() {
    const TEXT: &str =
        "このワザを使ったとき、自分のサイドの残り枚数が1枚なら、この対戦は自分の勝ちになる。";
    for prizes in [1, 2] {
        let you = Side::new().active(HOLDER).prizes(vec![FIRE; prizes]);
        let scenario = scenario(with_text(None, TEXT), no_card(), Side::new(), plain());
        let mut game = scenario.you(you).build();
        game.use_attack(0);
        if prizes == 1 {
            assert_eq!(game.outcome(), Outcome::Win(YOU));
        } else {
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        }
    }
}

// --- ポケモンを動かす ---

#[effect_test(
    "のぞむなら、このポケモンを手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）"
)]
fn the_attacker_may_return_to_the_hand() {
    const TEXT: &str = "のぞむなら、このポケモンを手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）";
    for wish in [true, false] {
        let active = pokemon(HOLDER).energies([FIRE]);
        let you = Side::new().bench(PLAIN);
        let mut game = fight(Some((120, None)), TEXT, active, you, plain());
        game.use_attack(0);
        if wish {
            game.yes();
            let (player, kind) = game.waiting();
            assert!(player == YOU && matches!(kind, DecisionKind::NewActive { .. }));
            assert_eq!(game.ids(YOU, Zone::Hand), [HOLDER]);
            assert_eq!(game.ids(YOU, Zone::Discard), [FIRE]);
        } else {
            game.no();
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        }
        assert_eq!(counters(&game, OPPONENT), 12);
    }
}

#[effect_test(
    "コインを1回投げオモテなら、相手のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。"
)]
fn heads_shuffle_a_pokemon_into_the_deck() {
    const TEXT: &str = "コインを1回投げオモテなら、相手のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。";
    for coin in [Heads, Tails] {
        let opponent = Side::new()
            .active(pokemon(PLAIN).energies([GRASS]))
            .bench(EX);
        let holder = with_text(None, TEXT);
        let you = Side::new();
        let mut game = fight_with(Vec::new(), holder, HOLDER.into(), &[coin], you, opponent);
        game.use_attack(0);
        if coin == Tails {
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            continue;
        }
        must_pick(&mut game, PLAIN);
        let (player, kind) = game.waiting();
        assert!(player == OPPONENT && matches!(kind, DecisionKind::NewActive { .. }));
        let mut deck = game.ids(OPPONENT, Zone::Deck);
        deck.retain(|&id| id != FIRE);
        assert_eq!(sorted(deck), [PLAIN, GRASS]);
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), 6);
    }
}

#[effect_test(
    "相手のベンチポケモンを3匹選ぶ。その後、選んでいない相手のベンチポケモン全員と、ついているすべてのカードを、相手の山札にもどして切る。"
)]
fn all_but_three_benched_pokemon_are_shuffled_away() {
    const TEXT: &str = "相手のベンチポケモンを3匹選ぶ。その後、選んでいない相手のベンチポケモン全員と、ついているすべてのカードを、相手の山札にもどして切る。";
    let bench = |ids: &[CardId]| ids.iter().fold(plain(), |side, &id| side.bench(id));
    let game = |opponent| fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    let mut four = game(bench(&[LEAF, EX, TERA, BEE]));
    four.use_attack(0);
    for id in [LEAF, EX, TERA] {
        must_pick(&mut four, id);
    }
    four.decision();
    assert_eq!(on_bench(&four, OPPONENT).len(), 3);
    assert!(four.ids(OPPONENT, Zone::Deck).contains(&BEE));
    // 3 匹以下なら、もどすポケモンはいない（公式 Q&A のダーテング）。
    let mut two = game(bench(&[LEAF, EX]));
    two.use_attack(0);
    pick(&mut two, LEAF);
    pick(&mut two, EX);
    two.decision();
    assert_eq!(on_bench(&two, OPPONENT).len(), 2);
}

#[effect_test(
    "自分のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。"
)]
fn a_benched_pokemon_is_shuffled_into_the_deck() {
    const TEXT: &str = "自分のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。";
    let you = Side::new().bench(pokemon(LEAF).energies([GRASS])).bench(EX);
    let mut game = fight(None, TEXT, HOLDER.into(), you, plain());
    game.use_attack(0);
    must_pick(&mut game, LEAF);
    game.decision();
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [GRASS, LEAF]);
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), plain());
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

// --- ダメカンと特殊状態 ---

#[effect_test("おたがいの特性を持つポケモン全員に、それぞれダメカンを6個のせる。")]
fn every_pokemon_with_an_ability_gets_counters() {
    const TEXT: &str = "おたがいの特性を持つポケモン全員に、それぞれダメカンを6個のせる。";
    let you = Side::new().bench(GIFTED).bench(LEAF);
    let opponent = Side::new().active(GIFTED).bench(HIDER).bench(PLAIN);
    let mut game = fight(None, TEXT, HOLDER.into(), you, opponent);
    hit(&mut game);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (0, vec![6, 0])
    );
    // ばけがくれのポケモンは、ワザの効果を受けない。
    let theirs = (counters(&game, OPPONENT), on_bench(&game, OPPONENT));
    assert_eq!(theirs, (6, vec![0, 0]));
}

/// このポケモンがきぜつしても、マヒにする（公式 Q&A のパーモット）。
#[effect_test("のぞむなら、このポケモンにも60ダメージを与え、相手のバトルポケモンをマヒにする。")]
fn damage_to_itself_paralyzes_the_opponent() {
    const TEXT: &str =
        "のぞむなら、このポケモンにも60ダメージを与え、相手のバトルポケモンをマヒにする。";
    for (wish, before) in [(true, 0), (true, 15), (false, 0)] {
        let active = pokemon(HOLDER).counters(before);
        let you = Side::new().bench(PLAIN);
        let mut game = fight(Some((130, None)), TEXT, active, you, plain());
        game.use_attack(0);
        if wish {
            game.yes();
        } else {
            game.no();
        }
        finish_knock_outs(&mut game);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(counters(&game, OPPONENT), 13);
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Paralyzed), wish);
        let own = if wish && before == 0 { 6 } else { 0 };
        assert_eq!(counters(&game, YOU), own);
    }
}

#[effect_test(
    "コインを1回投げオモテなら、特殊状態の中から1つ選び、相手のバトルポケモンをその状態にする。"
)]
fn heads_give_a_chosen_condition() {
    const TEXT: &str = "コインを1回投げオモテなら、特殊状態の中から1つ選び、相手のバトルポケモンをその状態にする。";
    for (coin, paralyzed) in [(Heads, true), (Tails, false)] {
        let holder = with_text(Some((50, None)), TEXT);
        let you = Side::new();
        let mut game = fight_with(Vec::new(), holder, HOLDER.into(), &[coin], you, plain());
        game.use_attack(0);
        if paralyzed {
            assert_eq!(game.decision().choices().len(), 5);
            game.choose_option(3);
        }
        game.decision();
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Paralyzed), paralyzed);
    }
}

#[effect_test(
    "相手のベンチポケモン全員に、それぞれ残りHPが「100」になるように、ダメカンをのせる。"
)]
fn benched_pokemon_are_left_with_the_written_hp() {
    const TEXT: &str =
        "相手のベンチポケモン全員に、それぞれ残りHPが「100」になるように、ダメカンをのせる。";
    let opponent = plain().bench(EX).bench(LEAF);
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    hit(&mut game);
    assert_eq!(on_bench(&game, OPPONENT), [20, 0]);
    assert_eq!(counters(&game, OPPONENT), 0);
}

#[effect_test("相手のポケモン1匹に、そのポケモンの残りHPが「30」になるように、ダメカンをのせる。")]
fn one_pokemon_is_left_with_the_written_hp() {
    const TEXT: &str =
        "相手のポケモン1匹に、そのポケモンの残りHPが「30」になるように、ダメカンをのせる。";
    let opponent = plain().bench(pokemon(EX).counters(5));
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(on_bench(&game, OPPONENT), [27]);
}

#[effect_test("相手のポケモン2匹に、それぞれ残りHPが「60」になるように、ダメカンをのせる。")]
fn two_pokemon_are_left_with_the_written_hp() {
    const TEXT: &str =
        "相手のポケモン2匹に、それぞれ残りHPが「60」になるように、ダメカンをのせる。";
    let opponent = plain().bench(EX).bench(LEAF);
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    must_pick(&mut game, EX);
    must_pick(&mut game, LEAF);
    game.decision();
    assert_eq!(on_bench(&game, OPPONENT), [24, 0]);
}

// --- カードをトラッシュする、もどす、引く ---

#[effect_test("このポケモンについているエネルギーをすべてトラッシュし、自分のサイドを1枚とる。")]
fn discarding_every_energy_takes_a_prize() {
    const TEXT: &str =
        "このポケモンについているエネルギーをすべてトラッシュし、自分のサイドを1枚とる。";
    let active = pokemon(HOLDER).energies([FIRE, GRASS]);
    let mut game = fight(None, TEXT, active, Side::new(), plain());
    game.use_attack(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(attached(&game, YOU), [0]);
}

#[effect_test(
    "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から基本エネルギーを選び、このポケモンにつける。そして山札を切る。"
)]
fn heads_attach_basic_energies_from_the_deck() {
    const TEXT: &str = "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から基本エネルギーを選び、このポケモンにつける。そして山札を切る。";
    let deck = [FIRE, SPECIAL, GRASS, LEAF, FIRE];
    let game = |coins: &[CoinFace]| {
        let (you, holder) = (Side::new().deck(deck), with_text(None, TEXT));
        fight_with(Vec::new(), holder, HOLDER.into(), coins, you, plain())
    };
    let mut two = game(&[Heads, Heads, Tails]);
    two.use_attack(0);
    assert_eq!(offered(&mut two), [FIRE, GRASS]);
    pick(&mut two, FIRE);
    pick(&mut two, GRASS);
    two.decision();
    assert_eq!(attached(&two, YOU), [2]);
    // 1 回目がウラなら、山札は見ず、切らない（公式 Q&A）。
    let mut none = game(&[Tails]);
    let before = none.ids(YOU, Zone::Deck);
    none.use_attack(0);
    assert_eq!(none.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(none.ids(YOU, Zone::Deck), before);
}

#[effect_test(
    "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。"
)]
fn heads_search_for_any_cards() {
    const TEXT: &str = "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。";
    let (you, holder) = (Side::new().deck([FIRE, LEAF, EX]), with_text(None, TEXT));
    let coins = [Heads, Tails];
    let mut game = fight_with(Vec::new(), holder, HOLDER.into(), &coins, you, plain());
    game.use_attack(0);
    pick(&mut game, LEAF);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), [LEAF]);
}

#[effect_test(
    "コインを3回投げる。オモテが出たなら、相手の手札を見て、その中からカードをオモテの数ぶん選び、相手の山札にもどして切る。"
)]
fn heads_shuffle_cards_in_the_opponents_hand_away() {
    const TEXT: &str = "コインを3回投げる。オモテが出たなら、相手の手札を見て、その中からカードをオモテの数ぶん選び、相手の山札にもどして切る。";
    let opponent = plain().hand([LEAF, EX, GRASS]);
    let holder = with_text(None, TEXT);
    let (you, coins) = (Side::new(), [Heads, Tails, Heads]);
    let mut game = fight_with(Vec::new(), holder, HOLDER.into(), &coins, you, opponent);
    game.use_attack(0);
    must_pick(&mut game, LEAF);
    must_pick(&mut game, EX);
    game.decision();
    // 番のはじめに 1 枚引いている。
    assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 2);
    assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), 7);
}

#[effect_test(
    "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を、すべてトラッシュする。"
)]
fn tools_and_special_energies_are_discarded_before_the_damage() {
    const TEXT: &str = "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を、すべてトラッシュする。";
    let active = pokemon(PLAIN).tools([TOOL]).energies([SPECIAL, FIRE]);
    let opponent = Side::new().active(active);
    let mut game = fight(Some((30, None)), TEXT, HOLDER.into(), Side::new(), opponent);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 3);
    assert_eq!(
        sorted(game.ids(OPPONENT, Zone::Discard)),
        sorted(vec![TOOL, SPECIAL])
    );
    assert_eq!(attached(&game, OPPONENT), [1]);
}

#[effect_test(
    "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、相手のバトルポケモンをマヒにする。"
)]
fn discarding_a_tool_paralyzes() {
    const TEXT: &str = "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。トラッシュした場合、相手のバトルポケモンをマヒにする。";
    for tools in [vec![TOOL], vec![]] {
        let with_tool = !tools.is_empty();
        let opponent = Side::new().active(pokemon(PLAIN).tools(tools.clone()));
        let printed = Some((30, None));
        let mut game = fight(printed, TEXT, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), 3);
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Paralyzed), with_tool);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), tools);
    }
}

/// スタジアムが無くても使える（公式 Q&A のディンルー）。
#[effect_test(
    "場にスタジアムが出ているなら、相手のベンチポケモン全員にも、それぞれ30ダメージを与え、そのスタジアムをトラッシュする。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_stadium_lets_the_attack_reach_the_bench() {
    const TEXT: &str = "場にスタジアムが出ているなら、相手のベンチポケモン全員にも、それぞれ30ダメージを与え、そのスタジアムをトラッシュする。［ベンチは弱点・抵抗力を計算しない。］";
    for in_play in [true, false] {
        let opponent = plain().bench(EX).bench(LEAF);
        let opponent = if in_play {
            opponent.stadium(FIELD)
        } else {
            opponent
        };
        let printed = Some((30, None));
        let mut game = fight(printed, TEXT, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        let each = if in_play { 3 } else { 0 };
        assert_eq!(counters(&game, OPPONENT), 3);
        assert_eq!(on_bench(&game, OPPONENT), [each; 2]);
        assert_eq!(
            game.ids(OPPONENT, Zone::Discard).len(),
            usize::from(in_play)
        );
    }
}

#[effect_test("場に自分のスタジアムが出ているなら、80ダメージ追加。")]
fn an_own_stadium_adds_damage() {
    const TEXT: &str = "場に自分のスタジアムが出ているなら、80ダメージ追加。";
    let taken = |you, opponent| damage_of((80, PLUS), TEXT, HOLDER, you, opponent);
    assert_eq!(taken(Side::new().stadium(FIELD), plain()), 16);
    assert_eq!(taken(Side::new(), plain().stadium(FIELD)), 8);
    assert_eq!(taken(Side::new(), plain()), 8);
}

#[effect_test("相手のバトル場の「ポケモンex」についているエネルギーを1個選び、トラッシュする。")]
fn an_energy_of_an_active_ex_is_discarded() {
    const TEXT: &str =
        "相手のバトル場の「ポケモンex」についているエネルギーを1個選び、トラッシュする。";
    for (active, left) in [(EX, 1), (PLAIN, 2)] {
        let opponent = Side::new().active(pokemon(active).energies([FIRE, GRASS]));
        let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
        game.use_attack(0);
        if active == EX {
            must_pick(&mut game, GRASS);
        }
        game.decision();
        assert_eq!(attached(&game, OPPONENT), [left]);
    }
}

#[effect_test("相手のポケモン全員についている特殊エネルギーを、すべてトラッシュする。")]
fn every_special_energy_is_discarded() {
    const TEXT: &str = "相手のポケモン全員についている特殊エネルギーを、すべてトラッシュする。";
    let opponent = Side::new()
        .active(pokemon(PLAIN).energies([SPECIAL, FIRE]))
        .bench(pokemon(EX).energies([SPECIAL]));
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    hit(&mut game);
    assert_eq!(attached(&game, OPPONENT), [1, 0]);
}

#[effect_test("相手の場のポケモンについている「ポケモンのどうぐ」を2枚まで選び、トラッシュする。")]
fn two_tools_are_discarded() {
    const TEXT: &str =
        "相手の場のポケモンについている「ポケモンのどうぐ」を2枚まで選び、トラッシュする。";
    let with_tool = |id| pokemon(id).tools([TOOL]);
    let opponent = Side::new().active(with_tool(PLAIN));
    let opponent = opponent.bench(with_tool(EX)).bench(with_tool(LEAF));
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    pick(&mut game, TOOL);
    pick(&mut game, TOOL);
    game.decision();
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [TOOL; 2]);
}

#[effect_test("相手の手札を、オモテを見ないで5枚になるように、トラッシュする。")]
fn the_hand_is_cut_to_five_unseen() {
    const TEXT: &str = "相手の手札を、オモテを見ないで5枚になるように、トラッシュする。";
    for (before, discarded) in [(7, 2), (4, 0)] {
        let opponent = plain().hand(vec![FIRE; before]);
        let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
        hit(&mut game);
        assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), discarded);
    }
}

#[effect_test(
    "相手の手札を見て、その中にある「グッズ」と「ポケモンのどうぐ」を、すべてトラッシュする。"
)]
fn items_and_tools_in_the_hand_are_discarded() {
    const TEXT: &str =
        "相手の手札を見て、その中にある「グッズ」と「ポケモンのどうぐ」を、すべてトラッシュする。";
    let opponent = plain().hand([ITEM, TOOL, SUPPORTER, LEAF]);
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    hit(&mut game);
    assert_eq!(
        sorted(game.ids(OPPONENT, Zone::Discard)),
        sorted(vec![ITEM, TOOL])
    );
}

#[effect_test("相手は相手自身の手札を3枚選び、山札にもどして切る。")]
fn the_opponent_shuffles_three_cards_away() {
    const TEXT: &str = "相手は相手自身の手札を3枚選び、山札にもどして切る。";
    let opponent = plain().hand([LEAF, EX, GRASS, WATER]);
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    for id in [LEAF, EX, GRASS] {
        assert!(!game.offers(Choice::Done));
        pick_by(&mut game, OPPONENT, id);
    }
    game.decision();
    assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), 8);
}

#[effect_test(
    "自分のベンチポケモンの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。"
)]
fn each_benched_pokemon_searches_a_card() {
    const TEXT: &str = "自分のベンチポケモンの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。";
    let deck = || Side::new().deck([LEAF, FIRE, EX]);
    let you = deck().bench(LEAF).bench(LEAF);
    let mut game = fight(None, TEXT, HOLDER.into(), you, plain());
    game.use_attack(0);
    pick(&mut game, EX);
    pick(&mut game, FIRE);
    game.decision();
    assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [EX, FIRE]);
    let mut game = fight(None, TEXT, HOLDER.into(), deck(), plain());
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

#[effect_test(
    "自分の山札から、抵抗力が闘タイプのポケモンを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn pokemon_with_a_resistance_are_searched() {
    const TEXT: &str = "自分の山札から、抵抗力が闘タイプのポケモンを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let mut bird = named(FIRST, "とりポケモン", 60);
    bird.resistance = Some(Resistance {
        energy_type: EnergyType::Fighting,
        minus: 30,
    });
    let (cards, holder) = (vec![CardData::Pokemon(bird)], with_text(None, TEXT));
    let you = Side::new().deck([FIRST, LEAF, FIRST]);
    let mut game = fight_with(cards, holder, HOLDER.into(), &[], you, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    pick(&mut game, FIRST);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRST; 2]);
}

#[effect_test("自分の手札を好きなだけ選び、トラッシュする。")]
fn any_number_of_cards_is_discarded() {
    const TEXT: &str = "自分の手札を好きなだけ選び、トラッシュする。";
    let you = Side::new().hand([FIRE, LEAF, EX]);
    let mut game = fight(None, TEXT, HOLDER.into(), you, plain());
    game.use_attack(0);
    pick(&mut game, LEAF);
    pick(&mut game, EX);
    game.done();
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE]);
}

#[effect_test(
    "特殊エネルギーがついている相手のポケモン1匹に、70ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn only_a_pokemon_with_a_special_energy_is_hit() {
    const TEXT: &str = "特殊エネルギーがついている相手のポケモン1匹に、70ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let opponent = plain().bench(pokemon(EX).energies([SPECIAL])).bench(LEAF);
    let mut game = fight(None, TEXT, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    assert_eq!(offered(&mut game), [EX]);
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(on_bench(&game, OPPONENT), [7, 0]);
}

// --- 次の相手の番 ---

#[effect_test(
    "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、次の相手の番、相手は手札からスタジアムを出せない。"
)]
fn no_stadium_can_be_played_after_losing_one() {
    const TEXT: &str = "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、次の相手の番、相手は手札からスタジアムを出せない。";
    for (theirs, playable) in [(true, false), (false, true)] {
        let opponent = plain().hand([OTHER_FIELD]);
        let (you, opponent) = if theirs {
            (Side::new(), opponent.stadium(FIELD))
        } else {
            (Side::new().stadium(FIELD), opponent)
        };
        let mut game = fight(Some((40, None)), TEXT, HOLDER.into(), you, opponent);
        hit(&mut game);
        let card = game.in_hand(OPPONENT, OTHER_FIELD);
        assert_eq!(game.offers(Choice::Play { card }), playable);
    }
}

#[effect_test(
    "次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを10個のせる。"
)]
fn the_next_attacker_gets_ten_counters() {
    const TEXT: &str = "次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを10個のせる。";
    let mut game = fight(
        Some((140, None)),
        TEXT,
        HOLDER.into(),
        Side::new().deck([FIRE; 2]),
        plain(),
    );
    hit(&mut game);
    hit(&mut game);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (10, 24));
}

#[effect_test(
    "次の相手の番、このポケモンがワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。"
)]
fn the_next_attacker_gets_as_many_counters_as_it_dealt() {
    const TEXT: &str = "次の相手の番、このポケモンがワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。";
    let mut game = fight(
        Some((20, None)),
        TEXT,
        HOLDER.into(),
        Side::new().deck([FIRE; 2]),
        plain(),
    );
    hit(&mut game);
    hit(&mut game);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (10, 12));
}

#[effect_test("次の相手の番、このポケモンが受けるワザのダメージは「+100」される。")]
fn the_next_attack_hurts_more() {
    const TEXT: &str = "次の相手の番、このポケモンが受けるワザのダメージは「+100」される。";
    let mut holder = with_text(Some((210, None)), TEXT);
    holder.hp = Hp(330);
    let mut game = holder_game(holder, HOLDER.into(), Side::new().deck([FIRE; 2]), plain());
    hit(&mut game);
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 20);
}

#[effect_test("次の相手の番、このポケモンは「60」以下のワザのダメージを受けない。")]
fn small_attack_damage_is_not_taken() {
    const TEXT: &str = "次の相手の番、このポケモンは「60」以下のワザのダメージを受けない。";
    for (attack_index, damage) in [(1, 0), (2, 7)] {
        let mut holder = with_text(None, TEXT);
        holder.attacks.push(attack(Some((60, None)), ""));
        holder.attacks.push(attack(Some((70, None)), ""));
        let (you, opponent) = (Side::new().deck([FIRE; 2]), Side::new().active(HOLDER));
        let mut game = holder_game(holder, HOLDER.into(), you, opponent);
        hit(&mut game);
        game.use_attack(attack_index);
        game.decision();
        assert_eq!(counters(&game, YOU), damage);
    }
}

#[effect_test(
    "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけるたび、そのポケモンにダメカンを8個のせる。"
)]
fn attaching_an_energy_hurts_next_turn() {
    const TEXT: &str = "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけるたび、そのポケモンにダメカンを8個のせる。";
    let opponent = || plain().bench(EX).hand([GRASS]);
    let game = || {
        fight(
            Some((10, None)),
            TEXT,
            HOLDER.into(),
            Side::new(),
            opponent(),
        )
    };
    let mut on_active = game();
    hit(&mut on_active);
    let active = on_active.active(OPPONENT).card();
    attach(&mut on_active, OPPONENT, GRASS, active);
    assert_eq!(counters(&on_active, OPPONENT), 9);
    let mut benched = game();
    hit(&mut benched);
    let bench = benched.bench(OPPONENT, 0).card();
    attach(&mut benched, OPPONENT, GRASS, bench);
    assert_eq!(on_bench(&benched, OPPONENT), [0]);
}

/// つけて 3 個になれば使える。
#[effect_test(
    "次の相手の番、ついているエネルギーが2個以下のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）"
)]
fn pokemon_with_few_energies_cannot_attack() {
    const TEXT: &str = "次の相手の番、ついているエネルギーが2個以下のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）";
    let opponent = Side::new().active(pokemon(PLAIN).energies([FIRE; 2]));
    let opponent = opponent.hand([GRASS]);
    let mut game = fight(Some((60, None)), TEXT, HOLDER.into(), Side::new(), opponent);
    hit(&mut game);
    assert!(game.offered_attacks().is_empty());
    let active = game.active(OPPONENT).card();
    attach(&mut game, OPPONENT, GRASS, active);
    assert_eq!(game.offered_attacks(), [0]);
}

#[effect_test("次の相手の番、相手は手札からポケモンを出して進化させられない。")]
fn the_opponent_cannot_evolve_from_the_hand_next_turn() {
    const TEXT: &str = "次の相手の番、相手は手札からポケモンを出して進化させられない。";
    let opponent = plain().hand([STAGE1]);
    let you = Side::new().deck([FIRE; 3]);
    let mut game = fight(Some((30, None)), TEXT, HOLDER.into(), you, opponent);
    hit(&mut game);
    let target = game.active(OPPONENT).card();
    let card = game.in_hand(OPPONENT, STAGE1);
    assert!(!game.offers(Choice::Evolve { card, target }));
    game.end_turn();
    game.end_turn();
    assert!(game.offers(Choice::Evolve { card, target }));
}

/// 受けた効果なので、ベンチにもどれば消える（公式 Q&A のルージュラ「きょうれつキッス」）。
#[effect_test(
    "次の相手の番の終わりに、このワザを受けたポケモンと、ついているすべてのカードを、トラッシュする。"
)]
fn the_target_is_discarded_at_the_end_of_the_next_turn() {
    const TEXT: &str = "次の相手の番の終わりに、このワザを受けたポケモンと、ついているすべてのカードを、トラッシュする。";
    for leaves in [false, true] {
        let active = pokemon(PLAIN).energies([FIRE, GRASS]);
        let opponent = Side::new().active(active).bench(EX);
        let you = Side::new().deck([FIRE; 3]);
        let mut game = fight(None, TEXT, HOLDER.into(), you, opponent);
        hit(&mut game);
        if leaves {
            retreat(&mut game, EX);
        }
        game.end_turn();
        let (player, kind) = game.waiting();
        if leaves {
            assert_eq!((player, kind), (YOU, DecisionKind::MainAction));
            assert_eq!(on_bench(&game, OPPONENT).len(), 1);
        } else {
            assert!(player == OPPONENT && matches!(kind, DecisionKind::NewActive { .. }));
            let discard = sorted(game.ids(OPPONENT, Zone::Discard));
            assert_eq!(discard, [PLAIN, FIRE, GRASS]);
        }
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), 6);
    }
}

#[effect_test("次の相手の番の終わりに、このワザを受けたポケモンにダメカンを12個のせる。")]
fn counters_come_at_the_end_of_the_next_turn() {
    const TEXT: &str = "次の相手の番の終わりに、このワザを受けたポケモンにダメカンを12個のせる。";
    let you = Side::new().deck([FIRE; 3]);
    let mut game = fight(Some((120, None)), TEXT, HOLDER.into(), you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 12);
    game.end_turn();
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 24);
}

#[effect_test(
    "相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。"
)]
fn a_chosen_attack_is_forbidden_for_a_turn() {
    const TEXT: &str = "相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。";
    let mut holder = with_text(Some((30, None)), TEXT);
    holder.attacks.push(attack(Some((10, None)), ""));
    holder.attacks[1].name = "ほかのワザ".to_owned();
    let opponent = Side::new().active(HOLDER);
    let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
    game.use_attack(0);
    let second = game.decision().choices()[1];
    game.apply(second);
    game.decision();
    assert_eq!(game.offered_attacks(), [0]);
}
