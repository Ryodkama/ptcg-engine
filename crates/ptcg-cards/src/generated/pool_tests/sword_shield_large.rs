//! 剣盾期のカードのうち、大きな仕組みを使う効果文の、全体の型（#294）。

use super::*;

/// トラッシュの [`HOLDER`] の特性。
fn in_discard(game: &Game) -> Choice {
    let mut cards = game.state().zones(YOU).discard().iter().copied();
    Choice::UseAbility {
        pokemon: cards.find(|&card| game.id_of(card) == HOLDER).unwrap(),
        ability: AbilityIndex(0),
    }
}

/// `text` の特性を持つカードがトラッシュにある場面。
fn discarded(text: &str, you: Side) -> Game {
    scenario(with_ability(text), no_card(), you, plain()).build()
}

/// `text` の特性を持つカードを、番のはじめに引く場面。
fn drawn(text: &str, you: Side) -> Game {
    let you = you.deck([HOLDER, FIRE, GRASS, LEAF, WATER]);
    let scenario = scenario(with_ability(text), no_card(), you, plain());
    scenario.from_turn_start().build()
}

fn full_bench() -> Side {
    (0..5).fold(plain(), |side, _| side.bench(LEAF))
}

/// 使ったあとも番は続く。ベンチに空きが無ければ使えない（公式 Q&A のゲンガー「やみよのいざない」）。
#[effect_test(
    "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、このポケモンにダメカンを3個のせる。"
)]
fn a_discarded_pokemon_enters_the_bench_damaged() {
    const TEXT: &str = "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、このポケモンにダメカンを3個のせる。";
    let mut game = discarded(TEXT, plain().discard([FIRE, HOLDER]));
    let ability = in_discard(&game);
    game.apply(ability);
    main_phase(&mut game);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), HOLDER);
    assert_eq!(on_bench(&game, YOU), [3]);
    assert_eq!(discard(&game, YOU), [FIRE]);

    let mut full = discarded(TEXT, full_bench().discard([HOLDER]));
    let ability = in_discard(&full);
    assert!(!full.offers(ability));
}

/// トラッシュに基本エネルギーが無くても使え、番が終わる（公式 Q&A のホウオウV「しんかのほのお」）。
#[effect_test(
    "このカードがトラッシュにあるなら、自分の番に1回使えて、使ったなら、自分の番は終わる。このカードをベンチに出す。その後、自分のトラッシュから基本エネルギーを4枚まで選び、このポケモンにつける。"
)]
fn a_discarded_pokemon_enters_the_bench_with_energies_and_ends_the_turn() {
    const TEXT: &str = "このカードがトラッシュにあるなら、自分の番に1回使えて、使ったなら、自分の番は終わる。このカードをベンチに出す。その後、自分のトラッシュから基本エネルギーを4枚まで選び、このポケモンにつける。";
    for energies in [0, 5] {
        let mut trash = vec![HOLDER, SPECIAL];
        trash.extend(vec![FIRE; energies]);
        let mut game = discarded(TEXT, plain().discard(trash));
        let ability = in_discard(&game);
        game.apply(ability);
        let count = energies.min(4);
        answer(&mut game, &vec![FIRE; count]);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(attached(&game, YOU), [0, count]);
    }
}

/// 山札が無くても使える（公式 Q&A のエンペルト「きんきゅうふじょう」）。
#[effect_test(
    "自分の番に、このカードがトラッシュにあり、自分の手札が1枚もないなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。"
)]
fn a_discarded_pokemon_enters_the_bench_with_an_empty_hand_and_draws() {
    const TEXT: &str = "自分の番に、このカードがトラッシュにあり、自分の手札が1枚もないなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。";
    for (deck, drawn) in [(5, 3), (0, 0)] {
        let you = plain().discard([HOLDER]).deck(vec![FIRE; deck]);
        let mut game = discarded(TEXT, you);
        let ability = in_discard(&game);
        game.apply(ability);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU), vec![FIRE; drawn]);
        assert_eq!(on_bench(&game, YOU), [0]);
    }
    let mut holding = discarded(TEXT, plain().discard([HOLDER]).hand([FIRE]));
    let ability = in_discard(&holding);
    assert!(!holding.offers(ability));
}

#[effect_test(
    "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。このカードを、自分の手札にもどす。"
)]
fn a_discarded_pokemon_returns_to_the_hand() {
    const TEXT: &str = "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。このカードを、自分の手札にもどす。";
    let mut game = discarded(TEXT, plain().discard([HOLDER, FIRE]));
    let ability = in_discard(&game);
    game.apply(ability);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [HOLDER]);
    assert_eq!(discard(&game, YOU), [FIRE]);
}

#[effect_test(
    "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。"
)]
fn a_pokemon_drawn_for_the_turn_enters_the_bench() {
    const TEXT: &str = "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。";
    let mut game = drawn(TEXT, plain());
    activate(&mut game);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, YOU), [0]);
    assert_eq!(hand(&game, YOU), []);

    let mut kept = drawn(TEXT, plain());
    kept.done();
    main_phase(&mut kept);
    assert_eq!(hand(&kept, YOU), [HOLDER]);

    main_phase(&mut drawn(TEXT, full_bench()));
}

#[effect_test(
    "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。その後、自分の山札を3枚引く。"
)]
fn a_pokemon_drawn_for_the_turn_enters_the_bench_and_draws() {
    const TEXT: &str = "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。その後、自分の山札を3枚引く。";
    let mut game = drawn(TEXT, plain());
    activate(&mut game);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, YOU), [0]);
    assert_eq!(hand(&game, YOU), sorted(vec![FIRE, GRASS, LEAF]));
}

/// 「ザクロ」は、コストでトラッシュできない。手札に加えても、サポートを使ったことにならない（公式 Q&A のザクロ）。
#[effect_test(
    "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。自分の番に、自分の手札（「ザクロ」をのぞく）を2枚トラッシュするなら、この「ザクロ」を自分のトラッシュから、相手に見せて、手札に加える。（この効果は、自分の番に使えるサポートの枚数にふくまない。）"
)]
fn a_supporter_returns_from_the_discard_for_two_other_cards() {
    const TEXT: &str = "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。自分の番に、自分の手札（「ザクロ」をのぞく）を2枚トラッシュするなら、この「ザクロ」を自分のトラッシュから、相手に見せて、手札に加える。（この効果は、自分の番に使えるサポートの枚数にふくまない。）";
    let mut card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
    if let CardData::Trainer(card) = &mut card {
        card.name = "ザクロ".to_owned();
    }
    let mut fighter = named(FIRST, "たたかうポケモン", 300);
    fighter.pokemon_type = EnergyType::Fighting;
    let table = |hand: &[CardId]| {
        let more = vec![CardData::Pokemon(fighter.clone())];
        let you = Side::new().active(FIRST).discard([CARD]);
        let you = you.hand(hand.iter().copied());
        place(more, holder(), card.clone(), you, plain()).build()
    };
    let from_discard = |game: &Game| Choice::UseInDiscard {
        card: game.state().zones(YOU).discard()[0],
    };
    let mut game = table(&[FIRE, GRASS]);
    let choice = from_discard(&game);
    game.apply(choice);
    answer(&mut game, &[FIRE, GRASS]);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [CARD]);
    play(&mut game);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 13);

    let mut short = table(&[FIRE, CARD]);
    let choice = from_discard(&short);
    assert!(!short.offers(choice));
}

/// 使わずに手札に加えたら、使えない（公式 Q&A のきんのたま）。
#[effect_test(
    "このカードは、自分の番のはじめに、山札からこのカードを引いたとき、手札に加える前に使う。自分の山札を3枚引く。"
)]
fn an_item_is_used_only_when_drawn_for_the_turn() {
    const TEXT: &str = "このカードは、自分の番のはじめに、山札からこのカードを引いたとき、手札に加える前に使う。自分の山札を3枚引く。";
    let game = || {
        let card = trainer(CARD.0, TrainerKind::Item, TEXT);
        let you = plain().hand([CARD]).deck([CARD, FIRE, GRASS, LEAF]);
        let scenario = scenario(holder(), card, you, plain());
        scenario.from_turn_start().build()
    };
    let mut used = game();
    let choice = used.decision().choices()[0];
    assert!(matches!(choice, Choice::Play { .. }));
    used.apply(choice);
    main_phase(&mut used);
    assert_eq!(hand(&used, YOU), sorted(vec![CARD, FIRE, GRASS, LEAF]));
    assert_eq!(discard(&used, YOU), [CARD]);
    assert!(!playable(&mut used));

    let mut kept = game();
    kept.done();
    main_phase(&mut kept);
    assert_eq!(hand(&kept, YOU), [CARD, CARD]);
    assert!(!playable(&mut kept));
}

// --- 相手のグッズとサポート ---

const HAMMER: (TrainerKind, &str) = (
    TrainerKind::Item,
    "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。",
);
const GRUNT: (TrainerKind, &str) = (
    TrainerKind::Supporter,
    "相手の場のポケモンについているエネルギーを1個選び、相手の手札にもどす。",
);

/// ベンチの [`HOLDER`] が `text` の特性を持つ相手に、`card` を使い、バトルポケモンの炎、特殊、ベンチポケモンの炎、
/// 特殊エネルギーを、それぞれ選んだとき、付いたままか。守られているエネルギーも選べる。
fn energies_kept(text: &str, (kind, card): (TrainerKind, &str)) -> [bool; 4] {
    [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(at, energy)| {
        let energized = |id| pokemon(id).energies([FIRE, SPECIAL]);
        let opponent = Side::new()
            .active(energized(PLAIN))
            .bench(energized(HOLDER));
        let card = trainer(CARD.0, kind, card);
        let scenario = scenario(with_ability(text), card, plain().hand([CARD]), opponent);
        let mut game = scenario.coins([Heads]).build();
        play(&mut game);
        let holder = match at {
            0 => game.active(OPPONENT),
            _ => game.bench(OPPONENT, 0),
        };
        let chosen = holder.energies()[energy];
        game.choose(chosen);
        main_phase(&mut game);
        attached(&game, OPPONENT) == [2, 2]
    })
}

/// 公式 Q&A のホーホー「みはりばん」。
#[effect_test(
    "このポケモンがいるかぎり、自分のベンチポケモンについている基本エネルギーは、相手のグッズまたはサポートによる、トラッシュする効果を受けない。"
)]
fn basic_energies_on_the_bench_are_not_discarded_by_the_opponents_trainers() {
    const TEXT: &str = "このポケモンがいるかぎり、自分のベンチポケモンについている基本エネルギーは、相手のグッズまたはサポートによる、トラッシュする効果を受けない。";
    assert_eq!(energies_kept(TEXT, HAMMER), [false, false, true, false]);
    assert_eq!(energies_kept(TEXT, GRUNT), [false; 4]);
}

/// 公式 Q&A のヨクバリス「ふてぶてしっぽ」。
#[effect_test(
    "このポケモンがいるかぎり、自分のポケモンについているエネルギーは、相手のグッズまたはサポートによる、トラッシュする効果と手札や山札にもどす効果を受けない。"
)]
fn energies_are_not_moved_by_the_opponents_trainers() {
    const TEXT: &str = "このポケモンがいるかぎり、自分のポケモンについているエネルギーは、相手のグッズまたはサポートによる、トラッシュする効果と手札や山札にもどす効果を受けない。";
    assert_eq!(energies_kept(TEXT, HAMMER), [true; 4]);
    assert_eq!(energies_kept(TEXT, GRUNT), [true; 4]);
}

/// ベンチにいれば変わらない。山札が無ければ使えない（公式 Q&A のダーテング「てんぐのかえだま」）。
#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手の手札にあるサポートの効果は、すべて「自分の山札を3枚引く。」になる。"
)]
fn the_opponents_supporters_only_draw() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手の手札にあるサポートの効果は、すべて「自分の山札を3枚引く。」になる。";
    let game = |deck: usize, opponent: Side| {
        let card = trainer(CARD.0, GRUNT.0, GRUNT.1);
        let you = plain().hand([CARD]).deck(vec![FIRE; deck]);
        scenario(with_ability(TEXT), card, you, opponent).build()
    };
    let active = || Side::new().active(pokemon(HOLDER).energies([FIRE]));
    let mut drawing = game(4, active());
    play(&mut drawing);
    main_phase(&mut drawing);
    assert_eq!(hand(&drawing, YOU), [FIRE; 3]);
    assert_eq!(attached(&drawing, OPPONENT), [1]);
    assert!(!playable(&mut game(0, active())));

    let bench = Side::new().active(pokemon(PLAIN).energies([FIRE]));
    let mut usual = game(4, bench.bench(HOLDER));
    play(&mut usual);
    answer(&mut usual, &[]);
    assert_eq!(attached(&usual, OPPONENT), [0, 0]);
    assert_eq!(hand(&usual, YOU), []);
}

fn playable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

/// あいこのあと、`won` のとおりに勝負をつける。
fn play_signs(game: &mut Game, won: bool) {
    let signs = [HandSign::Rock, HandSign::Rock, HandSign::Paper];
    let last = if won {
        HandSign::Rock
    } else {
        HandSign::Scissors
    };
    for sign in signs.into_iter().chain([last]) {
        game.apply(Choice::HandSign(sign));
    }
}

/// あいこなら、勝ち負けが決まるまで続ける（公式 Q&A のバリヤード「トリックビンタ」）。
#[effect_test(
    "相手プレイヤーとジャンケンをし、自分が勝ったなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。"
)]
fn winning_the_hand_game_guards_the_user() {
    const TEXT: &str = "相手プレイヤーとジャンケンをし、自分が勝ったなら、次の相手の番、このポケモンはワザのダメージや効果を受けない。";
    for (won, taken) in [(true, 0), (false, 10)] {
        let attacker = with_text(Some((90, None)), TEXT);
        let you = Side::new().deck([FIRE; 2]);
        let mut game = holder_game(attacker, HOLDER.into(), you, plain().deck([FIRE; 2]));
        game.use_attack(0);
        play_signs(&mut game, won);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), 9);
        assert_eq!(counters(&game, YOU), taken);
    }
}

/// 山札が 2 枚でもジャンケンをする（公式 Q&A のダンペイ）。
#[effect_test(
    "自分の山札を2枚引く。相手プレイヤーとジャンケンをし、自分が勝ったなら、さらに2枚引く。"
)]
fn winning_the_hand_game_draws_more() {
    const TEXT: &str =
        "自分の山札を2枚引く。相手プレイヤーとジャンケンをし、自分が勝ったなら、さらに2枚引く。";
    for (won, deck, drawn) in [(true, 5, 4), (false, 5, 2), (true, 2, 2)] {
        let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
        let you = plain().hand([CARD]).deck(vec![FIRE; deck]);
        let mut game = scenario(holder(), card, you, plain()).build();
        play(&mut game);
        play_signs(&mut game, won);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU).len(), drawn);
        assert_eq!(deck_size(&game, YOU), deck - drawn);
    }
}

/// トラッシュで特性がなくなっているポケモンは、「特性「●●」を持つポケモン」に数えず、その特性で使うこともできない。
#[test]
fn pokemon_in_the_discard_without_their_abilities_are_not_counted() {
    const MANY: &str =
        "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが4枚以上あるなら、140ダメージ追加。";
    const SILENT: &str =
        "おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。";
    const RISE: &str = "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、このポケモンにダメカンを3個のせる。";
    for stadium in [false, true] {
        let mut ghost = named(FIRST, "かくれるポケモン", 60);
        ghost.abilities.push(ability(RISE));
        ghost.abilities[0].name = "ばけがくれ".to_owned();
        let you = Side::new().active(HOLDER).discard([FIRST; 4]);
        let you = if stadium { you.stadium(CARD) } else { you };
        let attacker = with_text(Some((70, Some(DamageMark::Plus))), MANY);
        let card = trainer(CARD.0, TrainerKind::Stadium, SILENT);
        let cards = vec![CardData::Pokemon(ghost)];
        let mut game = place(cards, attacker, card, you.deck([FIRE]), plain()).build();
        let pokemon = game.state().zones(YOU).discard()[0];
        let rise = Choice::UseAbility {
            pokemon,
            ability: AbilityIndex(0),
        };
        assert_eq!(game.offers(rise), !stadium);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), if stadium { 7 } else { 21 });
    }
}

const RISE_WHEN_DRAWN: &str = "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。その後、自分の山札を3枚引く。";
const TAKEN_AS_PRIZE: &str = "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出す。その後、コインを1回投げオモテなら、さらにサイドを1枚とる。";
/// ムゲンダイナVMAX の、悪タイプしか場に出せなくする特性。
const DARK_ONLY: &str = "自分の場のポケモン全員が悪タイプならはたらく。自分のベンチに出せる悪ポケモンの数は8匹になり、別のタイプは場に出せない。（この特性がはたらかなくなったとき、ベンチが5匹になるまでトラッシュする。）";

/// [`DARK_ONLY`] を持つ [`FIRST`]。
fn dark_only() -> CardData {
    let mut dark = named(FIRST, "むげんのポケモン", 300);
    dark.pokemon_type = EnergyType::Darkness;
    dark.abilities.push(ability(DARK_ONLY));
    CardData::Pokemon(dark)
}

/// 手札に加える前に出すので、手札から場に出せなくする特性では止まらない（公式 Q&A のクワガノンVと、同じ「手札に
/// 加える前に」のきんのたま）。
#[test]
fn a_drawn_pokemon_enters_the_bench_though_it_cannot_be_played_from_the_hand() {
    const KEEP_OUT: &str = "このポケモンがバトル場にいるかぎり、相手は手札から特性を持つポケモン（「ロケット団のポケモン」をのぞく）を場に出せない。";
    /// 後半の効果が無い文（公式 Q&A のハスブレロ「トップエントリー」）。
    const ONLY_RISE: &str = "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。";
    for (text, in_hand) in [(ONLY_RISE, 0), (RISE_WHEN_DRAWN, 3)] {
        let mut guard = named(FIRST, "ロケット団のへび", 200);
        guard.abilities.push(ability(KEEP_OUT));
        let you = plain().deck([HOLDER, FIRE, GRASS, LEAF, WATER]);
        let opponent = Side::new().active(FIRST).deck([FIRE]);
        let cards = vec![CardData::Pokemon(guard)];
        let holder = with_ability(text);
        let mut game = place(cards, holder, no_card(), you, opponent)
            .from_turn_start()
            .build();
        let DecisionKind::DrawnCard { card } = game.decision().kind() else {
            panic!("引いたカードを使えない");
        };
        let ability = AbilityIndex(0);
        game.apply(Choice::UseAbility {
            pokemon: card,
            ability,
        });
        main_phase(&mut game);
        assert_eq!(game.id_of(game.bench(YOU, 0).card()), HOLDER);
        assert_eq!(hand(&game, YOU).len(), in_hand);
    }
}

/// 場に出せないタイプなら、ベンチに出す特性は使えず、後半の効果だけを得ることもできない。
#[test]
fn abilities_that_bench_the_card_need_a_card_that_can_enter_play() {
    const IN_DISCARD: [&str; 3] = [
        "自分の番に、このカードがトラッシュにあり、自分の手札が1枚もないなら、1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。",
        "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、このポケモンにダメカンを3個のせる。",
        "このカードがトラッシュにあるなら、自分の番に1回使えて、使ったなら、自分の番は終わる。このカードをベンチに出す。その後、自分のトラッシュから基本エネルギーを4枚まで選び、このポケモンにつける。",
    ];
    for energy_type in [EnergyType::Water, EnergyType::Darkness] {
        let usable = energy_type == EnergyType::Darkness;
        let build = |text: &str, you: Side| {
            let mut holder = with_ability(text);
            holder.pokemon_type = energy_type;
            let you = you.active(FIRST);
            place(vec![dark_only()], holder, no_card(), you, plain())
        };
        for text in IN_DISCARD {
            let you = Side::new().discard([HOLDER]).deck([FIRE; 5]);
            let mut game = build(text, you).build();
            let ability = in_discard(&game);
            assert_eq!(game.offers(ability), usable, "{text}");
        }
        let you = Side::new().deck([HOLDER, FIRE, GRASS, LEAF, WATER]);
        let mut game = build(RISE_WHEN_DRAWN, you).from_turn_start().build();
        let asked = matches!(game.decision().kind(), DecisionKind::DrawnCard { .. });
        assert_eq!(asked, usable);

        let mut holder = with_ability(TAKEN_AS_PRIZE);
        holder.pokemon_type = energy_type;
        let you = Side::new().active(FIRST).prizes([HOLDER, FIRE]);
        let opponent = Side::new().active(LEAF).bench(PLAIN);
        let mut game = place(vec![dark_only()], holder, no_card(), you, opponent).build();
        game.use_attack(0);
        game.take_prize(0);
        let asked = matches!(game.decision().kind(), DecisionKind::TakenPrizes);
        assert_eq!(asked, usable);
    }
}

/// サイドからとったこのカードを使って、山札のポケモンをベンチに出す。使ったら、トラッシュする。
#[effect_test(
    "このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。自分の山札からポケモンを1枚選び、ベンチに出す。そして山札を切る。"
)]
fn a_ball_taken_as_a_prize_finds_a_pokemon() {
    const TEXT: &str = "このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。\n自分の山札からポケモンを1枚選び、ベンチに出す。そして山札を切る。";
    // 手札からは使えない。
    let you = plain().hand([CARD]).deck([STAGE1, FIRE]);
    let ball = || trainer(CARD.0, TrainerKind::Item, TEXT);
    let mut game = place(Vec::new(), with_ability(NOT_TESTED), ball(), you, plain()).build();
    let card = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::Play { card }));

    let you = Side::new().active(FIRST).prizes([CARD, FIRE]);
    let you = you.deck([STAGE1, FIRE]);
    let opponent = Side::new().active(LEAF).bench(PLAIN);
    let cards = vec![named_card(FIRST, "つよいポケモン")];
    let mut game = place(cards, with_ability(NOT_TESTED), ball(), you, opponent).build();
    game.use_attack(0);
    game.take_prize(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakenPrizes));
    let card = game.in_hand(YOU, CARD);
    game.apply(Choice::Play { card });
    // 進化ポケモンも、そのまま出せる。
    pick(&mut game, STAGE1);
    finish_knock_outs(&mut game);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), STAGE1);
    assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
}

/// トラッシュの 1 進化ポケモンが、ついているカードごとトラッシュしたこのポケモンのいた場所に出る。出した番には
/// 進化できない（公式 Q&A のゾロアークとヌマクロー）。
#[effect_test(
    "自分の番に1回使える。自分のトラッシュから1進化ポケモン（「ゾロアーク」をのぞく）を1枚選ぶ。その後、このポケモンと、ついているすべてのカードを、トラッシュし、このポケモンがいた場所に、選んだポケモンを出す。"
)]
fn a_stage_1_pokemon_in_the_discard_takes_the_place() {
    const TEXT: &str = "自分の番に1回使える。自分のトラッシュから1進化ポケモン（「ゾロアーク」をのぞく）を1枚選ぶ。その後、このポケモンと、ついているすべてのカードを、トラッシュし、このポケモンがいた場所に、選んだポケモンを出す。";
    const ONLY_BY_CHANGE: &str =
        "このカードは、「イルカマン」の特性「マイティチェンジ」の効果によってしか場に出せない。";
    const ONLY_BY_SHELL: &str = "このカードは、テッカニンの特性「からぬけ」の効果によってしか場に出せない。（このカードは、対戦準備でも場に出せない。）";
    let changing = |discard: Vec<CardId>, limit: Option<&str>| {
        let mut holder = with_ability(TEXT);
        holder.name = "ゾロアーク".to_owned();
        holder.stage = Stage::Stage1;
        holder.evolves_from = Some("ふつうのポケモン".to_owned());
        let mut next = evolution(
            FIRST,
            "いれかわるポケモン",
            Stage::Stage1,
            "ふつうのポケモン",
        );
        next.abilities.extend(limit.map(ability));
        let cards = vec![CardData::Pokemon(next)];
        let you = Side::new().active(pokemon(HOLDER).energies([GRASS]).counters(3));
        let you = you.discard(discard).deck([FIRE; 3]);
        place(cards, holder, no_card(), you, plain()).build()
    };
    let mut changed = changing(vec![HOLDER, LEAF, FIRST], None);
    let ability = ability_offered(&mut changed).unwrap();
    changed.apply(ability);
    assert_eq!(offered(&mut changed), [FIRST]);
    pick(&mut changed, FIRST);
    main_phase(&mut changed);
    assert_eq!(changed.id_of(changed.active(YOU).card()), FIRST);
    assert_eq!(attached(&changed, YOU), [0]);
    assert_eq!(counters(&changed, YOU), 0);
    let mut discard = changed.ids(YOU, Zone::Discard);
    discard.sort_unstable();
    let mut expected = [HOLDER, HOLDER, LEAF, GRASS];
    expected.sort_unstable();
    assert_eq!(discard, expected);

    // 選べるポケモンが無ければ使えない。
    let mut none = changing(vec![HOLDER, LEAF], None);
    assert_eq!(ability_offered(&mut none), None);

    // 場に出せないポケモンを選んだら、このポケモンは場に残り、同じ番にはもう使えない（公式 Q&A のイルカマンex）。
    for limit in [ONLY_BY_CHANGE, ONLY_BY_SHELL] {
        let mut stuck = changing(vec![FIRST], Some(limit));
        let ability = ability_offered(&mut stuck).unwrap();
        stuck.apply(ability);
        pick(&mut stuck, FIRST);
        main_phase(&mut stuck);
        assert_eq!(stuck.id_of(stuck.active(YOU).card()), HOLDER);
        assert_eq!(attached(&stuck, YOU), [1]);
        assert_eq!(ability_offered(&mut stuck), None);
    }
}
