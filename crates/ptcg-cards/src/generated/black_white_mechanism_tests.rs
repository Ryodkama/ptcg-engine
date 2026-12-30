//! BW 期の、新しい仕組みで足した効果文（#342）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTags, Choice, CoinFace, CoinFace::Heads, CoinFace::Tails, DecisionKind,
    EffectPrompt, EnergyType, SpecialCondition, TrainerKind, Weakness, WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, DARK, FIGHTER, FIRE, PLAIN, PLUS, USER, assert_main, choose, foe, plain_card, scenario,
    scenario_with, side, user,
};
use super::plasma_tests::ENERGY_TEXT;
use crate::data::{CardData, Pokemon, PokemonAttack, SpecialEnergy};
use crate::testing::{ability, attack, basic, trainer};

/// 場面に足すたねポケモン。
const HELPER: CardId = CardId(40);
const PLASMA: CardId = CardId(41);

/// ワザを使ったポケモンにもダメージを与えるワザ。
const RECOIL: &str = "このポケモンにも10ダメージ。";

/// 30 ダメージのワザを持つ [`USER`]。
fn attacker(text: &str) -> Pokemon {
    let mut user = user();
    user.attacks.push(attack(Some((30, None)), text));
    user
}

/// 相手のバトルポケモンと自分のバトルポケモンにのったダメカンの数。
fn damage(game: &mut Game) -> [u16; 2] {
    game.decision();
    [OPPONENT, YOU].map(|player| game.active(player).damage_counters().0)
}

fn play_then_attack(kind: TrainerKind, text: &str, opponent: Side) -> [u16; 2] {
    let you = side().active(USER).hand([CARD]).deck([FIRE; 5]);
    let card = trainer(CARD.0, kind, text);
    let mut game = scenario(attacker(RECOIL), card, you, opponent).build();
    game.play(CARD);
    game.use_attack(0);
    damage(&mut game)
}

// --- バトルポケモンへのダメージ ---

/// 自分のバトルポケモンが受けるダメージも増える（公式 Q&A のプラスパワーとプクリン）。
#[test]
fn damage_to_the_own_active_also_grows_this_turn() {
    let plus = "この番、自分のポケモンが使うワザの、バトルポケモンへのダメージは「+10」される。";
    assert_eq!(play_then_attack(TrainerKind::Item, plus, foe()), [4, 2]);
}

/// 相手がとったサイドは 2 枚。
#[test]
fn damage_to_both_actives_grows_with_the_prizes_taken() {
    let text = "この番、自分のポケモンが使うワザの、バトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+10」される。";
    let four_left = Side::new()
        .active(FIGHTER)
        .deck([FIRE; 5])
        .prizes([FIRE; 4]);
    let dealt = play_then_attack(TrainerKind::Supporter, text, four_left);
    assert_eq!(dealt, [5, 3]);
}

/// ベンチの特性が、条件に合う自分のポケモンのワザだけを強くする。
#[test]
fn an_ability_adds_damage_to_both_actives() {
    for (text, dealt) in [
        (
            "このポケモンがいるかぎり、自分のポケモンが使うワザの、バトルポケモンへのダメージは「+10」される。",
            [4, 2],
        ),
        (
            "このポケモンがいるかぎり、自分のドラゴンポケモンが使うワザの、バトルポケモンへのダメージは「+20」される。",
            [3, 1],
        ),
    ] {
        let mut helper = basic(HELPER.0, "たすける", 100);
        helper.abilities.push(ability(text));
        let helper = CardData::Pokemon(helper);
        let you = side().active(USER).bench(HELPER).deck([FIRE; 5]);
        let mut game =
            scenario_with(attacker(RECOIL), plain_card(), vec![helper], you, foe()).build();
        game.use_attack(0);
        assert_eq!(damage(&mut game), dealt, "{text}");
    }
}

/// つけているポケモンのタイプが違えば働かない。
#[test]
fn a_tool_adds_damage_to_both_actives() {
    let text =
        "このカードをつけている悪ポケモンが使うワザの、バトルポケモンへのダメージは「+20」される。";
    for (pokemon_type, dealt) in [(EnergyType::Darkness, [5, 3]), (EnergyType::Fire, [3, 1])] {
        let mut holder = attacker(RECOIL);
        holder.pokemon_type = pokemon_type;
        let you = side().active(pokemon(USER).tools([CARD])).deck([FIRE; 5]);
        let tool = trainer(CARD.0, TrainerKind::Tool, text);
        let mut game = scenario(holder, tool, you, foe()).build();
        game.use_attack(0);
        assert_eq!(damage(&mut game), dealt, "{pokemon_type:?}");
    }
}

/// 自分の悪ポケモンへのダメージも増える。
#[test]
fn damage_to_a_type_grows_on_either_side() {
    let text = "このポケモンが使うワザの、悪ポケモンへのダメージは「+50」される。";
    for (own, target, dealt) in [
        (EnergyType::Grass, DARK, [8, 1]),
        (EnergyType::Grass, FIGHTER, [3, 1]),
        (EnergyType::Darkness, FIGHTER, [3, 6]),
    ] {
        let mut holder = attacker(RECOIL);
        holder.pokemon_type = own;
        holder.abilities.push(ability(text));
        let you = side().active(USER).deck([FIRE; 5]);
        let opponent = side().active(target).bench(PLAIN).deck([FIRE; 5]);
        let mut game = scenario(holder, plain_card(), you, opponent).build();
        game.use_attack(0);
        assert_eq!(damage(&mut game), dealt, "{own:?} {target:?}");
    }
}

/// 新しくバトル場に出たポケモンが、次の自分の番に使うワザだけに働く。
#[effect_test(
    "このポケモンをベンチポケモンと入れ替える。次の自分の番、このワザでバトル場に出したポケモンが使うワザの、バトルポケモンへのダメージは「+40」される。"
)]
fn the_new_active_hits_harder_next_turn() {
    let text = "このポケモンをベンチポケモンと入れ替える。次の自分の番、このワザでバトル場に出したポケモンが使うワザの、バトルポケモンへのダメージは「+40」される。";
    let mut holder = user();
    holder.attacks.push(attack(None, text));
    let you = side().active(USER).bench(PLAIN).bench(FIGHTER);
    let mut game = scenario(holder, plain_card(), you.deck([FIRE; 5]), foe()).build();
    game.use_attack(0);
    choose(&mut game, FIGHTER);
    assert_main(&mut game, OPPONENT);
    game.end_turn();
    game.use_attack(0);
    assert_eq!(damage(&mut game), [9, 0]);
    game.end_turn();
    game.use_attack(0);
    assert_eq!(damage(&mut game), [14, 0]);
}

// --- 弱点をなくすスタジアム ---

/// 名前の合うエネルギーがついているポケモンだけの弱点がなくなる。
#[test]
fn an_energy_with_the_name_removes_the_weakness() {
    let text = "「プラズマエネルギー」がついているおたがいのポケモン全員の弱点は、すべてなくなる。";
    for (energy, dealt) in [(PLASMA, 3), (FIRE, 6)] {
        let mut weak = basic(HELPER.0, "よわい", 200);
        weak.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        let plasma = CardData::SpecialEnergy(SpecialEnergy {
            id: PLASMA,
            name: "プラズマエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: ENERGY_TEXT.to_owned(),
        });
        let opponent = side()
            .active(pokemon(HELPER).energies([energy]))
            .deck([FIRE; 5]);
        let you = side().active(USER).deck([FIRE; 5]).stadium(CARD);
        let card = trainer(CARD.0, TrainerKind::Stadium, text);
        let extra = vec![CardData::Pokemon(weak), plasma];
        let mut game = scenario_with(attacker(""), card, extra, you, opponent).build();
        game.use_attack(0);
        assert_eq!(damage(&mut game), [dealt, 0], "{energy:?}");
    }
}

// --- コインの投げなおし ---

const VICTORY: &str = "自分のポケモンのワザでコインを投げたとき使える。そのコインの結果をすべてなくし、はじめからコインを投げなおす。ビクティニが何匹いても、「しょうりのほし」は自分の番に1回しか使えない。";
const TRICK: &str = "この効果は、このカードをつけているポケモンのワザでコインを投げたとき、1回使える。そのコインの結果をすべてなくし、はじめからコインを投げなおす。（コインを投げなおす効果は、ほかのカードの効果もふくめ、自分の番ごとに1回だけしか使えない。）";
const MAZE: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモンのワザでコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。";
const TWICE: &str = "このポケモンは、ワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のポケモンがバトル場に出たあと、2回目のワザを使う。）";
const COIN: &str = "コインを1回投げオモテなら、50ダメージ追加。";

/// ワザ `text` を使う [`USER`] と、`victory` の特性を持つベンチポケモン 2 匹がいる場面。[`CARD`] は、投げなおす
/// どうぐかスタジアム。
struct Table {
    card: Option<(TrainerKind, &'static str)>,
    victory: bool,
    twice: bool,
    attack: &'static str,
}

impl Table {
    fn build(self, coins: &[CoinFace]) -> Game {
        let mut user = user();
        let damage = (self.attack == COIN).then_some((10, PLUS));
        user.attacks.push(attack(damage, self.attack));
        if self.twice {
            user.abilities.push(ability(TWICE));
        }
        let mut victini = basic(HELPER.0, "ビクティニ", 100);
        victini.abilities.push(ability(VICTORY));
        let mut you = side().deck([FIRE; 5]);
        let mut active = pokemon(USER);
        let card = match self.card {
            Some((kind, text)) => {
                if kind == TrainerKind::Stadium {
                    you = you.stadium(CARD);
                } else {
                    active = active.tools([CARD]);
                }
                trainer(CARD.0, kind, text)
            }
            None => plain_card(),
        };
        you = you.active(active);
        if self.victory {
            you = you.bench(HELPER).bench(HELPER);
        }
        let opponent = foe().hand([FIRE; 4]);
        scenario_with(user, card, vec![CardData::Pokemon(victini)], you, opponent)
            .coins(coins.iter().copied())
            .build()
    }
}

/// 投げなおすかを聞いているか。
fn asked(game: &mut Game) -> bool {
    game.offers(Choice::Yes)
}

/// 何匹いても、同じコインは 1 回だけ投げなおせる。使わなくてもよい（公式 Q&A のビクティニ）。
#[effect_test(
    "自分のポケモンのワザでコインを投げたとき使える。そのコインの結果をすべてなくし、はじめからコインを投げなおす。ビクティニが何匹いても、「しょうりのほし」は自分の番に1回しか使えない。"
)]
fn a_benched_pokemon_flips_the_coins_of_an_attack_again() {
    let table = || Table {
        card: None,
        victory: true,
        twice: false,
        attack: COIN,
    };
    let mut again = table().build(&[Tails, Heads]);
    again.use_attack(0);
    again.yes();
    assert_main(&mut again, OPPONENT);
    assert_eq!(damage(&mut again), [6, 0]);

    let mut kept = table().build(&[Heads]);
    kept.use_attack(0);
    kept.no();
    assert_main(&mut kept, OPPONENT);
    assert_eq!(damage(&mut kept), [6, 0]);
}

/// 1 匹が使えば、別のビクティニも、その番は使えない。
#[effect_test(
    "自分の番に、自分のポケモンのワザでコインを投げたとき、1回使える。そのコインの結果をすべてなくし、はじめからコインを投げなおす。「ビクティニ」が何匹いても、「しょうりのほし」は自分の番に1回しか使えない。"
)]
fn pokemon_of_the_same_name_share_the_use() {
    let table = Table {
        card: None,
        victory: true,
        twice: true,
        attack: COIN,
    };
    let mut game = table.build(&[Tails, Tails, Tails]);
    game.use_attack(0);
    game.yes();
    second_attack(&mut game);
    assert!(!asked(&mut game));
    assert_main(&mut game, OPPONENT);
}

/// 2 回目のワザを使う。
fn second_attack(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::SecondAttack));
    let first = game.decision().choices()[0];
    game.apply(first);
}

/// 投げなおしたコインは、別の効果でも投げなおせない（公式 Q&A のルミナスメイズの森とビクティニ）。別のワザの
/// コインには、残っている効果を使える。
#[test]
fn a_coin_is_flipped_again_only_once() {
    let table = Table {
        card: Some((TrainerKind::Stadium, MAZE)),
        victory: true,
        twice: true,
        attack: COIN,
    };
    let mut game = table.build(&[Tails, Tails, Tails, Heads]);
    game.use_attack(0);
    game.yes();
    second_attack(&mut game);
    assert!(asked(&mut game));
    game.yes();
    assert_main(&mut game, OPPONENT);
    assert_eq!(damage(&mut game), [7, 0]);
}

/// ほかの効果と合わせて、番に 1 回だけ使える。
#[effect_test(
    "この効果は、このカードをつけているポケモンのワザでコインを投げたとき、1回使える。そのコインの結果をすべてなくし、はじめからコインを投げなおす。（コインを投げなおす効果は、ほかのカードの効果もふくめ、自分の番ごとに1回だけしか使えない。）"
)]
fn a_tool_shares_the_use_with_every_other_effect() {
    let table = |victory, twice| Table {
        card: Some((TrainerKind::Tool, TRICK)),
        victory,
        twice,
        attack: COIN,
    };
    let mut alone = table(false, false).build(&[Tails, Heads]);
    alone.use_attack(0);
    alone.yes();
    assert_main(&mut alone, OPPONENT);
    assert_eq!(damage(&mut alone), [6, 0]);

    // 「しょうりのほし」を使ったあとは、どうぐも使えない。
    let mut game = table(true, true).build(&[Tails, Tails, Tails]);
    game.use_attack(0);
    game.yes();
    second_attack(&mut game);
    assert_main(&mut game, OPPONENT);

    // どうぐを使っても、次の自分の番には、また使える。
    let mut later = table(false, true).build(&[Tails, Tails, Tails, Tails, Heads]);
    later.use_attack(0);
    later.yes();
    second_attack(&mut later);
    assert_main(&mut later, OPPONENT);
    later.end_turn();
    later.use_attack(0);
    assert!(asked(&mut later));
}

/// 相手が投げたコインも投げなおさせられる（公式 Q&A のビクティニとカラマネロ）。使うかは自分が決める。
#[test]
fn coins_the_opponent_flips_are_flipped_again() {
    let text = "相手はコインを4回投げ、ウラの数ぶん、相手は相手自身の手札を選び、トラッシュする。";
    let table = Table {
        card: None,
        victory: true,
        twice: false,
        attack: text,
    };
    let coins = [[Heads; 4], [Heads, Heads, Heads, Tails]].concat();
    let mut game = table.build(&coins);
    game.use_attack(0);
    assert!(asked(&mut game));
    assert_eq!(game.waiting().0, YOU);
    game.yes();
    assert_eq!(game.waiting().0, OPPONENT);
    choose(&mut game, FIRE);
    assert_main(&mut game, OPPONENT);
}

// --- 2 回に分けて投げるコインの投げなおし ---

const BORROW: &str = "コインを1回投げオモテなら、自分のベンチポケモンが持っているワザを1つ選び、このワザとして使う。";
const CRUSH: &str =
    "コインを1回投げオモテなら、相手のバトルポケモンについているエネルギーを、1個トラッシュする。";

/// [`BORROW`] で、「しょうりのほし」を持つベンチポケモンの、`damage` ダメージの [`CRUSH`] を使える場面。
fn borrowing(damage: Option<u16>, coins: &[CoinFace]) -> Game {
    borrowing_attack(attack(damage.map(|damage| (damage, None)), CRUSH), coins)
}

/// [`borrowing`] で使うワザを、`lent` にした場面。
fn borrowing_attack(lent: PokemonAttack, coins: &[CoinFace]) -> Game {
    let mut holder = user();
    holder.name = "ケンタロス".into();
    holder.attacks.push(attack(None, BORROW));
    let mut victini = basic(HELPER.0, "ビクティニ", 100);
    victini.abilities.push(ability(VICTORY));
    victini.attacks.push(lent);
    let you = side().active(USER).bench(HELPER).deck([FIRE; 5]);
    let opponent = side()
        .active(pokemon(FIGHTER).energies([FIRE]))
        .deck([FIRE; 5]);
    let extra = vec![CardData::Pokemon(victini)];
    scenario_with(holder, plain_card(), extra, you, opponent)
        .coins(coins.iter().copied())
        .build()
}

/// 選べる最初のワザを選ぶ。
fn first_attack(game: &mut Game) {
    let first = game.decision().choices()[0];
    assert!(matches!(first, Choice::AttackOf { .. }), "{first:?}");
    game.apply(first);
}

/// 「このワザとして使う」の前のコインから投げなおし、オモテならワザを選ぶところからやり直す（公式 Q&A の
/// レパルダス「ねこのて」とナックラー「くだく」、ウツドン「どろろえき」）。ダメージは 1 回だけ与える。
#[test]
fn an_attack_used_through_another_is_flipped_again_from_its_first_coin() {
    for (printed, counters) in [(None, 0), (Some(40), 4)] {
        let mut again = borrowing(printed, &[Heads, Tails, Heads, Heads]);
        again.use_attack(0);
        assert!(asked(&mut again));
        again.no();
        first_attack(&mut again);
        assert!(asked(&mut again));
        assert_eq!(damage(&mut again), [0, 0]);
        again.yes();
        first_attack(&mut again);
        choose(&mut again, FIRE);
        assert_main(&mut again, OPPONENT);
        assert_eq!(damage(&mut again), [counters, 0]);
        assert_eq!(again.coins_left(), 0);
        assert!(again.active(OPPONENT).energies().is_empty());

        // 投げなおした最初のコインがウラなら、ワザは終わる。
        let mut tails = borrowing(printed, &[Heads, Tails, Tails]);
        tails.use_attack(0);
        tails.no();
        first_attack(&mut tails);
        tails.yes();
        assert_main(&mut tails, OPPONENT);
        assert_eq!(damage(&mut tails), [0, 0]);

        // どちらも投げなおさなければ、2 枚目の結果で決まる。
        let mut kept = borrowing(printed, &[Heads, Tails]);
        kept.use_attack(0);
        kept.no();
        first_attack(&mut kept);
        kept.no();
        assert_main(&mut kept, OPPONENT);
        assert_eq!(damage(&mut kept), [counters, 0]);

        // 最初のコインを投げなおしたら、続くコインは投げなおせない。
        let mut once = borrowing(printed, &[Tails, Heads, Tails]);
        once.use_attack(0);
        once.yes();
        first_attack(&mut once);
        assert_main(&mut once, OPPONENT);
        assert_eq!(once.active(OPPONENT).energies().len(), 1);
    }
}

/// ダメージのあとのコイン、ポケモンや順番を選んだあとのコインでも、最初のコインから投げなおす。もどすときに、
/// ダメージも特殊状態も残らない（公式 Q&A のレパルダス「ねこのて」と、ホエルオー「みずにもぐる」）。
#[test]
fn nothing_remains_of_a_borrowed_attack_that_is_flipped_again() {
    let burn = "相手のバトルポケモンをやけどにする。コインを1回投げオモテなら、さらに相手のバトルポケモンをマヒにする。";
    let leaf = "［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。";
    let herd = "相手のポケモンを1匹選び、自分の場の、名前に「ケンタロス」とつくポケモンの数ぶんコインを投げる。選んだポケモンに、オモテの数×50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let zero = "相手のポケモン全員に対して、それぞれ1回ずつコインを投げ、オモテが出たポケモン全員に、それぞれ150ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let printed = Some((30, None));
    for (base, text) in [(printed, burn), (printed, leaf), (None, herd), (None, zero)] {
        let mut game = borrowing_attack(attack(base, text), &[Heads, Tails, Tails]);
        game.use_attack(0);
        game.no();
        first_attack(&mut game);
        if text == herd || text == zero {
            choose(&mut game, FIGHTER);
        }
        assert!(asked(&mut game), "{text}");
        assert_eq!(damage(&mut game), [0, 0]);
        game.yes();
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.coins_left(), 0, "{text}");
        assert_eq!(damage(&mut game), [0, 0]);
        assert!(game.active(OPPONENT).conditions().is_empty(), "{text}");
    }

    // 投げなおさなければ、文のとおりに働く。
    let mut kept = borrowing_attack(attack(printed, burn), &[Heads, Heads, Heads]);
    kept.use_attack(0);
    kept.no();
    first_attack(&mut kept);
    kept.no();
    kept.decision();
    let conditions = kept.active(OPPONENT).conditions();
    assert!(conditions.has(SpecialCondition::Paralyzed));
}

/// GX ワザのコインを投げなおし、ワザを選ばなくなれば、GX ワザは使っていない。選びなおすこともできる。
#[test]
fn a_borrowed_gx_attack_that_is_flipped_again_is_not_used_up() {
    let text = "コインを1回投げオモテなら、100ダメージ追加。追加で水エネルギーが6個ついているなら、このワザで投げるコインの数は10回になり、オモテの数×100ダメージ追加。［対戦中、自分はGXワザを1回しか使えない。］";
    let game = |coins: &[CoinFace]| {
        let mut game = borrowing_attack(attack(Some((10, PLUS)), text), coins);
        game.use_attack(0);
        game.no();
        first_attack(&mut game);
        assert!(asked(&mut game));
        assert!(gx_used(&game));
        game
    };
    let mut tails = game(&[Heads, Tails, Tails]);
    tails.yes();
    assert_main(&mut tails, OPPONENT);
    assert_eq!(damage(&mut tails), [0, 0]);
    assert!(!gx_used(&tails));

    let mut again = game(&[Heads, Tails, Heads, Heads]);
    again.yes();
    first_attack(&mut again);
    assert_main(&mut again, OPPONENT);
    assert_eq!(damage(&mut again), [11, 0]);
    assert!(gx_used(&again));

    let mut kept = game(&[Heads, Tails]);
    kept.no();
    assert_main(&mut kept, OPPONENT);
    assert_eq!(damage(&mut kept), [1, 0]);
    assert!(gx_used(&kept));
}

fn gx_used(game: &Game) -> bool {
    game.state().observe(YOU).player(YOU).gx_attack_used()
}

/// おたがいが続けて投げたコインは、合わせて投げなおす（公式 Q&A のヤミラミ「みわくのひとみ」とイリマ）。
#[test]
fn coins_both_players_flip_are_flipped_again_together() {
    const LOOK: &str = "相手のトラッシュにあるサポートを1枚選び、このワザの効果として使う。";
    const DRAW: &str = "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、おたがいのプレイヤーは、それぞれコインを1回投げ、オモテなら6枚、ウラなら3枚、山札を引く。";
    let game = |coins: &[CoinFace]| {
        let mut holder = user();
        holder.attacks.push(attack(None, LOOK));
        let mut victini = basic(HELPER.0, "ビクティニ", 100);
        victini.abilities.push(ability(VICTORY));
        let you = side().active(USER).bench(HELPER).deck([FIRE; 9]);
        let opponent = foe().discard([CARD]).deck([FIRE; 9]);
        let card = trainer(CARD.0, TrainerKind::Supporter, DRAW);
        let extra = vec![CardData::Pokemon(victini)];
        let scenario = scenario_with(holder, card, extra, you, opponent);
        let mut game = scenario.coins(coins.iter().copied()).build();
        game.use_attack(0);
        choose(&mut game, CARD);
        assert!(asked(&mut game));
        // 聞くのは、どちらも投げてから。
        assert_eq!(game.coins_left(), coins.len() - 2);
        let (_, kind) = game.waiting();
        assert!(matches!(
            kind,
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::Reflip { heads: 1, tails: 1 },
                ..
            }
        ));
        game
    };
    let hands = |game: &Game| [YOU, OPPONENT].map(|player| game.ids(player, Zone::Hand).len());

    let mut again = game(&[Tails, Heads, Heads, Tails]);
    again.yes();
    assert_main(&mut again, OPPONENT);
    assert_eq!(again.coins_left(), 0);
    // 相手は、次の番の始めに 1 枚引いている。
    assert_eq!(hands(&again), [6, 4]);

    let mut kept = game(&[Tails, Heads]);
    kept.no();
    assert_main(&mut kept, OPPONENT);
    assert_eq!(hands(&kept), [3, 7]);
}
