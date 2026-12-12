//! カードの定義。基本データと効果、カード固有の処理を置く。

mod data;
mod db;

pub use data::{
    Attack, BasicEnergy, CardData, CardDataFile, Damage, DamageMark, FORMAT_VERSION, Pokemon,
    Resistance, Weakness, WeaknessModifier,
};
// 定義の型のうちルールが使うものは ptcg-engine にあり、ここからも同じ名前で使えるようにする。
pub use db::{CardDb, CardDbError};
pub use ptcg_engine::{EnergyType, Hp, RetreatCost, Stage};
