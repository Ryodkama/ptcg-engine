//! カードの定義。基本データと効果、カード固有の処理を置く。

mod data;
mod db;

pub use data::{BasicEnergy, CardData, CardDataFile, FORMAT_VERSION, Pokemon};
pub use db::{CardDb, CardDbError};
// 定義の型のうちルールが使うものは ptcg-engine にあり、ここからも同じ名前で使えるようにする。
pub use ptcg_engine::{
    Attack, Damage, DamageMark, EnergyType, Hp, PrizeCount, Resistance, RetreatCost, Stage,
    Weakness, WeaknessModifier,
};
