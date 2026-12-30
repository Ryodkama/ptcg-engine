//! 特殊エネルギーの効果文が、対戦で働くことのテスト（#147）と、エネルギーを個数で数えること（#133）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, CardIdx, CardTag, CardTags, Choice, DamageCounters, DamageMark,
    DecisionKind, EnergyType, GameState, PlayerId, PrizeCount, RetreatCost, SpecialCondition,
    Stage, TrainerKind, Zone,
};

use crate::data::{CardData, Pokemon, PokemonAttack, SpecialEnergy};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, energy, trainer};

mod sun_moon;
mod xy;

const PLAIN_ONE: &str =
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。";

/// 確かめるポケモン。炎のたね、HP 100。
const HOLDER: CardId = CardId(1);
/// HP 300 で、200 ダメージのワザを持つ炎のたねポケモン。
const FIGHTER: CardId = CardId(2);
/// 確かめる特殊エネルギー。
const SPECIAL: CardId = CardId(3);
/// もう 1 種類の特殊エネルギー。
const OTHER: CardId = CardId(4);
const FIRE: CardId = CardId(5);
const CARD: CardId = CardId(6);
/// 進化した [`HOLDER`] の、進化前のポケモン。
const BASE: CardId = CardId(7);
const MIDDLE: CardId = CardId(8);

fn special(id: CardId, text: &str) -> SpecialEnergy {
    SpecialEnergy {
        id,
        name: format!("とくしゅ{}エネルギー", id.0),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: text.to_owned(),
    }
}

/// [`HOLDER`] と特殊エネルギーを決めて作る場面。
struct Table {
    holder: Pokemon,
    fighter: Pokemon,
    special: SpecialEnergy,
    other: SpecialEnergy,
    card: CardData,
}

impl Table {
    fn new(text: &str) -> Self {
        let mut fighter = basic(FIGHTER.0, "たたかうポケモン", 300);
        fighter.attacks.push(attack(Some((200, None)), ""));
        Self {
            holder: basic(HOLDER.0, "ためすポケモン", 100),
            fighter,
            special: special(SPECIAL, text),
            other: special(OTHER, DOUBLE_WEAKER),
            card: trainer(CARD.0, TrainerKind::Item, ""),
        }
    }

    /// [`HOLDER`] のタイプと進化段階を変える。
    fn holder(mut self, pokemon_type: EnergyType, stage: Stage) -> Self {
        self.holder.pokemon_type = pokemon_type;
        self.holder.stage = stage;
        self.holder.evolves_from = match stage {
            Stage::Basic | Stage::Restored | Stage::VUnion => None,
            Stage::Stage1 => Some("しんかまえ".to_owned()),
            Stage::Stage2 => Some("とちゅう".to_owned()),
            Stage::Mega | Stage::Break | Stage::VMax | Stage::VStar => {
                Some("しんかまえ".to_owned())
            }
        };
        self
    }

    /// [`HOLDER`] に、エネルギー `cost` のワザを足す。
    fn attack(mut self, cost: &[EnergyType], damage: u16, text: &str) -> Self {
        let mut added = attack((damage > 0).then_some((damage, None)), text);
        added.cost = cost.to_vec();
        self.holder.attacks.push(added);
        self
    }

    fn fighter(mut self, text: &str) -> Self {
        self.fighter.attacks = vec![attack(Some((30, None)), text)];
        self
    }

    fn card(mut self, kind: TrainerKind, text: &str) -> Self {
        self.card = trainer(CARD.0, kind, text);
        self
    }

    fn scenario(self) -> Scenario {
        let mut middle = basic(MIDDLE.0, "とちゅう", 90);
        middle.stage = Stage::Stage1;
        middle.evolves_from = Some("しんかまえ".to_owned());
        let cards = vec![
            CardData::Pokemon(self.holder),
            CardData::Pokemon(self.fighter),
            CardData::SpecialEnergy(self.special),
            CardData::SpecialEnergy(self.other),
            energy(FIRE.0),
            self.card,
            CardData::Pokemon(basic(BASE.0, "しんかまえ", 60)),
            CardData::Pokemon(middle),
        ];
        Scenario::new(db(cards)).turn(3)
    }

    fn game(self, you: Side, opponent: Side) -> Game {
        let side = |side: Side| side.prizes([FIRE; 6]).deck([FIRE; 9]);
        self.scenario()
            .you(side(you))
            .opponent(side(opponent))
            .build()
    }

    /// `energies` のついた [`HOLDER`] がバトル場にいて、相手が [`FIGHTER`] の対戦。
    fn attached<const N: usize>(self, energies: [CardId; N]) -> Game {
        let you = Side::new().active(pokemon(HOLDER).energies(energies));
        self.game(you.bench(FIGHTER), Side::new().active(FIGHTER))
    }

    /// 使えるワザの番号。
    fn usable<const N: usize>(self, energies: [CardId; N]) -> Vec<u8> {
        self.attached(energies).offered_attacks()
    }
}

use EnergyType::{Colorless, Darkness, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water};

const DOUBLE_WEAKER: &str = "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは「-20」される。";
const LUMINOUS: &str = "このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。このカードをつけているポケモンに、このカード以外の特殊エネルギーがついているなら、無色エネルギー1個ぶんとしてはたらく。";
const TWO_TYPES: &str = "このカードは「ロケット団のポケモン」にしかつけられず、「ロケット団のポケモン」以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー2個ぶんとしてはたらく。";
const IGNITION: &str = "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。進化ポケモンについているなら、無色エネルギー3個ぶんとしてはたらく。";
const JET: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からベンチポケモンにつけたとき、このカードをつけたポケモンを、バトルポケモンと入れ替える。";
const DRAW_FOUR: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、自分の山札を4枚引く。";
const RETURNS: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、もとのポケモンにつけなおす。";
const TO_HAND: &str = "このカードは、ポケモンについているかぎり、炎エネルギー1個ぶんとしてはたらく。このカードをつけている炎ポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、手札にもどす。";
const SPIKE: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを2個のせる。";
const FEWER_PRIZES: &str = "このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。対戦中、自分の「レガシーエネルギー」のこの効果は、1回しかはたらかない。";
const AWAKE: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンはねむり・マヒ・こんらんにならず、受けているねむり・マヒ・こんらんは、すべて回復する。";
const TEMPLE: &str = "おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー1個ぶんとしてはたらく。";
const DISCARD_ALL: &str = "このポケモンについているエネルギーを、すべてトラッシュする。";

fn card_of(choice: Choice) -> Option<CardIdx> {
    if let Choice::Card(card) = choice {
        Some(card)
    } else {
        None
    }
}

fn offered(game: &mut Game) -> Vec<CardId> {
    let choices = game.decision().choices().to_vec();
    let mut ids: Vec<CardId> = choices
        .into_iter()
        .filter_map(card_of)
        .map(|card| game.id_of(card))
        .collect();
    ids.sort();
    ids
}

fn choose(game: &mut Game, id: CardId) {
    let choices = game.decision().choices().to_vec();
    let mut cards = choices.into_iter().filter_map(card_of);
    let card = cards.find(|&card| game.id_of(card) == id);
    game.choose(card.unwrap_or_else(|| panic!("{id:?} を選べない")));
}

fn energies(game: &Game, player: PlayerId) -> Vec<CardId> {
    let energies = game.active(player).energies();
    energies.iter().map(|&card| game.id_of(card)).collect()
}

/// 手札の `energy` を、バトルポケモンか `bench` 番目のベンチポケモンにつける。
fn attach(energy: CardId, bench: Option<usize>, game: &mut Game) {
    let to = bench.map_or_else(|| game.active(YOU), |i| game.bench(YOU, i));
    let to = to.card();
    let energy = game.in_hand(YOU, energy);
    game.apply(Choice::Attach { energy, to });
}

fn can_attach(game: &mut Game, energy: CardId) -> bool {
    let to = game.active(YOU).card();
    let energy = game.in_hand(YOU, energy);
    game.offers(Choice::Attach { energy, to })
}

fn active(game: &Game, player: PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

// --- 働くタイプと個数 ---

/// ほかの特殊エネルギーがつくと、無色になる。2 枚ついているときは、どちらも無色（公式 Q&A のルミナス
/// エネルギー）。
#[effect_test(
    "このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。このカードをつけているポケモンに、このカード以外の特殊エネルギーがついているなら、無色エネルギー1個ぶんとしてはたらく。"
)]
fn every_type_until_another_special_energy_is_attached() {
    let table = || {
        Table::new(LUMINOUS)
            .attack(&[Water], 10, "")
            .attack(&[Colorless; 2], 10, "")
    };
    assert_eq!(table().usable([SPECIAL]), [0]);
    assert_eq!(table().usable([SPECIAL, FIRE]), [0, 1]);
    assert_eq!(table().usable([SPECIAL, SPECIAL]), [1]);
    assert_eq!(table().usable([SPECIAL, OTHER]), [1]);
}

/// どのポケモンについているかで、働くタイプと個数が変わる。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。2進化ポケモンについているなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。"
)]
fn provisions_follow_the_stage_of_the_holder() {
    let after = |rest: &str| format!("{PLAIN_ONE}{rest}");
    let on_stage2 =
        after("2進化ポケモンについているなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。");
    let on_basic =
        after("たねポケモンについているなら、すべてのタイプのエネルギー1個ぶんとしてはたらく。");
    let usable = |text: &str, stage| {
        Table::new(text)
            .holder(Fire, stage)
            .attack(&[Colorless], 10, "")
            .attack(&[Water], 10, "")
            .attack(&[Water, Grass], 10, "")
            .attack(&[Colorless; 3], 10, "")
            .usable([SPECIAL])
    };
    assert_eq!(usable(&on_stage2, Stage::Stage2), [0, 1, 2]);
    assert_eq!(usable(&on_stage2, Stage::Stage1), [0]);
    assert_eq!(usable(&on_basic, Stage::Basic), [0, 1]);
    assert_eq!(usable(&on_basic, Stage::Stage1), [0]);
    assert_eq!(usable(IGNITION, Stage::Basic), [0]);
    assert_eq!(usable(IGNITION, Stage::Stage1), [0, 3]);
}

/// サイドの残りが相手より多いあいだだけ、進化ポケモンに 3 個ぶん。ルールを持つポケモンには働かない。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、このカードは、進化ポケモン（「ルールを持つポケモン」をのぞく）についているかぎり、すべてのタイプのエネルギー3個ぶんとしてはたらく。"
)]
fn three_units_only_while_behind_on_prizes() {
    let text = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、このカードは、進化ポケモン（「ルールを持つポケモン」をのぞく）についているかぎり、すべてのタイプのエネルギー3個ぶんとしてはたらく。";
    let usable = |stage, tags: &[CardTag], opponent_prizes: usize| {
        let mut table = Table::new(text)
            .holder(Fire, stage)
            .attack(&[Water, Water, Grass], 10, "");
        table.holder.tags = CardTags::new(tags.iter().copied()).unwrap();
        let you = Side::new().active(pokemon(HOLDER).energies([SPECIAL]));
        let mut game = table
            .scenario()
            .you(you.prizes([FIRE; 4]))
            .opponent(
                Side::new()
                    .active(FIGHTER)
                    .prizes(vec![FIRE; opponent_prizes]),
            )
            .build();
        !game.offered_attacks().is_empty()
    };
    assert!(usable(Stage::Stage1, &[], 3));
    assert!(!usable(Stage::Stage1, &[], 4));
    assert!(!usable(Stage::Basic, &[], 3));
    assert!(!usable(Stage::Stage1, &[CardTag::RuleBox], 3));
}

/// 2 個ぶんを、1 個ごとに超か悪として使う。
#[effect_test(
    "このカードは「ロケット団のポケモン」にしかつけられず、「ロケット団のポケモン」以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー2個ぶんとしてはたらく。"
)]
fn two_types_pay_for_either_type() {
    let mut table = Table::new(TWO_TYPES)
        .attack(&[Psychic, Darkness], 10, "")
        .attack(&[Psychic, Psychic], 10, "")
        .attack(&[Darkness, Colorless], 10, "")
        .attack(&[Psychic, Fire], 10, "")
        .attack(&[Psychic, Darkness, Colorless], 10, "");
    table.holder.name = "ロケット団のポケモン".to_owned();
    assert_eq!(table.usable([SPECIAL]), [0, 1, 2]);

    // ほかのポケモンにはつけられない。
    let you = Side::new().active(HOLDER).hand([SPECIAL, FIRE]);
    let mut game = Table::new(TWO_TYPES).game(you, Side::new().active(FIGHTER));
    assert!(!can_attach(&mut game, SPECIAL));
    assert!(can_attach(&mut game, FIRE));
}

/// 効果でなら、つけられないポケモンにもつけ、そのあとトラッシュする（公式 Q&A のセキタンザンVMAX「ふんかだん」と
/// ダブルドラゴンエネルギー）。つけたことに変わりはないので、「その後、」も行う（公式 Q&A のニンフィアEX
/// 「プレシャスリボン」のつけ替えから類推）。
#[effect_test(
    "このカードは「ロケット団のポケモン」にしかつけられず、「ロケット団のポケモン」以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー2個ぶんとしてはたらく。"
)]
fn an_effect_attaches_energy_that_cannot_stay() {
    let text = "自分の手札からエネルギーを1枚選び、このポケモンにつける。その後、このポケモンのHPを「60」回復する。";
    let you = Side::new()
        .active(pokemon(HOLDER).counters(7))
        .hand([SPECIAL]);
    let mut game = Table::new(TWO_TYPES)
        .attack(&[], 0, text)
        .game(you, Side::new().active(FIGHTER));
    game.use_attack(0);
    choose(&mut game, SPECIAL);
    game.decision();
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
    assert_eq!(energies(&game, YOU), []);
    assert_eq!(game.ids(YOU, Zone::Discard), [SPECIAL]);
}

/// ドラゴンポケモンだけにつけられる。
#[effect_test(
    "このカードはドラゴンポケモンにしかつけられず、ついているかぎりすべてのタイプのエネルギー2個ぶんとしてはたらく。（このカードがドラゴンポケモン以外についているなら、トラッシュする。）"
)]
fn two_units_only_for_dragon_pokemon() {
    let text = "このカードはドラゴンポケモンにしかつけられず、ついているかぎりすべてのタイプのエネルギー2個ぶんとしてはたらく。（このカードがドラゴンポケモン以外についているなら、トラッシュする。）";
    for (pokemon_type, usable) in [(EnergyType::Dragon, true), (Fire, false)] {
        let you = Side::new().active(HOLDER).hand([SPECIAL]);
        let mut game = Table::new(text)
            .holder(pokemon_type, Stage::Basic)
            .attack(&[Water, Grass], 10, "")
            .game(you, Side::new().active(FIGHTER));
        assert_eq!(can_attach(&mut game, SPECIAL), usable);
        if usable {
            attach(SPECIAL, None, &mut game);
            assert_eq!(game.offered_attacks(), [0]);
        }
    }
}

// --- ついているあいだの効果 ---

/// 相手のポケモンへのダメージだけが小さくなる（公式 Q&A のヒノヤコマ「ヒートダイブ」）。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは「-20」される。"
)]
fn damage_to_the_opponent_is_reduced_per_card() {
    let to_self = "このポケモンにも30ダメージ。";
    for (attached, counters) in [(vec![SPECIAL], 6), (vec![SPECIAL, SPECIAL], 4)] {
        let you = Side::new().active(pokemon(HOLDER).energies(attached));
        let mut game = Table::new(DOUBLE_WEAKER)
            .attack(&[Colorless; 2], 80, to_self)
            .game(you, Side::new().active(FIGHTER));
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        assert_eq!(game.damage_counters(YOU), DamageCounters(3));
    }
}

const TIMES_120: &str =
    "このポケモンについているエネルギーを2枚までトラッシュし、その枚数×120ダメージ。";

/// [`TIMES_120`] のワザ。
fn spending() -> PokemonAttack {
    attack(Some((120, Some(DamageMark::Times))), TIMES_120)
}

/// `ids` を選んで終える。選ぶたびに、保存して復元する。
fn spend(game: &mut Game, ids: &[CardId]) {
    for &id in ids {
        game.decision();
        let saved = serde_json::to_value(game.state()).unwrap();
        let restored = GameState::restore(saved, game.catalog()).unwrap();
        *game.state_mut() = restored;
        choose(game, id);
    }
    if game.offers(Choice::Done) {
        game.done();
    }
    game.decision();
}

/// ダメージを増減する特殊エネルギーをトラッシュするワザでも、トラッシュする前の効果で計算する（公式 Q&A の
/// ゲッコウガex「ぶんしんれんだ」と「ダブルターボエネルギー」、サンダー「10まんボルト」と
/// 「ボルト雷エネルギー」）。写したワザでも同じ。
#[test]
fn damage_is_calculated_before_the_energies_are_discarded() {
    let copy = "相手のバトルポケモンが持つワザを1つ選び、このワザとして使う。";
    for copied in [false, true] {
        let mut table = Table::new(DOUBLE_WEAKER);
        if copied {
            table = table.attack(&[], 0, copy);
            table.fighter.attacks = vec![spending()];
        } else {
            table.holder.attacks.push(spending());
        }
        let mut game = table.attached([SPECIAL, FIRE]);
        game.use_attack(0);
        if copied {
            let copied = game.decision().choices()[0];
            game.apply(copied);
        }
        spend(&mut game, &[SPECIAL, FIRE]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(22));
        assert_eq!(energies(&game, YOU), []);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), 2);
    }

    let stronger = "このカードは、ポケモンについているかぎり、雷エネルギー1個ぶんとしてはたらく。このカードをつけている雷ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。";
    let text = "このポケモンについている雷エネルギーをすべてトラッシュし、その枚数×50ダメージ。";
    let mut table = Table::new(stronger).holder(Lightning, Stage::Basic);
    let all = attack(Some((50, Some(DamageMark::Times))), text);
    table.holder.attacks.push(all);
    let mut game = table.attached([SPECIAL, SPECIAL]);
    game.use_attack(0);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(14));
    assert_eq!(energies(&game, YOU), []);
}

/// 選んだ相手のポケモンへのダメージも、エネルギーを動かす前の効果で計算する（公式 Q&A のゲッコウガex
/// 「ぶんしんれんだ」、ガブリアスex「ソニックダイブ」、オーガポン いどのめんex「げきりゅうポンプ」と
/// 「ダブルターボエネルギー」）。
#[test]
fn damage_to_chosen_pokemon_is_calculated_before_the_energies_move() {
    let discard = "このポケモンについているエネルギーを2個トラッシュし、相手のポケモン1匹に、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let shuffle = "このポケモンについているエネルギーをすべて山札にもどして切り、相手のポケモン1匹に、220ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let wish = "のぞむなら、このポケモンについているエネルギーを3個選び、山札にもどして切る。その場合、相手のベンチポケモン1匹にも、120ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for (text, damage, counters) in [
        (discard, None, 10),
        (shuffle, None, 20),
        (wish, Some((100, None)), 10),
    ] {
        let mut table = Table::new(DOUBLE_WEAKER);
        table.holder.attacks.push(attack(damage, text));
        let you = Side::new().active(pokemon(HOLDER).energies([SPECIAL]));
        let mut game = table.game(you, Side::new().active(FIGHTER).bench(FIGHTER));
        let target = game.bench(OPPONENT, 0).card();
        game.use_attack(0);
        while game.waiting().0 == YOU {
            let saved = serde_json::to_value(game.state()).unwrap();
            *game.state_mut() = GameState::restore(saved, game.catalog()).unwrap();
            let choices = game.decision().choices().to_vec();
            let next = if choices.contains(&Choice::Card(target)) {
                Choice::Card(target)
            } else {
                choices[0]
            };
            game.apply(next);
        }
        let damage = game.bench(OPPONENT, 0).damage_counters();
        assert_eq!(damage, DamageCounters(counters), "{text}");
        assert_eq!(energies(&game, YOU), []);
    }
}

/// 2 回連続で使うワザは、1 回ごとに、残っている特殊エネルギーの効果で計算する。
#[test]
fn each_of_two_attacks_uses_the_energies_left() {
    let twice = "場に「お祭り会場」が出ているなら、このポケモンは、持っているワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）";
    let mut table = Table::new(DOUBLE_WEAKER).card(TrainerKind::Stadium, NOT_TESTED);
    if let CardData::Trainer(festival) = &mut table.card {
        festival.name = "お祭り会場".to_owned();
    }
    table.holder.abilities.push(ability(twice));
    table.holder.attacks.push(spending());
    let holder = pokemon(HOLDER).energies([SPECIAL, SPECIAL]);
    let you = Side::new().active(holder).stadium(CARD);
    let mut game = table.game(you, Side::new().active(FIGHTER));
    for counters in [8, 18] {
        game.use_attack(0);
        spend(&mut game, &[SPECIAL]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
    assert_eq!(energies(&game, YOU), []);
}

/// 「このカードをつけている●ポケモン」の効果は、そのタイプのポケモンだけが受ける。
#[effect_test(
    "このカードは、ポケモンについているかぎり、草エネルギー1個ぶんとしてはたらく。このカードをつけている草ポケモンは、最大HPが「＋20」される。"
)]
fn effects_need_a_holder_of_the_type() {
    let text = |own: &str, effect: &str| {
        format!(
            "このカードは、ポケモンについているかぎり、{own}エネルギー1個ぶんとしてはたらく。このカードをつけている{own}ポケモン{effect}"
        )
    };
    let hp = text("草", "は、最大HPが「＋20」される。");
    for (pokemon_type, expected) in [(Grass, 120), (Fire, 100)] {
        let game = Table::new(&hp)
            .holder(pokemon_type, Stage::Basic)
            .attached([SPECIAL]);
        let max = game.state().max_hp(game.active(YOU).card()).unwrap();
        assert_eq!(max.0, expected);
    }
    let retreat = text("鋼", "は、にげるためのエネルギーが、すべてなくなる。");
    for (pokemon_type, free) in [(Metal, true), (Fire, false)] {
        let mut table = Table::new(&retreat).holder(pokemon_type, Stage::Basic);
        table.holder.retreat = RetreatCost(2);
        assert_eq!(table.attached([SPECIAL]).offers(Choice::Retreat), free);
    }
    let stronger = text(
        "雷",
        "が使うワザの、相手のバトルポケモンへのダメージは「+20」される。",
    );
    for (pokemon_type, counters) in [(Lightning, 3), (Fire, 1)] {
        let mut game = Table::new(&stronger)
            .holder(pokemon_type, Stage::Basic)
            .attack(&[Lightning], 10, "")
            .attached([SPECIAL]);
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// ベンチの悪ポケモンは、相手のワザのダメージだけを受けない。
#[effect_test(
    "このカードは、ポケモンについているかぎり、悪エネルギー1個ぶんとしてはたらく。このカードをつけている悪ポケモンは、ベンチにいるかぎり、相手のワザのダメージを受けない。"
)]
fn benched_holders_are_safe_from_the_opponents_attacks() {
    let text = "このカードは、ポケモンについているかぎり、悪エネルギー1個ぶんとしてはたらく。このカードをつけている悪ポケモンは、ベンチにいるかぎり、相手のワザのダメージを受けない。";
    for (pokemon_type, counters) in [(Darkness, 0), (Fire, 2)] {
        let you = Side::new()
            .active(FIGHTER)
            .bench(pokemon(HOLDER).energies([SPECIAL]));
        let mut game = Table::new(text)
            .holder(pokemon_type, Stage::Basic)
            .fighter(
                "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
            )
            .game(you, Side::new().active(FIGHTER));
        game.end_turn();
        game.use_attack(0);
        choose(&mut game, HOLDER);
        game.decision();
        let taken = game.bench(YOU, 0).damage_counters();
        assert_eq!(taken, DamageCounters(counters));
    }
}

/// 受けている特殊状態は、つけたときに回復し、ついているあいだはならない。残りの特殊状態には関わらない。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンはねむり・マヒ・こんらんにならず、受けているねむり・マヒ・こんらんは、すべて回復する。"
)]
fn conditions_are_removed_when_the_energy_is_attached() {
    let bubble = "このカードは、ポケモンについているかぎり、水エネルギー1個ぶんとしてはたらく。このカードをつけている水ポケモンは、特殊状態にならず、受けている特殊状態は、すべて回復する。";
    for (text, poisoned) in [(AWAKE, true), (bubble, false)] {
        let holder = pokemon(HOLDER)
            .condition(SpecialCondition::Poisoned)
            .condition(SpecialCondition::Asleep);
        let you = Side::new().active(holder).hand([SPECIAL]);
        let mut game = Table::new(text)
            .holder(Water, Stage::Basic)
            .fighter("相手のバトルポケモンをこんらんにする。")
            .game(you, Side::new().active(FIGHTER));
        attach(SPECIAL, None, &mut game);
        game.decision();
        let conditions = game.active(YOU).conditions();
        assert!(!conditions.has(SpecialCondition::Asleep));
        assert_eq!(conditions.has(SpecialCondition::Poisoned), poisoned);
        game.end_turn();
        game.use_attack(0);
        game.decision();
        let conditions = game.active(YOU).conditions();
        assert!(!conditions.has(SpecialCondition::Confused));
    }
}

/// ワザの効果は受けず、ワザのダメージは受ける。
#[effect_test(
    "このカードは、ポケモンについているかぎり、闘エネルギー1個ぶんとしてはたらく。このカードをつけている闘ポケモンは、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）"
)]
fn holders_do_not_receive_effects_of_attacks() {
    let text = "このカードは、ポケモンについているかぎり、闘エネルギー1個ぶんとしてはたらく。このカードをつけている闘ポケモンは、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）";
    for (pokemon_type, confused) in [(Fighting, false), (Fire, true)] {
        let mut game = Table::new(text)
            .holder(pokemon_type, Stage::Basic)
            .fighter("相手のバトルポケモンをこんらんにする。")
            .attached([SPECIAL]);
        game.end_turn();
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(YOU), DamageCounters(3));
        let conditions = game.active(YOU).conditions();
        assert_eq!(conditions.has(SpecialCondition::Confused), confused);
    }
}

/// すでに受けている効果は、あとから特殊エネルギーをつけてもなくならない（上級ガイド p.36）。
#[effect_test("次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。")]
fn effects_received_before_the_energy_remain() {
    let later = "次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。";
    let text = format!(
        "{PLAIN_ONE}このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）"
    );
    for (attached_first, knocked_out) in [(true, false), (false, true)] {
        let holder = pokemon(HOLDER).energies(attached_first.then_some(SPECIAL));
        let you = Side::new().active(holder).bench(FIGHTER).hand([SPECIAL]);
        let mut game = Table::new(&text)
            .fighter(later)
            .game(you, Side::new().active(FIGHTER));
        game.end_turn();
        game.use_attack(0);
        if !attached_first {
            attach(SPECIAL, None, &mut game);
        }
        game.end_turn();
        let prize = DecisionKind::TakePrize { count: 1 };
        assert_eq!(game.waiting() == (OPPONENT, prize), knocked_out);
    }
}

// --- 出来事に合わせて働く効果 ---

/// ダメージを受けたときについていれば、ついている枚数ぶん働く。きぜつしても働く。先にそのワザの効果で
/// 外れていれば働かない（公式 Q&A のマスカーニャ「トリックマント」とスパイクエネルギー）。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを2個のせる。"
)]
fn attackers_get_counters_for_each_spike() {
    let mut knocked_out = Table::new(SPIKE).attached([SPECIAL]);
    knocked_out.end_turn();
    knocked_out.use_attack(0);
    knocked_out.decision();
    assert_eq!(knocked_out.damage_counters(OPPONENT), DamageCounters(2));

    let discards = "相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。";
    for (text, counters) in [("", 4), (discards, 2)] {
        let mut game = Table::new(SPIKE).fighter(text).attached([SPECIAL, SPECIAL]);
        game.end_turn();
        game.use_attack(0);
        if !text.is_empty() {
            choose(&mut game, SPECIAL);
        }
        while game.waiting().1 != DecisionKind::MainAction {
            let first = *game.decision().choices().first().unwrap();
            game.apply(first);
        }
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

/// 手札からベンチポケモンにつけたときだけ、必ず入れ替える（公式 Q&A のジェットエネルギー）。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からベンチポケモンにつけたとき、このカードをつけたポケモンを、バトルポケモンと入れ替える。"
)]
fn attaching_from_the_hand_to_the_bench_switches() {
    for (bench, expected) in [(Some(0), HOLDER), (None, FIGHTER)] {
        let you = Side::new().active(FIGHTER).bench(HOLDER).hand([SPECIAL]);
        let mut game = Table::new(JET).game(you, Side::new().active(FIGHTER));
        attach(SPECIAL, bench, &mut game);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(active(&game, YOU), expected);
        assert_eq!(energies(&game, YOU), [SPECIAL]);
    }
}

/// 効果で手札からつけても働く（公式 Q&A のイーブイ「おうえん」）。つけ替えたときは働かない。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、自分の山札を4枚引く。"
)]
fn attaching_by_effects_counts_only_from_the_hand() {
    let from_hand = "自分の手札からエネルギーを1枚選び、自分のポケモンにつける。";
    let you = Side::new().active(HOLDER).hand([SPECIAL]);
    let mut game = Table::new(DRAW_FOUR)
        .attack(&[], 0, from_hand)
        .game(you, Side::new().active(FIGHTER));
    game.use_attack(0);
    choose(&mut game, SPECIAL);
    choose(&mut game, HOLDER);
    game.decision();
    assert_eq!(energies(&game, YOU), [SPECIAL]);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 4);

    let moves = "このポケモンについているエネルギーを1個選び、ベンチポケモンにつけ替える。";
    let mut moved = Table::new(DRAW_FOUR)
        .attack(&[], 0, moves)
        .attached([SPECIAL]);
    moved.use_attack(0);
    while moved.waiting().0 == YOU {
        let first = *moved.decision().choices().first().unwrap();
        moved.apply(first);
    }
    assert_eq!(moved.bench(YOU, 0).energies().len(), 1);
    assert!(moved.ids(YOU, Zone::Hand).is_empty());
}

/// つけた 1 枚だけが働き、もうついているものは働かない。ダメカンが無くてもつけられる。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、そのポケモンのHPを「30」回復する。"
)]
fn attaching_heals_the_holder() {
    let text = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、そのポケモンのHPを「30」回復する。";
    for (before, after) in [(8, 5), (0, 0)] {
        let you = Side::new()
            .active(pokemon(HOLDER).energies([SPECIAL]).counters(before))
            .hand([SPECIAL]);
        let mut game = Table::new(text).game(you, Side::new().active(FIGHTER));
        attach(SPECIAL, None, &mut game);
        game.decision();
        assert_eq!(game.damage_counters(YOU), DamageCounters(after));
    }
}

/// 超ポケモンにつけたときだけ、山札を見る。ベンチが満杯でもつけられるが、山札は見ない（公式 Q&A の
/// テレパス超エネルギー）。
#[effect_test(
    "このカードは、ポケモンについているかぎり、超エネルギー1個ぶんとしてはたらく。このカードを手札から超ポケモンにつけたとき、自分の山札から超タイプのたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。"
)]
fn attaching_to_a_psychic_pokemon_searches_the_deck() {
    let text = "このカードは、ポケモンについているかぎり、超エネルギー1個ぶんとしてはたらく。このカードを手札から超ポケモンにつけたとき、自分の山札から超タイプのたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。";
    for (pokemon_type, benched, searches) in
        [(Psychic, 0, true), (Psychic, 5, false), (Fire, 0, false)]
    {
        let you = (0..benched).fold(Side::new().active(HOLDER), |side, _| side.bench(FIGHTER));
        let mut game = Table::new(text)
            .holder(pokemon_type, Stage::Basic)
            .scenario()
            .you(you.hand([SPECIAL]).deck([HOLDER; 3]).prizes([FIGHTER; 6]))
            .opponent(Side::new().active(FIGHTER).prizes([FIGHTER; 6]))
            .build();
        attach(SPECIAL, None, &mut game);
        assert_eq!(game.waiting().1 != DecisionKind::MainAction, searches);
        if searches {
            choose(&mut game, HOLDER);
            choose(&mut game, HOLDER);
            assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
            assert_eq!(game.active(YOU).energies().len(), 1);
            let benched = (0..2).map(|i| game.id_of(game.bench(YOU, i).card()));
            assert!(benched.eq([HOLDER; 2]));
        }
    }
}

/// このポケモンのワザの効果でトラッシュしたときだけ、ワザのあとにつけなおす。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、もとのポケモンにつけなおす。"
)]
fn energy_discarded_by_the_attack_comes_back() {
    let mut game = Table::new(RETURNS)
        .attack(&[], 10, DISCARD_ALL)
        .attached([SPECIAL, FIRE, SPECIAL]);
    game.use_attack(0);
    while game.waiting().1 != DecisionKind::MainAction {
        let first = *game.decision().choices().first().unwrap();
        game.apply(first);
    }
    assert_eq!(energies(&game, YOU), [SPECIAL, SPECIAL]);
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRE]);

    // にげるためや、相手のワザでトラッシュしたときは、もどらない。
    let mut retreat = Table::new(RETURNS).attached([SPECIAL]);
    retreat.apply(Choice::Retreat);
    choose(&mut retreat, SPECIAL);
    choose(&mut retreat, FIGHTER);
    assert_eq!(retreat.ids(YOU, Zone::Discard), [SPECIAL]);
    let mut theirs = Table::new(RETURNS)
        .fighter("相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。")
        .attached([SPECIAL]);
    theirs.end_turn();
    theirs.use_attack(0);
    choose(&mut theirs, SPECIAL);
    theirs.decision();
    assert_eq!(theirs.ids(YOU, Zone::Discard), [SPECIAL]);
}

/// 炎ポケモンのワザの効果でトラッシュしたときだけ、手札にもどす。
#[effect_test(
    "このカードは、ポケモンについているかぎり、炎エネルギー1個ぶんとしてはたらく。このカードをつけている炎ポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、手札にもどす。"
)]
fn energy_discarded_by_a_fire_pokemon_returns_to_the_hand() {
    for (pokemon_type, returned) in [(Fire, true), (Water, false)] {
        let mut game = Table::new(TO_HAND)
            .holder(pokemon_type, Stage::Basic)
            .attack(&[], 10, DISCARD_ALL)
            .attached([SPECIAL]);
        game.use_attack(0);
        game.decision();
        let [hand, discard] = [Zone::Hand, Zone::Discard].map(|zone| game.ids(YOU, zone));
        assert_eq!(hand.contains(&SPECIAL), returned);
        assert_eq!(discard.contains(&SPECIAL), !returned);
        assert!(energies(&game, YOU).is_empty());
    }
}

/// 相手のワザのダメージできぜつしたとき、対戦中に 1 回だけ、とられるサイドが少なくなる。
/// 別の刷りも、名前が同じなら合わせて 1 回。
#[effect_test(
    "このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。対戦中、自分の「レガシーエネルギー」のこの効果は、1回しかはたらかない。"
)]
fn fewer_prizes_once_per_game() {
    let mut table = Table::new(FEWER_PRIZES);
    table.special.name = "レガシーエネルギー".to_owned();
    table.holder.prizes = PrizeCount(2);
    // OTHER は、同じカードの別の刷り。
    table.other = SpecialEnergy {
        id: OTHER,
        ..table.special.clone()
    };
    let holder = |energy| pokemon(HOLDER).energies([energy]);
    let you = Side::new().active(holder(SPECIAL)).bench(holder(OTHER));
    let mut game = table.game(you, Side::new().active(FIGHTER));
    assert!(
        game.state()
            .observe(OPPONENT)
            .player(YOU)
            .once_per_game()
            .is_empty()
    );
    game.end_turn();
    game.use_attack(0);
    assert_eq!(game.waiting().1, DecisionKind::TakePrize { count: 1 });
    game.take_prize(0);
    choose(&mut game, HOLDER);
    let used = game.state().observe(OPPONENT);
    assert_eq!(used.player(YOU).once_per_game(), [SPECIAL]);
    game.end_turn();
    game.use_attack(0);
    assert_eq!(game.waiting().1, DecisionKind::TakePrize { count: 2 });
}

/// とられるサイドの枚数は、きぜつしたときに決まる。きぜつしたときの特性でエネルギーをつけ替えても変わらない。
#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、このポケモンについている水エネルギーを2枚まで選び、ベンチポケモン1匹につけ替える。"
)]
fn prizes_are_decided_before_the_energy_moves() {
    let moves = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、このポケモンについている水エネルギーを2枚まで選び、ベンチポケモン1匹につけ替える。";
    let mut table = Table::new(FEWER_PRIZES);
    table.special.name = "レガシーエネルギー".to_owned();
    table.holder.prizes = PrizeCount(2);
    table.holder.abilities.push(ability(moves));
    let mut game = table.attached([SPECIAL]);
    game.end_turn();
    game.use_attack(0);
    choose(&mut game, SPECIAL);
    choose(&mut game, FIGHTER);
    assert_eq!(game.waiting().1, DecisionKind::TakePrize { count: 1 });
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);
    let view = game.state().observe(OPPONENT);
    assert_eq!(view.player(YOU).once_per_game(), [SPECIAL]);
}

/// 自分の番の終わりにだけトラッシュする。
#[effect_test(
    "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。進化ポケモンについているなら、無色エネルギー3個ぶんとしてはたらく。"
)]
fn energy_is_discarded_at_the_end_of_its_owners_turn() {
    let side = || Side::new().active(pokemon(HOLDER).energies([SPECIAL, FIRE]));
    let mut game = Table::new(IGNITION).game(side(), side());
    game.end_turn();
    game.decision();
    assert_eq!(energies(&game, YOU), [FIRE]);
    assert_eq!(energies(&game, OPPONENT), [SPECIAL, FIRE]);
    game.end_turn();
    game.decision();
    assert_eq!(energies(&game, OPPONENT), [FIRE]);
}

// --- 特殊エネルギーに関わる効果 ---

/// 効果のなくなった特殊エネルギーは、無色 1 個ぶんで、ついているあいだの効果も出来事の効果も働かない。
/// つけられるポケモンの制限は残る。
#[effect_test(
    "おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー1個ぶんとしてはたらく。"
)]
fn a_stadium_negates_special_energies() {
    let table = |text| Table::new(text).card(TrainerKind::Stadium, TEMPLE);
    let you = || Side::new().stadium(CARD);
    let theirs = || Side::new().active(FIGHTER);
    let with = |energies: &[CardId]| pokemon(HOLDER).energies(energies.to_vec());

    let mut paid = table(LUMINOUS)
        .attack(&[Water], 10, "")
        .attack(&[Colorless], 10, "")
        .attack(&[Colorless; 2], 10, "")
        .game(you().active(with(&[OTHER])), theirs());
    assert_eq!(paid.offered_attacks(), [1]);
    paid.use_attack(1);
    paid.decision();
    assert_eq!(paid.damage_counters(OPPONENT), DamageCounters(1));

    let mut jet = table(JET).game(
        you().active(FIGHTER).bench(HOLDER).hand([SPECIAL]),
        theirs(),
    );
    attach(SPECIAL, Some(0), &mut jet);
    jet.decision();
    assert_eq!(active(&jet, YOU), FIGHTER);

    let mut discarded = table(RETURNS)
        .attack(&[], 10, DISCARD_ALL)
        .game(you().active(with(&[SPECIAL])), theirs());
    discarded.use_attack(0);
    discarded.decision();
    assert_eq!(discarded.ids(YOU, Zone::Discard), [SPECIAL]);

    let mut kept = table(IGNITION).game(you().active(with(&[SPECIAL])), theirs());
    kept.end_turn();
    kept.decision();
    assert_eq!(energies(&kept, YOU), [SPECIAL]);

    let mut rocket = table(TWO_TYPES).game(you().active(HOLDER).hand([SPECIAL]), theirs());
    assert!(!can_attach(&mut rocket, SPECIAL));
}

const FUSION: &str = "このカードは「フュージョン」のポケモンにしかつけられず、「フュージョン」のポケモン以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらき、このカードをつけているポケモンは、相手のポケモンから特性の効果を受けない。";
const BREACH: &str = "このポケモンがいるかぎり、おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー1個ぶんとしてはたらく。";

/// [`FIGHTER`] が [`BREACH`] の特性を持ち、[`HOLDER`] が「フュージョン」の場面。ワザは無色 2 個と、水 1 個。
fn breach(text: &str) -> Table {
    let mut table = Table::new(text)
        .attack(&[Colorless; 2], 10, "")
        .attack(&[Water], 10, "");
    table.holder.tags = CardTags::new([CardTag::FusionStrike]).unwrap();
    table.fighter.abilities.push(ability(BREACH));
    table
}

/// スタジアムが無くても、特性だけで働く。特性がなくなれば、働かない。
#[effect_test(
    "このポケモンがいるかぎり、おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー1個ぶんとしてはたらく。"
)]
fn an_ability_negates_special_energies_while_it_works() {
    const NO_ABILITY: &str = "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。（新しくバトル場に出したポケモンもふくむ。）";
    let holder = || Side::new().active(pokemon(HOLDER).energies([OTHER]));
    let mut negated = breach(AWAKE).game(holder(), Side::new().active(FIGHTER));
    assert!(negated.offered_attacks().is_empty());
    let mut other = breach(AWAKE).game(holder(), Side::new().active(HOLDER));
    assert_eq!(other.offered_attacks(), [0]);
    let mut cancelled = breach(AWAKE)
        .card(TrainerKind::Item, NO_ABILITY)
        .game(holder().hand([CARD]), Side::new().active(FIGHTER));
    assert!(cancelled.offered_attacks().is_empty());
    cancelled.play(CARD);
    cancelled.decision();
    assert_eq!(cancelled.offered_attacks(), [0]);
}

/// 相手の「ゴーストブリーチ」は、「フュージョンエネルギー」のついたポケモンに届かず、いっしょについている
/// 特殊エネルギーも働く。自分のものは届く（公式 Q&A の「フュージョンエネルギー」と「ワープエネルギー」）。
#[test]
fn fusion_energies_keep_the_effects_from_the_opponents_ability() {
    let holder =
        |energies: &[CardId]| Side::new().active(pokemon(HOLDER).energies(energies.to_vec()));
    let theirs = || Side::new().active(FIGHTER);
    let mut alone = breach(FUSION).game(holder(&[SPECIAL]), theirs());
    assert_eq!(alone.offered_attacks(), [1]);
    let mut both = breach(FUSION).game(holder(&[OTHER, SPECIAL]), theirs());
    assert_eq!(both.offered_attacks(), [0, 1]);
    let mut weaker = breach(FUSION).game(holder(&[OTHER, SPECIAL]), theirs());
    weaker.use_attack(0);
    weaker.decision();
    assert_eq!(weaker.damage_counters(OPPONENT), DamageCounters(0));
    let own = holder(&[SPECIAL]).bench(FIGHTER);
    let mut own = breach(FUSION).game(own, Side::new().active(HOLDER));
    assert!(own.offered_attacks().is_empty());
}

/// 「〜以外についているなら、トラッシュする」もなくなる（公式 Q&A の「トリプル加速エネルギー」とヨノワール）。
#[test]
fn a_negated_energy_stays_on_a_pokemon_it_cannot_be_attached_to() {
    for (theirs, kept) in [(FIGHTER, true), (HOLDER, false)] {
        let you = Side::new().active(pokemon(HOLDER).energies([SPECIAL]));
        let mut game = breach(TWO_TYPES).game(you, Side::new().active(theirs));
        game.end_turn();
        game.decision();
        assert_eq!(!energies(&game, YOU).is_empty(), kept);
    }
}

/// 次の相手の番だけ、手札からつけられない。効果で手札からつけることもできない。
#[effect_test(
    "次の相手の番、相手は手札から特殊エネルギーを出してつけられず、スタジアムも出せない。"
)]
fn special_energies_cannot_be_attached_in_the_next_turn() {
    let forbid =
        "次の相手の番、相手は手札から特殊エネルギーを出してつけられず、スタジアムも出せない。";
    let from_hand = "自分の手札からエネルギーを1枚選び、自分のポケモンにつける。";
    let table = Table::new(AWAKE)
        .card(TrainerKind::Stadium, TEMPLE)
        .attack(&[], 0, from_hand)
        .fighter(forbid);
    let you = Side::new().active(HOLDER).hand([SPECIAL, FIRE, CARD]);
    let mut game = table.game(you, Side::new().active(FIGHTER));
    assert!(can_attach(&mut game, SPECIAL));
    game.end_turn();
    game.use_attack(0);
    assert!(!can_attach(&mut game, SPECIAL));
    assert!(can_attach(&mut game, FIRE));
    let stadium = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::Play { card: stadium }));
    game.use_attack(0);
    assert!(!offered(&mut game).contains(&SPECIAL));
    choose(&mut game, FIRE);
    choose(&mut game, HOLDER);
    game.end_turn();
    // 期限が切れたら、またつけられる。
    assert!(can_attach(&mut game, SPECIAL));
}

/// 「ACE SPEC」のカードを使えない効果は、手札からつける「ACE SPEC」のエネルギーにも、効果でつけるときも
/// 働く（公式 Q&A のポリゴンZ「クレイジーコード」とレガシーエネルギー）。
#[test]
fn ace_spec_energies_cannot_be_attached_from_the_hand() {
    let cancel = "このポケモンに「ポケモンのどうぐ」がついているなら、相手は手札から「ACE SPEC」のカードを出して使えない。";
    let from_hand = "自分の手札からエネルギーを1枚選び、自分のポケモンにつける。";
    for tool in [true, false] {
        let mut table = Table::new(AWAKE)
            .card(TrainerKind::Tool, NOT_TESTED)
            .attack(&[], 0, from_hand);
        table.special.tags = CardTags::new([CardTag::AceSpec]).unwrap();
        table.fighter.abilities.push(ability(cancel));
        let fighter = pokemon(FIGHTER).tools(tool.then_some(CARD));
        let you = Side::new().active(HOLDER).hand([SPECIAL, OTHER]);
        let mut game = table.game(you, Side::new().active(fighter));
        assert_eq!(can_attach(&mut game, SPECIAL), !tool);
        assert!(can_attach(&mut game, OTHER));
        game.use_attack(0);
        assert_eq!(offered(&mut game).contains(&SPECIAL), !tool);
    }
}

/// 特殊エネルギーがついているかを見る効果と、特殊エネルギーだけを選ぶ効果。
#[effect_test("相手の場のポケモンについている特殊エネルギーを1個選び、トラッシュする。")]
fn effects_can_look_for_special_energies() {
    let hammer = "相手の場のポケモンについている特殊エネルギーを1個選び、トラッシュする。";
    let game = |theirs: Vec<CardId>| {
        let opponent = Side::new().active(pokemon(FIGHTER).energies(theirs));
        let you = Side::new().active(HOLDER).hand([CARD]);
        Table::new(PLAIN_TEXT)
            .card(TrainerKind::Item, hammer)
            .game(you, opponent)
    };
    let mut both = game(vec![FIRE, SPECIAL]);
    both.play(CARD);
    assert_eq!(offered(&mut both), [SPECIAL]);
    choose(&mut both, SPECIAL);
    both.decision();
    assert_eq!(energies(&both, OPPONENT), [FIRE]);
    let mut none = game(vec![FIRE]);
    let card = none.in_hand(YOU, CARD);
    assert!(!none.offers(Choice::Play { card }));

    let bonus = "このポケモンに特殊エネルギーがついているなら、70ダメージ追加。";
    for (attached, counters) in [(SPECIAL, 10), (FIRE, 3)] {
        let mut table = Table::new(PLAIN_TEXT);
        table.holder.attacks = vec![attack(
            Some((30, Some(ptcg_engine::DamageMark::Plus))),
            bonus,
        )];
        let mut game = table.attached([attached]);
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

const PLAIN_TEXT: &str = AWAKE;

/// 1 枚で 2 個ぶんのエネルギーは、個数で選ぶ効果では、2 個ぶんとしても 1 個ぶんとしても選べる（公式 Q&A の
/// デンリュウex「ライトニングテール」とダブルターボエネルギー）。
#[effect_test("このポケモンについているエネルギーを2個選び、トラッシュする。")]
fn effects_count_energies_in_units() {
    let discard = "このポケモンについているエネルギーを2個選び、トラッシュする。";
    let game = |energies: Vec<CardId>| {
        let you = Side::new().active(pokemon(HOLDER).energies(energies));
        let mut game = Table::new(AWAKE)
            .attack(&[], 10, discard)
            .game(you, Side::new().active(FIGHTER));
        game.use_attack(0);
        game
    };
    // 2 個ぶんの 1 枚だけか、どれか 2 枚。
    let mut double = game(vec![OTHER, FIRE, SPECIAL]);
    choose(&mut double, OTHER);
    double.done();
    double.decision();
    assert_eq!(energies(&double, YOU), [FIRE, SPECIAL]);
    let mut single = game(vec![OTHER, FIRE, SPECIAL]);
    choose(&mut single, FIRE);
    assert_eq!(offered(&mut single), [SPECIAL, OTHER]);
    choose(&mut single, SPECIAL);
    single.decision();
    assert_eq!(energies(&single, YOU), [OTHER]);
    let mut both = game(vec![OTHER, FIRE]);
    choose(&mut both, OTHER);
    choose(&mut both, FIRE);
    both.decision();
    assert!(energies(&both, YOU).is_empty());
    // 1 個ぶんの 1 枚だけでは終えられない。
    let mut short = game(vec![OTHER, FIRE]);
    choose(&mut short, FIRE);
    assert_eq!(short.decision().choices().len(), 1);
}

/// つけ替えるエネルギーも個数で数える。
#[effect_test("このポケモンについているエネルギーを3個選び、ベンチポケモン1匹につけ替える。")]
fn moving_energies_counts_units() {
    let moves = "このポケモンについているエネルギーを3個選び、ベンチポケモン1匹につけ替える。";
    let mut game = Table::new(IGNITION)
        .holder(Fire, Stage::Stage1)
        .attack(&[], 10, moves)
        .attached([SPECIAL, FIRE, FIRE, FIRE]);
    game.use_attack(0);
    choose(&mut game, SPECIAL);
    game.done();
    while game.waiting().0 == YOU {
        let first = *game.decision().choices().first().unwrap();
        game.apply(first);
    }
    assert_eq!(energies(&game, YOU), [FIRE; 3]);
}

/// ワザに要るエネルギーの数を見る特性など、付いているエネルギーのタイプは、今働くタイプで決まる。
#[effect_test(
    "自分の番に何回でも使える。自分のベンチポケモンについている水エネルギーを1個選び、バトルポケモンにつけ替える。"
)]
fn typed_energies_include_special_energies_that_provide_the_type() {
    let moves = "自分の番に何回でも使える。自分のベンチポケモンについている水エネルギーを1個選び、バトルポケモンにつけ替える。";
    for (attached, usable) in [(vec![SPECIAL], true), (vec![SPECIAL, OTHER], false)] {
        let mut table = Table::new(LUMINOUS);
        table.holder.abilities.push(ability(moves));
        let you = Side::new()
            .active(HOLDER)
            .bench(pokemon(FIGHTER).energies(attached));
        let mut game = table.game(you, Side::new().active(FIGHTER));
        let holder = game.active(YOU).card();
        let choice = Choice::UseAbility {
            pokemon: holder,
            ability: AbilityIndex(0),
        };
        assert_eq!(game.offers(choice), usable);
    }
}

/// にげるためのエネルギーの数は、にげると決めたときに決まる。セラピーエネルギーを先にトラッシュして
/// ルミナスエネルギーがすべてのタイプにもどり、「げつめんゾーン」が働いても、残りを払う。
#[effect_test(
    "このポケモンがいるかぎり、超エネルギーがついている自分のポケモン全員のにげるためのエネルギーは、すべてなくなる。"
)]
fn the_retreat_cost_is_decided_when_retreating() {
    let zone = "このポケモンがいるかぎり、超エネルギーがついている自分のポケモン全員のにげるためのエネルギーは、すべてなくなる。";
    for first in [SPECIAL, OTHER] {
        let mut table = Table::new(LUMINOUS);
        table.other = special(OTHER, AWAKE);
        table.holder.retreat = RetreatCost(2);
        table.fighter.abilities.push(ability(zone));
        let mut game = table.attached([SPECIAL, OTHER]);
        game.apply(Choice::Retreat);
        choose(&mut game, first);
        let paying = (YOU, DecisionKind::RetreatEnergy { cost: 2 });
        assert_eq!(game.waiting(), paying, "{first:?}");
        let rest = offered(&mut game);
        choose(&mut game, rest[0]);
        choose(&mut game, FIGHTER);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), 2);
    }
}

/// 手札からつけられないエネルギーは、相手のエネルギーをもどしたあとも選べない（公式 Q&A のポリゴンZ
/// 「クレイジーコード」とレガシーエネルギー）。
#[effect_test(
    "相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。その後、自分の手札からエネルギーを1枚選び、バトルポケモンにつける。"
)]
fn supporters_only_offer_energies_that_can_be_attached() {
    let supporter = "相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。その後、自分の手札からエネルギーを1枚選び、バトルポケモンにつける。";
    let forbid =
        "次の相手の番、相手は手札から特殊エネルギーを出してつけられず、スタジアムも出せない。";
    let you = Side::new().active(HOLDER).hand([SPECIAL, FIRE, CARD]);
    let theirs = Side::new().active(pokemon(FIGHTER).energies([FIRE]));
    let mut game = Table::new(AWAKE)
        .card(TrainerKind::Supporter, supporter)
        .fighter(forbid)
        .game(you, theirs);
    game.end_turn();
    game.use_attack(0);
    game.play(CARD);
    choose(&mut game, FIRE);
    let hand = offered(&mut game);
    assert!(hand.contains(&FIRE) && !hand.contains(&SPECIAL));
}

// --- ワザを 2 回使う、ほかのワザを使う、場の出入りで使える特性との組み合わせ（#215） ---

const TWICE: &str = "このポケモンは、ワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）";
const COPY: &str = "相手のバトルポケモンが持っているワザを1つ選び、このワザとして使う。";
const ENTERS: &str = "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。相手のポケモン1匹に、ダメカンを2個のせる。";
const DISCARD_AND_SWITCH: &str = "このポケモンについているエネルギーを1個選び、トラッシュする。その後、このポケモンをベンチポケモンと入れ替える。";

const SECOND: (PlayerId, DecisionKind) = (YOU, DecisionKind::SecondAttack);
const OVER: (PlayerId, DecisionKind) = (OPPONENT, DecisionKind::MainAction);

/// トラッシュしたエネルギーは、ワザ 1 回ごとに、そのワザのあとにもどる。つけなおしたエネルギーは 2 回目に
/// 使え、手札にもどしたエネルギーは使えない。
#[test]
fn energy_comes_back_before_the_second_attack() {
    for (text, energy_type, again) in [(RETURNS, Colorless, true), (TO_HAND, Fire, false)] {
        let mut table = Table::new(text).attack(&[energy_type], 10, DISCARD_ALL);
        table.holder.abilities.push(ability(TWICE));
        let mut game = table.attached([SPECIAL]);
        game.use_attack(0);
        if again {
            assert_eq!(game.waiting(), SECOND);
            assert_eq!(energies(&game, YOU), [SPECIAL]);
            game.use_attack(0);
        }
        assert_eq!(game.waiting(), OVER);
        assert_eq!(energies(&game, YOU).len(), usize::from(again));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), usize::from(!again));
        let hits = if again { 2 } else { 1 };
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(hits));
    }
}

/// 選んだワザの効果でトラッシュしたエネルギーも、このポケモンが使うワザの効果なので、もどる。
#[test]
fn energy_discarded_by_a_copied_attack_comes_back() {
    let mut game = Table::new(RETURNS)
        .attack(&[], 0, COPY)
        .fighter(DISCARD_ALL)
        .attached([SPECIAL, FIRE]);
    game.use_attack(0);
    let copied = game.decision().choices()[0];
    game.apply(copied);
    assert_eq!(game.waiting(), OVER);
    assert_eq!(energies(&game, YOU), [SPECIAL]);
}

/// 進化しているときだけ 3 個ぶんのエネルギーは、2 回目のワザのあとの、番の終わりにトラッシュする。
#[test]
fn energy_discarded_at_the_end_of_the_turn_pays_for_both_attacks() {
    let mut table =
        Table::new(IGNITION)
            .holder(Fire, Stage::Stage1)
            .attack(&[Colorless; 3], 10, "");
    table.holder.abilities.push(ability(TWICE));
    let mut game = table.attached([SPECIAL]);
    game.use_attack(0);
    assert_eq!(game.waiting(), SECOND);
    game.use_attack(0);
    assert_eq!(game.waiting(), OVER);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    assert_eq!(game.ids(YOU, Zone::Discard), [SPECIAL]);
}

/// 1 回目と 2 回目のワザで続けてきぜつさせても、とられるサイドが少なくなるのは 1 回だけ。
#[test]
fn fewer_prizes_apply_to_one_of_two_attacks() {
    let mut table = Table::new(FEWER_PRIZES);
    table.special.name = "レガシーエネルギー".to_owned();
    table.holder.prizes = PrizeCount(2);
    table.fighter.abilities.push(ability(TWICE));
    let holder = || pokemon(HOLDER).energies([SPECIAL]);
    let you = Side::new().active(FIGHTER);
    let opponent = Side::new().active(holder()).bench(holder()).bench(FIGHTER);
    let mut game = table.game(you, opponent);
    game.use_attack(0);
    assert_eq!(game.waiting().1, DecisionKind::TakePrize { count: 1 });
    game.take_prize(0);
    choose(&mut game, HOLDER);
    assert_eq!(game.waiting(), SECOND);
    game.use_attack(0);
    assert_eq!(game.waiting().1, DecisionKind::TakePrize { count: 2 });
}

/// エネルギーの効果で入れ替わったときも、バトル場に出たときの特性を使える。
#[test]
fn switching_by_an_energy_opens_the_ability() {
    let mut table = Table::new(JET);
    table.holder.abilities.push(ability(ENTERS));
    let you = Side::new().active(FIGHTER).bench(HOLDER).hand([SPECIAL]);
    let mut game = table.game(you, Side::new().active(FIGHTER));
    attach(SPECIAL, Some(0), &mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(active(&game, YOU), HOLDER);
    let pokemon = game.active(YOU).card();
    assert!(game.offers(Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    }));
}

/// ワザの効果でトラッシュしたエネルギーをベンチに下がったポケモンにつけなおしてから、出たポケモンの特性を
/// 使うかを選ぶ。
#[test]
fn energy_comes_back_before_the_abilities_of_a_switch() {
    let mut table = Table::new(RETURNS).attack(&[], 10, DISCARD_AND_SWITCH);
    table.fighter.abilities.push(ability(ENTERS));
    let mut game = table.attached([SPECIAL]);
    game.use_attack(0);
    choose(&mut game, SPECIAL);
    choose(&mut game, FIGHTER);
    assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
    let benched = game.bench(YOU, 0);
    assert_eq!(game.id_of(benched.card()), HOLDER);
    assert_eq!(benched.energies().len(), 1);
}

/// サイドからとったとき、手札に加える前に、自分のポケモンにつけられる。番に 1 回の手札からつける行動は、そのまま残る
/// （公式 Q&A のトレジャーエネルギー）。
#[effect_test(
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に、このカードを自分のポケモンにつけてよい。"
)]
fn an_energy_taken_as_a_prize_is_attached_before_it_is_added_to_the_hand() {
    const TREASURE: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。\n自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に、このカードを自分のポケモンにつけてよい。";
    for attaches in [true, false] {
        let you = Side::new().active(FIGHTER).bench(HOLDER);
        let you = you.prizes([SPECIAL, FIRE]).deck([FIRE; 3]);
        let opponent = Side::new().active(HOLDER).bench(HOLDER);
        let opponent = opponent.prizes([FIRE; 2]).deck([FIRE; 3]);
        let mut game = Table::new(TREASURE)
            .scenario()
            .you(you)
            .opponent(opponent)
            .build();
        game.use_attack(0);
        game.decision();
        game.take_prize(0);
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakenPrizes));
        let energy = game.in_hand(YOU, SPECIAL);
        let to = game.bench(YOU, 0).card();
        if attaches {
            game.apply(Choice::Attach { energy, to });
        } else {
            game.done();
        }
        game.decision();
        assert_eq!(game.bench(YOU, 0).energies().len(), usize::from(attaches));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), usize::from(!attaches));
    }
}

// --- 1 枚で 2 個ぶんのエネルギーをトラッシュする ---

/// 2 進化ポケモンについていると、すべてのタイプの 2 個ぶん。
const TWO_ON_STAGE2: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。2進化ポケモンについているなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。";

/// 特殊エネルギー `special` と、ワザ `text` を持つ 2 進化ポケモン。
fn on_stage2(special: &str, damage: (u16, Option<DamageMark>), text: &str) -> Table {
    let mut table = Table::new(special).holder(Fire, Stage::Stage2);
    table.holder.attacks.push(attack(Some(damage), text));
    table
}

/// 「エネルギーの数」は個数（公式 Q&A のボスゴドラ「ロックスタンプ」とダブルマグマエネルギー）、「枚数」はカードの数。
#[effect_test(
    "自分の場のポケモンについている闘エネルギーを好きなだけトラッシュし、トラッシュした闘エネルギーの数×40ダメージ。"
)]
fn a_card_worth_two_energies_is_counted_as_two() {
    let units = "自分の場のポケモンについている闘エネルギーを好きなだけトラッシュし、トラッシュした闘エネルギーの数×40ダメージ。";
    let added = "このポケモンについている鋼エネルギーを好きなだけトラッシュし、トラッシュした鋼エネルギーの数×20ダメージを追加。";
    let times = |damage| (damage, Some(DamageMark::Times));
    for (damage, text, counters) in [
        (times(40), units, 8),
        ((50, Some(DamageMark::Plus)), added, 9),
        (times(120), TIMES_120, 12),
    ] {
        let mut game = on_stage2(TWO_ON_STAGE2, damage, text).attached([SPECIAL, FIRE]);
        game.use_attack(0);
        spend(&mut game, &[SPECIAL]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        assert_eq!(game.ids(YOU, Zone::Discard), [SPECIAL]);
        assert_eq!(energies(&game, YOU), [FIRE]);
    }
}

/// 「数ぶん」は個数なので、2 個ぶんの 1 枚で 2 回選ぶ（公式 Q&A のアローラ ライチュウ「エレキレイン」と
/// カウンターエネルギー）。
#[effect_test(
    "このポケモンについている雷エネルギーを好きなだけトラッシュし、その数ぶん、相手のポケモンを選ぶ（1匹を2回以上選べる）。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×30ダメージ。"
)]
fn a_card_worth_two_energies_picks_twice() {
    let bolt = "このポケモンについている雷エネルギーを好きなだけトラッシュし、その数ぶん、相手のポケモンを選ぶ（1匹を2回以上選べる）。その後、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×30ダメージ。";
    let gold = "このポケモンについている鋼エネルギーを好きなだけトラッシュし、トラッシュした数ぶん、相手のポケモンを選ぶ（同じポケモンを2回以上選んでもよい）。その後、選んだポケモン全員に、弱点・抵抗力の計算をせず、選んだ回数×30ダメージ。";
    for text in [bolt, gold] {
        let mut table = Table::new(TWO_ON_STAGE2).holder(Fire, Stage::Stage2);
        table.holder.attacks.push(attack(None, text));
        let you = Side::new().active(pokemon(HOLDER).energies([SPECIAL, FIRE]));
        let foe = Side::new().active(FIGHTER).bench(FIGHTER);
        let mut game = table.game(you, foe);
        game.use_attack(0);
        spend(&mut game, &[SPECIAL]);
        for target in [game.active(OPPONENT).card(), game.bench(OPPONENT, 0).card()] {
            game.choose(target);
        }
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3), "{text}");
        assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(3));
        assert_eq!(energies(&game, YOU), [FIRE]);
    }
}

/// 2 個ぶんの 1 枚は、両方のタイプのぶんになる（公式 Q&A のカイリュー「ドラゴンウェーブ」）。1 個ぶんなら片方だけ。
#[effect_test(
    "このポケモンについている炎エネルギーと雷エネルギーを、それぞれ1個ずつ選び、トラッシュする。"
)]
fn one_card_pays_for_both_types_only_when_worth_two() {
    let text = "このポケモンについている炎エネルギーと雷エネルギーを、それぞれ1個ずつ選び、トラッシュする。";
    let discarded = |special: &str, picks: &[CardId]| {
        let table = on_stage2(special, (120, None), text);
        let mut game = table.attached([SPECIAL, FIRE]);
        game.use_attack(0);
        spend(&mut game, picks);
        game.ids(YOU, Zone::Discard).len()
    };
    assert_eq!(discarded(LUMINOUS, &[SPECIAL, FIRE]), 2);
    assert_eq!(discarded(LUMINOUS, &[FIRE, SPECIAL]), 2);

    for special in [TWO_ON_STAGE2, LUMINOUS] {
        let mut game = on_stage2(special, (120, None), text).attached([SPECIAL]);
        game.use_attack(0);
        spend(&mut game, &[SPECIAL]);
        assert_eq!(game.ids(YOU, Zone::Discard), [SPECIAL]);
    }
}

/// 両方のぶんがそろわなければ、トラッシュできず、マヒにもならない。
#[effect_test(
    "のぞむなら、このポケモンについている草エネルギーと闘エネルギーを、それぞれ1個ずつ選び、トラッシュしてよい。その場合、相手のバトルポケモンをマヒにする。"
)]
fn both_types_are_needed_to_paralyze() {
    let text = "のぞむなら、このポケモンについている草エネルギーと闘エネルギーを、それぞれ1個ずつ選び、トラッシュしてよい。その場合、相手のバトルポケモンをマヒにする。";
    for (special, paid) in [(TWO_ON_STAGE2, true), (LUMINOUS, false)] {
        let mut game = on_stage2(special, (80, None), text).attached([SPECIAL]);
        game.use_attack(0);
        if paid {
            game.yes();
            spend(&mut game, &[SPECIAL]);
        }
        assert_eq!(game.waiting().0, OPPONENT);
        assert_eq!(energies(&game, YOU).is_empty(), paid);
        let conditions = game.active(OPPONENT).conditions();
        assert_eq!(conditions.has(SpecialCondition::Paralyzed), paid);
    }
    let mut declined = on_stage2(TWO_ON_STAGE2, (80, None), text).attached([SPECIAL]);
    declined.use_attack(0);
    declined.apply(Choice::No);
    assert_eq!(declined.waiting().0, OPPONENT);
    assert_eq!(energies(&declined, YOU), [SPECIAL]);
}
