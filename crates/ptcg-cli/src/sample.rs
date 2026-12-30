//! 架空のカードの定義。実データ（`data/cards.json`）は公開できず CI にも無いので、
//! テストと `--cards` を渡さないときのランダム対戦に使う。
//!
//! M1 のルールの分かれ道（進化の 2 段、名前で決まる進化元、弱点と抵抗力、サイド 2 枚、
//! にげるの重さ、ダメージの無いワザ、タイプの指定と【無】）を通るように選んだ。
//! `×` のワザのポケモンは、デッキの組み立てで除くことを確かめるために入れてある。

use ptcg_cards::{CardDb, CardDbError};

pub(crate) const SAMPLE_JSON: &str = r#"{"v": 14, "cards": [
  {"kind": "pokemon", "id": 1, "name": "ヒノコグマ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 70, "type": "fire",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 1,
   "attacks": [{"name": "ひっかく", "cost": ["colorless"], "damage": {"base": 10, "mark": null}},
               {"name": "ひのこ", "cost": ["fire", "colorless"], "damage": {"base": 30, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 2, "name": "ヒノコグマ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 60, "type": "fire",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 2,
   "attacks": [{"name": "たいあたり", "cost": ["fire"], "damage": {"base": 20, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 3, "name": "ヒグマロン", "expansion": "SV1S", "regulations": [], "stage": "stage1", "hp": 100, "type": "fire",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 2,
   "attacks": [{"name": "ほのおのツメ", "cost": ["fire", "fire", "colorless"],
                "damage": {"base": 60, "mark": "plus"}}],
   "evolves_from": "ヒノコグマ", "prizes": 1},
  {"kind": "pokemon", "id": 4, "name": "エングマオウ", "expansion": "SV1S", "regulations": [], "stage": "stage2", "hp": 160, "type": "fire",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 3,
   "attacks": [{"name": "ほえる", "cost": ["colorless"], "damage": null},
               {"name": "だいもんじ", "cost": ["fire", "fire", "fire", "colorless"],
                "damage": {"base": 120, "mark": null}}],
   "evolves_from": "ヒグマロン", "prizes": 2},
  {"kind": "pokemon", "id": 5, "name": "ミズノコ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 60, "type": "water",
   "weakness": {"type": "lightning", "plus": 20}, "resistance": {"type": "fire", "minus": 30},
   "retreat": 0,
   "attacks": [{"name": "みずでっぽう", "cost": ["water"], "damage": {"base": 20, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 6, "name": "ミズノドン", "expansion": "SV1S", "regulations": [], "stage": "stage1", "hp": 90, "type": "water",
   "weakness": {"type": "lightning", "plus": 20}, "resistance": null, "retreat": 1,
   "attacks": [{"name": "なみのり", "cost": ["water", "colorless"], "damage": {"base": 50, "mark": "minus"}}],
   "evolves_from": "ミズノコ", "prizes": 1},
  {"kind": "pokemon", "id": 7, "name": "マルトリ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 40, "type": "colorless",
   "weakness": {"type": "fighting", "times": 2}, "resistance": null, "retreat": 0,
   "attacks": [{"name": "なきごえ", "cost": [], "damage": null},
               {"name": "つつく", "cost": ["colorless", "colorless"], "damage": {"base": 20, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 8, "name": "オオイワ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 200, "type": "fighting",
   "weakness": {"type": "water", "times": 2}, "resistance": null, "retreat": 4,
   "attacks": [{"name": "じしん", "cost": ["fighting", "fighting", "colorless"],
                "damage": {"base": 100, "mark": null}}],
   "evolves_from": null, "prizes": 2},
  {"kind": "pokemon", "id": 9, "name": "ドラゴ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 110, "type": "dragon",
   "weakness": null, "resistance": null, "retreat": 2,
   "attacks": [{"name": "ふたつのいき", "cost": ["fire", "water"], "damage": {"base": 70, "mark": null}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "pokemon", "id": 10, "name": "レンダコ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 60, "type": "psychic",
   "weakness": null, "resistance": null, "retreat": 1,
   "attacks": [{"name": "れんぞくパンチ", "cost": ["psychic"], "damage": {"base": 20, "mark": "times"}}],
   "evolves_from": null, "prizes": 1},
  {"kind": "basic_energy", "id": 101, "name": "基本炎エネルギー", "expansion": "SV1S", "regulations": [], "type": "fire"},
  {"kind": "basic_energy", "id": 102, "name": "基本水エネルギー", "expansion": "SV1S", "regulations": [], "type": "water"},
  {"kind": "basic_energy", "id": 103, "name": "基本闘エネルギー", "expansion": "SV1S", "regulations": [], "type": "fighting"},
  {"kind": "basic_energy", "id": 104, "name": "基本超エネルギー", "expansion": "SV1S", "regulations": [], "type": "psychic"},
  {"kind": "basic_energy", "id": 105, "name": "基本炎エネルギー", "expansion": "SV1S", "regulations": [], "type": "fire"}
]}"#;

/// 架空のカードのデータベース。
///
/// # Errors
///
/// 上の定義が [`CardDb`] の検証を通らないとき（テストで通ることを確かめている）。
pub(crate) fn card_db() -> Result<CardDb, CardDbError> {
    CardDb::from_json(SAMPLE_JSON)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_cards_pass_validation() {
        let db = card_db().unwrap();
        assert_eq!(db.cards().len(), 15);
    }
}
