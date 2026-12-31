//! 対応表のカードのうち、使えるもの全部から組むデッキ（#177）。
//!
//! 狙うポケモンを一様に選び、その進化前をたねまでそろえる。進化の系統がそろわない（進化前が
//! 対応表に無いか、未対応の）ポケモンは、デッキに入れず一覧で知らせる。

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use ptcg_cards::{CardData, CardDb, EnergyType, Pokemon, Stage, Trainer};
use ptcg_engine::{CardCatalog, CardId, CardTag, NameId};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::Rng;

use crate::deck::{DECK_SIZE, energy_ids, pick};

/// 狙うポケモンの数。
const MIN_TARGETS: u64 = 2;
const MAX_TARGETS: u64 = 3;
/// 系統のポケモンを、1 種類につき入れる枚数。たねは多めにして、準備と進化をしやすくする。
const BASIC_COPIES: usize = 4;
const EVOLUTION_COPIES: usize = 3;
/// トレーナーズを、1 種類につき入れる枚数。
const TRAINER_COPIES: usize = 3;
/// 効果文の「」の中のまとまりと、そのタグ。[`CardPool::build_for`] が、まとまりのポケモンを入れるのに使う。
const GROUPS: [(&str, CardTag); 13] = [
    ("「いちげき」", CardTag::SingleStrike),
    ("「れんげき」", CardTag::RapidStrike),
    ("「フュージョン」", CardTag::FusionStrike),
    ("「テラスタル」", CardTag::Terastal),
    ("「古代」", CardTag::Ancient),
    ("「未来」", CardTag::Future),
    ("「ポケモンV」", CardTag::V),
    ("「ポケモンVMAX」", CardTag::VMax),
    ("「ポケモンVSTAR」", CardTag::VStar),
    ("「ポケモンVSTAR・VMAX」", CardTag::VMax),
    ("「ポケモンVSTAR・VMAX」", CardTag::VStar),
    ("「ポケモンex」", CardTag::Ex),
    ("「メガシンカex」", CardTag::MegaEx),
];
/// カードを決めて組むデッキに、無作為なトレーナーズの前に入れる枚数の下限。
const MIN_FOR_CARD: usize = 20;
/// デッキに入れるエネルギーの枚数。残りはトレーナーズで埋める。
const ENERGIES: usize = 19;
/// エネルギーのうち、特殊エネルギーの種類の数と、1 種類につき入れる枚数。
const SPECIAL_ENERGY_KINDS: usize = 2;
const SPECIAL_ENERGY_COPIES: usize = 4;

/// デッキに使えるカード。
pub(crate) struct CardPool<'a> {
    db: &'a CardDb,
    /// 系統がそろうポケモン。カード ID の昇順。
    pokemon: Vec<&'a Pokemon>,
    /// `pokemon` を名前で引く表。進化前を選ぶのに使う。
    by_name: BTreeMap<NameId, Vec<&'a Pokemon>>,
    /// 化石を名前で引く表。そこから進化するポケモンの系統に入れる。
    fossils: BTreeMap<NameId, Vec<CardId>>,
    trainers: Vec<&'a Trainer>,
    /// タイプごとの基本エネルギー。タイプごとに 1 つ。
    energies: Vec<(EnergyType, CardId)>,
    special_energies: Vec<CardId>,
    /// 使えるが、系統がそろわないポケモン。
    without_line: Vec<&'a Pokemon>,
}

impl<'a> CardPool<'a> {
    /// `db` のうち `allowed` にあり、効果がすべて書いてあるカードを集める。
    ///
    /// # Errors
    ///
    /// 使えるたねポケモン、トレーナーズ、基本エネルギーのどれかが無いとき。
    pub(crate) fn new(db: &'a CardDb, allowed: &BTreeSet<CardId>) -> Result<Self> {
        let mut candidates: Vec<&Pokemon> = Vec::new();
        let mut trainers = Vec::new();
        let mut energies: Vec<(EnergyType, CardId)> = Vec::new();
        let mut special_energies = Vec::new();
        let usable = |card: &&CardData| allowed.contains(&card.id()) && db.is_supported(card.id());
        for card in db.cards().iter().filter(usable) {
            match card {
                CardData::Pokemon(pokemon) => candidates.push(pokemon),
                CardData::Trainer(trainer) => trainers.push(trainer),
                CardData::SpecialEnergy(energy) => special_energies.push(energy.id),
                CardData::BasicEnergy(energy) => {
                    if !energies.iter().any(|(t, _)| *t == energy.energy_type) {
                        energies.push((energy.energy_type, energy.id));
                    }
                }
            }
        }
        let mut fossils: BTreeMap<NameId, Vec<CardId>> = BTreeMap::new();
        for trainer in trainers
            .iter()
            .filter(|trainer: &&&Trainer| trainer.fossil.is_some())
        {
            if let Some(name) = db.name_id(trainer.id) {
                fossils.entry(name).or_default().push(trainer.id);
            }
        }
        let mut by_name: BTreeMap<NameId, Vec<&Pokemon>> = BTreeMap::new();
        let mut without_line = Vec::new();
        // 進化前が先に決まるように、進化段階の順に見る。
        let first = [Stage::Basic, Stage::Restored, Stage::VUnion];
        for stage in first.into_iter().chain(Stage::EVOLVED) {
            for &pokemon in candidates.iter().filter(|p| p.stage == stage) {
                let has_line = match db.evolves_from(pokemon.id) {
                    None => first.contains(&stage),
                    Some(from) => by_name.contains_key(&from) || fossils.contains_key(&from),
                };
                match db.name_id(pokemon.id) {
                    Some(name) if has_line => by_name.entry(name).or_default().push(pokemon),
                    Some(_) | None => without_line.push(pokemon),
                }
            }
        }
        let mut pokemon: Vec<&Pokemon> = by_name.values().flatten().copied().collect();
        pokemon.sort_by_key(|p| p.id);
        if pokemon.is_empty() || trainers.is_empty() || energies.is_empty() {
            bail!("使えるポケモン、トレーナーズ、基本エネルギーのどれかが無い");
        }
        Ok(Self {
            db,
            pokemon,
            by_name,
            fossils,
            trainers,
            energies,
            special_energies,
            without_line,
        })
    }

    /// デッキに入りうるカード。
    pub(crate) fn cards(&self) -> impl Iterator<Item = CardId> {
        let pokemon = self.pokemon.iter().map(|p| p.id);
        let trainers = self.trainers.iter().map(|t| t.id);
        pokemon
            .chain(trainers)
            .chain(self.energies.iter().map(|&(_, id)| id))
            .chain(self.special_energies.iter().copied())
    }

    /// 使えるが、進化の系統がそろわないのでデッキに入れないポケモン。
    pub(crate) fn without_line(&self) -> &[&'a Pokemon] {
        &self.without_line
    }

    /// 60 枚のデッキを組む。同じ乱数の状態からは同じデッキになる。
    pub(crate) fn build(&self, rng: &mut ChaCha8Rng) -> Vec<CardId> {
        let mut deck = DeckBuilder {
            db: self.db,
            cards: Vec::with_capacity(DECK_SIZE),
        };
        let mut chosen: Vec<&Pokemon> = Vec::new();
        let targets = MIN_TARGETS + rng.next_u64() % (MAX_TARGETS - MIN_TARGETS + 1);
        let mut added = 0;
        // 化石は対戦の準備で出せないので、たねポケモンが入るまで続ける。
        while added < targets || !chosen.iter().any(|p| self.can_start(p)) {
            added += 1;
            let Some(&target) = pick(rng, &self.pokemon) else {
                break;
            };
            let line = self.line(rng, target);
            let from = line.first().and_then(|p| self.db.evolves_from(p.id));
            let fossils = from.and_then(|from| self.fossils.get(&from));
            if let Some(&fossil) = fossils.and_then(|fossils| pick(rng, fossils)) {
                deck.add(fossil, BASIC_COPIES);
            }
            for pokemon in line {
                let copies = if pokemon.stage == Stage::Basic {
                    BASIC_COPIES
                } else {
                    EVOLUTION_COPIES
                };
                deck.add_pokemon(pokemon, copies);
                chosen.push(pokemon);
            }
        }
        // ACE SPEC の特殊エネルギーも入るよう、トレーナーズより先に選ぶ。
        let special = self.add_special_energies(rng, &mut deck);
        self.add_trainers(rng, &mut deck, ENERGIES.saturating_sub(special));
        let mut cards = deck.cards;
        let mut energies = energy_ids(rng, &self.energies, &chosen);
        for id in self.energies_in_texts(&chosen) {
            if !energies.contains(&id) {
                energies.push(id);
            }
        }
        let missing = DECK_SIZE.saturating_sub(cards.len());
        cards.extend(energies.iter().cycle().take(missing));
        cards
    }

    /// `card` を使うための 60 枚のデッキ。`card` とその進化前のほかに、効果文に名前が出てくるカードを入れ、
    /// 残りは無作為に選ぶ。
    pub(crate) fn build_for(&self, rng: &mut ChaCha8Rng, card: CardId) -> Vec<CardId> {
        let mut deck = DeckBuilder {
            db: self.db,
            cards: Vec::with_capacity(DECK_SIZE),
        };
        let mut chosen: Vec<&Pokemon> = Vec::new();
        let is_card = |p: &&&Pokemon| p.id == card;
        if let Some(&target) = self.pokemon.iter().find(is_card) {
            self.add_line(rng, &mut deck, &mut chosen, target);
        } else if let Some(partner) = self.stadium_partner(card) {
            // 名前が同じなので、合わせて 4 枚まで
            deck.add(card, BASIC_COPIES / 2);
            deck.add(partner, BASIC_COPIES / 2);
        } else {
            deck.add(card, BASIC_COPIES);
        }
        let texts = texts_of(self.db, card);
        if texts.iter().any(|text| text.contains("特殊エネルギー")) {
            self.add_special_energies(rng, &mut deck);
        }
        let named = self.named_in_texts(rng, card);
        for &id in &named {
            if let Some(&pokemon) = self.pokemon.iter().find(|p| p.id == id) {
                self.add_line(rng, &mut deck, &mut chosen, pokemon);
            } else {
                deck.add(id, TRAINER_COPIES);
            }
        }
        for (label, tag) in GROUPS {
            if texts.iter().any(|text| text.contains(label)) {
                let group: Vec<&Pokemon> = self
                    .pokemon
                    .iter()
                    .copied()
                    .filter(|p| p.tags.contains(tag))
                    .collect();
                if let Some(&pokemon) = pick(rng, &group) {
                    self.add_line(rng, &mut deck, &mut chosen, pokemon);
                }
            }
        }
        while deck.cards.len() < MIN_FOR_CARD || !chosen.iter().any(|p| self.can_start(p)) {
            let Some(&pokemon) = pick(rng, &self.pokemon) else {
                break;
            };
            self.add_line(rng, &mut deck, &mut chosen, pokemon);
        }
        deck.cards.truncate(DECK_SIZE - ENERGIES);
        self.add_trainers(rng, &mut deck, ENERGIES);
        let mut cards = deck.cards;
        let mut energies = energy_ids(rng, &self.energies, &chosen);
        energies.extend(self.energies_in(&texts));
        // 「このカードに書かれているワザ」のコスト
        if let Some(CardData::Trainer(trainer)) = self.db.get(card) {
            let costs: Vec<EnergyType> = trainer
                .attacks
                .iter()
                .flat_map(|a| a.cost.clone())
                .collect();
            let costly = self.energies.iter().filter(|(t, _)| costs.contains(t));
            energies.extend(costly.map(|&(_, id)| id));
        }
        let missing = DECK_SIZE.saturating_sub(cards.len());
        cards.extend(energies.iter().cycle().take(missing));
        cards
    }

    /// 対戦の準備でバトル場に出せるたねポケモンか。ほかのポケモンと入れ替えてしか出せないものを除く。
    fn can_start(&self, pokemon: &Pokemon) -> bool {
        let mut abilities = self.db.abilities(pokemon.id).iter();
        pokemon.stage == Stage::Basic && !abilities.any(|a| a.enters_only_by_replacing)
    }

    fn stadium_partner(&self, card: CardId) -> Option<CardId> {
        let Some(CardData::Trainer(trainer)) = self.db.get(card) else {
            return None;
        };
        trainer.stadium_partner
    }

    fn add_line(
        &self,
        rng: &mut ChaCha8Rng,
        deck: &mut DeckBuilder<'_>,
        chosen: &mut Vec<&'a Pokemon>,
        target: &'a Pokemon,
    ) {
        let line = self.line(rng, target);
        let from = line.first().and_then(|p| self.db.evolves_from(p.id));
        let fossils = from.and_then(|from| self.fossils.get(&from));
        if let Some(&fossil) = fossils.and_then(|fossils| pick(rng, fossils)) {
            deck.add(fossil, BASIC_COPIES);
        }
        if let Some(first) = line.first().filter(|p| p.stage == Stage::Restored) {
            // 復元ポケモンは、名前を書いたグッズ（化石）の効果で場に出す
            let quoted = format!("「{}」", first.name);
            let fossils: Vec<&&Trainer> = (self.trainers.iter())
                .filter(|t| t.text.contains(&quoted))
                .collect();
            if let Some(fossil) = pick(rng, &fossils) {
                deck.add(fossil.id, BASIC_COPIES);
            }
        }
        for pokemon in line {
            deck.add_pokemon(pokemon, BASIC_COPIES);
            chosen.push(pokemon);
        }
    }

    /// `card` の効果文の「」の中の名前のカード。名前ごとに 1 種類。
    fn named_in_texts(&self, rng: &mut ChaCha8Rng, card: CardId) -> Vec<CardId> {
        let texts = texts_of(self.db, card);
        let names: BTreeSet<&str> = texts
            .iter()
            .flat_map(|text| text.split('「').skip(1))
            .filter_map(|rest| rest.split_once('」').map(|(name, _)| name))
            // 「クワガノン（GXをふくむ）」
            .map(|name| name.split_once('（').map_or(name, |(name, _)| name))
            .collect();
        let mut found = Vec::new();
        for name in names {
            let has_name = |id: &CardId| {
                let other = self.db.get(*id);
                *id != card && other.is_some_and(|other| other.name() == name)
            };
            let ids: Vec<CardId> = self.cards().filter(has_name).collect();
            let is_basic_energy =
                |id: &&CardId| matches!(self.db.get(**id), Some(CardData::BasicEnergy(_)));
            found.extend(pick(rng, &ids).filter(|id| !is_basic_energy(id)));
        }
        found
    }

    /// `pokemon` の特性とワザの効果文に出てくる基本エネルギー。コストに無いタイプを条件にする効果
    /// （「悪エネルギーがついているなら」）を働かせるために入れる。
    fn energies_in_texts(&self, pokemon: &[&Pokemon]) -> Vec<CardId> {
        let texts = pokemon.iter().flat_map(|p| texts_of(self.db, p.id));
        self.energies_in(&texts.collect::<Vec<_>>())
    }

    /// 効果文 `texts` に出てくる基本エネルギー。
    fn energies_in(&self, texts: &[&str]) -> Vec<CardId> {
        let mut ids = Vec::new();
        for card in self.db.cards() {
            let CardData::BasicEnergy(energy) = card else {
                continue;
            };
            // 「基本炎エネルギー」の「炎エネルギー」
            let name = energy.name.strip_prefix("基本").unwrap_or(&energy.name);
            if self.energies.iter().any(|&(_, id)| id == energy.id)
                && texts.iter().any(|text| text.contains(name))
            {
                ids.push(energy.id);
            }
        }
        ids
    }

    /// たねから `target` までの系統。進化前は、同じ名前の使えるカードから 1 つずつ選ぶ。
    fn line(&self, rng: &mut ChaCha8Rng, target: &'a Pokemon) -> Vec<&'a Pokemon> {
        let mut line = vec![target];
        let mut top = target;
        while let Some(&base) = self
            .db
            .evolves_from(top.id)
            .and_then(|from| self.by_name.get(&from))
            .and_then(|bases| pick(rng, bases))
        {
            line.push(base);
            top = base;
        }
        line.reverse();
        line
    }

    /// 無作為な特殊エネルギーを足す。使えるものが無ければ、乱数を進めない。足した枚数を返す。
    fn add_special_energies(&self, rng: &mut ChaCha8Rng, deck: &mut DeckBuilder<'_>) -> usize {
        let before = deck.cards.len();
        for _ in 0..SPECIAL_ENERGY_KINDS {
            if let Some(&id) = pick(rng, &self.special_energies) {
                deck.add(id, SPECIAL_ENERGY_COPIES);
            }
        }
        deck.cards.len() - before
    }

    /// 基本エネルギーの分 `energies` を残して、無作為な順のトレーナーズで埋める。
    fn add_trainers(&self, rng: &mut ChaCha8Rng, deck: &mut DeckBuilder<'_>, energies: usize) {
        let mut rest = self.trainers.clone();
        while deck.cards.len() < DECK_SIZE - energies && !rest.is_empty() {
            let at = usize::try_from(rng.next_u64() % u64::try_from(rest.len()).unwrap_or(1));
            let trainer = rest.swap_remove(at.unwrap_or(0));
            let room = (DECK_SIZE - energies).saturating_sub(deck.cards.len());
            deck.add(trainer.id, TRAINER_COPIES.min(room));
        }
    }
}

/// カードの、特性、ワザ、トレーナーズ、特殊エネルギーの効果文。
fn texts_of(db: &CardDb, id: CardId) -> Vec<&str> {
    match db.get(id) {
        Some(CardData::Pokemon(pokemon)) => {
            let abilities = pokemon.abilities.iter().map(|a| a.text.as_str());
            let attacks = pokemon.attacks.iter().map(|a| a.text.as_str());
            abilities.chain(attacks).collect()
        }
        Some(CardData::Trainer(trainer)) => {
            let attacks = trainer.attacks.iter().map(|a| a.text.as_str());
            attacks.chain([trainer.text.as_str()]).collect()
        }
        Some(CardData::SpecialEnergy(energy)) => vec![&energy.text],
        Some(CardData::BasicEnergy(_)) | None => Vec::new(),
    }
}

/// 組んでいる途中のデッキ。
struct DeckBuilder<'a> {
    db: &'a CardDb,
    cards: Vec<CardId>,
}

impl DeckBuilder<'_> {
    /// `card` を、デッキの枚数の決まりを守って `count` 枚まで足す。
    fn add(&mut self, card: CardId, count: usize) {
        let count = count.min(self.db.copies_left(&self.cards, card).unwrap_or(0));
        self.cards.extend(std::iter::repeat_n(card, count));
    }

    /// `pokemon` を `count` 枚まで足す。組み合わせて 1 匹になるカードは、すべての種類を 1 枚ずつ足す。
    fn add_pokemon(&mut self, pokemon: &Pokemon, count: usize) {
        if pokemon.union_parts.is_empty() {
            self.add(pokemon.id, count);
        }
        for &part in &pokemon.union_parts {
            self.add(part, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use rand_chacha::rand_core::SeedableRng;

    use super::*;
    use crate::testing::{all_ids, db_with_one_per_deck_cards, sample_db};

    fn deck(pool: &CardPool<'_>, seed: u8) -> Vec<CardId> {
        pool.build(&mut ChaCha8Rng::from_seed([seed; 32]))
    }

    /// どのデッキも決まりに合い、入ったポケモンの進化前がそろい、使えるカードがすべて出てくる。
    #[test]
    fn decks_are_legal_with_complete_lines_and_cover_every_card() {
        let db = sample_db();
        let pool = CardPool::new(&db, &all_ids(&db)).unwrap();
        let mut seen = BTreeSet::new();
        for seed in 0..100 {
            let deck = deck(&pool, seed);
            db.check_deck(&deck).unwrap();
            for &id in &deck {
                assert!(
                    db.evolves_from(id).is_none()
                        || deck.iter().any(|&base| db.can_evolve_from(id, base)),
                    "{id:?} の進化前が無い"
                );
            }
            seen.extend(deck);
        }
        assert_eq!(seen, pool.cards().collect());
        assert!(pool.without_line().is_empty());
    }

    /// かがやくポケモンと、特殊エネルギーも合わせた ACE SPEC は、それぞれ 1 枚まで入れる。
    #[test]
    fn one_per_deck_cards_are_added_once() {
        let db = db_with_one_per_deck_cards();
        let pool = CardPool::new(&db, &all_ids(&db)).unwrap();
        let mut seen = BTreeSet::new();
        for seed in 0..50 {
            let deck = deck(&pool, seed);
            db.check_deck(&deck).unwrap();
            seen.extend(deck);
        }
        for id in [12, 13, 205, 301, 302].map(CardId) {
            assert!(seen.contains(&id), "{id:?}");
        }
    }

    /// ワザのコストのタイプのエネルギーを入れる。
    #[test]
    fn energies_match_the_attack_costs() {
        let db = sample_db();
        let water = [
            CardId(5),
            CardId(101),
            CardId(102),
            CardId(201),
            CardId(202),
        ];
        let pool = CardPool::new(&db, &water.into()).unwrap();
        let deck = deck(&pool, 1);
        assert!(deck.contains(&CardId(102)));
        assert!(!deck.contains(&CardId(101)));
    }

    /// 効果文にだけ出てくるタイプのエネルギーも入れる。
    #[test]
    fn energies_named_in_the_texts_are_added() {
        let db = sample_db();
        let allowed = [11, 101, 102, 201].map(CardId);
        let pool = CardPool::new(&db, &allowed.into()).unwrap();
        let deck = deck(&pool, 1);
        assert!(deck.contains(&CardId(101)), "コストの炎");
        assert!(deck.contains(&CardId(102)), "効果文の水");
    }

    /// 進化前が対応表に無いポケモンと、その進化先は、デッキに入れずに知らせる。
    #[test]
    fn pokemon_without_a_complete_line_are_reported() {
        let db = sample_db();
        let mut allowed = all_ids(&db);
        allowed.remove(&CardId(3));
        let pool = CardPool::new(&db, &allowed).unwrap();
        let missing: Vec<CardId> = pool.without_line().iter().map(|p| p.id).collect();
        assert_eq!(missing, [CardId(4)]);
        assert!((0..50).all(|seed| !deck(&pool, seed).contains(&CardId(4))));
    }

    /// 効果を書いていないカードは使わない。
    #[test]
    fn unsupported_cards_are_left_out() {
        let db = sample_db();
        assert!(!db.is_supported(CardId(10)));
        let pool = CardPool::new(&db, &all_ids(&db)).unwrap();
        assert!(pool.cards().all(|id| id != CardId(10)));
        assert!(pool.without_line().iter().all(|p| p.id != CardId(10)));
    }

    #[test]
    fn the_same_seed_gives_the_same_deck() {
        let db = sample_db();
        let pool = CardPool::new(&db, &all_ids(&db)).unwrap();
        assert_eq!(deck(&pool, 3), deck(&pool, 3));
    }
}
