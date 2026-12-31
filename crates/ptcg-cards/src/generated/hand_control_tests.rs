//! 相手の手札のサポートを相手に使わせ、選ぶのは自分のワザ（スリーパー「ハンドコントロール」、#364）のテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Checked, Game, OPPONENT, Side, YOU, check_information_set, pokemon};
use ptcg_engine::{
    CardId, Choice, CoinFace, DecisionKind, EffectPrompt, GameRng, GameState, HandSign, PlayerId,
    StepResult, TrainerKind, Zone,
};

use super::more_tests::{
    CARD, EVOLVED, FIGHTER, FIRE, GRASS, ITEM, PLAIN, PSYCHIC, USER, WATER, active, assert_main,
    choose, count, offered, scenario_with,
};
use super::xy_mechanism_tests::{attacker, counters, mine, named, theirs};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, trainer};

const EXTRA: CardId = CardId(40);

const HAND_CONTROL: &str = "相手の手札を見る。のぞむなら、その中からサポートを1枚選んでよい。その場合、そのサポートを相手プレイヤーに使わせる。ただし、そのサポートの効果で選ぶカードやポケモンなどは、このワザを使ったプレイヤーが決める。（使ったサポートはトラッシュする。）";
const HAU: &str = "自分の山札を3枚引く。";

/// 相手の手札に `text` のサポートがある、自分の番。
fn scene_with(text: &str, extra: Vec<CardData>, you: Side, foe: Side) -> Game {
    let supporter = trainer(CARD.0, TrainerKind::Supporter, text);
    scenario_with(attacker(None, HAND_CONTROL), supporter, extra, you, foe).build()
}

fn scene(text: &str, you: Side, foe: Side) -> Game {
    scene_with(text, Vec::new(), you, foe)
}

fn me() -> Side {
    mine().active(USER)
}

fn foe(hand: impl IntoIterator<Item = CardId>) -> Side {
    let hand: Vec<CardId> = [CARD].into_iter().chain(hand).collect();
    theirs().active(FIGHTER).hand(hand)
}

/// 山札が `deck`、サイドが `prizes` の相手。
fn bare(hand: impl IntoIterator<Item = CardId>, deck: &[CardId], prizes: &[CardId]) -> Side {
    let hand: Vec<CardId> = [CARD].into_iter().chain(hand).collect();
    let side = Side::new().active(FIGHTER).hand(hand);
    side.deck(deck.to_vec()).prizes(prizes.to_vec())
}

/// 保存して戻しても、どちらから見て作り直しても、同じ場面になる。
fn assert_consistent(game: &Game) {
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, game.catalog()).unwrap(), state);
    for viewer in [YOU, OPPONENT] {
        let theirs = state.cards().iter().filter(|card| card.owner() != viewer);
        let deck: Vec<CardId> = theirs.map(|card| card.id()).collect();
        let mut rng = GameRng::from_seed([7; 32]);
        let checked = check_information_set(state, viewer, &deck, &mut rng);
        assert_eq!(checked, Checked::Ok, "{viewer:?}");
    }
}

/// 「ハンドコントロール」で、相手の [`CARD`] を使わせる。
fn control(game: &mut Game) {
    game.use_attack(0);
    assert_eq!(offered(game), [CARD]);
    choose(game, CARD);
    game.decision();
    assert_consistent(game);
}

/// `text` のサポートを選べるか。
fn usable(game: &mut Game) -> bool {
    game.use_attack(0);
    // 選べなければ番が終わる。相手の山札が無ければ、対戦も終わる。
    let StepResult::Decision(decision) = game.step() else {
        return false;
    };
    decision.kind() != DecisionKind::MainAction && offered(game) == [CARD]
}

fn assert_chooser(game: &mut Game, player: PlayerId) {
    assert_eq!(game.waiting().0, player);
    assert_consistent(game);
}

/// `viewer` に分かっている、`owner` の手札。
fn known_hand(game: &Game, viewer: PlayerId, owner: PlayerId) -> Vec<CardId> {
    let seen = game.state().observe(viewer);
    let mut ids: Vec<CardId> = seen
        .player(owner)
        .hand()
        .known()
        .iter()
        .map(|c| c.id())
        .collect();
    ids.sort_unstable();
    ids
}

/// 選ばずに終わると、ワザだけで番が終わる。使ったサポートは、番に使う 1 枚に数えない（類推）。
#[effect_test(
    "相手の手札を見る。のぞむなら、その中からサポートを1枚選んでよい。その場合、そのサポートを相手プレイヤーに使わせる。ただし、そのサポートの効果で選ぶカードやポケモンなどは、このワザを使ったプレイヤーが決める。（使ったサポートはトラッシュする。）"
)]
fn the_opponent_draws_with_the_supporter() {
    for uses in [true, false] {
        let mut game = scene(HAU, me(), bare([CARD, GRASS], &[WATER; 9], &[FIRE; 6]));
        game.use_attack(0);
        assert_eq!(offered(&mut game), [CARD]);
        assert_consistent(&game);
        if uses {
            choose(&mut game, CARD);
        } else {
            game.done();
        }
        assert_main(&mut game, OPPONENT);
        assert_consistent(&game);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), usize::from(uses));
        let hand = count(&game, OPPONENT, Zone::Hand);
        assert_eq!(hand, if uses { 6 } else { 4 });
        // 引いたカードは、番のはじめのものも含めて見えない（公式 Q&A のハウ）。
        let known = known_hand(&game, YOU, OPPONENT);
        assert!(!known.contains(&WATER), "{known:?}");
        let card = game.in_hand(OPPONENT, CARD);
        assert!(game.offers(Choice::Play { card }));
    }
}

/// 山札が無ければ、説明文の指示にしたがえない（公式 Q&A のハウ）。
#[test]
fn an_unusable_supporter_is_not_offered() {
    assert!(usable(&mut scene(HAU, me(), foe([]))));
    assert!(!usable(&mut scene(HAU, me(), bare([], &[], &[FIRE; 6]))));

    // 使えるかは、相手から見て決める（公式 Q&A のエリートトレーナー）。
    let text = "このカードは、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いときにしか使えない。\nおたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。その後、自分は6枚、相手は3枚、山札を引く。";
    for (own, theirs, expected) in [(6, 3, false), (3, 6, true)] {
        let you = Side::new().active(USER).deck([FIRE; 9]);
        let you = you.prizes(vec![FIRE; own]);
        let mut game = scene(text, you, bare([], &[FIRE; 9], &vec![FIRE; theirs]));
        assert_eq!(usable(&mut game), expected);
    }

    // コストを払えない。使うカードは、コストに数えない。
    let text = "このカードは、自分の手札を2枚トラッシュしなければ使えない。\n自分の山札を4枚引く。";
    assert!(!usable(&mut scene(text, me(), foe([GRASS]))));
    assert!(usable(&mut scene(text, me(), foe([GRASS; 2]))));
}

/// 相手の番の「前の相手の番」は記録が無いので、使えないとする。
#[test]
fn a_supporter_asking_for_the_last_turn_is_not_offered() {
    let text = "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。\n自分のトラッシュから基本エネルギーを1枚選び、自分のポケモンにつける。その後、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。";
    let hurt = pokemon(PLAIN).counters(9);
    let foe = foe([]).bench(hurt).discard([FIRE]);
    let mut game = scene(text, me().bench(PLAIN), foe);
    game.end_turn();
    let hurt = game.bench(OPPONENT, 0).card();
    game.place_damage_counters(hurt, 1);
    game.decision();
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    game.end_turn();
    assert!(!usable(&mut game));
}

/// 手札から使うことを止める効果（公式 Q&A のバイバニラ「ゾクゾクブレス」）。コインを投げさせる効果は働かない
/// （モルフォン「めまいのかぜ」）。
#[test]
fn effects_on_playing_trainers() {
    let shiver = "次の自分の番の終わりまで、おたがいのプレイヤーは、手札からサポートを出して使えずスタジアムも出せない。";
    let dizzy = "次の相手の番、相手は手札からトレーナーズを出して使うとき、コインを1回投げる。ウラなら、そのカードの効果は使えず、そのカードをトラッシュする。";
    for (text, expected) in [(shiver, false), (dizzy, true)] {
        let mut wind = named(EXTRA, "かぜ");
        wind.attacks[0] = attack(None, text);
        let theirs = theirs().active(EXTRA).hand([CARD]);
        let mut game = scene_with(HAU, vec![CardData::Pokemon(wind)], me(), theirs);
        game.end_turn();
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(usable(&mut game), expected, "{text}");
    }
}

/// 手札のトラッシュも、山札から見て選ぶのも、ワザを使ったプレイヤー（公式 Q&A のカスミのやる気）。
#[test]
fn the_attacker_picks_cards_from_hand_and_deck() {
    let text = "自分の手札を1枚選び、トラッシュする。その後、自分の山札を上から8枚見て、その中から好きなカードを1枚選び、手札に加える。残りのカードは山札にもどし、山札を切る。";
    let mut deck = [FIRE; 9];
    (deck[0], deck[8]) = (ITEM, PLAIN);
    let mut game = scene(text, me(), bare([GRASS, WATER], &deck, &[FIRE; 6]));
    control(&mut game);
    assert_chooser(&mut game, YOU);
    assert_eq!(offered(&mut game), [GRASS, WATER]);
    choose(&mut game, WATER);
    assert_chooser(&mut game, YOU);
    // 上から 8 枚だけ。いちばん下のカードは見えない。
    let seen = offered(&mut game);
    assert_eq!(seen, [ITEM, FIRE]);
    choose(&mut game, FIRE);
    assert_main(&mut game, OPPONENT);
    assert_consistent(&game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), 2);
    assert_eq!(known_hand(&game, YOU, OPPONENT), [FIRE, GRASS]);
}

/// 山札のたねポケモンは、選ばなくてもよい（公式 Q&A のポケモンだいすきクラブ）。山札を見るのは両者（類推）。
#[test]
fn the_attacker_searches_the_opponents_deck() {
    let text = "自分の山札からたねポケモンを2枚まで選び、相手に見せてから、手札に加える。そして山札を切る。";
    for takes in [true, false] {
        let deck = [PLAIN, FIRE, FIRE, EVOLVED, FIRE];
        let mut game = scene(text, me(), bare([], &deck, &[FIRE; 6]));
        control(&mut game);
        assert_chooser(&mut game, YOU);
        assert_eq!(offered(&mut game), [PLAIN]);
        if takes {
            choose(&mut game, PLAIN);
            assert_consistent(&game);
        }
        if game.waiting().1 != DecisionKind::MainAction {
            game.done();
        }
        assert_main(&mut game, OPPONENT);
        assert_consistent(&game);
        let hand = game.ids(OPPONENT, Zone::Hand);
        assert_eq!(hand.contains(&PLAIN), takes);
    }
}

/// 「相手」は、ワザを使ったプレイヤー。入れ替えるポケモンは、どちらもワザを使ったプレイヤーが選ぶ。
#[test]
fn the_attacker_picks_both_switches() {
    let text = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、自分のバトルポケモンをベンチポケモンと入れ替える。";
    let foe = foe([]).bench(PLAIN).bench(PSYCHIC);
    let mut game = scene(text, me().bench(PLAIN).bench(EVOLVED), foe);
    control(&mut game);
    assert_chooser(&mut game, YOU);
    assert_eq!(offered(&mut game), [PLAIN, EVOLVED]);
    choose(&mut game, EVOLVED);
    assert_chooser(&mut game, YOU);
    assert_eq!(offered(&mut game), [PLAIN, PSYCHIC]);
    choose(&mut game, PSYCHIC);
    assert_main(&mut game, OPPONENT);
    assert_eq!(
        [YOU, OPPONENT].map(|p| active(&game, p)),
        [EVOLVED, PSYCHIC]
    );
}

/// コストのカードもワザを使ったプレイヤーが選び、相手（ワザを使ったプレイヤー）の場に働く。
#[test]
fn a_cost_is_paid_from_the_opponents_hand() {
    let text = "このカードは、自分の手札を2枚トラッシュしなければ使えない。\n相手の場のポケモンについているエネルギーを、1個トラッシュする。";
    let you = mine().active(pokemon(USER).energies([FIRE]));
    let mut game = scene(text, you, foe([GRASS, WATER, ITEM]));
    control(&mut game);
    assert_chooser(&mut game, YOU);
    choose(&mut game, GRASS);
    assert_chooser(&mut game, YOU);
    choose(&mut game, ITEM);
    if game.waiting().1 != DecisionKind::MainAction {
        assert_chooser(&mut game, YOU);
        choose(&mut game, FIRE);
    }
    assert_main(&mut game, OPPONENT);
    assert!(game.active(YOU).energies().is_empty());
    let mut discard = game.ids(OPPONENT, Zone::Discard);
    discard.sort_unstable();
    assert_eq!(discard, [CARD, ITEM, GRASS]);
}

/// コインは使ったプレイヤーが投げる。オモテなら、相手の手札にもどる（公式 Q&A のカヒリ）。
#[test]
fn a_supporter_may_return_to_the_opponents_hand() {
    let text = "自分の山札を2枚引く。その後、コインを1回投げオモテなら、この「カヒリ」はトラッシュせずに、手札にもどす。";
    for (face, returns) in [(CoinFace::Heads, true), (CoinFace::Tails, false)] {
        let mut supporter = trainer(CARD.0, TrainerKind::Supporter, text);
        if let CardData::Trainer(card) = &mut supporter {
            card.name = "カヒリ".to_owned();
        }
        let user = attacker(None, HAND_CONTROL);
        let scene = scenario_with(user, supporter, Vec::new(), me(), foe([]));
        let mut game = scene.coins([face]).build();
        game.use_attack(0);
        choose(&mut game, CARD);
        assert_main(&mut game, OPPONENT);
        assert_consistent(&game);
        assert_eq!(game.ids(OPPONENT, Zone::Hand).contains(&CARD), returns);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), usize::from(!returns));
    }
}

const WILL: &str = "この番、このカードを使ったあとに、ワザ・特性・トレーナーズの効果で自分が次に投げるコインは、最初の1回だけ、オモテかウラか選べる。";

/// 「イツキ」（[`EXTRA`]）を使わせたあと、2 回目のワザを使うところ。
fn after_will(supporter: &str, more: Vec<CardData>, foe: Side) -> Game {
    let mut user = attacker(None, HAND_CONTROL);
    user.abilities.push(ability("このポケモンは、ワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）"));
    let mut extra = vec![trainer(EXTRA.0, TrainerKind::Supporter, WILL)];
    extra.extend(more);
    let supporter = trainer(CARD.0, TrainerKind::Supporter, supporter);
    let mut game = scenario_with(user, supporter, extra, me(), foe).build();
    game.use_attack(0);
    choose(&mut game, EXTRA);
    assert_eq!(game.waiting(), (YOU, DecisionKind::SecondAttack));
    assert_consistent(&game);
    game
}

/// 「イツキ」を使わせたあとに相手が投げる最初のコインは、ワザを使ったプレイヤーが結果を選ぶ（類推）。
fn pick_face(game: &mut Game, face: CoinFace) {
    let (player, kind) = game.waiting();
    assert_eq!(player, YOU);
    let is_face = matches!(kind, DecisionKind::EffectChoice { prompt, .. } if prompt == EffectPrompt::CoinFace);
    assert!(is_face, "{kind:?}");
    assert_consistent(game);
    game.choose_option(u8::from(face == CoinFace::Tails));
}

/// 続けて使わせたサポートのコイン。
#[test]
fn the_attacker_decides_the_coin_of_the_next_supporter() {
    let text = "コインを1回投げる。オモテなら4枚、ウラなら2枚、自分の山札を引く。";
    for face in [CoinFace::Heads, CoinFace::Tails] {
        let mut game = after_will(text, Vec::new(), foe([EXTRA]));
        game.use_attack(0);
        choose(&mut game, CARD);
        pick_face(&mut game, face);
        assert_main(&mut game, OPPONENT);
        assert_consistent(&game);
        // 番のはじめの 1 枚を足した枚数。
        let hand = if face == CoinFace::Heads { 5 } else { 3 };
        assert_eq!(count(&game, OPPONENT, Zone::Hand), hand);
    }
}

/// 2 回目のワザのダメージで相手が投げるコイン（エルフーンGX「ふわふわコットン」）。使わせた番のうちなので選べる。
#[test]
fn the_attacker_decides_the_coin_of_the_opponents_ability() {
    let mut fluffy = named(CARD, "ふわふわ");
    fluffy.id = CardId(41);
    fluffy.abilities.push(ability("このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。"));
    let foe = theirs().active(fluffy.id).hand([EXTRA]);
    let mut game = after_will(HAU, vec![CardData::Pokemon(fluffy)], foe);
    game.use_attack(1);
    pick_face(&mut game, CoinFace::Tails);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT).0, 5);
}

/// 続けてワザを使えなくても、番の終わりに相手の特性で投げるコイン（ヨワシ「ちりぢり」）は選べる。
#[test]
fn the_attacker_decides_the_coin_at_the_end_of_the_turn() {
    let mut fish = named(CardId(41), "ちりぢり");
    fish.abilities.push(ability("このポケモンにダメカンがのっているなら、相手の番の終わりに、コインを1回投げる。ウラなら、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。"));
    let will = trainer(CARD.0, TrainerKind::Supporter, WILL);
    let foe = theirs()
        .active(pokemon(fish.id).counters(1))
        .bench(PLAIN)
        .hand([CARD]);
    let user = attacker(None, HAND_CONTROL);
    let extra = vec![CardData::Pokemon(fish)];
    let mut game = scenario_with(user, will, extra, me(), foe).build();
    game.use_attack(0);
    choose(&mut game, CARD);
    pick_face(&mut game, CoinFace::Tails);
    // 山札にもどり、残った 1 匹がバトル場に出る。
    while game.waiting().1 != DecisionKind::MainAction {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), PLAIN);
}

/// 使わせた番だけの効果なので、次の相手の番のコインは選べない。
#[test]
fn the_coin_choice_ends_with_the_turn() {
    let hammer = trainer(
        41,
        TrainerKind::Item,
        "コインを1回投げオモテなら、自分の山札を3枚引く。",
    );
    let will = trainer(CARD.0, TrainerKind::Supporter, WILL);
    let foe = foe([CardId(41)]);
    let user = attacker(None, HAND_CONTROL);
    let scene = scenario_with(user, will, vec![hammer], me(), foe);
    let mut game = scene.coins([CoinFace::Heads]).build();
    game.use_attack(0);
    choose(&mut game, CARD);
    assert_main(&mut game, OPPONENT);
    game.play(CardId(41));
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.coins_left(), 0);
}

/// 次の相手の番は、すぐには終わらない（公式 Q&A のカキ）。
#[test]
fn a_supporter_that_ends_the_turn_does_not_end_the_next_one() {
    let text = "このカードを使ったら、自分の番は終わる。\n自分の山札にある炎エネルギーを4枚まで、自分のポケモン1匹につける。そして山札を切る。";
    let mut game = scene(
        text,
        me(),
        bare([], &[FIRE, FIRE, GRASS, GRASS], &[FIRE; 6]).bench(PLAIN),
    );
    control(&mut game);
    while game.waiting().1 != DecisionKind::MainAction {
        assert_chooser(&mut game, YOU);
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.state().turn().unwrap().number(), 4);
    let attached =
        game.active(OPPONENT).energies().len() + game.bench(OPPONENT, 0).energies().len();
    assert_eq!(attached, 2);
}

/// どちらの効果にするかも選ぶ。下の効果は、この番のワザには働かない（公式 Q&A のサカキの計画）。
#[test]
fn the_attacker_picks_one_of_two_effects() {
    let text = "このカードは、2つの効果から1つを選んで使う。\n◆自分の手札が5枚になるように、山札を引く。\n◆この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。";
    for (option, hand) in [(0, 5), (1, 0)] {
        let mut game = scene(text, me(), foe([]));
        control(&mut game);
        assert_chooser(&mut game, YOU);
        game.choose_option(option);
        assert_main(&mut game, OPPONENT);
        // 番のはじめに 1 枚引く。
        assert_eq!(count(&game, OPPONENT, Zone::Hand), hand + 1);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);
        game.use_attack(0);
        assert_eq!(counters(&mut game, YOU), 5);
    }
}

/// ジャンケンの手は、それぞれが選ぶ（公式 Q&A のダンペイ）。
#[test]
fn each_player_picks_the_own_hand_sign() {
    let text =
        "自分の山札を2枚引く。相手プレイヤーとジャンケンをし、自分が勝ったなら、さらに2枚引く。";
    let mut game = scene(text, me(), foe([]));
    control(&mut game);
    for (player, sign) in [(OPPONENT, HandSign::Rock), (YOU, HandSign::Scissors)] {
        assert_chooser(&mut game, player);
        let prompt = EffectPrompt::RockPaperScissors { round: 1 };
        assert!(
            matches!(game.waiting().1, DecisionKind::EffectChoice { prompt: p, .. } if p == prompt)
        );
        game.apply(Choice::HandSign(sign));
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 5);
}

/// 自分の手札からもどすカードは、自分で選べる（公式 Q&A のバッドチームのジムとサブ）。
#[test]
fn the_attacker_picks_from_the_own_hand() {
    let text = "コインを1回投げオモテなら、相手の手札からオモテを見ないで3枚選ぶ。その後、そのカードを見てから相手の山札にもどし、山札を切る。";
    let supporter = trainer(CARD.0, TrainerKind::Supporter, text);
    let you = me().hand([GRASS, GRASS, WATER, ITEM, PLAIN]);
    let user = attacker(None, HAND_CONTROL);
    let scene = scenario_with(user, supporter, Vec::new(), you, foe([]));
    let mut game = scene.coins([CoinFace::Heads]).build();
    game.use_attack(0);
    choose(&mut game, CARD);
    for id in [GRASS, GRASS, ITEM] {
        assert_eq!(game.waiting().0, YOU);
        choose(&mut game, id);
    }
    assert_main(&mut game, OPPONENT);
    assert_consistent(&game);
    let mut hand = game.ids(YOU, Zone::Hand);
    hand.sort_unstable();
    assert_eq!(hand, [PLAIN, WATER]);
    assert_eq!(count(&game, YOU, Zone::Deck), 12);
}

/// 相手のウラのサイドを見て、使ったカードと入れ替える（公式 Q&A のグラジオ）。
#[test]
fn a_prize_is_swapped_with_the_supporter() {
    let text = "ウラになっている自分のサイドのオモテをすべて見て、その中にあるカードを1枚、この「グラジオ」と入れ替えて、手札に加える。その後、この「グラジオ」と残りのサイドをすべてウラにして切り、サイドとして置く。";
    let mut supporter = trainer(CARD.0, TrainerKind::Supporter, text);
    if let CardData::Trainer(card) = &mut supporter {
        card.name = "グラジオ".to_owned();
    }
    let user = attacker(None, HAND_CONTROL);
    let foe = bare([], &[FIRE; 9], &[GRASS, WATER, ITEM]);
    let mut game = scenario_with(user, supporter, Vec::new(), me(), foe).build();
    control(&mut game);
    assert_chooser(&mut game, YOU);
    assert_eq!(offered(&mut game), [ITEM, GRASS, WATER]);
    choose(&mut game, WATER);
    assert_main(&mut game, OPPONENT);
    assert_consistent(&game);
    let mut prizes = game.ids(OPPONENT, Zone::Prizes);
    prizes.sort_unstable();
    assert_eq!(prizes, [CARD, ITEM, GRASS]);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 0);
}

/// 見るだけで選ばないカードは、ワザを使ったプレイヤーには見せない（類推）。
#[test]
fn prizes_only_looked_at_stay_hidden_from_the_attacker() {
    let text =
        "自分の山札を2枚引く。ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。";
    let mut game = scene(text, me(), bare([], &[FIRE; 9], &[GRASS, WATER]));
    control(&mut game);
    assert_main(&mut game, OPPONENT);
    let known = |viewer| {
        let seen = game.state().observe(viewer);
        seen.player(OPPONENT).prizes().known().len()
    };
    assert_eq!([YOU, OPPONENT].map(known), [0, 2]);
}

/// 「このカードを使った番の終わり」は、ワザを使ったプレイヤーの番の終わり（類推）。
#[test]
fn an_effect_at_the_end_of_the_turn_happens_in_this_turn() {
    let text = "このカードを使った番の終わりに、自分の手札が8枚になるように、山札を引く。";
    let mut game = scene(text, me(), bare([], &[FIRE; 12], &[FIRE; 6]));
    control(&mut game);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 9);

    let text = "自分の山札を4枚引く。このカードを使った番の終わりに、自分の手札が3枚以上あるなら、その手札が2枚になるように、山札にもどして切る。";
    let mut game = scene(text, me(), foe([GRASS]));
    control(&mut game);
    while game.waiting().1 != DecisionKind::MainAction {
        assert_chooser(&mut game, YOU);
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 3);
}

/// 自分の番にだけ使える特性は使えない（公式 Q&A のホミカとマタドガス）。
#[test]
fn an_ability_of_the_own_turn_does_not_answer() {
    let text = "自分の手札にあるポケモン（「ポケモンGX・EX」をのぞく）を2枚までトラッシュし、その枚数×3枚、自分の山札を引く。";
    let mut supporter = trainer(CARD.0, TrainerKind::Supporter, text);
    if let CardData::Trainer(card) = &mut supporter {
        card.name = "ホミカ".to_owned();
    }
    let mut bomb: Pokemon = named(EXTRA, "マタドガス");
    bomb.abilities.push(ability("自分の番に、このカードが「ホミカ」の効果でトラッシュされたとき、1回使える。相手のポケモン全員に、それぞれダメカンを1個のせる。（ダメカンをのせるのは「ホミカ」の効果のあと。）"));
    let user = attacker(None, HAND_CONTROL);
    let extra = vec![CardData::Pokemon(bomb)];
    let mut game = scenario_with(user, supporter, extra, me(), foe([EXTRA])).build();
    control(&mut game);
    assert_chooser(&mut game, YOU);
    choose(&mut game, EXTRA);
    if game.waiting().1 != DecisionKind::MainAction {
        game.done();
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(counters(&mut game, YOU), 0);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 4);
}

/// 相手の手札から選んで伏せたポケモンの HP も、選んだプレイヤー自身が答える。どれかは知っている（類推）。
#[test]
fn the_attacker_answers_about_the_picked_pokemon() {
    let text = "自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、ウラにして置く。相手はそのポケモンのHPを答える。ウラにしたポケモンをオモテにして、正解なら、相手は山札を4枚引く。不正解なら、自分は山札を4枚引く。その後、置いたカードを自分の手札にもどす。";
    let mut game = scene(text, me(), foe([PLAIN, PSYCHIC]));
    control(&mut game);
    assert_chooser(&mut game, YOU);
    choose(&mut game, PLAIN);
    assert_chooser(&mut game, YOU);
    game.apply(Choice::Number(100));
    assert_main(&mut game, OPPONENT);
    assert_consistent(&game);
    assert_eq!(count(&game, YOU, Zone::Hand), 4);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 3);
}

/// サポートで空いたバトル場には、使った相手が選んで出す（類推）。
#[test]
fn the_opponent_picks_the_next_active_pokemon() {
    let text =
        "自分のポケモンを1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）";
    let foe = foe([]).bench(PLAIN).bench(PSYCHIC);
    let mut game = scene(text, me(), foe);
    control(&mut game);
    assert_chooser(&mut game, YOU);
    choose(&mut game, FIGHTER);
    assert!(matches!(game.waiting().1, DecisionKind::NewActive { .. }));
    assert_chooser(&mut game, OPPONENT);
    choose(&mut game, PSYCHIC);
    assert_main(&mut game, OPPONENT);
    assert_consistent(&game);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), PSYCHIC);
}

/// 「とる」サイドは、とる本人が選ぶ。サポートの文で選ぶサイドは、ワザを使ったプレイヤーが選ぶ（どちらも類推）。
#[test]
fn who_picks_prizes_depends_on_the_text() {
    let both = "「おたがいのプレイヤーは、それぞれサイドを1枚とる。」をのぞむか、相手にたずねる。相手がのぞむなら、おたがいのプレイヤーは、それぞれサイドを1枚とる。のぞまないなら、自分は山札を4枚引く。";
    let mut game = scene(both, me(), foe([]));
    control(&mut game);
    assert_chooser(&mut game, YOU);
    game.choose_option(0);
    let mut choosers = Vec::new();
    while game.waiting().1 != DecisionKind::MainAction {
        choosers.push(game.waiting().0);
        assert_consistent(&game);
        let choice = game.decision().choices()[0];
        assert!(matches!(choice, Choice::PrizeSlot(_)), "{choice:?}");
        game.apply(choice);
    }
    choosers.sort_unstable();
    assert_eq!(choosers, [YOU, OPPONENT]);

    let swap = "自分のサイドを3枚まで選び、手札に加える。その後、手札から、加えた枚数ぶんのカードを選び、ウラにしてサイドとして置く。";
    let mut game = scene(swap, me(), foe([]));
    control(&mut game);
    while game.waiting().1 != DecisionKind::MainAction {
        assert_chooser(&mut game, YOU);
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_consistent(&game);
}

/// 引いてから手札を選ぶサポートは、選べるカードが無くても、手札を見て確かめる（類推）。
#[test]
fn the_hand_is_seen_even_without_a_card_to_pick() {
    let text = "自分の山札を2枚引く。その後、自分の手札から草エネルギーを2枚まで選び、ベンチポケモン1匹につける。";
    let foe = bare([ITEM], &[WATER; 9], &[FIRE; 6]).bench(PLAIN);
    let mut game = scene(text, me(), foe);
    game.use_attack(0);
    choose(&mut game, CARD);
    assert_main(&mut game, OPPONENT);
    assert_consistent(&game);
    // 番のはじめに引いた 1 枚は見えない。
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 4);
    assert_eq!(known_hand(&game, YOU, OPPONENT), [ITEM, WATER, WATER]);
}
