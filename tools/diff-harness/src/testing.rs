//! テスト用の架空のカード。実データは公開できず CI にも無いので、手で書く。

use std::collections::BTreeSet;

use ptcg_cards::{CardData, CardDb};
use ptcg_engine::CardId;

const SAMPLE_JSON: &str = r#"{"v": 12, "cards": [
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
  {"kind": "pokemon", "id": 11, "name": "ゆげポン", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 80, "type": "fire",
   "weakness": null, "resistance": null, "retreat": 1,
   "attacks": [{"name": "スチーム", "cost": ["fire"], "damage": {"base": 10, "mark": "plus"},
                "text": "このポケモンについている水エネルギーの数×20ダメージ追加。"}],
   "evolves_from": null, "prizes": 1},
  {"kind": "trainer", "id": 201, "name": "ハイパーボール", "expansion": "SV1S", "regulations": [], "trainer": "item",
   "text": "このカードは、自分の手札を2枚トラッシュしなければ使えない。\n自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"},
  {"kind": "trainer", "id": 202, "name": "ジャッジマン", "expansion": "SV1S", "regulations": [], "trainer": "supporter",
   "text": "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。"},
  {"kind": "trainer", "id": 203, "name": "クラッシュハンマー", "expansion": "SV1S", "regulations": [], "trainer": "item",
   "text": "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"},
  {"kind": "trainer", "id": 204, "name": "ポケモンいれかえ", "expansion": "SV1S", "regulations": [], "trainer": "item",
   "text": "自分のバトルポケモンをベンチポケモンと入れ替える。"},
  {"kind": "basic_energy", "id": 101, "name": "基本炎エネルギー", "expansion": "SV1S", "regulations": [], "type": "fire"},
  {"kind": "basic_energy", "id": 102, "name": "基本水エネルギー", "expansion": "SV1S", "regulations": [], "type": "water"}
]}"#;

/// デッキに 1 枚しか入れられないカード：かがやくポケモン（ID 12、13）と ACE SPEC（ID 205、301）。
/// 4 枚まで入れられる特殊エネルギー（ID 302）も入れる。
const ONE_PER_DECK_JSON: &str = r#"
  {"kind": "pokemon", "id": 12, "name": "かがやくマルトリ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 90, "type": "colorless",
   "weakness": null, "resistance": null, "retreat": 1,
   "attacks": [{"name": "つつく", "cost": ["colorless"], "damage": {"base": 40, "mark": null}}],
   "evolves_from": null, "prizes": 1, "tags": ["rule_box", "radiant"]},
  {"kind": "pokemon", "id": 13, "name": "かがやくミズノコ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 90, "type": "water",
   "weakness": null, "resistance": null, "retreat": 1,
   "attacks": [{"name": "みずでっぽう", "cost": ["water"], "damage": {"base": 40, "mark": null}}],
   "evolves_from": null, "prizes": 1, "tags": ["rule_box", "radiant"]},
  {"kind": "trainer", "id": 205, "name": "とくべつないれかえ", "expansion": "SV1S", "regulations": [], "trainer": "item", "tags": ["ace_spec"],
   "text": "自分のバトルポケモンをベンチポケモンと入れ替える。"},
  {"kind": "special_energy", "id": 301, "name": "とくべつなエネルギー", "expansion": "SV1S", "regulations": [], "tags": ["ace_spec"],
   "text": "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、自分の山札を4枚引く。"},
  {"kind": "special_energy", "id": 302, "name": "ふつうのエネルギー", "expansion": "SV1S", "regulations": [], "tags": [],
   "text": "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、そのポケモンのHPを「30」回復する。"},
"#;

/// 架空のカードのデータベース。
pub(crate) fn sample_db() -> CardDb {
    CardDb::from_json(SAMPLE_JSON).unwrap()
}

/// デッキに 1 枚しか入れられないカードも入った、架空のカードのデータベース。
pub(crate) fn db_with_one_per_deck_cards() -> CardDb {
    let cards = format!(r#""cards": [{ONE_PER_DECK_JSON}"#);
    CardDb::from_json(&SAMPLE_JSON.replacen(r#""cards": ["#, &cards, 1)).unwrap()
}

/// 架空のカードのうち、効果を書いたトレーナーズを入れたデッキ。
pub(crate) fn trainer_deck() -> Vec<CardId> {
    [
        (1, 4),
        (3, 3),
        (5, 4),
        (7, 4),
        (201, 4),
        (202, 4),
        (203, 4),
        (204, 4),
        (101, 15),
        (102, 14),
    ]
    .into_iter()
    .flat_map(|(id, count)| std::iter::repeat_n(CardId(id), count))
    .collect()
}

/// `db` のすべてのカード ID。
pub(crate) fn all_ids(db: &CardDb) -> BTreeSet<CardId> {
    db.cards().iter().map(CardData::id).collect()
}
