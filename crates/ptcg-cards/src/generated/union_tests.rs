//! ポケモンV-UNION（#195）が、カードの効果文どおりに対戦で働くことのテスト。場への出し方は、エンジンのテスト
//! （`play/tests/union.rs`）で確かめる。

use ptcg_engine::testing::{OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, DamageMark, DecisionKind, EnergyType, PrizeCount, Stage,
    TrainerKind, Zone,
};

use super::more_tests::{
    CARD, FIRE, PLAIN, USER, WATER, assert_main, count, energies, foe, plain_card, scenario_with,
    side, user,
};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, basic, trainer};

/// 「左上」「右上」「左下」「右下」。
pub(super) const PARTS: [CardId; 4] = [CardId(101), CardId(102), CardId(103), CardId(104)];

const GAIN: &str = "自分のトラッシュから水エネルギーを2枚まで選び、このポケモンにつける。";
const WHEEL: &str =
    "このポケモンについているエネルギーをすべてトラッシュし、その枚数×100ダメージ。";
const SHADOW: &str = "このポケモンは、相手が手札からグッズを出して使ったとき、その効果を受けない。";
const NANU: &str = "自分のトラッシュにある悪タイプのたねポケモン1枚を、自分の場のポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。";
const SHELL: &str = "このポケモンが受けるワザのダメージは「-30」される。";
const COLOGNE: &str = "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。（新しくバトル場に出したポケモンもふくむ。）";

pub(super) fn parts() -> Vec<CardData> {
    let part = |id: CardId| {
        let pokemon = Pokemon {
            stage: Stage::VUnion,
            prizes: PrizeCount(3),
            union_parts: PARTS.to_vec(),
            tags: CardTags::new([CardTag::RuleBox, CardTag::V, CardTag::VUnion]).unwrap(),
            abilities: vec![ability(SHADOW)],
            attacks: vec![
                attack(None, GAIN),
                attack(Some((100, Some(DamageMark::Times))), WHEEL),
            ],
            ..basic(id.0, "ためすV-UNION", 300)
        };
        CardData::Pokemon(pokemon)
    };
    PARTS.map(part).to_vec()
}

fn with_union(side: Side) -> Side {
    side.active(pokemon(PARTS[0]).united_with(PARTS[1..].iter().copied()))
}

/// トラッシュのエネルギーをつけ、次の番に、ついている枚数だけダメージを与える。
#[test]
fn a_union_uses_its_attacks() {
    let you = with_union(side()).discard([WATER, FIRE]).deck([FIRE; 5]);
    let mut game = scenario_with(user(), plain_card(), parts(), you, foe()).build();
    game.use_attack(0);
    let water = game.state().zones(YOU).discard()[0];
    game.choose(water);
    // 水エネルギーは 1 枚だけなので、選び終わる。
    assert_main(&mut game, OPPONENT);
    assert_eq!(energies(&game, YOU), 1);
    game.end_turn();
    game.use_attack(1);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT).0, 10);
    assert_eq!(
        (energies(&game, YOU), count(&game, YOU, Zone::Discard)),
        (0, 2)
    );
}

/// 相手のグッズの効果を受けない。
#[test]
fn a_union_is_not_affected_by_items() {
    for immune in [true, false] {
        let opponent = if immune {
            with_union(side())
        } else {
            side().active(USER)
        };
        let mut holder = user();
        holder.abilities.push(ability(SHELL));
        let card = trainer(CARD.0, TrainerKind::Item, COLOGNE);
        let you = side().active(PLAIN).hand([CARD]).deck([FIRE; 5]);
        let opponent = opponent.deck([FIRE; 5]);
        let mut game = scenario_with(holder, card, parts(), you, opponent).build();
        let card = game.in_hand(YOU, CARD);
        if game.offers(Choice::Play { card }) {
            game.play(CARD);
            assert_main(&mut game, YOU);
        }
        let view = game.state().observe(YOU);
        let active = view.player(OPPONENT).active().unwrap();
        assert_eq!(active.stats().unwrap().abilities_active(), immune);
    }
}

/// 「クチナシ」で入れ替えると、4 枚ともトラッシュし、ついているカードだけを引きつぐ。
#[test]
fn a_union_replaced_by_a_supporter_is_discarded_whole() {
    let mut dark = user();
    dark.pokemon_type = EnergyType::Darkness;
    let card = trainer(CARD.0, TrainerKind::Supporter, NANU);
    let union = pokemon(PARTS[0]).united_with(PARTS[1..].iter().copied());
    let you = side()
        .active(union.energies([WATER]))
        .discard([USER])
        .hand([CARD])
        .deck([FIRE; 5]);
    let mut game = scenario_with(dark, card, parts(), you, foe()).build();
    game.play(CARD);
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    let active = game.active(YOU);
    assert_eq!(game.id_of(active.card()), USER);
    assert_eq!(
        (active.united_with().len(), active.energies().len()),
        (0, 1)
    );
    let mut discard = game.ids(YOU, Zone::Discard);
    discard.retain(|id| PARTS.contains(id));
    discard.sort_unstable();
    assert_eq!(discard, PARTS);
    assert_eq!(game.state().check_invariants(), Ok(()));
}
