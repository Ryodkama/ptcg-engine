//! 生成した特性とトレーナーズの登録が、対戦で働くことを確かめるテスト。効果の中身は句の型ごとの
//! テスト（`tools/assemble`）で確かめる。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, PokemonSpec, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, Choice, DamageCounters, DecisionKind, PlayerId, SpecialCondition, Stage,
    TrainerKind, Zone,
};

use super::{generated_abilities, generated_trainers};
use crate::data::{CardData, Pokemon};
use crate::registry::{Registry, normalize};
use crate::testing::{ability, attack, basic, db, energy, trainer};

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

/// 手で書いた型が当てはまる効果文は、生成しない。残っていれば生成し直していない。
#[test]
fn no_generated_usage_text_has_a_hand_written_registration() {
    let registry = Registry::hand_written().unwrap();
    let text = |key: &str| normalize(&key.replace("{card_name}", "なまえ"));
    for key in generated_abilities().map(|g| g.key()) {
        let found = registry.abilities.resolve(&text(key)).unwrap();
        assert!(found.is_none(), "手で書いた登録が当てはまる: {key}");
    }
    for key in generated_trainers().map(|g| g.key()) {
        let found = registry.trainers.resolve(&text(key)).unwrap();
        assert!(found.is_none(), "手で書いた登録が当てはまる: {key}");
    }
}
