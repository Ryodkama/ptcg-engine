//! テスト用の架空のカード。実データは公開できず CI にも無いので、手で書く。

use std::collections::BTreeSet;

use ptcg_cards::{CardData, CardDb};
use ptcg_engine::CardId;

const SAMPLE_JSON: &str = r#"{"v": 4, "cards": [
  {"kind": "pokemon", "id": 1, "name": "ヒノコグマ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 70, "type": "fire",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 1,
   "attacks": [{"name": "ひっかく", "cost": ["colorless"], "damage": {"base": 10, "mark": null}},
               {"name": "ひのこ", "cost": ["fire", "colorless"], "damage": {"base": 30, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 3, "name": "ヒグマロン", "expansion": "SV1S", "regulations": [], "stage": "stage1", "hp": 100, "type": "fire",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 2,
   "attacks": [{"name": "ほのおのツメ", "cost": ["fire", "colorless"], "damage": {"base": 60, "mark": null}}],
   "evolves_from": "ヒノコグマ", "prizes": 1},
  {"kind": "pokemon", "id": 4, "name": "エングマオウ", "expansion": "SV1S", "regulations": [], "stage": "stage2", "hp": 160, "type": "fire",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 3,
   "attacks": [{"name": "だいもんじ", "cost": ["fire", "fire", "colorless"], "damage": {"base": 120, "mark": null}}],
   "evolves_from": "ヒグマロン", "prizes": 2},
  {"kind": "pokemon", "id": 5, "name": "ミズノコ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 60, "type": "water",
   "weakness": {"type": "lightning", "times": 2}, "resistance": {"type": "fire", "minus": 30},
   "retreat": 0,
   "attacks": [{"name": "みずでっぽう", "cost": ["water"], "damage": {"base": 20, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 7, "name": "マルトリ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 40, "type": "colorless",
   "weakness": {"type": "fighting", "times": 2}, "resistance": null, "retreat": 1,
   "attacks": [{"name": "なきごえ", "cost": [], "damage": null},
               {"name": "つつく", "cost": ["colorless"], "damage": {"base": 20, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 10, "name": "レンダコ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 60, "type": "psychic",
   "weakness": null, "resistance": null, "retreat": 1,
   "attacks": [{"name": "れんぞくパンチ", "cost": ["psychic"], "damage": {"base": 20, "mark": "times"}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "basic_energy", "id": 101, "name": "基本炎エネルギー", "expansion": "SV1S", "regulations": [], "type": "fire"},
  {"kind": "basic_energy", "id": 102, "name": "基本水エネルギー", "expansion": "SV1S", "regulations": [], "type": "water"}
]}"#;

/// 架空のカードのデータベース。
pub(crate) fn sample_db() -> CardDb {
    CardDb::from_json(SAMPLE_JSON).unwrap()
}

/// `db` のすべてのカード ID。
pub(crate) fn all_ids(db: &CardDb) -> BTreeSet<CardId> {
    db.cards().iter().map(CardData::id).collect()
}
