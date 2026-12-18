//! カードの定義。基本データと効果、カード固有の処理を置く。

mod data;
mod db;
mod effects;
mod registry;
#[cfg(test)]
mod testing;

pub use data::{
    BasicEnergy, CardData, CardDataFile, FORMAT_VERSION, Pokemon, PokemonAbility, PokemonAttack,
    Regulation, Trainer,
};
pub use db::{
    CardDb, CardDbError, Coverage, DECK_SIZE, DeckError, DeckProblem, EffectError, EffectSlot,
    EffectSource, MAX_ACE_SPECS, MAX_COPIES_PER_NAME, MissingText, ReplacementForm, TextCount,
};
pub use registry::{
    AttackTextError, ParamError, Placeholder, RegistryError, RegistryWarning, TemplateError,
    TextKind,
};
// 定義の型のうちルールが使うものは ptcg-engine にあり、ここからも同じ名前で使えるようにする。
pub use ptcg_engine::{
    Attack, Damage, DamageMark, EnergyType, Hp, PokemonTag, PokemonTags, PrizeCount, Resistance,
    RetreatCost, Stage, TrainerKind, Weakness, WeaknessModifier,
};
