//! カードの定義。基本データと効果、カード固有の処理を置く。

mod cabt;
mod data;
mod db;
mod generated;
mod name_part;
mod owner;
mod registry;
mod skill_name;
#[cfg(test)]
mod testing;

pub use data::{
    AncientTrait, BasicEnergy, CardData, CardDataFile, FORMAT_VERSION, Fossil, Pokemon,
    PokemonAbility, PokemonAttack, Regulation, SpecialEnergy, Trainer,
};
pub use db::{
    CardDb, CardDbError, Coverage, DECK_SIZE, DeckError, DeckProblem, EffectError, EffectSlot,
    EffectSource, MAX_COPIES_PER_NAME, MissingText, ReplacementForm, TextCount,
};
pub use name_part::{NAME_PARTS, name_group, name_part_id, name_part_word};
pub use owner::{OWNERS, owner_id, owner_of};
pub use registry::{
    AttackTextError, ParamError, Placeholder, RegistryError, TemplateError, TextKind,
};
pub use skill_name::{SKILL_NAMES, skill_name_id};

/// 効果文からの組み立て（docs/design-cards.md 10 章）が使う、登録の部品。
///
/// 効果文を句に分けて句の型に当てはめる解析は、カードを取り込むときのツール（`tools/assemble`）
/// にあり、このクレートには含めない（10.5）。ここには、登録の鍵と同じ型の照合
/// （[`parts::Template`]）と、ワザ、特性、トレーナーズの部品だけを置く。
pub mod parts {
    pub use crate::generated::{
        Generated, generated_abilities, generated_attacks, generated_energies, generated_trainers,
        generated_wholes,
    };
    pub use crate::registry::{
        AttackText, EX_SUFFIXES, NAME_QUOTES, Params, Template, TextPart, TrainerText,
        activated_as_prize, activated_in_discard, activated_in_hand, activated_in_hand_once,
        activated_when, activated_when_drawn, active_in_setup, aimed_at, also_damage,
        also_damage_by, also_damage_without_weakness, alternate_cost, become_damage, before_damage,
        before_evolving, benched_from_hand, benched_only_by, bonus_damage, damage_weakness,
        declared, declared_and_triggered, effects, gx_attack, ignoring_effects, minus_damage,
        name_in_data, normalize, only_by_replacing, passives, placed_going_second, stadium_use,
        times_damage, triggered, triggered_once, unprinted, usable_asleep, usable_from_bench,
        usable_on_first_turn, usable_when, vstar_power, without_weakness,
    };
}

// 定義の型のうちルールが使うものは ptcg-engine にあり、ここからも同じ名前で使えるようにする。
pub use ptcg_engine::{
    Attack, CardTag, CardTags, CardTagsError, Damage, DamageMark, EnergyType, Hp, PrizeCount,
    Resistance, RetreatCost, Stage, TrainerKind, Weakness, WeaknessModifier,
};
