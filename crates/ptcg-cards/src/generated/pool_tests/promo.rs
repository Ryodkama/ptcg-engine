//! M6a とプロモのカード（#264）。

use ptcg_engine::{ChanceMode, ChanceOutcome, GameConfig, GameState, StepResult};

use super::*;

/// 「ピカチュウ」と「ピカチュウex」と、名前に「ピカチュウ」を含む別のポケモン。
fn others() -> Vec<CardData> {
    vec![
        named_card(FIRST, "ピカチュウ"),
        named_card(SECOND, "ピカチュウex"),
        named_card(THIRD, "トウホクのピカチュウ"),
    ]
}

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

fn use_card(kind: TrainerKind, text: &str, cards: Vec<CardData>, you: Side) -> Scenario {
    place(
        cards,
        holder(),
        trainer(CARD.0, kind, text),
        you.hand([CARD]),
        plain(),
    )
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

fn weak_to(id: CardId, name: &str, energy_type: EnergyType) -> Pokemon {
    let mut pokemon = named(id, name, 400);
    pokemon.weakness = Some(Weakness {
        energy_type,
        modifier: WeaknessModifier::Times(2),
    });
    pokemon
}

// --- ワザ ---

/// 数えるのは「ピカチュウ」と「ピカチュウex」だけ（公式 Q&A のピカチュウ「ピカれんさ」とトウホクの
/// ピカチュウ）。
#[effect_test("自分の場の「ピカチュウ（『ポケモンex』をふくむ）」の数×40ダメージ。")]
fn only_the_named_pokemon_and_its_ex_are_counted() {
    const TEXT: &str = "自分の場の「ピカチュウ（『ポケモンex』をふくむ）」の数×40ダメージ。";
    let mut holder = with_text(Some((40, TIMES)), TEXT);
    holder.name = "ピカチュウ".to_owned();
    let you = Side::new().active(HOLDER).bench(FIRST).bench(SECOND);
    let mut game = fight(
        others(),
        holder,
        &[],
        you.bench(THIRD).bench(PLAIN),
        plain(),
    );
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 12);
}

/// 「スピアー」を含む別の名前は数えない。
#[test]
fn a_longer_name_is_not_counted_as_the_named_pokemon() {
    const TEXT: &str = "自分の場の「スピアー（『ポケモンex』をふくむ）」の数×110ダメージ。";
    let longer = vec![named_card(FIRST, "ロケット団のスピアー")];
    let you = Side::new().active(HOLDER).bench(BEE).bench(BEE_EX);
    let holder = with_text(Some((110, TIMES)), TEXT);
    let mut game = fight(longer, holder, &[], you.bench(FIRST), plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 22);
}

/// 「ポケモンex」のカードが無くても読める。
#[test]
fn a_name_without_an_ex_card_is_read() {
    const TEXT: &str = "自分の場の「ピカチュウ（『ポケモンex』をふくむ）」の数×40ダメージ。";
    let holder = with_text(Some((40, TIMES)), TEXT);
    let you = Side::new().active(HOLDER).bench(FIRST);
    let only = vec![named_card(FIRST, "ピカチュウ")];
    let mut game = fight(only, holder, &[], you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 4);
}

#[effect_test(
    "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から「基本雷エネルギー」を選び、このポケモンにつける。そして山札を切る。"
)]
fn heads_charge_this_pokemon_with_one_type() {
    const TEXT: &str = "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から「基本雷エネルギー」を選び、このポケモンにつける。そして山札を切る。";
    let you = || {
        let deck = [LIGHTNING, FIRE, LIGHTNING, LIGHTNING];
        Side::new().active(HOLDER).deck(deck)
    };
    let holder = with_text(None, TEXT);
    let coins = [Heads, Heads, Tails];
    let mut game = fight(Vec::new(), holder.clone(), &coins, you(), plain());
    game.use_attack(0);
    for _ in 0..2 {
        assert_eq!(offered(&mut game), [LIGHTNING]);
        pick(&mut game, LIGHTNING);
    }
    game.decision();
    assert_eq!(attached(&game, YOU), [2]);
    let mut game = fight(Vec::new(), holder, &[Tails], you(), plain());
    hit(&mut game);
    assert_eq!(attached(&game, YOU), [0]);
}

#[effect_test(
    "自分の山札を上から3枚トラッシュし、その中からカードを1枚選び、相手に見せて、手札に加える。"
)]
fn one_of_the_discarded_cards_is_taken() {
    const TEXT: &str = "自分の山札を上から3枚トラッシュし、その中からカードを1枚選び、相手に見せて、手札に加える。";
    let you = Side::new()
        .active(HOLDER)
        .deck([EX, FIRE, GRASS, LEAF])
        .discard([PLAIN]);
    let mut game = fight(Vec::new(), with_text(None, TEXT), &[], you, plain());
    game.use_attack(0);
    // 前からトラッシュにあったカードは選べない。
    assert_eq!(offered(&mut game), sorted(vec![FIRE, GRASS, EX]));
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), [EX]);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Discard)),
        sorted(vec![PLAIN, FIRE, GRASS])
    );
}

/// ちょうど 30 枚のときだけ働き、とったサイドも山札にもどす（公式 Q&A のサーフゴー）。
#[effect_test(
    "自分の手札が30枚なら、自分のサイドを2枚とる。その後、自分の手札をすべて山札にもどして切る。"
)]
fn a_hand_of_exactly_this_size_takes_prizes() {
    const TEXT: &str = "自分の手札が30枚なら、自分のサイドを2枚とる。その後、自分の手札をすべて山札にもどして切る。";
    for (cards, prizes, hand, deck) in [(29, 6, 29, 3), (30, 4, 0, 35), (31, 6, 31, 3)] {
        let you = Side::new()
            .active(HOLDER)
            .hand(vec![GRASS; cards])
            .deck([FIRE; 3]);
        let mut game = fight(Vec::new(), with_text(None, TEXT), &[], you, plain());
        game.use_attack(0);
        finish_knock_outs(&mut game);
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), prizes, "{cards} 枚");
        assert_eq!(game.ids(YOU, Zone::Hand).len(), hand);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), deck);
    }
}

const TRANSFORM: &str = "コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。";

/// 場に出せない条件のあるポケモンと化石は選べない（公式 Q&A のメタモン）。
#[effect_test(
    "コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。"
)]
fn the_user_is_replaced_by_a_pokemon_in_the_deck() {
    let mut hero = named(FIRST, "イルカマンex", 340);
    hero.abilities.push(ability(
        "このカードは、「イルカマン」の特性「マイティチェンジ」の効果によってしか場に出せない。",
    ));
    let game = |coin| {
        let active = pokemon(HOLDER)
            .energies([FIRE])
            .counters(3)
            .condition(SpecialCondition::Poisoned);
        let you = Side::new()
            .active(active)
            .deck([STAGE2, FIRST, FOSSIL, EX, FIRE]);
        let hero = vec![CardData::Pokemon(hero.clone())];
        fight(hero, with_text(None, TRANSFORM), &[coin], you, plain())
    };
    let mut heads = game(Heads);
    heads.use_attack(0);
    assert_eq!(offered(&mut heads), sorted(vec![STAGE2, EX]));
    pick(&mut heads, STAGE2);
    heads.decision();
    let active = heads.active(YOU);
    assert_eq!(heads.id_of(active.card()), STAGE2);
    assert_eq!(active.energies().len(), 1);
    // 3 個と、ポケモンチェックのどくの 1 個。
    assert_eq!(counters(&heads, YOU), 4);
    assert!(has(&heads, YOU, SpecialCondition::Poisoned));
    let deck = sorted(heads.ids(YOU, Zone::Deck));
    assert_eq!(deck, sorted(vec![HOLDER, FIRST, FOSSIL, EX, FIRE]));
    let mut tails = game(Tails);
    hit(&mut tails);
    assert_eq!(tails.id_of(tails.active(YOU).card()), HOLDER);
}

/// ワザを使ったのは変身する前のポケモンなので、「古代」のポケモンに変身しても数えない（公式 Q&A のコライドン
/// 「はじょうもうこう」とメタモン）。
#[test]
fn an_attack_used_before_transforming_is_not_of_the_new_pokemon() {
    const SURGE: &str = "前の自分の番、このポケモン以外の「古代」のポケモンがワザを使っていたなら、150ダメージ追加。";
    let ancient = |mut pokemon: Pokemon| {
        pokemon.retreat = RetreatCost(0);
        CardData::Pokemon(tagged(pokemon, [CardTag::Ancient]))
    };
    let mut surge = with_text(Some((10, PLUS)), SURGE);
    surge.id = SECOND;
    surge.name = "ためすコライドン".to_owned();
    for (user, damage) in [(HOLDER, 1), (FIRST, 16)] {
        let cards = vec![
            ancient(named(FIRST, "むかしのポケモン", 300)),
            ancient(surge.clone()),
        ];
        let you = Side::new().active(user).bench(SECOND).deck([FIRST; 4]);
        let holder = with_text(None, TRANSFORM);
        let mut game = fight(cards, holder, &[Heads], you, plain());
        game.use_attack(0);
        if user == HOLDER {
            pick(&mut game, FIRST);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        game.end_turn();
        let before = counters(&game, OPPONENT);
        let bench = game.bench(YOU, 0).card();
        game.apply(Choice::Retreat);
        game.choose(bench);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT) - before, damage);
    }
}

#[effect_test("自分のポケモン全員についている基本エネルギーのタイプの数×50ダメージ。")]
fn types_of_basic_energies_in_play_are_counted() {
    const TEXT: &str = "自分のポケモン全員についている基本エネルギーのタイプの数×50ダメージ。";
    let you = Side::new()
        .active(pokemon(HOLDER).energies([FIRE, FIRE, SPECIAL]))
        .bench(pokemon(LEAF).energies([WATER, FIRE]))
        .bench(pokemon(PLAIN).energies([GRASS]));
    // 相手のポケモンについているエネルギーは数えない。
    let opponent = Side::new().active(pokemon(PLAIN).energies([DARK]));
    let holder = with_text(Some((50, TIMES)), TEXT);
    let mut game = fight(Vec::new(), holder, &[], you, opponent);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 15);
}

#[effect_test("最大HPが「30」の自分のベンチポケモンの数×30ダメージ。")]
fn benched_pokemon_with_this_maximum_hp_are_counted() {
    const TEXT: &str = "最大HPが「30」の自分のベンチポケモンの数×30ダメージ。";
    let small = vec![
        CardData::Pokemon(named(FIRST, "ちいさいポケモン", 30)),
        CardData::Pokemon(named(SECOND, "すこし大きいポケモン", 40)),
    ];
    // ダメカンがのっていても、最大 HP で数える。
    let you = Side::new()
        .active(HOLDER)
        .bench(FIRST)
        .bench(pokemon(FIRST).counters(2))
        .bench(pokemon(SECOND).counters(1));
    let holder = with_text(Some((30, TIMES)), TEXT);
    let mut game = fight(small, holder, &[], you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 6);
}

#[effect_test("このポケモンについている炎水雷エネルギーを1個ずつ選び、トラッシュする。")]
fn one_energy_of_each_type_is_discarded() {
    const TEXT: &str = "このポケモンについている炎水雷エネルギーを1個ずつ選び、トラッシュする。";
    let active = pokemon(HOLDER).energies([FIRE, FIRE, WATER, LIGHTNING, GRASS]);
    let you = Side::new().active(active);
    let holder = with_text(Some((250, None)), TEXT);
    let mut game = fight(Vec::new(), holder, &[], you, plain());
    game.use_attack(0);
    while game.waiting().0 == YOU {
        let id = offered(&mut game)[0];
        must_pick(&mut game, id);
    }
    assert_eq!(
        sorted(game.ids(YOU, Zone::Discard)),
        sorted(vec![FIRE, WATER, LIGHTNING])
    );
    assert_eq!(attached(&game, YOU), [2]);
}

#[effect_test(
    "自分の場の「イッカネズミ」の数ぶんコインを投げ、オモテの数×2枚ぶん、相手の山札を上からトラッシュする。"
)]
fn each_named_pokemon_flips_a_coin_to_mill() {
    const TEXT: &str = "自分の場の「イッカネズミ」の数ぶんコインを投げ、オモテの数×2枚ぶん、相手の山札を上からトラッシュする。";
    let mice = vec![
        named_card(FIRST, "イッカネズミ"),
        named_card(SECOND, "イッカネズミex"),
    ];
    let mut holder = with_text(None, TEXT);
    holder.name = "イッカネズミ".to_owned();
    // 「イッカネズミex」は、別の名前なので数えない。
    let you = Side::new().active(HOLDER).bench(FIRST).bench(FIRST);
    let coins = [Heads, Tails, Heads, Heads];
    let mut game = fight(mice, holder, &coins, you.bench(SECOND), plain());
    hit(&mut game);
    assert_eq!(game.coins_left(), 1);
    assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), 4);
}

// --- 特性 ---

const PHEROMONE: &str = "自分の場に「バルビート」がいるなら、はたらく。このポケモンがいるかぎり、おたがいのバトルポケモンの弱点は「×3」で計算する。";

/// 効果を受けないポケモンの弱点は、変わらない（公式 Q&A のイルミーゼとヤバソチャ「ばけがくれ」）。
#[effect_test(
    "自分の場に「バルビート」がいるなら、はたらく。このポケモンがいるかぎり、おたがいのバトルポケモンの弱点は「×3」で計算する。"
)]
fn weakness_is_tripled_while_the_partner_is_in_play() {
    let mut hider = weak_to(SECOND, "かくれる弱いポケモン", EnergyType::Fire);
    hider.abilities.push(ability(
        "このポケモンは、相手のワザや特性の効果を受けない。",
    ));
    let cards = || {
        vec![
            named_card(FIRST, "バルビート"),
            CardData::Pokemon(hider.clone()),
            CardData::Pokemon(weak_to(THIRD, "弱いポケモン", EnergyType::Fire)),
        ]
    };
    for (partner, target, damage) in [
        (FIRST, THIRD, 30),
        (PLAIN, THIRD, 20),
        (FIRST, SECOND, 20),
        (FIRST, PLAIN, 10),
    ] {
        let you = Side::new().active(PLAIN).bench(HOLDER).bench(partner);
        let opponent = Side::new().active(target).bench(PLAIN);
        let mut game = fight(cards(), with_ability(PHEROMONE), &[], you, opponent);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

const STRIKE_BACK: &str = "このポケモンがいるかぎり、自分のバトル場の「ヨワシ（『ポケモンex』をふくむ）」が、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを3個のせる。";

/// 何匹いても、それぞれが働く（公式 Q&A のヨワシ）。
#[effect_test(
    "このポケモンがいるかぎり、自分のバトル場の「ヨワシ（『ポケモンex』をふくむ）」が、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを3個のせる。"
)]
fn the_school_strikes_back_for_the_named_active_pokemon() {
    let mut holder = with_ability(STRIKE_BACK);
    holder.name = "ヨワシ".to_owned();
    let cards = || {
        vec![
            named_card(FIRST, "ヨワシex"),
            named_card(SECOND, "むれのヨワシ"),
        ]
    };
    for (active, benched, struck) in [
        (HOLDER, 0, 3),
        (HOLDER, 2, 9),
        (FIRST, 1, 3),
        (SECOND, 1, 0),
        (PLAIN, 1, 0),
    ] {
        let opponent = (0..benched).fold(Side::new().active(active), |side, _| side.bench(HOLDER));
        let you = Side::new().active(PLAIN);
        let mut game = fight(cards(), holder.clone(), &[], you, opponent);
        game.use_attack(0);
        while let (OPPONENT, DecisionKind::TriggerOrder { .. }) = game.waiting() {
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        assert_eq!(counters(&game, YOU), struck, "{active:?} と {benched} 匹");
    }
}

const GOOD_SLEEP: &str = "このポケモンがねむりのとき、ポケモンチェックで、このポケモンがねむりから回復しなかったなら、このポケモンのHPを、すべて回復する。";

#[effect_test(
    "このポケモンがねむりのとき、ポケモンチェックで、このポケモンがねむりから回復しなかったなら、このポケモンのHPを、すべて回復する。"
)]
fn staying_asleep_heals_all_damage() {
    for (condition, coin, left) in [
        (Some(SpecialCondition::Asleep), Tails, 0),
        (Some(SpecialCondition::Asleep), Heads, 5),
        (None, Tails, 5),
    ] {
        let holder = pokemon(HOLDER).counters(5);
        let holder = match condition {
            Some(condition) => holder.condition(condition),
            None => holder,
        };
        let you = Side::new().active(holder);
        let mut game = fight(Vec::new(), with_ability(GOOD_SLEEP), &[coin], you, plain());
        game.end_turn();
        game.decision();
        assert_eq!(counters(&game, YOU), left);
    }
}

/// きぜつするかは、ポケモンチェックの効果をすべて行ったあとに確かめる（上級ガイド p.14）。
#[test]
fn staying_asleep_heals_before_knock_outs() {
    for (coin, survives) in [(Tails, true), (Heads, false)] {
        let holder = pokemon(HOLDER)
            .counters(19)
            .condition(SpecialCondition::Asleep)
            .condition(SpecialCondition::Poisoned);
        let you = Side::new().active(holder).bench(PLAIN);
        let mut game = fight(Vec::new(), with_ability(GOOD_SLEEP), &[coin], you, plain());
        game.end_turn();
        game.decision();
        assert_eq!(game.ids(YOU, Zone::Discard).is_empty(), survives);
        if survives {
            assert_eq!(counters(&game, YOU), 0);
        }
    }
}

/// 相手のねむりのコインを待つ間に保存しても、先に決まった自分のぶんの回復は残る。
#[test]
fn the_heal_is_kept_while_waiting_for_the_other_coin() {
    let asleep = || {
        pokemon(HOLDER)
            .counters(5)
            .condition(SpecialCondition::Asleep)
    };
    let you = Side::new().active(asleep());
    let opponent = Side::new().active(asleep());
    let holder = with_ability(GOOD_SLEEP);
    let mut game = place(Vec::new(), holder, no_card(), you, opponent)
        .config(GameConfig {
            chance: ChanceMode::External,
            ..GameConfig::default()
        })
        .build();
    game.end_turn();
    assert!(matches!(game.step(), StepResult::Chance(_)));
    game.state_mut().apply_chance(ChanceOutcome::Tails).unwrap();
    assert!(matches!(game.step(), StepResult::Chance(_)));
    let saved = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    *game.state_mut() = restored;
    game.state_mut().apply_chance(ChanceOutcome::Heads).unwrap();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (0, 5));
    assert!(has(&game, YOU, SpecialCondition::Asleep));
    assert!(!has(&game, OPPONENT, SpecialCondition::Asleep));
}

// --- トレーナーズ ---

#[effect_test(
    "自分の山札から、名前に「ワザマシン」とつく「ポケモンのどうぐ」を3枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn tools_named_technical_machine_are_searched() {
    const TEXT: &str = "自分の山札から、名前に「ワザマシン」とつく「ポケモンのどうぐ」を3枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let machine = |id: CardId, kind, name: &str| {
        let mut card = trainer(id.0, kind, NOT_TESTED);
        if let CardData::Trainer(card) = &mut card {
            card.name = name.to_owned();
        }
        card
    };
    let cards = vec![
        machine(FIRST, TrainerKind::Tool, "ワザマシン エヴォリューション"),
        machine(SECOND, TrainerKind::Item, "わざマシンマシン"),
        machine(THIRD, TrainerKind::Item, "ワザマシンのグッズ"),
    ];
    let deck = [FIRST, SECOND, THIRD, TOOL, FIRST, FIRST, FIRST];
    let mut game = use_card(TrainerKind::Item, TEXT, cards, plain().deck(deck)).build();
    game.play(CARD);
    for _ in 0..3 {
        assert_eq!(offered(&mut game), [FIRST]);
        pick(&mut game, FIRST);
    }
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRST; 3]);
}

/// HP がまんたんでも、特殊状態なら選べる（公式 Q&A のポケモンセンターのお姉さん）。
#[effect_test("自分のポケモン1匹のHPを「60」回復し、特殊状態もすべて回復する。")]
fn a_pokemon_is_healed_and_recovers() {
    const TEXT: &str = "自分のポケモン1匹のHPを「60」回復し、特殊状態もすべて回復する。";
    let poisoned = || pokemon(PLAIN).condition(SpecialCondition::Poisoned);
    let game = |active: PokemonSpec, bench: PokemonSpec| {
        let you = Side::new().active(active).bench(bench);
        use_card(TrainerKind::Supporter, TEXT, Vec::new(), you).build()
    };
    let mut full = game(poisoned(), pokemon(EX).counters(8));
    full.play(CARD);
    assert_eq!(offered(&mut full), sorted(vec![PLAIN, EX]));
    must_pick(&mut full, PLAIN);
    main_phase(&mut full);
    assert!(!has(&full, YOU, SpecialCondition::Poisoned));
    assert_eq!(on_bench(&full, YOU), [8]);
    let mut hurt = game(PLAIN.into(), pokemon(EX).counters(8));
    hurt.play(CARD);
    must_pick(&mut hurt, EX);
    main_phase(&mut hurt);
    assert_eq!(on_bench(&hurt, YOU), [2]);
    // だれも変わらなければ、使えない。
    let mut idle = game(PLAIN.into(), EX.into());
    let card = idle.in_hand(YOU, CARD);
    assert!(!idle.offers(Choice::Play { card }));
}

const INSURANCE: &str = "このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を3枚引く。";

#[effect_test(
    "このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を3枚引く。"
)]
fn damage_from_the_type_of_the_weakness_draws_cards() {
    let card = || trainer(CARD.0, TrainerKind::Tool, INSURANCE);
    let holders = || {
        vec![
            CardData::Pokemon(weak_to(FIRST, "雷に弱いポケモン", EnergyType::Lightning)),
            CardData::Pokemon(weak_to(SECOND, "炎に弱いポケモン", EnergyType::Fire)),
        ]
    };
    for (user, target, drawn) in [
        (SPARK, FIRST, 3),
        (SPARK, SECOND, 0),
        (SPARK, PLAIN, 0),
        (PLAIN, FIRST, 0),
    ] {
        let opponent = Side::new().active(pokemon(target).tools([CARD]));
        let you = Side::new().active(user);
        let mut game = place(holders(), holder(), card(), you, opponent).build();
        hit(&mut game);
        // 番のはじめに引く 1 枚を足す。
        assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), drawn + 1);
    }
}

#[effect_test(
    "好きなポケモンを相手に紹介しながら、自分の山札を3枚引く。相手は、好きな気持ちが伝わったなら、「いいね！」と言ってもよい。"
)]
fn introducing_a_pokemon_draws_cards() {
    const TEXT: &str = "好きなポケモンを相手に紹介しながら、自分の山札を3枚引く。相手は、好きな気持ちが伝わったなら、「いいね！」と言ってもよい。";
    let you = plain().deck([FIRE; 4]);
    let mut game = use_card(TrainerKind::Supporter, TEXT, Vec::new(), you).build();
    play(&mut game);
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE; 3]);
}

#[effect_test(
    "コインを1回投げる。オモテなら「150」、ウラなら「30」、自分のバトルポケモンのHPを回復する。"
)]
fn the_coin_decides_how_much_is_healed() {
    const TEXT: &str = "コインを1回投げる。オモテなら「150」、ウラなら「30」、自分のバトルポケモンのHPを回復する。";
    for (coin, left) in [(Heads, 5), (Tails, 17)] {
        let you = Side::new().active(pokemon(PLAIN).counters(20));
        let game = use_card(TrainerKind::Supporter, TEXT, Vec::new(), you);
        let mut game = game.coins([coin]).build();
        play(&mut game);
        assert_eq!(counters(&game, YOU), left);
    }
    // HP がまんたんなら、どちらの面でも何も起きないので使えない。
    let game = use_card(TrainerKind::Supporter, TEXT, Vec::new(), plain());
    let mut game = game.build();
    let card = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::Play { card }));
}
