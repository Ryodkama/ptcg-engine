//! M6 と M7 の、起動の特性、手札で使う特性、サポート、スタジアム（#261）。

use ptcg_engine::AbilityIndex;

use super::*;

const BOOST: &str = "自分の番に1回使える。自分の手札から「基本炎エネルギー」と「基本雷エネルギー」をそれぞれ1枚まで選び、自分の「エレキブル」または「ブーバーン」に好きなようにつける。";
const TRAP: &str = "場に自分のスタジアムが出ているなら、自分の番に1回使える。相手のバトルポケモンをどくとやけどにする。";
const LEAP: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを1枚選び、相手のポケモンにつける。";
const WING: &str = "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをトラッシュする。自分の山札を上から1枚見て、もとにもどす。";
const REPORTER: &str =
    "自分の山札を2枚引く。相手の手札を見る。相手の山札を上から1枚見て、もとにもどす。";
const ARENA: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモン（「ルールを持つポケモン」をのぞく）全員のHPを、それぞれ「20」回復してよい。";
const VISION: &str = "自分の番に1回使える。相手の山札を上から1枚見て、もとにもどす。その後、自分の山札を上から1枚見て、もとにもどす。";
const CURSE: &str = "このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。";
const TELEPATHIC: &str = "このカードは、ポケモンについているかぎり、超エネルギー1個ぶんとしてはたらく。このカードを手札から超ポケモンにつけたとき、自分の山札から超タイプのたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。";
const ROCKET: &str = "このカードは「ロケット団のポケモン」にしかつけられず、「ロケット団のポケモン」以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー2個ぶんとしてはたらく。";
const IGNITION: &str = "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。進化ポケモンについているなら、無色エネルギー3個ぶんとしてはたらく。";

fn special(id: CardId, name: &str, text: &str) -> CardData {
    CardData::SpecialEnergy(SpecialEnergy {
        id,
        name: name.to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: text.to_owned(),
    })
}

/// `viewer` から見た、`owner` の山札の中で分かっているカード。
fn known_in_deck(game: &Game, viewer: PlayerId, owner: PlayerId) -> Vec<CardId> {
    let seen = game.state().observe(viewer);
    let known = seen.player(owner).deck().known().iter();
    known.map(|card| card.id()).collect()
}

fn use_ability(game: &mut Game) {
    let ability = ability_offered(game).unwrap();
    game.apply(ability);
    game.decision();
}

/// 「エレキブルex」は別の名前なので、つけられない（公式 Q&A）。片方だけつけてもよい（公式 Q&A のゴウカザル
/// 「かえんぶとう」）。
#[effect_test(
    "自分の番に1回使える。自分の手札から「基本炎エネルギー」と「基本雷エネルギー」をそれぞれ1枚まで選び、自分の「エレキブル」または「ブーバーン」に好きなようにつける。"
)]
fn a_fire_and_a_lightning_energy_go_to_the_named_pokemon() {
    let named = [
        (FIRST, "エレキブル"),
        (SECOND, "ブーバーン"),
        (THIRD, "エレキブルex"),
    ];
    let game = |hand: Vec<CardId>, bench: &[CardId]| {
        let cards = named.map(|(id, name)| named_card(id, name)).to_vec();
        let you = Side::new().active(HOLDER).hand(hand).deck([FIRE]);
        let you = bench.iter().fold(you, |side, &id| side.bench(id));
        place(cards, with_ability(BOOST), no_card(), you, plain()).build()
    };
    let bench = [FIRST, SECOND, THIRD];
    let mut both = game(vec![FIRE, FIRE, LIGHTNING, GRASS], &bench);
    use_ability(&mut both);
    assert_eq!(offered(&mut both), [FIRE]);
    pick(&mut both, FIRE);
    pick(&mut both, LIGHTNING);
    pick(&mut both, FIRE);
    assert_eq!(offered(&mut both), [FIRST, SECOND]);
    pick(&mut both, FIRST);
    pick(&mut both, LIGHTNING);
    pick(&mut both, SECOND);
    main_phase(&mut both);
    assert_eq!(attached(&both, YOU), [0, 1, 1, 0]);
    assert_eq!(ability_offered(&mut both), None);

    let mut one = game(vec![LIGHTNING], &bench);
    use_ability(&mut one);
    attach_everything(&mut one, YOU, SECOND);
    assert_eq!(attached(&one, YOU), [0, 0, 1, 0]);

    assert_eq!(ability_offered(&mut game(vec![GRASS], &bench)), None);
    assert_eq!(ability_offered(&mut game(vec![FIRE], &[THIRD])), None);
}

#[effect_test(
    "場に自分のスタジアムが出ているなら、自分の番に1回使える。相手のバトルポケモンをどくとやけどにする。"
)]
fn an_own_stadium_allows_poison_and_burn() {
    let game = |you: Side, opponent: Side| {
        let you = you.active(HOLDER).deck([FIRE]);
        scenario(with_ability(TRAP), no_card(), you, opponent).build()
    };
    let mut own = game(Side::new().stadium(FIELD), plain());
    use_ability(&mut own);
    let conditions = own.active(OPPONENT).conditions();
    assert!(conditions.has(SpecialCondition::Poisoned));
    assert!(conditions.has(SpecialCondition::Burned));
    assert_eq!(ability_offered(&mut own), None);
    for (you, opponent) in [
        (Side::new(), plain().stadium(FIELD)),
        (Side::new(), plain()),
    ] {
        assert_eq!(ability_offered(&mut game(you, opponent)), None);
    }
}

/// [`LEAP`] の特性を持つポケモンに進化させ、特性を使ったところ。
fn leaping(cards: Vec<CardData>, bench: Option<CardId>, opponent: Side) -> Game {
    let mut holder = with_ability(LEAP);
    holder.stage = Stage::Stage1;
    holder.evolves_from = Some("ふつうのポケモン".to_owned());
    let you = Side::new().active(PLAIN).hand([HOLDER]).deck([FIRE]);
    let you = bench.into_iter().fold(you, Side::bench);
    let mut game = place(cards, holder, no_card(), you, opponent).build();
    let card = game.in_hand(YOU, HOLDER);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    use_ability(&mut game);
    game
}

/// 選ぶのもつける先を決めるのも、特性を使ったプレイヤー。エネルギーがあれば必ず選ぶ（公式 Q&A）。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを1枚選び、相手のポケモンにつける。"
)]
fn energy_seen_in_the_opponents_hand_is_attached_to_their_pokemon() {
    let opponent = || Side::new().active(PLAIN).bench(LEAF);
    let mut game = leaping(Vec::new(), None, opponent().hand([PLAIN, FIRE, WATER]));
    assert_eq!(sorted(offered(&mut game)), [FIRE, WATER]);
    assert!(!game.offers(Choice::Done));
    pick(&mut game, WATER);
    assert_eq!(offered(&mut game), [PLAIN, LEAF]);
    pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(attached(&game, OPPONENT), [0, 1]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [PLAIN, FIRE]);

    let mut none = leaping(Vec::new(), None, opponent().hand([PLAIN]));
    main_phase(&mut none);
    let seen = none.state().observe(YOU);
    assert_eq!(seen.player(OPPONENT).hand().known().len(), 1);
}

/// つけた番の終わりには残り、次の相手の番の終わりにトラッシュする（公式 Q&A）。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを1枚選び、相手のポケモンにつける。"
)]
fn energy_discarded_at_the_end_of_the_turn_stays_until_their_turn_ends() {
    let ignition = special(SECOND, "イグニッションエネルギー", IGNITION);
    let opponent = Side::new().active(PLAIN).hand([SECOND]).deck([FIRE; 3]);
    let mut game = leaping(vec![ignition], None, opponent);
    pick(&mut game, SECOND);
    pick(&mut game, PLAIN);
    main_phase(&mut game);
    let energies = |game: &Game| game.active(OPPONENT).energies().len();
    assert_eq!(energies(&game), 1);
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(energies(&game), 1);
    game.end_turn();
    game.decision();
    assert_eq!(energies(&game), 0);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [SECOND]);
}

/// 相手が手札からつけたことになる：自分の「むしばむのろい」が働き、「テレパス超エネルギー」の効果は相手が行う
/// （どちらも公式 Q&A）。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを1枚選び、相手のポケモンにつける。"
)]
fn energy_attached_by_this_ability_counts_as_attached_from_their_hand() {
    let mut cursed = named(FIRST, "のろうポケモン", 300);
    cursed.abilities.push(ability(CURSE));
    let telepathic = special(SECOND, "テレパス超エネルギー", TELEPATHIC);
    let mut psychic = named(THIRD, "ちょうポケモン", 100);
    psychic.pokemon_type = EnergyType::Psychic;
    let cards = vec![
        CardData::Pokemon(cursed),
        telepathic,
        CardData::Pokemon(psychic),
    ];
    let opponent = Side::new().active(THIRD).hand([SECOND]).deck([THIRD; 6]);
    let mut game = leaping(cards, Some(FIRST), opponent);
    pick(&mut game, SECOND);
    pick(&mut game, THIRD);
    let mut asked = Vec::new();
    while game.waiting() != (YOU, DecisionKind::MainAction) {
        let (player, kind) = game.waiting();
        if matches!(kind, DecisionKind::EffectChoice { .. }) {
            asked.push(player);
        }
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert!(!asked.is_empty() && asked.iter().all(|&player| player == OPPONENT));
    assert_eq!(counters(&game, OPPONENT), 2);
    assert_eq!(on_bench(&game, OPPONENT).len(), 2);
}

/// つけられないポケモンにつけたエネルギーはトラッシュする。手札からつけたことには変わりなく、「むしばむのろい」が
/// 働く（どちらも公式 Q&A からの類推）。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを1枚選び、相手のポケモンにつける。"
)]
fn energy_that_cannot_stay_still_counts_as_attached() {
    let mut cursed = named(FIRST, "のろうポケモン", 300);
    cursed.abilities.push(ability(CURSE));
    let rocket = special(SECOND, "ロケット団エネルギー", ROCKET);
    let opponent = Side::new().active(PLAIN).hand([SECOND]).deck([FIRE; 3]);
    let mut game = leaping(
        vec![CardData::Pokemon(cursed), rocket],
        Some(FIRST),
        opponent,
    );
    pick(&mut game, SECOND);
    pick(&mut game, PLAIN);
    main_phase(&mut game);
    assert_eq!(attached(&game, OPPONENT), [0]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [SECOND]);
    assert_eq!(counters(&game, OPPONENT), 2);
}

/// 特性の効果を受けないポケモンにつけようとすると、つけずにトラッシュする。「むしばむのろい」は働かない（公式 Q&A の
/// シンボラーとテラキオンEX「パンプスマッシュ」からの類推）。
#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを1枚選び、相手のポケモンにつける。"
)]
fn energy_for_a_pokemon_without_ability_effects_is_discarded() {
    let mut cursed = named(FIRST, "のろうポケモン", 300);
    cursed.abilities.push(ability(CURSE));
    let mut guarded = named(SECOND, "まもるポケモン", 300);
    guarded.abilities.push(ability(
        "このポケモンは、相手のポケモンから特性の効果を受けない。",
    ));
    let opponent = Side::new().active(SECOND).hand([FIRE]).deck([FIRE; 3]);
    let cards = vec![CardData::Pokemon(cursed), CardData::Pokemon(guarded)];
    let mut game = leaping(cards, Some(FIRST), opponent);
    pick(&mut game, FIRE);
    pick(&mut game, SECOND);
    main_phase(&mut game);
    assert_eq!(attached(&game, OPPONENT), [0]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIRE]);
    assert_eq!(counters(&game, OPPONENT), 0);
}

/// 山札が無ければ使えない（公式 Q&A）。
#[effect_test(
    "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをトラッシュする。自分の山札を上から1枚見て、もとにもどす。"
)]
fn this_card_is_discarded_from_the_hand_to_look_at_the_top_card() {
    let game = |deck: Vec<CardId>| {
        let you = plain().hand([HOLDER]).deck(deck);
        let mut holder = with_ability(WING);
        holder.stage = Stage::Stage1;
        holder.evolves_from = Some("ふつうのポケモン".to_owned());
        scenario(holder, no_card(), you, plain()).turn(2).build()
    };
    let mut used = game(vec![WATER, FIRE]);
    let card = used.in_hand(YOU, HOLDER);
    let ability = AbilityIndex(0);
    let expected = Choice::UseAbility {
        pokemon: card,
        ability,
    };
    assert_eq!(ability_offered(&mut used), Some(expected));
    use_ability(&mut used);
    assert_eq!(used.ids(YOU, Zone::Discard), [HOLDER]);
    assert_eq!(known_in_deck(&used, YOU, YOU), [WATER]);
    assert_eq!(known_in_deck(&used, OPPONENT, YOU), []);
    assert_eq!(ability_offered(&mut game(Vec::new())), None);
}

/// 自分の山札か相手の手札が 0 枚でも使える（公式 Q&A）。
#[effect_test("自分の山札を2枚引く。相手の手札を見る。相手の山札を上から1枚見て、もとにもどす。")]
fn the_opponents_hand_and_top_card_are_seen_after_drawing() {
    for (deck, hand) in [
        (vec![FIRE, FIRE, GRASS], vec![LEAF, WATER]),
        (vec![FIRE, FIRE, GRASS], vec![]),
        (vec![], vec![LEAF, WATER]),
    ] {
        let you = Side::new().active(PLAIN).hand([CARD]).deck(deck.clone());
        let opponent = Side::new().active(PLAIN).hand(hand.clone());
        let card = trainer(CARD.0, TrainerKind::Supporter, REPORTER);
        let mut game = scenario(holder(), card, you, opponent).build();
        play(&mut game);
        main_phase(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), deck.len().min(2));
        let seen = game.state().observe(YOU);
        assert_eq!(seen.player(OPPONENT).hand().known().len(), hand.len());
        assert_eq!(known_in_deck(&game, YOU, OPPONENT), [FIRE]);
        assert_eq!(known_in_deck(&game, OPPONENT, OPPONENT), []);
    }
}

/// 出した人でなくても使える。回復するポケモンがいなければ使えない（上級ガイド p.27）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモン（「ルールを持つポケモン」をのぞく）全員のHPを、それぞれ「20」回復してよい。"
)]
fn the_arena_heals_pokemon_without_a_rule_box() {
    let game = |counters: u16| {
        let you = Side::new()
            .active(pokemon(EX).counters(5))
            .bench(pokemon(PLAIN).counters(counters))
            .bench(pokemon(LEAF).counters(counters.min(1)))
            .deck([FIRE; 3]);
        let theirs = pokemon(PLAIN).counters(5);
        let opponent = Side::new().active(theirs).stadium(CARD);
        let card = trainer(CARD.0, TrainerKind::Stadium, ARENA);
        scenario(holder(), card, you, opponent).build()
    };
    let mut healed = game(5);
    healed.apply(Choice::UseStadium);
    main_phase(&mut healed);
    assert_eq!(counters(&healed, YOU), 5);
    assert_eq!(on_bench(&healed, YOU), [3, 0]);
    assert_eq!(counters(&healed, OPPONENT), 5);
    assert!(!healed.offers(Choice::UseStadium));
    healed.end_turn();
    healed.apply(Choice::UseStadium);
    healed.decision();
    assert_eq!(counters(&healed, OPPONENT), 3);
    assert!(!game(0).offers(Choice::UseStadium));
}

/// 相手の山札が 0 枚なら使えない（公式 Q&A）。
#[effect_test(
    "自分の番に1回使える。相手の山札を上から1枚見て、もとにもどす。その後、自分の山札を上から1枚見て、もとにもどす。"
)]
fn both_top_cards_are_seen_by_the_user() {
    let you = || Side::new().active(HOLDER).deck([WATER, FIRE]);
    let mut game = scenario(with_ability(VISION), no_card(), you(), plain()).build();
    use_ability(&mut game);
    assert_eq!(known_in_deck(&game, YOU, OPPONENT), [FIRE]);
    assert_eq!(known_in_deck(&game, YOU, YOU), [WATER]);
    assert_eq!(known_in_deck(&game, OPPONENT, OPPONENT), []);
    assert_eq!(known_in_deck(&game, OPPONENT, YOU), []);

    let place = scenario(with_ability(VISION), no_card(), you(), plain());
    let mut empty = place
        .opponent(Side::new().active(PLAIN).prizes([FIRE; 6]))
        .build();
    assert_eq!(ability_offered(&mut empty), None);
}
