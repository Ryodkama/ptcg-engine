//! BREAK進化ポケモン（#331）が、カードの効果文どおりに対戦で働くことのテスト。引きつぎの細かいところは、エンジンの
//! テスト（`inherit/tests.rs`）で確かめる。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, PokemonSpec, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, CardTag, CardTags, Choice, DamageMark, DecisionKind, EnergyType,
    PlayerId, SpecialCondition, Stage, TrainerKind, Weakness, WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, FIGHTER, FIRE, PLAIN, USER, WATER, active, active_ability, assert_main, basic_energy,
    bench_counters, can_play, choose, count, energies, foe, plain_card, scenario_with, side, user,
    with_ability, with_attack,
};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, basic, trainer};

/// 「メレシー」
const LOWER: CardId = CardId(101);
/// 「メレシーBREAK」
const BREAK: CardId = CardId(102);

const METAL: CardId = CardId(103);

const PLUS: Option<DamageMark> = Some(DamageMark::Plus);
const SHURIKEN: &str = "自分の手札から水エネルギーを1枚選び、トラッシュする。その後、相手のポケモンを1匹選び、ダメカンを6個のせる。この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。";
const NEGATES: &str = "このポケモンがいるかぎり、おたがいの場のBREAK進化ポケモンの特性は、すべてなくなる(引きついだ特性も含む)。";
const BALLOON: &str = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを6個のせる。";

/// 「メレシー」と「メレシーBREAK」。下のポケモンは `lower_ability` と 50 ダメージのワザを持つ。
fn line(lower_ability: Option<&str>) -> Vec<CardData> {
    let mut lower = basic(LOWER.0, "メレシー", 80);
    lower.abilities.extend(lower_ability.map(ability));
    lower.attacks.push(attack(Some((50, None)), ""));
    let mut top = basic(BREAK.0, "メレシーBREAK", 110);
    top.stage = Stage::Break;
    top.evolves_from = Some("メレシー".to_owned());
    top.tags = CardTags::new([CardTag::Break, CardTag::RuleBox]).unwrap();
    top.attacks.push(attack(Some((20, None)), ""));
    vec![CardData::Pokemon(lower), CardData::Pokemon(top)]
}

/// 「メレシー」から進化した「メレシーBREAK」。
fn evolved() -> PokemonSpec {
    pokemon(BREAK).evolved_from([LOWER])
}

fn game(user: Pokemon, lower_ability: Option<&str>, you: Side, foe: Side) -> Game {
    scenario_with(user, plain_card(), line(lower_ability), you, foe).build()
}

fn with_text(text: &str) -> Pokemon {
    let mut user = user();
    user.attacks.push(attack(None, text));
    user
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

fn counters(game: &mut Game, player: PlayerId) -> u16 {
    game.decision();
    game.damage_counters(player).0
}

/// 進化する前のカードのワザを使える。
#[test]
fn a_break_uses_the_attacks_of_both_cards() {
    for (index, expected) in [(0, 2), (1, 5)] {
        let mut game = game(user(), None, side().active(evolved()), foe());
        let decision = game.decision();
        let is_attack =
            |choice: &&Choice| matches!(choice, Choice::Attack { .. } | Choice::AttackOf { .. });
        let attacks: Vec<Choice> = decision
            .choices()
            .iter()
            .filter(is_attack)
            .copied()
            .collect();
        assert_eq!(attacks.len(), 2);
        game.apply(attacks[index]);
        assert_eq!(counters(&mut game, OPPONENT), expected);
    }
}

/// BREAK進化ポケモンの特性だけをなくす。下のカードから引きついだ特性もなくなる（公式 Q&A のギラティナ）。
#[test]
fn giratina_negates_abilities_of_break_pokemon() {
    let mut giratina = user();
    giratina.abilities.push(ability(NEGATES));
    for (active, foe_active, works) in [
        (evolved(), USER, false),
        (evolved(), FIGHTER, true),
        (pokemon(LOWER), USER, true),
    ] {
        let you = side().active(active).hand([WATER]).deck([FIRE; 5]);
        let foe = side().active(foe_active).deck([FIRE; 5]);
        let mut game = game(giratina.clone(), Some(SHURIKEN), you, foe);
        let holder = game.active(YOU);
        let choice = Choice::UseAbility {
            pokemon: holder
                .evolved_from()
                .last()
                .copied()
                .unwrap_or(holder.card()),
            ability: AbilityIndex(0),
        };
        assert_eq!(game.offers(choice), works);
        if works {
            game.apply(choice);
            while game.waiting().1 != DecisionKind::MainAction {
                let first = game.decision().choices()[0];
                game.apply(first);
            }
            assert_eq!(counters(&mut game, OPPONENT), 6);
            assert_eq!(count(&game, YOU, Zone::Discard), 1);
            assert!(!game.offers(choice));
        }
    }
}

/// 相手の場にBREAK進化ポケモンがいるときだけ、追加する。
#[test]
fn a_break_in_play_adds_damage() {
    let text = "相手の場にBREAK進化ポケモンがいるなら、60ダメージを追加。";
    for (bench, expected) in [(evolved(), 12), (pokemon(LOWER), 6)] {
        let mut user = user();
        user.attacks.push(attack(Some((60, PLUS)), text));
        let mut game = game(user, None, side().active(USER), foe().bench(bench));
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), expected);
    }
}

#[test]
fn break_star_hits_only_break_pokemon() {
    let text = "相手のBREAK進化ポケモン全員に、それぞれ100ダメージ。［ベンチは弱点・抵抗力の計算をしない。］";
    let foe = side()
        .active(FIGHTER)
        .bench(evolved())
        .bench(LOWER)
        .deck([FIRE; 5]);
    let mut game = game(with_text(text), None, side().active(USER), foe);
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 0);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 10);
    assert_eq!(bench_counters(&game, OPPONENT, 1), 0);
}

/// 2 進化のポケモンも、山札のカードで BREAK進化できる（公式 Q&A のシンカソーダ、ポケモンブリーダーの育成）。その名前から
/// 進化する BREAK進化のカードが無い 2 進化ポケモンだけなら使えない。
#[test]
fn trainers_evolve_a_stage_2_pokemon_into_a_break() {
    let soda = "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番と、この番出したばかりのポケモンには使えない。）";
    let breeder = "自分の場のポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札からそれぞれ1枚選び、それぞれにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。）";
    let stage2 = |mut pokemon: Pokemon| {
        pokemon.stage = Stage::Stage2;
        pokemon.evolves_from = Some("しんか".to_owned());
        pokemon
    };
    for (kind, text) in [(TrainerKind::Item, soda), (TrainerKind::Supporter, breeder)] {
        let start = |active: CardId| {
            let mut cards = line(None);
            cards[0] = CardData::Pokemon(stage2(basic(LOWER.0, "メレシー", 80)));
            let you = side().active(active).hand([CARD]);
            let you = you.deck([FIRE, BREAK, FIRE]);
            let trainer = trainer(CARD.0, kind, text);
            scenario_with(stage2(user()), trainer, cards, you, foe()).build()
        };
        let mut game = start(LOWER);
        game.play(CARD);
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(active(&game, YOU), BREAK, "{text}");
        assert!(!can_play(&mut start(USER)), "{text}");
    }
}

/// 同じポケモンを選んだ回数を 1 回のダメージにまとめ、弱点は計算しない（公式 Q&A のドータクンBREAK）。
#[test]
fn gold_rain_adds_up_the_picks() {
    let text = "このポケモンについている鋼エネルギーを好きなだけトラッシュし、トラッシュした数ぶん、相手のポケモンを選ぶ（同じポケモンを2回以上選んでもよい）。その後、選んだポケモン全員に、弱点・抵抗力の計算をせず、選んだ回数×30ダメージ。";
    let you = side().active(pokemon(USER).energies([METAL, METAL, METAL, FIRE]));
    let metal = basic_energy(METAL, "鋼", EnergyType::Metal);
    let foe = foe().bench(PLAIN);
    let mut game = scenario_with(with_text(text), plain_card(), vec![metal], you, foe).build();
    game.use_attack(0);
    for _ in 0..3 {
        choose(&mut game, METAL);
    }
    if game.waiting().1 != DecisionKind::MainAction && game.offers(Choice::Done) {
        game.apply(Choice::Done);
    }
    for id in [FIGHTER, PLAIN, FIGHTER] {
        choose(&mut game, id);
    }
    assert_eq!(counters(&mut game, OPPONENT), 6);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 3);
    assert_eq!(energies(&game, YOU), 1);
}

/// 「炸裂バルーン」が働く前に山札にもどるので、きぜつしない（公式 Q&A のクロバットBREAK）。
#[effect_test(
    "のぞむなら、相手のバトルポケモンをマヒにしてよい。その場合、このポケモンと、ついているすべてのカードを、自分の山札にもどす。そして山札を切る。"
)]
fn silent_bite_returns_the_user_to_the_deck() {
    let text = "のぞむなら、相手のバトルポケモンをマヒにしてよい。その場合、このポケモンと、ついているすべてのカードを、自分の山札にもどす。そして山札を切る。";
    for yes in [true, false] {
        let mut user = user();
        user.attacks.push(attack(Some((60, None)), text));
        let hp = user.hp.0 / 10;
        let hurt = pokemon(USER).energies([FIRE]).counters(hp - 6);
        let you = side().active(hurt).bench(PLAIN).deck([WATER; 5]);
        let foe = side()
            .active(pokemon(FIGHTER).tools([CARD]))
            .deck([FIRE; 5]);
        let tool = trainer(CARD.0, TrainerKind::Tool, BALLOON);
        let mut game = scenario_with(user, tool, Vec::new(), you, foe).build();
        game.use_attack(0);
        if yes {
            game.yes()
        } else {
            game.no()
        }
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.damage_counters(OPPONENT).0, 6);
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Paralyzed), yes);
        assert_eq!(active(&game, YOU), PLAIN);
        assert_eq!(count(&game, YOU, Zone::Deck), if yes { 7 } else { 5 });
        assert_eq!(
            count(&game, OPPONENT, Zone::Prizes),
            if yes { 6 } else { 5 }
        );
    }
}

/// ダメージのあとにどうぐをトラッシュするので、「炸裂バルーン」は働かない。バトルポケモンにも弱点は計算しない
/// （公式 Q&A のバルジーナBREAK）。
#[effect_test(
    "相手のポケモン全員に、弱点・抵抗力の計算をせず、それぞれ20ダメージ。相手の場のポケモンについている「ポケモンのどうぐ」をすべてトラッシュする。"
)]
fn baleful_wings_hit_everyone_and_discard_tools() {
    let text = "相手のポケモン全員に、弱点・抵抗力の計算をせず、それぞれ20ダメージ。相手の場のポケモンについている「ポケモンのどうぐ」をすべてトラッシュする。";
    let mut user = with_text(text);
    user.weakness = Some(Weakness {
        energy_type: user.pokemon_type,
        modifier: WeaknessModifier::Times(2),
    });
    let foe = side()
        .active(pokemon(USER).tools([CARD]))
        .bench(pokemon(FIGHTER).tools([CARD]))
        .deck([FIRE; 5]);
    let you = side().active(pokemon(USER).tools([CARD]));
    let tool = trainer(CARD.0, TrainerKind::Tool, BALLOON);
    let mut game = scenario_with(user, tool, Vec::new(), you, foe).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 2);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 2);
    assert_eq!(game.damage_counters(YOU).0, 0);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD, CARD]);
    assert_eq!(game.active(YOU).tools().len(), 1);
}

#[effect_test(
    "このポケモンについているエネルギーをすべてトラッシュする。次の相手の番、このポケモンがワザのダメージを受けたとき、受けたダメージと同じ数ぶんのダメカンを、ワザを使ったポケモンにのせる。"
)]
fn the_damage_received_next_turn_is_returned() {
    let text = "このポケモンについているエネルギーをすべてトラッシュする。次の相手の番、このポケモンがワザのダメージを受けたとき、受けたダメージと同じ数ぶんのダメカンを、ワザを使ったポケモンにのせる。";
    let you = side()
        .active(pokemon(USER).energies([FIRE, WATER]))
        .deck([FIRE; 5]);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(energies(&game, YOU), 0);
    game.use_attack(0);
    assert_main(&mut game, YOU);
    assert_eq!(game.damage_counters(YOU).0, 5);
    assert_eq!(game.damage_counters(OPPONENT).0, 5);
}

/// HP が減っていなくても、特殊状態だけを回復できる（公式 Q&A のフラージェスBREAK）。どちらも無ければ使えない。
#[effect_test(
    "自分のバトルポケモンのHPを「30」回復し、特殊状態も1つ回復する。この特性は、自分の番に1回使える。"
)]
fn flower_breeze_heals_and_recovers_one_condition() {
    let text = "自分のバトルポケモンのHPを「30」回復し、特殊状態も1つ回復する。この特性は、自分の番に1回使える。";
    let poisoned = SpecialCondition::Poisoned;
    for (counters, sick, usable) in [
        (4, true, true),
        (4, false, true),
        (0, true, true),
        (0, false, false),
    ] {
        let mut holder = pokemon(USER).counters(counters);
        if sick {
            holder = holder.condition(poisoned);
        }
        let you = side().active(holder).deck([FIRE; 5]);
        let mut game = with_ability(text, you, foe()).build();
        let choice = active_ability(&game);
        assert_eq!(game.offers(choice), usable);
        if usable {
            game.apply(choice);
            assert_main(&mut game, YOU);
            assert_eq!(game.damage_counters(YOU).0, counters.saturating_sub(3));
            assert!(!has(&game, YOU, poisoned));
            assert!(!game.offers(choice));
        }
    }
}

/// ベンチの「ポケモンEX」だけを選べる。
#[test]
fn omastar_drags_out_an_old_ex() {
    let text = "相手のベンチの「ポケモンEX」を1匹選び、バトルポケモンと入れ替える。この特性は、自分の番に1回使える。";
    let mut old_ex = basic(LOWER.0, "むかしEX", 170);
    old_ex.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    for has_ex in [true, false] {
        let mut user = user();
        user.abilities.push(ability(text));
        let mut foe = foe().bench(PLAIN);
        if has_ex {
            foe = foe.bench(LOWER);
        }
        let extra = vec![CardData::Pokemon(old_ex.clone())];
        let you = side().active(USER);
        let mut game = scenario_with(user, plain_card(), extra, you, foe).build();
        let choice = active_ability(&game);
        assert_eq!(game.offers(choice), has_ex);
        if has_ex {
            game.apply(choice);
            if game.waiting().1 != DecisionKind::MainAction {
                choose(&mut game, LOWER);
            }
            assert_main(&mut game, YOU);
            assert_eq!(active(&game, OPPONENT), LOWER);
        }
    }
}

/// 引きつぐのは「ワザ・特性・弱点・抵抗力・にげる」だけ。弱点は下のカードのもので計算する。
#[test]
fn a_break_takes_weakness_from_the_lower_card() {
    let mut cards = line(None);
    if let Some(CardData::Pokemon(lower)) = cards.first_mut() {
        lower.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
    }
    let mut attacker = user();
    attacker.pokemon_type = EnergyType::Fire;
    attacker.attacks.push(attack(Some((30, None)), ""));
    let foe = side().active(evolved()).deck([FIRE; 5]);
    let mut game = scenario_with(attacker, plain_card(), cards, side().active(USER), foe).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 6);
}
