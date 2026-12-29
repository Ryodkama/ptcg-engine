//! 生成した特性とトレーナーズの登録が、対戦で働くことを確かめるテスト。効果の中身は句の型ごとの
//! テスト（`tools/assemble`）で確かめる。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, PokemonSpec, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, Choice, DamageCounters, DamageMark, DecisionKind, EnergyType, Event,
    PlayerId, SpecialCondition, Stage, TrainerKind, Zone,
};

use crate::data::{CardData, Pokemon};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, energy, trainer};

/// 50 ダメージのワザを持つ、HP 100 のポケモン。
const PLAIN: CardId = CardId(1);
/// 確かめる特性を持つポケモン。ワザは 50 ダメージ。
const HOLDER: CardId = CardId(2);
const FIRE: CardId = CardId(3);
/// 確かめるトレーナーズ。
const CARD: CardId = CardId(4);
const SUPPORTER: CardId = CardId(5);
/// 名前で選ばれるポケモン。
const NAMED: CardId = CardId(6);

fn fighter(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 100);
    pokemon.attacks.push(attack(Some((50, None)), ""));
    pokemon
}

/// `holder` と `card` を足したカードで、`you` と `opponent` の場面。
fn scenario(holder: Pokemon, card: CardData, you: Side, opponent: Side) -> Scenario {
    let cards = db(vec![
        CardData::Pokemon(fighter(PLAIN, "ふつうのポケモン")),
        CardData::Pokemon(holder),
        energy(FIRE.0),
        card,
        trainer(SUPPORTER.0, TrainerKind::Supporter, "自分の山札を3枚引く。"),
        CardData::Pokemon(basic(NAMED.0, "カラミンゴ", 70)),
    ]);
    Scenario::new(cards)
        .you(you.prizes([FIRE; 3]))
        .opponent(opponent.prizes([FIRE; 3]))
}

fn unused() -> CardData {
    trainer(CARD.0, TrainerKind::Item, "自分の山札を3枚引く。")
}

/// 特性 `text` を持つ [`HOLDER`] の場面。
fn with_ability(text: &str, you: Side, opponent: Side) -> Game {
    let mut holder = fighter(HOLDER, "とくせいのポケモン");
    holder.abilities.push(ability(text));
    scenario(holder, unused(), you, opponent).build()
}

/// 効果文 `text` の [`CARD`] の場面。[`HOLDER`] は特性の無い 1 進化ポケモン。
fn with_trainer(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Game {
    let mut evolved = fighter(HOLDER, "しんかポケモン");
    evolved.stage = Stage::Stage1;
    evolved.evolves_from = Some("ふつうのポケモン".to_owned());
    scenario(evolved, trainer(CARD.0, kind, text), you, opponent).build()
}

/// 効果文 `text` のワザを持つ [`HOLDER`] の場面。
fn with_attack(text: &str, you: Side, opponent: Side) -> Scenario {
    let mut holder = basic(HOLDER.0, "ワザのポケモン", 100);
    holder.attacks.push(attack(None, text));
    scenario(holder, unused(), you, opponent)
}

fn plain() -> Side {
    Side::new().active(PLAIN).deck([FIRE; 5])
}

fn use_active_ability(game: &Game) -> Choice {
    Choice::UseAbility {
        pokemon: game.active(YOU).card(),
        ability: AbilityIndex(0),
    }
}

fn count(game: &Game, player: PlayerId, zone: Zone) -> usize {
    game.ids(player, zone).len()
}

fn assert_main(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

fn can_play(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

/// カードを選ぶ判断で、1 枚選ぶまで終われない。
fn assert_takes_at_least_one(game: &mut Game) {
    assert!(!game.offers(Choice::Done));
    let first = game.decision().choices()[0];
    assert!(matches!(first, Choice::Card(_)), "{first:?}");
    game.apply(first);
    assert!(game.offers(Choice::Done));
}

/// 自分の番の行動を待つまで、最初の選択肢を選ぶ。
fn until_own_main(game: &mut Game) {
    while game.waiting() != (YOU, DecisionKind::MainAction) {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
}

#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から6枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。"
)]
fn an_activated_ability_works_once_in_the_active_spot() {
    let text = "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から6枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。";
    let deck = [SUPPORTER, FIRE, FIRE, FIRE, SUPPORTER, FIRE, FIRE];
    let mut game = with_ability(text, Side::new().active(HOLDER).deck(deck), plain());
    let choice = use_active_ability(&game);
    game.apply(choice);
    let offered = game.decision().choices().to_vec();
    // 上から 6 枚の中のサポートだけを選べる。
    assert_eq!(
        offered
            .iter()
            .filter(|choice| matches!(choice, Choice::Card(_)))
            .count(),
        1
    );
    game.apply(offered[0]);
    assert_main(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [SUPPORTER]);
    assert_eq!(count(&game, YOU, Zone::Deck), 6);
    assert!(!game.offers(choice));

    let mut benched = with_ability(text, plain().bench(HOLDER), plain());
    let holder = benched.bench(YOU, 0).card();
    assert!(!benched.offers(Choice::UseAbility {
        pokemon: holder,
        ability: AbilityIndex(0),
    }));
}

#[effect_test(
    "このポケモンにエネルギーがついていないなら、このポケモンのにげるためのエネルギーは、すべてなくなる。"
)]
fn a_continuous_ability_depends_on_attached_energy() {
    let text = "このポケモンにエネルギーがついていないなら、このポケモンのにげるためのエネルギーは、すべてなくなる。";
    // にげるためのエネルギーは 1 個。
    for (energies, discarded) in [(0, 0), (1, 1)] {
        let holder = pokemon(HOLDER).energies(vec![FIRE; energies]);
        let you = Side::new().active(holder).bench(PLAIN).deck([FIRE; 3]);
        let mut game = with_ability(text, you, plain());
        game.apply(Choice::Retreat);
        while game.waiting() != (YOU, DecisionKind::MainAction) {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.id_of(game.active(YOU).card()), PLAIN);
        assert_eq!(count(&game, YOU, Zone::Discard), discarded);
    }
}

#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンをどくにする。"
)]
fn a_triggered_ability_answers_the_attacker() {
    let text = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンをどくにする。";
    let opponent = Side::new().active(HOLDER).deck([FIRE; 3]);
    let mut game = with_ability(text, plain(), opponent);
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    let poisoned = SpecialCondition::Poisoned;
    assert!(game.active(YOU).conditions().has(poisoned));
    assert!(!game.active(OPPONENT).conditions().has(poisoned));
}

/// 名前は読み込みのときに、その名前のカードから引く。
#[effect_test(
    "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札から「カラミンゴ」を3枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn a_declared_ability_searches_for_a_named_card() {
    let text = "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札から「カラミンゴ」を3枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = Side::new()
        .active(PLAIN)
        .hand([HOLDER])
        .deck([FIRE, NAMED, PLAIN, NAMED]);
    let mut game = with_ability(text, you, plain());
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    let pokemon = game.bench(YOU, 0).card();
    game.apply(Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    });
    while game.waiting() != (YOU, DecisionKind::MainAction) {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(game.ids(YOU, Zone::Hand), [NAMED, NAMED]);
}

#[effect_test(
    "自分のトラッシュからポケモンと基本エネルギーを合計3枚まで選び、相手に見せて、山札にもどして切る。"
)]
fn an_item_returns_cards_from_the_discard() {
    let text = "自分のトラッシュからポケモンと基本エネルギーを合計3枚まで選び、相手に見せて、山札にもどして切る。";
    let you = |discard: &[CardId]| {
        let side = plain().hand([CARD, FIRE]);
        side.discard(discard.iter().copied())
    };
    let mut game = with_trainer(
        TrainerKind::Item,
        text,
        you(&[PLAIN, FIRE, SUPPORTER]),
        plain(),
    );
    game.play(CARD);
    // 見える領域から選ぶので、1 枚以上を選ぶ（上級ガイド p.40〜41）。
    assert!(!game.offers(Choice::Done));
    for _ in 0..2 {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_main(&mut game);
    assert_eq!(count(&game, YOU, Zone::Deck), 7);
    let mut discard = game.ids(YOU, Zone::Discard);
    discard.sort();
    assert_eq!(discard, [CARD, SUPPORTER]);

    // もどせるカードが無ければ、使えない。
    let mut nothing = with_trainer(TrainerKind::Item, text, you(&[SUPPORTER]), plain());
    let card = nothing.in_hand(YOU, CARD);
    assert!(!nothing.offers(Choice::Play { card }));
}

/// 公式 Q&A のナンジャモ：自分にもどすカードが無くても、相手の手札があれば使えて、自分も引く。
/// おたがいに無ければ使えない。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。その後、それぞれ自分のサイドの残り枚数ぶん、山札を引く。"
)]
fn a_supporter_puts_both_hands_on_the_bottom() {
    let text = "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。その後、それぞれ自分のサイドの残り枚数ぶん、山札を引く。";
    let play = |opponent_hand: usize| {
        let opponent = plain().hand(vec![PLAIN; opponent_hand]);
        with_trainer(TrainerKind::Supporter, text, plain().hand([CARD]), opponent)
    };
    let mut game = play(2);
    game.play(CARD);
    assert_main(&mut game);
    // 下にもどしたカードは、残りの山札が足りるあいだは引かない。
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE; 3]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [FIRE; 3]);
    let deck = game.ids(OPPONENT, Zone::Deck);
    assert_eq!(deck[deck.len() - 2..], [PLAIN; 2]);

    let mut nothing = play(0);
    let card = nothing.in_hand(YOU, CARD);
    assert!(!nothing.offers(Choice::Play { card }));
}

#[effect_test("このカードをつけているたねポケモンの最大HPは「＋50」される。")]
fn a_tool_works_only_on_the_pokemon_it_names() {
    let text = "このカードをつけているたねポケモンの最大HPは「＋50」される。";
    // どちらも HP 100 で、ダメカンが 5 個のっている。
    for (target, survives) in [(PLAIN, true), (HOLDER, false)] {
        let holder: PokemonSpec = pokemon(target).tools([CARD]).counters(5);
        let opponent = Side::new().active(holder).bench(PLAIN).deck([FIRE; 3]);
        let mut game = with_trainer(TrainerKind::Tool, text, plain(), opponent);
        game.use_attack(0);
        let next = game.waiting();
        assert_eq!(next == (OPPONENT, DecisionKind::MainAction), survives);
    }
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を2枚トラッシュするなら、自分の山札を1枚引いてよい。"
)]
fn a_stadium_effect_is_paid_for_by_the_turn_player() {
    let text = "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を2枚トラッシュするなら、自分の山札を1枚引いてよい。";
    let game = |hand: usize| {
        let you = plain().hand(vec![PLAIN; hand]);
        // 相手が出したスタジアムも使える。
        with_trainer(TrainerKind::Stadium, text, you, plain().stadium(CARD))
    };
    let mut paid = game(3);
    paid.apply(Choice::UseStadium);
    for _ in 0..2 {
        let first = paid.decision().choices()[0];
        paid.apply(first);
    }
    assert_main(&mut paid);
    assert_eq!(count(&paid, YOU, Zone::Discard), 2);
    assert_eq!(count(&paid, YOU, Zone::Hand), 2);
    assert!(!paid.offers(Choice::UseStadium));

    assert!(!game(1).offers(Choice::UseStadium));
}

#[effect_test("おたがいのたねポケモン全員のにげるためのエネルギーは、それぞれ1個ぶん少なくなる。")]
fn a_stadium_works_for_both_players() {
    let text = "おたがいのたねポケモン全員のにげるためのエネルギーは、それぞれ1個ぶん少なくなる。";
    for (active, free) in [(PLAIN, true), (HOLDER, false)] {
        for own in [true, false] {
            let mut you = Side::new().active(active).bench(PLAIN).deck([FIRE; 3]);
            let mut opponent = plain();
            if own {
                you = you.stadium(CARD);
            } else {
                opponent = opponent.stadium(CARD);
            }
            let mut game = with_trainer(TrainerKind::Stadium, text, you, opponent);
            assert_eq!(game.offers(Choice::Retreat), free, "{active:?} {own}");
        }
    }
}

/// 公式 Q&A のアイリスの闘志：このカードを含めて手札が 8 枚なら、コストを払っても 6 枚なので使えない。
#[effect_test(
    "このカードは、自分の手札を1枚トラッシュしなければ使えない。自分の手札が6枚になるように、山札を引く。"
)]
fn a_supporter_drawing_up_to_six_counts_the_hand_after_its_cost() {
    let text = "このカードは、自分の手札を1枚トラッシュしなければ使えない。自分の手札が6枚になるように、山札を引く。";
    for (hand, usable) in [(7, true), (8, false)] {
        let cards = [vec![CARD], vec![FIRE; hand - 1]].concat();
        let you = plain().hand(cards);
        let mut game = with_trainer(TrainerKind::Supporter, text, you, plain());
        assert_eq!(can_play(&mut game), usable, "{hand}");
    }
}

/// 公式 Q&A のランブルエンジン：手札が 7 枚なら、1 枚トラッシュしても 6 枚なので使えない。
#[effect_test(
    "自分の番に、自分の手札からエネルギーを1枚トラッシュするなら、1回使える。自分の手札が6枚になるように、山札を引く。"
)]
fn an_ability_drawing_up_to_six_counts_the_hand_after_its_cost() {
    let text = "自分の番に、自分の手札からエネルギーを1枚トラッシュするなら、1回使える。自分の手札が6枚になるように、山札を引く。";
    for (hand, usable) in [(6, true), (7, false)] {
        let you = Side::new().active(HOLDER).deck([FIRE; 5]);
        let mut game = with_ability(text, you.hand(vec![FIRE; hand]), plain());
        let choice = use_active_ability(&game);
        assert_eq!(game.offers(choice), usable, "{hand}");
    }
}

/// 公式 Q&A のカシオペア：1 枚も選ばないことはできない。
#[effect_test(
    "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。自分の山札から好きなカードを2枚まで選び、手札に加える。そして山札を切る。"
)]
fn a_supporter_searching_for_any_cards_takes_at_least_one() {
    let text = "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。自分の山札から好きなカードを2枚まで選び、手札に加える。そして山札を切る。";
    let mut game = with_trainer(TrainerKind::Supporter, text, plain().hand([CARD]), plain());
    game.play(CARD);
    assert_takes_at_least_one(&mut game);
}

/// 公式 Q&A のハッサク：見たカードからも、1 枚も選ばないことはできない。
#[effect_test(
    "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。自分の山札を上から8枚見て、その中からカードを3枚まで選び、手札に加える。残りのカードは山札にもどして切る。"
)]
fn a_supporter_looking_at_the_deck_takes_at_least_one() {
    let text = "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。自分の山札を上から8枚見て、その中からカードを3枚まで選び、手札に加える。残りのカードは山札にもどして切る。";
    let you = Side::new().active(pokemon(PLAIN).counters(9)).bench(PLAIN);
    let mut game = with_trainer(
        TrainerKind::Supporter,
        text,
        you.hand([CARD]).deck([FIRE; 9]),
        plain(),
    );
    assert!(!can_play(&mut game));
    game.end_turn();
    game.use_attack(0);
    until_own_main(&mut game);
    game.play(CARD);
    assert_takes_at_least_one(&mut game);
}

/// どうぐの効果でも同じ。
#[effect_test(
    "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札から好きなカードを3枚まで選び、手札に加える。そして山札を切る。"
)]
fn a_tool_searching_for_any_cards_takes_at_least_one() {
    let text = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札から好きなカードを3枚まで選び、手札に加える。そして山札を切る。";
    let holder = pokemon(PLAIN).tools([CARD]).counters(5);
    let opponent = Side::new().active(holder).bench(PLAIN).deck([FIRE; 5]);
    let mut game = with_trainer(TrainerKind::Tool, text, plain(), opponent);
    game.use_attack(0);
    assert_eq!(game.waiting().0, OPPONENT);
    assert_takes_at_least_one(&mut game);
}

/// 公式 Q&A のジャローダex「グラスオーダー」：ワザの効果でも同じ。
#[effect_test("自分の山札から好きなカードを2枚まで選び、手札に加える。そして山札を切る。")]
fn an_attack_searching_for_any_cards_takes_at_least_one() {
    let text = "自分の山札から好きなカードを2枚まで選び、手札に加える。そして山札を切る。";
    let mut user = basic(HOLDER.0, "ワザのポケモン", 100);
    user.attacks.push(attack(None, text));
    let you = Side::new().active(HOLDER).deck([FIRE; 5]);
    let mut game = scenario(user, unused(), you, plain()).build();
    game.use_attack(0);
    assert_takes_at_least_one(&mut game);
}

/// 公式 Q&A のエレキジェネレーター：ベンチに雷ポケモンがいなければ使えない。いれば、1 枚もつけない
/// ことができる。山札が無ければ使えず、1 枚あれば使える。
#[effect_test(
    "自分の山札を上から5枚見て、その中から「基本雷エネルギー」を2枚まで選び、ベンチの雷ポケモンに好きなようにつける。残りのカードは山札にもどして切る。"
)]
fn an_item_attaching_looked_energy_needs_a_pokemon_to_attach_to() {
    let text = "自分の山札を上から5枚見て、その中から「基本雷エネルギー」を2枚まで選び、ベンチの雷ポケモンに好きなようにつける。残りのカードは山札にもどして切る。";
    let game = |active: CardId, bench: CardId, deck: usize| {
        let mut lightning = fighter(HOLDER, "かみなりのポケモン");
        lightning.pokemon_type = EnergyType::Lightning;
        let you = Side::new().active(active).bench(bench).hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Item, text);
        scenario(lightning, card, you.deck(vec![FIRE; deck]), plain()).build()
    };
    // バトル場の雷ポケモンには、つけられない。
    for (active, bench, deck, usable) in [
        (PLAIN, PLAIN, 5, false),
        (HOLDER, PLAIN, 5, false),
        (PLAIN, HOLDER, 5, true),
        (PLAIN, HOLDER, 1, true),
        (PLAIN, HOLDER, 0, false),
    ] {
        let mut game = game(active, bench, deck);
        assert_eq!(can_play(&mut game), usable, "{active:?} {bench:?} {deck}");
    }
    let mut game = game(PLAIN, HOLDER, 5);
    game.play(CARD);
    if game.waiting() != (YOU, DecisionKind::MainAction) {
        game.done();
    }
    assert_main(&mut game);
    assert_eq!(count(&game, YOU, Zone::Deck), 5);
}

/// 公式 Q&A のデンジャラス光線：すでにやけどでこんらんなら使えず、どちらかだけなら使える。
#[effect_test("相手のバトルポケモンをやけどとこんらんにする。")]
fn an_item_giving_conditions_needs_a_new_one() {
    use SpecialCondition::{Asleep, Burned, Confused};
    let text = "相手のバトルポケモンをやけどとこんらんにする。";
    let cases: [(&[SpecialCondition], bool); 5] = [
        (&[], true),
        (&[Burned], true),
        (&[Confused], true),
        (&[Burned, Asleep], true),
        (&[Burned, Confused], false),
    ];
    for (conditions, usable) in cases {
        let active = conditions
            .iter()
            .fold(pokemon(PLAIN), |spec, &condition| spec.condition(condition));
        let opponent = Side::new().active(active).deck([FIRE; 5]);
        let you = plain().hand([CARD]);
        let mut game = with_trainer(TrainerKind::Item, text, you, opponent);
        assert_eq!(can_play(&mut game), usable, "{conditions:?}");
    }
}

/// 山札を切った数。
fn shuffles(game: &mut Game) -> usize {
    let log = game.state_mut().take_events();
    log.events()
        .filter(|event| matches!(event, Event::DeckShuffled { .. }))
        .count()
}

/// もどすカードが 1 枚も無ければ、山札を切らずにワザを終える（上級ガイド p.71「ねこばば」の FAQ）。
#[effect_test(
    "相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見て、相手の山札にもどして切る。"
)]
fn the_deck_is_not_shuffled_without_a_card_to_return() {
    let text = "相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見て、相手の山札にもどして切る。";
    for (hand, shuffled) in [(vec![SUPPORTER], 1), (Vec::new(), 0)] {
        let you = plain().active(HOLDER);
        let mut game = with_attack(text, you, plain().hand(hand)).build();
        game.use_attack(0);
        let _ = game.waiting();
        assert_eq!(shuffles(&mut game), shuffled);
    }
}

#[effect_test(
    "のぞむなら、このポケモンについているエネルギーを3個選び、山札にもどして切る。その場合、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn the_deck_is_not_shuffled_without_an_energy_to_return() {
    let text = "のぞむなら、このポケモンについているエネルギーを3個選び、山札にもどして切る。その場合、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    // 3 個に足りなければ、あるだけもどす（公式 Q&A の「げきりゅうポンプ」）。
    for (energies, shuffled) in [(vec![FIRE], 1), (Vec::new(), 0)] {
        let you = plain().active(pokemon(HOLDER).energies(energies));
        let mut game = with_attack(text, you, plain()).build();
        game.use_attack(0);
        while game.waiting().0 == YOU {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(shuffles(&mut game), shuffled);
    }
}

const CALAMITY: &str =
    "のぞむなら、場に出ているスタジアムをトラッシュする。その場合、120ダメージ追加。";
const STURDY: &str = "このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、きぜつせず、残りHPが「10」の状態で場に残る。";

/// `base` ダメージ＋の [`CALAMITY`] を、スタジアム `stadium` の出ている場で `defender` に使ったあと。`discard`
/// なら、スタジアムをトラッシュして 120 ダメージを足す。
fn after_calamity(
    base: u16,
    discard: bool,
    stadium: &str,
    tool: &str,
    defender: Pokemon,
    counters: u16,
) -> Game {
    const FIELD: CardId = CardId(7);
    let mut user = fighter(HOLDER, "ワザのポケモン");
    user.attacks = vec![attack(Some((base, Some(DamageMark::Plus))), CALAMITY)];
    let defending = pokemon(defender.id).counters(counters);
    let cards = db(vec![
        CardData::Pokemon(user),
        CardData::Pokemon(fighter(PLAIN, "ふつうのポケモン")),
        CardData::Pokemon(defender),
        energy(FIRE.0),
        trainer(CARD.0, TrainerKind::Tool, tool),
        trainer(FIELD.0, TrainerKind::Stadium, stadium),
    ]);
    let you = Side::new().active(HOLDER).stadium(FIELD);
    let opponent = Side::new().active(defending.tools([CARD])).bench(PLAIN);
    let mut game = Scenario::new(cards)
        .you(you.prizes([FIRE; 3]).deck([FIRE; 5]))
        .opponent(opponent.prizes([FIRE; 3]).deck([FIRE; 5]))
        .build();
    game.use_attack(0);
    if discard {
        game.yes();
    } else {
        game.no();
    }
    let _ = game.waiting();
    game
}

fn defender(hp: u16, stage: Stage) -> Pokemon {
    let mut defender = basic(NAMED.0, "うけるポケモン", hp);
    defender.stage = stage;
    if stage != Stage::Basic {
        defender.evolves_from = Some("ふつうのポケモン".to_owned());
    }
    defender
}

/// 「きぜつせず、残りHPが「10」の状態で場に残る」が働いたら、同じワザでスタジアムがなくなって最大 HP が
/// 下がっても残る。働かなかったら、最大 HP が下がったときにきぜつする（公式 Q&A のトドロクツキex
/// 「カラミティストーム」と、げんきのハチマキ、エキサイトスタジアム、ピカチュウex「がんばりハート」）。
#[test]
fn a_survivor_stays_when_the_attack_lowers_its_max_hp() {
    let stadium = "おたがいの場のたねポケモン全員の最大HPは、それぞれ「＋30」される。";
    let mut sturdy = defender(200, Stage::Basic);
    sturdy.abilities.push(ability(STURDY));

    let game = after_calamity(110, true, stadium, NOT_TESTED, sturdy.clone(), 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(19));
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 0);

    // 230 に届かない 220 ダメージ。
    let game = after_calamity(100, true, stadium, NOT_TESTED, sturdy.clone(), 0);
    assert!(game.ids(OPPONENT, Zone::Discard).contains(&NAMED));

    // スタジアムが残れば、ダメカンは 22 個（公式 Q&A のケッキングex）。
    let game = after_calamity(230, false, stadium, NOT_TESTED, sturdy, 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(22));

    // どうぐの効果で残ったときも同じ。
    let tool = "このカードをつけているポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつするとき、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。";
    let plain = defender(200, Stage::Basic);
    let game = after_calamity(110, true, stadium, tool, plain, 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(19));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);
}

/// 残り HP 以上のダメージを与えても、同じワザで、最大 HP を下げていたスタジアムがなくなって残り HP ができたら、
/// きぜつしない（公式 Q&A のトドロクツキex「カラミティストーム」とグラビティーマウンテン）。
#[test]
fn a_pokemon_is_not_knocked_out_when_the_attack_restores_its_max_hp() {
    let stadium = "おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。";
    let stage2 = || defender(330, Stage::Stage2);
    let game = after_calamity(100, true, stadium, NOT_TESTED, stage2(), 10);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(32));
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 0);
    // トラッシュしなければ、残り HP がなくなる。
    let game = after_calamity(220, false, stadium, NOT_TESTED, stage2(), 10);
    assert!(game.ids(OPPONENT, Zone::Discard).contains(&NAMED));
}

/// どうぐの効果をなくすスタジアムが、ダメージのあとにワザの効果でなくなっても、「ワザのダメージを受けたとき」の
/// どうぐは働かない（公式 Q&A のゴツゴツメット、ツールジャマー、れんげきウーラオスV「ひるがえす」）。
#[test]
fn a_tool_does_not_work_after_the_attack_discards_the_stadium_negating_it() {
    let negates =
        "おたがいのポケモン全員についている「ポケモンのどうぐ」の効果は、すべてなくなる。";
    let tool = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を2枚引く。";
    for (stadium, discard, drawn) in [
        (negates, true, 0),
        (negates, false, 0),
        (NOT_TESTED, true, 2),
    ] {
        let target = defender(330, Stage::Basic);
        let game = after_calamity(100, discard, stadium, tool, target, 0);
        // 次の番の始めに 1 枚引く。
        assert_eq!(count(&game, OPPONENT, Zone::Hand), drawn + 1);
    }
}

/// 山札からつける先のポケモンがいなければ、山札を見ずに終え、切らない（公式 Q&A のパチリス「すりすりはつでん」と
/// ミュウ）。
#[test]
fn the_deck_is_not_searched_without_a_pokemon_to_attach_to() {
    for text in [
        "自分の山札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。そして山札を切る。",
        "自分の山札からエネルギーを1枚選び、ベンチポケモンにつける。そして山札を切る。",
    ] {
        for (benched, shuffled) in [(true, 1), (false, 0)] {
            let mut you = plain().active(HOLDER);
            if benched {
                you = you.bench(PLAIN);
            }
            let mut game = with_attack(text, you, plain()).build();
            game.use_attack(0);
            assert_eq!(game.waiting().0 == YOU, benched, "{text}");
            while game.waiting().0 == YOU {
                let first = game.decision().choices()[0];
                game.apply(first);
            }
            assert_eq!(shuffles(&mut game), shuffled, "{text}");
        }
    }
}
