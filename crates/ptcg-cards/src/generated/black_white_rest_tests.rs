//! BW 期の残りの効果文（#342）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, CardTag, CardTags, Choice, CoinFace, CoinFace::Heads, CoinFace::Tails,
    DamageMark, DecisionKind, EnergyType, HandSign, PrizeCount, SpecialCondition, Stage,
    TrainerKind, Weakness, WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, DARK, FIGHTER, FIRE, GRASS, LIGHTNING, PLAIN, PSYCHIC, USER, WATER, assert_main,
    bench_counters, choose, count, foe, offered, plain_card, scenario, scenario_with, side, user,
};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, basic, trainer};

const HELPER: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const THIRD: CardId = CardId(42);

fn attacker(damage: u16, text: &str) -> Pokemon {
    let mut user = user();
    user.attacks.push(attack(Some((damage, None)), text));
    user
}

/// 特性 `text` を持つ [`HELPER`]。
fn gifted(text: &str) -> Pokemon {
    let mut helper = basic(HELPER.0, "たすける", 200);
    helper.abilities.push(ability(text));
    helper
}

fn tagged(mut pokemon: Pokemon, tags: &[CardTag]) -> Pokemon {
    pokemon.tags = CardTags::new(tags.iter().copied()).unwrap();
    pokemon
}

/// 対戦の判断が `player` のメインの行動になるまで、最初の選択肢を選ぶ。
fn settle(game: &mut Game, player: ptcg_engine::PlayerId) {
    while game.waiting() != (player, DecisionKind::MainAction) {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
}

fn active_counters(game: &mut Game, player: ptcg_engine::PlayerId) -> u16 {
    game.decision();
    game.damage_counters(player).0
}

// --- スタジアムの効果を受けないポケモンと、プレイヤーが受けるスタジアムの効果 ---

/// 公式 Q&A のルナトーン「しんげつ」とルミナスメイズの森。
#[test]
fn a_player_flips_again_by_a_stadium_their_pokemon_ignore() {
    const MAZE: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモンのワザでコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。";
    const MOON: &str = "自分の場に「ソルロック」がいるなら、はたらく。このポケモンがいるかぎり、自分のポケモン全員は、スタジアムの効果を受けない。";
    let extra = vec![
        CardData::Pokemon(gifted(MOON)),
        CardData::Pokemon(basic(OTHER.0, "ソルロック", 100)),
    ];
    let you = side()
        .active(USER)
        .bench(HELPER)
        .bench(OTHER)
        .deck([FIRE; 5])
        .stadium(CARD);
    let mut user = user();
    let more = "コインを1回投げオモテなら、50ダメージ追加。";
    let plus = Some(ptcg_engine::DamageMark::Plus);
    user.attacks.push(attack(Some((10, plus)), more));
    let maze = trainer(CARD.0, TrainerKind::Stadium, MAZE);
    let mut game = scenario_with(user, maze, extra, you, foe())
        .coins([Tails, Heads])
        .build();
    game.use_attack(0);
    game.yes();
    assert_main(&mut game, OPPONENT);
    assert_eq!(active_counters(&mut game, OPPONENT), 6);
}

// --- 「ポケモンEX」からワザのダメージや効果を受けない ---

const SAFEGUARD: &str = "このポケモンは、「ポケモンEX」からワザのダメージや効果を受けない。";
const OLD_EX: [CardTag; 2] = [CardTag::OldEx, CardTag::RuleBox];

/// 「ポケモンEX」だけを防ぐ。「ポケモンex」は防がない。
#[test]
fn old_ex_attacks_neither_damage_nor_affect_the_guarded() {
    for (tags, dealt, poisoned) in [
        (&OLD_EX[..], 0, false),
        (&[CardTag::Ex, CardTag::RuleBox], 3, true),
        (&[], 3, true),
    ] {
        let user = tagged(attacker(30, "相手のバトルポケモンをどくにする。"), tags);
        let guard = vec![CardData::Pokemon(gifted(SAFEGUARD))];
        let you = side().active(USER).deck([FIRE; 5]);
        let opponent = side().active(HELPER).deck([FIRE; 5]);
        let mut game = scenario_with(user, plain_card(), guard, you, opponent).build();
        game.use_attack(0);
        // ポケモンチェックで、どくのダメカンが 1 個のる。
        let counters = active_counters(&mut game, OPPONENT);
        assert_eq!(counters, dealt + u16::from(poisoned), "{tags:?}");
        let conditions = game.active(OPPONENT).conditions();
        assert_eq!(conditions.has(SpecialCondition::Poisoned), poisoned);
    }
}

/// 自分の「ポケモンEX」のワザも受けない。つけようとしたエネルギーはトラッシュする（公式 Q&A のスイクンと
/// ライボルトEX「ターボボルト」）。
#[test]
fn old_ex_attacks_do_not_reach_the_guarded_on_the_own_bench() {
    const SPREAD: &str =
        "自分のベンチポケモン1匹にも、30ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    const CHARGE: &str = "自分のトラッシュから基本エネルギーを1枚選び、ベンチポケモンにつける。";
    for (tags, reached) in [(&OLD_EX[..], false), (&[], true)] {
        let mut user = tagged(attacker(30, SPREAD), tags);
        user.attacks.push(attack(None, CHARGE));
        let build = || {
            let guard = vec![CardData::Pokemon(gifted(SAFEGUARD))];
            let you = side().active(USER).bench(HELPER).deck([FIRE; 5]);
            let you = you.discard([FIRE]);
            scenario_with(user.clone(), plain_card(), guard, you, foe()).build()
        };
        let mut spread = build();
        spread.use_attack(0);
        settle(&mut spread, OPPONENT);
        assert_eq!(bench_counters(&spread, YOU, 0), 3 * u16::from(reached));

        let mut charge = build();
        charge.use_attack(1);
        settle(&mut charge, OPPONENT);
        let attached = charge.bench(YOU, 0).energies().len();
        assert_eq!(attached, usize::from(reached));
        assert_eq!(count(&charge, YOU, Zone::Discard), usize::from(!reached));
    }
}

/// トラッシュしなかったベンチポケモンは数えない（公式 Q&A のスイクンと、MサーナイトEX「ディスペアーレイ」）。
#[test]
fn a_guarded_pokemon_that_stays_adds_no_damage() {
    const DESPAIR: &str = "自分のベンチポケモンを好きなだけトラッシュし、トラッシュしたベンチポケモンの数×10ダメージを追加。";
    for (tags, chosen, dealt, left) in [
        (&OLD_EX[..], &[HELPER][..], 11, 2),
        (&OLD_EX, &[HELPER, PLAIN], 12, 1),
        (&OLD_EX, &[PLAIN], 12, 1),
        (&[], &[HELPER], 12, 1),
        (&[], &[HELPER, PLAIN], 13, 0),
    ] {
        let mut user = tagged(user(), tags);
        let plus = Some(DamageMark::Plus);
        user.attacks.push(attack(Some((110, plus)), DESPAIR));
        let guard = vec![CardData::Pokemon(gifted(SAFEGUARD))];
        let you = side().active(USER).bench(HELPER).bench(PLAIN);
        let mut game = scenario_with(user, plain_card(), guard, you.deck([FIRE; 5]), foe()).build();
        game.use_attack(0);
        for &pokemon in chosen {
            choose(&mut game, pokemon);
        }
        if game.waiting().0 == YOU {
            game.done();
        }
        settle(&mut game, OPPONENT);
        assert_eq!(
            active_counters(&mut game, OPPONENT),
            dealt,
            "{tags:?} {chosen:?}"
        );
        assert_eq!(
            game.state().zones(YOU).bench().iter().count(),
            left,
            "{tags:?} {chosen:?}"
        );
    }
}

/// 動かなかったエネルギーは数えない。トラッシュできないことは、公式 Q&A のスイクンとバクーダEX「ばくふんしゃ」。
#[test]
fn energies_that_stay_on_the_guarded_are_not_counted() {
    for (text, energy, unit, away) in [
        (
            "自分の場のポケモンについている炎エネルギーを好きなだけトラッシュし、トラッシュした枚数×50ダメージ。",
            FIRE,
            5,
            Zone::Discard,
        ),
        (
            "自分の場のポケモンについている炎エネルギーを好きなだけトラッシュし、その枚数×50ダメージ。",
            FIRE,
            5,
            Zone::Discard,
        ),
        (
            "自分の場のポケモンについている炎エネルギーを好きなだけロストゾーンに置き、その枚数×50ダメージ。",
            FIRE,
            5,
            Zone::LostZone,
        ),
        (
            "自分の場のポケモンについている水エネルギーを好きなだけ山札にもどし、その枚数×60ダメージ。その場合、山札を切る。",
            WATER,
            6,
            Zone::Deck,
        ),
    ] {
        // `own` は、このポケモンについているエネルギーを選ぶ枚数。残りは守られたポケモンのもの。
        for (tags, own, moved) in [
            (&OLD_EX[..], 0, 0),
            (&OLD_EX, 1, 1),
            (&[], 0, 1),
            (&[], 1, 2),
        ] {
            let mut user = tagged(user(), tags);
            let times = Some(DamageMark::Times);
            user.attacks.push(attack(Some((unit * 10, times)), text));
            let guard = vec![CardData::Pokemon(gifted(SAFEGUARD))];
            let you = side()
                .active(pokemon(USER).energies([energy; 2]))
                .bench(pokemon(HELPER).energies([energy]))
                .deck([FIRE; 5]);
            let mut game = scenario_with(user, plain_card(), guard, you, foe()).build();
            let before = count(&game, YOU, away);
            let guarded = game.bench(YOU, 0).energies()[0];
            let held = game.active(YOU).energies()[0];
            game.use_attack(0);
            game.choose(guarded);
            if own == 1 {
                game.choose(held);
            }
            game.done();
            settle(&mut game, OPPONENT);
            let dealt = active_counters(&mut game, OPPONENT);
            assert_eq!(dealt, unit * moved, "{text} {tags:?} {own}");
            let gone = count(&game, YOU, away) - before;
            assert_eq!(gone, usize::from(moved), "{text} {tags:?} {own}");
            let left = usize::from(!tags.is_empty());
            assert_eq!(game.bench(YOU, 0).energies().len(), left);
        }
    }
}

/// つけ替えられなかったエネルギーも数えない。
#[test]
fn energies_that_cannot_be_taken_from_the_guarded_are_not_counted() {
    const GATHER: &str = "自分のベンチポケモンについている雷エネルギーを好きなだけ、このポケモンにつけ替え、その枚数×20ダメージ。";
    for (tags, taken) in [(&OLD_EX[..], 0), (&[], 1)] {
        let mut user = tagged(user(), tags);
        let times = Some(DamageMark::Times);
        user.attacks.push(attack(Some((20, times)), GATHER));
        let guard = vec![CardData::Pokemon(gifted(SAFEGUARD))];
        let you = side().active(USER).deck([FIRE; 5]);
        let you = you.bench(pokemon(HELPER).energies([LIGHTNING]));
        let mut game = scenario_with(user, plain_card(), guard, you, foe()).build();
        let energy = game.bench(YOU, 0).energies()[0];
        game.use_attack(0);
        game.choose(energy);
        settle(&mut game, OPPONENT);
        assert_eq!(active_counters(&mut game, OPPONENT), 2 * taken);
        assert_eq!(game.active(YOU).energies().len(), usize::from(taken));
    }
}

// --- サイドを多くとる ---

/// 「ポケモンEX」なら 3 枚になる（公式 Q&A のルギアEX「オーバーフロー」）。
#[test]
fn one_more_prize_is_taken_for_a_knock_out_by_damage() {
    const OVERFLOW: &str = "このポケモンがワザのダメージで、相手のポケモンをきぜつさせたなら、自分がサイドをとるとき、さらにサイドを1枚とる。";
    for (tags, taken) in [(&[][..], 2), (&OLD_EX, 3)] {
        let mut user = attacker(100, "");
        user.abilities.push(ability(OVERFLOW));
        let mut target = tagged(basic(HELPER.0, "たおれる", 100), tags);
        target.prizes = PrizeCount(if tags.is_empty() { 1 } else { 2 });
        let you = side().active(USER).deck([FIRE; 5]).prizes([FIRE; 6]);
        let opponent = side().active(HELPER).bench(PLAIN).deck([FIRE; 5]);
        let extra = vec![CardData::Pokemon(target)];
        let mut game = scenario_with(user, plain_card(), extra, you, opponent).build();
        game.use_attack(0);
        settle(&mut game, OPPONENT);
        assert_eq!(count(&game, YOU, Zone::Hand), taken, "{tags:?}");
    }
}

// --- トラッシュからベンチに出る ---

/// タイプの数だけ必ずつける（公式 Q&A のホウオウEX「ふしちょう」）。
#[effect_test(
    "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。コインを1回投げオモテなら、自分のトラッシュから、それぞれちがうタイプの基本エネルギー3枚を、このカードにつけてベンチに出す。"
)]
fn a_discarded_pokemon_enters_the_bench_with_energies_of_different_types() {
    const REBIRTH: &str = "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。コインを1回投げオモテなら、自分のトラッシュから、それぞれちがうタイプの基本エネルギー3枚を、このカードにつけてベンチに出す。";
    let build = |energies: &[CardId], bench: usize, face: CoinFace| {
        let trash = [HELPER].into_iter().chain(energies.iter().copied());
        let mut you = side().active(PLAIN).deck([FIRE; 5]).discard(trash);
        for _ in 0..bench {
            you = you.bench(PLAIN);
        }
        let extra = vec![CardData::Pokemon(gifted(REBIRTH))];
        scenario_with(user(), plain_card(), extra, you, foe())
            .coins([face])
            .build()
    };
    let in_discard = |game: &Game| {
        let mut cards = game.state().zones(YOU).discard().iter().copied();
        Choice::UseAbility {
            pokemon: cards.find(|&card| game.id_of(card) == HELPER).unwrap(),
            ability: AbilityIndex(0),
        }
    };
    for (energies, attached) in [
        (&[FIRE, FIRE, GRASS, WATER][..], 3),
        (&[FIRE, FIRE, GRASS], 2),
        (&[], 0),
    ] {
        let mut game = build(energies, 0, Heads);
        let rebirth = in_discard(&game);
        game.apply(rebirth);
        while game.waiting() != (YOU, DecisionKind::MainAction) {
            // もう選べる数だけ選ぶまで、終えられない。
            assert!(!game.offers(Choice::Done));
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        let revived = game.bench(YOU, 0);
        assert_eq!(game.id_of(revived.card()), HELPER);
        let mut held: Vec<CardId> = revived.energies().iter().map(|&c| game.id_of(c)).collect();
        held.sort();
        held.dedup();
        assert_eq!(held.len(), attached, "{energies:?}");
        assert_eq!(revived.energies().len(), attached, "{energies:?}");
    }

    // ウラなら何も起きず、その番はもう使えない。
    let mut missed = build(&[FIRE, GRASS, WATER], 0, Tails);
    let rebirth = in_discard(&missed);
    missed.apply(rebirth);
    assert_main(&mut missed, YOU);
    assert_eq!(count(&missed, YOU, Zone::Discard), 4);
    assert!(!missed.offers(rebirth));

    let mut full = build(&[FIRE], 5, Heads);
    let rebirth = in_discard(&full);
    assert!(!full.offers(rebirth));
}

/// 使ったカードがトラッシュを離れてもどれば、同じ番にまた使える（公式 Q&A のタマタマ「ぞうしょく」と
/// ハイパーボール）。
#[test]
fn a_card_that_returns_to_the_discard_uses_its_ability_again() {
    const REBIRTH: &str = "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。コインを1回投げオモテなら、自分のトラッシュから、それぞれちがうタイプの基本エネルギー3枚を、このカードにつけてベンチに出す。";
    const TAKE: &str =
        "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。";
    const THROW: &str = "自分の手札をすべてトラッシュし、山札を7枚引く。";
    let extra = vec![
        CardData::Pokemon(gifted(REBIRTH)),
        trainer(OTHER.0, TrainerKind::Supporter, THROW),
    ];
    let you = side()
        .active(PLAIN)
        .hand([CARD, OTHER])
        .deck([FIRE; 9])
        .discard([HELPER]);
    let take = trainer(CARD.0, TrainerKind::Item, TAKE);
    let mut game = scenario_with(user(), take, extra, you, foe())
        .coins([Tails, Heads])
        .build();
    let rebirth = Choice::UseAbility {
        pokemon: game.state().zones(YOU).discard()[0],
        ability: AbilityIndex(0),
    };
    game.apply(rebirth);
    assert_main(&mut game, YOU);
    assert!(!game.offers(rebirth));
    game.play(CARD);
    choose(&mut game, HELPER);
    settle(&mut game, YOU);
    game.play(OTHER);
    assert_main(&mut game, YOU);
    game.apply(rebirth);
    settle(&mut game, YOU);
    let revived = game.bench(YOU, 0).card();
    assert_eq!(game.id_of(revived), HELPER);
}

// --- それぞれちがうタイプの進化ポケモン ---

/// 同じタイプは選べない（公式 Q&A のイーブイ「しんかのきざし」）。
#[effect_test(
    "「イーブイ」から進化する、それぞれちがうタイプのポケモンを、自分の山札から3枚選び、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn evolutions_of_different_types_are_searched() {
    const SIGNS: &str = "「イーブイ」から進化する、それぞれちがうタイプのポケモンを、自分の山札から3枚選び、相手に見せてから、手札に加える。そして山札を切る。";
    const EEVEE: CardId = CardId(43);
    let evolution = |id: CardId, name: &str, from: &str, pokemon_type| {
        let mut evolved = basic(id.0, name, 100);
        evolved.stage = Stage::Stage1;
        evolved.evolves_from = Some(from.to_owned());
        evolved.pokemon_type = pokemon_type;
        CardData::Pokemon(evolved)
    };
    let extra = vec![
        evolution(HELPER, "シャワーズ", "イーブイ", EnergyType::Water),
        evolution(OTHER, "グレイシア", "イーブイ", EnergyType::Water),
        evolution(THIRD, "ブースター", "イーブイ", EnergyType::Fire),
        CardData::Pokemon(basic(EEVEE.0, "イーブイ", 60)),
    ];
    let mut user = user();
    user.attacks.push(attack(None, SIGNS));
    let deck = [
        HELPER,
        OTHER,
        THIRD,
        super::more_tests::EVOLVED,
        EEVEE,
        FIRE,
    ];
    let you = side().active(USER).deck(deck);
    let mut game = scenario_with(user, plain_card(), extra, you, foe()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [HELPER, OTHER, THIRD]);
    choose(&mut game, OTHER);
    assert_eq!(offered(&mut game), [THIRD]);
    choose(&mut game, THIRD);
    settle(&mut game, OPPONENT);
    let mut hand = game.ids(YOU, Zone::Hand);
    hand.sort();
    assert_eq!(hand, [OTHER, THIRD]);
}

// --- コインで減るダメージ ---

const HARD_ROCK: &str = "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンが受けるダメージは「-50」される。";

/// 弱点を計算したあとで減らし、0 より小さくはならない（公式 Q&A のアバゴーラ「ハードロック」）。
#[effect_test(
    "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンが受けるダメージは「-50」される。"
)]
fn heads_reduce_the_damage_after_weakness() {
    for (base, face, dealt) in [(30, Heads, 1), (30, Tails, 6), (20, Heads, 0)] {
        let mut guard = gifted(HARD_ROCK);
        guard.weakness = Some(Weakness {
            energy_type: EnergyType::Grass,
            modifier: WeaknessModifier::Times(2),
        });
        let mut user = attacker(base, "相手のバトルポケモンをどくにする。");
        user.pokemon_type = EnergyType::Grass;
        let you = side().active(USER).deck([FIRE; 5]);
        let opponent = side().active(HELPER).deck([FIRE; 5]);
        let extra = vec![CardData::Pokemon(guard)];
        let mut game = scenario_with(user, plain_card(), extra, you, opponent)
            .coins([face])
            .build();
        game.use_attack(0);
        // ダメージを受けなくても、ワザの効果は受ける。どくのダメカンが 1 個のる。
        assert_eq!(active_counters(&mut game, OPPONENT), dealt + 1);
        assert_eq!(game.coins_left(), 0);
    }
}

/// 自分のポケモンのワザのダメージでも投げる（公式 Q&A のランドロス「ガイアハンマー」）。同時に受けるポケモンは、
/// それぞれ投げる。
#[test]
fn each_guarded_pokemon_flips_for_the_own_attack() {
    const QUAKE: &str =
        "自分のベンチポケモン全員にも、それぞれ30ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = side()
        .active(USER)
        .bench(HELPER)
        .bench(HELPER)
        .deck([FIRE; 5]);
    let extra = vec![CardData::Pokemon(gifted(HARD_ROCK))];
    let mut game = scenario_with(attacker(10, QUAKE), plain_card(), extra, you, foe())
        .coins([Heads, Tails])
        .build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    let mut counters = [0, 1].map(|index| bench_counters(&game, YOU, index));
    counters.sort_unstable();
    assert_eq!(counters, [0, 3]);
}

// --- 「プラズマ団」のポケモンになる ---

const BADGE: &str = "このカードをつけているポケモンは、「プラズマ団」のポケモンになる。";

/// [`BADGE`] をつけた相手のバトルポケモンと、つけていない場面で、ワザ `text` を使う。
fn against_badge(user: &Pokemon, badge: bool) -> Game {
    let mut target = pokemon(FIGHTER);
    if badge {
        target = target.tools([CARD]);
    }
    let you = side().active(USER).deck([FIRE; 5]);
    let opponent = side().active(target).deck([FIRE; 5]);
    let tool = trainer(CARD.0, TrainerKind::Tool, BADGE);
    let mut game = scenario(user.clone(), tool, you, opponent).build();
    game.use_attack(0);
    game
}

/// 相手の「プラズマ団」のポケモンへの条件。
#[test]
fn a_tool_makes_the_target_a_plasma_pokemon() {
    let text = "相手のバトルポケモンが「プラズマ団」のポケモンなら、40ダメージを追加。";
    let mut user = user();
    let plus = Some(ptcg_engine::DamageMark::Plus);
    user.attacks.push(attack(Some((20, plus)), text));
    for (badge, dealt) in [(true, 6), (false, 2)] {
        let mut game = against_badge(&user, badge);
        assert_eq!(active_counters(&mut game, OPPONENT), dealt);
    }
}

/// 「プラズマ団」のポケモンが受ける継続効果と、つける先の指定。もう「プラズマ団」のポケモンなら、何も変わらない
/// （公式 Q&A のフワライド）。
#[test]
fn a_plasma_pokemon_by_a_tool_receives_the_effects_for_the_team() {
    let hp = "このポケモンがいるかぎり、自分の「プラズマ団」のポケモン全員の最大HPは、それぞれ「20」大きくなる。";
    let search =
        "自分のトラッシュからエネルギーを1枚選び、ベンチの「プラズマ団」のポケモンにつける。";
    let build = |printed: bool, badge: bool| {
        let tags = [CardTag::TeamPlasma];
        let target = tagged(
            basic(OTHER.0, "まと", 100),
            if printed { &tags } else { &[] },
        );
        let extra = vec![CardData::Pokemon(gifted(hp)), CardData::Pokemon(target)];
        let mut on_bench = pokemon(OTHER).counters(11);
        if badge {
            on_bench = on_bench.tools([CARD]);
        }
        let you = side()
            .active(USER)
            .bench(HELPER)
            .bench(on_bench)
            .discard([FIRE])
            .deck([FIRE; 5]);
        let mut user = user();
        user.attacks.push(attack(None, search));
        let tool = trainer(CARD.0, TrainerKind::Tool, BADGE);
        scenario_with(user, tool, extra, you, foe()).build()
    };
    for (printed, badge, joined) in [(false, true, true), (true, true, true), (true, false, true)] {
        let mut game = build(printed, badge);
        game.use_attack(0);
        settle(&mut game, OPPONENT);
        // 最大 HP が 120 なので、ダメカン 11 個でも残る。
        let target = game.bench(YOU, 1);
        assert_eq!(game.id_of(target.card()), OTHER);
        assert_eq!(target.energies().len(), usize::from(joined));
    }
}

/// 「「プラズマ団」のポケモンからワザのダメージを受けない」も働く（公式 Q&A の白銀の鏡）。
#[test]
fn an_attacker_with_the_tool_counts_as_a_plasma_pokemon() {
    let mirror = "このカードをつけているポケモン（「ポケモンEX」をのぞく）は、相手の「プラズマ団」のポケモンからワザのダメージや効果を受けない。";
    for (badge, dealt) in [(true, 0), (false, 3)] {
        let mut user = pokemon(USER);
        if badge {
            user = user.tools([CARD]);
        }
        let you = side().active(user).deck([FIRE; 5]);
        let opponent = side()
            .active(pokemon(FIGHTER).tools([HELPER]))
            .deck([FIRE; 5]);
        let tool = trainer(CARD.0, TrainerKind::Tool, BADGE);
        let extra = vec![trainer(HELPER.0, TrainerKind::Tool, mirror)];
        let mut game = scenario_with(attacker(30, ""), tool, extra, you, opponent).build();
        game.use_attack(0);
        assert_eq!(active_counters(&mut game, OPPONENT), dealt);
    }
}

// --- 今ある仕組みの組み合わせ ---

#[effect_test(
    "ジャンケンをして、勝ったプレイヤーは、自身の山札を3枚引く。負けたプレイヤーは、自身の山札を上から3枚トラッシュする。"
)]
fn the_winner_draws_and_the_loser_discards() {
    let text = "ジャンケンをして、勝ったプレイヤーは、自身の山札を3枚引く。負けたプレイヤーは、自身の山札を上から3枚トラッシュする。";
    for (theirs, winner, loser) in [
        (HandSign::Scissors, YOU, OPPONENT),
        (HandSign::Paper, OPPONENT, YOU),
    ] {
        let mut user = user();
        user.attacks.push(attack(None, text));
        let you = side().active(USER).deck([FIRE; 9]);
        let opponent = side().active(FIGHTER).deck([FIRE; 9]);
        let mut game = scenario(user, plain_card(), you, opponent).build();
        game.use_attack(0);
        game.apply(Choice::HandSign(HandSign::Rock));
        game.apply(Choice::HandSign(theirs));
        assert_main(&mut game, OPPONENT);
        // 相手は、番のはじめに 1 枚引く。
        let hand = |player| count(&game, player, Zone::Hand) - usize::from(player == OPPONENT);
        assert_eq!([hand(winner), hand(loser)], [3, 0]);
        let trash = |player| count(&game, player, Zone::Discard);
        assert_eq!([trash(winner), trash(loser)], [0, 3]);
    }
}

#[effect_test("このポケモンの残りHPが「50」以下なら、このワザのダメージは「50」になる。")]
fn a_weakened_user_deals_less() {
    let text = "このポケモンの残りHPが「50」以下なら、このワザのダメージは「50」になる。";
    for (counters, dealt) in [(14, 10), (15, 5)] {
        let you = side()
            .active(pokemon(USER).counters(counters))
            .deck([FIRE; 5]);
        let mut game = scenario(attacker(100, text), plain_card(), you, foe()).build();
        game.use_attack(0);
        assert_eq!(active_counters(&mut game, OPPONENT), dealt);
    }
}

/// 相手のタイプのどれかと同じ基本エネルギー。
#[test]
fn a_basic_energy_of_the_targets_type_adds_damage() {
    let text = "相手のバトルポケモンのタイプと同じタイプの基本エネルギーが、このポケモンについているなら、40ダメージを追加。";
    let mut user = user();
    let plus = Some(ptcg_engine::DamageMark::Plus);
    user.attacks.push(attack(Some((50, plus)), text));
    let psychic = super::more_tests::PSYCHIC_ENERGY;
    for (energy, dealt) in [(psychic, 9), (FIRE, 5)] {
        let you = side()
            .active(pokemon(USER).energies([energy]))
            .deck([FIRE; 5]);
        let opponent = side().active(PSYCHIC).deck([FIRE; 5]);
        let mut game = scenario(user.clone(), plain_card(), you, opponent.clone()).build();
        game.use_attack(0);
        assert_eq!(active_counters(&mut game, OPPONENT), dealt, "{energy:?}");
    }
}

/// サイドの残りが 6・4・2 枚のときだけ使えない。
#[test]
fn an_even_number_of_prizes_stops_the_attack() {
    let text = "自分のサイドの残り枚数が6枚・4枚・2枚のとき、このポケモンはワザを使えない。";
    for prizes in 1..=6 {
        let mut user = attacker(30, "");
        user.abilities.push(ability(text));
        let you = Side::new()
            .active(USER)
            .deck([FIRE; 5])
            .prizes(vec![FIRE; prizes]);
        let mut game = scenario(user, plain_card(), you, foe()).build();
        let usable = !game.offered_attacks().is_empty();
        assert_eq!(usable, prizes % 2 == 1, "{prizes}");
    }
}

/// 特殊状態が 2 つでも、増えるのは 1 回だけ。
#[test]
fn any_special_condition_adds_damage_once() {
    let text = "このポケモンが特殊状態なら、このポケモンが使うワザのダメージは「+40」される。";
    let conditions = [SpecialCondition::Poisoned, SpecialCondition::Burned];
    for (ill, dealt) in [(0, 2), (1, 6), (2, 6)] {
        let mut user = attacker(20, "");
        user.abilities.push(ability(text));
        let mut active = pokemon(USER);
        for &condition in &conditions[..ill] {
            active = active.condition(condition);
        }
        let you = side().active(active).deck([FIRE; 5]);
        let mut game = scenario(user, plain_card(), you, foe()).build();
        game.use_attack(0);
        assert_eq!(active_counters(&mut game, OPPONENT), dealt, "{ill}");
    }
}

/// ベンチポケモンにも弱点を計算する。
#[test]
fn weakness_counts_on_the_bench() {
    let text = "相手のポケモンを1匹選び、40ダメージ。このワザのダメージは、ベンチポケモンに与えても弱点・抵抗力の計算をする。";
    let mut weak = basic(HELPER.0, "よわい", 200);
    weak.weakness = Some(Weakness {
        energy_type: EnergyType::Psychic,
        modifier: WeaknessModifier::Times(2),
    });
    let mut user = user();
    user.pokemon_type = EnergyType::Psychic;
    user.attacks.push(attack(None, text));
    let you = side().active(USER).deck([FIRE; 5]);
    let opponent = side().active(DARK).bench(HELPER).deck([FIRE; 5]);
    let extra = vec![CardData::Pokemon(weak)];
    let mut game = scenario_with(user, plain_card(), extra, you, opponent).build();
    game.use_attack(0);
    let target = game.bench(OPPONENT, 0).card();
    game.choose(target);
    assert_main(&mut game, OPPONENT);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 8);
}

// --- 相手のバトルポケモンと同じタイプ、おたがいのワザ、エネルギーをつけるたび ---

/// 2 つのタイプを持つバトルポケモンなら、どちらかを持つポケモン全員（公式 Q&A のオーベム「シンクロノイズ」）。
/// 弱点は計算しない。
#[test]
fn benched_pokemon_of_the_actives_types_take_damage() {
    const TEXT: &str = "相手のバトルポケモンと同じタイプの、相手のベンチポケモン全員にも、それぞれ20ダメージ。［ベンチへのダメージは弱点・抵抗力の計算をしない。］";
    let of_type = |id: CardId, energy_type| {
        let mut pokemon = basic(id.0, &format!("ポケモン{}", id.0), 200);
        pokemon.pokemon_type = energy_type;
        pokemon.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        CardData::Pokemon(pokemon)
    };
    let extra = vec![
        of_type(HELPER, EnergyType::Water),
        of_type(OTHER, EnergyType::Psychic),
        of_type(THIRD, EnergyType::Water),
    ];
    let opponent = side()
        .active(HELPER)
        .bench(OTHER)
        .bench(THIRD)
        .deck([FIRE; 5]);
    let you = side().active(USER).deck([FIRE; 5]);
    let mut user = attacker(20, TEXT);
    user.pokemon_type = EnergyType::Grass;
    let mut game = scenario_with(user, plain_card(), extra, you, opponent).build();
    game.use_attack(0);
    assert_eq!(active_counters(&mut game, OPPONENT), 2);
    let bench = [0, 1].map(|index| bench_counters(&game, OPPONENT, index));
    assert_eq!(bench, [0, 2]);
}

/// 相手のバトルポケモンのワザも、自分のベンチポケモンのワザも使える。
#[effect_test(
    "このポケモンは、おたがいのポケモンが持つワザをすべて使える。[ワザを使うためのエネルギーは必要。]"
)]
fn the_attacks_of_every_pokemon_are_usable() {
    const TEXT: &str = "このポケモンは、おたがいのポケモンが持つワザをすべて使える。[ワザを使うためのエネルギーは必要。]";
    let with_attack = |id: CardId, damage, cost: &[EnergyType]| {
        let mut pokemon = basic(id.0, &format!("ポケモン{}", id.0), 200);
        let mut printed = attack(Some((damage, None)), "");
        printed.cost = cost.to_vec();
        pokemon.attacks.push(printed);
        CardData::Pokemon(pokemon)
    };
    let extra = vec![
        with_attack(HELPER, 30, &[]),
        with_attack(OTHER, 70, &[]),
        with_attack(THIRD, 90, &[EnergyType::Fire]),
    ];
    let mut user = user();
    user.abilities.push(ability(TEXT));
    let opponent = side().active(OTHER).bench(THIRD).deck([FIRE; 5]);
    let you = side().active(USER).bench(HELPER).deck([FIRE; 5]);
    let mut game = scenario_with(user, plain_card(), extra, you, opponent).build();
    let mine = game.bench(YOU, 0).card();
    let theirs = game.active(OPPONENT).card();
    let costly = game.bench(OPPONENT, 0).card();
    let use_of = |card| Choice::AttackOf {
        card,
        attack: ptcg_engine::AttackIndex(0),
    };
    assert!(game.offers(use_of(mine)));
    assert!(!game.offers(use_of(costly)));
    game.apply(use_of(theirs));
    assert_eq!(active_counters(&mut game, OPPONENT), 7);
}

/// どちらのプレイヤーがつけても、「プラズマ団」でないポケモンにだけのせる。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをポケモン（「プラズマ団」のポケモンをのぞく）につけるたび、そのポケモンにダメカンを2個のせる。"
)]
fn attaching_energy_in_the_cold_city_hurts() {
    const TEXT: &str = "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをポケモン（「プラズマ団」のポケモンをのぞく）につけるたび、そのポケモンにダメカンを2個のせる。";
    let plasma = tagged(basic(HELPER.0, "だんいん", 200), &[CardTag::TeamPlasma]);
    let game = || {
        let you = side()
            .active(USER)
            .bench(HELPER)
            .hand([FIRE])
            .deck([FIRE; 5])
            .stadium(CARD);
        let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
        let extra = vec![CardData::Pokemon(plasma.clone())];
        scenario_with(user(), card, extra, you, foe().hand([FIRE])).build()
    };
    let attach = |game: &mut Game, player, target| {
        let energy = game.in_hand(player, FIRE);
        game.apply(Choice::Attach { energy, to: target });
    };
    let mut others = game();
    let target = others.active(YOU).card();
    attach(&mut others, YOU, target);
    assert_eq!(active_counters(&mut others, YOU), 2);
    others.end_turn();
    let target = others.active(OPPONENT).card();
    attach(&mut others, OPPONENT, target);
    assert_eq!(active_counters(&mut others, OPPONENT), 2);

    let mut exempt = game();
    let target = exempt.bench(YOU, 0).card();
    attach(&mut exempt, YOU, target);
    exempt.decision();
    assert_eq!(bench_counters(&exempt, YOU, 0), 0);
}
