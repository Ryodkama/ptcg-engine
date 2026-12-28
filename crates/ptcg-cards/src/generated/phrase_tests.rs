//! #218 で足した句の型が、対戦で働くことのテスト。型ごとに、実際の効果文を 1 つ以上使う。登録の無い文は、
//! データベースを作るときに失敗する。

use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, Choice, CoinFace, CoinFace::Heads, CoinFace::Tails, DamageMark, DecisionKind,
    EnergyType, PlayerId, SpecialCondition, Stage, TrainerKind, Zone,
};

use super::more_tests::*;
use crate::data::{Pokemon, PokemonAttack};
use crate::testing::{NOT_TESTED, ability, attack, trainer};

/// 判断への答え。
#[derive(Debug, Clone, Copy)]
enum Pick {
    /// この ID の最初の 1 枚。
    Id(CardId),
    Done,
    Yes,
    No,
    Option(u8),
}
use Pick::{Done, Id, No, Yes};

fn answer(game: &mut Game, picks: &[Pick]) {
    for &pick in picks {
        match pick {
            Id(id) => choose(game, id),
            Done => game.done(),
            Yes => game.yes(),
            No => game.no(),
            Pick::Option(index) => game.choose_option(index),
        }
    }
    game.decision();
}

/// 最初のワザを使い、`picks` を答える。
fn after_attack(
    damage: Option<u16>,
    text: &str,
    [you, opponent]: [Side; 2],
    coins: &[CoinFace],
    picks: &[Pick],
) -> Game {
    let mark = PLUS.filter(|_| text.contains("ダメージ追加"));
    let damage = damage.map(|base| (base, mark));
    let scenario = with_attack(damage, text, you.deck([FIRE; 2]), opponent);
    let mut game = scenario.coins(coins.iter().copied()).build();
    game.use_attack(0);
    answer(&mut game, picks);
    assert_eq!(game.coins_left(), 0, "{text}");
    game
}

fn after_card(kind: TrainerKind, text: &str, sides: [Side; 2], picks: &[Pick]) -> Game {
    let [you, opponent] = sides;
    let mut game = with_card(kind, text, you.hand([CARD]), opponent).build();
    game.play(CARD);
    answer(&mut game, picks);
    game
}

/// バトル場の [`USER`] の特性を使う。
fn after_ability(text: &str, [you, opponent]: [Side; 2], picks: &[Pick]) -> Game {
    let mut game = with_ability(text, you, opponent).build();
    game.apply(active_ability(&game));
    answer(&mut game, picks);
    game
}

/// 手札から [`USER`] に進化させて、特性を使う。バトルポケモンは「ふつう」にする。
fn after_evolving(text: &str, [you, opponent]: [Side; 2], picks: &[Pick]) -> Game {
    let mut game = evolved_with(text, you, opponent, |_| {});
    game.apply(active_ability(&game));
    answer(&mut game, picks);
    game
}

fn evolved_with(text: &str, you: Side, opponent: Side, edit: impl Fn(&mut Pokemon)) -> Game {
    let mut evolution = user();
    evolution.stage = Stage::Stage1;
    evolution.evolves_from = Some("ふつう".to_owned());
    evolution.abilities.push(ability(text));
    edit(&mut evolution);
    let mut game = scenario(evolution, plain_card(), you.hand([USER]), opponent).build();
    let (card, target) = (game.in_hand(YOU, USER), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    game
}

fn counters(game: &Game, player: PlayerId) -> u16 {
    game.damage_counters(player).0
}

/// ベンチのポケモンの ID、ダメカン、エネルギーの数。
fn bench(game: &Game, player: PlayerId) -> Vec<(CardId, u16, usize)> {
    let zones = game.state().zones(player);
    let bench = zones.bench().iter();
    bench
        .map(|p| {
            (
                game.id_of(p.card()),
                p.damage_counters().0,
                p.energies().len(),
            )
        })
        .collect()
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

fn with(
    id: CardId,
    energies: impl IntoIterator<Item = CardId>,
) -> ptcg_engine::testing::PokemonSpec {
    pokemon(id).energies(energies)
}

fn hurt(id: CardId, count: u16) -> ptcg_engine::testing::PokemonSpec {
    pokemon(id).counters(count)
}

fn me() -> Side {
    side().active(USER)
}

/// 「〜×50ダメージ。」のワザ。表記の数は、文の数と同じ。
fn times_attack(text: &str) -> PokemonAttack {
    let unit = text.split('×').nth(1).unwrap();
    let digits: String = unit.chars().take_while(char::is_ascii_digit).collect();
    attack(
        Some((digits.parse().unwrap(), Some(DamageMark::Times))),
        text,
    )
}

/// 10 ダメージのワザが、条件を満たせば `[0]`、満たさなければ `[1]` のダメカンをのせる。
#[test]
fn conditions_on_the_board_add_damage() {
    let cases: [(&str, [Side; 2], [Side; 2], u16); 7] = [
        (
            "相手のベンチポケモンの数が3匹以上なら、80ダメージ追加。",
            [me(), foe().bench(PLAIN).bench(PLAIN).bench(PLAIN)],
            [me(), foe().bench(PLAIN).bench(PLAIN)],
            9,
        ),
        (
            "自分のトラッシュに「ふつう」があるなら、150ダメージ追加。",
            [me().discard([PLAIN]), foe()],
            [me().discard([DARK]), foe()],
            16,
        ),
        (
            "自分のベンチに「ふつう」がいるなら、20ダメージ追加。",
            [me().bench(PLAIN), foe()],
            [me().bench(DARK), foe().bench(PLAIN)],
            3,
        ),
        (
            "自分のベンチの「ふつう」にダメカンがのっているなら、120ダメージ追加。",
            [me().bench(hurt(PLAIN, 1)), foe()],
            [me().bench(PLAIN).bench(hurt(DARK, 1)), foe()],
            13,
        ),
        (
            "自分の場に悪エネルギーが3個以上あるなら、50ダメージ追加。",
            [
                side()
                    .active(with(USER, [DARKNESS]))
                    .bench(with(PLAIN, [DARKNESS; 2])),
                foe(),
            ],
            [
                side()
                    .active(with(USER, [DARKNESS; 2]))
                    .bench(with(PLAIN, [FIRE])),
                foe(),
            ],
            6,
        ),
        (
            "自分のベンチに「テラスタル」のポケモンがいるなら、100ダメージ追加。",
            [me().bench(TERA), foe()],
            [me().bench(EX), foe()],
            11,
        ),
        (
            "自分のベンチポケモン全員にダメカンがのっているなら、120ダメージ追加。",
            [me().bench(hurt(PLAIN, 1)).bench(hurt(DARK, 1)), foe()],
            [me().bench(hurt(PLAIN, 1)).bench(DARK), foe()],
            13,
        ),
    ];
    for (text, holds, fails, with_bonus) in cases {
        for (sides, expected) in [(holds, with_bonus), (fails, 1)] {
            let game = after_attack(Some(10), text, sides, &[], &[]);
            assert_eq!(counters(&game, OPPONENT), expected, "{text}");
        }
    }
}

/// 数に掛けるダメージ。
#[test]
fn counted_cards_multiply_damage() {
    for (text, you, opponent, expected) in [
        (
            "自分のトラッシュにある「ふつう」の枚数×50ダメージ。",
            me().discard([PLAIN, DARK, PLAIN]),
            foe(),
            10,
        ),
        (
            "自分の場の「ふつう」の数×70ダメージ。",
            me().bench(PLAIN).bench(DARK).bench(PLAIN),
            foe().bench(PLAIN),
            14,
        ),
        (
            "自分の場のダメカンがのっているポケモンの数×50ダメージ。",
            side()
                .active(hurt(USER, 1))
                .bench(hurt(PLAIN, 3))
                .bench(PLAIN),
            foe(),
            10,
        ),
        (
            "相手のバトルポケモンが受けている特殊状態の数×100ダメージ。",
            me(),
            side()
                .active(
                    pokemon(FIGHTER)
                        .condition(SpecialCondition::Poisoned)
                        .condition(SpecialCondition::Asleep),
                )
                .bench(PLAIN),
            // 200 ダメージできぜつするので、サイドをとる前の数は見ない。
            0,
        ),
        (
            "このポケモンについている特殊エネルギーの枚数×70ダメージ。",
            side().active(with(USER, [MIST, FIRE])),
            foe(),
            7,
        ),
        (
            "このポケモンについている基本エネルギーの数×40ダメージ。",
            side().active(with(USER, [MIST, FIRE, GRASS])),
            foe(),
            8,
        ),
        (
            "おたがいのポケモン全員についている「ポケモンのどうぐ」の数×40ダメージ。",
            side().active(pokemon(USER).tools([TOOL])),
            foe().bench(pokemon(PLAIN).tools([TOOL])),
            8,
        ),
    ] {
        let mut user = user();
        user.attacks.push(times_attack(text));
        let mut game = scenario(user, plain_card(), you, opponent).build();
        game.use_attack(0);
        let waiting = game.waiting();
        if expected == 0 {
            assert_eq!(
                waiting,
                (YOU, DecisionKind::TakePrize { count: 1 }),
                "{text}"
            );
        } else {
            assert_eq!(counters(&game, OPPONENT), expected, "{text}");
        }
    }
}

/// 投げたコインのオモテの数で、ダメージのあとの効果が決まる。
#[test]
fn coins_decide_damage_and_a_condition() {
    use SpecialCondition::{Confused, Paralyzed};
    let two = "コインを2回投げ、オモテの数×90ダメージ。1回でもオモテなら、相手のバトルポケモンをマヒにする。";
    let none = "コインを2回投げ、オモテの数×90ダメージ。すべてウラなら、相手のバトルポケモンをこんらんにする。";
    let four = "コインを4回投げ、オモテの数×60ダメージ。オモテが2回以上なら、相手のバトルポケモンをマヒにする。";
    let until = "ウラが出るまでコインを投げ、オモテの数×90ダメージ。最初のコインがウラなら、相手のバトルポケモンをこんらんにする。";
    let cases: [(&str, &[CoinFace], u16, Option<SpecialCondition>); 9] = [
        (two, &[Tails, Heads], 9, Some(Paralyzed)),
        (two, &[Tails, Tails], 0, None),
        (none, &[Tails, Tails], 0, Some(Confused)),
        (none, &[Tails, Heads], 9, None),
        (four, &[Heads, Tails, Tails, Tails], 6, None),
        (four, &[Heads, Tails, Heads, Tails], 12, Some(Paralyzed)),
        (until, &[Tails], 0, Some(Confused)),
        (until, &[Heads, Tails], 9, None),
        (until, &[Heads, Heads, Tails], 18, None),
    ];
    for (text, coins, expected, condition) in cases {
        let mut user = user();
        user.attacks.push(times_attack(text));
        let game = scenario(user, plain_card(), me(), foe());
        let mut game = game.coins(coins.iter().copied()).build();
        game.use_attack(0);
        game.decision();
        assert_eq!(game.coins_left(), 0);
        assert_eq!(counters(&game, OPPONENT), expected, "{text} {coins:?}");
        for inflicted in [Paralyzed, Confused] {
            let expected = condition == Some(inflicted);
            assert_eq!(
                has(&game, OPPONENT, inflicted),
                expected,
                "{text} {coins:?}"
            );
        }
    }
}

/// ポケモンごとに 1 回ずつ投げ、オモテのポケモンだけに 150 ダメージ。
#[test]
fn a_coin_for_each_pokemon_decides_the_damage() {
    let text = "相手のポケモン全員に対して、それぞれ1回ずつコインを投げ、オモテが出たポケモン全員に、それぞれ150ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let opponent = foe().bench(FIGHTER).bench(FIGHTER);
    let scenario = with_attack(None, text, me(), opponent).coins([Tails, Heads, Tails]);
    let mut game = scenario.build();
    game.use_attack(0);
    while game.waiting().0 == YOU {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 15);
    assert_eq!(bench_counters(&game, OPPONENT, 1), 0);
}

/// 「おたがいの」は、どちらの山札からも 1 枚。
#[test]
fn both_decks_lose_a_card_and_energies_add_damage() {
    let text =
        "おたがいの山札を上から1枚ずつトラッシュし、その中にあるエネルギーの枚数×100ダメージ追加。";
    for (own, foes, expected) in [(FIRE, ITEM, 11), (ITEM, FIRE, 11), (ITEM, ITEM, 1)] {
        let you = me().deck([own, PLAIN]);
        let opponent = side().active(FIGHTER).deck([foes, PLAIN]);
        let mut game = with_attack(Some((10, PLUS)), text, you, opponent).build();
        game.use_attack(0);
        // 相手は、番の始めに 1 枚引く。
        game.decision();
        assert_eq!(counters(&game, OPPONENT), expected);
        assert_eq!(game.ids(YOU, Zone::Discard), [own]);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [foes]);
    }
}

/// 「のぞむなら」エネルギーを手札にもどすか、どうぐをトラッシュして、ダメージを追加する。
#[test]
fn wished_costs_add_damage() {
    let all =
        "のぞむなら、このポケモンについているエネルギーをすべて手札にもどし、80ダメージ追加。";
    let one = "のぞむなら、このポケモンについている水エネルギーを1個手札にもどし、80ダメージ追加。";
    let you = || side().active(with(USER, [WATER, FIRE]));
    let game = after_attack(Some(10), all, [you(), foe()], &[], &[Yes]);
    assert_eq!(counters(&game, OPPONENT), 9);
    assert_eq!(game.ids(YOU, Zone::Hand), [WATER, FIRE]);
    let game = after_attack(Some(10), one, [you(), foe()], &[], &[Yes, Id(WATER)]);
    assert_eq!(counters(&game, OPPONENT), 9);
    assert_eq!(game.ids(YOU, Zone::Hand), [WATER]);
    let game = after_attack(Some(10), one, [you(), foe()], &[], &[No]);
    assert_eq!(counters(&game, OPPONENT), 1);
    assert_eq!(energies(&game, YOU), 2);

    let tools = "ダメージを与える前に、自分の場のポケモンについている「ポケモンのどうぐ」を好きなだけトラッシュし、その枚数×40ダメージ追加。";
    let you = || {
        side()
            .active(pokemon(USER).tools([TOOL]))
            .bench(pokemon(PLAIN).tools([TOOL]))
    };
    let game = after_attack(Some(10), tools, [you(), foe()], &[], &[Id(TOOL), Id(TOOL)]);
    assert_eq!(counters(&game, OPPONENT), 9);
    let game = after_attack(Some(10), tools, [you(), foe()], &[], &[Done]);
    assert_eq!(counters(&game, OPPONENT), 1);
}

/// 選んだポケモンへのダメージ。10 枚に足りなければ失敗する。
#[test]
fn one_chosen_pokemon_takes_the_damage() {
    let text = "相手のポケモン1匹に、140ダメージ。自分のトラッシュに「基本闘エネルギー」が10枚以上ないなら、このワザは失敗。［ベンチは弱点・抵抗力を計算しない。］";
    for (discarded, expected) in [(10, 14), (9, 0)] {
        let sides = [me().discard(vec![FIGHTING; discarded]), foe().bench(EX)];
        let game = after_attack(None, text, sides, &[], &[Id(EX)]);
        assert_eq!(bench_counters(&game, OPPONENT, 0), expected);
    }
    let text = "このポケモンについているエネルギーをすべて山札にもどして切り、相手のポケモン1匹に、220ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = side().active(with(USER, [WATER, FIRE]));
    let mut game = with_attack(None, text, you, foe().bench(FIGHTER)).build();
    game.use_attack(0);
    let target = game.bench(OPPONENT, 0).card();
    game.choose(target);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(energies(&game, YOU), 0);
    assert_eq!(count(&game, YOU, Zone::Deck), 2);
}

/// 残り HP が 10 になるまでのせる。10 以下なら何も起きない。
#[test]
fn counters_leave_ten_hp() {
    let text = "相手のバトルポケモンの残りHPが「10」になるように、ダメカンをのせる。";
    for (before, after) in [(0, 19), (12, 19), (19, 19)] {
        let opponent = side().active(hurt(FIGHTER, before)).deck([FIRE; 2]);
        let game = after_attack(None, text, [me(), opponent], &[], &[]);
        assert_eq!(counters(&game, OPPONENT), after);
    }
    let text = "相手のバトルポケモンの残りHPが「50」になるように、ダメカンをのせる。";
    let game = after_attack(None, text, [me(), foe()], &[], &[]);
    assert_eq!(counters(&game, OPPONENT), 15);
}

/// ダメカンを 2 倍にする、全員に 2 個ずつ、のせ替える。
#[test]
fn counters_double_spread_and_move() {
    let hurt_foe = || {
        side()
            .active(hurt(FIGHTER, 3))
            .bench(hurt(FIGHTER, 1))
            .bench(FIGHTER)
            .deck([FIRE; 2])
    };
    let double =
        "相手のポケモン全員に、それぞれのっているダメカンの数が2倍になるように、ダメカンをのせる。";
    let game = after_attack(None, double, [me(), hurt_foe()], &[], &[]);
    assert_eq!(counters(&game, OPPONENT), 6);
    assert_eq!(bench(&game, OPPONENT), [(FIGHTER, 2, 0), (FIGHTER, 0, 0)]);
    let spread = "相手のポケモン全員に、それぞれダメカンを2個のせる。";
    let game = after_attack(None, spread, [me(), hurt_foe()], &[], &[]);
    assert_eq!(counters(&game, OPPONENT), 5);
    assert_eq!(bench(&game, OPPONENT), [(FIGHTER, 3, 0), (FIGHTER, 2, 0)]);

    let to_active = "自分のベンチポケモンを1匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。";
    let to_one = "自分のベンチポケモンを1匹選び、選んだポケモンにのっているダメカンをすべて、相手のポケモン1匹にのせ替える。";
    let you = || {
        side()
            .active(hurt(USER, 2))
            .bench(hurt(PLAIN, 4))
            .bench(hurt(DARK, 1))
    };
    let game = after_attack(None, to_active, [you(), foe().bench(EX)], &[], &[Id(PLAIN)]);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (2, 4));
    assert_eq!(bench(&game, YOU), [(PLAIN, 0, 0), (DARK, 1, 0)]);
    let game = after_attack(
        None,
        to_one,
        [you(), foe().bench(EX)],
        &[],
        &[Id(PLAIN), Id(EX)],
    );
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(bench(&game, OPPONENT), [(EX, 4, 0)]);
    assert_eq!(bench(&game, YOU), [(PLAIN, 0, 0), (DARK, 1, 0)]);

    // ダメカンがのっていても、バトル場のポケモンは選べない。
    for text in [to_active, to_one] {
        let mut game = with_attack(None, text, you(), foe()).build();
        game.use_attack(0);
        assert_eq!(offered(&mut game), [PLAIN, DARK]);
    }

    // 特性は、バトル場からもベンチからも 1 個ずつ、何回でも。
    let pull = "自分の番に何回でも使える。自分の場のポケモンにのっているダメカンを1個選び、このポケモンにのせ替える。";
    let you = side().active(USER).bench(hurt(PLAIN, 2));
    let mut game = after_ability(pull, [you, foe()], &[Id(PLAIN)]);
    game.apply(active_ability(&game));
    answer(&mut game, &[Id(PLAIN)]);
    assert_eq!(counters(&game, YOU), 2);
    assert_eq!(bench(&game, YOU), [(PLAIN, 0, 0)]);
    assert!(!game.offers(active_ability(&game)));
}

/// 特殊状態にする対象と条件。
#[test]
fn conditions_hit_the_named_side() {
    use SpecialCondition::{Asleep, Confused, Paralyzed, Poisoned};
    let both = "おたがいのバトルポケモンを、それぞれどくにする。";
    let game = after_attack(None, both, [me(), foe()], &[], &[]);
    assert!(has(&game, YOU, Poisoned) && has(&game, OPPONENT, Poisoned));
    let three = "相手のバトルポケモンをどくとやけどとこんらんにする。";
    let game = after_attack(None, three, [me(), foe()], &[], &[]);
    assert!(
        [Poisoned, Confused]
            .iter()
            .all(|&c| has(&game, OPPONENT, c))
    );
    assert!(!has(&game, YOU, Poisoned));
    assert!(!has(&game, OPPONENT, Asleep));
    // やけどのダメカンは 2 個、どくは 1 個。
    assert_eq!(counters(&game, OPPONENT), 3);
    let dragon = "相手のバトルポケモンがドラゴンポケモンなら、そのポケモンをマヒにする。";
    for (target, expected) in [(DRAGON, true), (PLAIN, false)] {
        let sides = [me(), side().active(target).deck([FIRE; 2])];
        let game = after_attack(None, dragon, sides, &[], &[]);
        assert_eq!(has(&game, OPPONENT, Paralyzed), expected);
        assert!(!has(&game, YOU, Paralyzed));
    }
    let heal = "このポケモンのHPを「30」回復し、特殊状態もすべて回復する。";
    let you = side().active(hurt(USER, 5).condition(Poisoned));
    let game = after_attack(None, heal, [you, foe()], &[], &[]);
    assert_eq!(counters(&game, YOU), 2);
    assert!(!has(&game, YOU, Poisoned));
}

/// 回復する対象。
#[test]
fn only_the_named_pokemon_heal() {
    let you = || {
        side()
            .active(hurt(USER, 12))
            .bench(hurt(EVOLVED, 12))
            .bench(hurt(EX, 9))
    };
    let basics = "自分のたねポケモン全員のHPを、それぞれ「100」回復する。";
    let game = after_attack(None, basics, [you(), foe()], &[], &[]);
    assert_eq!(counters(&game, YOU), 2);
    assert_eq!(bench(&game, YOU), [(EVOLVED, 12, 0), (EX, 0, 0)]);

    // エネルギーは個数で数える。
    let ice = "エネルギーが3個以上ついている自分のバトルポケモンのHPを「80」回復する。";
    for (energies, usable) in [(3, true), (2, false)] {
        let active = hurt(PLAIN, 9).energies(vec![FIRE; energies]);
        let you = side()
            .active(active)
            .bench(with(PLAIN, [FIRE; 3]))
            .hand([CARD]);
        let mut game = item(ice, you).build();
        assert_eq!(can_play(&mut game), usable);
        if usable {
            game.play(CARD);
            game.decision();
            assert_eq!(counters(&game, YOU), 1);
        }
    }

    let weak = "残りHPが「30」以下の自分のポケモン1匹のHPを、すべて回復する。";
    let you = side()
        .active(hurt(PLAIN, 6))
        .bench(hurt(DARK, 7))
        .bench(hurt(EX, 9));
    let mut game = item(weak, you.hand([CARD])).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [DARK]);
    answer(&mut game, &[Id(DARK)]);
    assert_eq!(bench(&game, YOU), [(DARK, 0, 0), (EX, 9, 0)]);

    let psychic = "自分の超ポケモン1匹のHPを「150」回復する。";
    let you = side().active(hurt(PLAIN, 6)).bench(hurt(PSYCHIC, 7));
    let game = after_card(TrainerKind::Item, psychic, [you, foe()], &[Id(PSYCHIC)]);
    assert_eq!(bench(&game, YOU), [(PSYCHIC, 0, 0)]);
    assert_eq!(counters(&game, YOU), 6);
}

const DISCARD_AFTER_HEALING: &str = "自分の進化ポケモン全員のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべてトラッシュする。";

/// 回復したポケモンのエネルギーだけをトラッシュする。HP がまんたんのポケモンと、回復できなかったポケモンの
/// エネルギーは残る（公式 Q&A のモミ）。
#[test]
fn only_healed_pokemon_lose_their_energies() {
    let evolved = |count| hurt(EVOLVED, count).energies([FIRE]);
    let you = || {
        side()
            .active(evolved(5))
            .bench(evolved(0))
            .bench(hurt(PLAIN, 3).energies([FIRE]))
    };
    let kind = TrainerKind::Supporter;
    let game = after_card(kind, DISCARD_AFTER_HEALING, [you(), foe()], &[]);
    assert_eq!((counters(&game, YOU), energies(&game, YOU)), (0, 0));
    assert_eq!(bench(&game, YOU), [(EVOLVED, 0, 1), (PLAIN, 3, 1)]);

    // 相手のポケモンが回復を止めていれば、使えるが何も起きない。
    for (stop, healed) in [
        (
            "このポケモンがいるかぎり、おたがいのポケモン全員のHPは、回復しない。",
            false,
        ),
        (
            "このポケモンがいるかぎり、相手のバトルポケモンのHPは、回復しない。",
            false,
        ),
    ] {
        let mut blocker = user();
        blocker.abilities.push(ability(stop));
        let card = trainer(CARD.0, kind, DISCARD_AFTER_HEALING);
        let you = side().active(evolved(5)).bench(evolved(4)).hand([CARD]);
        let mut game = scenario(blocker, card, you, foe().bench(USER)).build();
        game.play(CARD);
        game.decision();
        assert_eq!(counters(&game, YOU) == 0, healed, "{stop}");
        assert_eq!(energies(&game, YOU), 1, "{stop}");
        // 2 つ目の特性は、バトルポケモンだけを止める。
        let benched = if stop.contains("全員") {
            (EVOLVED, 4, 1)
        } else {
            (EVOLVED, 0, 0)
        };
        assert_eq!(bench(&game, YOU), [benched], "{stop}");
    }
}

/// 回復するのは同時なので、先に回復したポケモンの特性がほかの回復を変えない（公式 Q&A のバウッツェルex と
/// ディンルーex、ユキノオー）。
#[test]
fn an_ability_heals_every_evolved_pokemon_at_once() {
    let text = format!(
        "自分の番に、このカードを手札から出して進化させたとき、1回使える。{DISCARD_AFTER_HEALING}"
    );
    let you = side()
        .active(hurt(PLAIN, 5).energies([FIRE]))
        .bench(hurt(EVOLVED, 4).energies([FIRE]));
    let game = after_evolving(&text, [you.bench(hurt(PLAIN, 3)), foe()], &[]);
    assert_eq!((counters(&game, YOU), energies(&game, YOU)), (0, 0));
    assert_eq!(bench(&game, YOU), [(EVOLVED, 0, 0), (PLAIN, 3, 0)]);

    let grass = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のバトル場の草ポケモンのHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべてトラッシュする。";
    for (pokemon_type, left) in [(EnergyType::Grass, 0), (EnergyType::Fire, 5)] {
        let you = side()
            .active(hurt(PLAIN, 5).energies([FIRE]))
            .bench(hurt(GRASS_POKEMON, 3));
        let mut game = evolved_with(grass, you, foe(), |user| user.pokemon_type = pokemon_type);
        assert_eq!(game.offers(active_ability(&game)), left == 0);
        if left == 0 {
            game.apply(active_ability(&game));
            game.decision();
        }
        assert_eq!(counters(&game, YOU), left);
        assert_eq!(bench_counters(&game, YOU, 0), 3);
    }
}

const TO_BENCH: &str = "のぞむなら、相手のバトルポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。";
const TO_ANOTHER: &str =
    "相手の場のポケモンについているエネルギーを1個選び、相手の別のポケモンにつけ替える。";

/// 相手のエネルギーのつけ替え。効果を受けないポケモンにつけ替えるとトラッシュし、効果を受けないポケモンからは
/// 動かない（公式 Q&A のリグレーと「ミストエネルギー」、シママとムチュール）。
#[test]
fn moved_energies_are_discarded_when_the_receiver_is_protected() {
    let foes = |active, benched| side().active(active).bench(benched).deck([ITEM; 2]);
    let plain = with(FIGHTER, [FIRE]);
    let sides = [me(), foes(plain.clone(), with(PLAIN, []))];
    let game = after_attack(None, TO_BENCH, sides, &[], &[Yes, Id(FIRE), Id(PLAIN)]);
    assert_eq!(energies(&game, OPPONENT), 0);
    assert_eq!(bench(&game, OPPONENT), [(PLAIN, 0, 1)]);

    for (text, wish) in [(TO_BENCH, &[Yes][..]), (TO_ANOTHER, &[])] {
        // つけ替える先が効果を受けない。
        let sides = [me(), foes(plain.clone(), with(PLAIN, [MIST]))];
        let picks = [wish, &[Id(FIRE), Id(PLAIN)]].concat();
        let game = after_attack(None, text, sides, &[], &picks);
        assert_eq!(energies(&game, OPPONENT), 0, "{text}");
        assert_eq!(bench(&game, OPPONENT), [(PLAIN, 0, 1)], "{text}");
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIRE], "{text}");

        // ついているポケモンが効果を受けない。
        let sides = [me(), foes(with(FIGHTER, [MIST, FIRE]), with(PLAIN, []))];
        let game = after_attack(None, text, sides, &[], &picks);
        assert_eq!(energies(&game, OPPONENT), 2, "{text}");
        assert_eq!(bench(&game, OPPONENT), [(PLAIN, 0, 0)], "{text}");
        assert!(game.ids(OPPONENT, Zone::Discard).is_empty(), "{text}");
    }
    // ベンチがいなければ、選ばない。
    let game = after_attack(
        None,
        TO_ANOTHER,
        [me(), foes(plain, PLAIN.into())],
        &[],
        &[Id(FIRE), Id(PLAIN)],
    );
    assert_eq!(bench(&game, OPPONENT), [(PLAIN, 0, 1)]);

    // 特性の効果は防がない。
    let ability = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のバトルポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。";
    let sides = [
        side().active(PLAIN),
        foes(with(FIGHTER, [FIRE]), with(PLAIN, [MIST])),
    ];
    let game = after_evolving(ability, sides, &[Id(FIRE), Id(PLAIN)]);
    assert_eq!(bench(&game, OPPONENT), [(PLAIN, 0, 2)]);
}

#[test]
fn own_energies_move_to_the_bench_freely() {
    let text =
        "このポケモンについているエネルギーをすべて、ベンチポケモンに好きなようにつけ替える。";
    let you = side()
        .active(with(USER, [FIRE, WATER]))
        .bench(PLAIN)
        .bench(DARK);
    let picks = [Id(FIRE), Id(PLAIN), Id(WATER), Id(DARK)];
    let game = after_attack(None, text, [you, foe()], &[], &picks);
    assert_eq!(energies(&game, YOU), 0);
    assert_eq!(bench(&game, YOU), [(PLAIN, 0, 1), (DARK, 0, 1)]);
}

/// 「それぞれ1枚まで」のどちらも選ばないことはできない。片方だけでもよい（公式 Q&A のゴウカザル
/// 「かえんぶとう」）。
#[test]
fn at_least_one_of_two_kinds_is_attached() {
    let text = "自分の番に1回使える。自分の手札から「基本炎エネルギー」と「基本闘エネルギー」をそれぞれ1枚まで選び、自分のポケモンに好きなようにつける。";
    let game = |hand: &[CardId]| {
        let you = me().hand(hand.iter().copied());
        with_ability(text, you, foe()).build()
    };
    let mut none = game(&[WATER]);
    assert!(!none.offers(active_ability(&none)));

    // 炎を選ばなければ、闘は選ぶ。
    let mut second = game(&[FIRE, FIGHTING]);
    second.apply(active_ability(&second));
    assert_eq!(offered(&mut second), [FIRE]);
    second.done();
    assert_eq!(offered(&mut second), [FIGHTING]);
    assert!(!second.offers(Choice::Done));

    // 炎を選べば、闘は選ばなくてよい。
    let mut first = game(&[FIRE, FIRE, FIGHTING]);
    first.apply(active_ability(&first));
    choose(&mut first, FIRE);
    assert_eq!(offered(&mut first), [FIGHTING]);
    first.done();
    while first.waiting() != (YOU, DecisionKind::MainAction) || energies(&first, YOU) == 0 {
        let choice = first.decision().choices()[0];
        first.apply(choice);
    }
    assert_eq!(energies(&first, YOU), 1);

    // 闘が無ければ、炎を選ぶ。
    let mut only = game(&[FIRE, WATER]);
    only.apply(active_ability(&only));
    assert!(!only.offers(Choice::Done));
}

/// 山札から選ぶ「それぞれ2枚まで」は、選ばなくてもよい。
#[test]
fn up_to_two_of_each_kind_come_from_the_deck() {
    let text = "自分の山札から「基本草エネルギー」と「基本雷エネルギー」をそれぞれ2枚まで選び、自分のポケモンに好きなようにつける。そして山札を切る。";
    let you = || me().deck([GRASS, GRASS, GRASS, LIGHTNING]);
    let picks = [
        Id(GRASS),
        Id(GRASS),
        Id(LIGHTNING),
        Id(GRASS),
        Id(USER),
        Id(GRASS),
        Id(USER),
        Id(LIGHTNING),
        Id(USER),
    ];
    let mut game = with_attack(None, text, you(), foe()).build();
    game.use_attack(0);
    answer(&mut game, &picks);
    assert_eq!(energies(&game, YOU), 3);
    let mut game = with_attack(None, text, you(), foe()).build();
    game.use_attack(0);
    answer(&mut game, &[Done, Done]);
    assert_eq!(energies(&game, YOU), 0);
}

/// 山札を見ながら、たねポケモン 2 枚までか、進化ポケモン 1 枚を選ぶ。
#[test]
fn the_kind_is_decided_while_looking_at_the_deck() {
    let text = "自分の山札からたねポケモンを2枚まで、または進化ポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    let game = || {
        let you = side()
            .active(PLAIN)
            .hand([CARD])
            .deck([EVOLVED, PLAIN, DARK, FIRE, EVOLVED]);
        let mut game = supporter(text, you, foe()).build();
        game.play(CARD);
        assert_eq!(offered(&mut game), [PLAIN, EVOLVED, DARK]);
        assert!(game.offers(Choice::Done));
        game
    };
    let mut basics = game();
    choose(&mut basics, PLAIN);
    assert_eq!(offered(&mut basics), [DARK]);
    assert!(basics.offers(Choice::Done));
    choose(&mut basics, DARK);
    assert_main(&mut basics, YOU);
    assert_eq!(basics.ids(YOU, Zone::Hand), [PLAIN, DARK]);

    let mut evolution = game();
    choose(&mut evolution, EVOLVED);
    assert_main(&mut evolution, YOU);
    assert_eq!(evolution.ids(YOU, Zone::Hand), [EVOLVED]);

    let mut none = game();
    none.done();
    assert_main(&mut none, YOU);
    assert_eq!(count(&none, YOU, Zone::Deck), 5);
}

/// ベンチに 1 枚ずつつける。
#[test]
fn each_benched_pokemon_gets_one_energy() {
    let you = || side().active(USER).bench(PLAIN).bench(DARK);
    let discard = "自分のベンチポケモン全員に、トラッシュから「基本闘エネルギー」を1枚ずつつける。";
    let sides = [you().discard([FIGHTING, FIRE, FIGHTING, FIGHTING]), foe()];
    let picks = [Id(FIGHTING), Id(FIGHTING), Id(PLAIN), Id(DARK)];
    let game = after_attack(None, discard, sides, &[], &picks);
    assert_eq!(energies(&game, YOU), 0);
    assert_eq!(bench(&game, YOU), [(PLAIN, 0, 1), (DARK, 0, 1)]);
    assert_eq!(count(&game, YOU, Zone::Discard), 2);

    let deck = "自分のベンチポケモン全員に、山札から「基本超エネルギー」を1枚ずつつける。そして山札を切る。";
    let sides = [you().deck([PSYCHIC_ENERGY; 3]), foe()];
    let picks = [Id(PSYCHIC_ENERGY), Id(PSYCHIC_ENERGY), Id(PLAIN), Id(DARK)];
    let game = after_attack(None, deck, sides, &[], &picks);
    assert_eq!(bench(&game, YOU), [(PLAIN, 0, 1), (DARK, 0, 1)]);

    let some = "自分のベンチポケモンを3匹まで選び、山札から「基本炎エネルギー」を1枚ずつつける。そして山札を切る。";
    let picks = [Id(DARK), Done, Id(FIRE)];
    let game = after_attack(None, some, [you(), foe()], &[], &picks);
    assert_eq!(bench(&game, YOU), [(PLAIN, 0, 0), (DARK, 0, 1)]);

    let tera = "このカードは、自分の場に「テラスタル」のポケモンがいるときにしか使えない。自分のベンチの無色ポケモンを2匹まで選び、トラッシュから基本エネルギーを1枚ずつつける。";
    for (active, usable) in [(TERA, true), (PLAIN, false)] {
        let you = side()
            .active(active)
            .bench(COLORLESS)
            .bench(DARK)
            .bench(COLORLESS);
        let you = you.discard([FIRE, WATER]).hand([CARD]);
        let mut game = item(tera, you).build();
        assert_eq!(can_play(&mut game), usable);
        if usable {
            game.play(CARD);
            let picks = [Id(COLORLESS), Id(COLORLESS), Id(FIRE), Id(WATER)];
            answer(&mut game, &picks);
            let bench = bench(&game, YOU);
            assert_eq!(bench, [(COLORLESS, 0, 1), (DARK, 0, 0), (COLORLESS, 0, 1)]);
        }
    }
}

/// 山札や手札からつける先と、つけたあとの効果。
#[test]
fn attached_energies_have_a_receiver_and_an_aftermath() {
    let grass = "自分の山札からエネルギーを1枚選び、ベンチの草ポケモンにつける。そして山札を切る。";
    let you = || me().bench(GRASS_POKEMON).bench(PLAIN).deck([WATER]);
    let game = after_attack(
        None,
        grass,
        [you(), foe()],
        &[],
        &[Id(WATER), Id(GRASS_POKEMON)],
    );
    assert_eq!(bench(&game, YOU), [(GRASS_POKEMON, 0, 1), (PLAIN, 0, 0)]);

    let coins = "コインを3回投げ、オモテの数×2枚ぶんまで、自分の山札から基本エネルギーを選び、自分のポケモンに好きなようにつける。そして山札を切る。";
    let picks = [
        Id(WATER),
        Id(WATER),
        Id(WATER),
        Id(USER),
        Id(WATER),
        Id(USER),
    ];
    let sides = [me().deck([WATER; 5]), foe()];
    // オモテ 1 回なので 2 枚まで。
    let game = after_attack(None, coins, sides, &[Tails, Heads, Tails], &picks);
    assert_eq!(energies(&game, YOU), 2);

    let heal = "自分の手札から「基本草エネルギー」を1枚選び、ベンチポケモンにつける。その後、つけたポケモンのHPをすべて回復する。";
    let you = side()
        .active(hurt(USER, 3))
        .bench(hurt(PLAIN, 5))
        .bench(hurt(DARK, 5));
    let sides = [you.hand([GRASS]), foe()];
    let game = after_attack(None, heal, sides, &[], &[Id(GRASS), Id(DARK)]);
    assert_eq!(bench(&game, YOU), [(PLAIN, 5, 0), (DARK, 0, 1)]);

    let toxtricity = "自分の番に1回使える。自分の山札から「基本悪エネルギー」を1枚選び、ベンチの悪ポケモンにつける。そして山札を切る。その後、つけたポケモンにダメカンを2個のせる。";
    let you = || me().bench(DARK).deck([DARKNESS, FIRE]);
    let game = after_ability(toxtricity, [you(), foe()], &[Id(DARKNESS), Id(DARK)]);
    assert_eq!(bench(&game, YOU), [(DARK, 2, 1)]);
    // 選ばなければ、切って終わる（公式 Q&A のストリンダー）。
    let game = after_ability(toxtricity, [you(), foe()], &[Done]);
    assert_eq!(bench(&game, YOU), [(DARK, 0, 0)]);

    let mega = "自分の場に炎タイプの「メガシンカex」がいるなら、自分の番に何回でも使える。自分の手札から「基本炎エネルギー」を1枚選び、ベンチの炎ポケモンにつける。";
    for (ally, usable) in [(MEGA_FIRE, true), (MEGA_DARK, false)] {
        let you = me().bench(ally).bench(PLAIN).hand([FIRE, FIRE]);
        let mut game = with_ability(mega, you, foe()).build();
        assert_eq!(game.offers(active_ability(&game)), usable);
        if usable {
            for _ in 0..2 {
                game.apply(active_ability(&game));
                answer(&mut game, &[Id(FIRE), Id(PLAIN)]);
            }
            assert_eq!(bench(&game, YOU), [(MEGA_FIRE, 0, 0), (PLAIN, 0, 2)]);
        }
    }
}

/// 選べるカードもベンチの空きも無くても、どちらのルールでも宣言でき、何も起きずに番が終わる。互換モードは
/// C++ 版に合わせる（docs/design.md 7 章）。山札から出すワザは、互換モードでは宣言できない。
#[test]
fn pokemon_from_the_discard_need_no_target_to_declare() {
    let revive = "自分のトラッシュから「ふつう」を3枚まで選び、ベンチに出す。";
    let call = "自分の山札から「ふつう」を2枚まで選び、ベンチに出す。そして山札を切る。";
    let full = |side: Side| (0..5).fold(side, |side, _| side.bench(EX));
    let cases: [(&str, Side, bool, bool); 4] = [
        (revive, me().deck([FIRE; 2]).discard([DARK]), false, true),
        (revive, me().deck([FIRE; 2]).discard([PLAIN]), true, true),
        (call, me(), false, false),
        (call, me().deck([PLAIN; 2]), true, false),
    ];
    for (text, you, is_full, compat) in cases {
        let you = if is_full { full(you) } else { you };
        let mut official = with_attack(None, text, you.clone(), foe()).build();
        assert_eq!(official.offered_attacks(), [0], "{text}");
        let scenario = with_attack(None, text, you, foe());
        let mut game = scenario.cabt_compatible().build();
        assert_eq!(game.offered_attacks() == [0], compat, "{text}");
        for mut game in [Some(official), compat.then_some(game)]
            .into_iter()
            .flatten()
        {
            let before = bench(&game, YOU);
            game.use_attack(0);
            assert_eq!(game.waiting().0, OPPONENT, "{text}");
            assert_eq!(bench(&game, YOU), before, "{text}");
        }
    }
}

/// ベンチに出す。どこから、どれを、何枚まで。
#[test]
fn pokemon_come_to_the_bench() {
    let cases: [(&str, Side, &[Pick], &[CardId]); 7] = [
        (
            "自分のトラッシュから「ふつう」を3枚まで選び、ベンチに出す。",
            me().discard([PLAIN, DARK, PLAIN]),
            &[Id(PLAIN), Done],
            &[PLAIN],
        ),
        (
            "自分のトラッシュからたねポケモンを3枚まで選び、ベンチに出す。",
            me().discard([PLAIN, EVOLVED, DARK]),
            &[Id(PLAIN), Id(DARK)],
            &[PLAIN, DARK],
        ),
        (
            "自分のトラッシュからポケモンを1枚選び、ベンチに出す。",
            me().discard([FIRE, EVOLVED]),
            &[Id(EVOLVED)],
            &[EVOLVED],
        ),
        (
            "自分の山札から「ふつう」を2枚まで選び、ベンチに出す。そして山札を切る。",
            me().deck([PLAIN, PLAIN, PLAIN, DARK]),
            &[Id(PLAIN), Id(PLAIN)],
            &[PLAIN, PLAIN],
        ),
        (
            "自分の山札を上から10枚見て、その中からポケモンを好きなだけ選び、ベンチに出す。残りのカードは山札にもどして切る。",
            me().deck([PLAIN, EVOLVED, ITEM, DARK]),
            &[Id(PLAIN), Id(EVOLVED), Done],
            &[PLAIN, EVOLVED],
        ),
        (
            // ベンチの空きより多くは選べない。
            "自分のトラッシュから水ポケモンを3枚まで選び、ベンチに出す。",
            me().discard([PLAIN]).bench(PLAIN),
            &[],
            &[PLAIN],
        ),
        (
            "自分のトラッシュからたねポケモンを3枚まで選び、ベンチに出す。",
            me().bench(EX)
                .bench(EX)
                .bench(EX)
                .bench(EX)
                .discard([PLAIN, DARK]),
            &[Id(DARK)],
            &[EX, EX, EX, EX, DARK],
        ),
    ];
    for (text, you, picks, expected) in cases {
        let game = after_attack(None, text, [you, foe()], &[], picks);
        let found: Vec<CardId> = bench(&game, YOU).iter().map(|p| p.0).collect();
        assert_eq!(found, expected, "{text}");
    }
    let small = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分のトラッシュから、HPが「70」以下のたねポケモンを1枚選び、ベンチに出す。";
    // HP 100 のポケモンだけでは使えない。
    let mut game = with_ability(small, me().discard([PLAIN]), foe()).build();
    assert!(!game.offers(active_ability(&game)));
    let sibling = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札から「ふつう」または「あく」を1枚選び、ベンチに出す。そして山札を切る。";
    let sides = [side().active(PLAIN).deck([DARK, PSYCHIC, PLAIN]), foe()];
    let game = after_evolving(sibling, sides, &[Id(DARK)]);
    assert_eq!(bench(&game, YOU), [(DARK, 0, 0)]);
}

/// HP 70 以下のたねポケモンだけ。
#[test]
fn small_basics_are_taken_from_the_discard_or_the_opponents_hand() {
    let revive = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分のトラッシュから、HPが「70」以下のたねポケモンを1枚選び、ベンチに出す。";
    let invite = "自分の番に1回使える。相手の手札を見て、その中から、HPが「70」以下のたねポケモンを1枚選び、相手のベンチに出す。";
    for (hp, found) in [(70, true), (80, false)] {
        // [`CARD`] を、HP を変えたたねポケモンにする。
        let small =
            || crate::data::CardData::Pokemon(crate::testing::basic(CARD.0, "ちいさい", hp));
        let mut holder = user();
        holder.abilities.push(ability(revive));
        let you = me().discard([CARD, PLAIN]);
        let mut game = scenario(holder.clone(), small(), you, foe()).build();
        assert_eq!(game.offers(active_ability(&game)), found, "{hp}");
        if found {
            game.apply(active_ability(&game));
            assert_eq!(offered(&mut game), [CARD]);
        }
        holder.abilities = vec![ability(invite)];
        let opponent = foe().hand([CARD, PLAIN]);
        let mut game = scenario(holder, small(), me(), opponent).build();
        game.apply(active_ability(&game));
        if found {
            assert_eq!(offered(&mut game), [CARD]);
            choose(&mut game, CARD);
        }
        assert_main(&mut game, YOU);
        assert_eq!(bench(&game, OPPONENT).len(), usize::from(found), "{hp}");
    }
    let two = "相手の手札を見て、その中からたねポケモンを2枚まで選び、相手のベンチに出す。";
    let sides = [me(), foe().hand([PLAIN, DARK, EVOLVED, EX])];
    let game = after_attack(None, two, sides, &[], &[Id(PLAIN), Id(EX)]);
    assert_eq!(bench(&game, OPPONENT), [(PLAIN, 0, 0), (EX, 0, 0)]);
}

/// 山札の上を見る、並べ替える、置く。
#[test]
fn the_top_of_a_deck_is_arranged() {
    let any = "自分の山札から好きなカードを2枚選ぶ。残りの山札を切り、選んだカードを好きな順番に入れ替えて、山札の上にもどす。";
    let mut game = with_attack(None, any, me().deck([FIRE, FIRE, WATER, GRASS]), foe()).build();
    game.use_attack(0);
    answer(&mut game, &[Id(WATER), Id(GRASS), Id(WATER), Id(GRASS)]);
    let top = game.ids(YOU, Zone::Deck);
    assert_eq!(top, [GRASS, WATER, FIRE, FIRE]);

    let one = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札から好きなカードを1枚選ぶ。残りの山札を切り、選んだカードを山札の上にもどす。";
    let sides = [me().deck([FIRE, FIRE, WATER]), foe()];
    let game = after_ability(one, sides, &[Id(WATER)]);
    assert_eq!(game.ids(YOU, Zone::Deck), [WATER, FIRE, FIRE]);

    let look = "自分の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードをトラッシュする。";
    for (pick, discarded) in [(Yes, vec![WATER]), (No, vec![])] {
        let mut game = with_attack(None, look, me().deck([WATER, FIRE]), foe()).build();
        game.use_attack(0);
        answer(&mut game, &[pick]);
        assert_eq!(game.ids(YOU, Zone::Discard), discarded);
        assert_eq!(count(&game, YOU, Zone::Deck), 2 - discarded.len());
    }

    // 相手の山札。このあと相手が 1 枚引くので、引いたカードと山札を見る。
    let foes = "相手の山札を上から5枚見て、好きな順番に入れ替えて、山札の上にもどす。";
    let opponent = side().active(FIGHTER).deck([FIRE, WATER, GRASS, ITEM]);
    let game = after_attack(
        None,
        foes,
        [me(), opponent],
        &[],
        &[Id(FIRE), Id(WATER), Id(ITEM), Id(GRASS)],
    );
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [GRASS]);
    assert_eq!(game.ids(OPPONENT, Zone::Deck), [ITEM, WATER, FIRE]);

    let either = "自分または相手の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。";
    let picks = [Pick::Option(0), Id(GRASS), Id(WATER), Id(FIRE)];
    let mut game = with_attack(None, either, me().deck([FIRE, WATER, GRASS, ITEM]), foe()).build();
    game.use_attack(0);
    answer(&mut game, &picks);
    assert_eq!(game.ids(YOU, Zone::Deck), [FIRE, WATER, GRASS, ITEM]);
}

/// 手札に加える、相手の手札を減らす。
#[test]
fn hands_change() {
    let same =
        "自分の山札から「ふつう」を好きなだけ選び、相手に見せて、手札に加える。そして山札を切る。";
    let sides = [me().deck([PLAIN, DARK, PLAIN, PLAIN]), foe()];
    let game = after_attack(None, same, sides, &[], &[Id(PLAIN), Id(PLAIN), Done]);
    assert_eq!(game.ids(YOU, Zone::Hand), [PLAIN, PLAIN]);

    let festival = "自分のバトルポケモンが特性「おまつりおんど」を持つポケモンなら、自分の番に1回使える。自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。";
    for (name, usable) in [("おまつりおんど", true), ("とくせい", false)] {
        let mut benched = user();
        benched.abilities.push(ability(festival));
        benched.name = "べつ".to_owned();
        let mut dancer = benched.clone();
        dancer.id = CARD;
        dancer.name = "おどる".to_owned();
        dancer.abilities[0].name = name.to_owned();
        dancer.abilities[0].text = NOT_TESTED.to_owned();
        let card = crate::data::CardData::Pokemon(dancer);
        let you = side().active(CARD).bench(USER).deck([FIRE, WATER]);
        let mut game = scenario(benched, card, you, foe()).build();
        let holder = game.bench(YOU, 0).card();
        assert_eq!(game.offers(ability_of(holder)), usable, "{name}");
    }

    let look = "自分の山札を上から7枚見て、その中からポケモンとトレーナーズを1枚ずつ選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。";
    let you = side().active(PLAIN).deck([FIRE, PLAIN, ITEM, DARK]);
    let game = after_card(TrainerKind::Item, look, [you, foe()], &[Id(DARK), Id(ITEM)]);
    assert_eq!(game.ids(YOU, Zone::Hand), [DARK, ITEM]);
    assert_eq!(count(&game, YOU, Zone::Deck), 2);

    let all = "自分の手札をすべてトラッシュし、自分の山札から「ポケモン」「サポート」「基本エネルギー」を1枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = side()
        .active(PLAIN)
        .hand([WATER])
        .deck([FIRE, PLAIN, ITEM, SUPPORTER]);
    let picks = [Id(PLAIN), Id(SUPPORTER), Id(FIRE)];
    let game = after_card(TrainerKind::Item, all, [you, foe()], &picks);
    assert_eq!(game.ids(YOU, Zone::Hand), [PLAIN, SUPPORTER, FIRE]);
    assert!(game.ids(YOU, Zone::Discard).contains(&WATER));

    let bottom = "相手の手札を見て、その中から好きなカードを1枚選び、相手の山札の下にもどす。その後、相手はのぞむなら、山札を1枚引く。";
    for (pick, hand) in [(Yes, vec![ITEM, FIRE]), (No, vec![ITEM])] {
        let opponent = foe().hand([WATER, ITEM]);
        let sides = [side().active(PLAIN), opponent];
        let game = after_card(TrainerKind::Supporter, bottom, sides, &[Id(WATER), pick]);
        assert_eq!(game.ids(OPPONENT, Zone::Hand), hand);
        assert_eq!(game.ids(OPPONENT, Zone::Deck).last(), Some(&WATER));
    }

    // 選ぶのは相手。
    let three = "相手は相手自身の手札を、3枚になるようにトラッシュする。";
    let you = side().active(PLAIN).hand([CARD]);
    let mut game = supporter(three, you, foe().hand([FIRE, WATER, ITEM, GRASS, ITEM])).build();
    game.play(CARD);
    assert_eq!(game.waiting().0, OPPONENT);
    answer(&mut game, &[Id(FIRE), Id(GRASS)]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [WATER, ITEM, ITEM]);
    assert_main(&mut game, YOU);
}

/// 手札を山札の下に置き、それぞれのコインで引く枚数を決める。
#[test]
fn each_player_flips_for_a_new_hand() {
    let text = "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。その後、おたがいのプレイヤーは、それぞれコインを1回投げ、オモテなら6枚、ウラなら3枚、山札を引く。";
    let you = side().active(PLAIN).hand([CARD, WATER]).deck([FIRE; 9]);
    let opponent = foe().hand([WATER; 2]);
    let mut game = supporter(text, you, opponent).coins([Heads, Tails]).build();
    game.play(CARD);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE; 6]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [FIRE; 3]);
    assert_eq!(game.ids(YOU, Zone::Deck).last(), Some(&WATER));
}

/// 超ポケモンの数まで引く。払うエネルギーが要り、払ったあとに引けなければ使えない。
#[test]
fn a_stadium_draws_up_to_the_number_of_psychic_pokemon() {
    let text = "おたがいのプレイヤーは、自分の番ごとに1回、手札からエネルギーを1枚トラッシュするなら、自分の手札の枚数が、自分の場の超ポケモンの数と同じ枚数になるように、山札を引いてよい。";
    let game = |hand: &[CardId]| {
        let you = side()
            .active(PSYCHIC)
            .bench(PSYCHIC)
            .bench(PLAIN)
            .bench(PSYCHIC);
        let you = you
            .hand(hand.iter().copied())
            .deck([WATER; 5])
            .stadium(CARD);
        with_card(TrainerKind::Stadium, text, you, foe()).build()
    };
    for (hand, usable) in [
        (&[FIRE, ITEM][..], true),
        (&[ITEM], false),
        (&[FIRE, ITEM, ITEM, ITEM], false),
    ] {
        assert_eq!(game(hand).offers(Choice::UseStadium), usable, "{hand:?}");
    }
    let mut game = game(&[FIRE, ITEM]);
    game.apply(Choice::UseStadium);
    answer(&mut game, &[Id(FIRE)]);
    assert_eq!(game.ids(YOU, Zone::Hand), [ITEM, WATER, WATER]);
}

/// 「ポケモンのどうぐ」と特殊エネルギーのトラッシュ。
#[test]
fn tools_and_special_energies_are_discarded() {
    let armed = |id| pokemon(id).tools([TOOL]).energies([FIRE, MIST]);
    let all = "相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」を、すべてトラッシュする。";
    let unprotected = |id| pokemon(id).tools([TOOL]).energies([FIRE]);
    let opponent = side()
        .active(unprotected(FIGHTER))
        .bench(unprotected(PLAIN))
        .deck([ITEM; 2]);
    let sides = [side().active(unprotected(USER)), opponent];
    let game = after_attack(None, all, sides, &[], &[]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [TOOL, TOOL]);
    assert_eq!(game.active(YOU).tools().len(), 1);

    // 自分のどうぐも選べる。始めの選択なので 1 枚以上。
    let two =
        "おたがいの場のポケモンについている「ポケモンのどうぐ」を2枚まで選び、トラッシュする。";
    let you = side().active(armed(PLAIN)).hand([CARD]);
    let opponent = side()
        .active(armed(FIGHTER))
        .bench(armed(PLAIN))
        .deck([ITEM; 2]);
    let mut game = with_card(TrainerKind::Item, two, you, opponent).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [TOOL; 3]);
    assert!(!game.offers(Choice::Done));
    choose(&mut game, TOOL);
    assert_eq!(offered(&mut game), [TOOL; 2]);
    choose(&mut game, TOOL);
    assert_main(&mut game, YOU);
    let discarded = count(&game, YOU, Zone::Discard) + count(&game, OPPONENT, Zone::Discard);
    // 使ったカードをふくむ。
    assert_eq!(discarded, 3);

    // 1 匹につき 1 個。トレーナーズの効果は防がない。
    let each =
        "相手のポケモン全員についている特殊エネルギーをそれぞれ1個ずつ選び、トラッシュする。";
    let opponent = side()
        .active(with(FIGHTER, [MIST, MIST, FIRE]))
        .bench(with(PLAIN, [MIST]));
    let sides = [side().active(PLAIN), opponent.bench(with(DARK, [FIRE]))];
    let game = after_card(TrainerKind::Supporter, each, sides, &[Id(MIST), Id(MIST)]);
    assert_eq!(energies(&game, OPPONENT), 2);
    assert_eq!(bench(&game, OPPONENT), [(PLAIN, 0, 0), (DARK, 0, 1)]);
}

/// 入れ替えと、手札にもどすこと。
#[test]
fn pokemon_switch_or_return() {
    let lightning = "このポケモンをベンチの雷ポケモンと入れ替える。";
    let sides = [me().bench(PLAIN).bench(LIGHTNING_POKEMON), foe()];
    let game = after_attack(None, lightning, sides, &[], &[Id(LIGHTNING_POKEMON)]);
    assert_eq!(active(&game, YOU), LIGHTNING_POKEMON);

    let back =
        "自分のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。";
    let sides = [
        me().bench(with(PLAIN, [WATER]).tools([TOOL])).bench(DARK),
        foe(),
    ];
    let game = after_attack(None, back, sides, &[], &[Id(PLAIN)]);
    let mut hand = game.ids(YOU, Zone::Hand);
    hand.sort();
    assert_eq!(hand, [PLAIN, WATER, TOOL]);
    assert_eq!(bench(&game, YOU), [(DARK, 0, 0)]);

    // 残り HP が 90 以下のポケモンだけ。
    let drag = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のベンチの残りHPが「90」以下のポケモンを1匹選び、バトルポケモンと入れ替える。";
    let opponent = foe().bench(PLAIN).bench(hurt(DARK, 1)).bench(hurt(EX, 10));
    let mut game = evolved_with(drag, side().active(PLAIN), opponent, |_| {});
    game.apply(active_ability(&game));
    assert_eq!(offered(&mut game), [DARK]);
    answer(&mut game, &[Id(DARK)]);
    assert_eq!(active(&game, OPPONENT), DARK);
    let mut game = evolved_with(drag, side().active(PLAIN), foe().bench(PLAIN), |_| {});
    assert!(!game.offers(active_ability(&game)));

    // 名前をのぞいた悪ポケモンと入れ替え、新しいバトルポケモンをどくにする。同じ名前の特性は番に 1 回。
    let dark = "自分の番に1回使える。自分のベンチの悪ポケモン（「ためす」をのぞく）を1匹選び、バトルポケモンと入れ替える。その後、新しいバトルポケモンをどくにする。この番、すでに別の「あんやのはばたき」を使っていたなら、この特性は使えない。";
    let mut holder = user();
    holder.pokemon_type = EnergyType::Darkness;
    let mut named = ability(dark);
    named.name = "あんやのはばたき".to_owned();
    holder.abilities.push(named);
    let you = side()
        .active(PLAIN)
        .bench(USER)
        .bench(USER)
        .bench(DARK)
        .bench(DARK);
    let mut game = scenario(holder, plain_card(), you, foe()).build();
    let (first, second) = (game.bench(YOU, 0).card(), game.bench(YOU, 1).card());
    game.apply(ability_of(first));
    assert_eq!(offered(&mut game), [DARK, DARK]);
    answer(&mut game, &[Id(DARK)]);
    assert_eq!(active(&game, YOU), DARK);
    assert!(has(&game, YOU, SpecialCondition::Poisoned));
    assert!(!game.offers(ability_of(second)));
}

/// 次の相手の番の、ワザのダメージを減らす、受けない、エネルギーを増やす。
#[test]
fn effects_last_through_the_opponents_turn() {
    let ancient = "次の相手の番、このポケモンは「古代」のポケモンからワザのダメージを受けない。";
    let ability = "次の相手の番、このポケモンは特性を持つポケモンからワザのダメージを受けない。";
    let evolved =
        "次の相手の番、このポケモンが進化ポケモンから受けるワザのダメージは「-100」される。";
    for (text, attacker, taken) in [
        (ancient, ANCIENT, 0),
        (ancient, FIGHTER, 5),
        (ability, GIFTED, 0),
        (ability, FIGHTER, 5),
        (evolved, FIGHTER, 5),
    ] {
        let sides = [me(), side().active(attacker).deck([ITEM; 3])];
        let mut game = after_attack(None, text, sides, &[], &[]);
        assert_main(&mut game, OPPONENT);
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(counters(&game, YOU), taken, "{text} {attacker:?}");
    }

    let slow = "次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーとにげるためのエネルギーが、それぞれ無色エネルギー1個ぶん多くなる。";
    for (energies, attacks, retreats) in [(0, false, false), (1, true, false), (2, true, true)] {
        let opponent = side()
            .active(with(FIGHTER, vec![FIRE; energies]))
            .bench(PLAIN);
        let sides = [me(), opponent.deck([ITEM; 3])];
        let mut game = after_attack(None, slow, sides, &[], &[]);
        assert_eq!(!game.offered_attacks().is_empty(), attacks);
        assert_eq!(game.offers(Choice::Retreat), retreats);
    }

    let more = "次の自分の番、このポケモンの「ワザ」のダメージは「+100」される。";
    let mut game = after_attack(Some(10), more, [me().deck([FIRE; 9]), foe()], &[], &[]);
    game.end_turn();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(counters(&game, OPPONENT), 12);

    // バトル場をはなれるまで。
    let until = "このワザを使ったなら、このポケモンは、バトル場をはなれるまで「ワザ」が使えない。";
    let you = side()
        .active(with(USER, [FIRE; 2]))
        .bench(with(PLAIN, [FIRE]))
        .deck([FIRE; 9]);
    let mut game = after_attack(Some(10), until, [you, foe()], &[], &[]);
    game.end_turn();
    assert_main(&mut game, YOU);
    assert!(game.offered_attacks().is_empty());
    for _ in 0..2 {
        game.apply(Choice::Retreat);
        while game.waiting() != (YOU, DecisionKind::MainAction) {
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        next_own_turn(&mut game);
    }
    assert_eq!(active(&game, YOU), USER);
    assert_eq!(game.offered_attacks(), [0]);
}

/// どくのポケモンは、次の相手の番ににげられない。あとからどくになったポケモンも。
#[test]
fn poisoned_pokemon_cannot_retreat() {
    let text = "次の相手の番、相手のどくのポケモンは、にげられない。（新しくどくにしたポケモンもふくむ。）";
    for poisoned in [true, false] {
        let mut active = with(FIGHTER, [FIRE]);
        if poisoned {
            active = active.condition(SpecialCondition::Poisoned);
        }
        let opponent = side().active(active).bench(PLAIN).deck([ITEM; 3]);
        let sides = [side().active(PLAIN), opponent];
        let mut game = after_card(TrainerKind::Supporter, text, sides, &[]);
        game.end_turn();
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.offers(Choice::Retreat), !poisoned);
    }
}

/// [`USER`] の特性が働くときと働かないときの、50 ダメージのワザのダメカン。
#[test]
fn abilities_change_the_damage_dealt() {
    let prizes = "このポケモンが使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+30」される。";
    let hurt_user = "このポケモンにダメカンが2個以上のっているなら、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+120」される。";
    let mega = "自分の場に悪タイプの「メガシンカex」がいるなら、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+120」される。";
    let foe_with = |prizes| {
        Side::new()
            .active(FIGHTER)
            .prizes(vec![FIRE; prizes])
            .deck([FIRE; 3])
    };
    for (text, you, opponent, expected) in [
        (prizes, me(), foe_with(4), 11),
        (prizes, me(), foe_with(6), 5),
        (hurt_user, side().active(hurt(USER, 2)), foe(), 17),
        (hurt_user, side().active(hurt(USER, 1)), foe(), 5),
        (mega, me().bench(MEGA_DARK), foe(), 17),
        (mega, me().bench(MEGA_FIRE).bench(DARK), foe(), 5),
    ] {
        let mut game = with_ability(text, you, opponent).build();
        game.use_attack(0);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), expected, "{text}");
    }
}

/// 相手の番に受けるダメージと、とられるサイド。
#[test]
fn abilities_change_what_the_holder_takes() {
    let tera = "このポケモンは、相手の「テラスタル」のポケモンからワザのダメージや効果を受けない。";
    for (attacker, taken) in [(TERA, 0), (FIGHTER, 5)] {
        let mut game = with_ability(
            tera,
            me().deck([FIRE; 2]),
            side().active(attacker).deck([FIRE; 2]),
        )
        .build();
        game.end_turn();
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(counters(&game, YOU), taken, "{attacker:?}");
    }

    // 自分の別の「ためす」もいるときだけ、無色のたねポケモンが受けるダメージが減る。重ならない。
    let pair = "このポケモンと、自分の別の「ためす」がいるかぎり、自分の無色タイプのたねポケモン全員が、相手のポケモンから受けるワザのダメージは「-60」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    for (users, active, taken) in [(2, COLORLESS, 0), (1, COLORLESS, 5), (2, PLAIN, 5)] {
        let you = (0..users).fold(side().active(active), |side, _| side.bench(USER));
        let mut game = with_ability(pair, you.deck([FIRE; 2]), foe()).build();
        game.end_turn();
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(counters(&game, YOU), taken, "{users} {active:?}");
    }

    // 最大 HP は闘エネルギーの数で増える。HP 200 に 19 個のせて、50 ダメージを受ける。
    let hp =
        "このポケモンについている闘エネルギー1個につき、このポケモンの最大HPは「＋40」される。";
    for (energy, knocked_out) in [(FIGHTING, false), (FIRE, true)] {
        let you = side()
            .active(with(USER, [energy; 2]).counters(19))
            .bench(PLAIN);
        let mut game = with_ability(hp, you.deck([FIRE; 2]), foe()).build();
        game.end_turn();
        game.use_attack(0);
        assert_eq!(
            game.waiting() == (OPPONENT, DecisionKind::TakePrize { count: 1 }),
            knocked_out
        );
    }

    let fewer = "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の場に「あく」がいるなら、とられるサイドは1枚少なくなる。";
    for (ally, prizes) in [(DARK, None), (PLAIN, Some(1))] {
        let you = side().active(hurt(USER, 19)).bench(ally).deck([FIRE; 2]);
        let mut game = with_ability(fewer, you, foe()).build();
        game.end_turn();
        game.use_attack(0);
        let took = match game.waiting() {
            (OPPONENT, DecisionKind::TakePrize { count }) => Some(count),
            _ => None,
        };
        assert_eq!(took, prizes, "{ally:?}");
    }

    let tool = "このカードをつけているポケモンが、相手の特性を持つポケモンから受けるワザのダメージは「-30」される。";
    for (attacker, taken) in [(GIFTED, 2), (FIGHTER, 5)] {
        let you = side()
            .active(pokemon(FIGHTER).tools([CARD]))
            .deck([FIRE; 2]);
        let opponent = side().active(attacker).deck([FIRE; 2]);
        let mut game = with_card(TrainerKind::Tool, tool, you, opponent).build();
        game.end_turn();
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(counters(&game, YOU), taken, "{attacker:?}");
    }
}

/// ドラゴンポケモンの弱点が超タイプになり、「×2」で計算する。
#[test]
fn dragons_become_weak_to_psychic() {
    let text = "このポケモンがいるかぎり、相手の場のドラゴンポケモン全員の弱点は、すべて超タイプになる。［弱点は「×2」で計算する。］";
    for (own, target, expected) in [
        (EnergyType::Psychic, DRAGON, 8),
        (EnergyType::Fire, DRAGON, 4),
        (EnergyType::Psychic, PLAIN, 4),
    ] {
        let mut holder = user();
        holder.pokemon_type = own;
        holder.abilities.push(ability(text));
        holder.attacks.push(attack(Some((40, None)), ""));
        let opponent = side().active(target).deck([FIRE; 2]);
        let mut game = scenario(holder, plain_card(), me(), opponent).build();
        game.use_attack(0);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), expected, "{own:?} {target:?}");
    }
}

/// 特性をなくす対象。`USER` が相手のとき、自分の [`GIFTED`] の特性が働くか。
#[test]
fn abilities_are_negated_for_the_named_pokemon() {
    let basics = "このポケモンがバトル場にいるかぎり、おたがいの場のたねポケモンの特性（「いたずらロック」をのぞく）は、すべてなくなる。";
    let opposing = "このポケモンがバトル場にいるかぎり、相手のバトルポケモンの特性（「あんやのはばたき」をのぞく）は、すべてなくなる。";
    let damaged = "このポケモンがバトル場にいるかぎり、相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、すべてなくなる。";
    let works = |text: &str, own: Side, player, slot: Option<usize>| {
        let mut holder = user();
        let mut lock = ability(text);
        // 自分の特性がなくならない名前。
        lock.name = "いたずらロック".to_owned();
        holder.abilities.push(lock);
        let game = scenario(holder, plain_card(), own.deck([FIRE]), me().bench(GIFTED)).build();
        let card = match slot {
            None => game.active(player).card(),
            Some(index) => game.bench(player, index).card(),
        };
        let view = game.state().observe(YOU);
        let side = view.player(player);
        let found = side.active().into_iter().chain(side.bench());
        let found = found.map(|p| {
            (
                p.card().unwrap().idx(),
                p.stats().unwrap().abilities_active(),
            )
        });
        found.into_iter().find(|&(idx, _)| idx == card).unwrap().1
    };
    let own = || side().active(GIFTED).bench(GIFTED);
    for (text, player, slot, active) in [
        (basics, YOU, None, false),
        (basics, YOU, Some(0), false),
        (basics, OPPONENT, Some(0), false),
        (basics, OPPONENT, None, true),
        (opposing, YOU, None, false),
        (opposing, YOU, Some(0), true),
        (damaged, YOU, None, true),
    ] {
        assert_eq!(
            works(text, own(), player, slot),
            active,
            "{text} {player:?} {slot:?}"
        );
    }
    let hurt_own = side().active(hurt(GIFTED, 1)).bench(GIFTED);
    assert!(!works(damaged, hurt_own, YOU, None));
}

/// ポケモンチェックのたび、特性を持つポケモンだけにのせる。
#[test]
fn pokemon_with_abilities_take_a_counter_each_checkup() {
    let text = "このポケモンがいるかぎり、ポケモンチェックのたび、おたがいの特性を持つポケモン（「ためす」をのぞく）全員に、それぞれダメカンを1個のせる。";
    let sides = [
        me().bench(GIFTED).bench(PLAIN),
        side().active(GIFTED).deck([FIRE; 2]),
    ];
    let [you, opponent] = sides;
    let mut game = with_ability(text, you, opponent).build();
    game.end_turn();
    while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (0, 1));
    assert_eq!(bench(&game, YOU), [(GIFTED, 1, 0), (PLAIN, 0, 0)]);
}

/// 出したばかりの番の進化。バトル場にいるときだけの特性は、ベンチでは働かない。
#[test]
fn some_pokemon_evolve_right_away() {
    let always = "このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。";
    let in_active =
        "このポケモンは、バトル場にいるかぎり、最初の自分の番や、出したばかりの番でも進化できる。";
    let with_ally = "自分の場に「あく」がいるなら、このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。";
    for (text, ally, evolves) in [
        (always, PLAIN, true),
        (in_active, PLAIN, false),
        (with_ally, DARK, true),
        (with_ally, PLAIN, false),
    ] {
        let mut base = user();
        base.abilities.push(ability(text));
        let mut evolution = crate::testing::basic(CARD.0, "ためすしんか", 200);
        evolution.stage = Stage::Stage1;
        evolution.evolves_from = Some("ためす".to_owned());
        let card = crate::data::CardData::Pokemon(evolution);
        let you = side().active(ally).hand([USER, CARD]);
        let mut game = scenario(base, card, you, foe()).build();
        let new = game.in_hand(YOU, USER);
        game.apply(Choice::PlayBasic { card: new });
        let card = game.in_hand(YOU, CARD);
        assert_eq!(
            game.offers(Choice::Evolve { card, target: new }),
            evolves,
            "{text}"
        );
    }
}

/// ワザのエネルギーが、盤面の数で減るか、なくなる。ワザに要るのは炎 1 個と無色 2 個。
#[test]
fn attack_costs_shrink_with_the_board() {
    let named = "相手がすでにとったサイドの枚数ぶん、このポケモンが「ワザ」を使うための無色エネルギーは少なくなる。";
    let prizes = "相手がすでにとったサイドの枚数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。";
    let bench =
        "相手のベンチポケモンの数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。";
    let hand =
        "相手の手札が4枚なら、このポケモンはワザを使うための無色エネルギーが、すべてなくなる。";
    let four = "自分の場に「ふつう」「あく」「ちょう」「くさ」がいるなら、このポケモンはワザを使うための無色エネルギーが、すべてなくなる。";
    let one = "自分の場に「あく」がいるなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。";
    let many = "自分の手札が10枚以上のときにしか、このポケモンはワザが使えない。";
    let taken = |count: usize| Side::new().active(FIGHTER).prizes(vec![FIRE; 6 - count]);
    let you = || side().active(with(USER, [FIRE]));
    let three = || you().bench(PLAIN).bench(DARK).bench(PSYCHIC);
    for (text, you, opponent, usable) in [
        (named, you(), taken(2), true),
        (named, you(), taken(1), false),
        (prizes, you(), taken(2), true),
        (prizes, you(), taken(1), false),
        (bench, you(), foe().bench(PLAIN).bench(PLAIN), true),
        (bench, you().bench(PLAIN), foe().bench(PLAIN), false),
        (hand, you(), foe().hand([FIRE; 4]), true),
        (hand, you(), foe().hand([FIRE; 5]), false),
        (four, three().bench(GRASS_POKEMON), foe(), true),
        (four, three(), foe(), false),
        (one, side().active(USER).bench(DARK), foe(), true),
        (one, side().active(USER).bench(PLAIN), foe(), false),
        (
            many,
            side().active(with(USER, [FIRE; 3])).hand([FIRE; 10]),
            foe(),
            true,
        ),
        (
            many,
            side().active(with(USER, [FIRE; 3])).hand([FIRE; 9]),
            foe(),
            false,
        ),
    ] {
        let mut attacker = user();
        attacker.abilities.push(ability(text));
        let mut costly = attack(Some((50, None)), "");
        costly.cost = vec![
            EnergyType::Fire,
            EnergyType::Colorless,
            EnergyType::Colorless,
        ];
        attacker.attacks.push(costly);
        let mut game = scenario(attacker, plain_card(), you, opponent).build();
        assert_eq!(!game.offered_attacks().is_empty(), usable, "{text}");
    }
}

/// 名前のポケモン全員の、にげるためのエネルギー。
#[test]
fn a_stadium_makes_named_pokemon_retreat_for_less() {
    let text = "おたがいの「ふつう」全員のにげるためのエネルギーは、それぞれ1個ぶん少なくなる。";
    for (active, free) in [(PLAIN, true), (DARK, false)] {
        let you = side().active(active).bench(EX).stadium(CARD);
        let mut game = with_card(TrainerKind::Stadium, text, you, foe()).build();
        assert_eq!(game.offers(Choice::Retreat), free);
    }
}

/// 使うと番が終わる。
#[test]
fn a_supporter_attaches_and_ends_the_turn() {
    let text = "このカードを使ったなら、自分の番は終わる。自分の山札から「基本水エネルギー」を4枚まで選び、自分のポケモン1匹につける。そして山札を切る。";
    let you = side().active(PLAIN).deck([WATER, WATER, FIRE]);
    let picks = [Id(WATER), Id(WATER), Id(PLAIN)];
    let mut game = after_card(TrainerKind::Supporter, text, [you, foe()], &picks);
    assert_main(&mut game, OPPONENT);
    assert_eq!(energies(&game, YOU), 2);
}
