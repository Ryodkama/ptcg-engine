//! 場にいるかぎり働く効果と、とられるサイドの枚数を変える効果（#260）。Q&A は公式のもの。

use super::*;
use crate::testing::paired_stadium;

const SUMMIT: &str = "おたがいの無色ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。";
const TRENCH: &str = "おたがいのポケモン全員は、HPを回復するとき、回復するHPが2倍になる。";
const CAPE: &str = "このカードをつけているポケモン（「ルールを持つポケモン」をのぞく）の最大HPは「＋100」され、そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚多くなる。";
const DECEIVE: &str = "自分の手札が5枚なら、このポケモンがきぜつしても、相手はサイドをとれない。";
const SASH: &str = "このカードをつけている「メガシンカex」が、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。";
const PUMP: &str = "このポケモンがいるかぎり、自分の水ポケモンが使うワザの、相手のベンチポケモンへのダメージは「+30」される。この特性の効果は重ならない。";
const ARMS: &str = "このポケモンが使うワザのダメージは、抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。";
const CHEER: &str = "このポケモンがいるかぎり、自分のポケモンは、ワザ「ガッツファイト」を使うためのエネルギーが、無色エネルギー1個ぶん少なくなる。";
/// Q&A の「ハンドパワー」。
const HAND_POWER: &str = "自分の手札の枚数×2個ぶんのダメカンを、相手のバトルポケモンにのせる。";
const SYNCHRO: &str = "このポケモンは、場にいるかぎりもとのタイプに加え、自分のベンチポケモン全員と同じタイプも持つ。（2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）";

/// 自分がとったサイドの枚数。
fn prizes_after(mut game: Game) -> usize {
    finish_knock_outs(&mut game);
    6 - game.state().zones(YOU).prizes().len()
}

/// `id` の、残り HP が少ないポケモン。
fn weak(id: CardId, hp: u16, pokemon_type: EnergyType) -> Pokemon {
    let mut pokemon = named(id, "よわいポケモン", hp);
    pokemon.pokemon_type = pokemon_type;
    pokemon
}

// --- 伝説の山頂 ---

/// [`FIRST`] と [`SECOND`] が「伝説の山頂」。
fn summit(more: Vec<CardData>, user: Pokemon, card: CardData, opponent: Side) -> Game {
    let mut cards = more;
    cards.extend(paired_stadium([FIRST.0, SECOND.0], SUMMIT));
    let you = Side::new().active(HOLDER).stadium(FIRST);
    place(cards, user, card, you, opponent.bench(PLAIN)).build()
}

/// 組み合わせたスタジアムの効果は 1 回だけ働く。
#[effect_test(
    "おたがいの無色ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。"
)]
fn a_stadium_lowers_the_prizes_for_colorless_pokemon() {
    let ex = [CardTag::Ex, CardTag::RuleBox];
    for (pokemon_type, is_ex, taken) in [
        (EnergyType::Colorless, false, 0),
        (EnergyType::Colorless, true, 1),
        (EnergyType::Fire, false, 1),
    ] {
        let mut target = weak(THIRD, 100, pokemon_type);
        if is_ex {
            target = tagged(target, ex);
            target.prizes = PrizeCount(2);
        }
        let mut game = summit(
            vec![CardData::Pokemon(target)],
            with_text(Some((100, None)), ""),
            no_card(),
            Side::new().active(THIRD),
        );
        hit(&mut game);
        assert_eq!(prizes_after(game), taken);
    }
}

/// 無色ポケモンとして出した化石にも働く（Q&A の古びたたての化石）。
#[test]
fn the_stadium_counts_a_colorless_fossil() {
    let user = with_text(Some((100, None)), "");
    let mut game = summit(Vec::new(), user, no_card(), Side::new().active(FOSSIL));
    hit(&mut game);
    assert_eq!(prizes_after(game), 0);
}

/// ワザの効果できぜつしたときと、ワザがスタジアムをトラッシュしたあとは働かない（Q&A の「ハンドパワー」と
/// 「ガイアクラッシュ」）。
#[test]
fn the_stadium_needs_attack_damage_and_to_stay_in_play() {
    let by_effect = with_text(None, HAND_POWER);
    let crush = with_text(
        Some((110, None)),
        "場に出ているスタジアムをトラッシュする。",
    );
    for user in [by_effect, crush] {
        let target = CardData::Pokemon(weak(THIRD, 20, EnergyType::Colorless));
        let mut cards = vec![target];
        cards.extend(paired_stadium([FIRST.0, SECOND.0], SUMMIT));
        let you = Side::new().active(HOLDER).hand([GRASS]).stadium(FIRST);
        let opponent = Side::new().active(THIRD).bench(PLAIN);
        let mut game = place(cards, user, no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(prizes_after(game), 1);
    }
}

/// 多くとる効果とは足し合わせる（Q&A に答えが無いので推測）。
#[test]
fn the_stadium_adds_up_with_other_prize_changes() {
    let target = CardData::Pokemon(weak(THIRD, 10, EnergyType::Colorless));
    let mut game = summit(
        vec![target],
        with_text(Some((200, None)), ""),
        trainer(CARD.0, TrainerKind::Tool, CAPE),
        Side::new().active(pokemon(THIRD).tools([CARD])),
    );
    hit(&mut game);
    assert_eq!(prizes_after(game), 1);
}

// --- 伝説の海溝 ---

#[effect_test("おたがいのポケモン全員は、HPを回復するとき、回復するHPが2倍になる。")]
fn a_stadium_doubles_healing() {
    // のっている数より多くは回復しない。
    for (before, after) in [(10, 4), (5, 0)] {
        let card = trainer(
            CARD.0,
            TrainerKind::Item,
            "自分のポケモン1匹のHPを「30」回復する。",
        );
        let you = Side::new()
            .active(pokemon(PLAIN).counters(before))
            .hand([CARD]);
        let opponent = plain().stadium(FIRST);
        let cards = paired_stadium([FIRST.0, SECOND.0], TRENCH).to_vec();
        let mut game = place(cards, holder(), card, you, opponent).build();
        play(&mut game);
        if let (YOU, DecisionKind::EffectChoice { .. }) = game.waiting() {
            pick(&mut game, PLAIN);
        }
        main_phase(&mut game);
        assert_eq!(counters(&game, YOU), after);
    }
}

/// 「与えたダメージぶん」の回復も 2 倍になる（Q&A に答えが無いので推測）。
#[test]
fn the_stadium_doubles_healing_by_the_damage_done() {
    let user = with_text(
        Some((50, None)),
        "相手のバトルポケモンに与えたダメージぶん、このポケモンのHPを回復する。",
    );
    let you = Side::new()
        .active(pokemon(HOLDER).counters(15))
        .stadium(FIRST);
    let cards = paired_stadium([FIRST.0, SECOND.0], TRENCH).to_vec();
    let mut game = place(cards, user, no_card(), you, plain()).build();
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 5);
}

// --- まやかし ---

/// [`THIRD`] が「まやかし」を持つ、相手のバトルポケモン。
fn deceiving(user: Pokemon, tool: &str, hand: usize) -> Game {
    let mut target = weak(THIRD, 100, EnergyType::Fire);
    target.abilities.push(ability(DECEIVE));
    let spec = pokemon(THIRD);
    let (card, spec) = if tool.is_empty() {
        (no_card(), spec)
    } else {
        let tool = trainer(CARD.0, TrainerKind::Tool, tool);
        (tool, spec.tools([CARD]))
    };
    let opponent = Side::new()
        .active(spec)
        .bench(PLAIN)
        .hand(vec![GRASS; hand]);
    let you = Side::new().active(HOLDER).hand([GRASS; 5]);
    let mut game = place(vec![CardData::Pokemon(target)], user, card, you, opponent).build();
    game.use_attack(0);
    game
}

#[effect_test("自分の手札が5枚なら、このポケモンがきぜつしても、相手はサイドをとれない。")]
fn a_hand_of_five_denies_prizes() {
    for (hand, taken) in [(4, 1), (5, 0), (6, 1)] {
        let game = deceiving(with_text(Some((100, None)), ""), "", hand);
        assert_eq!(prizes_after(game), taken, "{hand}");
    }
    // ワザの効果できぜつしても働く（Q&A の「ハンドパワー」）。
    let game = deceiving(with_text(None, HAND_POWER), "", 5);
    assert_eq!(prizes_after(game), 0);
}

/// ダメージを受けたときと、きぜつしたときに引いたカードも数える（Q&A のラッキーメットと希望のアミュレット）。
#[test]
fn cards_gained_before_the_prizes_count_for_the_hand() {
    const HELMET: &str = "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を2枚引く。";
    const AMULET: &str = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札から好きなカードを3枚まで選び、手札に加える。そして山札を切る。";
    for (tool, hand, taken) in [
        (HELMET, 3, 0),
        (HELMET, 5, 1),
        (AMULET, 2, 0),
        (AMULET, 1, 1),
    ] {
        let mut game = deceiving(with_text(Some((100, None)), ""), tool, hand);
        while let (OPPONENT, DecisionKind::EffectChoice { .. }) = game.waiting() {
            pick_by(&mut game, OPPONENT, FIRE);
        }
        assert_eq!(prizes_after(game), taken, "{hand}");
    }
}

/// ワザがトラッシュした手札は、きぜつより先に減る（Q&A の「あくのかぎづめ」）。
#[test]
fn cards_lost_to_the_attack_do_not_count_for_the_hand() {
    let text = "相手の手札を見て、その中からカードを1枚選び、トラッシュする。";
    let mut game = deceiving(with_text(Some((200, None)), text), "", 5);
    pick(&mut game, GRASS);
    assert_eq!(prizes_after(game), 1);
}

// --- きずなのタスキ ---

/// `target` に「きずなのタスキ」をつけた相手を、[`HOLDER`] の `damage` のワザで攻撃する場面。
fn sashed(target: CardId, text: &str, damage: Option<u16>) -> Game {
    let tool = trainer(CARD.0, TrainerKind::Tool, SASH);
    let spec = pokemon(target).tools([CARD]).counters(20);
    let opponent = Side::new().active(spec).bench(PLAIN);
    let user = with_text(damage.map(|damage| (damage, None)), text);
    let you = Side::new().active(HOLDER).hand([GRASS; 5]);
    let mut game = scenario(user, tool, you, opponent).build();
    game.use_attack(0);
    game
}

#[effect_test(
    "このカードをつけている「メガシンカex」が、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。"
)]
fn a_knocked_out_mega_pokemon_searches_a_card() {
    let mut game = sashed(MEGA, "", Some(100));
    // 必ず 1 枚選ぶ（Q&A）。
    assert_eq!(game.decision().player(), OPPONENT);
    assert!(!game.offers(Choice::Done));
    pick_by(&mut game, OPPONENT, FIRE);
    assert_eq!(prizes_after_hand(game), (1, 1));
    // 「メガシンカex」でないポケモンと、ワザの効果によるきぜつ（Q&A の「アビスアイ」）では働かない。
    for (target, text, damage) in [(EX, "", Some(100)), (MEGA, HAND_POWER, None)] {
        let game = sashed(target, text, damage);
        assert_eq!(prizes_after_hand(game), (1, 0));
    }
}

/// 自分がとったサイドの枚数と、相手の手札の枚数。
fn prizes_after_hand(mut game: Game) -> (usize, usize) {
    finish_knock_outs(&mut game);
    let taken = 6 - game.state().zones(YOU).prizes().len();
    // 相手の番の始めに引く 1 枚を除く。
    (taken, game.ids(OPPONENT, Zone::Hand).len() - 1)
}

// --- ぞうすいポンプ ---

#[effect_test(
    "このポケモンがいるかぎり、自分の水ポケモンが使うワザの、相手のベンチポケモンへのダメージは「+30」される。この特性の効果は重ならない。"
)]
fn water_pokemon_do_more_damage_to_the_bench_once() {
    // Q&A のフリージオ「あられ」。
    let hail = "相手のポケモン全員に、それぞれ20ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for (user_type, bench) in [(EnergyType::Water, 5), (EnergyType::Fire, 2)] {
        let mut user = with_text(None, hail);
        user.pokemon_type = user_type;
        let mut pump = named(FIRST, "ポンプ", 300);
        pump.abilities.push(ability(PUMP));
        let you = Side::new().active(HOLDER).bench(FIRST).bench(FIRST);
        let opponent = plain().bench(PLAIN).bench(EX);
        let cards = vec![CardData::Pokemon(pump)];
        let mut game = place(cards, user, no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), 2);
        assert_eq!(on_bench(&game, OPPONENT), [bench; 2]);
    }
}

// --- きたえたうで ---

#[effect_test(
    "このポケモンが使うワザのダメージは、抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。"
)]
fn resistance_and_effects_on_the_active_are_ignored() {
    // Q&A のオーガポン いしずえのめんex。
    let wall = "このポケモンは、相手の特性を持つポケモンからワザのダメージを受けない。";
    for (text, dealt) in [(ARMS, 20), (NOT_TESTED, 0)] {
        let mut target = weak(FIRST, 300, EnergyType::Fire);
        target.abilities.push(ability(wall));
        target.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        target.resistance = Some(Resistance {
            energy_type: EnergyType::Fire,
            minus: 30,
        });
        let cards = vec![CardData::Pokemon(target)];
        let opponent = Side::new().active(FIRST);
        let you = Side::new().active(HOLDER);
        let mut game = place(cards, with_ability(text), no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

// --- みなぎるおうえん ---

/// 無色 2 個の「ガッツファイト」と、無色 2 個のほかのワザを持つポケモン。
fn fighter(id: CardId) -> Pokemon {
    let mut pokemon = named(id, "ファイター", 300);
    pokemon.attacks.push(attack(Some((10, None)), ""));
    pokemon.attacks[0].name = "ガッツファイト".to_owned();
    for attack in &mut pokemon.attacks {
        attack.cost = vec![EnergyType::Colorless; 2];
    }
    pokemon
}

#[effect_test(
    "このポケモンがいるかぎり、自分のポケモンは、ワザ「ガッツファイト」を使うためのエネルギーが、無色エネルギー1個ぶん少なくなる。"
)]
fn a_named_attack_needs_less_energy() {
    for (text, usable) in [(CHEER, vec![0]), (NOT_TESTED, Vec::new())] {
        let you = Side::new()
            .active(pokemon(FIRST).energies([FIRE]))
            .bench(HOLDER);
        let cards = vec![CardData::Pokemon(fighter(FIRST))];
        let mut game = place(cards, with_ability(text), no_card(), you, plain()).build();
        assert_eq!(game.offered_attacks(), usable);
    }
}

/// ほかのポケモンのワザとして使うときも少なくなる（Q&A のミュウex「きおくのらせん」）。
#[test]
fn a_borrowed_named_attack_needs_less_energy() {
    let spiral = "このポケモンは、自分のベンチポケモンが持つワザを、すべて使える。［ワザを使うためのエネルギーは必要。］";
    let mut user = holder();
    user.abilities.push(ability(spiral));
    let mut cheer = basic_with(SECOND, CHEER);
    cheer.attacks.clear();
    let you = Side::new()
        .active(pokemon(HOLDER).energies([FIRE]))
        .bench(FIRST)
        .bench(SECOND);
    let cards = vec![CardData::Pokemon(fighter(FIRST)), CardData::Pokemon(cheer)];
    let mut game = place(cards, user, no_card(), you, plain()).build();
    let choices = game.decision().choices().to_vec();
    let borrowed = choices
        .iter()
        .filter(|choice| matches!(choice, Choice::AttackOf { .. }));
    assert_eq!(borrowed.count(), 1);
}

/// `text` の特性を持つ `id` のポケモン。
fn basic_with(id: CardId, text: &str) -> Pokemon {
    let mut pokemon = named(id, "とくせいもち", 300);
    pokemon.abilities.push(ability(text));
    pokemon
}

// --- シンクロボディ ---

/// 無色の「シンクロボディ」。
fn synchro() -> Pokemon {
    let mut user = with_ability(SYNCHRO);
    user.pokemon_type = EnergyType::Colorless;
    user
}

fn types(game: &Game) -> Vec<EnergyType> {
    let view = game.state().observe(YOU);
    let active = view.player(YOU).active().unwrap();
    active.stats().unwrap().types().to_vec()
}

#[effect_test(
    "このポケモンは、場にいるかぎりもとのタイプに加え、自分のベンチポケモン全員と同じタイプも持つ。（2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）"
)]
fn the_types_of_the_bench_are_added() {
    use EnergyType::{Colorless, Grass, Lightning};
    let bench = |side: Side| side.bench(LEAF).bench(SPARK);
    // 相手のベンチのタイプは足さない。「ロケット団の監視塔」があると、特性がなくなり無色だけになる（Q&A）。
    let tower = trainer(
        CARD.0,
        TrainerKind::Stadium,
        "おたがいの場の無色ポケモン全員の特性は、すべてなくなる。",
    );
    let you = bench(Side::new().active(HOLDER).hand([CARD]));
    let mut game = scenario(synchro(), tower, you, plain().bench(PLAIN)).build();
    let now = types(&game);
    assert_eq!(now.len(), 3, "{now:?}");
    assert!(
        [Colorless, Grass, Lightning]
            .iter()
            .all(|t| now.contains(t))
    );
    play(&mut game);
    assert_eq!(types(&game), [Colorless]);
}

/// 「かじょうほうでん」は、特性の持ち主をトラッシュする前にエネルギーをつけるので、雷タイプのうちにつけられる
/// （Q&A）。
#[test]
fn the_added_type_lasts_until_the_ability_user_is_discarded() {
    let mut magneton = basic_with(FIRST, DISCHARGE);
    magneton.pokemon_type = EnergyType::Lightning;
    let you = Side::new()
        .active(HOLDER)
        .bench(FIRST)
        .discard([GRASS, GRASS]);
    let cards = vec![CardData::Pokemon(magneton)];
    let mut game = place(cards, synchro(), no_card(), you, plain()).build();
    let ability = ability_offered(&mut game).unwrap();
    game.apply(ability);
    attach_everything(&mut game, YOU, HOLDER);
    assert!(!game.active(YOU).energies().is_empty());
}

/// ベンチに出したとき、もうベンチにいる悪ポケモンのタイプも持つ（Q&A の「危ない廃墟」）。
#[test]
fn the_types_count_when_the_pokemon_is_benched() {
    let ruins = "おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（悪ポケモンをのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    for (pokemon_type, damage) in [(EnergyType::Darkness, 0), (EnergyType::Fire, 2)] {
        let mate = CardData::Pokemon(weak(FIRST, 300, pokemon_type));
        let stadium = trainer(CARD.0, TrainerKind::Stadium, ruins);
        let you = plain().bench(FIRST).hand([HOLDER]);
        let mut game = place(vec![mate], synchro(), stadium, you, plain().stadium(CARD)).build();
        let card = game.in_hand(YOU, HOLDER);
        game.apply(Choice::PlayBasic { card });
        main_phase(&mut game);
        assert_eq!(on_bench(&game, YOU), [0, damage]);
    }
}

const DRAGON_ENERGY: &str = "このカードはドラゴンポケモンにしかつけられず、ついているかぎりすべてのタイプのエネルギー2個ぶんとしてはたらく。（このカードがドラゴンポケモン以外についているなら、トラッシュする。）";
const DISCHARGE: &str = "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。自分のトラッシュから基本エネルギーを3枚まで選び、自分の雷ポケモンに好きなようにつける。";

/// [`HOLDER`] が `text` の特性を持つ無色ポケモン、[`FIRST`] が `mate` タイプで [`DISCHARGE`] を持つポケモン、
/// [`SECOND`] がドラゴンポケモンにしかつけられないエネルギーの場面。
fn dragon_energy(text: &str, mate: EnergyType, card: CardData, you: Side) -> Game {
    let mut user = synchro();
    text.clone_into(&mut user.abilities[0].text);
    let mut first = basic_with(FIRST, DISCHARGE);
    first.pokemon_type = mate;
    let energy = CardData::SpecialEnergy(SpecialEnergy {
        id: SECOND,
        name: "りゅうのエネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: DRAGON_ENERGY.to_owned(),
    });
    place(
        vec![CardData::Pokemon(first), energy],
        user,
        card,
        you,
        plain(),
    )
    .build()
}

/// 足されたタイプも、エネルギーをつけられるかの条件に数える（公式 Q&A に直接の回答は無い）。
#[test]
fn an_added_type_allows_an_energy_limited_to_that_type() {
    for (mate, usable) in [(EnergyType::Dragon, true), (EnergyType::Fire, false)] {
        let you = Side::new().active(HOLDER).bench(FIRST).hand([SECOND]);
        let mut game = dragon_energy(SYNCHRO, mate, no_card(), you);
        let energy = game.in_hand(YOU, SECOND);
        let to = game.active(YOU).card();
        assert_eq!(game.offers(Choice::Attach { energy, to }), usable);
        if usable {
            attach(&mut game, YOU, SECOND, to);
            main_phase(&mut game);
            assert_eq!(game.active(YOU).energies(), [energy]);
        }
    }
}

#[test]
fn an_energy_moved_to_an_added_type_stays() {
    const MOVE: &str =
        "自分のベンチポケモンについているエネルギーを2個まで選び、バトルポケモンにつけ替える。";
    for (text, stays) in [(SYNCHRO, true), (NOT_TESTED, false)] {
        let card = trainer(CARD.0, TrainerKind::Supporter, MOVE);
        let you = Side::new()
            .active(HOLDER)
            .bench(pokemon(FIRST).energies([SECOND]))
            .hand([CARD]);
        let mut game = dragon_energy(text, EnergyType::Dragon, card, you);
        play(&mut game);
        pick(&mut game, SECOND);
        main_phase(&mut game);
        assert_eq!(game.active(YOU).energies().len(), usize::from(stays));
        assert_eq!(game.ids(YOU, Zone::Discard).contains(&SECOND), !stays);
    }
}

/// 特性がなくなるか、そのタイプのポケモンがベンチからいなくなれば、ついているエネルギーをトラッシュする。
#[test]
fn an_energy_is_discarded_when_the_added_type_is_lost() {
    let tower = trainer(
        CARD.0,
        TrainerKind::Stadium,
        "おたがいの場の無色ポケモン全員の特性は、すべてなくなる。",
    );
    let switch = trainer(
        CARD.0,
        TrainerKind::Item,
        "自分のバトルポケモンをベンチポケモンと入れ替える。",
    );
    let knocked_out = no_card();
    for (way, card) in [tower, switch, knocked_out].into_iter().enumerate() {
        let you = Side::new()
            .active(pokemon(HOLDER).energies([SECOND, FIRE]))
            .bench(FIRST)
            .bench(SPARK)
            .discard([GRASS])
            .hand([CARD]);
        let mut game = dragon_energy(SYNCHRO, EnergyType::Dragon, card, you);
        main_phase(&mut game);
        let holder = game.active(YOU).card();
        assert_eq!(game.active(YOU).energies().len(), 2);
        if way == 2 {
            let ability = ability_offered(&mut game).unwrap();
            game.apply(ability);
            attach_everything(&mut game, YOU, SPARK);
            finish_knock_outs(&mut game);
        } else {
            play(&mut game);
            if let (YOU, DecisionKind::EffectChoice { .. }) = game.waiting() {
                pick(&mut game, FIRST);
            }
        }
        main_phase(&mut game);
        let zones = game.state().zones(YOU);
        let mut field = zones.active().into_iter().chain(zones.bench());
        let pokemon = field.find(|pokemon| pokemon.card() == holder).unwrap();
        let left: Vec<CardId> = pokemon.energies().iter().map(|&e| game.id_of(e)).collect();
        assert_eq!(left, [FIRE], "{way}");
        assert!(game.ids(YOU, Zone::Discard).contains(&SECOND), "{way}");
    }
}
