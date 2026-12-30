//! 手札からエネルギーをつけたときに、同時に働く効果と使える特性の順番（#217）。

use ptcg_engine::{AbilityIndex, TriggerTiming};

use super::*;

const MEDICAL: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、そのポケモンのHPを「30」回復する。";
const JET: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からベンチポケモンにつけたとき、このカードをつけたポケモンを、バトルポケモンと入れ替える。";
const MAGEARNA: &str = "このポケモンがバトル場にいるかぎり、自分の手札からエネルギーをポケモンにつけるたび、そのポケモンのHPを「90」回復する。";
const GENGAR: &str = "このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。";
const MINUN: &str = "自分の場に「プラスル」がいるなら、はたらく。このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを2個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
const METEOR: &str = "自分の番に、このポケモンがベンチにいるなら、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。このポケモンをバトルポケモンと入れ替える。";
pub(super) const CURSED_LAND: &str = "このポケモンがバトル場にいるかぎり、相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、すべてなくなる。";

const ORDER: DecisionKind = DecisionKind::TriggerOrder {
    timing: TriggerTiming::OnAttachEnergy,
};

pub(super) fn special(id: CardId, name: &str, text: &str) -> CardData {
    CardData::SpecialEnergy(SpecialEnergy {
        id,
        name: name.to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: text.to_owned(),
    })
}

/// 特性が `text` の、HP 300 のたねポケモン。
fn gifted(id: CardId, name: &str, text: &str) -> CardData {
    let mut pokemon = named(id, name, 300);
    pokemon.abilities.push(ability(text));
    CardData::Pokemon(pokemon)
}

fn attach(game: &mut Game, id: CardId, to: CardIdx) {
    let energy = game.in_hand(YOU, id);
    game.apply(Choice::Attach { energy, to });
}

fn order(game: &mut Game, id: CardId) {
    assert_eq!(game.waiting(), (YOU, ORDER));
    must_pick(game, id);
}

/// 「つけるたび」の特性と「つけたとき」の特殊エネルギーの順番は、つけたプレイヤーが選ぶ。
#[test]
fn an_ability_and_the_energy_are_ordered_by_the_player_who_attached() {
    let medical = || special(FIRST, "ためすメディカル", MEDICAL);
    // 特性、つける前のダメカン、特性を先にしたときと、あとにしたときのダメカン。
    for (text, own, before, ability_first, energy_first) in [
        // 90 と 30 を回復する。
        (MAGEARNA, true, 14, 2, 2),
        // ダメカンが 1 個のとき、先に回復すると 2 個残る。
        (GENGAR, false, 1, 0, 2),
        (MINUN, false, 1, 0, 2),
    ] {
        for (first, left) in [(HOLDER, ability_first), (FIRST, energy_first)] {
            let cards = vec![medical(), named_card(SECOND, "プラスル")];
            let active = if own { HOLDER } else { PLAIN };
            let you = Side::new()
                .active(pokemon(active).counters(before))
                .hand([FIRST]);
            let opponent = Side::new().active(PLAIN);
            let opponent = if own {
                opponent
            } else {
                opponent.bench(HOLDER).bench(SECOND)
            };
            let mut game = place(cards, with_ability(text), no_card(), you, opponent).build();
            let to = game.active(YOU).card();
            attach(&mut game, FIRST, to);
            order(&mut game, first);
            main_phase(&mut game);
            assert_eq!(counters(&game, YOU), left, "{text}");
        }
    }
}

/// `METEOR` のポケモンがベンチにいて、`hand` を持つ場面。
fn meteor(cards: Vec<CardData>, benched: PokemonSpec, hand: CardId, opponent: Side) -> Game {
    let you = Side::new().active(PLAIN).bench(benched).hand([hand, hand]);
    place(cards, with_ability(METEOR), no_card(), you, opponent).build()
}

fn attach_to_bench(game: &mut Game, id: CardId) -> Choice {
    let to = game.bench(YOU, 0).card();
    attach(game, id, to);
    Choice::UseAbility {
        pokemon: to,
        ability: AbilityIndex(0),
    }
}

/// つけたあと、ほかの行動をするまで使える。バトル場では使えない。
#[effect_test(
    "自分の番に、このポケモンがベンチにいるなら、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。このポケモンをバトルポケモンと入れ替える。"
)]
fn attaching_to_the_benched_pokemon_lets_it_switch() {
    let mut game = meteor(Vec::new(), HOLDER.into(), FIRE, plain());
    let used = attach_to_bench(&mut game, FIRE);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(game.offers(used));
    game.apply(used);
    main_phase(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), HOLDER);
    assert!(!game.offers(used));

    let you = Side::new().active(HOLDER).bench(PLAIN).hand([FIRE]);
    let holder = with_ability(METEOR);
    let mut game = place(Vec::new(), holder, no_card(), you, plain()).build();
    let pokemon = game.active(YOU).card();
    attach(&mut game, FIRE, pokemon);
    let used = Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    };
    assert!(!game.offers(used));
}

/// 特殊エネルギーの入れ替えと重なっても、バトル場に出るのは 1 回。
#[test]
fn a_jet_energy_and_the_ability_switch_only_once() {
    for ability_first in [true, false] {
        let jet = vec![special(FIRST, "ためすジェット", JET)];
        let mut game = meteor(jet, HOLDER.into(), FIRST, plain());
        let used = attach_to_bench(&mut game, FIRST);
        assert_eq!(game.waiting(), (YOU, ORDER));
        assert!(game.offers(used));
        if ability_first {
            game.apply(used);
        } else {
            order(&mut game, FIRST);
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.id_of(game.active(YOU).card()), HOLDER);
        assert_eq!(on_bench(&game, YOU).len(), 1);
        assert!(!game.offers(used));
    }
}

/// 先にダメカンをのせると、特性がなくなって使えない（公式 Q&A のディンルーex「じゅばくのだいち」、マイナン
/// 「バディパルス」とメテノ「ぶっとびメテオ」）。
#[test]
fn counters_placed_first_can_take_the_ability_away() {
    for ability_first in [true, false] {
        let cards = vec![
            gifted(FIRST, "ためすディンルー", CURSED_LAND),
            gifted(SECOND, "マイナン", MINUN),
            named_card(THIRD, "プラスル"),
        ];
        let opponent = Side::new().active(FIRST).bench(SECOND).bench(THIRD);
        let mut game = meteor(cards, HOLDER.into(), FIRE, opponent);
        let used = attach_to_bench(&mut game, FIRE);
        assert_eq!(game.waiting(), (YOU, ORDER));
        if ability_first {
            game.apply(used);
            main_phase(&mut game);
            assert_eq!(game.id_of(game.active(YOU).card()), HOLDER);
            assert_eq!(counters(&game, YOU), 2);
        } else {
            order(&mut game, SECOND);
            main_phase(&mut game);
            assert!(!game.offers(used));
            assert_eq!(on_bench(&game, YOU), [2]);
        }
    }
}

const RAINBOW: &str = "このカードを手札からポケモンにつけたとき、そのポケモンにダメカンを1個のせる。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。";

/// 先に進化させると、ダメカンをのせない（公式 Q&A のポポッコ「ソーラーしんか」とレインボーエネルギー。#348）。
#[test]
fn evolving_first_avoids_the_counter_of_the_rainbow() {
    const SOLAR: &str = "自分の番に、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。";
    for ability_first in [true, false] {
        let after = evolution(SECOND, "しんかさき", Stage::Stage1, "ためすポケモン");
        let cards = vec![
            special(FIRST, "レインボーエネルギー", RAINBOW),
            CardData::Pokemon(after),
        ];
        let you = Side::new().active(HOLDER).hand([FIRST]);
        let you = you.deck([FIRE, SECOND, FIRE]);
        let mut game = place(cards, with_ability(SOLAR), no_card(), you, plain()).build();
        let to = game.active(YOU).card();
        attach(&mut game, FIRST, to);
        assert_eq!(game.waiting(), (YOU, ORDER));
        if ability_first {
            let used = ability_offered(&mut game).unwrap();
            game.apply(used);
        } else {
            order(&mut game, FIRST);
            activate(&mut game);
        }
        answer(&mut game, &[SECOND]);
        main_phase(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), SECOND);
        assert_eq!(counters(&game, YOU), u16::from(!ability_first));
    }
}

/// 先にダメカンをのせると、特性がなくなって使えない（公式 Q&A のフシギバナ&ツタージャGX「かがやくつる」、ミミッキュ
/// 「シャドーボックス」とレインボーエネルギー。#348）。
#[test]
fn the_counter_of_the_rainbow_can_take_the_ability_away() {
    const VINES: &str = "自分の番に、このポケモンがバトル場にいるなら、自分の手札から草エネルギーをこのポケモンにつけるたび、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    for ability_first in [true, false] {
        let cards = vec![
            special(FIRST, "レインボーエネルギー", RAINBOW),
            gifted(SECOND, "ためすディンルー", CURSED_LAND),
        ];
        let you = Side::new().active(HOLDER).hand([FIRST]);
        let opponent = Side::new().active(SECOND).bench(PLAIN);
        let mut game = place(cards, with_ability(VINES), no_card(), you, opponent).build();
        let to = game.active(YOU).card();
        attach(&mut game, FIRST, to);
        assert_eq!(game.waiting(), (YOU, ORDER));
        if ability_first {
            activate(&mut game);
            answer(&mut game, &[PLAIN]);
        } else {
            order(&mut game, FIRST);
            assert_eq!(ability_offered(&mut game), None);
        }
        main_phase(&mut game);
        let active = game.id_of(game.active(OPPONENT).card());
        assert_eq!(active, if ability_first { PLAIN } else { SECOND });
        assert_eq!(counters(&game, YOU), 1);
    }
}

/// 進化させたときに使える特性と、スタジアムの「進化させるたび」の順番も選べる（公式 Q&A のポータウンとハピナス
/// 「うみたてタマゴ」、オリーヴァ「まんたんオイル」。#348）。
#[test]
fn healing_by_evolving_is_ordered_with_the_stadium() {
    const TOWN: &str = "おたがいのプレイヤーが、それぞれ手札からポケモンを出して進化させるたび、そのポケモンにダメカンを3個のせる。";
    const OIL: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のポケモン1匹のHPを、すべて回復する。";
    for ability_first in [true, false] {
        let mut after = evolution(SECOND, "しんかさき", Stage::Stage1, "ふつうのポケモン");
        after.abilities.push(ability(OIL));
        let cards = vec![CardData::Pokemon(after)];
        let you = Side::new().active(pokemon(PLAIN).counters(2));
        let you = you.hand([CARD, SECOND]);
        let town = trainer(CARD.0, TrainerKind::Stadium, TOWN);
        let mut game = place(cards, holder(), town, you, plain()).build();
        game.play(CARD);
        let (card, target) = (game.in_hand(YOU, SECOND), game.active(YOU).card());
        game.apply(Choice::Evolve { card, target });
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        if !ability_first {
            game.done();
        }
        activate(&mut game);
        answer(&mut game, &[SECOND]);
        main_phase(&mut game);
        assert_eq!(counters(&game, YOU), if ability_first { 3 } else { 0 });
    }
}
