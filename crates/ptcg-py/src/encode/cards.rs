//! カードごとに変わらない性質の表。
//!
//! カードの番号は、読み込んだカードを ID の昇順に並べた 1 からの番号で、表の行と同じ。0 番の行は
//! 「無し」か「見えない」カードで、すべて 0。

use std::fmt;

use ptcg_cards::{CardData, CardDb, OWNERS, Pokemon, PokemonAttack, Trainer};
use ptcg_engine::{
    AbilityLimit, AttackIndex, CardCatalog, CardId, CardTag, CardTags, OwnerId, Stage,
    WeaknessModifier,
};

use super::number;
use super::schema::{Column, Meaning};
use super::vocabulary as v;

/// 性質を書くワザの数。これより多いワザは `attack_count` だけに出る。
const ATTACKS: usize = 4;

/// カードの番号。無いカードは 0。
#[must_use]
pub fn card_number(db: &CardDb, id: CardId) -> i32 {
    db.index(id).map_or(0, |index| number(index) + 1)
}

/// すべてのカードの性質。行はカードの番号の順。
#[must_use]
pub fn card_features(db: &CardDb) -> Vec<i32> {
    let mut values = Vec::new();
    let mut add = |_: fmt::Arguments<'_>, _, _, value| values.push(value);
    describe(None, &mut add);
    for card in db.cards() {
        describe(Some((db, card)), &mut add);
    }
    values
}

/// [`card_features`] の列。どのカードでも同じ。
pub(super) fn columns() -> Vec<Column> {
    let mut columns = Vec::new();
    describe(None, &mut |name, meaning, text, _| {
        columns.push(Column {
            name: name.to_string().into(),
            meaning,
            text,
        });
    });
    columns
}

/// カード 1 枚の性質を、列の名前、意味、説明と一緒に、列の順に `put` へ渡す。名前は、要らないときに
/// 文字列を作らずに済む形で渡す。
fn describe(
    card: Option<(&CardDb, &CardData)>,
    put: &mut impl FnMut(fmt::Arguments<'_>, Meaning, &'static str, i32),
) {
    use Meaning::{Category, Flag, Key, Number};

    let data = card.map(|(_, data)| data);
    let pokemon = data.and_then(as_pokemon);
    let trainer = data.and_then(as_trainer);
    let fossil = trainer.and_then(|t| t.fossil.as_ref());
    let id = |find: fn(&CardDb, CardId) -> Option<u32>| {
        let id = card.and_then(|(db, data)| find(db, data.id()));
        id.map_or(0, |id| number(id).saturating_add(1))
    };
    let of_pokemon = |value: fn(&Pokemon) -> i32| pokemon.map_or(0, value);
    let kind = match data {
        None => 0,
        Some(CardData::Pokemon(_)) => 1,
        Some(CardData::BasicEnergy(_)) => 2,
        Some(CardData::Trainer(_)) => 3,
        Some(CardData::SpecialEnergy(_)) => 4,
    };
    let energy_type = match data {
        Some(CardData::Pokemon(p)) => v::energy_type_code(p.pokemon_type),
        Some(CardData::BasicEnergy(e)) => v::energy_type_code(e.energy_type),
        Some(CardData::Trainer(t)) => {
            (t.fossil.as_ref()).map_or(0, |fossil| v::energy_type_code(fossil.pokemon_type))
        }
        Some(CardData::SpecialEnergy(_)) | None => 0,
    };
    let second_type = pokemon.and_then(|p| p.second_type);
    let ancient_trait = data.is_some_and(|data| data.ancient_trait().is_some());
    let tags = card.map_or_else(CardTags::default, |(db, data)| db.tags(data.id()));
    let has_text = trainer.is_some_and(|t| !t.text.is_empty())
        || matches!(data, Some(CardData::SpecialEnergy(e)) if !e.text.is_empty())
        || pokemon.is_some_and(|p| {
            !p.abilities.is_empty()
                || p.ancient_trait.is_some()
                || p.attacks.iter().any(|attack| !attack.text.is_empty())
        });
    let gx_attack = card.is_some_and(|(db, data)| {
        let mut attacks = (0..).zip(data.attacks());
        attacks.any(|(i, _)| {
            let def = db.attack_def(data.id(), AttackIndex(i));
            def.is_some_and(|def| def.gx_attack)
        })
    });
    let vstar_power = card.is_some_and(|(db, data)| {
        let id = data.id();
        let mut attacks = (0..).zip(data.attacks());
        let mut abilities = db.abilities(id).iter();
        attacks.any(|(i, _)| {
            let def = db.attack_def(id, AttackIndex(i));
            def.is_some_and(|def| def.vstar_power)
        }) || abilities.any(|ability| {
            let limit = ability.activated.as_ref().map(|activated| activated.limit);
            limit == Some(AbilityLimit::VstarPower)
        })
    });
    let supported = card.is_some_and(|(db, data)| db.is_supported(data.id()));

    macro_rules! put {
        ($($name:literal, $meaning:expr, $value:expr, $text:literal;)+) => {
            $(put(format_args!($name), $meaning, $text, $value);)+
        };
    }
    put! {
        "kind", Category(v::CARD_KIND), kind, "カードの種類";
        "trainer", Category(v::TRAINER), trainer.map_or(0, |t| v::trainer_code(t.trainer_kind)),
            "トレーナーズの種類";
        "stage", Category(v::STAGE),
            fossil.map_or(of_pokemon(|p| v::stage_code(p.stage)), |_| v::stage_code(Stage::Basic)),
            "進化段階";
        "type", Category(v::ENERGY_TYPE), energy_type, "ポケモンか基本エネルギーのタイプ";
        "second_type", Category(v::ENERGY_TYPE), second_type.map_or(0, v::energy_type_code),
            "2 つのタイプを持つポケモンの、2 つ目のタイプ";
        "hp", Number, fossil.map_or(of_pokemon(|p| i32::from(p.hp.0)), |f| i32::from(f.hp.0)),
            "最大 HP";
        "weakness_type", Category(v::ENERGY_TYPE),
            of_pokemon(|p| p.weakness.map_or(0, |w| v::energy_type_code(w.energy_type))),
            "弱点のタイプ";
        "weakness_times", Number,
            of_pokemon(|p| match p.weakness.map(|w| w.modifier) {
                Some(WeaknessModifier::Times(times)) => i32::from(times),
                Some(WeaknessModifier::Plus(_)) | None => 0,
            }),
            "弱点の「×」の数";
        "weakness_plus", Number,
            of_pokemon(|p| match p.weakness.map(|w| w.modifier) {
                Some(WeaknessModifier::Plus(plus)) => i32::from(plus),
                Some(WeaknessModifier::Times(_)) | None => 0,
            }),
            "弱点の「＋」の数";
        "resistance_type", Category(v::ENERGY_TYPE),
            of_pokemon(|p| p.resistance.map_or(0, |r| v::energy_type_code(r.energy_type))),
            "抵抗力のタイプ";
        "resistance_minus", Number,
            of_pokemon(|p| p.resistance.map_or(0, |r| i32::from(r.minus))),
            "抵抗力で減るダメージ";
        "retreat", Number, of_pokemon(|p| i32::from(p.retreat.0)), "にげるためのエネルギーの数";
        "prizes", Number, fossil.map_or(of_pokemon(|p| i32::from(p.prizes.0)), |_| 1),
            "きぜつでとられるサイドの枚数";
        "name", Key, id(|db, card| Some(db.name_id(card)?.0)), "名前の番号。同じ名前のカードは同じ";
        "evolves_from", Key, id(|db, card| Some(db.evolves_from(card)?.0)),
            "進化元の名前の番号。`name` と比べる。0 は無し";
        "definition", Key, id(|db, card| Some(db.def_id(card)?.0)),
            "名前と効果の番号。再録は同じ";
        "has_text", Flag, i32::from(has_text), "効果文か特性か古代能力があるか";
        "supported", Flag, i32::from(supported), "効果がすべて書いてあり、デッキに入れられるか";
        "vstar_power", Flag, i32::from(vstar_power), "VSTAR パワーのワザか特性があるか";
        "gx_attack", Flag, i32::from(gx_attack), "GX ワザがあるか";
        "ability_count", Number, data.map_or(0, |data| number(data.abilities().len())), "特性の数";
        "ancient_trait", Flag, i32::from(ancient_trait), "古代能力があるか。特性には数えない";
        "attack_count", Number, data.map_or(0, |data| number(data.attacks().len())), "ワザの数";
    }
    for index in 0..ATTACKS {
        let attack = data.and_then(|data| data.attacks().get(index));
        describe_attack(index, attack, put);
    }
    let owner = (0..).zip(OWNERS).find_map(|(owner, _)| {
        let owner = OwnerId(owner);
        tags.contains(CardTag::OwnedBy(owner))
            .then(|| v::owner_code(owner))
    });
    put! {
        "owner", Category(v::OWNER), owner.unwrap_or(0), "「●●のポケモン」の持ち主";
    }
    let printed: Vec<i32> = tags.iter().map(v::tag_code).collect();
    for (code, name) in (1..).zip(v::TAGS) {
        // 印刷された区分から決まるまとまりは、列にしない。
        if !["ex_or_v", "v_or_gx", "owned_by"].contains(name) {
            let value = i32::from(printed.contains(&code));
            put(format_args!("tag_{name}"), Flag, "区分のタグ", value);
        }
    }
}

fn describe_attack(
    index: usize,
    attack: Option<&PokemonAttack>,
    put: &mut impl FnMut(fmt::Arguments<'_>, Meaning, &'static str, i32),
) {
    for (code, name) in (1..).zip(v::ENERGY_TYPES) {
        let count = attack.map_or(0, |attack| {
            let cost = attack.cost.iter();
            cost.filter(|&&t| v::energy_type_code(t) == code).count()
        });
        put(
            format_args!("attack{index}_cost_{name}"),
            Meaning::Number,
            "ワザに必要な、このタイプのエネルギーの数",
            number(count),
        );
    }
    let damage = attack.and_then(|attack| attack.damage);
    put(
        format_args!("attack{index}_damage"),
        Meaning::Number,
        "ワザのダメージの表記の数",
        damage.map_or(0, |damage| i32::from(damage.base)),
    );
    put(
        format_args!("attack{index}_damage_mark"),
        Meaning::Category(v::DAMAGE_MARK),
        "ワザのダメージの表記の記号",
        damage.and_then(|d| d.mark).map_or(0, v::damage_mark_code),
    );
    put(
        format_args!("attack{index}_has_text"),
        Meaning::Flag,
        "ワザに効果文があるか",
        i32::from(attack.is_some_and(|attack| !attack.text.is_empty())),
    );
}

fn as_pokemon(card: &CardData) -> Option<&Pokemon> {
    match card {
        CardData::Pokemon(pokemon) => Some(pokemon),
        CardData::BasicEnergy(_) | CardData::Trainer(_) | CardData::SpecialEnergy(_) => None,
    }
}

fn as_trainer(card: &CardData) -> Option<&Trainer> {
    match card {
        CardData::Trainer(trainer) => Some(trainer),
        CardData::Pokemon(_) | CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => None,
    }
}
