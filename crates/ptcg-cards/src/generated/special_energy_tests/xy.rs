//! XY 期の特殊エネルギー（#346）。

use super::*;

/// 決まったタイプのポケモンにだけつけられ、相手の「ポケモンEX」からダメージを受けるとダメカンをのせる。
#[effect_test(
    "このカードは悪ポケモンにしかつけられず、ついているかぎり悪エネルギー1個ぶんとしてはたらく。 このカードをつけている悪ポケモンが、バトル場で相手の「ポケモンEX」からワザのダメージを受けるたび、ワザを使った「ポケモンEX」にダメカンを2個のせる。 （このカードが悪ポケモン以外についているなら、トラッシュする。）"
)]
fn a_bad_energy_hurts_the_attacking_ex() {
    let text = "このカードは悪ポケモンにしかつけられず、ついているかぎり悪エネルギー1個ぶんとしてはたらく。 このカードをつけている悪ポケモンが、バトル場で相手の「ポケモンEX」からワザのダメージを受けるたび、ワザを使った「ポケモンEX」にダメカンを2個のせる。 （このカードが悪ポケモン以外についているなら、トラッシュする。）";
    let hurt = |tags: &[CardTag]| {
        let mut table = Table::new(text).holder(Darkness, Stage::Basic);
        table.holder.hp = ptcg_engine::Hp(300);
        table.fighter.tags = CardTags::new(tags.iter().copied()).unwrap();
        let mut game = table.attached([SPECIAL]);
        game.end_turn();
        game.use_attack(0);
        game.decision();
        game.damage_counters(OPPONENT).0
    };
    assert_eq!(hurt(&[CardTag::OldEx, CardTag::RuleBox]), 2);
    assert_eq!(hurt(&[]), 0);
    let you = Side::new().active(HOLDER).hand([SPECIAL]);
    let mut fire = Table::new(text).game(you, Side::new().active(FIGHTER));
    assert!(!can_attach(&mut fire, SPECIAL));
}

/// きぜつしたポケモンだけが手札にもどり、ついていたカードはトラッシュされる。
#[effect_test(
    "このカードは水ポケモンにしかつけられず、ついているかぎり水エネルギー1個ぶんとしてはたらく。 このカードをつけている水ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。） （このカードが水ポケモン以外についているなら、トラッシュする。）"
)]
fn a_splash_energy_returns_the_knocked_out_pokemon() {
    let text = "このカードは水ポケモンにしかつけられず、ついているかぎり水エネルギー1個ぶんとしてはたらく。 このカードをつけている水ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。） （このカードが水ポケモン以外についているなら、トラッシュする。）";
    let table = Table::new(text).holder(Water, Stage::Basic);
    let mut game = table.attached([SPECIAL]);
    game.end_turn();
    game.use_attack(0);
    game.decision();
    assert!(game.ids(YOU, Zone::Hand).contains(&HOLDER));
    assert_eq!(game.ids(YOU, Zone::Discard), [SPECIAL]);
}

/// 炎エネルギーとして働き、自身のワザでトラッシュされたら、つけなおす。
#[effect_test(
    "このカードは炎ポケモンにしかつけられず、ついているかぎり炎エネルギー1個ぶんとしてはたらく。 このカードをつけている炎ポケモンのワザで、このカードがトラッシュされたなら、ダメージや効果のあと、もとのポケモンにつけなおす。 （このカードが炎ポケモン以外についているなら、トラッシュする。）"
)]
fn a_burning_energy_is_attached_again() {
    let text = "このカードは炎ポケモンにしかつけられず、ついているかぎり炎エネルギー1個ぶんとしてはたらく。 このカードをつけている炎ポケモンのワザで、このカードがトラッシュされたなら、ダメージや効果のあと、もとのポケモンにつけなおす。 （このカードが炎ポケモン以外についているなら、トラッシュする。）";
    let table = Table::new(text).attack(&[Fire], 0, DISCARD_ALL);
    let mut game = table.attached([SPECIAL]);
    game.use_attack(0);
    game.decision();
    assert_eq!(energies(&game, YOU), [SPECIAL]);
}

/// 「アクア団」のポケモンにだけつけられ、2 個ぶんになり、つけた番の終わりにトラッシュする。
#[effect_test(
    "このカードは「アクア団」のポケモンにしかつけられず、つけた番の終わりにトラッシュする。 このカードはポケモンについているかぎり、水エネルギー2個ぶんとしてはたらく。 （このカードが「アクア団」のポケモン以外についているなら、トラッシュする。）"
)]
fn a_team_energy_lasts_one_turn() {
    let text = "このカードは「アクア団」のポケモンにしかつけられず、つけた番の終わりにトラッシュする。 このカードはポケモンについているかぎり、水エネルギー2個ぶんとしてはたらく。 （このカードが「アクア団」のポケモン以外についているなら、トラッシュする。）";
    let game = |name: &str| {
        let mut table = Table::new(text).attack(&[Water, Water], 10, "");
        table.holder.name = name.to_owned();
        let you = Side::new().active(HOLDER).bench(FIGHTER).hand([SPECIAL]);
        table.game(you, Side::new().active(FIGHTER))
    };
    let mut aqua = game("アクア団のためす");
    attach(SPECIAL, None, &mut aqua);
    assert_eq!(aqua.offered_attacks(), [0]);
    aqua.end_turn();
    aqua.decision();
    assert_eq!(aqua.ids(YOU, Zone::Discard), [SPECIAL]);
    assert!(!can_attach(&mut game("マグマ団のためす"), SPECIAL));
}

/// 草ポケモンに手札からつけたときに回復する。
#[effect_test(
    "このカードは草ポケモンにしかつけられず、ついているかぎり草エネルギー1個ぶんとしてはたらく。 このカードを手札から草ポケモンにつけたとき、そのポケモンのHPを「30」回復する。 （このカードが草ポケモン以外についているなら、トラッシュする。）"
)]
fn a_herb_energy_heals_when_attached() {
    let text = "このカードは草ポケモンにしかつけられず、ついているかぎり草エネルギー1個ぶんとしてはたらく。 このカードを手札から草ポケモンにつけたとき、そのポケモンのHPを「30」回復する。 （このカードが草ポケモン以外についているなら、トラッシュする。）";
    let you = Side::new()
        .active(pokemon(HOLDER).counters(5))
        .hand([SPECIAL]);
    let table = Table::new(text).holder(Grass, Stage::Basic);
    let mut game = table.game(you, Side::new().active(FIGHTER));
    attach(SPECIAL, None, &mut game);
    game.decision();
    assert_eq!(game.damage_counters(YOU).0, 2);
}

/// 相手が自分の番につけたとき、「つけた番の終わり」はその番の終わり（公式 Q&A のブルンゲル「おせっかい」と
/// 「ダブルアクアエネルギー」、イオルブと「トリプル加速エネルギー」）、「自分の番の終わり」はついているポケモンの
/// 持ち主の次の番の終わり（公式 Q&A のネイティオと「イグニッションエネルギー」）。
#[test]
fn an_energy_attached_by_the_opponent_ends_on_the_written_turn() {
    let aqua = "このカードは「アクア団」のポケモンにしかつけられず、つけた番の終わりにトラッシュする。 このカードはポケモンについているかぎり、水エネルギー2個ぶんとしてはたらく。 （このカードが「アクア団」のポケモン以外についているなら、トラッシュする。）";
    let triple = "このカードは、進化ポケモンにしかつけられず、つけた番の終わりにトラッシュする。 このカードはポケモンについているかぎり無色エネルギー3個ぶんとしてはたらく。 （このカードが進化ポケモン以外についているなら、トラッシュする。）";
    let ignition = "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。進化ポケモンについているなら、無色エネルギー3個ぶんとしてはたらく。";
    for (text, lasts) in [(aqua, false), (triple, false), (ignition, true)] {
        let mut table = Table::new(text).holder(Water, Stage::Stage1).fighter(
            "相手のトラッシュからエネルギーを3枚選び、相手のポケモンに好きなようにつける。",
        );
        table.holder.name = "アクア団のためす".to_owned();
        let opponent = Side::new().active(HOLDER).discard([SPECIAL]);
        let mut game = table.game(Side::new().active(FIGHTER), opponent);
        game.use_attack(0);
        while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        let left = |game: &Game| game.active(OPPONENT).energies().len();
        assert_eq!(left(&game), usize::from(lasts), "{text}");
        game.end_turn();
        game.decision();
        assert_eq!(left(&game), 0, "{text}");
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [SPECIAL]);
    }
}
