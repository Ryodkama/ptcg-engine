//! 次に投げるコインの結果を選ぶ効果（「イツキ」、#344）が、対戦で働くことのテスト。根拠は公式 Q&A のイツキ。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, Choice, CoinFace, CoinFace::Heads, CoinFace::Tails, DamageMark, DecisionKind,
    EffectPrompt, PlayerId, SpecialCondition, TrainerKind, Zone,
};

use super::more_tests::{
    CARD, FIGHTER, FIRE, USER, ability_of, assert_main, choose, count, scenario_with,
};
use super::xy_mechanism_tests::{attacker, counters, gifted, mine, named, theirs};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, trainer};

const EXTRA: CardId = CardId(40);
const HAMMER: CardId = CardId(41);
const GOODRA: CardId = CardId(42);
const WILL: &str = "この番、このカードを使ったあとに、ワザ・特性・トレーナーズの効果で自分が次に投げるコインは、最初の1回だけ、オモテかウラか選べる。";
const TRIPLE: &str = "コインを3回投げ、オモテの数×20ダメージ。";

/// コインを 3 回投げるワザを持つポケモン。
fn triple() -> Pokemon {
    let mut user = attacker(None, "");
    user.attacks[0] = attack(Some((20, Some(DamageMark::Times))), TRIPLE);
    user
}

fn start(user: Pokemon, extra: Vec<Pokemon>, you: Side, foe: Side) -> Scenario {
    let hammer = "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。";
    let mut extra: Vec<CardData> = extra.into_iter().map(CardData::Pokemon).collect();
    extra.push(trainer(HAMMER.0, TrainerKind::Item, hammer));
    // サポートは番に 1 枚なので、グッズとして使う。
    let card = trainer(CARD.0, TrainerKind::Item, WILL);
    scenario_with(
        user,
        card,
        extra,
        you.hand([CARD, CARD, HAMMER, HAMMER]),
        foe,
    )
}

fn asked(game: &mut Game) -> Option<PlayerId> {
    let (player, kind) = game.waiting();
    let prompt = EffectPrompt::CoinFace;
    matches!(kind, DecisionKind::EffectChoice { prompt: of, .. } if of == prompt).then_some(player)
}

/// コインの結果を選ぶ判断に、`face` で答える。
fn pick(game: &mut Game, face: CoinFace) {
    assert_eq!(asked(game), Some(YOU));
    let choices = [Choice::Option(0), Choice::Option(1)];
    assert_eq!(game.decision().choices(), choices);
    game.choose_option(u8::from(face == Tails));
}

/// 選べるのは最初の 1 回だけで、残りはふつうに投げる（ギロチンハッグ）。2 枚続けて使っても 1 回。
#[effect_test(
    "この番、このカードを使ったあとに、ワザ・特性・トレーナーズの効果で自分が次に投げるコインは、最初の1回だけ、オモテかウラか選べる。"
)]
fn only_the_first_coin_is_chosen() {
    for (face, damage) in [(Heads, 4), (Tails, 2)] {
        let foe = theirs().active(FIGHTER);
        let user = triple();
        let scenario = start(user, vec![], mine().active(USER), foe);
        let mut game = scenario.coins([Heads, Tails]).build();
        game.play(CARD);
        // もう受けているあいだは、使っても何も変わらない。
        let again = game.in_hand(YOU, CARD);
        assert!(!game.offers(Choice::Play { card: again }));
        game.use_attack(0);
        pick(&mut game, face);
        assert_eq!(counters(&mut game, OPPONENT), damage);
        assert_eq!(game.coins_left(), 0);
        assert_main(&mut game, OPPONENT);
    }
}

/// トレーナーズのコインでも選べる。使ったあとに、また使えば、また選べる（クラッシュハンマーとマチスの作戦）。
#[test]
fn a_chosen_coin_is_used_up() {
    let foe = theirs().active(pokemon(FIGHTER).energies([FIRE; 3]));
    let scenario = start(triple(), vec![], mine().active(USER), foe);
    let mut game = scenario.coins([Tails]).build();
    game.play(CARD);
    game.play(HAMMER);
    pick(&mut game, Heads);
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(game.active(OPPONENT).energies().len(), 2);
    let mut again = game.clone();
    again.play(CARD);
    again.play(HAMMER);
    assert_eq!(asked(&mut again), Some(YOU));
    // 使わなければ、2 枚目はふつうに投げる。
    game.play(HAMMER);
    assert_main(&mut game, YOU);
    assert_eq!(game.coins_left(), 0);
    assert_eq!(game.active(OPPONENT).energies().len(), 2);
}

/// こんらんのコインでは選べず、なくなりもしない。相手のワザで自分が投げるコイン（えんまく）では選べる。
#[test]
fn conditions_do_not_use_up_the_choice() {
    let smoke = "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。ウラならそのワザは失敗。";
    let mut smoker = named(EXTRA, "けむり");
    smoker.attacks = vec![attack(None, smoke)];
    let you = mine().active(pokemon(USER).condition(SpecialCondition::Confused));
    let user = triple();
    let scenario = start(user.clone(), vec![], you, theirs().active(FIGHTER));
    let mut game = scenario.coins([Heads, Tails, Tails]).build();
    game.play(CARD);
    game.use_attack(0);
    pick(&mut game, Heads);
    assert_eq!(counters(&mut game, OPPONENT), 2);
    assert_eq!(game.coins_left(), 0);

    let scenario = start(
        user,
        vec![smoker],
        mine().active(USER),
        theirs().active(EXTRA),
    );
    let mut game = scenario.coins([Tails; 3]).build();
    game.end_turn();
    game.use_attack(0);
    assert_main(&mut game, YOU);
    game.play(CARD);
    game.use_attack(0);
    pick(&mut game, Heads);
    // ワザのコインは、もう選べない。
    assert_eq!(counters(&mut game, OPPONENT), 0);
    assert_eq!(game.coins_left(), 0);
}

/// 相手が投げるコインと、次の相手の番に自分が投げるコイン（エルフーンGX「ふわふわコットン」）では選べない。
#[test]
fn the_choice_is_for_ones_own_coins_of_this_turn() {
    let cotton = "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。";
    let mut fluffy = gifted(cotton);
    fluffy.id = EXTRA;
    fluffy.name = "ふわふわ".to_owned();
    let user = attacker(Some(30), "");
    let (you, foe) = (mine().active(USER), theirs().active(EXTRA));
    let scenario = start(user.clone(), vec![fluffy.clone()], you, foe);
    let mut game = scenario.coins([Heads]).build();
    game.play(CARD);
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT).0, 0);

    let (you, foe) = (mine().active(EXTRA), theirs().active(FIGHTER));
    let mut game = start(user, vec![fluffy], you, foe).coins([Tails]).build();
    game.play(CARD);
    game.end_turn();
    game.use_attack(0);
    assert_main(&mut game, YOU);
    assert_eq!(game.damage_counters(YOU).0, 5);
}

/// 1 匹ずつ投げるコインでは、最初に投げるポケモンを選んでから、その結果を選ぶ（バンギラス「なぎたおす」）。
#[test]
fn the_first_pokemon_is_chosen_before_the_coin() {
    let sweep = "おたがいのベンチポケモン全員に、コインを1回ずつ投げ、オモテが出たポケモンに、それぞれ60ダメージ。このワザのダメージは、弱点・抵抗力を計算しない。";
    let foe = theirs().active(FIGHTER).bench(FIGHTER).bench(FIGHTER);
    let scenario = start(attacker(None, sweep), vec![], mine().active(USER), foe);
    let mut game = scenario.coins([Tails]).build();
    game.play(CARD);
    game.use_attack(0);
    let second = game.bench(OPPONENT, 1).card();
    while asked(&mut game).is_none() {
        let choices = game.decision().choices().to_vec();
        let wanted = Choice::Card(second);
        game.apply(if choices.contains(&wanted) {
            wanted
        } else {
            choices[0]
        });
    }
    pick(&mut game, Heads);
    assert_main(&mut game, OPPONENT);
    let hurt = [0, 1].map(|at| game.bench(OPPONENT, at).damage_counters().0);
    assert_eq!(hurt, [0, 6]);
}

/// 投げなおすと、選んだ結果もなくなり、もう選べない（ビクティニ「しょうりのほし」）。
#[test]
fn a_reflip_does_not_bring_the_choice_back() {
    let star = "自分の番に、自分のポケモンのワザでコインを投げたとき、1回使える。そのコインの結果をすべてなくし、はじめからコインを投げなおす。「ビクティニ」が何匹いても、「しょうりのほし」は自分の番に1回しか使えない。";
    let mut victini = named(EXTRA, "ビクティニ");
    victini.abilities.push(ability(star));
    victini.abilities[0].name = "しょうりのほし".to_owned();
    let you = mine().active(USER).bench(EXTRA);
    let scenario = start(triple(), vec![victini], you, theirs().active(FIGHTER));
    let coins = [Tails, Tails, Heads, Heads, Tails];
    let mut game = scenario.coins(coins).build();
    game.play(CARD);
    game.use_attack(0);
    pick(&mut game, Heads);
    let prompt = EffectPrompt::Reflip { heads: 1, tails: 2 };
    let kind = game.waiting().1;
    assert!(matches!(kind, DecisionKind::EffectChoice { prompt: of, .. } if of == prompt));
    game.yes();
    assert_eq!(counters(&mut game, OPPONENT), 4);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.coins_left(), 0);
}

/// すべてウラとしてあつかわれるコインでは、選んでもウラになる（カラマネロ「あまのじゃく」）。
#[test]
fn a_coin_that_is_always_tails_uses_up_the_choice() {
    let contrary = "このポケモンがバトル場にいるかぎり、相手の番に、相手が投げるコインは、すべてウラとしてあつかう。";
    let mut malamar = gifted(contrary);
    malamar.id = EXTRA;
    malamar.name = "あまのじゃく".to_owned();
    let foe = theirs().active(pokemon(EXTRA).energies([FIRE]));
    let you = mine().active(USER);
    let mut game = start(triple(), vec![malamar], you, foe).build();
    game.play(CARD);
    game.play(HAMMER);
    assert_main(&mut game, YOU);
    assert_eq!(game.active(OPPONENT).energies().len(), 1);
    // 使ったことになったので、また使える。
    let again = game.in_hand(YOU, CARD);
    assert!(game.offers(Choice::Play { card: again }));
    assert_eq!(count(&game, YOU, Zone::Discard), 2);
}

/// 自分の番にきぜつしたときの特性のコインも選べる（セレビィ「ときをかける」。効果文からの類推）。
#[test]
fn a_coin_of_a_fainting_pokemon_is_chosen() {
    let escape = "このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれず、このポケモンと、ついているすべてのカードを、自分の山札にもどす。そして山札を切る。";
    for (face, prizes, discarded) in [(Heads, 6, 1), (Tails, 5, 2)] {
        let mut celebi = gifted(escape);
        celebi.attacks = vec![attack(Some((50, None)), "このポケモンにも30ダメージ。")];
        let tired = (celebi.hp.0 - 10) / 10;
        let you = mine().active(pokemon(USER).counters(tired)).bench(FIGHTER);
        let mut game = start(celebi, vec![], you, theirs().active(FIGHTER)).build();
        game.play(CARD);
        game.use_attack(0);
        pick(&mut game, face);
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(count(&game, OPPONENT, Zone::Prizes), prizes);
        assert_eq!(count(&game, YOU, Zone::Discard), discarded);
    }
}

/// 手札から特殊エネルギーとしてつけるポケモンのコインも選べる（デンヂムシ「バッテリー」とヌメルゴン「ぬるぬるルーム」。
/// 効果文からの類推）。
#[test]
fn a_coin_before_attaching_a_battery_is_chosen() {
    let battery = "このカードが手札にあるなら、自分の番に1回使える。このカードを特殊エネルギーとして自分の「クワガノン（GXをふくむ）」につける。このカードは、ポケモンについているかぎり雷エネルギー2個ぶんとしてはたらく。";
    let room = "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、つける前にコインを1回投げる。ウラなら、そのエネルギーはつけたことにならず、トラッシュする。";
    for (face, attached) in [(Heads, 1), (Tails, 0)] {
        let vikavolt = named(EXTRA, "クワガノン");
        let mut goodra = named(GOODRA, "ぬめる");
        goodra.abilities.push(ability(room));
        let you = mine().active(EXTRA).hand([USER]);
        let foe = theirs().active(GOODRA);
        let mut game = start(gifted(battery), vec![vikavolt, goodra], you, foe).build();
        game.play(CARD);
        let card = game.in_hand(YOU, USER);
        game.apply(ability_of(card));
        choose(&mut game, EXTRA);
        pick(&mut game, face);
        assert_main(&mut game, YOU);
        assert_eq!(game.active(YOU).energies().len(), attached);
        assert_eq!(count(&game, YOU, Zone::Discard), 2 - attached);
    }
}
