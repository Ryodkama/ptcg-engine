//! サン＆ムーン期のカードのうち、1 枚のカードのために部品を足した効果文（#344）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, Choice, CoinFace::Heads, CoinFace::Tails, DecisionKind, EnergyType, Hp, PlayerId,
    SpecialCondition, Stage, TrainerKind, Zone,
};

use super::more_tests::{
    CARD, FIGHTER, FIRE, GRASS, PLAIN, STADIUM, TOOL, USER, ability_of, active, assert_main,
    choose, count, energies, offered, scenario_with,
};
use super::sun_moon_mechanism_tests::settle;
use super::xy_mechanism_tests::{attacker, gifted, mine, named, theirs, with_extra};
use crate::data::{CardData, Fossil};
use crate::testing::{attack, trainer};

/// 場面ごとに足すカード。
const EXTRA: CardId = CardId(40);
const LUNATONE: CardId = CardId(41);
const SOLROCK: CardId = CardId(42);
const SWITCH: &str = "自分のバトルポケモンをベンチポケモンと入れ替える。";
const SWELL: &str = "おたがいのプレイヤーが、手札から別の名前のスタジアムを場に出したとき、このスタジアムをトラッシュしたあと、そのスタジアムもトラッシュする。（新しく出たスタジアムの効果ははたらかない。）";
const ISLAND: &str = "おたがいのプレイヤーが、自分のどくのバトルポケモンをトレーナーズの効果でベンチポケモンと入れ替えたとき、新しく出てきたポケモンが、そのどくを引きつぐ。（どくでのせるダメカンの数が増えているなら、その数も引きつぐ。）";
const WICKED: &str = "次の相手の番の終わりまで、おたがいの場の「ポケモンのどうぐ」「スタジアム」の効果は、すべてなくなる。（新しく場に出したカードもふくむ。）";

/// 「リーリエのピッピ人形」。
pub(super) fn doll(id: CardId) -> CardData {
    let mut card = trainer(
        id.0,
        TrainerKind::Item,
        "このカードは、HP30の無色タイプのたねポケモンとして、場に出すことができる。 自分の番の中でなら、バトル場に出ているこのカードを山札の下にもどしてよい。（ついているカードは、すべてトラッシュする。） このカードは、にげられない。このカードがきぜつしても、相手はサイドをとれない。",
    );
    if let CardData::Trainer(card) = &mut card {
        card.name = "リーリエのピッピ人形".to_owned();
        card.fossil = Some(Fossil {
            hp: Hp(30),
            pokemon_type: EnergyType::Colorless,
            abilities: Vec::new(),
        });
    }
    card
}

fn poisoned(game: &Game, player: PlayerId) -> bool {
    let conditions = game.active(player).conditions();
    conditions.has(SpecialCondition::Poisoned)
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

/// 手札にもどったあと、人形を 1 枚だけバトル場に出せる。出さなければ、ベンチポケモンを選ぶ。
#[effect_test(
    "このポケモンと、ついているすべてのカードを、手札にもどす。その後、のぞむなら、自分の手札にある「リーリエのピッピ人形」を直接バトル場に出す。"
)]
fn a_doll_takes_the_place_of_the_pokemon() {
    let start = |foe: CardId| {
        let user = attacker(
            Some(60),
            "このポケモンと、ついているすべてのカードを、手札にもどす。その後、のぞむなら、自分の手札にある「リーリエのピッピ人形」を直接バトル場に出す。",
        );
        let user_energies = pokemon(USER).energies([FIRE]);
        let you = mine().active(user_energies).bench(PLAIN).hand([CARD, CARD]);
        let mut locker = named(EXTRA, "とめる");
        locker.abilities.push(crate::testing::ability(
            "このポケモンがバトル場にいるかぎり、相手は手札からグッズを出して使えない。",
        ));
        let extra = vec![CardData::Pokemon(locker)];
        let foe = theirs().active(foe);
        let mut game = scenario_with(user, doll(CARD), extra, you, foe).build();
        game.use_attack(0);
        game
    };
    let mut game = start(FIGHTER);
    assert_eq!(offered(&mut game), [CARD]);
    let card = game.in_hand(YOU, CARD);
    game.apply(Choice::Card(card));
    game.decision();
    assert_eq!(active(&game, YOU), CARD);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 3);

    let mut declined = start(FIGHTER);
    declined.done();
    settle(&mut declined);
    assert_eq!(active(&declined, YOU), PLAIN);

    // グッズを出せないので、人形は出せない。
    let mut locked = start(EXTRA);
    settle(&mut locked);
    assert_eq!(active(&locked, YOU), PLAIN);
    assert_eq!(count(&locked, YOU, Zone::Hand), 4);
}

/// もどせるのは、バトル場にいるときだけ。ついているカードはトラッシュし、サイドはとられない。
#[effect_test(
    "このカードは、HP30の無色タイプのたねポケモンとして、場に出すことができる。 自分の番の中でなら、バトル場に出ているこのカードを山札の下にもどしてよい。（ついているカードは、すべてトラッシュする。） このカードは、にげられない。このカードがきぜつしても、相手はサイドをとれない。"
)]
fn a_doll_returns_from_the_active_spot() {
    let start = |you: Side| {
        let foe = theirs().active(FIGHTER);
        scenario_with(named(USER, "ためす"), doll(CARD), Vec::new(), you, foe).build()
    };
    let doll = pokemon(CARD).energies([FIRE]).tools([TOOL]);
    let mut game = start(mine().active(doll).bench(PLAIN));
    assert!(!game.offers(Choice::Retreat));
    let pokemon_card = game.active(YOU).card();
    game.apply(Choice::DiscardFossil {
        pokemon: pokemon_card,
    });
    settle(&mut game);
    assert_eq!(active(&game, YOU), PLAIN);
    assert_eq!(game.ids(YOU, Zone::Deck).last(), Some(&CARD));
    assert_eq!(count(&game, YOU, Zone::Discard), 2);
    assert_eq!(count(&game, OPPONENT, Zone::Prizes), 6);

    let mut benched = start(mine().active(FIGHTER).bench(CARD));
    let pokemon_card = benched.bench(YOU, 0).card();
    assert!(!benched.offers(Choice::DiscardFossil {
        pokemon: pokemon_card
    }));

    let mut knocked_out = start(mine().active(CARD).bench(PLAIN));
    knocked_out.end_turn();
    knocked_out.use_attack(0);
    settle(&mut knocked_out);
    assert_eq!(count(&knocked_out, YOU, Zone::Discard), 1);
    assert_eq!(count(&knocked_out, OPPONENT, Zone::Prizes), 6);
}

/// 1 番に 2 枚まで。ほかのポケモンにもつけられ、特性がなくなれば 1 枚ずつ。
#[effect_test(
    "このポケモンがいるかぎり、手札から自分のポケモンにエネルギーをつけるとき、同時に2枚までつけられる。（ワザ・「ハーモニクス」以外の特性・トレーナーズでつける場合はのぞく。）"
)]
fn a_harmony_attaches_two_energies_to_any_pokemon() {
    let text = "このポケモンがいるかぎり、手札から自分のポケモンにエネルギーをつけるとき、同時に2枚までつけられる。（ワザ・「ハーモニクス」以外の特性・トレーナーズでつける場合はのぞく。）";
    for holders in [1, 2] {
        let mut you = mine().active(FIGHTER).hand([FIRE, GRASS, GRASS]);
        for _ in 0..holders {
            you = you.bench(USER);
        }
        let mut game = with_extra(gifted(text), [], you, theirs().active(FIGHTER));
        let [energy, to] = [game.in_hand(YOU, FIRE), game.active(YOU).card()];
        game.apply(Choice::Attach { energy, to });
        settle(&mut game);
        assert_eq!(energies(&game, YOU), 2);
        let energy = game.in_hand(YOU, GRASS);
        assert!(!game.offers(Choice::Attach { energy, to }));
    }
    let mut plain = with_extra(
        named(USER, "ためす"),
        [],
        mine().active(FIGHTER).hand([FIRE, GRASS]),
        theirs().active(FIGHTER),
    );
    let [energy, to] = [plain.in_hand(YOU, FIRE), plain.active(YOU).card()];
    plain.apply(Choice::Attach { energy, to });
    assert_main(&mut plain, YOU);
    assert_eq!(energies(&plain, YOU), 1);
}

/// オモテなら、特性を持つプレイヤーが選ぶ。
#[effect_test(
    "このポケモンがいるかぎり、相手のバトルポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、次にバトル場に出す相手のベンチポケモンは、このポケモンの持ち主が選ぶ。"
)]
fn a_pendulum_picks_the_next_active() {
    for (coin, chooser) in [(Heads, YOU), (Tails, OPPONENT)] {
        let you = mine().active(FIGHTER).bench(USER);
        let foe = theirs().active(pokemon(FIGHTER).counters(19));
        let foe = foe.bench(PLAIN).bench(EXTRA);
        let user = gifted(
            "このポケモンがいるかぎり、相手のバトルポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、次にバトル場に出す相手のベンチポケモンは、このポケモンの持ち主が選ぶ。",
        );
        let extra = vec![CardData::Pokemon(named(EXTRA, "あいて"))];
        let card = trainer(CARD.0, TrainerKind::Item, "");
        let scenario = scenario_with(user, card, extra, you, foe);
        let mut game = scenario.coins([coin]).build();
        game.use_attack(0);
        while !matches!(game.waiting().1, DecisionKind::NewActive { .. }) {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.waiting().0, chooser);
        assert_eq!(offered(&mut game), [PLAIN, EXTRA]);
        let chosen = game.bench(OPPONENT, 1).card();
        game.apply(Choice::Card(chosen));
        settle(&mut game);
        assert_eq!(active(&game, OPPONENT), EXTRA);
        // 次のきぜつには残らない。
        assert!(!has(&game, OPPONENT, SpecialCondition::Poisoned));
    }
}

/// にげたときだけ。自分の側と、入れ替えでは働かない。
#[effect_test(
    "このポケモンがいるかぎり、相手のバトルポケモンがにげるたび、新しく出てきたポケモンをどくにする。"
)]
fn spikes_poison_the_pokemon_that_replaces_a_retreating_one() {
    let start = |holder: PlayerId| {
        let (mut you, mut foe) = (mine().hand([CARD]), theirs());
        you = you
            .active(pokemon(PLAIN).energies([FIRE; 3]))
            .bench(FIGHTER);
        foe = foe.active(FIGHTER);
        if holder == YOU {
            you = you.bench(USER);
        } else {
            foe = foe.bench(USER);
        }
        let switch = trainer(CARD.0, TrainerKind::Item, SWITCH);
        scenario_with(gifted("このポケモンがいるかぎり、相手のバトルポケモンがにげるたび、新しく出てきたポケモンをどくにする。"), switch, Vec::new(), you, foe).build()
    };
    for (holder, hit) in [(OPPONENT, true), (YOU, false)] {
        let mut game = start(holder);
        game.apply(Choice::Retreat);
        settle(&mut game);
        assert_ne!(active(&game, YOU), PLAIN);
        assert_eq!(poisoned(&game, YOU), hit);
    }
    let mut switched = start(OPPONENT);
    switched.play(CARD);
    settle(&mut switched);
    assert_ne!(active(&switched, YOU), PLAIN);
    assert!(!poisoned(&switched, YOU));
}

/// 手札からベンチに出しても進化させても使え、出すたびに 1 回。
#[effect_test(
    "自分の番に、自分の手札からワザ「キノコのほうし」を持つポケモンを場に出すたび、1回使える。相手のバトルポケモンをどくとねむりにする。"
)]
fn spores_follow_a_pokemon_with_the_attack() {
    let start = |attack_name: &str, stage: Stage| {
        let mut played = named(EXTRA, "でてくる");
        let mut spore = attack(None, "相手のバトルポケモンをねむりにする。");
        spore.name = attack_name.to_owned();
        played.attacks.push(spore);
        if stage != Stage::Basic {
            played.stage = stage;
            played.evolves_from = Some("ふつう".to_owned());
        }
        let you = mine().active(USER).bench(PLAIN).hand([EXTRA]);
        with_extra(
            gifted(
                "自分の番に、自分の手札からワザ「キノコのほうし」を持つポケモンを場に出すたび、1回使える。相手のバトルポケモンをどくとねむりにする。",
            ),
            [played],
            you,
            theirs().active(FIGHTER),
        )
    };
    for stage in [Stage::Basic, Stage::Stage1] {
        for (name, works) in [("キノコのほうし", true), ("ほかのワザ", false)] {
            let mut game = start(name, stage);
            let ability = ability_of(game.active(YOU).card());
            assert!(!game.offers(ability));
            let card = game.in_hand(YOU, EXTRA);
            game.apply(if stage == Stage::Basic {
                Choice::PlayBasic { card }
            } else {
                let target = game.bench(YOU, 0).card();
                Choice::Evolve { card, target }
            });
            assert_eq!(game.offers(ability), works);
            if works {
                game.apply(ability);
                assert_main(&mut game, YOU);
                assert!(poisoned(&game, OPPONENT));
                assert!(has(&game, OPPONENT, SpecialCondition::Asleep));
                assert!(!game.offers(ability));
            }
        }
    }
}

/// 名前が合うどうぐを、このポケモンにつけたときだけ。
#[effect_test(
    "自分の番に、自分の手札から名前に「フェアリーチャーム」とつく「ポケモンのどうぐ」を、このポケモンにつけるたび、1回使える。相手のバトルポケモンをこんらんにする。"
)]
fn a_charm_confuses_the_active_pokemon() {
    for (name, to_holder, works) in [
        ("フェアリーチャーム草", true, true),
        ("フェアリーチャーム草", false, false),
        ("ほかのどうぐ", true, false),
    ] {
        let mut charm = trainer(CARD.0, TrainerKind::Tool, TOOL_TEXT);
        if let CardData::Trainer(card) = &mut charm {
            card.name = name.to_owned();
        }
        let you = mine().active(USER).bench(PLAIN).hand([CARD]);
        let user = gifted(
            "自分の番に、自分の手札から名前に「フェアリーチャーム」とつく「ポケモンのどうぐ」を、このポケモンにつけるたび、1回使える。相手のバトルポケモンをこんらんにする。",
        );
        let foe = theirs().active(FIGHTER);
        let mut game = scenario_with(user, charm, Vec::new(), you, foe).build();
        let holder = game.active(YOU).card();
        let to = if to_holder {
            holder
        } else {
            game.bench(YOU, 0).card()
        };
        let tool = game.in_hand(YOU, CARD);
        game.apply(Choice::AttachTool { tool, to });
        assert_eq!(game.offers(ability_of(holder)), works, "{name}");
        if works {
            game.apply(ability_of(holder));
            game.decision();
            assert!(has(&game, OPPONENT, SpecialCondition::Confused));
        }
    }
}

const TOOL_TEXT: &str = "このカードをつけているポケモンが、相手の特性を持つポケモンから受けるワザのダメージは「-30」される。";

/// 新しいスタジアムもトラッシュし、この番のスタジアムは使ったことになる。
#[effect_test(
    "おたがいのプレイヤーが、手札から別の名前のスタジアムを場に出したとき、このスタジアムをトラッシュしたあと、そのスタジアムもトラッシュする。（新しく出たスタジアムの効果ははたらかない。）"
)]
fn a_swell_takes_the_next_stadium_with_it() {
    let swell = trainer(CARD.0, TrainerKind::Stadium, SWELL);
    let you = mine()
        .active(FIGHTER)
        .hand([STADIUM, STADIUM])
        .stadium(CARD);
    let foe = theirs().active(FIGHTER);
    let mut game = scenario_with(named(USER, "ためす"), swell, Vec::new(), you, foe).build();
    game.play(STADIUM);
    assert_main(&mut game, YOU);
    assert!(game.ids(YOU, Zone::Stadium).is_empty());
    let mut discarded = game.ids(YOU, Zone::Discard);
    discarded.sort_unstable();
    assert_eq!(discarded, [CARD, STADIUM]);
    let card = game.in_hand(YOU, STADIUM);
    assert!(!game.offers(Choice::Play { card }));
}

/// 自分のトレーナーズの効果で入れ替えたときだけ、数ごと引きつぐ。
#[effect_test(
    "おたがいのプレイヤーが、自分のどくのバトルポケモンをトレーナーズの効果でベンチポケモンと入れ替えたとき、新しく出てきたポケモンが、そのどくを引きつぐ。（どくでのせるダメカンの数が増えているなら、その数も引きつぐ。）"
)]
fn poison_follows_a_switch_by_a_trainer() {
    let start = |text: &str| {
        let island = trainer(CARD.0, TrainerKind::Stadium, text);
        let switch = trainer(EXTRA.0, TrainerKind::Item, SWITCH);
        let sick = pokemon(PLAIN).energies([FIRE; 3]);
        let sick = sick.condition(SpecialCondition::Poisoned);
        let you = mine()
            .active(sick)
            .bench(FIGHTER)
            .hand([EXTRA])
            .stadium(CARD);
        let foe = theirs().active(FIGHTER);
        scenario_with(named(USER, "ためす"), island, vec![switch], you, foe).build()
    };
    let mut game = start(ISLAND);
    game.play(EXTRA);
    settle(&mut game);
    assert_eq!(active(&game, YOU), FIGHTER);
    assert!(poisoned(&game, YOU));
    assert!(game.bench(YOU, 0).conditions() == &Default::default());

    let mut retreated = start(ISLAND);
    retreated.apply(Choice::Retreat);
    settle(&mut retreated);
    assert_eq!(active(&retreated, YOU), FIGHTER);
    assert!(!poisoned(&retreated, YOU));
}

/// スタジアムの効果を受けないポケモンには、引きつがれない（公式 Q&A のダストアイランドとルナトーン）。
#[test]
fn poison_does_not_follow_to_a_pokemon_free_of_stadiums() {
    let new_moon = "自分の場に「ソルロック」がいるなら、はたらく。このポケモンがいるかぎり、自分のポケモン全員は、スタジアムの効果を受けない。";
    let follows = |partner: CardId| {
        let island = trainer(CARD.0, TrainerKind::Stadium, ISLAND);
        let switch = trainer(EXTRA.0, TrainerKind::Item, SWITCH);
        let mut lunatone = named(LUNATONE, "ルナトーン");
        lunatone.abilities.push(crate::testing::ability(new_moon));
        let extra = vec![
            switch,
            CardData::Pokemon(lunatone),
            CardData::Pokemon(named(SOLROCK, "ソルロック")),
        ];
        let sick = pokemon(PLAIN).condition(SpecialCondition::Poisoned);
        let you = mine().active(sick).bench(LUNATONE).bench(partner);
        let you = you.hand([EXTRA]).stadium(CARD);
        let user = named(USER, "ためす");
        let mut game = scenario_with(user, island, extra, you, theirs().active(FIGHTER)).build();
        game.play(EXTRA);
        choose(&mut game, LUNATONE);
        settle(&mut game);
        assert_eq!(active(&game, YOU), LUNATONE);
        poisoned(&game, YOU)
    };
    assert!(follows(FIGHTER));
    assert!(!follows(SOLROCK));
}

/// 「よこしまなかぜ」の間は、混沌のうねりの効果もなくなり、新しいスタジアムは場に残る。
#[test]
fn a_wicked_wind_stops_a_swell() {
    let stays = |text: &str| {
        let swell = trainer(CARD.0, TrainerKind::Stadium, SWELL);
        let you = mine().active(USER).stadium(CARD);
        let foe = theirs().active(FIGHTER).hand([STADIUM]);
        let user = attacker(Some(10), text);
        let mut game = scenario_with(user, swell, Vec::new(), you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        game.play(STADIUM);
        assert_main(&mut game, OPPONENT);
        assert!(game.ids(YOU, Zone::Stadium).is_empty());
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
        game.ids(OPPONENT, Zone::Stadium) == [STADIUM]
    };
    assert!(!stays(""));
    assert!(stays(WICKED));
}

/// 「よこしまなかぜ」の間は、ダストアイランドの効果もなくなり、どくを引きつがない。
#[test]
fn a_wicked_wind_stops_a_dust_island() {
    let follows = |text: &str| {
        let island = trainer(CARD.0, TrainerKind::Stadium, ISLAND);
        let switch = trainer(EXTRA.0, TrainerKind::Item, SWITCH);
        let sick = pokemon(PLAIN).condition(SpecialCondition::Poisoned);
        let you = mine().active(USER).stadium(CARD);
        let foe = theirs().active(sick).bench(FIGHTER).hand([EXTRA]);
        let user = attacker(Some(10), text);
        let mut game = scenario_with(user, island, vec![switch], you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        game.play(EXTRA);
        settle(&mut game);
        assert_eq!(active(&game, OPPONENT), FIGHTER);
        poisoned(&game, OPPONENT)
    };
    assert!(follows(""));
    assert!(!follows(WICKED));
}

/// 答えるまで置いたカードは手札にあり、正解なら相手が、不正解なら自分が引く。
#[effect_test(
    "自分の手札からポケモンを1枚、ウラにして置く。その後、相手はそのポケモンのタイプを答える。そのカードをオモテにして、正解なら、相手は山札を4枚引く。不正解なら、自分は山札を4枚引く。そして置いたカードを手札にもどす。"
)]
fn the_opponent_guesses_the_type_of_a_hidden_pokemon() {
    let fire = EnergyType::ALL
        .iter()
        .position(|&it| it == EnergyType::Fire);
    for (answer, drawn) in [(fire.unwrap(), [0, 4]), (0, [4, 0])] {
        let you = mine().active(USER).hand([PLAIN, FIRE, FIRE]);
        let foe = theirs().active(FIGHTER);
        let user = attacker(
            None,
            "自分の手札からポケモンを1枚、ウラにして置く。その後、相手はそのポケモンのタイプを答える。そのカードをオモテにして、正解なら、相手は山札を4枚引く。不正解なら、自分は山札を4枚引く。そして置いたカードを手札にもどす。",
        );
        let mut game = with_extra(user, [], you, foe);
        let before = count(&game, OPPONENT, Zone::Hand);
        game.use_attack(0);
        assert_eq!(offered(&mut game), [PLAIN]);
        let card = game.in_hand(YOU, PLAIN);
        game.apply(Choice::Card(card));
        assert_eq!(game.waiting().0, OPPONENT);
        assert_eq!(count(&game, YOU, Zone::Hand), 3);
        game.choose_option(u8::try_from(answer).unwrap());
        game.decision();
        assert_eq!(count(&game, YOU, Zone::Hand), 3 + drawn[0]);
        // 相手は番の始めにも 1 枚引く。
        assert_eq!(count(&game, OPPONENT, Zone::Hand), before + 1 + drawn[1]);
    }
}

/// 2 枚とも選んでから、1 枚ごとにコインを投げる。どちらもウラなら、もう一度つけられる（公式 Q&A のアシレーヌと
/// ヌメルゴン「ぬるぬるルーム」）。
#[test]
fn each_of_two_energies_flips_its_own_coin() {
    let slippery = "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、つける前にコインを1回投げる。ウラなら、そのエネルギーはつけたことにならず、トラッシュする。";
    for (coins, attached) in [
        ([Heads, Heads], 2),
        ([Heads, Tails], 1),
        ([Tails, Heads], 1),
        ([Tails, Tails], 0),
    ] {
        let mut goodra = gifted(slippery);
        goodra.id = EXTRA;
        goodra.name = "ぬめる".to_owned();
        let you = mine().active(FIGHTER).bench(USER);
        let you = you.hand([FIRE, GRASS, GRASS]);
        let user = gifted(
            "このポケモンがいるかぎり、手札から自分のポケモンにエネルギーをつけるとき、同時に2枚までつけられる。（ワザ・「ハーモニクス」以外の特性・トレーナーズでつける場合はのぞく。）",
        );
        let card = trainer(CARD.0, TrainerKind::Item, "");
        let extra = vec![CardData::Pokemon(goodra)];
        let foe = theirs().active(EXTRA);
        let scenario = scenario_with(user, card, extra, you, foe);
        let mut game = scenario.coins(coins).build();
        let [energy, to] = [game.in_hand(YOU, FIRE), game.active(YOU).card()];
        game.apply(Choice::Attach { energy, to });
        assert_eq!(offered(&mut game), [GRASS]);
        settle(&mut game);
        assert_eq!(energies(&game, YOU), attached);
        assert_eq!(count(&game, YOU, Zone::Discard), 2 - attached);
        let energy = game.in_hand(YOU, GRASS);
        assert_eq!(game.offers(Choice::Attach { energy, to }), attached == 0);
    }
}
