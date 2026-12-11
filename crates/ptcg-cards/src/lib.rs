//! カードの定義。基本データと効果、カード固有の処理を置く。

mod data;
mod db;

pub use data::{
    Attack, BasicEnergy, CardData, CardDataFile, Damage, DamageMark, EnergyType, FORMAT_VERSION,
    Hp, Pokemon, Resistance, RetreatCost, Stage, Weakness, WeaknessModifier,
};
pub use db::{CardDb, CardDbError};
