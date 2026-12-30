//! 比べる対戦のデッキ。デッキのファイルから選ぶか、両方の版にあるカードだけで乱数で組む。
//!
//! 乱数での組み方は `ptcg-cli random` と同じ考え：たねから進化の系統を 2〜4 つ選び、
//! ワザのコストのタイプの基本エネルギーで 60 枚にする。同じ名前は 4 枚まで。
//! `ptcg-cli` はライブラリではないので、ここに小さく書き直している。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result, bail};
use ptcg_cards::{CardData, CardDb, DamageMark, EnergyType, Pokemon, Stage};
use ptcg_engine::{CardId, NameId};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::Rng;

use crate::pool::CardPool;

/// デッキの枚数。
pub(crate) const DECK_SIZE: usize = 60;
/// 系統の段ごとに入れる枚数。
const COPIES: [usize; 3] = [4, 3, 2];
const MIN_LINES: u64 = 2;
const MAX_LINES: u64 = 4;

/// 対戦ごとのデッキの決め方。
pub(crate) enum Decks<'a> {
    /// 効果の無いカード（M1 の範囲）で乱数で組む。
    Random(DeckPool<'a>),
    /// 使えるカード全部から組む（[`CardPool`]）。
    Pool(CardPool<'a>),
    /// デッキのファイルから、プレイヤーごとに無作為に選ぶ。同じデッキどうしにもなる。
    Files(Vec<Vec<CardId>>),
}

impl Decks<'_> {
    /// 1 人分のデッキ。同じ乱数の状態からは同じデッキになる。
    pub(crate) fn build(&self, rng: &mut ChaCha8Rng) -> Vec<CardId> {
        match self {
            Decks::Random(pool) => pool.build(rng),
            Decks::Pool(pool) => pool.build(rng),
            Decks::Files(files) => pick(rng, files).cloned().unwrap_or_default(),
        }
    }
}

/// デッキのファイルを読む。1 行に `<枚数> <カード ID>`（`ptcg-cli` と同じ形）。`#` から行の終わりまでは
/// 読み飛ばす。デッキの決まりに合い、`allowed` にあるカードだけのものに限る。
///
/// # Errors
///
/// 読めないか、形が違うか、決まりに合わないか、`allowed` に無いカードがあるとき。
pub(crate) fn read_deck(
    db: &CardDb,
    allowed: &BTreeSet<CardId>,
    path: &Path,
) -> Result<Vec<CardId>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("{} を読めない", path.display()))?;
    let mut cards = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let parsed = match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            [count, id] => count.parse::<usize>().ok().zip(id.parse::<u32>().ok()),
            _ => None,
        };
        let Some((count, id)) = parsed.filter(|&(count, _)| count <= DECK_SIZE) else {
            bail!(
                "{} の {} 行目が `<枚数> <カード ID>` の形でない",
                path.display(),
                number + 1
            );
        };
        cards.extend(std::iter::repeat_n(CardId(id), count));
    }
    if let Err(error) = db.check_deck(&cards) {
        bail!("{} はデッキの決まりに合わない：{error}", path.display());
    }
    if let Some(id) = cards.iter().find(|id| !allowed.contains(id)) {
        bail!("{} の {} が対応表に無い", path.display(), id.0);
    }
    Ok(cards)
}

/// デッキに使えるカード。
pub(crate) struct DeckPool<'a> {
    db: &'a CardDb,
    basics: Vec<&'a Pokemon>,
    /// 進化元の名前ごとの進化ポケモン。
    evolutions: BTreeMap<NameId, Vec<&'a Pokemon>>,
    /// タイプごとの基本エネルギー。タイプごとに 1 つ。
    energies: Vec<(EnergyType, CardId)>,
}

impl<'a> DeckPool<'a> {
    /// `db` のうち `allowed` にあるカードを集める。`×` のワザのポケモンは、M1 では素点が
    /// 決まらないので除く。
    ///
    /// # Errors
    ///
    /// 使えるたねポケモンか基本エネルギーが無いとき。
    pub(crate) fn new(db: &'a CardDb, allowed: &BTreeSet<CardId>) -> Result<Self> {
        let mut basics = Vec::new();
        let mut evolutions: BTreeMap<NameId, Vec<&Pokemon>> = BTreeMap::new();
        let mut energies: Vec<(EnergyType, CardId)> = Vec::new();
        for card in db.cards().iter().filter(|c| allowed.contains(&c.id())) {
            match card {
                // 効果を書いたワザは C++ 版と効果まで比べることになるので、M1 の範囲に限る
                CardData::Pokemon(pokemon) if has_times_attack(pokemon) || has_text(pokemon) => {}
                CardData::Trainer(_) | CardData::SpecialEnergy(_) => {}
                CardData::Pokemon(pokemon) => match db.evolves_from(pokemon.id) {
                    None => basics.push(pokemon),
                    Some(name) => evolutions.entry(name).or_default().push(pokemon),
                },
                CardData::BasicEnergy(energy) => {
                    if !energies.iter().any(|(t, _)| *t == energy.energy_type) {
                        energies.push((energy.energy_type, energy.id));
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
        let lines = MIN_LINES + rng.next_u64() % (MAX_LINES - MIN_LINES + 1);
        for _ in 0..lines {
            let Some(&basic) = pick(rng, &self.basics) else {
                break;
            };
            for (pokemon, copies) in self.line(rng, basic).into_iter().zip(COPIES) {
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
        let energies = energy_ids(rng, &self.energies, &chosen);
        let mut fill = energies.iter().cycle();
        while deck.len() < DECK_SIZE {
            let Some(&id) = fill.next() else {
                break;
            };
            deck.push(id);
        }
        deck
    }

    /// たねから始まる系統。進化先があれば 1 つずつ選んで伸ばす。
    fn line(&self, rng: &mut ChaCha8Rng, basic: &'a Pokemon) -> Vec<&'a Pokemon> {
        let mut line = vec![basic];
        let mut base = basic;
        let first = [Stage::Stage1, Stage::Mega, Stage::VMax, Stage::VStar];
        // BREAK進化は、どの段階のポケモンからもある。
        for stages in [&first[..], &[Stage::Stage2], &[Stage::Break]] {
            let candidates: Vec<&Pokemon> = self
                .db
                .name_id(base.id)
                .and_then(|name| self.evolutions.get(&name))
                .into_iter()
                .flatten()
                .copied()
                .filter(|p| stages.contains(&p.stage))
                .collect();
            let Some(&next) = pick(rng, &candidates) else {
                continue;
            };
            line.push(next);
            base = next;
        }
        line
    }
}

/// 入れる基本エネルギー。ワザのコストのタイプ（【無】を除く）、無ければポケモンのタイプ、
/// それも無ければ無作為に 1 つ。
pub(crate) fn energy_ids(
    rng: &mut ChaCha8Rng,
    energies: &[(EnergyType, CardId)],
    pokemon: &[&Pokemon],
) -> Vec<CardId> {
    let costs = pokemon
        .iter()
        .flat_map(|p| p.attacks.iter().flat_map(|a| a.cost.iter().copied()));
    let mut ids = Vec::new();
    let types_of = |p: &&Pokemon| [Some(p.pokemon_type), p.second_type];
    let printed = pokemon.iter().flat_map(types_of).flatten();
    for t in costs.chain(printed) {
        if let Some(&(_, id)) = energies.iter().find(|(e, _)| *e == t)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        let all: Vec<CardId> = energies.iter().map(|&(_, id)| id).collect();
        ids.extend(pick(rng, &all));
    }
    ids
}

pub(crate) fn pick<'a, T>(rng: &mut ChaCha8Rng, items: &'a [T]) -> Option<&'a T> {
    let len = u64::try_from(items.len()).ok().filter(|&len| len > 0)?;
    items.get(usize::try_from(rng.next_u64() % len).ok()?)
}

fn has_text(pokemon: &Pokemon) -> bool {
    !pokemon.abilities.is_empty() || pokemon.attacks.iter().any(|a| !a.text.trim().is_empty())
}

fn has_times_attack(pokemon: &Pokemon) -> bool {
    pokemon
        .attacks
        .iter()
        .any(|a| a.damage.and_then(|d| d.mark) == Some(DamageMark::Times))
}

#[cfg(test)]
mod tests {
    use rand_chacha::rand_core::SeedableRng;

    use super::*;
    use crate::testing::{all_ids, db_with_one_per_deck_cards, sample_db};

    #[test]
    fn decks_have_60_allowed_cards_and_a_basic() {
        let db = sample_db();
        let mut allowed = all_ids(&db);
        allowed.remove(&CardId(4));
        let pool = DeckPool::new(&db, &allowed).unwrap();
        for seed in 0..50 {
            let deck = pool.build(&mut ChaCha8Rng::from_seed([seed; 32]));
            assert_eq!(deck.len(), DECK_SIZE);
            assert!(deck.iter().all(|id| allowed.contains(id)));
            assert!(deck.iter().any(|&id| matches!(
                db.get(id),
                Some(CardData::Pokemon(p)) if p.stage == Stage::Basic
            )));
            let mut names: BTreeMap<NameId, usize> = BTreeMap::new();
            for id in &deck {
                if let Some(CardData::Pokemon(_)) = db.get(*id) {
                    *names.entry(db.name_id(*id).unwrap()).or_default() += 1;
                }
            }
            assert!(
                names
                    .values()
                    .all(|&n| n <= ptcg_cards::MAX_COPIES_PER_NAME)
            );
        }
    }

    /// かがやくポケモンは、合わせて 1 枚まで入れる。
    #[test]
    fn one_per_deck_pokemon_are_added_once() {
        let db = db_with_one_per_deck_cards();
        let pool = DeckPool::new(&db, &all_ids(&db)).unwrap();
        let mut seen = false;
        for seed in 0..50 {
            let deck = pool.build(&mut ChaCha8Rng::from_seed([seed; 32]));
            db.check_deck(&deck).unwrap();
            seen |= deck.contains(&CardId(12));
        }
        assert!(seen);
    }

    #[test]
    fn deck_files_are_checked_against_the_rules_and_the_map() {
        let db = sample_db();
        let dir = std::env::temp_dir().join(format!("diff-harness-deck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deck.txt");
        std::fs::write(&path, "# コメント\n4 1\n4 5\n52 101 # 炎\n").unwrap();
        let deck = read_deck(&db, &all_ids(&db), &path).unwrap();
        assert_eq!(deck.len(), DECK_SIZE);
        assert_eq!(
            deck[..5],
            [CardId(1); 4]
                .into_iter()
                .chain([CardId(5)])
                .collect::<Vec<_>>()
        );
        let mut allowed = all_ids(&db);
        allowed.remove(&CardId(5));
        let error = read_deck(&db, &allowed, &path).unwrap_err().to_string();
        assert!(error.contains("対応表"), "{error}");
        std::fs::write(&path, "5 1\n55 101\n").unwrap();
        assert!(read_deck(&db, &all_ids(&db), &path).is_err());
        std::fs::write(&path, "4 x\n").unwrap();
        assert!(read_deck(&db, &all_ids(&db), &path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn pool_without_allowed_basic_is_rejected() {
        let db = sample_db();
        let allowed: BTreeSet<CardId> = [CardId(101)].into();
        assert!(DeckPool::new(&db, &allowed).is_err());
    }
}
