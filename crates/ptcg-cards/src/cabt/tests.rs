//! 公式ルールと互換モードで、使えるかの違い（docs/design.md 7 章「C++ 版との互換モード」）。

use ptcg_engine::testing::{Game, PokemonSpec, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    CardIdx, CardTags, Choice, CoinFace, DecisionKind, Outcome, SpecialCondition, Stage,
    StepResult, TrainerKind, Zone,
};

use super::*;
use crate::data::CardData;
use crate::registry::{Registry, TextKind, normalize};
use crate::testing::{basic, db, energy};

const PLAIN: CardId = CardId(1);
const LATIAS: CardId = CardId(2);
const ANCIENT: CardId = CardId(3);
const FIRE: CardId = CardId(4);
const ITEM: CardId = CardId(5);

/// 表の行ごとの、カード ID、名前、効果文。
const TEXTS: [(u32, &str, &str); 33] = [
    (
        45585,
        "せんじがえし",
        "自分のトラッシュにある「基本草エネルギー」をすべて相手に見せ、\
         その枚数×2個ぶんのダメカンを、相手のポケモン1匹にのせる。その後、\
         見せたエネルギーを山札にもどして切る。",
    ),
    (
        45925,
        "カラフルキャッチ",
        "自分の山札から、それぞれちがうタイプの基本エネルギーを3枚まで選び、\
         相手に見せて、手札に加える。そして山札を切る。",
    ),
    (
        46230,
        "そうじゅくしんか",
        "このワザは、先攻プレイヤーの最初の番でも使える。\
         このポケモンから進化するカードを、自分の山札から1枚選び、\
         このポケモンにのせて進化させる。そして山札を切る。",
    ),
    (
        46397,
        "バライトジェイル",
        "相手のベンチポケモン全員に、それぞれ残りHPが「100」になるように、\
         ダメカンをのせる。",
    ),
    (
        46433,
        "プリズムチャージ",
        "自分の山札から、それぞれちがうタイプの基本エネルギーを3枚まで選び、\
         自分の「テラスタル」のポケモンに好きなようにつける。そして山札を切る。",
    ),
    (
        47048,
        "ビクトリーシンボル",
        "このワザを使ったとき、自分のサイドの残り枚数が1枚なら、\
         この対戦は自分の勝ちになる。",
    ),
    (
        47335,
        "サンダーブリッツ",
        "このポケモンについているエネルギーをすべてトラッシュし、\
         相手のベンチの「ポケモンex」1匹に、210ダメージ。\
         ［ベンチは弱点・抵抗力を計算しない。］",
    ),
    (
        47834,
        "ハンドパワー",
        "自分の手札の枚数×2個ぶんのダメカンを、相手のバトルポケモンにのせる。",
    ),
    (
        48561,
        "かさねゆき",
        "相手のポケモン全員に、それぞれのっているダメカンの数が2倍になるように、\
         ダメカンをのせる。",
    ),
    (
        45761,
        "ひどうなひとさし",
        "相手のバトルポケモンの残りHPが「10」になるように、ダメカンをのせる。",
    ),
    (
        45981,
        "フラワーシャワー",
        "おたがいのプレイヤーは、それぞれ山札を3枚引く。",
    ),
    (
        47436,
        "かくらんレーダー",
        "相手の山札を上から5枚見て、好きな順番に入れ替えて、山札の上にもどす。",
    ),
    (
        49636,
        "はなをとどける",
        "自分の山札からエネルギーを1枚選び、ベンチの草ポケモンにつける。\
         そして山札を切る。",
    ),
    (
        45719,
        "おさそいキッス",
        "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。\
         その後、このポケモンについているエネルギーを1個選び、\
         新しく出したポケモンにつけ替える。",
    ),
    (
        47838,
        "あふれるねがい",
        "自分のベンチポケモン全員に、\
         山札から「基本超エネルギー」を1枚ずつつける。そして山札を切る。",
    ),
    (
        46395,
        "でんじソナー",
        "自分のトラッシュからトレーナーズを1枚選び、相手に見せて、手札に加える。",
    ),
    (
        45222,
        "おいだしトルネード",
        "相手のベンチポケモンを3匹選ぶ。その後、\
         選んでいない相手のベンチポケモン全員と、ついているすべてのカードを、\
         相手の山札にもどして切る。",
    ),
    (
        47579,
        "ちょっとずらす",
        "相手の場のポケモンについているエネルギーを1個選び、\
         相手の別のポケモンにつけ替える。",
    ),
    (
        45943,
        "よりどりねんえき",
        "自分の番に1回使える。コインを1回投げオモテなら、\
         どく・やけど・こんらんの中から1つ選び、\
         相手のバトルポケモンをその状態にする。",
    ),
    (
        46343,
        "いきなりけずる",
        "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
         相手の山札を上から1枚トラッシュする。",
    ),
    (
        47050,
        "おさそいウインク",
        "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
         相手の手札を見て、その中からたねポケモンを好きなだけ選び、\
         相手のベンチに出す。",
    ),
    (
        47782,
        "でたとこハンマー",
        "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
         コインを1回投げオモテなら、\
         相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
    ),
    (
        47846,
        "ラスターアシスト",
        "自分の番に、自分の「メガラティアスex」がベンチからバトル場に出たとき、\
         1回使える。自分のベンチポケモンについているエネルギーを好きなだけ選び、\
         バトルポケモンにつけ替える。",
    ),
    (
        48381,
        "パニックプリズン",
        "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
         相手のバトルポケモンをこんらんにする。",
    ),
    (
        47025,
        "やけつくじょうき",
        "このポケモンがバトル場にいるなら、自分の番に1回使える。\
         相手のバトルポケモンをやけどにする。",
    ),
    (
        47315,
        "こんじきのほのお",
        "自分の番に1回使える。自分の手札から「基本炎エネルギー」を2枚まで選び、\
         ベンチの「ヒビキのポケモン」1匹につける。",
    ),
    (
        46244,
        "アップテンポ",
        "自分の番に、自分の手札を1枚山札の下にもどすなら、1回使える。\
         自分の手札が5枚になるように、山札を引く。",
    ),
    (
        46281,
        "エネルギー転送PRO",
        "自分の山札から、それぞれちがうタイプの基本エネルギーを好きなだけ選び、\
         相手に見せて、手札に加える。そして山札を切る。",
    ),
    (
        47615,
        "エネルギーコイン",
        "コインを2回投げ、すべてオモテなら、\
         自分の山札から基本エネルギーを1枚選び、自分のポケモンにつける。\
         そして山札を切る。",
    ),
    (
        45208,
        "覚醒のドラム",
        "自分の場の「古代」のポケモンの数ぶん、山札を引く。",
    ),
    (
        47097,
        "Nのポイントアップ",
        "自分のトラッシュから基本エネルギーを1枚選び、\
         ベンチの「Nのポケモン」につける。",
    ),
    (
        46834,
        "ネリネ",
        "自分の山札を4枚引く。このカードを使った番の終わりに、\
         自分の手札が5枚以上あるなら、自分の手札をすべてトラッシュする。",
    ),
    (
        46040,
        "偉大な大樹",
        "おたがいのプレイヤーは、自分の番ごとに1回、\
         自分の場のたねポケモン1匹から進化する1進化ポケモンを、自分の山札から1枚選び、\
         そのポケモンにのせて進化させてよい。進化したなら、続けて2進化ポケモンを1枚選び、\
         進化させてよい。そして山札を切る。\
         （最初の自分の番や、出したばかりのたねポケモンは進化させられない。）",
    ),
];

/// 名前が `name` の効果の、カード ID、位置、効果文。
fn effect(name: &str) -> (CardId, EffectSlot, &'static str) {
    let &(id, _, text) = TEXTS.iter().find(|(_, other, _)| *other == name).unwrap();
    let row = TABLE.iter().find(|(_, _, ids)| ids.contains(&id)).unwrap();
    (CardId(id), row.1, text)
}

/// 効果 `name` だけを持つカード。特性なら、`stage` のポケモン。
fn card(name: &str, stage: Stage) -> CardData {
    let (id, slot, text) = effect(name);
    let mut holder = basic(id.0, "持ち主", 200);
    match slot {
        EffectSlot::Attack(index) => {
            let plain = || crate::testing::attack(Some((10, None)), "");
            holder.attacks = (0..index.0).map(|_| plain()).collect();
            holder.attacks.push(crate::testing::attack(None, text));
        }
        EffectSlot::Ability(_) => {
            holder.abilities.push(crate::testing::ability(text));
            if stage == Stage::Stage1 {
                holder.evolves_from = Some("ふつう".to_owned());
            }
            holder.stage = stage;
        }
        EffectSlot::Trainer | EffectSlot::SpecialEnergy | EffectSlot::AncientTrait => {
            let kind = if name == "偉大な大樹" {
                TrainerKind::Stadium
            } else {
                TrainerKind::Item
            };
            return crate::testing::trainer(id.0, kind, text);
        }
    }
    CardData::Pokemon(holder)
}

/// 効果 `name` のカードを使う場面。サイドは 3 枚ずつ。
fn scenario(card: CardData, you: Side, opponent: Side) -> Scenario {
    let mut ancient = basic(ANCIENT.0, "むかし", 200);
    ancient.tags = CardTags::new([CardTag::Ancient]).unwrap();
    let pokemon = [
        basic(PLAIN.0, "ふつう", 200),
        basic(LATIAS.0, "メガラティアスex", 200),
        ancient,
    ];
    let mut cards: Vec<CardData> = pokemon.into_iter().map(CardData::Pokemon).collect();
    let item = crate::testing::trainer(ITEM.0, TrainerKind::Item, "");
    cards.extend([energy(FIRE.0), item, card]);
    let prizes = |side: Side| side.prizes([FIRE; 3]);
    Scenario::new(db(cards))
        .you(prizes(you))
        .opponent(prizes(opponent))
        .turn(3)
        .coins([CoinFace::Heads; 4])
}

fn side(active: impl Into<PokemonSpec>) -> Side {
    Side::new().active(active)
}

fn benched(side: Side, count: usize) -> Side {
    (0..count).fold(side, |side, _| side.bench(PLAIN))
}

/// 公式ルールと互換モードの対戦。
fn both(build: impl Fn() -> Scenario) -> [Game; 2] {
    [build().build(), build().cabt_compatible().build()]
}

/// 選択肢のうち、`card` の特性を使うもの。
fn ability_of(game: &mut Game, card: CardIdx) -> Option<Choice> {
    let choices = game.decision().choices().to_vec();
    choices
        .into_iter()
        .find(|choice| matches!(choice, Choice::UseAbility { pokemon, .. } if *pokemon == card))
}

/// 始めの選択肢を選び続けて、番の中の行動か、対戦の終わりまで進める。
fn finish(game: &mut Game) {
    for _ in 0..50 {
        let decision = match game.step() {
            StepResult::Decision(decision) => decision,
            StepResult::Finished(Outcome::Aborted(reason)) => panic!("打ち切り: {reason:?}"),
            StepResult::Chance(_) | StepResult::Finished(_) => return,
        };
        if decision.kind() == DecisionKind::MainAction {
            return;
        }
        game.apply(decision.choices()[0]);
    }
    panic!("効果が終わらない");
}

/// 効果文は、どれも登録がある。表の行とテストの効果は、1 つずつ対応する。
#[test]
fn every_row_has_a_registered_text() {
    let registry = Registry::builtin().unwrap();
    assert_eq!(TEXTS.len(), TABLE.len());
    for (&(id, name, text), (_, slot, ids)) in TEXTS.iter().zip(TABLE) {
        assert_eq!(ids[0], id, "{name}");
        let kind = match slot {
            EffectSlot::Attack(_) => TextKind::Attack,
            EffectSlot::Ability(_) | EffectSlot::AncientTrait => TextKind::Ability,
            EffectSlot::Trainer => TextKind::Trainer,
            EffectSlot::SpecialEnergy => TextKind::SpecialEnergy,
        };
        let found = registry.resolve_any(&normalize(text)).unwrap();
        assert!(found.iter().any(|&(other, _)| other == kind), "{name}");
    }
}

/// 同じ効果を 2 行に書かない。
#[test]
fn no_card_is_listed_twice() {
    let listed: usize = TABLE.iter().map(|(_, _, ids)| ids.len()).sum();
    assert_eq!(CONDITIONS.len(), listed);
}

/// 公式ルールでは、効果のあるワザはいつも宣言できる。互換モードでは、C++ 版の条件だけを確かめる。
#[test]
fn attacks_are_declared_as_in_cabt() {
    type Setup = fn(Side) -> Side;
    let as_is: Setup = |side| side;
    let decked: Setup = |side| side.deck([FIRE; 5]);
    let foe = || side(PLAIN);
    let cases: [(&str, Setup, Side, bool); 28] = [
        ("せんじがえし", as_is, foe(), true),
        ("おいだしトルネード", decked, benched(foe(), 3), false),
        ("おいだしトルネード", as_is, benched(foe(), 4), true),
        (
            "おさそいキッス",
            |side| benched(side, 4).deck([FIRE]),
            foe(),
            true,
        ),
        (
            "おさそいキッス",
            |side| benched(side, 5).deck([FIRE]),
            foe(),
            false,
        ),
        ("おさそいキッス", as_is, foe(), false),
        ("カラフルキャッチ", as_is, foe(), true),
        ("フラワーシャワー", decked, foe(), true),
        ("フラワーシャワー", as_is, decked(foe()), false),
        ("そうじゅくしんか", as_is, foe(), true),
        ("でんじソナー", |side| side.discard([ITEM]), foe(), true),
        ("でんじソナー", |side| side.discard([FIRE]), foe(), false),
        ("バライトジェイル", as_is, foe(), true),
        ("プリズムチャージ", as_is, foe(), true),
        ("ビクトリーシンボル", as_is, foe(), true),
        ("サンダーブリッツ", as_is, benched(foe(), 1), true),
        ("かくらんレーダー", decked, foe(), true),
        ("かくらんレーダー", as_is, decked(foe()), false),
        (
            "ちょっとずらす",
            as_is,
            side(pokemon(PLAIN).energies([FIRE])),
            true,
        ),
        ("ちょっとずらす", as_is, benched(foe(), 1), false),
        ("ハンドパワー", as_is, foe(), true),
        ("あふれるねがい", |side| benched(side, 1), foe(), true),
        ("あふれるねがい", decked, foe(), false),
        ("かさねゆき", as_is, foe(), true),
        (
            "ひどうなひとさし",
            as_is,
            side(pokemon(PLAIN).counters(19)),
            true,
        ),
        ("はなをとどける", decked, foe(), true),
        ("はなをとどける", as_is, foe(), false),
        ("ハンドパワー", |side| side.hand([FIRE]), foe(), true),
    ];
    for (i, (name, setup, opponent, compat)) in cases.into_iter().enumerate() {
        let (id, slot, _) = effect(name);
        let EffectSlot::Attack(AttackIndex(index)) = slot else {
            panic!("ワザではない：{name}");
        };
        let games = both(|| {
            let card = card(name, Stage::Basic);
            scenario(card, setup(side(id)), opponent.clone())
        });
        for (mut game, offered) in games.into_iter().zip([true, compat]) {
            let attacks = game.offered_attacks();
            assert_eq!(attacks.contains(&index), offered, "{i} {name}");
            if offered {
                game.use_attack(index);
                finish(&mut game);
            }
        }
    }
}

/// 公式ルールでは、何も変わらないと分かっていれば使えない（上級ガイド p.7、41）。互換モードでは、C++ 版の条件だけを
/// 確かめる。
#[test]
fn trainers_are_played_as_in_cabt() {
    let me = || side(PLAIN);
    let cases = [
        ("覚醒のドラム", side(ANCIENT), false, true),
        ("覚醒のドラム", me(), false, false),
        ("エネルギー転送PRO", me(), false, true),
        ("Nのポイントアップ", me().discard([FIRE]), false, true),
        ("Nのポイントアップ", me(), false, false),
        ("エネルギーコイン", me(), false, true),
        // C++ 版は、山札があるかを確かめる。番の終わりの効果が残るので、公式ルールでは使える。
        ("ネリネ", me(), true, false),
        ("ネリネ", me().deck([FIRE; 5]), true, true),
    ];
    for (i, (name, you, official, compat)) in cases.into_iter().enumerate() {
        let (id, ..) = effect(name);
        let games = both(|| {
            let card = card(name, Stage::Basic);
            scenario(card, you.clone().hand([id]), side(PLAIN))
        });
        for (mut game, offered) in games.into_iter().zip([official, compat]) {
            let card = game.in_hand(YOU, id);
            assert_eq!(game.offers(Choice::Play { card }), offered, "{i} {name}");
            if offered {
                game.play(id);
                finish(&mut game);
            }
        }
    }
}

/// C++ 版は、1 進化ポケモンのカードが無いたねポケモンだけでも、山札があれば使わせる（#357）。
#[test]
fn a_stadium_is_used_as_in_cabt() {
    let name = "偉大な大樹";
    let (id, ..) = effect(name);
    let of = |deck: &[CardId]| side(PLAIN).deck(deck.iter().copied()).stadium(id);
    for (you, compat) in [(of(&[FIRE; 5]), true), (of(&[]), false)] {
        let games = both(|| scenario(card(name, Stage::Basic), you.clone(), side(PLAIN)));
        for (mut game, offered) in games.into_iter().zip([false, compat]) {
            assert_eq!(game.offers(Choice::UseStadium), offered);
            if offered {
                game.apply(Choice::UseStadium);
                finish(&mut game);
            }
        }
    }
}

/// 番の中でいつでも使える特性。使える場所の条件は、互換モードでも確かめる。
#[test]
fn activated_abilities_are_used_as_in_cabt() {
    type Setup = fn(CardId) -> Side;
    let sick = || {
        [
            SpecialCondition::Poisoned,
            SpecialCondition::Burned,
            SpecialCondition::Confused,
        ]
        .into_iter()
        .fold(pokemon(PLAIN), PokemonSpec::condition)
    };
    let active: Setup = |id| side(id);
    let cases: [(&str, Setup, bool); 7] = [
        ("よりどりねんえき", active, true),
        ("やけつくじょうき", active, true),
        ("やけつくじょうき", |id| side(PLAIN).bench(id), false),
        ("こんじきのほのお", |id| side(id).hand([FIRE]), true),
        ("こんじきのほのお", active, false),
        ("アップテンポ", active, true),
        ("アップテンポ", |id| side(id).hand([FIRE; 6]), false),
    ];
    for (i, (name, setup, compat)) in cases.into_iter().enumerate() {
        let (id, ..) = effect(name);
        let [mut official, mut compatible] =
            both(|| scenario(card(name, Stage::Basic), setup(id), side(sick())));
        let holder = |game: &Game| {
            let active = game.active(YOU).card();
            if game.id_of(active) == id {
                active
            } else {
                game.bench(YOU, 0).card()
            }
        };
        let card = holder(&official);
        assert_eq!(ability_of(&mut official, card), None, "{i} {name}");
        let card = holder(&compatible);
        let ability = ability_of(&mut compatible, card);
        assert_eq!(ability.is_some(), compat, "{i} {name}");
        if let Some(ability) = ability {
            compatible.apply(ability);
            finish(&mut compatible);
        }
    }
}

/// 手札が無くても「アップテンポ」を使え、もどさずに 5 枚を引く。
#[test]
fn an_empty_hand_is_refilled_as_in_cabt() {
    let name = "アップテンポ";
    let (id, ..) = effect(name);
    let you = || side(id).deck([FIRE; 8]);
    let [mut official, mut compatible] =
        both(|| scenario(card(name, Stage::Basic), you(), side(PLAIN)));
    let card = official.active(YOU).card();
    assert_eq!(ability_of(&mut official, card), None);
    let card = compatible.active(YOU).card();
    let ability = ability_of(&mut compatible, card).unwrap();
    compatible.apply(ability);
    finish(&mut compatible);
    assert_eq!(compatible.ids(YOU, Zone::Hand), [FIRE; 5]);
}

/// ベンチに出したとき、進化させたとき、バトル場に出たときに、宣言して使う特性。
#[test]
fn declared_abilities_are_offered_as_in_cabt() {
    type Enter = fn(&mut Game, CardId) -> CardIdx;
    let play: Enter = |game, id| {
        let card = game.in_hand(YOU, id);
        game.apply(Choice::PlayBasic { card });
        card
    };
    let evolve: Enter = |game, id| {
        let (card, target) = (game.in_hand(YOU, id), game.active(YOU).card());
        game.apply(Choice::Evolve { card, target });
        card
    };
    let retreat: Enter = |game, _| {
        let (latias, holder) = (game.bench(YOU, 0).card(), game.bench(YOU, 1).card());
        game.apply(Choice::Retreat);
        for _ in 0..2 {
            if game.offers(Choice::Card(latias)) {
                game.choose(latias);
                break;
            }
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        holder
    };
    let in_hand = |id| side(PLAIN).hand([id]);
    let on_bench = |id| {
        let active = side(pokemon(PLAIN).energies([FIRE]));
        active.bench(LATIAS).bench(id)
    };
    let confused = || side(pokemon(PLAIN).condition(SpecialCondition::Confused));
    let cases = [
        ("いきなりけずる", Stage::Basic, side(PLAIN), play),
        ("おさそいウインク", Stage::Stage1, side(PLAIN), evolve),
        ("でたとこハンマー", Stage::Stage1, side(PLAIN), evolve),
        ("パニックプリズン", Stage::Stage1, confused(), evolve),
        ("ラスターアシスト", Stage::Basic, side(PLAIN), retreat),
    ];
    for (name, stage, opponent, enter) in cases {
        let (id, ..) = effect(name);
        let you = if name == "ラスターアシスト" {
            on_bench(id)
        } else {
            in_hand(id)
        };
        let [mut official, mut compatible] =
            both(|| scenario(card(name, stage), you.clone(), opponent.clone()));
        let card = enter(&mut official, id);
        assert_eq!(ability_of(&mut official, card), None, "{name}");
        let card = enter(&mut compatible, id);
        let ability = ability_of(&mut compatible, card);
        compatible.apply(ability.unwrap_or_else(|| panic!("{name}")));
        finish(&mut compatible);
        assert_eq!(ability_of(&mut compatible, card), None, "{name}");
    }
}
