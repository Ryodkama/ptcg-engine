//! C++ 版にあるカードの、全体の型で書いた効果文が、対戦で働くことのテスト（#226）。

mod abilities;
mod attaching;
mod attacks;
mod continuous;
mod damaged;
mod evolving;
mod gx;
mod hand;
mod last_cards;
mod lost_zone;
mod obsidian;
mod older;
mod older_phrases;
mod prizes;
mod promo;
mod reprints;
mod rulings;
mod scarlet;
mod sun_moon;
mod sun_moon_rest;
mod sword_shield;
mod sword_shield_large;
mod sword_shield_records;
mod trainers;
mod using;
mod violet;
mod vstar;

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, PokemonSpec, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, AttackIndex, CardId, CardIdx, CardTag, CardTags, Choice, CoinFace,
    CoinFace::Heads, CoinFace::Tails, DamageMark, DecisionKind, EnergyType, HandSign, Hp, Outcome,
    PlayerId, PrizeCount, Resistance, RetreatCost, SpecialCondition, Stage, TrainerKind, Weakness,
    WeaknessModifier, Zone,
};

use super::deck_tests::{
    BEE, BEE_EX, CARD, EX, FIELD, FIRE, GRASS, HIDER, HOLDER, LEAF, PLAIN, PLUS, STAGE1, STAGE2,
    TERA, TIMES, cards, counters, evolution, hit, holder, main_phase, must_pick, named,
    named_energy, no_card, offered, on_bench, pick, pick_by, plain, play, scenario_of, sorted,
    tagged, with_ability, with_text,
};
use crate::data::{CardData, Fossil, Pokemon, PokemonAttack, SpecialEnergy};
use crate::testing::{NOT_TESTED, ability, attack, trainer};

/// 効果を試さない特殊エネルギー、どうぐ、グッズ、サポート、スタジアム。
const SPECIAL: CardId = CardId(30);
const TOOL: CardId = CardId(31);
const ITEM: CardId = CardId(32);
const SUPPORTER: CardId = CardId(33);
const OTHER_FIELD: CardId = CardId(34);
/// 「古びた石」。HP 60 の化石。
const FOSSIL: CardId = CardId(35);
/// 特性を持つたねポケモン。HP 300。
const GIFTED: CardId = CardId(36);
/// 雷のたねポケモン。HP 300。
const SPARK: CardId = CardId(37);
/// HP 300 の「メガシンカex」。ワザは 100 ダメージ。
const MEGA: CardId = CardId(38);
const WATER: CardId = CardId(39);
const LIGHTNING: CardId = CardId(40);
const PSYCHIC: CardId = CardId(41);
const FIGHTING: CardId = CardId(42);
const DARK: CardId = CardId(43);
/// テストごとに決めるカード。
const FIRST: CardId = CardId(50);
const SECOND: CardId = CardId(51);
const THIRD: CardId = CardId(52);
const FOURTH: CardId = CardId(53);

/// [`cards`] と上のカードと `more` を使う場面。
fn place(
    more: Vec<CardData>,
    holder: Pokemon,
    card: CardData,
    you: Side,
    opponent: Side,
) -> Scenario {
    let mut fossil = trainer(FOSSIL.0, TrainerKind::Item, NOT_TESTED);
    if let CardData::Trainer(fossil) = &mut fossil {
        fossil.name = "古びた石".to_owned();
        fossil.fossil = Some(Fossil {
            hp: Hp(60),
            pokemon_type: EnergyType::Colorless,
            abilities: Vec::new(),
        });
    }
    let mut gifted = named(GIFTED, "とくせいのポケモン", 300);
    gifted.abilities.push(ability(NOT_TESTED));
    let mut spark = named(SPARK, "でんきポケモン", 300);
    spark.pokemon_type = EnergyType::Lightning;
    let mega = [CardTag::Ex, CardTag::MegaEx, CardTag::RuleBox];
    let mut all = cards(holder, card);
    all.extend([
        CardData::SpecialEnergy(SpecialEnergy {
            id: SPECIAL,
            name: "ためすエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: NOT_TESTED.to_owned(),
        }),
        trainer(TOOL.0, TrainerKind::Tool, NOT_TESTED),
        trainer(ITEM.0, TrainerKind::Item, NOT_TESTED),
        trainer(SUPPORTER.0, TrainerKind::Supporter, NOT_TESTED),
        trainer(OTHER_FIELD.0, TrainerKind::Stadium, NOT_TESTED),
        fossil,
        CardData::Pokemon(gifted),
        CardData::Pokemon(spark),
        CardData::Pokemon(tagged(named(MEGA, "メガつよいポケモンex", 300), mega)),
        named_energy(WATER, "基本水エネルギー", EnergyType::Water),
        named_energy(LIGHTNING, "基本雷エネルギー", EnergyType::Lightning),
        named_energy(PSYCHIC, "基本超エネルギー", EnergyType::Psychic),
        named_energy(FIGHTING, "基本闘エネルギー", EnergyType::Fighting),
        named_energy(DARK, "基本悪エネルギー", EnergyType::Darkness),
    ]);
    all.extend(more);
    scenario_of(all, you, opponent)
}

fn scenario(holder: Pokemon, card: CardData, you: Side, opponent: Side) -> Scenario {
    place(Vec::new(), holder, card, you, opponent)
}

/// `holder` がバトル場にいる場面。
fn holder_game(holder: Pokemon, active: PokemonSpec, you: Side, opponent: Side) -> Game {
    scenario(holder, no_card(), you.active(active), opponent).build()
}

/// `name` のたねポケモン。HP 300 で、ワザは 100 ダメージ。
fn named_card(id: CardId, name: &str) -> CardData {
    CardData::Pokemon(named(id, name, 300))
}

/// バトルポケモンとベンチポケモンに、それぞれついているエネルギーの枚数。
fn attached(game: &Game, player: PlayerId) -> Vec<usize> {
    let bench = game.state().zones(player).bench().iter();
    std::iter::once(game.active(player))
        .chain(bench)
        .map(|pokemon| pokemon.energies().len())
        .collect()
}

/// `player` が、選べるエネルギーをすべて選び、`to` につける。
fn attach_everything(game: &mut Game, player: PlayerId, to: CardId) {
    while let (chooser, DecisionKind::EffectChoice { .. }) = game.waiting() {
        if chooser != player {
            break;
        }
        let ids = offered(game);
        let id = if ids.contains(&to) { to } else { ids[0] };
        pick_by(game, player, id);
    }
}

/// 使える特性。
fn ability_offered(game: &mut Game) -> Option<Choice> {
    let choices = game.decision().choices().to_vec();
    choices
        .into_iter()
        .find(|choice| matches!(choice, Choice::UseAbility { .. }))
}

/// サイドをとり、新しいバトルポケモンを出し終えるまで進める。
fn finish_knock_outs(game: &mut Game) {
    loop {
        let (_, kind) = game.waiting();
        if let DecisionKind::TakePrize { .. } = kind {
            game.take_prize(0);
        } else if let DecisionKind::NewActive { .. } = kind {
            let choice = game.decision().choices()[0];
            game.apply(choice);
        } else {
            break;
        }
    }
}

fn attach(game: &mut Game, player: PlayerId, energy: CardId, to: CardIdx) {
    let energy = game.in_hand(player, energy);
    game.apply(Choice::Attach { energy, to });
    game.decision();
}

/// 番のプレイヤーが、エネルギーを 1 個トラッシュしてにげ、`to` を新しいバトルポケモンにする。
fn retreat(game: &mut Game, to: CardId) {
    let player = game.decision().player();
    game.apply(Choice::Retreat);
    while game.waiting() != (player, DecisionKind::MainAction) {
        let ids = offered(game);
        let id = if ids.contains(&to) { to } else { ids[0] };
        pick_by(game, player, id);
    }
}

/// `player` のバトルポケモンが、`condition` か。
fn is(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

/// 自分が特性を使う。
fn activate(game: &mut Game) {
    let ability = ability_offered(game).unwrap();
    game.apply(ability);
}

/// 効果の選択に、`picks` の順にカードを選んで答える。選ばずに終えられれば終え、終えられなければ初めの選択肢を
/// 選ぶ。カードを選ばない選択（「のぞむなら」など）で止まる。
fn answer(game: &mut Game, picks: &[CardId]) {
    let mut picks = picks.iter().peekable();
    while let (_, DecisionKind::EffectChoice { .. } | DecisionKind::UseCost { .. }) = game.waiting()
    {
        let choices = game.decision().choices().to_vec();
        let wanted = choices.iter().copied().find(|&choice| {
            matches!(choice, Choice::Card(card) if picks.peek() == Some(&&game.id_of(card)))
        });
        if let Some(choice) = wanted {
            picks.next();
            game.apply(choice);
        } else if choices.contains(&Choice::Done) {
            game.done();
        } else if matches!(choices[0], Choice::Card(_)) {
            game.apply(choices[0]);
        } else {
            break;
        }
    }
    assert_eq!(picks.next(), None, "選べなかった");
}

fn hand(game: &Game, player: PlayerId) -> Vec<CardId> {
    sorted(game.ids(player, Zone::Hand))
}

fn discard(game: &Game, player: PlayerId) -> Vec<CardId> {
    sorted(game.ids(player, Zone::Discard))
}

fn deck_size(game: &Game, player: PlayerId) -> usize {
    game.ids(player, Zone::Deck).len()
}
