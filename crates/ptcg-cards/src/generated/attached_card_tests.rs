//! ポケモンのカードを「ポケモンのどうぐ」か特殊エネルギーとしてつける特性と、対戦準備で使う効果文が、対戦で
//! 働くことのテスト（#364）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace, DecisionKind, EnergyType, GameState, PlayerId,
    PrizeCount, RetreatCost, Stage, StepResult, TrainerKind, Zone,
};

use super::more_tests::{
    CARD, DARK, FIGHTER, FIRE, ITEM, LIGHTNING, LIGHTNING_POKEMON, PLAIN, PSYCHIC, TOOL, USER,
    ability_of, active, active_ability, assert_main, card_of, choose, count, offered,
    scenario_with,
};
use super::xy_mechanism_tests::{counters, evolves, gifted, mine, named, seen, theirs, with_extra};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, basic, db, trainer};

const EXTRA: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const GHOST: CardId = CardId(42);

const LOCK: &str = "この特性は、このポケモンがベンチにいるなら、自分の番に1回使える。このポケモンについているすべてのカードをトラッシュし、このポケモンを「ポケモンのどうぐ」として自分のポケモンにつける。このカードをつけているポケモンは、相手のM進化ポケモンからワザのダメージを受けない。ポケモンについているこのカードは、相手の番の終わりにトラッシュする。";
const THUNDER: &str = "この特性は、自分の番に1回使える。このポケモンをきぜつさせ、このカードを特殊エネルギーとして自分の雷ポケモンにつける（このカード以外のカードはすべてトラッシュする）。このカードは、ポケモンについているかぎり雷エネルギー2個ぶんとしてはたらく。";
const VESSEL: &str = "自分の番に1回使える。このポケモンについているカードをすべてトラッシュし、このポケモンを「ポケモンのどうぐ」として、自分のポケモンにつける。このカードをつけているポケモンがきぜつしたとき、相手がとるサイドは1枚少なくなる。";
const BATTERY: &str = "このカードが手札にあるなら、自分の番に1回使える。このカードを特殊エネルギーとして自分の「クワガノン（GXをふくむ）」につける。このカードは、ポケモンについているかぎり雷エネルギー2個ぶんとしてはたらく。";
const BOLT_START: &str = "自分が後攻プレイヤーなら、対戦準備でポケモンを場に出すとき、このカードを手札からウラにして出してよい。";
const TICKET: &str = "このカードは、対戦準備のジャンケンで先攻と後攻の順番を決めるとき、1枚だけ使える。\nあなたの先攻で対戦をスタートする。\n相手も「ファーストチケット」を使った場合、ジャンケンで先攻と後攻の順番を決める。";

fn typed(mut pokemon: Pokemon, pokemon_type: EnergyType) -> Pokemon {
    pokemon.pokemon_type = pokemon_type;
    pokemon
}

/// M進化ポケモン。
fn mega(mut pokemon: Pokemon) -> Pokemon {
    let tags = [CardTag::MegaEvolution, CardTag::OldEx, CardTag::RuleBox];
    pokemon.tags = CardTags::new(tags).unwrap();
    pokemon
}

/// `player` のバトルポケモンについている `energy_type` のエネルギーの、働く個数。
fn units(game: &Game, player: PlayerId, energy_type: EnergyType) -> u32 {
    seen(game, player, |pokemon| {
        let provided = pokemon.provided().iter();
        let typed = provided.filter(|energy| energy.provides().includes(energy_type));
        typed.map(|energy| u32::from(energy.units())).sum()
    })
}

/// `player` のバトルポケモンについているどうぐ。
fn tools(game: &Game, player: PlayerId) -> Vec<CardId> {
    let tools = game.active(player).tools();
    tools.iter().map(|&tool| game.id_of(tool)).collect()
}

fn bench_ability(game: &Game, index: usize) -> Choice {
    ability_of(game.bench(YOU, index).card())
}

// --- 「ポケモンのどうぐ」として ---

/// ついているカードはトラッシュし、どうぐをつけられるほかのポケモンにつく。ベンチにいる間だけ使える。
#[effect_test(
    "この特性は、このポケモンがベンチにいるなら、自分の番に1回使える。このポケモンについているすべてのカードをトラッシュし、このポケモンを「ポケモンのどうぐ」として自分のポケモンにつける。このカードをつけているポケモンは、相手のM進化ポケモンからワザのダメージを受けない。ポケモンについているこのカードは、相手の番の終わりにトラッシュする。"
)]
fn a_key_locks_out_mega_evolutions_for_a_turn() {
    for (is_mega, dealt) in [(true, 0), (false, 5)] {
        let foe = named(EXTRA, "あいて");
        let foe = if is_mega { mega(foe) } else { foe };
        let you = mine()
            .active(PLAIN)
            .bench(pokemon(USER).energies([FIRE]).tools([TOOL]))
            .bench(pokemon(DARK).tools([TOOL]))
            .bench(PSYCHIC);
        let mut game = with_extra(gifted(LOCK), [foe], you, theirs().active(EXTRA));
        let ability = bench_ability(&game, 0);
        game.apply(ability);
        assert_eq!(offered(&mut game), [PLAIN, PSYCHIC]);
        choose(&mut game, PLAIN);
        assert_main(&mut game, YOU);
        assert_eq!(tools(&game, YOU), [USER]);
        assert_eq!(game.state().zones(YOU).bench().len(), 2);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), 2);
        game.end_turn();
        game.use_attack(0);
        assert_eq!(counters(&mut game, YOU), dealt);
        assert_main(&mut game, YOU);
        assert!(tools(&game, YOU).is_empty());
        assert!(game.ids(YOU, Zone::Discard).contains(&USER));
    }
    let you = mine().active(USER).bench(PLAIN);
    let mut game = with_extra(gifted(LOCK), [], you, theirs().active(FIGHTER));
    let ability = active_ability(&game);
    assert!(!game.offers(ability), "バトル場では使えない");
}

/// どうぐの効果がなくなっていれば、ダメージを受け、相手の番の終わりにもトラッシュしない（公式 Q&A のクレッフィと
/// ツールジャマー）。
#[test]
fn a_key_without_its_effect_stays_attached() {
    const JAM: &str = "このカードをつけているポケモンがバトル場にいるかぎり、相手のバトルポケモンについている「ポケモンのどうぐ」（「ツールジャマー」をのぞく）の効果は、すべてなくなる。";
    let jammer = CardData::Trainer(named_tool(OTHER, "ツールジャマー", JAM));
    let foe = CardData::Pokemon(mega(named(EXTRA, "あいて")));
    let you = mine().active(PLAIN).bench(USER);
    let foes = theirs().active(pokemon(EXTRA).tools([OTHER]));
    let item = super::more_tests::plain_card();
    let mut game = scenario_with(gifted(LOCK), item, vec![jammer, foe], you, foes).build();
    let ability = bench_ability(&game, 0);
    game.apply(ability);
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    game.end_turn();
    game.use_attack(0);
    assert_eq!(counters(&mut game, YOU), 5);
    assert_main(&mut game, YOU);
    assert_eq!(tools(&game, YOU), [USER]);
}

fn named_tool(id: CardId, name: &str, text: &str) -> crate::data::Trainer {
    let CardData::Trainer(mut tool) = trainer(id.0, TrainerKind::Tool, text) else {
        panic!("トレーナーズではない");
    };
    name.clone_into(&mut tool.name);
    tool
}

/// 進化前のカードもトラッシュする。ついているあいだは、どうぐとして選ばれる。
#[effect_test(
    "自分の番に1回使える。このポケモンについているカードをすべてトラッシュし、このポケモンを「ポケモンのどうぐ」として、自分のポケモンにつける。このカードをつけているポケモンがきぜつしたとき、相手がとるサイドは1枚少なくなる。"
)]
fn a_vessel_saves_a_prize() {
    for (holder, prizes) in [(OTHER, 1), (PLAIN, 0)] {
        let vessel = evolves(gifted(VESSEL), Stage::Stage1, "ふつう");
        let strong = Pokemon {
            attacks: vec![attack(Some((300, None)), "")],
            ..named(EXTRA, "つよい")
        };
        let two_prizes = Pokemon {
            prizes: PrizeCount(2),
            ..named(OTHER, "たねex")
        };
        let you = mine()
            .active(holder)
            .bench(pokemon(USER).evolved_from([DARK]).counters(3))
            .bench(PSYCHIC);
        let mut game = with_extra(vessel, [strong, two_prizes], you, theirs().active(EXTRA));
        let ability = bench_ability(&game, 0);
        game.apply(ability);
        choose(&mut game, holder);
        assert_main(&mut game, YOU);
        assert_eq!(tools(&game, YOU), [USER]);
        assert_eq!(game.ids(YOU, Zone::Discard), [DARK]);
        game.end_turn();
        game.use_attack(0);
        if prizes > 0 {
            let asked = DecisionKind::TakePrize { count: prizes };
            assert_eq!(game.waiting(), (OPPONENT, asked));
            game.take_prize(0);
        }
        assert_ne!(game.waiting().0, OPPONENT);
        assert_eq!(
            count(&game, OPPONENT, Zone::Prizes),
            6 - usize::from(prizes)
        );
        assert!(game.ids(YOU, Zone::Discard).contains(&USER));
    }
}

/// どうぐをトラッシュする効果でトラッシュされる（公式 Q&A のクレッフィとパンプキンボム）。
#[test]
fn an_attached_pokemon_is_a_tool() {
    let blow = "相手の場のポケモンについている「ポケモンのどうぐ」をすべてトラッシュする。";
    let you = mine().active(PLAIN).bench(USER);
    let card = trainer(CARD.0, TrainerKind::Item, blow);
    let foe = theirs().active(FIGHTER).hand([CARD]);
    let mut game = scenario_with(gifted(LOCK), card, Vec::new(), you, foe).build();
    let ability = bench_ability(&game, 0);
    game.apply(ability);
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    game.end_turn();
    game.play(CARD);
    assert_main(&mut game, OPPONENT);
    assert!(tools(&game, YOU).is_empty());
    assert_eq!(game.ids(YOU, Zone::Discard), [USER]);
}

// --- 特殊エネルギーとして ---

/// きぜつするので、相手はサイドを 1 枚とる。つけられるほかの雷ポケモンがいなければ使えない（公式 Q&A の
/// マルマイン）。
#[effect_test(
    "この特性は、自分の番に1回使える。このポケモンをきぜつさせ、このカードを特殊エネルギーとして自分の雷ポケモンにつける（このカード以外のカードはすべてトラッシュする）。このカードは、ポケモンについているかぎり雷エネルギー2個ぶんとしてはたらく。"
)]
fn a_ball_faints_into_two_lightning_energies() {
    let ball = || {
        let ball = typed(gifted(THUNDER), EnergyType::Lightning);
        evolves(ball, Stage::Stage1, "ふつう")
    };
    let you = mine()
        .active(LIGHTNING_POKEMON)
        .bench(pokemon(USER).evolved_from([PLAIN]).energies([FIRE]))
        .bench(DARK);
    let mut game = with_extra(ball(), [], you, theirs().active(FIGHTER));
    let ability = bench_ability(&game, 0);
    game.apply(ability);
    assert_eq!(offered(&mut game), [LIGHTNING_POKEMON]);
    choose(&mut game, LIGHTNING_POKEMON);
    let asked = DecisionKind::TakePrize { count: 1 };
    assert_eq!(game.waiting(), (OPPONENT, asked));
    let saved = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    game.take_prize(0);
    assert_main(&mut game, YOU);
    assert_eq!(game.state().zones(YOU).bench().len(), 1);
    assert_eq!(units(&game, YOU, EnergyType::Lightning), 2);
    let mut discard = game.ids(YOU, Zone::Discard);
    discard.sort();
    assert_eq!(discard, [PLAIN, FIRE]);

    let you = mine().active(DARK).bench(USER);
    let mut game = with_extra(ball(), [], you, theirs().active(FIGHTER));
    let ability = bench_ability(&game, 0);
    assert!(!game.offers(ability), "ほかに雷ポケモンがいない");
}

/// バトル場で使えば、新しいバトルポケモンを出す。つけたカードは特殊エネルギーとして選ばれる（公式 Q&A の
/// マルマインと改造ハンマー）。
#[test]
fn a_fainted_ball_is_a_special_energy() {
    let hammer = "相手のポケモンについている特殊エネルギーを1個選び、トラッシュする。";
    let card = trainer(CARD.0, TrainerKind::Item, hammer);
    let ball = typed(gifted(THUNDER), EnergyType::Lightning);
    let you = mine()
        .active(USER)
        .bench(pokemon(LIGHTNING_POKEMON).energies([LIGHTNING]))
        .bench(DARK);
    let foe = theirs().active(FIGHTER).hand([CARD]);
    let mut game = scenario_with(ball, card, Vec::new(), you, foe).build();
    let ability = active_ability(&game);
    game.apply(ability);
    choose(&mut game, LIGHTNING_POKEMON);
    game.take_prize(0);
    choose(&mut game, LIGHTNING_POKEMON);
    assert_main(&mut game, YOU);
    assert_eq!(active(&game, YOU), LIGHTNING_POKEMON);
    assert_eq!(units(&game, YOU, EnergyType::Lightning), 3);
    game.end_turn();
    game.play(CARD);
    if game.waiting().1 != DecisionKind::MainAction {
        assert_eq!(offered(&mut game), [USER]);
        choose(&mut game, USER);
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(units(&game, YOU, EnergyType::Lightning), 1);
    assert!(game.ids(YOU, Zone::Discard).contains(&USER));
}

/// 番に 1 回のエネルギーとは別につけられ、「クワガノンV」にはつけられない（公式 Q&A のデンヂムシ）。
#[effect_test(
    "このカードが手札にあるなら、自分の番に1回使える。このカードを特殊エネルギーとして自分の「クワガノン（GXをふくむ）」につける。このカードは、ポケモンについているかぎり雷エネルギー2個ぶんとしてはたらく。"
)]
fn a_battery_from_the_hand_powers_its_evolution() {
    let holders = [
        ("クワガノン", true),
        ("クワガノンGX", true),
        ("クワガノンV", false),
    ];
    for (name, takes) in holders {
        // 名前を引くカードは、いつも一覧にある。
        let extra = [named(EXTRA, name), named(OTHER, "クワガノン")];
        let you = mine().active(EXTRA).bench(DARK).hand([USER, USER, FIRE]);
        let mut game = with_extra(gifted(BATTERY), extra, you, theirs().active(FIGHTER));
        let energy = game.in_hand(YOU, FIRE);
        let to = game.active(YOU).card();
        game.apply(Choice::Attach { energy, to });
        for used in [1, 2] {
            let ability = ability_of(game.in_hand(YOU, USER));
            assert_eq!(game.offers(ability), takes, "{name}");
            if takes {
                game.apply(ability);
                assert_eq!(offered(&mut game), [EXTRA]);
                choose(&mut game, EXTRA);
                assert_main(&mut game, YOU);
                assert_eq!(units(&game, YOU, EnergyType::Lightning), 2 * used);
            }
        }
    }
}

/// 「ハーモニクス」で同時につけられるのは、手札のエネルギーだけ。特性でつけるのは、それとは別で、1 枚だけ。
#[test]
fn a_battery_is_not_one_of_two_energies() {
    let harmony = "このポケモンがいるかぎり、手札から自分のポケモンにエネルギーをつけるとき、同時に2枚までつけられる。（ワザ・「ハーモニクス」以外の特性・トレーナーズでつける場合はのぞく。）";
    let mut singer = named(OTHER, "うたう");
    singer.abilities.push(ability(harmony));
    let extra = [named(EXTRA, "クワガノン"), singer];
    let you = mine().active(EXTRA).bench(OTHER);
    let you = you.hand([USER, USER, FIRE, LIGHTNING]);
    let mut game = with_extra(gifted(BATTERY), extra, you, theirs().active(FIGHTER));
    let ability = ability_of(game.in_hand(YOU, USER));
    game.apply(ability);
    choose(&mut game, EXTRA);
    assert_main(&mut game, YOU);
    assert_eq!(units(&game, YOU, EnergyType::Lightning), 2);
    let [energy, to] = [game.in_hand(YOU, FIRE), game.active(YOU).card()];
    game.apply(Choice::Attach { energy, to });
    assert_eq!(offered(&mut game), [LIGHTNING]);
    choose(&mut game, LIGHTNING);
    assert_main(&mut game, YOU);
    assert_eq!(units(&game, YOU, EnergyType::Lightning), 3);
    let ability = ability_of(game.in_hand(YOU, USER));
    assert!(game.offers(ability));
}

/// エネルギーとしてついたポケモンのカードも、にげるためにトラッシュできる。
#[test]
fn an_attached_battery_pays_for_a_retreat() {
    let mut holder = named(EXTRA, "クワガノン");
    holder.retreat = RetreatCost(2);
    let you = mine().active(EXTRA).bench(DARK).hand([USER]);
    let mut game = with_extra(gifted(BATTERY), [holder], you, theirs().active(FIGHTER));
    assert!(!game.offers(Choice::Retreat));
    let ability = ability_of(game.in_hand(YOU, USER));
    game.apply(ability);
    choose(&mut game, EXTRA);
    game.apply(Choice::Retreat);
    assert_eq!(offered(&mut game), [USER]);
    choose(&mut game, USER);
    choose(&mut game, DARK);
    assert_main(&mut game, YOU);
    assert_eq!(active(&game, YOU), DARK);
    assert_eq!(game.ids(YOU, Zone::Discard), [USER]);
}

/// 特殊エネルギーをつけられない番には使えない（公式 Q&A のデンヂムシとドンカラスGX）。
#[test]
fn a_battery_cannot_be_attached_while_special_energy_is_locked() {
    let lock = "このポケモンがバトル場にいるかぎり、相手は手札から特殊エネルギーをポケモンにつけられない。";
    let mut locker = basic(OTHER.0, "とめる", 100);
    locker.abilities.push(ability(lock));
    let extra = [named(EXTRA, "クワガノン"), locker];
    let you = mine().active(EXTRA).hand([USER]);
    let mut game = with_extra(gifted(BATTERY), extra, you, theirs().active(OTHER));
    let ability = ability_of(game.in_hand(YOU, USER));
    assert!(!game.offers(ability));
}

/// 相手のヌメルゴンがいれば、つける前にコインを投げ、ウラならトラッシュする（「アカシックセンス」などの公式 Q&A からの
/// 類推）。手札からつけたときのダメカンは、つけたときだけのる。
#[test]
fn a_battery_from_the_hand_needs_heads_in_a_slippery_room() {
    let room = "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、つける前にコインを1回投げる。ウラなら、そのエネルギーはつけたことにならず、トラッシュする。";
    let curse = "このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。";
    for (coin, provided) in [(CoinFace::Heads, 2), (CoinFace::Tails, 0)] {
        let mut slippery = basic(OTHER.0, "すべる", 100);
        slippery.abilities.push(ability(room));
        let mut ghost = basic(GHOST.0, "のろう", 100);
        ghost.abilities.push(ability(curse));
        let extra = [named(EXTRA, "クワガノン"), slippery, ghost];
        let you = mine().active(EXTRA).hand([USER]);
        let foe = theirs().active(OTHER).bench(GHOST);
        let extra = extra.map(CardData::Pokemon).to_vec();
        let item = trainer(CARD.0, TrainerKind::Item, "自分の山札を2枚引く。");
        let mut game = scenario_with(gifted(BATTERY), item, extra, you, foe)
            .coins([coin])
            .build();
        game.apply(ability_of(game.in_hand(YOU, USER)));
        choose(&mut game, EXTRA);
        assert_main(&mut game, YOU);
        assert_eq!(game.coins_left(), 0);
        assert_eq!(units(&game, YOU, EnergyType::Lightning), provided);
        let discarded = game.ids(YOU, Zone::Discard).contains(&USER);
        assert_eq!(discarded, coin == CoinFace::Tails);
        assert_eq!(u32::from(counters(&mut game, YOU)), provided);
    }
}

/// 場からつけるときは、コインを投げない。
#[test]
fn a_ball_needs_no_coin_in_a_slippery_room() {
    let room = "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、つける前にコインを1回投げる。ウラなら、そのエネルギーはつけたことにならず、トラッシュする。";
    let mut slippery = basic(OTHER.0, "すべる", 100);
    slippery.abilities.push(ability(room));
    let you = mine().active(LIGHTNING_POKEMON).bench(USER);
    let foe = theirs().active(OTHER);
    let item = trainer(CARD.0, TrainerKind::Item, "自分の山札を2枚引く。");
    let extra = vec![CardData::Pokemon(slippery)];
    let mut game = scenario_with(gifted(THUNDER), item, extra, you, foe)
        .coins([CoinFace::Tails])
        .build();
    game.apply(bench_ability(&game, 0));
    choose(&mut game, LIGHTNING_POKEMON);
    while game.decision().kind() != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(game.coins_left(), 1);
    assert_eq!(units(&game, YOU, EnergyType::Lightning), 2);
}

// --- 対戦準備 ---

/// 準備の間に聞かれたことと、出せるカード。
fn setup_choices(state: &mut GameState) -> Vec<(PlayerId, DecisionKind, Vec<CardId>)> {
    let mut asked = Vec::new();
    loop {
        let StepResult::Decision(decision) = state.step() else {
            panic!("準備の途中で止まった");
        };
        if decision.kind() == DecisionKind::MainAction {
            return asked;
        }
        let cards = decision.choices().iter().copied().filter_map(card_of);
        let cards = cards.map(|card| state.card(card).unwrap().id());
        asked.push((decision.player(), decision.kind(), cards.collect()));
        state.apply(decision.choices()[0]).unwrap();
    }
}

/// 後攻なら、バトル場にもベンチにも出せる。出せるカードだけの手札なら、引き直すかを選べる（公式 Q&A の
/// ライボルト）。
#[effect_test(
    "自分が後攻プレイヤーなら、対戦準備でポケモンを場に出すとき、このカードを手札からウラにして出してよい。"
)]
fn a_bolt_starts_only_for_the_second_player() {
    let mut starter = evolves(basic(EXTRA.0, "はやい", 100), Stage::Stage1, "ふつう");
    starter.abilities.push(ability(BOLT_START));
    let cards = db(vec![
        CardData::Pokemon(starter),
        CardData::Pokemon(basic(PLAIN.0, "ふつう", 100)),
    ]);
    let deck = || {
        let starters = std::iter::repeat_n(EXTRA, 50);
        starters.chain([PLAIN; 10]).collect::<Vec<_>>()
    };
    let (mut active, mut bench, mut mulligans) = (0, 0, 0);
    for seed in 0..20 {
        let mut state = GameState::new(cards.clone(), [deck(), deck()], [seed; 32]).unwrap();
        // 最初の選択肢は、いつも先攻を選ぶ。
        let asked = setup_choices(&mut state);
        let first = state.turn().unwrap().player();
        for (player, kind, cards) in asked {
            let starters = usize::from(cards.contains(&EXTRA));
            if player == first {
                assert_eq!(starters, 0, "先攻は出せない");
                assert_ne!(kind, DecisionKind::Mulligan);
                continue;
            }
            active += starters * usize::from(kind == DecisionKind::SetupActive);
            bench += starters * usize::from(kind == DecisionKind::SetupBench);
            mulligans += usize::from(kind == DecisionKind::Mulligan);
        }
    }
    assert!(
        active > 0 && bench > 0 && mulligans > 0,
        "{active} {bench} {mulligans}"
    );
}

/// 最初の手札を指定して始めるとき、後攻なら、このカードだけでもたねポケモンを足さない。先攻なら足す。
#[test]
fn a_named_bolt_is_enough_only_for_the_second_player() {
    let mut starter = evolves(basic(EXTRA.0, "はやい", 100), Stage::Stage1, "ふつう");
    starter.abilities.push(ability(BOLT_START));
    let cards = db(vec![
        CardData::Pokemon(starter),
        CardData::Pokemon(basic(PLAIN.0, "ふつう", 100)),
    ]);
    let mut deck = vec![EXTRA; 59];
    deck.push(PLAIN);
    let mut without_basic = [0, 0];
    for seed in 0..20 {
        let decks = [deck.clone(), deck.clone()];
        let hands = [vec![EXTRA], vec![EXTRA]];
        let mut state =
            GameState::with_opening_hands(cards.clone(), decks, [seed; 32], hands).unwrap();
        let StepResult::Decision(decision) = state.step() else {
            panic!("準備の途中で止まった");
        };
        assert_eq!(decision.kind(), DecisionKind::ChooseTurnOrder);
        let first = decision.player();
        state.apply(Choice::GoFirst).unwrap();
        state.step();
        for (count, player) in without_basic.iter_mut().zip([first, first.opponent()]) {
            let mut hand = state.zones(player).hand().iter();
            let has_basic = hand.any(|&card| state.card(card).unwrap().id() == PLAIN);
            *count += usize::from(!has_basic);
        }
    }
    assert_eq!(without_basic[0], 0);
    assert!(without_basic[1] > 0);
}

/// 1 人だけが使えば、その人が先攻。2 人とも使えば、コインで決める。使ったカードはトラッシュする。
#[effect_test(
    "このカードは、対戦準備のジャンケンで先攻と後攻の順番を決めるとき、1枚だけ使える。\nあなたの先攻で対戦をスタートする。\n相手も「ファーストチケット」を使った場合、ジャンケンで先攻と後攻の順番を決める。"
)]
fn a_ticket_takes_the_first_turn() {
    let CardData::Trainer(mut ticket) = trainer(ITEM.0, TrainerKind::Item, TICKET) else {
        panic!("トレーナーズではない");
    };
    "ファーストチケット".clone_into(&mut ticket.name);
    let cards = db(vec![
        CardData::Trainer(ticket),
        CardData::Pokemon(basic(PLAIN.0, "ふつう", 100)),
    ]);
    let deck = |tickets| {
        let tickets = std::iter::repeat_n(ITEM, tickets);
        tickets.chain([PLAIN; 56]).collect::<Vec<_>>()
    };
    for (answers, first) in [
        ([Choice::Yes, Choice::No], Some(PlayerId::P0)),
        ([Choice::No, Choice::Yes], Some(PlayerId::P1)),
        ([Choice::Yes, Choice::Yes], None),
        ([Choice::No, Choice::No], None),
    ] {
        let mut state = GameState::new(cards.clone(), [deck(4), deck(4)], [3; 32]).unwrap();
        for (player, answer) in PlayerId::ALL.into_iter().zip(answers) {
            let StepResult::Decision(decision) = state.step() else {
                panic!("使うかを聞かれない");
            };
            assert_eq!(
                (decision.player(), decision.kind()),
                (player, DecisionKind::FirstTurnCard)
            );
            // 相手のデッキにあることは、使うまで分からない。
            assert!(state.information_set(player.opponent()).is_err());
            assert!(state.information_set(player).is_ok());
            state.apply(answer).unwrap();
            let used = usize::from(answer == Choice::Yes);
            assert_eq!(state.zones(player).discard().len(), used);
        }
        let asked = setup_choices(&mut state);
        let chosen = asked
            .iter()
            .any(|asked| asked.1 == DecisionKind::ChooseTurnOrder);
        assert_eq!(chosen, first.is_none());
        if let Some(first) = first {
            assert_eq!(state.turn().unwrap().player(), first);
        }
    }
    // 持っていないプレイヤーには聞かない。
    let mut state = GameState::new(cards, [deck(0), deck(1)], [3; 32]).unwrap();
    let asked = setup_choices(&mut state);
    let asked: Vec<PlayerId> = asked
        .iter()
        .filter(|asked| asked.1 == DecisionKind::FirstTurnCard)
        .map(|asked| asked.0)
        .collect();
    assert_eq!(asked, [PlayerId::P1]);
    assert_eq!(state.turn().unwrap().player(), PlayerId::P1);
}
