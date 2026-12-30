//! スカーレット＆バイオレットより前に作られ、あとの商品に再録されたカード（#273）。

use super::*;

const NO_COINS: &[CoinFace] = &[];
const SILENT: &str = "おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。";
const WALL: &str = "このポケモンがバトル場にいるかぎり、おたがいの場・手札・トラッシュにあるポケモン（超ポケモンはのぞく）の特性は、すべてなくなる。";
const TOXIN: &str = "このポケモンに「ポケモンのどうぐ」がついているなら、おたがいの場・手札・トラッシュのカードに書かれている特性（「ダストオキシン」をのぞく）は、すべてなくなる。";
/// 手札で使う特性。
const WING: &str = "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをトラッシュする。自分の山札を上から1枚見て、もとにもどす。";
/// 山札からトラッシュされたときに働く特性。
const BURST: &str = "相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で山札からトラッシュされたとき、相手の山札を上から8枚トラッシュする。";

fn fight(
    cards: Vec<CardData>,
    holder: Pokemon,
    coins: &[CoinFace],
    you: Side,
    opponent: Side,
) -> Game {
    let scenario = place(cards, holder, no_card(), you, opponent);
    scenario.coins(coins.iter().copied()).build()
}

/// `text` のワザを持つ [`HOLDER`] が、そのワザを使った場面。
fn attack_with(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    coins: &[CoinFace],
    you: Side,
    opponent: Side,
) -> Game {
    let mut game = fight(Vec::new(), with_text(damage, text), coins, you, opponent);
    game.use_attack(0);
    game
}

fn use_card(
    cards: Vec<CardData>,
    kind: TrainerKind,
    text: &str,
    you: Side,
    opponent: Side,
) -> Game {
    let card = trainer(CARD.0, kind, text);
    place(cards, holder(), card, you.hand([CARD]), opponent).build()
}

fn playable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

fn active_id(game: &Game, player: PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

fn gifted(mut pokemon: Pokemon, text: &str) -> CardData {
    pokemon.abilities.push(ability(text));
    CardData::Pokemon(pokemon)
}

// --- ワザ ---

/// どちらか 1 つのタイプの基本エネルギーだけをトラッシュする。
#[effect_test(
    "このポケモンについている炎または雷の基本エネルギーをすべてトラッシュし、トラッシュしたエネルギーの枚数×60ダメージ。"
)]
fn all_basic_energies_of_one_type_become_damage() {
    const TEXT: &str = "このポケモンについている炎または雷の基本エネルギーをすべてトラッシュし、トラッシュしたエネルギーの枚数×60ダメージ。";
    for (energies, option, left, damage) in [
        (vec![FIRE, FIRE, LIGHTNING, GRASS], Some(0), 2, 12),
        (vec![FIRE, FIRE, LIGHTNING, GRASS], Some(1), 3, 6),
        (vec![FIRE, GRASS, FIRE], None, 1, 12),
        (vec![LIGHTNING, SPECIAL], None, 1, 6),
        (vec![GRASS], None, 1, 0),
    ] {
        let you = Side::new().active(pokemon(HOLDER).energies(energies));
        let mut game = attack_with(Some((60, TIMES)), TEXT, NO_COINS, you, plain());
        if let Some(option) = option {
            game.choose_option(option);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(attached(&game, YOU), [left]);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("コインを投げて「うら」なら、自分にも10ダメージ。")]
fn tails_also_damage_the_user() {
    const TEXT: &str = "コインを投げて「うら」なら、自分にも10ダメージ。";
    for (coin, own) in [(Heads, 0), (Tails, 1)] {
        let you = Side::new().active(HOLDER);
        let mut game = attack_with(Some((30, None)), TEXT, &[coin], you, plain());
        game.decision();
        assert_eq!(counters(&game, OPPONENT), 3);
        assert_eq!(counters(&game, YOU), own);
    }
}

#[effect_test("自分の場にいるポケモンの数ぶんコインを投げ、「おもて」の数×20のダメージ。")]
fn each_own_pokemon_flips_a_coin() {
    const TEXT: &str = "自分の場にいるポケモンの数ぶんコインを投げ、「おもて」の数×20のダメージ。";
    let you = Side::new().active(HOLDER).bench(LEAF).bench(LEAF);
    let coins = [Heads, Tails, Heads, Heads];
    let mut game = attack_with(Some((20, TIMES)), TEXT, &coins, you, plain());
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 4);
    assert_eq!(game.coins_left(), 1);
}

#[effect_test(
    "お互いの場にいるポケモン全員から、それぞれダメージカウンターを1つずつ、とりのぞく。"
)]
fn every_pokemon_loses_one_counter() {
    const TEXT: &str =
        "お互いの場にいるポケモン全員から、それぞれダメージカウンターを1つずつ、とりのぞく。";
    let you = Side::new().active(pokemon(HOLDER).counters(3));
    let you = you.bench(LEAF).bench(pokemon(PLAIN).counters(1));
    let opponent = Side::new().active(pokemon(PLAIN).counters(2));
    let mut game = attack_with(None, TEXT, NO_COINS, you, opponent);
    game.decision();
    assert_eq!(counters(&game, YOU), 2);
    assert_eq!(on_bench(&game, YOU), [0, 0]);
    assert_eq!(counters(&game, OPPONENT), 1);
}

#[effect_test("相手にダメージカウンターがのっている時、このワザのダメージは「-30」される。")]
fn a_damaged_opponent_takes_less() {
    const TEXT: &str =
        "相手にダメージカウンターがのっている時、このワザのダメージは「-30」される。";
    for (before, after) in [(0, 4), (1, 2)] {
        let opponent = Side::new().active(pokemon(PLAIN).counters(before));
        let you = Side::new().active(HOLDER);
        let minus = Some(DamageMark::Minus);
        let mut game = attack_with(Some((40, minus)), TEXT, NO_COINS, you, opponent);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), after);
    }
}

#[effect_test(
    "自分の控えポケモンを1匹選ぶ。その後、自分についている「水」エネルギーの数ぶんのダメージカウンターを、選んだポケモンからとりのぞく。（自分に控えがいないとき、このワザは失敗する。）"
)]
fn a_benched_pokemon_heals_for_each_energy_of_the_user() {
    const TEXT: &str = "自分の控えポケモンを1匹選ぶ。その後、自分についている「水」エネルギーの数ぶんのダメージカウンターを、選んだポケモンからとりのぞく。（自分に控えがいないとき、このワザは失敗する。）";
    let active = pokemon(HOLDER).energies([WATER, FIRE, WATER]).counters(5);
    let you = Side::new().active(active.clone());
    let you = you.bench(pokemon(PLAIN).counters(3));
    let you = you.bench(pokemon(EX).counters(3)).bench(LEAF);
    let mut game = attack_with(None, TEXT, NO_COINS, you, plain());
    assert_eq!(offered(&mut game), [PLAIN, EX]);
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(on_bench(&game, YOU), [3, 1, 0]);
    assert_eq!(counters(&game, YOU), 5);
    // 控えがいなければ、何も起きない。
    let mut alone = attack_with(None, TEXT, NO_COINS, Side::new().active(active), plain());
    assert_eq!(alone.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&alone, YOU), 5);
}

#[effect_test(
    "［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。"
)]
fn any_heads_cause_a_chosen_condition() {
    const TEXT: &str = "［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。";
    let conditions = [
        SpecialCondition::Poisoned,
        SpecialCondition::Asleep,
        SpecialCondition::Confused,
    ];
    let start = |coins: &[CoinFace], energies: Vec<CardId>| {
        let opponent = Side::new().active(pokemon(PLAIN).energies(energies));
        let you = Side::new().active(HOLDER);
        attack_with(Some((10, None)), TEXT, coins, you, opponent)
    };
    for (option, condition) in (0..).zip(conditions) {
        // 3 枚目は、ねむりのポケモンチェックで投げる。
        let mut game = start(&[Tails, Heads, Tails], vec![FIRE, GRASS]);
        game.choose_option(option);
        game.decision();
        for other in conditions {
            assert_eq!(is(&game, OPPONENT, other), other == condition);
        }
    }
    for (coins, energies) in [(&[Tails, Tails][..], vec![FIRE, GRASS]), (&[], vec![])] {
        let mut game = start(coins, energies);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.coins_left(), 0);
        assert!(!conditions.iter().any(|&other| is(&game, OPPONENT, other)));
    }
}

#[effect_test(
    "相手のベンチポケモンを1匹選び、そのポケモンにも20ダメージ。［ベンチへのダメージは弱点・抵抗力の計算をしない。］"
)]
fn a_benched_pokemon_is_also_damaged() {
    const TEXT: &str = "相手のベンチポケモンを1匹選び、そのポケモンにも20ダメージ。［ベンチへのダメージは弱点・抵抗力の計算をしない。］";
    let opponent = plain().bench(EX).bench(PLAIN);
    let you = Side::new().active(HOLDER);
    let mut game = attack_with(Some((100, None)), TEXT, NO_COINS, you, opponent);
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 10);
    assert_eq!(on_bench(&game, OPPONENT), [2, 0]);
}

// --- 特性 ---

/// 2 枚あれば、必ず 2 枚を加える。1 枚なら、その 1 枚を加える（公式 Q&A のカイリューEX）。選べるのは
/// たねポケモンだけ。
#[effect_test(
    "この特性は、このカードを手札からベンチに出したとき、1回使える。自分のトラッシュからたねポケモン（「カイリューEX」をのぞく）を2枚選び、相手に見せてから、手札に加える。"
)]
fn two_pokemon_return_from_the_discard_pile() {
    const TEXT: &str = "この特性は、このカードを手札からベンチに出したとき、1回使える。自分のトラッシュからたねポケモン（「カイリューEX」をのぞく）を2枚選び、相手に見せてから、手札に加える。";
    let start = |discarded: Vec<CardId>| {
        let mut user = with_ability(TEXT);
        user.name = "カイリューEX".to_owned();
        let you = plain().hand([HOLDER]).discard(discarded);
        let mut game = fight(Vec::new(), user, NO_COINS, you, plain());
        let card = game.in_hand(YOU, HOLDER);
        game.apply(Choice::PlayBasic { card });
        game
    };
    let mut game = start(vec![HOLDER, LEAF, FIRE, EX, PLAIN, STAGE1]);
    activate(&mut game);
    assert_eq!(offered(&mut game), sorted(vec![LEAF, EX, PLAIN]));
    must_pick(&mut game, PLAIN);
    must_pick(&mut game, EX);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), sorted(vec![EX, PLAIN]));
    assert_eq!(
        discard(&game, YOU),
        sorted(vec![HOLDER, FIRE, LEAF, STAGE1])
    );
    let mut one = start(vec![HOLDER, LEAF]);
    activate(&mut one);
    must_pick(&mut one, LEAF);
    main_phase(&mut one);
    assert_eq!(hand(&one, YOU), [LEAF]);
    assert_eq!(
        ability_offered(&mut start(vec![HOLDER, FIRE, STAGE1])),
        None
    );
}

/// のせる先は別のポケモンだけ。特性の効果を受けないポケモンも選べ、取り除いたダメカンはなくなる（公式 Q&A の
/// かがやくフーディン）。
#[effect_test(
    "自分の番に1回使える。相手の場のポケモン1匹にのっているダメカンを2個まで選び、相手の別のポケモン1匹にのせ替える。"
)]
fn counters_move_between_the_opponents_pokemon() {
    const TEXT: &str = "自分の番に1回使える。相手の場のポケモン1匹にのっているダメカンを2個まで選び、相手の別のポケモン1匹にのせ替える。";
    let start = |bench: &[PokemonSpec]| {
        let opponent = Side::new().active(pokemon(PLAIN).counters(3));
        let opponent = bench
            .iter()
            .fold(opponent, |side, spec| side.bench(spec.clone()));
        let you = Side::new().active(HOLDER);
        fight(Vec::new(), with_ability(TEXT), NO_COINS, you, opponent)
    };
    for (option, to, active, bench) in [
        (0, EX, 2, [1, 0, 1]),
        (1, EX, 1, [2, 0, 1]),
        (1, HIDER, 1, [0, 0, 1]),
    ] {
        let mut game = start(&[EX.into(), HIDER.into(), pokemon(LEAF).counters(1)]);
        activate(&mut game);
        assert_eq!(offered(&mut game), sorted(vec![PLAIN, LEAF]));
        must_pick(&mut game, PLAIN);
        game.choose_option(option);
        assert_eq!(offered(&mut game), sorted(vec![EX, HIDER, LEAF]));
        must_pick(&mut game, to);
        main_phase(&mut game);
        assert_eq!(counters(&game, OPPONENT), active);
        assert_eq!(on_bench(&game, OPPONENT), bench);
        assert_eq!(ability_offered(&mut game), None);
    }
    // 1 個しかのっていなければ、数は選ばない。
    let mut one = start(&[pokemon(LEAF).counters(1)]);
    activate(&mut one);
    must_pick(&mut one, LEAF);
    must_pick(&mut one, PLAIN);
    main_phase(&mut one);
    assert_eq!(counters(&one, OPPONENT), 4);
    // 別のポケモンがいなければ、使えない。
    assert_eq!(ability_offered(&mut start(&[])), None);
}

/// つけるたびに使える。ほかのエネルギーをつけたときや、ほかのポケモンにつけたときは使えない。
#[effect_test(
    "この特性は、自分の手札から「プラズマエネルギー」をこのポケモンにつけるたび、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
)]
fn attaching_the_named_energy_calls_a_benched_pokemon() {
    const TEXT: &str = "この特性は、自分の手札から「プラズマエネルギー」をこのポケモンにつけるたび、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    let start = || {
        let plasma = CardData::SpecialEnergy(SpecialEnergy {
            id: FIRST,
            name: "プラズマエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: NOT_TESTED.to_owned(),
        });
        let you = Side::new().active(HOLDER).bench(PLAIN).hand([FIRST, FIRE]);
        let opponent = plain().bench(EX).bench(LEAF);
        fight(vec![plasma], with_ability(TEXT), NO_COINS, you, opponent)
    };
    let mut game = start();
    let holder = game.active(YOU).card();
    attach(&mut game, YOU, FIRST, holder);
    activate(&mut game);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(active_id(&game, OPPONENT), LEAF);
    assert_eq!(ability_offered(&mut game), None);

    let mut other = start();
    attach(&mut other, YOU, FIRE, holder);
    assert_eq!(ability_offered(&mut other), None);
    let mut benched = start();
    let on_bench = benched.bench(YOU, 0).card();
    attach(&mut benched, YOU, FIRST, on_bench);
    assert_eq!(ability_offered(&mut benched), None);
}

/// 自分の手札で使う特性を、使えるか。
fn uses_from_hand(game: &mut Game) -> bool {
    let pokemon = game.in_hand(YOU, FIRST);
    let ability = ptcg_engine::AbilityIndex(0);
    game.offers(Choice::UseAbility { pokemon, ability })
}

/// `player` のバトルポケモンの特性が、働いているか。
fn has_ability(game: &Game, player: PlayerId) -> bool {
    let view = game.state().observe(YOU);
    let active = view.player(player).active().unwrap();
    active.stats().unwrap().abilities_active()
}

/// 進化ポケモンの特性は、なくならない。
#[effect_test("おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。")]
fn basic_pokemon_lose_their_abilities_everywhere() {
    for stadium in [false, true] {
        for stage in [Stage::Basic, Stage::Stage1] {
            let mut bird = named(FIRST, "とぶポケモン", 100);
            bird.stage = stage;
            bird.evolves_from = (stage != Stage::Basic).then(|| "ふつうのポケモン".to_owned());
            let you = Side::new().active(GIFTED).hand([FIRST]).deck([FIRE; 2]);
            let you = if stadium { you.stadium(CARD) } else { you };
            let card = trainer(CARD.0, TrainerKind::Stadium, SILENT);
            let cards = vec![gifted(bird, WING)];
            let mut game = place(cards, holder(), card, you, plain()).build();
            assert_eq!(has_ability(&game, YOU), !stadium);
            let kept = !stadium || stage == Stage::Stage1;
            assert_eq!(uses_from_hand(&mut game), kept);
        }
    }
}

/// 山札からトラッシュされたたねポケモンの特性も、トラッシュにあるので働かない。
#[test]
fn an_ability_that_works_in_the_discard_pile_disappears_too() {
    const MILL: &str = "相手の山札を上から3枚トラッシュする。";
    for (stadium, left) in [(false, 12), (true, 20)] {
        let burr = gifted(named(FIRST, "はじけるポケモン", 300), BURST);
        let you = Side::new().active(HOLDER).deck([FIRE; 20]);
        let you = if stadium { you.stadium(CARD) } else { you };
        let opponent = plain().deck([GRASS, FIRST, GRASS, GRASS, GRASS]);
        let card = trainer(CARD.0, TrainerKind::Stadium, SILENT);
        let mut game = place(vec![burr], with_text(None, MILL), card, you, opponent).build();
        hit(&mut game);
        assert_eq!(deck_size(&game, YOU), left);
    }
}

/// サイレントラボが出ていれば、ソーナンスの特性がなくなり、進化ポケモンの特性は働く（公式 Q&A）。
#[test]
fn the_stadium_removes_the_ability_of_the_wall() {
    let mut wall = with_ability(WALL);
    wall.pokemon_type = EnergyType::Psychic;
    let evolved = evolution(FIRST, "とくせいしんか", Stage::Stage1, "ふつうのポケモン");
    let opponent = Side::new().active(FIRST);
    let mut evolved = evolved;
    evolved.pokemon_type = EnergyType::Grass;
    let cards = vec![gifted(evolved, NOT_TESTED)];
    for (stadium, works) in [(false, false), (true, true)] {
        let you = Side::new().active(HOLDER);
        let you = if stadium { you.stadium(CARD) } else { you };
        let card = trainer(CARD.0, TrainerKind::Stadium, SILENT);
        let game = place(cards.clone(), wall.clone(), card, you, opponent.clone()).build();
        assert_eq!(has_ability(&game, OPPONENT), works);
        assert_eq!(has_ability(&game, YOU), !works);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、おたがいの場・手札・トラッシュにあるポケモン（超ポケモンはのぞく）の特性は、すべてなくなる。"
)]
fn only_pokemon_of_the_type_keep_their_abilities() {
    for (active, energy_type, kept) in [
        (true, EnergyType::Grass, false),
        (true, EnergyType::Psychic, true),
        (false, EnergyType::Grass, true),
    ] {
        let mut wall = with_ability(WALL);
        wall.pokemon_type = EnergyType::Psychic;
        let mut bird = named(FIRST, "とぶポケモン", 100);
        bird.pokemon_type = energy_type;
        let you = if active {
            Side::new().active(HOLDER)
        } else {
            plain().bench(HOLDER)
        };
        let you = you.hand([FIRST]).deck([FIRE; 2]);
        let opponent = Side::new().active(FIRST);
        let mut game = fight(vec![gifted(bird, WING)], wall, NO_COINS, you, opponent);
        assert_eq!(has_ability(&game, OPPONENT), kept);
        assert_eq!(uses_from_hand(&mut game), kept);
    }
}

/// 「ダストオキシン」どうしは、なくしあわない。
#[effect_test(
    "このポケモンに「ポケモンのどうぐ」がついているなら、おたがいの場・手札・トラッシュのカードに書かれている特性（「ダストオキシン」をのぞく）は、すべてなくなる。"
)]
fn a_tool_lets_the_pokemon_remove_all_other_abilities() {
    for tool in [false, true] {
        let mut dust = with_ability(TOXIN);
        dust.abilities[0].name = "ダストオキシン".to_owned();
        let bird = gifted(named(FIRST, "とぶポケモン", 100), WING);
        let spec = pokemon(HOLDER);
        let spec = if tool { spec.tools([TOOL]) } else { spec };
        let you = Side::new()
            .active(spec.clone())
            .hand([FIRST])
            .deck([FIRE; 2]);
        let mut game = fight(
            vec![bird.clone()],
            dust.clone(),
            NO_COINS,
            you,
            Side::new().active(GIFTED),
        );
        assert_eq!(has_ability(&game, OPPONENT), !tool);
        assert_eq!(uses_from_hand(&mut game), !tool);
        let you = Side::new().active(spec.clone());
        let opponent = Side::new().active(spec);
        let both = fight(vec![bird], dust, NO_COINS, you, opponent);
        assert!(has_ability(&both, YOU) && has_ability(&both, OPPONENT));
    }
}

/// 山札のポケモンの特性は、なくならない（公式 Q&A のメタグロス「エントリー」とダストオキシン）。手札の
/// 「効果によってしか場に出せない」ポケモンは、ふつうに進化できる（公式 Q&A のイルカマンex）。
#[test]
fn a_pokemon_that_hides_its_way_in_evolves_as_usual() {
    const ONLY: &str =
        "このカードは、「イルカマン」の特性「マイティチェンジ」の効果によってしか場に出せない。";
    for tool in [false, true] {
        let mut dust = with_ability(TOXIN);
        dust.abilities[0].name = "ダストオキシン".to_owned();
        let hero = evolution(FIRST, "イルカマンex", Stage::Stage1, "ふつうのポケモン");
        let cards = vec![gifted(hero, ONLY), named_card(SECOND, "イルカマン")];
        let spec = pokemon(HOLDER);
        let spec = if tool { spec.tools([TOOL]) } else { spec };
        let you = Side::new().active(spec).bench(PLAIN).hand([FIRST]);
        let mut game = fight(cards, dust, NO_COINS, you, plain());
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, FIRST),
            target: game.bench(YOU, 0).card(),
        };
        assert_eq!(game.offers(evolve), tool);
    }
}

// --- トレーナーズ ---

#[effect_test(
    "このカードは、自分の手札を2枚トラッシュしなければ使えない。 相手の場のポケモンについているエネルギーを、1個トラッシュする。"
)]
fn two_cards_buy_the_loss_of_an_energy() {
    const TEXT: &str = "このカードは、自分の手札を2枚トラッシュしなければ使えない。\n相手の場のポケモンについているエネルギーを、1個トラッシュする。";
    let supporter = TrainerKind::Supporter;
    let start = |hand: &[CardId], energies: &[CardId]| {
        let opponent = plain().bench(pokemon(EX).energies(energies.to_vec()));
        let you = plain().hand(hand.to_vec());
        use_card(Vec::new(), supporter, TEXT, you, opponent)
    };
    let mut game = start(&[LEAF, LEAF, FIRE], &[GRASS, WATER]);
    game.play(CARD);
    answer(&mut game, &[LEAF, LEAF, WATER]);
    main_phase(&mut game);
    assert_eq!(attached(&game, OPPONENT), [0, 1]);
    assert_eq!(hand(&game, YOU), [FIRE]);
    assert!(!playable(&mut start(&[LEAF], &[GRASS])));
    assert!(!playable(&mut start(&[LEAF, LEAF], &[])));
}

/// スタジアムと「ポケモンのどうぐ」を、合わせて 2 枚まで。使うなら 1 枚は選ぶ。
#[effect_test("場にある「ポケモンのどうぐ」または「スタジアム」を、2枚までトラッシュする。")]
fn up_to_two_tools_and_stadiums_are_blown_away() {
    const TEXT: &str =
        "場にある「ポケモンのどうぐ」または「スタジアム」を、2枚までトラッシュする。";
    let start = |stadium: bool, tools: bool| {
        let you = if stadium {
            plain().stadium(FIELD)
        } else {
            plain()
        };
        let opponent = if tools {
            let active = pokemon(PLAIN).tools([TOOL]);
            Side::new().active(active).bench(pokemon(EX).tools([TOOL]))
        } else {
            plain()
        };
        use_card(Vec::new(), TrainerKind::Item, TEXT, you, opponent)
    };
    let left = |game: &Game| {
        let active = game.active(OPPONENT).tools().len();
        let bench = game.state().zones(OPPONENT).bench().iter();
        let bench: usize = bench.map(|pokemon| pokemon.tools().len()).sum();
        let stadium = discard(game, YOU).contains(&FIELD);
        (active + bench, stadium)
    };
    // どうぐを `tools` 枚選び、スタジアムを選ぶか決める。
    for (tools, stadium, after) in [
        (0, true, (2, true)),
        (1, true, (1, true)),
        (1, false, (1, false)),
        (2, false, (0, false)),
    ] {
        let mut game = start(true, true);
        game.play(CARD);
        for _ in 0..tools {
            pick(&mut game, TOOL);
        }
        if tools < 2 {
            game.done();
            if stadium && tools == 0 {
                must_pick(&mut game, FIELD);
            } else if stadium {
                pick(&mut game, FIELD);
            } else {
                game.done();
            }
        }
        main_phase(&mut game);
        assert_eq!(left(&game), after);
    }
    let mut no_stadium = start(false, true);
    no_stadium.play(CARD);
    must_pick(&mut no_stadium, TOOL);
    game_done(&mut no_stadium);
    assert_eq!(left(&no_stadium), (1, false));
    let mut only_stadium = start(true, false);
    only_stadium.play(CARD);
    answer(&mut only_stadium, &[]);
    main_phase(&mut only_stadium);
    assert_eq!(left(&only_stadium), (0, true));
    assert!(!playable(&mut start(false, false)));
}

/// これ以上選ばずに、番の中の行動にもどる。
fn game_done(game: &mut Game) {
    game.done();
    main_phase(game);
}

/// 出したばかりのポケモンにも、最初の番にも使える。2 進化ポケモンだけでも使え、「ポケモンEX」だけでは使えない
/// （公式 Q&A のミツル）。
#[effect_test(
    "自分の場のポケモン1匹（「ポケモンEX」をのぞく）から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）"
)]
fn a_pokemon_except_the_old_ex_evolves_from_the_deck() {
    const TEXT: &str = "自分の場のポケモン1匹（「ポケモンEX」をのぞく）から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）";
    let cards = || {
        let old = [CardTag::OldEx, CardTag::RuleBox];
        let ex = tagged(named(FIRST, "むかしのEX", 180), old);
        let mega = evolution(SECOND, "MむかしのEX", Stage::Stage1, "むかしのEX");
        [ex, mega].map(CardData::Pokemon).to_vec()
    };
    let start = |you: Side| {
        let you = you.deck([STAGE1, FIRE, SECOND]);
        use_card(cards(), TrainerKind::Supporter, TEXT, you, plain())
    };
    let mut game = start(Side::new().active(FIRST).bench(PLAIN).bench(LEAF));
    game.play(CARD);
    assert_eq!(offered(&mut game), [STAGE1]);
    pick(&mut game, STAGE1);
    must_pick(&mut game, PLAIN);
    main_phase(&mut game);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), STAGE1);
    assert_eq!(deck_size(&game, YOU), 2);
    assert!(playable(&mut start(Side::new().active(STAGE2))));
    assert!(!playable(&mut start(Side::new().active(FIRST))));
}

/// ダメージが増えるのは、「カスミのポケモン」が使うワザの、相手のバトルポケモンへのダメージだけ。
#[effect_test(
    "手札からカードを2枚選んでトラッシュしなければ、このカードは使えない。 「カスミのポケモン」が使うワザが対戦ポケモンにダメージを与える時、この番だけ、そのダメージは「+20」される。（控えポケモンへのダメージは、そのまま）"
)]
fn the_owners_pokemon_hit_harder() {
    const TEXT: &str = "手札からカードを2枚選んでトラッシュしなければ、このカードは使えない。\n「カスミのポケモン」が使うワザが対戦ポケモンにダメージを与える時、この番だけ、そのダメージは「+20」される。（控えポケモンへのダメージは、そのまま）";
    const ALSO: &str =
        "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for (name, damage) in [("カスミのヒトデマン", 12), ("ヒトデマン", 10)] {
        let mut star = named(FIRST, name, 100);
        star.attacks.clear();
        star.attacks.push(attack(Some((100, None)), ALSO));
        let you = Side::new().active(FIRST).hand([LEAF, LEAF, FIRE]);
        let opponent = plain().bench(EX);
        let cards = vec![CardData::Pokemon(star)];
        let mut game = use_card(cards, TrainerKind::Supporter, TEXT, you, opponent);
        game.play(CARD);
        answer(&mut game, &[LEAF, FIRE]);
        main_phase(&mut game);
        game.use_attack(0);
        answer(&mut game, &[EX]);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(on_bench(&game, OPPONENT), [2]);
    }
    let one = plain().hand([LEAF]);
    let mut short = use_card(Vec::new(), TrainerKind::Supporter, TEXT, one, plain());
    assert!(!playable(&mut short));
}
