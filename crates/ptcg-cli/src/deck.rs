//! 対戦のデッキ。デッキのファイルを読むか、カードのデータベースから乱数で組む。
//!
//! 乱数で組むときは、効果を書いていないカード（`CardDb::is_supported` が偽）は使わない。
//! トレーナーズと特殊エネルギーは入れない。たねから進化の系統を 2〜4 つ選び、ワザのコストのタイプの
//! 基本エネルギーで 60 枚にする。

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use ptcg_cards::{CardData, CardDb, DECK_SIZE, DeckProblem, EnergyType, Pokemon, Stage};
use ptcg_engine::{CardId, NameId};
use rand_chacha::ChaCha8Rng;

use crate::pick::{pick, pick_index};

/// 系統ごとに入れる枚数。上の段ほど少なくし、進化先だけが手札に余りにくくする。
const BASIC_COPIES: usize = 4;
const STAGE1_COPIES: usize = 3;
const STAGE2_COPIES: usize = 2;
const MIN_LINES: usize = 2;
const MAX_LINES: usize = 4;

/// 対戦ごとのデッキの決め方。
pub(crate) enum Decks<'a> {
    /// データベースから乱数で組む。
    Random(DeckPool<'a>),
    /// 検証を通したデッキのファイルから、プレイヤーごとに無作為に選ぶ。同じデッキどうしにもなる。
    Files(Vec<DeckFile>),
}

impl Decks<'_> {
    /// 1 人分のデッキと、ファイルから選んだならその番号。同じ乱数の状態からは同じデッキになる。
    pub(crate) fn build(&self, rng: &mut ChaCha8Rng) -> (Option<usize>, Vec<CardId>) {
        match self {
            Decks::Random(pool) => (None, pool.build(rng)),
            Decks::Files(files) => {
                let index = pick_index(rng, files.len());
                let cards = index
                    .and_then(|index| files.get(index))
                    .map(|file| file.cards.clone())
                    .unwrap_or_default();
                (index, cards)
            }
        }
    }
}

/// 読んだデッキのファイル。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeckFile {
    /// 読んだファイル。
    pub(crate) path: PathBuf,
    /// デッキのカード。ファイルに書いた順で、枚数の分だけ並べる。
    pub(crate) cards: Vec<CardId>,
}

impl DeckFile {
    /// `path` のデッキのファイルを読む。1 行に `<枚数> <カード ID>`。`#` から行の終わりまでは読み飛ばす。
    ///
    /// # Errors
    ///
    /// 読めないか、形が違うとき。デッキの決まりはここでは確かめない（`CardDb::check_deck`）。
    pub(crate) fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("{} を読めない", path.display()))?;
        let cards = parse_deck(&text).with_context(|| format!("{}", path.display()))?;
        Ok(Self {
            path: path.to_owned(),
            cards,
        })
    }
}

/// デッキのファイルの中身。1 行の枚数は、デッキの枚数までにする。
fn parse_deck(text: &str) -> Result<Vec<CardId>> {
    let mut cards = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [count, id] = fields.as_slice() else {
            bail!("{} 行目が `<枚数> <カード ID>` の形でない", number + 1);
        };
        let count: usize = count
            .parse()
            .with_context(|| format!("{} 行目の枚数が読めない", number + 1))?;
        if count == 0 || count > DECK_SIZE {
            bail!("{} 行目の枚数が 1〜{DECK_SIZE} でない", number + 1);
        }
        let id: u32 = id
            .parse()
            .with_context(|| format!("{} 行目のカード ID が読めない", number + 1))?;
        cards.extend(std::iter::repeat_n(CardId(id), count));
    }
    if cards.is_empty() {
        bail!("デッキにカードが無い");
    }
    Ok(cards)
}

/// デッキごとに検証の結果を書く。すべて受け付けたら `true`。
///
/// # Errors
///
/// 書けないとき。
pub(crate) fn write_checks(
    out: &mut impl Write,
    db: &CardDb,
    files: &[DeckFile],
) -> io::Result<bool> {
    let mut accepted = true;
    for file in files {
        let Err(error) = db.check_deck(&file.cards) else {
            writeln!(out, "{}：受け付ける", file.path.display())?;
            continue;
        };
        accepted = false;
        writeln!(out, "{}：受け付けない", file.path.display())?;
        for problem in &error.0 {
            writeln!(out, "  {}", describe(db, problem))?;
        }
    }
    Ok(accepted)
}

/// 問題の説明。カードごとの問題には名前を添える。
fn describe(db: &CardDb, problem: &DeckProblem) -> String {
    match problem {
        DeckProblem::Unsupported { id, .. } => match db.get(*id) {
            Some(card) => format!("{problem}：{}", card.name()),
            None => problem.to_string(),
        },
        DeckProblem::WrongSize(_)
        | DeckProblem::NoBasicPokemon
        | DeckProblem::MoreThanOneInGroup { .. }
        | DeckProblem::TooManyCopies { .. }
        | DeckProblem::UnknownCard(_) => problem.to_string(),
    }
}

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
                CardData::Pokemon(p) if db.is_supported(p.id) => match db.evolves_from(p.id) {
                    None => basics.push(p),
                    Some(name) => evolutions.entry(name).or_default().push(p),
                },
                CardData::Pokemon(_) | CardData::Trainer(_) | CardData::SpecialEnergy(_) => {}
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
        let line_counts: Vec<usize> = (MIN_LINES..=MAX_LINES).collect();
        let lines = pick(rng, &line_counts).copied().unwrap_or(MIN_LINES);
        for _ in 0..lines {
            let Some(&basic) = pick(rng, &self.basics) else {
                break;
            };
            // 枚数の上限を超える段から上は入れない。データが少ないと系統が短くなるか、減るだけ。
            for (pokemon, copies) in self.line(rng, basic) {
                let left = |deck: &[CardId]| self.db.copies_left(deck, pokemon.id).unwrap_or(0);
                // デッキに 1 枚しか入れられないポケモンは 1 枚だけ入れる。
                let copies = copies.min(left(&[]));
                if copies > left(&deck) {
                    break;
                }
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

    /// たねから始まる系統。進化先があれば、その中から 1 つずつ選んで、進化先が無くなるまで伸ばす。
    fn line(&self, rng: &mut ChaCha8Rng, basic: &'a Pokemon) -> Vec<(&'a Pokemon, usize)> {
        let mut line = vec![(basic, BASIC_COPIES)];
        let Some(stage1) = self.evolution(rng, basic, |stage| stage != Stage::Stage2) else {
            return line;
        };
        line.push((stage1, STAGE1_COPIES));
        if let Some(stage2) = self.evolution(rng, stage1, |stage| stage == Stage::Stage2) {
            line.push((stage2, STAGE2_COPIES));
        }
        line
    }

    fn evolution(
        &self,
        rng: &mut ChaCha8Rng,
        base: &Pokemon,
        fits: impl Fn(Stage) -> bool,
    ) -> Option<&'a Pokemon> {
        let candidates: Vec<&Pokemon> = self
            .evolutions
            .get(&self.db.name_id(base.id)?)?
            .iter()
            .copied()
            .filter(|p| fits(p.stage))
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
            let types_of = |p: &&Pokemon| [Some(p.pokemon_type), p.second_type];
            let printed = pokemon.iter().flat_map(types_of).flatten();
            for t in printed {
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

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;

    use rand_chacha::rand_core::SeedableRng;

    use super::*;
    use crate::sample;
    use ptcg_cards::MAX_COPIES_PER_NAME;

    #[test]
    fn deck_file_lists_counts_and_ids() {
        let cards = parse_deck("\u{feff}# コメント\n4 10\n\n  2   20  # 名前\n1 10\n").unwrap();
        let ids = |list: &[u32]| list.iter().map(|&id| CardId(id)).collect::<Vec<_>>();
        assert_eq!(cards, ids(&[10, 10, 10, 10, 20, 20, 10]));
        assert!(parse_deck("10\n").is_err());
        assert!(parse_deck("0 10\n").is_err());
        assert!(parse_deck("61 10\n").is_err());
        assert!(parse_deck("4 ピカチュウ\n").is_err());
        assert!(parse_deck("# 空\n").is_err());
    }

    /// 架空のカードで組んだ、検証を通るデッキ。
    pub(crate) fn sample_deck(name: &str, cards: &[(u32, usize)]) -> DeckFile {
        DeckFile {
            path: PathBuf::from(name),
            cards: cards
                .iter()
                .flat_map(|&(id, n)| std::iter::repeat_n(CardId(id), n))
                .collect(),
        }
    }

    #[test]
    fn check_report_lists_problems_with_card_names() {
        let db = sample::card_db().unwrap();
        let fire = sample_deck("fire.txt", &[(1, 4), (3, 3), (4, 2), (101, 51)]);
        let mut out = Vec::new();
        assert!(write_checks(&mut out, &db, std::slice::from_ref(&fire)).unwrap());
        assert_eq!(String::from_utf8(out).unwrap(), "fire.txt：受け付ける\n");
        // 2 つの ID のヒノコグマを合わせて 5 枚、「×」のワザのレンダコは未対応
        let bad = sample_deck("bad.txt", &[(1, 4), (2, 1), (10, 4), (101, 51)]);
        let mut out = Vec::new();
        assert!(!write_checks(&mut out, &db, &[fire, bad]).unwrap());
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "fire.txt：受け付ける\n\
             bad.txt：受け付けない\n  \
             「ヒノコグマ」が 5 枚（4 枚まで）\n  \
             カード ID 10 は未対応（0 番目のワザ）：レンダコ\n"
        );
    }

    #[test]
    fn decks_from_files_are_picked_per_player() {
        let a = DeckFile {
            path: PathBuf::from("a.txt"),
            cards: vec![CardId(1); DECK_SIZE],
        };
        let b = DeckFile {
            path: PathBuf::from("b.txt"),
            cards: vec![CardId(2); DECK_SIZE],
        };
        let decks = Decks::Files(vec![a.clone(), b.clone()]);
        let mut seen = BTreeMap::new();
        for seed in 0..20 {
            let (index, deck) = decks.build(&mut rng(seed));
            let expected = [&a.cards, &b.cards][index.unwrap()];
            assert_eq!(&deck, expected);
            *seen.entry(deck[0]).or_insert(0) += 1;
            assert_eq!((index, deck), decks.build(&mut rng(seed)));
        }
        assert_eq!(seen.len(), 2, "{seen:?}");
    }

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
                assert!(db.is_supported(*id), "{id:?} は未対応");
                match db.get(*id).unwrap() {
                    CardData::Pokemon(p) => has_basic |= p.stage == Stage::Basic,
                    CardData::BasicEnergy(_)
                    | CardData::Trainer(_)
                    | CardData::SpecialEnergy(_) => {}
                }
            }
            assert!(has_basic);
        }
    }

    /// 1 枚までのポケモンも、枚数を減らして入れる。
    #[test]
    fn pokemon_limited_to_one_are_added_once() {
        let mut json: serde_json::Value = serde_json::from_str(sample::SAMPLE_JSON).unwrap();
        for card in json["cards"].as_array_mut().unwrap() {
            if card["stage"] == "basic" {
                card["tags"] = serde_json::json!(["rule_box", "radiant"]);
            }
        }
        let db = CardDb::from_json(&json.to_string()).unwrap();
        let pool = DeckPool::new(&db).unwrap();
        for seed in 0..50 {
            let deck = pool.build(&mut rng(seed));
            let is_basic = |id: &&CardId| matches!(db.get(**id), Some(CardData::Pokemon(p)) if p.stage == Stage::Basic);
            assert_eq!(deck.iter().filter(is_basic).count(), 1);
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
            CardData::BasicEnergy(_) | CardData::Trainer(_) | CardData::SpecialEnergy(_) => {
                unreachable!()
            }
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
            r#"{"v": 15, "cards": [
              {"kind": "pokemon", "id": 1, "name": "ヒノコグマ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 70,
               "type": "fire", "weakness": null, "resistance": null, "retreat": 1,
               "attacks": [{"name": "ひっかく", "cost": ["fire"], "damage": {"base": 10, "mark": null}}],
               "evolves_from": null, "prizes": 1},
              {"kind": "pokemon", "id": 2, "name": "ヒノコグマ", "expansion": "SV1S", "regulations": [], "stage": "basic", "hp": 60,
               "type": "fire", "weakness": null, "resistance": null, "retreat": 2,
               "attacks": [{"name": "たいあたり", "cost": ["fire"], "damage": {"base": 20, "mark": null}}],
               "evolves_from": null, "prizes": 1},
              {"kind": "pokemon", "id": 3, "name": "ヒグマロン", "expansion": "SV1S", "regulations": [], "stage": "stage1", "hp": 100,
               "type": "fire", "weakness": null, "resistance": null, "retreat": 2,
               "attacks": [{"name": "ひのこ", "cost": ["fire"], "damage": {"base": 30, "mark": null}}],
               "evolves_from": "ヒノコグマ", "prizes": 1},
              {"kind": "basic_energy", "id": 101, "name": "基本炎エネルギー", "expansion": "SV1S", "regulations": [], "type": "fire"}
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
