//! サン＆ムーン期までの特殊エネルギー（#344）。

use super::*;

const RECYCLED: &str = "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。";

/// `energies` のついた [`HOLDER`] が、`text` の GX ではないワザを使えるタイプ。どれも 1 個のワザ。
fn types_paid(text: &str) -> Vec<EnergyType> {
    let types = [
        Grass, Fire, Water, Lightning, Psychic, Fighting, Darkness, Metal,
    ];
    let types = types.into_iter().chain([EnergyType::Fairy]);
    let paid = |energy_type: &EnergyType| {
        let table = Table::new(text).attack(&[*energy_type], 10, "");
        !table.usable([SPECIAL]).is_empty()
    };
    let paid = types.filter(paid).collect();
    let two = Table::new(text).attack(&[Colorless; 2], 10, "");
    assert!(two.usable([SPECIAL]).is_empty());
    paid
}

/// 効果でつけたときや、進化したあとには、ダメカンをのせない。
#[effect_test(
    "このカードを手札からポケモンにつけたとき、そのポケモンにダメカンを1個のせる。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。"
)]
fn attaching_the_rainbow_places_a_counter() {
    let text = "このカードを手札からポケモンにつけたとき、そのポケモンにダメカンを1個のせる。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。";
    let you = Side::new().active(HOLDER).bench(FIGHTER).hand([SPECIAL]);
    let mut game = Table::new(text)
        .attack(&[Water], 10, "")
        .game(you, Side::new().active(FIGHTER));
    attach(SPECIAL, None, &mut game);
    assert_eq!(game.offered_attacks(), [0]);
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(0));
    assert_eq!(types_paid(text).len(), 9);
}

#[effect_test(
    "このカードは、ポケモンについているかぎり、草炎水の3つのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。"
)]
fn grass_fire_or_water() {
    let text = "このカードは、ポケモンについているかぎり、草炎水の3つのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。";
    assert_eq!(types_paid(text), [Grass, Fire, Water]);
}

#[effect_test(
    "このカードは、ポケモンについているかぎり、雷超鋼の3つのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。"
)]
fn lightning_psychic_or_metal() {
    let text = "このカードは、ポケモンについているかぎり、雷超鋼の3つのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。";
    assert_eq!(types_paid(text), [Lightning, Psychic, Metal]);
}

#[effect_test(
    "このカードは、ポケモンについているかぎり、闘悪フェアリーの3つのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。"
)]
fn fighting_darkness_or_fairy() {
    let text = "このカードは、ポケモンについているかぎり、闘悪フェアリーの3つのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。";
    assert_eq!(types_paid(text), [Fighting, Darkness, EnergyType::Fairy]);
}

#[effect_test(
    "このカードは、無色エネルギー1個ぶんとしてはたらく。 ポケモンについているかぎり、水雷闘鋼の4つのタイプのエネルギー1個ぶんとしてはたらく。"
)]
fn water_lightning_fighting_or_metal() {
    let text = "このカードは、無色エネルギー1個ぶんとしてはたらく。 ポケモンについているかぎり、水雷闘鋼の4つのタイプのエネルギー1個ぶんとしてはたらく。";
    assert_eq!(types_paid(text), [Water, Lightning, Fighting, Metal]);
}

/// 1 枚を 2 つのタイプぶんとしては数えない。
#[effect_test(
    "このカードは、無色エネルギー1個ぶんとしてはたらく。 ポケモンについているかぎり、草炎超悪の4つのタイプのエネルギー1個ぶんとしてはたらく。"
)]
fn grass_fire_psychic_or_darkness() {
    let text = "このカードは、無色エネルギー1個ぶんとしてはたらく。 ポケモンについているかぎり、草炎超悪の4つのタイプのエネルギー1個ぶんとしてはたらく。";
    assert_eq!(types_paid(text), [Grass, Fire, Psychic, Darkness]);
    let table = || Table::new(text).attack(&[Grass, Psychic], 10, "");
    assert!(table().usable([SPECIAL]).is_empty());
    assert_eq!(table().usable([SPECIAL, SPECIAL]), [0]);
    assert!(table().usable([SPECIAL, FIRE]).is_empty());
}

#[effect_test(
    "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、自分のポケモン（「ポケモンGX・EX」をのぞく）についているとき、自分のサイドの残り枚数が相手のサイドの残り枚数より多いなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。"
)]
fn two_units_while_behind_on_prizes() {
    let text = "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、自分のポケモン（「ポケモンGX・EX」をのぞく）についているとき、自分のサイドの残り枚数が相手のサイドの残り枚数より多いなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。";
    let usable = |tags: &[CardTag], theirs: usize| {
        let mut table =
            Table::new(text)
                .attack(&[Colorless], 10, "")
                .attack(&[Water, Grass], 10, "");
        table.holder.tags = CardTags::new(tags.iter().copied()).unwrap();
        let you = Side::new().active(pokemon(HOLDER).energies([SPECIAL]));
        let on = Side::new().active(FIGHTER).prizes(vec![FIRE; theirs]);
        let scene = table.scenario().you(you.prizes([FIRE; 4]));
        scene.opponent(on).build().offered_attacks()
    };
    assert_eq!(usable(&[], 3), [0, 1]);
    assert_eq!(usable(&[], 4), [0]);
    assert_eq!(usable(&[CardTag::Gx, CardTag::RuleBox], 3), [0]);
}

/// 2 進化ポケモンの数は、このカードがついているポケモンも数える。
#[effect_test(
    "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、2進化ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらき、自分の場に2進化ポケモンが3匹以上いるなら、すべてのタイプのエネルギー4個ぶんとしてはたらく。"
)]
fn four_units_with_three_stage_2_pokemon() {
    let text = "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、2進化ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらき、自分の場に2進化ポケモンが3匹以上いるなら、すべてのタイプのエネルギー4個ぶんとしてはたらく。";
    let usable = |stage, bench: usize| {
        let table = Table::new(text)
            .holder(Fire, stage)
            .attack(&[Colorless], 10, "")
            .attack(&[Water], 10, "")
            .attack(&[Water, Grass, Metal, Psychic], 10, "");
        let you = Side::new().active(pokemon(HOLDER).energies([SPECIAL]));
        let you = (0..bench).fold(you, |side, _| side.bench(HOLDER));
        table
            .game(you, Side::new().active(HOLDER))
            .offered_attacks()
    };
    assert_eq!(usable(Stage::Stage2, 2), [0, 1, 2]);
    // 相手の場の 2 進化ポケモンは数えない。
    assert_eq!(usable(Stage::Stage2, 1), [0, 1]);
    assert_eq!(usable(Stage::Stage1, 2), [0]);
}

/// 場からトラッシュされるときだけ、手札にもどる。
#[effect_test(
    "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。"
)]
fn a_discarded_energy_returns_to_the_hand() {
    let game = |stadium: bool| {
        let you = Side::new().active(pokemon(HOLDER).energies([SPECIAL, FIRE]));
        let you = you.hand([SPECIAL]);
        let you = if stadium { you.stadium(CARD) } else { you };
        let mut game = Table::new(RECYCLED)
            .card(TrainerKind::Stadium, TEMPLE)
            .attack(&[], 0, DISCARD_ALL)
            .game(you, Side::new().active(FIGHTER));
        game.use_attack(0);
        game.decision();
        game
    };
    let returned = game(false);
    assert_eq!(returned.ids(YOU, Zone::Hand), [SPECIAL, SPECIAL]);
    assert_eq!(returned.ids(YOU, Zone::Discard), [FIRE]);
    // 手札にもどったカードは、相手も知っている。
    let seen = returned.state().observe(OPPONENT);
    assert_eq!(seen.player(YOU).hand().known().len(), 1);
    // 効果がなくなっていれば、もどらない（公式 Q&A のヨノワール「ゴーストブリーチ」）。
    let kept = game(true);
    assert_eq!(kept.ids(YOU, Zone::Hand), [SPECIAL]);
    assert_eq!(kept.ids(YOU, Zone::Discard), [SPECIAL, FIRE]);
}

#[effect_test(
    "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。"
)]
fn a_knocked_out_pokemon_returns_the_energy() {
    let active = pokemon(HOLDER).energies([SPECIAL, FIRE]);
    let on = Side::new().active(active).bench(FIGHTER);
    let you = Side::new().active(FIGHTER);
    let mut game = Table::new(RECYCLED).game(you, on);
    game.use_attack(0);
    game.decision();
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [SPECIAL]);
    let mut discarded = game.ids(OPPONENT, Zone::Discard);
    discarded.sort_unstable();
    assert_eq!(discarded, [HOLDER, FIRE]);
}

#[effect_test(
    "このカードは、無色エネルギー1個ぶんとしてはたらく。 このカードを手札からバトルポケモンにつけたとき、このカードをつけたポケモンをベンチポケモンと入れ替える。"
)]
fn attaching_to_the_active_pokemon_switches_it() {
    let text = "このカードは、無色エネルギー1個ぶんとしてはたらく。 このカードを手札からバトルポケモンにつけたとき、このカードをつけたポケモンをベンチポケモンと入れ替える。";
    let scene = |you: Side| {
        let you = you.active(HOLDER).hand([SPECIAL]);
        Table::new(text).game(you, Side::new().active(FIGHTER))
    };
    let mut game = scene(Side::new().bench(FIGHTER).bench(BASE));
    attach(SPECIAL, None, &mut game);
    assert_eq!(offered(&mut game), [FIGHTER, BASE]);
    choose(&mut game, BASE);
    game.decision();
    assert_eq!(active(&game, YOU), BASE);
    // ベンチにつけたときと、ベンチがいないときは、入れ替えない。
    let mut game = scene(Side::new().bench(FIGHTER));
    attach(SPECIAL, Some(0), &mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(active(&game, YOU), HOLDER);
    let mut game = scene(Side::new());
    attach(SPECIAL, None, &mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

#[effect_test(
    "このカードは超ポケモンにしかつけられず、ついているかぎり超エネルギー1個ぶんとしてはたらく。 このカードをつけている超ポケモンのにげるために必要なエネルギーは、2個ぶん少なくなる。 （このカードが超ポケモン以外についているなら、トラッシュする。）"
)]
fn a_psychic_pokemon_retreats_for_two_less() {
    let text = "このカードは超ポケモンにしかつけられず、ついているかぎり超エネルギー1個ぶんとしてはたらく。 このカードをつけている超ポケモンのにげるために必要なエネルギーは、2個ぶん少なくなる。 （このカードが超ポケモン以外についているなら、トラッシュする。）";
    for (cost, free) in [(2, true), (4, false)] {
        let mut table = Table::new(text)
            .holder(Psychic, Stage::Basic)
            .attack(&[Psychic], 10, "");
        table.holder.retreat = RetreatCost(cost);
        let mut game = table.attached([SPECIAL]);
        assert_eq!(game.offered_attacks(), [0]);
        assert_eq!(game.offers(Choice::Retreat), free);
    }
    let you = Side::new().active(HOLDER).hand([SPECIAL]);
    let mut game = Table::new(text).game(you, Side::new().active(FIGHTER));
    assert!(!can_attach(&mut game, SPECIAL));
}
