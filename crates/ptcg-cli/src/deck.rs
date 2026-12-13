//! ランダム対戦のデッキを、カードのデータベースから乱数で組む。
//!
//! M1 で扱えるのは効果文の無いポケモンと基本エネルギーだけなので、`×` のワザ
//! （効果文が無いと素点が決まらない）を持つポケモンは使わない。
//! たねから進化の系統を 2〜4 つ選び、ワザのコストのタイプの基本エネルギーで 60 枚にする。

use std::collections::BTreeMap;

use anyhow::{Result, bail};
use ptcg_cards::{CardData, CardDb, DamageMark, EnergyType, Pokemon, Stage};
use ptcg_engine::{CardId, NameId};
use rand_chacha::ChaCha8Rng;

use crate::pick::pick;

/// デッキの枚数。
pub(crate) const DECK_SIZE: usize = 60;
/// 系統ごとに入れる枚数。上の段ほど少なくし、進化先だけが手札に余りにくくする。
const BASIC_COPIES: usize = 4;
const STAGE1_COPIES: usize = 3;
const STAGE2_COPIES: usize = 2;
/// 同じ名前のカードをデッキに入れられる枚数（基本エネルギーを除く。docs/design.md 3 章）。
/// 名前は [`NameId`] で比べるので、別のエキスパンションの同じ名前のカードも合わせて数える。
const MAX_COPIES_PER_NAME: usize = 4;
const MIN_LINES: usize = 2;
const MAX_LINES: usize = 4;

/// デッキに使えるカード。データベースから一度だけ作り、対戦ごとに [`DeckPool::build`] で組む。
pub(crate) struct DeckPool<'a> {
    db: &'a CardDb,
    /// 使えるたねポケモン。ID の昇順。
    basics: Vec<&'a Pokemon>,
    /// 進化元の名前ごとの、使える進化ポケモン。進化元は名前で決まる（`CardDb::can_evolve_from`）。
    evolutions: BTreeMap<NameId, Vec<&'a Pokemon>>,
    /// タイプごとの基本エネルギー。同じタイプの別の ID もある。
    energies: Vec<(EnergyType, Vec<CardId>)>,
}

impl<'a> DeckPool<'a> {
    /// `db` から、デッキに使えるカードを集める。
    ///
    /// # Errors
    ///
    /// 使えるたねポケモンか、基本エネルギーが無いとき。
    pub(crate) fn new(db: &'a CardDb) -> Result<Self> {
        let mut basics = Vec::new();
        let mut evolutions: BTreeMap<NameId, Vec<&Pokemon>> = BTreeMap::new();
        let mut energies: Vec<(EnergyType, Vec<CardId>)> = Vec::new();
        for card in db.cards() {
            match card {
                CardData::Pokemon(p) if !has_times_attack(p) => match db.evolves_from(p.id) {
                    None => basics.push(p),
                    Some(name) => evolutions.entry(name).or_default().push(p),
                },
                CardData::Pokemon(_) => {}
                CardData::BasicEnergy(e) => {
                    match energies.iter_mut().find(|(t, _)| *t == e.energy_type) {
                        Some((_, ids)) => ids.push(e.id),
                        None => energies.push((e.energy_type, vec![e.id])),
                    }
                }
            }
        }
        if basics.is_empty() {
            bail!("デッキに使えるたねポケモンが無い");
        }
        if energies.is_empty() {
            bail!("デッキに使える基本エネルギーが無い");
        }
        Ok(Self {
            db,
            basics,
            evolutions,
            energies,
        })
    }

    /// 60 枚のデッキを組む。同じ乱数の状態からは同じデッキになる。
    pub(crate) fn build(&self, rng: &mut ChaCha8Rng) -> Vec<CardId> {
        let mut deck = Vec::with_capacity(DECK_SIZE);
        let mut chosen: Vec<&Pokemon> = Vec::new();
        let mut copies_by_name: BTreeMap<NameId, usize> = BTreeMap::new();
        let line_counts: Vec<usize> = (MIN_LINES..=MAX_LINES).collect();
        let lines = pick(rng, &line_counts).copied().unwrap_or(MIN_LINES);
        for _ in 0..lines {
            let Some(&basic) = pick(rng, &self.basics) else {
                break;
            };
            // 同名の上限を超える段から上は入れない。データが少ないと系統が短くなるか、減るだけ。
            for (pokemon, copies) in self.line(rng, basic) {
                // プールのカードは `db` から集めたので、名前の ID は必ずある。
                let Some(name) = self.db.name_id(pokemon.id) else {
                    break;
                };
                let count = copies_by_name.entry(name).or_default();
                if *count + copies > MAX_COPIES_PER_NAME {
                    break;
                }
                *count += copies;
                deck.extend(std::iter::repeat_n(pokemon.id, copies));
                chosen.push(pokemon);
            }
        }
        let types = self.energy_types(rng, &chosen);
        // タイプごとに 1 つの ID を使う。実データでは同じタイプの基本エネルギーが版ごとにある。
        let ids: Vec<CardId> = types
            .iter()
            .filter_map(|&t| self.energy_ids(t).and_then(|ids| pick(rng, ids)).copied())
            .collect();
        let mut fill = ids.iter().cycle();
        while deck.len() < DECK_SIZE {
            let Some(&id) = fill.next() else {
                break;
            };
            deck.push(id);
        }
        deck
    }

    /// たねから始まる系統。進化先があれば、その中から 1 つずつ選んで 2 進化まで伸ばす。
    fn line(&self, rng: &mut ChaCha8Rng, basic: &'a Pokemon) -> Vec<(&'a Pokemon, usize)> {
        let mut line = vec![(basic, BASIC_COPIES)];
        let Some(stage1) = self.evolution(rng, basic, Stage::Stage1) else {
            return line;
        };
        line.push((stage1, STAGE1_COPIES));
        if let Some(stage2) = self.evolution(rng, stage1, Stage::Stage2) {
            line.push((stage2, STAGE2_COPIES));
        }
        line
    }

    fn evolution(&self, rng: &mut ChaCha8Rng, base: &Pokemon, stage: Stage) -> Option<&'a Pokemon> {
        let candidates: Vec<&Pokemon> = self
            .evolutions
            .get(&self.db.name_id(base.id)?)?
            .iter()
            .copied()
            .filter(|p| p.stage == stage)
            .collect();
        pick(rng, &candidates).copied()
    }

    /// 入れる基本エネルギーのタイプ。ワザのコストのタイプ（【無】を除く）を、現れた順に並べる。
    /// コストが【無】だけなら、ポケモンのタイプ、それも無ければ無作為に 1 つ。
    fn energy_types(&self, rng: &mut ChaCha8Rng, pokemon: &[&Pokemon]) -> Vec<EnergyType> {
        let mut types = Vec::new();
        let costs = pokemon
            .iter()
            .flat_map(|p| p.attacks.iter().flat_map(|a| a.cost.iter().copied()));
        for t in costs {
            if self.energy_ids(t).is_some() && !types.contains(&t) {
                types.push(t);
            }
        }
        if types.is_empty() {
            for t in pokemon.iter().map(|p| p.pokemon_type) {
                if self.energy_ids(t).is_some() && !types.contains(&t) {
                    types.push(t);
                }
            }
        }
        if types.is_empty()
            && let Some((t, _)) = pick(rng, &self.energies)
        {
            types.push(*t);
        }
        types
    }

    /// 【無】やドラゴンなど、基本エネルギーの無いタイプは `None`。
    fn energy_ids(&self, energy_type: EnergyType) -> Option<&[CardId]> {
        self.energies
            .iter()
            .find(|(t, _)| *t == energy_type)
            .map(|(_, ids)| ids.as_slice())
    }
}

fn has_times_attack(pokemon: &Pokemon) -> bool {
    pokemon
        .attacks
        .iter()
        .any(|a| a.damage.and_then(|d| d.mark) == Some(DamageMark::Times))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use rand_chacha::rand_core::SeedableRng;

    use super::*;
    use crate::sample;

    fn rng(seed: u8) -> ChaCha8Rng {
        ChaCha8Rng::from_seed([seed; 32])
    }

    #[test]
    fn deck_has_60_cards_with_basic_and_only_m1_cards() {
        let db = sample::card_db().unwrap();
        let pool = DeckPool::new(&db).unwrap();
        for seed in 0..50 {
            let deck = pool.build(&mut rng(seed));
            assert_eq!(deck.len(), DECK_SIZE);
            let mut has_basic = false;
            for id in &deck {
                match db.get(*id).unwrap() {
                    CardData::Pokemon(p) => {
                        assert!(!has_times_attack(p), "{} は × のワザを持つ", p.name);
                        has_basic |= p.stage == Stage::Basic;
                    }
                    CardData::BasicEnergy(_) => {}
                }
            }
            assert!(has_basic);
        }
    }

    #[test]
    fn evolutions_follow_their_base_in_the_deck() {
        let db = sample::card_db().unwrap();
        let pool = DeckPool::new(&db).unwrap();
        let mut evolved = 0;
        for seed in 0..50 {
            let deck = pool.build(&mut rng(seed));
            for &id in &deck {
                let Some(CardData::Pokemon(p)) = db.get(id) else {
                    continue;
                };
                if p.stage != Stage::Basic {
                    evolved += 1;
                    assert!(
                        deck.iter().any(|&base| db.can_evolve_from(id, base)),
                        "{} の進化元が無い",
                        p.name
                    );
                }
            }
        }
        assert!(evolved > 0);
    }

    #[test]
    fn same_rng_state_builds_same_deck() {
        let db = sample::card_db().unwrap();
        let pool = DeckPool::new(&db).unwrap();
        assert_eq!(pool.build(&mut rng(7)), pool.build(&mut rng(7)));
        let decks: Vec<_> = (0..10).map(|s| pool.build(&mut rng(s))).collect();
        assert!(decks.iter().any(|d| *d != decks[0]));
    }

    #[test]
    fn energy_matches_attack_costs() {
        let db = sample::card_db().unwrap();
        let pool = DeckPool::new(&db).unwrap();
        let fire = pool.energy_ids(EnergyType::Fire).unwrap();
        let water = pool.energy_ids(EnergyType::Water).unwrap();
        let p = |id| match db.get(CardId(id)).unwrap() {
            CardData::Pokemon(p) => p,
            CardData::BasicEnergy(_) => unreachable!(),
        };
        // ドラゴ（炎と水のコスト）とマルトリ（【無】だけ）
        let types = pool.energy_types(&mut rng(0), &[p(9), p(7)]);
        assert_eq!(types, [EnergyType::Fire, EnergyType::Water]);
        assert_eq!(fire, [CardId(101), CardId(105)]);
        assert_eq!(water, [CardId(102)]);
        // 【無】だけのワザで、ポケモンのタイプの基本エネルギーも無い
        let types = pool.energy_types(&mut rng(0), &[p(7)]);
        assert_eq!(types.len(), 1);
    }

    /// 別のエキスパンションの、ID とワザの違う同名のたねを両方選んでも、同名は 4 枚まで。
    /// どちらのたねからも、同じ名前の進化元として進化先が入る。
    #[test]
    fn same_name_cards_with_different_ids_are_limited_to_four() {
        let db = CardDb::from_json(
            r#"{"v": 2, "cards": [
              {"kind": "pokemon", "id": 1, "name": "ヒノコグマ", "stage": "basic", "hp": 70,
               "type": "fire", "weakness": null, "resistance": null, "retreat": 1,
               "attacks": [{"name": "ひっかく", "cost": ["fire"], "damage": {"base": 10, "mark": null}}],
               "evolves_from": null, "prizes": 1},
              {"kind": "pokemon", "id": 2, "name": "ヒノコグマ", "stage": "basic", "hp": 60,
               "type": "fire", "weakness": null, "resistance": null, "retreat": 2,
               "attacks": [{"name": "たいあたり", "cost": ["fire"], "damage": {"base": 20, "mark": null}}],
               "evolves_from": null, "prizes": 1},
              {"kind": "pokemon", "id": 3, "name": "ヒグマロン", "stage": "stage1", "hp": 100,
               "type": "fire", "weakness": null, "resistance": null, "retreat": 2,
               "attacks": [{"name": "ひのこ", "cost": ["fire"], "damage": {"base": 30, "mark": null}}],
               "evolves_from": "ヒノコグマ", "prizes": 1},
              {"kind": "basic_energy", "id": 101, "name": "基本炎エネルギー", "type": "fire"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(db.name_id(CardId(1)), db.name_id(CardId(2)));
        assert_ne!(db.def_id(CardId(1)), db.def_id(CardId(2)));
        let pool = DeckPool::new(&db).unwrap();
        let mut bases = BTreeSet::new();
        for seed in 0..50 {
            let deck = pool.build(&mut rng(seed));
            let basics: Vec<CardId> = deck.iter().copied().filter(|id| id.0 <= 2).collect();
            assert_eq!(basics.len(), MAX_COPIES_PER_NAME, "シード {seed}");
            assert_eq!(deck.iter().filter(|id| id.0 == 3).count(), STAGE1_COPIES);
            assert!(basics.iter().all(|&b| db.can_evolve_from(CardId(3), b)));
            assert_eq!(deck.len(), DECK_SIZE);
            bases.extend(basics);
        }
        assert_eq!(bases, BTreeSet::from([CardId(1), CardId(2)]));
        // 架空のカード全体でも、基本エネルギー以外の同名は 4 枚まで。
        let db = sample::card_db().unwrap();
        let pool = DeckPool::new(&db).unwrap();
        for seed in 0..200 {
            let mut counts: BTreeMap<NameId, usize> = BTreeMap::new();
            for id in pool.build(&mut rng(seed)) {
                if let CardData::Pokemon(_) = db.get(id).unwrap() {
                    *counts.entry(db.name_id(id).unwrap()).or_default() += 1;
                }
            }
            assert!(
                counts.values().all(|&n| n <= MAX_COPIES_PER_NAME),
                "{counts:?}"
            );
        }
    }

    #[test]
    fn pool_without_basic_energy_is_rejected() {
        let db = CardDb::new(ptcg_cards::CardDataFile {
            v: ptcg_cards::FORMAT_VERSION,
            cards: Vec::new(),
        })
        .unwrap();
        assert!(DeckPool::new(&db).is_err());
    }
}
