//! カードのデータベース。基本データを読み込み、確かめてから ID で引けるようにする。
//!
//! 起動時に一度だけ作り、`Arc` で対戦や探索のスレッドに共有する（docs/design.md 3 章）。
//! 効果文には効果の登録を当て、ワザ・特性・トレーナーズの定義も持つ（docs/design-cards.md 4〜5 章）。

mod coverage;
mod deck;
mod effects;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;

use ptcg_engine::{
    Ability, Attack, AttackDef, AttackIndex, AttackRef, CardCatalog, CardId, CardKind, CardName,
    CardTag, CardTags, Cond, DefId, Evolutions, Hp, NameId, NamePartId, NamedPokemon, OwnerId,
    Passive, PokemonStats, PokemonTypes, PrizeCount, RareTraits, Skill, SkillNameId,
    SpecialEnergyDef, Stage, TrainerKind, Trigger, UseEffect, UseFrom,
};
use serde::Deserialize;

use crate::cabt;
use crate::data::{
    BasicEnergy, CardData, CardDataFile, FORMAT_VERSION, Pokemon, SpecialEnergy, Trainer,
};
use crate::name_part::NameParts;
use crate::owner::owner_of;
use crate::registry::{Registry, RegistryError};
use crate::skill_name::{Skills, skill_name_id};
use effects::CardEffects;

pub use coverage::{Coverage, MissingText, ReplacementForm, TextCount};
pub use deck::{DECK_SIZE, DeckError, DeckProblem, MAX_COPIES_PER_NAME};
pub use effects::{EffectError, EffectSource};
pub use ptcg_engine::EffectSlot;

/// 確かめ終えた、変化しないカードの定義の集まり。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardDb {
    /// ID の昇順で、重複は無い。
    cards: Vec<CardData>,
    /// ID から `cards` の位置を引く表。極端に大きい ID があって表が大きくなりすぎるなら `None` で、二分探索する。
    positions: Option<Positions>,
    /// `cards` と同じ並びの、名前の ID など。
    groups: Vec<Groups>,
    /// `cards` と同じ並びの、効果の登録から作った定義。
    effects: Vec<CardEffects>,
    /// 1 進化ポケモンの名前ごとの、進化元の名前。1 進化をとばす進化に使う。
    stage1_bases: BTreeMap<NameId, BTreeSet<NameId>>,
    /// 進化元の名前ごとの、そこから進化するカードについて分かること。
    evolutions: BTreeMap<NameId, Evolutions>,
    /// ポケモンの名前ごとの、名前だけから分かること。
    pokemon_names: BTreeMap<NameId, PokemonName>,
}

/// 同じ名前のポケモンの、いちばん小さい ID と、カードに書かれている HP（小さい順）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct PokemonName {
    name: CardName,
    hps: Vec<Hp>,
}

/// 1 枚のカードが属する、同じ名前と同じ定義のまとまり。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Groups {
    name: NameId,
    def: DefId,
    /// 進化元の名前。進化するポケモンでなければ `None`。
    evolves_from: Option<NameId>,
    /// ポケモンの持ち主。
    owner: Option<OwnerId>,
    /// 名前につく言葉。
    name_parts: NameParts,
    /// 進化元の名前につく言葉。
    evolves_from_parts: NameParts,
    /// 書かれているワザと特性のうち、効果文が名前で指すもの。
    skills: Skills,
}

/// ID から位置を引く表。定義は対戦の中で何度も引くので、大きな `CardData` をまたいで探さずに済ませる。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Positions {
    /// 最も小さい ID。
    first: CardId,
    /// `first` からの差ごとの位置。カードの無い ID は `None`。
    table: Vec<Option<u32>>,
}

impl Positions {
    /// カードが少なくても表を作る大きさ。今の ID は 12 万より小さいので、どの一覧でも表になる。大きさは 2 MB まで。
    const ALWAYS_ALLOWED_SLOTS: usize = 1 << 18;
    /// それより大きい表の、カード 1 枚あたりの上限。
    const MAX_SLOTS_PER_CARD: usize = 16;

    /// `cards` は ID の昇順。
    fn new(cards: &[CardData]) -> Option<Self> {
        let first = cards.first()?.id();
        let slot = |id: CardId| usize::try_from(id.0.checked_sub(first.0)?).ok();
        let len = slot(cards.last()?.id())?.checked_add(1)?;
        let by_cards = cards.len().saturating_mul(Self::MAX_SLOTS_PER_CARD);
        if len > by_cards.max(Self::ALWAYS_ALLOWED_SLOTS) {
            return None;
        }
        let mut table = vec![None; len];
        for (position, card) in (0..).zip(cards) {
            *table.get_mut(slot(card.id())?)? = Some(position);
        }
        Some(Self { first, table })
    }

    fn get(&self, id: CardId) -> Option<usize> {
        let slot = usize::try_from(id.0.checked_sub(self.first.0)?).ok()?;
        usize::try_from((*self.table.get(slot)?)?).ok()
    }
}

impl CardDb {
    /// carddata が書いた JSON から作る。
    ///
    /// # Errors
    ///
    /// JSON の形が違うときと、[`CardDb::new`] と同じとき。
    pub fn from_json(json: &str) -> Result<Self, CardDbError> {
        Self::new(parse(json)?)
    }

    /// [`CardDb::from_json`] と同じで、効果の登録を当てない。登録を生成し直すツールが、古い登録に
    /// 左右されずに基本データを読むのに使う。
    ///
    /// # Errors
    ///
    /// [`CardDb::from_json`] と同じとき。
    pub fn from_json_without_effects(json: &str) -> Result<Self, CardDbError> {
        let registry = Registry::empty().map_err(CardDbError::Registry)?;
        Self::with_registry(parse(json)?, &registry)
    }

    /// 基本データを確かめ、このクレートに書いた効果の登録を当てて作る（docs/design-cards.md 5 章）。
    ///
    /// # Errors
    ///
    /// 形の版が読めないもの、カード ID の重複、HP かとられるサイドの枚数が 0 のポケモン、
    /// 進化段階と進化元の食い違い、
    /// 進化元の名前のポケモンが無いとき、カードの種類に付かないタグがあるとき、名前か定義の種類が `u32` に収まらないとき。
    /// 効果の登録の誤り（鍵の重複、型の書き誤り、1 つの効果文が複数の登録に当てはまる、
    /// 登録とダメージの表記やトレーナーズの種類が合わない）。
    /// 見つけた最初の 1 つを返す。
    pub fn new(file: CardDataFile) -> Result<Self, CardDbError> {
        Self::with_registry(file, &Registry::builtin().map_err(CardDbError::Registry)?)
    }

    pub(crate) fn with_registry(
        file: CardDataFile,
        registry: &Registry,
    ) -> Result<Self, CardDbError> {
        if file.v != FORMAT_VERSION {
            return Err(CardDbError::UnsupportedVersion(file.v));
        }
        let mut cards = file.cards;
        cards.shrink_to_fit();
        cards.sort_by_key(CardData::id);
        if let Some(id) = first_duplicate(&cards) {
            return Err(CardDbError::DuplicateCardId(id));
        }
        check_tags(&cards)?;
        check_pokemon(&cards)?;
        check_stadium_partners(&cards)?;
        check_union_parts(&cards)?;
        let groups = group(&cards)?;
        let effects = effects::resolve(&cards, registry)?;
        let stage1_bases = stage1_bases(&cards, &groups);
        let evolutions = evolutions(&cards, &groups);
        let pokemon_names = pokemon_names(&cards, &groups);
        Ok(Self {
            positions: Positions::new(&cards),
            cards,
            groups,
            effects,
            stage1_bases,
            evolutions,
            pokemon_names,
        })
    }

    /// ID のカードの、効果を書いていない効果文の位置。無いカードは `None`。
    #[must_use]
    pub fn missing_effects(&self, id: CardId) -> Option<&[EffectSlot]> {
        Some(&self.card_effects(id)?.missing)
    }

    /// ID のカードの効果文ごとに当てた登録。ワザ、特性、トレーナーズの順。無いカードは `None`。
    #[must_use]
    pub fn effect_sources(&self, id: CardId) -> Option<&[(EffectSlot, EffectSource)]> {
        Some(&self.card_effects(id)?.sources)
    }

    /// ID のトレーナーズの、登録から作った定義。トレーナーズでないか、未対応なら `None`。
    #[must_use]
    pub fn trainer_text(&self, id: CardId) -> Option<&crate::registry::TrainerText> {
        self.card_effects(id)?.trainer.as_ref()
    }

    /// ID のカードの効果がすべて書いてあるか。無いカードは `false`。
    #[must_use]
    pub fn is_supported(&self, id: CardId) -> bool {
        self.missing_effects(id).is_some_and(<[_]>::is_empty)
    }

    /// ID のカード。無ければ `None`。
    #[must_use]
    pub fn get(&self, id: CardId) -> Option<&CardData> {
        self.cards.get(self.index(id)?)
    }

    /// ID のカードの名前の ID。無ければ `None`。
    #[must_use]
    pub fn name_id(&self, id: CardId) -> Option<NameId> {
        Some(self.groups(id)?.name)
    }

    /// ID のカードの、名前と効果が同じカードの ID。無ければ `None`。
    #[must_use]
    pub fn def_id(&self, id: CardId) -> Option<DefId> {
        Some(self.groups(id)?.def)
    }

    /// ID のポケモンの進化元の名前の ID。進化するポケモンでないか、無ければ `None`。
    #[must_use]
    pub fn evolves_from(&self, id: CardId) -> Option<NameId> {
        self.groups(id)?.evolves_from
    }

    /// `id` のスタジアムと組み合わせて、1 枚のスタジアムとして場に出すカード。1 枚で出せるか、無ければ `None`。
    ///
    /// 2 枚のうち、ID の小さい方が公式のカード ID。
    #[must_use]
    pub fn stadium_partner(&self, id: CardId) -> Option<CardId> {
        match self.get(id)? {
            CardData::Trainer(t) => t.stadium_partner,
            CardData::Pokemon(_) | CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => None,
        }
    }

    /// `id` のカードが、組み合わせて 1 匹のポケモンになるなら、同じ刷りのすべての種類。はじめの 1 枚が公式のカード ID で、
    /// 場のポケモンを表す。1 枚で 1 匹になるか、無ければ空。
    #[must_use]
    pub fn union_parts(&self, id: CardId) -> &[CardId] {
        let pokemon = self.get(id).and_then(pokemon_of);
        pokemon.map_or(&[], |p| p.union_parts.as_slice())
    }

    /// すべてのカード。ID の昇順。
    #[must_use]
    pub fn cards(&self) -> &[CardData] {
        &self.cards
    }

    /// `evolution` を `base` に重ねて進化できるか。どちらかがポケモンでなければ `false`。
    ///
    /// 進化元の名前の ID と `base` の名前の ID を比べるので、別のエキスパンションの同じ名前の
    /// ポケモンからも進化できる。
    #[must_use]
    pub fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
        if self.stage_in_play(base).is_none() {
            return false;
        }
        match (self.evolves_from(evolution), self.name_id(base)) {
            (Some(from), Some(name)) => from == name,
            _ => false,
        }
    }

    /// 2 進化 `evolution` を、たねポケモン `base` に重ねて、1 進化をとばして進化できるか。
    /// `evolution` の進化元の名前の 1 進化ポケモンのどれかが、`base` の名前から進化すれば
    /// できる。どちらかが、その進化段階のポケモンでなければ `false`。
    #[must_use]
    pub fn can_evolve_skipping_stage1(&self, evolution: CardId, base: CardId) -> bool {
        let evolves = self.pokemon(evolution).map(|p| p.stage) == Some(Stage::Stage2);
        if !evolves || self.stage_in_play(base) != Some(Stage::Basic) {
            return false;
        }
        match (self.evolves_from(evolution), self.name_id(base)) {
            (Some(stage1), Some(name)) => self
                .stage1_bases
                .get(&stage1)
                .is_some_and(|bases| bases.contains(&name)),
            _ => false,
        }
    }

    /// ID のカードの、[`CardDb::cards`] の中の位置。無ければ `None`。
    #[must_use]
    pub fn index(&self, id: CardId) -> Option<usize> {
        match &self.positions {
            Some(positions) => positions.get(id),
            None => self.cards.binary_search_by_key(&id, CardData::id).ok(),
        }
    }

    fn groups(&self, id: CardId) -> Option<&Groups> {
        self.groups.get(self.index(id)?)
    }

    fn card_effects(&self, id: CardId) -> Option<&CardEffects> {
        self.effects.get(self.index(id)?)
    }

    /// ID のカードが場に出ているときの進化段階。化石はたねポケモン。ポケモンとして場に出なければ `None`。
    fn stage_in_play(&self, id: CardId) -> Option<Stage> {
        match self.get(id)? {
            CardData::Pokemon(p) => Some(p.stage),
            CardData::Trainer(t) => t.fossil.as_ref().map(|_| Stage::Basic),
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => None,
        }
    }

    fn pokemon(&self, id: CardId) -> Option<&Pokemon> {
        match self.get(id)? {
            CardData::Pokemon(p) => Some(p),
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => None,
        }
    }
}

/// 書いた内容のハッシュ（FNV-1a）。標準の `Hash` は版で結果が変わりうるので使わない。
struct Fingerprint(u64);

impl Fingerprint {
    const EMPTY: Self = Self(0xcbf2_9ce4_8422_2325);
}

/// 長い値を、文字列にせずにハッシュにするため。
impl fmt::Write for Fingerprint {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        io::Write::write_all(self, text.as_bytes()).map_err(|_| fmt::Error)
    }
}

impl io::Write for Fingerprint {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = bytes.iter().fold(self.0, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl CardCatalog for CardDb {
    /// 基本データのハッシュ。効果の登録はこのクレートの版で決まるので、含めない。
    fn fingerprint(&self) -> Option<u64> {
        let mut hash = Fingerprint::EMPTY;
        serde_json::to_writer(&mut hash, &self.cards).ok()?;
        Some(hash.0)
    }

    /// 効果の定義は `Debug` の形で含める。定義の型の名前を変えても値は変わるが、記録は違いを確かめながら
    /// 再生できるので困らない。
    fn card_fingerprint(&self, id: CardId) -> Option<u64> {
        let mut hash = Fingerprint::EMPTY;
        serde_json::to_writer(&mut hash, self.get(id)?).ok()?;
        fmt::write(&mut hash, format_args!("{:?}", self.card_effects(id)?)).ok()?;
        Some(hash.0)
    }

    fn kind(&self, id: CardId) -> Option<CardKind> {
        Some(match self.get(id)? {
            CardData::Pokemon(p) => CardKind::Pokemon {
                stage: p.stage,
                retreat: p.retreat,
            },
            CardData::BasicEnergy(e) => CardKind::BasicEnergy {
                energy_type: e.energy_type,
            },
            CardData::SpecialEnergy(_) => CardKind::SpecialEnergy,
            CardData::Trainer(t) => CardKind::Trainer(t.trainer_kind),
        })
    }

    fn name_id(&self, id: CardId) -> Option<NameId> {
        CardDb::name_id(self, id)
    }

    fn def_id(&self, id: CardId) -> Option<DefId> {
        CardDb::def_id(self, id)
    }

    fn named_pokemon(&self, id: CardId) -> Option<NamedPokemon<'_>> {
        let PokemonName { name, hps } = self.pokemon_names.get(&self.groups(id)?.name)?;
        Some(NamedPokemon { name: *name, hps })
    }

    fn pokemon(&self, id: CardId) -> Option<PokemonStats<'_>> {
        let index = self.index(id)?;
        match self.cards.get(index)? {
            CardData::Pokemon(p) => Some(PokemonStats {
                hp: p.hp,
                types: PokemonTypes::new(p.pokemon_type, p.second_type),
                weakness: p.weakness,
                resistance: p.resistance,
                attacks: &self.effects.get(index)?.attacks,
                prizes: p.prizes,
                tags: p.tags.owned_by(self.groups.get(index)?.owner),
            }),
            CardData::Trainer(t) => t.fossil.as_ref().map(|fossil| PokemonStats {
                hp: fossil.hp,
                types: fossil.pokemon_type.into(),
                weakness: None,
                resistance: None,
                attacks: &[],
                prizes: PrizeCount(1),
                tags: t.tags,
            }),
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => None,
        }
    }

    fn tool_attacks(&self, id: CardId) -> &[Attack] {
        let is_tool = |card: &&CardData| matches!(card, CardData::Trainer(_));
        let tool = self.get(id).filter(is_tool).and(self.card_effects(id));
        tool.map_or(&[], |effects| &effects.attacks)
    }

    fn tool_discarded_at_end_of_turn(&self, id: CardId) -> bool {
        self.card_effects(id)
            .is_some_and(CardEffects::discarded_at_end_of_turn)
    }

    fn stadium_replaces(&self, id: CardId) -> Option<CardId> {
        self.card_effects(id)?.stadium_replaces()
    }

    fn stadium_has_sides(&self, id: CardId) -> bool {
        self.card_effects(id)
            .is_some_and(CardEffects::stadium_has_sides)
    }

    fn stadium_partner(&self, id: CardId) -> Option<CardId> {
        CardDb::stadium_partner(self, id)
    }

    fn union_parts(&self, id: CardId) -> &[CardId] {
        CardDb::union_parts(self, id)
    }

    fn name_contains(&self, id: CardId, part: NamePartId) -> bool {
        self.groups(id)
            .is_some_and(|groups| groups.name_parts.contains(part))
    }

    fn evolves_from_name_containing(&self, id: CardId, part: NamePartId) -> bool {
        self.groups(id)
            .is_some_and(|groups| groups.evolves_from_parts.contains(part))
    }

    fn has_skill(&self, id: CardId, skill: Skill) -> bool {
        self.groups(id)
            .is_some_and(|groups| groups.skills.contains(skill))
    }

    fn attack_name(&self, attack: AttackRef) -> Option<SkillNameId> {
        let attacks = &self.pokemon(attack.card)?.attacks;
        skill_name_id(&attacks.get(usize::from(attack.attack.0))?.name)
    }

    fn tags(&self, id: CardId) -> CardTags {
        let Some(index) = self.index(id) else {
            return CardTags::default();
        };
        let printed = self.cards.get(index).map(CardData::tags);
        let owner = self.groups.get(index).and_then(|groups| groups.owner);
        printed.unwrap_or_default().owned_by(owner)
    }

    fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
        CardDb::can_evolve_from(self, evolution, base)
    }

    fn can_evolve_skipping_stage1(&self, evolution: CardId, base: CardId) -> bool {
        CardDb::can_evolve_skipping_stage1(self, evolution, base)
    }

    fn evolutions(&self, base: CardId) -> Option<Evolutions> {
        self.stage_in_play(base)?;
        self.evolutions.get(&self.name_id(base)?).copied()
    }

    fn attack_def(&self, id: CardId, attack: AttackIndex) -> Option<&AttackDef> {
        self.card_effects(id)?
            .attack_defs
            .get(usize::from(attack.0))?
            .as_ref()
    }

    fn cabt_condition(&self, id: CardId, slot: EffectSlot) -> Option<&Cond> {
        cabt::condition(id, slot)
    }

    fn abilities(&self, id: CardId) -> &[Ability] {
        self.card_effects(id).map_or(&[], |e| &e.abilities)
    }

    fn ancient_trait(&self, id: CardId) -> &[Passive] {
        self.card_effects(id).map_or(&[], |e| &e.ancient_trait)
    }

    fn trainer_passives(&self, id: CardId) -> &[Passive] {
        self.card_effects(id)
            .map_or(&[], CardEffects::trainer_passives)
    }

    fn trainer_triggers(&self, id: CardId) -> &[Trigger] {
        self.card_effects(id)
            .map_or(&[], CardEffects::trainer_triggers)
    }

    fn takes_first_turn(&self, id: CardId) -> bool {
        self.card_effects(id)
            .is_some_and(CardEffects::takes_first_turn)
    }

    fn special_energy(&self, id: CardId) -> Option<&SpecialEnergyDef> {
        self.card_effects(id)?.energy.as_ref()
    }

    fn reads_counts(&self, id: CardId) -> bool {
        self.card_effects(id)
            .is_some_and(|effects| effects.reads_counts)
    }

    fn rare_traits(&self, id: CardId) -> RareTraits {
        self.card_effects(id)
            .map(|effects| effects.rare_traits)
            .unwrap_or_default()
    }

    fn trainer_effect(&self, id: CardId) -> Option<&UseEffect> {
        self.card_effects(id)?.trainer_effect()
    }

    fn trainer_effect_from(&self, id: CardId, from: UseFrom) -> Option<&UseEffect> {
        self.card_effects(id)?.trainer_effect_from(from)
    }
}

/// ファイルの先頭で版だけを読むための形。
#[derive(Deserialize)]
struct Version {
    v: u32,
}

/// carddata が書いた JSON を読む。
fn parse(json: &str) -> Result<CardDataFile, CardDbError> {
    // 版が違えば本体の形も違いうるので、本体を解釈する前に版だけを見る
    let version: Version = serde_json::from_str(json).map_err(CardDbError::Parse)?;
    if version.v != FORMAT_VERSION {
        return Err(CardDbError::UnsupportedVersion(version.v));
    }
    serde_json::from_str(json).map_err(CardDbError::Parse)
}

/// `cards` は ID の昇順。
fn first_duplicate(cards: &[CardData]) -> Option<CardId> {
    cards.windows(2).find_map(|pair| match pair {
        [a, b] if a.id() == b.id() => Some(a.id()),
        _ => None,
    })
}

/// カードの種類に付かない区分のタグが無いことを確かめる。
fn check_tags(cards: &[CardData]) -> Result<(), CardDbError> {
    for card in cards {
        let fits = match card {
            CardData::Pokemon(_) => CardTag::fits_pokemon,
            CardData::Trainer(_) => CardTag::fits_trainers,
            CardData::SpecialEnergy(_) => CardTag::fits_energies,
            // タグを持たない
            CardData::BasicEnergy(_) => continue,
        };
        if let Some(tag) = card.tags().iter().find(|&tag| !fits(tag)) {
            return Err(CardDbError::MisplacedTag { id: card.id(), tag });
        }
    }
    Ok(())
}

/// HP ととられるサイドの枚数が 0 でないこと、進化するポケモンには進化元が、たねには無いこと、
/// 進化元の名前のポケモンか化石があることを確かめる。
fn check_pokemon(cards: &[CardData]) -> Result<(), CardDbError> {
    let pokemon: Vec<&Pokemon> = cards
        .iter()
        .filter_map(|card| match card {
            CardData::Pokemon(p) => Some(p),
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => None,
        })
        .collect();
    let mut names: BTreeSet<&str> = pokemon.iter().map(|p| p.name.as_str()).collect();
    for card in cards {
        if let CardData::Trainer(trainer) = card
            && let Some(fossil) = &trainer.fossil
        {
            if fossil.hp == Hp(0) {
                return Err(CardDbError::ZeroHp(trainer.id));
            }
            names.insert(&trainer.name);
        }
    }
    for p in pokemon {
        if p.hp == Hp(0) {
            return Err(CardDbError::ZeroHp(p.id));
        }
        if p.prizes == PrizeCount(0) {
            return Err(CardDbError::ZeroPrizes(p.id));
        }
        match (p.stage, &p.evolves_from) {
            (Stage::Basic | Stage::Restored | Stage::VUnion, None) => {}
            (Stage::Basic | Stage::Restored | Stage::VUnion, Some(_)) => {
                return Err(CardDbError::BasicWithEvolvesFrom(p.id));
            }
            (
                Stage::Stage1
                | Stage::Stage2
                | Stage::Mega
                | Stage::Break
                | Stage::VMax
                | Stage::VStar,
                None,
            ) => {
                return Err(CardDbError::MissingEvolvesFrom(p.id));
            }
            (
                Stage::Stage1
                | Stage::Stage2
                | Stage::Mega
                | Stage::Break
                | Stage::VMax
                | Stage::VStar,
                Some(name),
            ) => {
                if !names.contains(name.as_str()) {
                    return Err(CardDbError::UnresolvedEvolvesFrom {
                        id: p.id,
                        name: name.clone(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// 組み合わせて出すスタジアムが、たがいに指し合い、名前と効果文が同じことを確かめる。`cards` は ID の昇順。
fn check_stadium_partners(cards: &[CardData]) -> Result<(), CardDbError> {
    let find = |id: CardId| {
        let index = cards.binary_search_by_key(&id, CardData::id).ok()?;
        match cards.get(index)? {
            CardData::Trainer(t) if t.trainer_kind == TrainerKind::Stadium => Some(t),
            CardData::Trainer(_)
            | CardData::Pokemon(_)
            | CardData::BasicEnergy(_)
            | CardData::SpecialEnergy(_) => None,
        }
    };
    for card in cards {
        let CardData::Trainer(t) = card else {
            continue;
        };
        let Some(partner) = t.stadium_partner else {
            continue;
        };
        let fits = find(t.id).zip(find(partner)).is_some_and(|(a, b)| {
            a.id != b.id
                && b.stadium_partner == Some(a.id)
                && (&a.name, &a.text) == (&b.name, &b.text)
        });
        if !fits {
            return Err(CardDbError::WrongStadiumPartner(t.id));
        }
    }
    Ok(())
}

/// 組み合わせて 1 匹になるカードが、すべての種類を同じ順に指し合い、ID と刷りのほかが同じことを確かめる。V-UNION は、
/// 必ず組み合わせるカード。`cards` は ID の昇順。
fn check_union_parts(cards: &[CardData]) -> Result<(), CardDbError> {
    let find = |id: CardId| {
        let index = cards.binary_search_by_key(&id, CardData::id).ok()?;
        pokemon_of(cards.get(index)?)
    };
    for p in cards.iter().filter_map(pokemon_of) {
        let parts = &p.union_parts;
        let fits = |&part: &CardId| {
            find(part).is_some_and(|other| {
                let same = Pokemon {
                    id: other.id,
                    ..p.clone()
                };
                same == *other
            })
        };
        let distinct: BTreeSet<CardId> = parts.iter().copied().collect();
        let united = parts.contains(&p.id)
            && parts.len() > 1
            && distinct.len() == parts.len()
            && parts.iter().all(fits);
        let single = parts.is_empty() && p.stage != Stage::VUnion;
        if !(united || single) {
            return Err(CardDbError::WrongUnionParts(p.id));
        }
    }
    Ok(())
}

fn pokemon_of(card: &CardData) -> Option<&Pokemon> {
    match card {
        CardData::Pokemon(p) => Some(p),
        CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => None,
    }
}

/// 名前の ID、名前と効果が同じカードの ID、進化元の名前の ID を振る。`cards` は ID の昇順で、
/// どの ID も、その値を持つ最初のカードが現れた順に 0 から振る。
fn group(cards: &[CardData]) -> Result<Vec<Groups>, CardDbError> {
    let mut names: BTreeMap<&str, NameId> = BTreeMap::new();
    let mut card_names = Vec::with_capacity(cards.len());
    for card in cards {
        let next = NameId(u32::try_from(names.len()).map_err(|_| CardDbError::TooManyCards)?);
        card_names.push(*names.entry(card.name()).or_insert(next));
    }
    // 名前の ID ごとの、定義の ID と、その定義を初めて持ったカード。
    let mut defs: BTreeMap<NameId, Vec<(DefId, &CardData)>> = BTreeMap::new();
    let mut def_count: u32 = 0;
    let mut groups = Vec::with_capacity(cards.len());
    for (card, name) in cards.iter().zip(card_names) {
        let same_name = defs.entry(name).or_default();
        let def = match same_name.iter().find(|(_, c)| same_effects(c, card)) {
            Some(&(def, _)) => def,
            None => {
                let def = DefId(def_count);
                def_count = def_count.checked_add(1).ok_or(CardDbError::TooManyCards)?;
                same_name.push((def, card));
                def
            }
        };
        let from = match card {
            CardData::Pokemon(pokemon) => pokemon.evolves_from.as_deref(),
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => None,
        };
        let evolves_from = from
            .map(|from| {
                let name = names.get(from);
                name.copied()
                    .ok_or_else(|| CardDbError::UnresolvedEvolvesFrom {
                        id: card.id(),
                        name: from.to_owned(),
                    })
            })
            .transpose()?;
        let owner = match card {
            CardData::Pokemon(p) => owner_of(&p.name),
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => None,
        };
        groups.push(Groups {
            name,
            def,
            evolves_from,
            owner,
            name_parts: NameParts::of(card.name()),
            evolves_from_parts: NameParts::of(from.unwrap_or_default()),
            skills: Skills::of(
                card.attacks().iter().map(|attack| attack.name.as_str()),
                card.abilities().iter().map(|ability| ability.name.as_str()),
            ),
        });
    }
    Ok(groups)
}

/// 1 進化ポケモンの名前ごとの、進化元の名前。`groups` は `cards` と同じ並び。
fn stage1_bases(cards: &[CardData], groups: &[Groups]) -> BTreeMap<NameId, BTreeSet<NameId>> {
    let mut bases: BTreeMap<NameId, BTreeSet<NameId>> = BTreeMap::new();
    for (card, group) in cards.iter().zip(groups) {
        if let (CardData::Pokemon(p), Some(from)) = (card, group.evolves_from)
            && p.stage == Stage::Stage1
        {
            bases.entry(group.name).or_default().insert(from);
        }
    }
    bases
}

/// 進化元の名前ごとの、そこから進化するカードについて分かること。`groups` は `cards` と同じ並び。
fn evolutions(cards: &[CardData], groups: &[Groups]) -> BTreeMap<NameId, Evolutions> {
    let mut bases: BTreeMap<NameId, Evolutions> = BTreeMap::new();
    for (card, group) in cards.iter().zip(groups) {
        if let (CardData::Pokemon(pokemon), Some(from)) = (card, group.evolves_from) {
            let found = bases.entry(from).or_default();
            *found = found.or(Evolutions {
                tags: pokemon.tags,
                stage1: pokemon.stage == Stage::Stage1,
            });
        }
    }
    bases
}

/// ポケモンの名前ごとの、名前だけから分かること。`cards` は ID の昇順で、`groups` は同じ並び。
fn pokemon_names(cards: &[CardData], groups: &[Groups]) -> BTreeMap<NameId, PokemonName> {
    let mut names: BTreeMap<NameId, PokemonName> = BTreeMap::new();
    for (card, group) in cards.iter().zip(groups) {
        if let CardData::Pokemon(pokemon) = card {
            let named = names.entry(group.name).or_insert_with(|| PokemonName {
                name: CardName(pokemon.id),
                hps: Vec::new(),
            });
            if let Err(slot) = named.hps.binary_search(&pokemon.hp) {
                named.hps.insert(slot, pokemon.hp);
            }
        }
    }
    names
}

/// 名前が同じ 2 枚が、同じ効果を持つか。効果は、ポケモンではワザ（効果文を含む）と特性と古代能力、
/// 基本エネルギーでは出すタイプ、特殊エネルギーでは効果文、トレーナーズでは種類、効果文、化石の値、ワザと特性。
///
/// HP などの数値とタグはカード ID ごとに引き、エキスパンションとレギュレーションは効果の実装に関わらないので
/// 比べない（docs/design-cards.md 3 章）。ACE SPEC だけは、同じ効果文でもデッキの決まりが違うので分ける。
/// 基本データに項目を足したら、ここで比べるかを決める（フィールドをすべて書いてあるので、
/// 足すとコンパイルが通らなくなる）。
fn same_effects(a: &CardData, b: &CardData) -> bool {
    let ace_spec = |tags: CardTags| tags.contains(CardTag::AceSpec);
    match (a, b) {
        (CardData::Pokemon(a), CardData::Pokemon(b)) => {
            let Pokemon {
                id: _,
                name: _,
                expansion: _,
                regulations: _,
                stage: _,
                hp: _,
                pokemon_type: _,
                second_type: _,
                weakness: _,
                resistance: _,
                retreat: _,
                ancient_trait,
                abilities,
                attacks,
                evolves_from: _,
                prizes: _,
                union_parts,
                tags: _,
            } = a;
            // 組み合わせる種類は、効果が同じでも、たがいの代わりにならない。
            let part = |id: CardId, parts: &[CardId]| parts.iter().position(|&part| part == id);
            part(a.id, union_parts) == part(b.id, &b.union_parts)
                && *attacks == b.attacks
                && *abilities == b.abilities
                && *ancient_trait == b.ancient_trait
        }
        (CardData::BasicEnergy(a), CardData::BasicEnergy(b)) => {
            let BasicEnergy {
                id: _,
                name: _,
                expansion: _,
                regulations: _,
                energy_type,
            } = a;
            *energy_type == b.energy_type
        }
        (CardData::Trainer(a), CardData::Trainer(b)) => {
            let Trainer {
                id: _,
                name: _,
                expansion: _,
                regulations: _,
                trainer_kind,
                tags,
                text,
                fossil,
                attacks,
                abilities,
                stadium_partner,
            } = a;
            // 組み合わせる 2 種類は、効果が同じでも、たがいの代わりにならない
            let half = |id: CardId, partner: Option<CardId>| partner.map(|partner| id < partner);
            half(a.id, *stadium_partner) == half(b.id, b.stadium_partner)
                && *trainer_kind == b.trainer_kind
                && ace_spec(*tags) == ace_spec(b.tags)
                && *text == b.text
                && *fossil == b.fossil
                && *attacks == b.attacks
                && *abilities == b.abilities
        }
        (CardData::SpecialEnergy(a), CardData::SpecialEnergy(b)) => {
            let SpecialEnergy {
                id: _,
                name: _,
                expansion: _,
                regulations: _,
                tags,
                text,
            } = a;
            ace_spec(*tags) == ace_spec(b.tags) && *text == b.text
        }
        (
            CardData::Pokemon(_)
            | CardData::BasicEnergy(_)
            | CardData::SpecialEnergy(_)
            | CardData::Trainer(_),
            _,
        ) => false,
    }
}

/// [`CardDb`] を作れなかった理由。
#[derive(Debug)]
pub enum CardDbError {
    /// JSON の形が違う
    Parse(serde_json::Error),
    /// 読めない形の版
    UnsupportedVersion(u32),
    /// 同じカード ID が 2 枚以上ある
    DuplicateCardId(CardId),
    /// HP が 0 のポケモン
    ZeroHp(CardId),
    /// とられるサイドの枚数が 0 のポケモン
    ZeroPrizes(CardId),
    /// たねなのに進化元がある
    BasicWithEvolvesFrom(CardId),
    /// 進化するポケモンなのに進化元が無い
    MissingEvolvesFrom(CardId),
    /// 進化元の名前のポケモンが無い
    UnresolvedEvolvesFrom {
        /// 進化するポケモン
        id: CardId,
        /// 見つからなかった進化元の名前
        name: String,
    },
    /// カードの種類に付かない区分のタグがある（ACE SPEC のポケモンなど）
    MisplacedTag {
        /// カード
        id: CardId,
        /// 付かないタグ
        tag: CardTag,
    },
    /// 組み合わせて出すスタジアムの相手が、たがいに組み合わせる、同じ名前と効果文のスタジアムでない
    WrongStadiumPartner(CardId),
    /// 組み合わせて 1 匹になるカードの種類が、たがいに指し合う、同じポケモンのカードでない
    WrongUnionParts(CardId),
    /// 名前か定義の種類が多すぎて ID を振れない
    TooManyCards,
    /// 効果の登録の一覧が誤っている
    Registry(RegistryError),
    /// カードの効果文に当てた登録から、定義を作れない
    Effect {
        /// カード
        id: CardId,
        /// カードの中の位置
        slot: EffectSlot,
        /// 理由
        error: EffectError,
    },
    /// ワザか特性が多すぎて、並び順を振れない
    TooManyEffects(CardId),
}

impl fmt::Display for CardDbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CardDbError::Parse(e) => write!(f, "基本データの JSON の形が違う: {e}"),
            CardDbError::UnsupportedVersion(v) => {
                write!(
                    f,
                    "基本データの版 {v} は読めない（{FORMAT_VERSION} だけ）。carddata で作り直す"
                )
            }
            CardDbError::DuplicateCardId(id) => write!(f, "カード ID {} が重複している", id.0),
            CardDbError::ZeroHp(id) => write!(f, "カード ID {} の HP が 0", id.0),
            CardDbError::ZeroPrizes(id) => {
                write!(f, "カード ID {} のとられるサイドの枚数が 0", id.0)
            }
            CardDbError::BasicWithEvolvesFrom(id) => {
                write!(f, "カード ID {} はたねなのに進化元がある", id.0)
            }
            CardDbError::MissingEvolvesFrom(id) => {
                write!(f, "カード ID {} は進化するポケモンなのに進化元が無い", id.0)
            }
            CardDbError::UnresolvedEvolvesFrom { id, name } => {
                write!(f, "カード ID {} の進化元 {name} のポケモンが無い", id.0)
            }
            CardDbError::MisplacedTag { id, tag } => {
                write!(f, "カード ID {} の種類に、タグ {tag:?} は付かない", id.0)
            }
            CardDbError::WrongStadiumPartner(id) => {
                write!(
                    f,
                    "カード ID {} と組み合わせて出すスタジアムが正しくない",
                    id.0
                )
            }
            CardDbError::WrongUnionParts(id) => {
                write!(f, "カード ID {} と組み合わせるカードが正しくない", id.0)
            }
            CardDbError::TooManyCards => f.write_str("カードの名前か定義の種類が多すぎる"),
            CardDbError::Registry(e) => write!(f, "効果の登録: {e}"),
            CardDbError::Effect { id, slot, error } => {
                write!(f, "カード ID {} の{slot}: {error}", id.0)
            }
            CardDbError::TooManyEffects(id) => {
                write!(f, "カード ID {} のワザか特性が多すぎる", id.0)
            }
        }
    }
}

impl std::error::Error for CardDbError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CardDbError::Parse(e) => Some(e),
            CardDbError::Registry(e) => Some(e),
            CardDbError::UnsupportedVersion(_)
            | CardDbError::DuplicateCardId(_)
            | CardDbError::ZeroHp(_)
            | CardDbError::ZeroPrizes(_)
            | CardDbError::BasicWithEvolvesFrom(_)
            | CardDbError::MissingEvolvesFrom(_)
            | CardDbError::UnresolvedEvolvesFrom { .. }
            | CardDbError::MisplacedTag { .. }
            | CardDbError::WrongStadiumPartner(_)
            | CardDbError::WrongUnionParts(_)
            | CardDbError::TooManyCards
            | CardDbError::Effect { .. }
            | CardDbError::TooManyEffects(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::{Value, json};

    use super::*;
    use ptcg_engine::{CardTag, EnergyType, RetreatCost};

    use ptcg_engine::{Damage, DamageMark, Resistance, Weakness, WeaknessModifier};

    use crate::data::{PokemonAttack, Regulation};

    /// 架空のたね「アカネズミ」（ID 10）、その 1 進化「アカラット」（ID 20）、基本エネルギー（ID 30）。
    fn file() -> Value {
        json!({"v": 16, "cards": [
            {
                "kind": "pokemon", "id": 20, "name": "アカラット", "expansion": "M1L",
                "regulations": ["standard", "extra"], "stage": "stage1", "hp": 90,
                "type": "fire", "weakness": {"type": "water", "times": 2},
                "resistance": {"type": "grass", "minus": 30}, "retreat": 2,
                "attacks": [{"name": "かみつく", "cost": ["fire", "colorless"],
                             "damage": {"base": 40, "mark": "plus"}}],
                "evolves_from": "アカネズミ", "prizes": 2,
            },
            {
                "kind": "pokemon", "id": 10, "name": "アカネズミ", "expansion": "SV1S",
                "regulations": [], "stage": "basic", "hp": 60,
                "type": "fire", "weakness": {"type": "water", "plus": 20},
                "resistance": null, "retreat": 1,
                "attacks": [{"name": "なきごえ", "cost": [], "damage": null}],
                "evolves_from": null, "prizes": 1,
            },
            {"kind": "basic_energy", "id": 30, "name": "基本炎エネルギー", "expansion": "SV1S",
             "regulations": ["standard"], "type": "fire"},
        ]})
    }

    fn load(file: &Value) -> Result<CardDb, CardDbError> {
        CardDb::from_json(&file.to_string())
    }

    fn pokemon(file: &mut Value, id: u64) -> &mut Value {
        file["cards"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == id)
            .unwrap()
    }

    #[test]
    fn loads_cards_sorted_by_id() {
        let db = load(&file()).unwrap();
        let ids: Vec<_> = db.cards().iter().map(CardData::id).collect();
        assert_eq!(ids, [CardId(10), CardId(20), CardId(30)]);
        assert_eq!(db.get(CardId(15)), None);
    }

    #[test]
    fn reads_every_field() {
        let db = load(&file()).unwrap();
        let Some(CardData::Pokemon(basic)) = db.get(CardId(10)) else {
            panic!("ID 10 はポケモン");
        };
        assert_eq!(basic.stage, Stage::Basic);
        assert_eq!(basic.hp, Hp(60));
        assert_eq!(basic.retreat, RetreatCost(1));
        assert_eq!(
            basic.attacks,
            [PokemonAttack {
                name: "なきごえ".to_owned(),
                cost: Vec::new(),
                extra_cost: false,
                damage: None,
                text: String::new(),
            }]
        );
        let Some(CardData::Pokemon(stage1)) = db.get(CardId(20)) else {
            panic!("ID 20 はポケモン");
        };
        assert_eq!(stage1.evolves_from.as_deref(), Some("アカネズミ"));
        assert_eq!(stage1.expansion, "M1L");
        assert_eq!(
            stage1.regulations,
            [Regulation::Standard, Regulation::Extra]
        );
        assert_eq!(
            stage1.attacks.first().and_then(|a| a.damage),
            Some(Damage {
                base: 40,
                mark: Some(DamageMark::Plus),
            })
        );
        let Some(CardData::BasicEnergy(energy)) = db.get(CardId(30)) else {
            panic!("ID 30 は基本エネルギー");
        };
        assert_eq!(energy.energy_type, EnergyType::Fire);
    }

    #[test]
    fn engine_reads_the_kind_of_each_card() {
        let db = load(&file()).unwrap();
        assert_eq!(
            db.kind(CardId(10)),
            Some(CardKind::Pokemon {
                stage: Stage::Basic,
                retreat: RetreatCost(1),
            })
        );
        assert_eq!(
            db.kind(CardId(20)),
            Some(CardKind::Pokemon {
                stage: Stage::Stage1,
                retreat: RetreatCost(2),
            })
        );
        assert_eq!(
            db.kind(CardId(30)),
            Some(CardKind::BasicEnergy {
                energy_type: EnergyType::Fire
            })
        );
        assert_eq!(db.kind(CardId(15)), None);
    }

    #[test]
    fn engine_reads_the_stats_of_pokemon_only() {
        let db = load(&file()).unwrap();
        let stage1 = CardCatalog::pokemon(&db, CardId(20)).unwrap();
        assert_eq!(stage1.hp, Hp(90));
        assert_eq!(stage1.types, EnergyType::Fire.into());
        assert_eq!(
            stage1.weakness,
            Some(Weakness {
                energy_type: EnergyType::Water,
                modifier: WeaknessModifier::Times(2),
            })
        );
        assert_eq!(
            stage1.resistance,
            Some(Resistance {
                energy_type: EnergyType::Grass,
                minus: 30,
            })
        );
        assert_eq!(stage1.attacks.len(), 1);
        assert_eq!(stage1.prizes, PrizeCount(2));
        assert_eq!(
            CardCatalog::pokemon(&db, CardId(10)).map(|p| p.prizes),
            Some(PrizeCount(1))
        );
        assert_eq!(
            stage1.attacks.first().map(|a| a.cost.as_slice()),
            Some([EnergyType::Fire, EnergyType::Colorless].as_slice())
        );
        assert_eq!(CardCatalog::pokemon(&db, CardId(30)), None);
        assert_eq!(CardCatalog::pokemon(&db, CardId(15)), None);
    }

    /// 持ち主は名前から決め、区分のタグに足す。同じ名前の始まりのトレーナーズはポケモンではない。
    #[test]
    fn engine_reads_the_owner_from_the_name() {
        let mut f = file();
        pokemon(&mut f, 10)["name"] = json!("ロケット団のアカネズミ");
        pokemon(&mut f, 10)["tags"] = json!(["ancient"]);
        pokemon(&mut f, 20)["evolves_from"] = json!("ロケット団のアカネズミ");
        let db = load(&f).unwrap();
        let has = |id, tag| {
            CardCatalog::pokemon(&db, CardId(id)).is_some_and(|stats| stats.tags.contains(tag))
        };
        let rocket = CardTag::OwnedBy(crate::owner::owner_id("ロケット団").unwrap());
        assert!(has(10, rocket) && has(10, CardTag::Ancient));
        assert!(!has(20, rocket) && !has(20, CardTag::Ancient));
    }

    #[test]
    fn engine_reads_the_tags_of_pokemon_and_trainers() {
        let mut f = file();
        pokemon(&mut f, 10)["tags"] = json!(["ancient"]);
        f["cards"].as_array_mut().unwrap().push(json!({
            "kind": "trainer", "id": 40, "name": "未来の本", "expansion": "SV1S", "regulations": [],
            "trainer": "item", "tags": ["future", "ace_spec"], "text": "",
        }));
        let db = load(&f).unwrap();
        let tags = |id| {
            CardCatalog::tags(&db, CardId(id))
                .iter()
                .collect::<Vec<_>>()
        };
        assert_eq!(tags(10), [CardTag::Ancient]);
        assert_eq!(tags(20), []);
        assert_eq!(tags(30), []);
        assert_eq!(tags(40), [CardTag::Future, CardTag::AceSpec]);
        assert_eq!(tags(99), []);
    }

    /// エンジンは、対戦に◇のカードが無ければ、トラッシュの行き先を調べない。どの種類のカードでも伝える。
    #[test]
    fn engine_learns_which_cards_never_go_to_the_discard() {
        let mut f = file();
        pokemon(&mut f, 10)["tags"] = json!(["prism_star"]);
        f["cards"].as_array_mut().unwrap().extend([
            json!({
                "kind": "trainer", "id": 40, "name": "本◇", "expansion": "SM5", "regulations": [],
                "trainer": "item", "tags": ["prism_star"], "text": "",
            }),
            json!({
                "kind": "special_energy", "id": 41, "name": "エネルギー◇", "expansion": "SM5",
                "regulations": [], "tags": ["prism_star"], "text": "",
            }),
        ]);
        let db = load(&f).unwrap();
        let lost = |id| db.rare_traits(CardId(id)).never_discarded;
        assert!(lost(10) && lost(40) && lost(41));
        assert!(!lost(20) && !lost(30));
    }

    #[test]
    fn tags_that_do_not_fit_the_kind_are_errors() {
        let mut f = file();
        pokemon(&mut f, 10)["tags"] = json!(["ace_spec"]);
        assert!(matches!(
            load(&f),
            Err(CardDbError::MisplacedTag {
                id: CardId(10),
                tag: CardTag::AceSpec
            })
        ));
        let mut f = file();
        f["cards"].as_array_mut().unwrap().push(json!({
            "kind": "trainer", "id": 40, "name": "本", "expansion": "SV1S", "regulations": [],
            "trainer": "item", "tags": ["ultra_beast"], "text": "",
        }));
        assert!(matches!(
            load(&f),
            Err(CardDbError::MisplacedTag {
                id: CardId(40),
                tag: CardTag::UltraBeast
            })
        ));
    }

    #[test]
    fn round_trips_through_json() {
        let db = load(&file()).unwrap();
        let written = serde_json::to_string(&CardDataFile {
            v: FORMAT_VERSION,
            cards: db.cards().to_vec(),
        })
        .unwrap();
        assert_eq!(CardDb::from_json(&written).unwrap(), db);
    }

    #[test]
    fn duplicate_card_id_is_error() {
        let mut f = file();
        let copy = pokemon(&mut f, 10).clone();
        f["cards"].as_array_mut().unwrap().push(copy);
        assert!(matches!(
            load(&f),
            Err(CardDbError::DuplicateCardId(CardId(10)))
        ));
    }

    #[test]
    fn duplicate_id_across_kinds_is_error() {
        let mut f = file();
        pokemon(&mut f, 30)["id"] = json!(20);
        assert!(matches!(
            load(&f),
            Err(CardDbError::DuplicateCardId(CardId(20)))
        ));
    }

    #[test]
    fn unresolved_evolves_from_is_error() {
        let mut f = file();
        pokemon(&mut f, 20)["evolves_from"] = json!("アオネズミ");
        match load(&f) {
            Err(CardDbError::UnresolvedEvolvesFrom { id, name }) => {
                assert_eq!(id, CardId(20));
                assert_eq!(name, "アオネズミ");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn evolves_from_energy_name_is_unresolved() {
        let mut f = file();
        pokemon(&mut f, 20)["evolves_from"] = json!("基本炎エネルギー");
        assert!(matches!(
            load(&f),
            Err(CardDbError::UnresolvedEvolvesFrom { .. })
        ));
    }

    #[test]
    fn stage_and_evolves_from_must_agree() {
        let mut f = file();
        pokemon(&mut f, 10)["evolves_from"] = json!("アカラット");
        assert!(matches!(
            load(&f),
            Err(CardDbError::BasicWithEvolvesFrom(CardId(10)))
        ));

        let mut f = file();
        pokemon(&mut f, 20)["evolves_from"] = json!(null);
        assert!(matches!(
            load(&f),
            Err(CardDbError::MissingEvolvesFrom(CardId(20)))
        ));
    }

    #[test]
    fn unsupported_version_is_error() {
        let mut f = file();
        f["v"] = json!(1);
        assert!(matches!(load(&f), Err(CardDbError::UnsupportedVersion(1))));
    }

    #[test]
    fn unsupported_version_is_error_even_if_body_differs() {
        let f = json!({"v": FORMAT_VERSION + 1, "cards": "次の形"});
        assert!(matches!(
            load(&f),
            Err(CardDbError::UnsupportedVersion(v)) if v == FORMAT_VERSION + 1
        ));
    }

    #[test]
    fn zero_hp_is_error() {
        let mut f = file();
        pokemon(&mut f, 10)["hp"] = json!(0);
        assert!(matches!(load(&f), Err(CardDbError::ZeroHp(CardId(10)))));

        // ファイルを経ずに作っても確かめる
        let mut data: CardDataFile = serde_json::from_value(file()).unwrap();
        for card in &mut data.cards {
            if let CardData::Pokemon(p) = card {
                p.hp = Hp(0);
            }
        }
        assert!(matches!(CardDb::new(data), Err(CardDbError::ZeroHp(_))));
    }

    #[test]
    fn zero_prizes_is_error() {
        let mut f = file();
        pokemon(&mut f, 20)["prizes"] = json!(0);
        assert!(matches!(load(&f), Err(CardDbError::ZeroPrizes(CardId(20)))));

        // 古い版の形（とられるサイドの枚数が無い）は読めない
        let mut f = file();
        pokemon(&mut f, 20)
            .as_object_mut()
            .unwrap()
            .remove("prizes");
        assert!(matches!(load(&f), Err(CardDbError::Parse(_))));
    }

    #[test]
    fn weakness_needs_exactly_one_of_times_and_plus() {
        let read = |w: Value| serde_json::from_value::<Weakness>(w);
        assert_eq!(
            read(json!({"type": "water", "times": 2})).unwrap(),
            Weakness {
                energy_type: EnergyType::Water,
                modifier: WeaknessModifier::Times(2),
            }
        );
        assert!(read(json!({"type": "water", "times": 2, "plus": 20})).is_err());
        assert!(read(json!({"type": "water"})).is_err());
        assert!(read(json!({"type": "water", "minus": 20})).is_err());

        let mut f = file();
        pokemon(&mut f, 20)["weakness"]["plus"] = json!(20);
        assert!(matches!(load(&f), Err(CardDbError::Parse(_))));
    }

    #[test]
    fn resistance_rejects_unknown_keys() {
        let mut f = file();
        pokemon(&mut f, 20)["resistance"]["times"] = json!(2);
        assert!(matches!(load(&f), Err(CardDbError::Parse(_))));
    }

    #[test]
    fn malformed_json_is_error() {
        let mut f = file();
        pokemon(&mut f, 10)["stage"] = json!("stage9");
        assert!(matches!(load(&f), Err(CardDbError::Parse(_))));
    }

    /// [`file`] に、ID 10 の再録（ID 11）と、別のエキスパンションの同じ名前で
    /// ワザの違うたね（ID 12）を足す。
    fn file_with_same_names() -> Value {
        let mut f = file();
        let mut reprint = pokemon(&mut f, 10).clone();
        reprint["id"] = json!(11);
        let mut other = pokemon(&mut f, 10).clone();
        other["id"] = json!(12);
        other["hp"] = json!(70);
        other["attacks"] = json!([{"name": "ひのこ", "cost": ["fire"],
                                   "damage": {"base": 10, "mark": null}}]);
        f["cards"].as_array_mut().unwrap().extend([reprint, other]);
        f
    }

    #[test]
    fn same_name_shares_name_id_and_same_effects_share_def_id() {
        let db = load(&file_with_same_names()).unwrap();
        let name = |id| db.name_id(CardId(id)).unwrap();
        let def = |id| db.def_id(CardId(id)).unwrap();
        assert_eq!(name(10), name(11));
        assert_eq!(name(10), name(12));
        assert_ne!(name(10), name(20));
        assert_ne!(name(10), name(30));
        assert_eq!(def(10), def(11));
        assert_ne!(def(10), def(12));
        assert_ne!(def(10), def(20));
        assert_eq!(db.name_id(CardId(99)), None);
        assert_eq!(db.def_id(CardId(99)), None);
        assert_eq!(db.evolves_from(CardId(20)), Some(name(10)));
        assert_eq!(db.evolves_from(CardId(10)), None);
        assert_eq!(db.evolves_from(CardId(30)), None);
        // エンジンはトレイトを通して引く。
        let catalog: &dyn CardCatalog = &db;
        assert_eq!(catalog.name_id(CardId(12)), Some(name(10)));
        assert_eq!(catalog.def_id(CardId(11)), Some(def(10)));
    }

    #[test]
    fn hp_does_not_split_def_id() {
        let mut f = file();
        let mut reprint = pokemon(&mut f, 10).clone();
        reprint["id"] = json!(11);
        reprint["hp"] = json!(70);
        f["cards"].as_array_mut().unwrap().push(reprint);
        let db = load(&f).unwrap();
        assert_eq!(db.def_id(CardId(10)), db.def_id(CardId(11)));
    }

    #[test]
    fn basic_energy_of_same_name_shares_ids() {
        let mut f = file();
        let mut reprint = pokemon(&mut f, 30).clone();
        reprint["id"] = json!(31);
        f["cards"].as_array_mut().unwrap().push(reprint);
        let db = load(&f).unwrap();
        assert_eq!(db.name_id(CardId(30)), db.name_id(CardId(31)));
        assert_eq!(db.def_id(CardId(30)), db.def_id(CardId(31)));
    }

    /// 組み合わせて出すスタジアムの 2 種類は、名前は同じだが、たがいの代わりにならないので定義を分ける。
    /// 同じ種類の再録は、定義も同じ。
    #[test]
    fn halves_of_a_stadium_share_the_name_but_not_the_definition() {
        let half = |id: u32, partner: u32| {
            json!({"kind": "trainer", "id": id, "name": "伝説", "expansion": "M6", "regulations": [],
                   "trainer": "stadium", "text": "効果文。", "stadium_partner": partner})
        };
        let with = |cards: Vec<Value>| {
            let mut f = file();
            f["cards"].as_array_mut().unwrap().extend(cards);
            load(&f)
        };
        let db = with(vec![half(40, 60), half(60, 40), half(41, 61), half(61, 41)]).unwrap();
        let (name, def) = (
            |id| db.name_id(CardId(id)).unwrap(),
            |id| db.def_id(CardId(id)).unwrap(),
        );
        assert_eq!(name(40), name(60));
        assert_ne!(def(40), def(60));
        assert_eq!((def(40), def(60)), (def(41), def(61)));
        assert_eq!(db.stadium_partner(CardId(60)), Some(CardId(40)));
        assert_eq!(db.stadium_partner(CardId(10)), None);

        let mut renamed = half(60, 40);
        renamed["name"] = json!("別の伝説");
        let mut item = half(60, 40);
        item["trainer"] = json!("item");
        for (broken, reason) in [
            (vec![half(40, 60)], "相手が無い"),
            (vec![half(40, 40)], "自分を指す"),
            (
                vec![half(40, 60), half(60, 61), half(61, 60)],
                "指し返さない",
            ),
            (vec![half(40, 60), renamed], "名前が違う"),
            (vec![half(40, 60), item], "スタジアムでない"),
        ] {
            let error = with(broken).unwrap_err();
            let expected = matches!(error, CardDbError::WrongStadiumPartner(CardId(40)));
            assert!(expected, "{reason}: {error}");
        }
    }

    /// 組み合わせて 1 匹になる種類は、名前は同じだが、たがいの代わりにならないので定義を分ける。別の刷りでも、同じ
    /// 種類なら定義は同じ。
    #[test]
    fn parts_of_a_union_share_the_name_but_not_the_definition() {
        let part = |id: u32, parts: &[u32]| {
            json!({"kind": "pokemon", "id": id, "name": "合体", "expansion": "S8b", "regulations": [],
                   "stage": "v_union", "hp": 300, "type": "fire", "weakness": null,
                   "resistance": null, "retreat": 1, "attacks": [], "evolves_from": null,
                   "prizes": 3, "union_parts": parts, "tags": ["rule_box", "v", "v_union"]})
        };
        let print = |parts: [u32; 4]| parts.map(|id| part(id, &parts));
        let with = |cards: &[Value]| {
            let mut f = file();
            f["cards"].as_array_mut().unwrap().extend_from_slice(cards);
            load(&f)
        };
        let [one, two] = [print([40, 60, 80, 90]), print([41, 61, 81, 91])];
        let db = with(&[one.clone(), two].concat()).unwrap();
        let names = [40, 60, 80, 90, 41].map(|id| db.name_id(CardId(id)));
        assert!(names[0].is_some() && names.iter().all(|&name| name == names[0]));
        let defs = |ids: [u32; 4]| ids.map(|id| db.def_id(CardId(id)).unwrap());
        assert_eq!(BTreeSet::from(defs([40, 60, 80, 90])).len(), 4);
        assert_eq!(defs([40, 60, 80, 90]), defs([41, 61, 81, 91]));
        let parts = [40, 60, 80, 90].map(CardId);
        assert_eq!(db.union_parts(CardId(80)), parts);
        assert_eq!(db.union_parts(CardId(10)), []);

        let mut stronger = one.clone();
        stronger[3]["hp"] = json!(310);
        let mut reordered = one.clone();
        reordered[1]["union_parts"] = json!([60, 40, 80, 90]);
        for (broken, reason) in [
            (one[..3].to_vec(), "種類が足りない"),
            (stronger.to_vec(), "HP が違う"),
            (reordered.to_vec(), "並びが違う"),
            (vec![part(40, &[40, 40])], "同じ種類が 2 つある"),
            (vec![part(40, &[])], "組み合わせるカードが無い"),
        ] {
            let error = with(&broken).unwrap_err();
            let expected = matches!(error, CardDbError::WrongUnionParts(CardId(40)));
            assert!(expected, "{reason}: {error}");
        }
    }

    #[test]
    fn ace_spec_splits_def_id() {
        let mut f = file();
        let kinds = [
            json!({"kind": "trainer", "name": "ボール", "trainer": "item", "text": "効果文。"}),
            json!({"kind": "special_energy", "name": "エネルギー", "text": "効果文。"}),
        ];
        for (kind, card) in (4..).zip(&kinds) {
            for (i, tags) in (0..).zip([vec![], vec!["ancient"], vec!["ace_spec"]]) {
                // 「古代」の特殊エネルギーは無い。
                let tags = if kind == 5 && i == 1 { vec![] } else { tags };
                let mut card = card.clone();
                card["id"] = json!(kind * 10 + i);
                card["expansion"] = json!("SV1S");
                card["regulations"] = json!([]);
                card["tags"] = json!(tags);
                f["cards"].as_array_mut().unwrap().push(card);
            }
        }
        let db = load(&f).unwrap();
        for first in [40_u32, 50] {
            let def = |i: u32| db.def_id(CardId(first + i));
            assert_eq!(def(0), def(1));
            assert_ne!(def(0), def(2));
        }
    }

    #[test]
    fn evolves_from_any_card_of_the_same_name() {
        let db = load(&file_with_same_names()).unwrap();
        // 再録も、ワザの違う別のエキスパンションのカードも、同じ名前なら進化元になる
        assert!(db.can_evolve_from(CardId(20), CardId(10)));
        assert!(db.can_evolve_from(CardId(20), CardId(11)));
        assert!(db.can_evolve_from(CardId(20), CardId(12)));
        assert!(!db.can_evolve_from(CardId(10), CardId(20)));
        assert!(!db.can_evolve_from(CardId(20), CardId(30)));
        assert!(!db.can_evolve_from(CardId(20), CardId(99)));
        // エンジンはトレイトを通して引く。
        let catalog: &dyn CardCatalog = &db;
        assert!(catalog.can_evolve_from(CardId(20), CardId(12)));
        assert!(!catalog.can_evolve_from(CardId(10), CardId(20)));
    }

    #[test]
    fn can_be_shared_across_threads() {
        let db = Arc::new(load(&file()).unwrap());
        let handle = {
            let db = Arc::clone(&db);
            std::thread::spawn(move || db.cards().len())
        };
        assert_eq!(handle.join().unwrap(), 3);
    }

    #[test]
    fn cards_are_found_by_id_whether_ids_are_dense_or_sparse() {
        let load = |ids: [u32; 3]| {
            let cards = ids.map(|id| {
                format!(
                    r#"{{"kind": "basic_energy", "id": {id}, "name": "E{id}", "expansion": "X",
                        "regulations": [], "type": "fire"}}"#
                )
            });
            let cards = cards.join(",");
            CardDb::from_json(&format!(r#"{{"v": {FORMAT_VERSION}, "cards": [{cards}]}}"#)).unwrap()
        };
        let dense = [7, 9, 10];
        // 少ないカードで、表にできるいちばん広い並びと、それより 1 つ広い並び。
        let widest = [1, 500, 1 << 18];
        let too_wide = [1, 500, (1 << 18) + 1];
        // 表にすると大きすぎる並び。
        let sparse = [0, 5, u32::MAX];
        assert!(load(dense).positions.is_some());
        assert!(load(widest).positions.is_some());
        assert!(load(too_wide).positions.is_none());
        assert!(load(sparse).positions.is_none());
        for ids in [dense, widest, too_wide, sparse] {
            let db = load(ids);
            for id in ids {
                assert_eq!(db.get(CardId(id)).map(CardData::id), Some(CardId(id)));
            }
            for id in [2, 8, 11, u32::MAX - 1] {
                assert_eq!(db.get(CardId(id)), None);
            }
        }
    }
}
