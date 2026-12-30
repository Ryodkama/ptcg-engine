//! 試験用のカードを登録する [`TestCatalog`]。

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::attack::{AttackDef, AttackOrder};
use crate::catalog::{
    Ability, AbilityLimit, Activated, Attack, BeforeEvolving, CardCatalog, CardKind, CardTag,
    CardTags, ContinuousEffect, Damage, DamageMark, Declared, DeclaredWhen, EnergyType, Evolutions,
    FirstTurn, Hp, NamedPokemon, Passive, PokemonStats, PokemonTypes, PrizeCount, Provides,
    Recipients, Resistance, RetreatCost, SpecialEnergyDef, Stage, TrainerKind, Trigger,
    TriggerWhen, UseCost, UseEffect, UseFrom, Weakness, WeaknessModifier,
};
use crate::damage::DamageSpec;
use crate::effect::{Cond, CustomFn, CustomId, Effect};
use crate::ids::{
    AttackIndex, AttackRef, CardId, CardName, DefId, NameId, NamePartId, OwnerId, SkillNameId,
};

/// 登録したカードだけを知っている、テスト用のカードの定義。
///
/// 名前の ID と効果の ID は、指定しなければカード ID と同じ値にする（どのカードも名前が違う）。
#[derive(Debug, Default)]
pub struct TestCatalog {
    cards: BTreeMap<CardId, TestCard>,
    customs: BTreeMap<CustomId, CustomFn>,
    /// つける先を限ったどうぐと特殊エネルギーの、つけられるポケモン。
    attachable: BTreeMap<CardId, Vec<CardId>>,
    /// トレーナーズとエネルギーのタグ。
    tags: BTreeMap<CardId, CardTags>,
    /// 名前につく言葉。
    name_parts: Vec<(CardId, NamePartId)>,
    /// 2 枚を組み合わせて出すスタジアムの、組み合わせるカード。
    stadium_partners: BTreeMap<CardId, CardId>,
    /// 組み合わせて 1 匹になるポケモンの、同じ刷りのすべての種類。
    union_parts: BTreeMap<CardId, Vec<CardId>>,
    /// 上下の向きを選んで出すスタジアム。
    sided_stadiums: Vec<CardId>,
    /// ポケモンの名前ごとの、カードに書かれている HP。
    hps: BTreeMap<CardId, Vec<Hp>>,
    /// 場にも手札にも無いときに使う、トレーナーズの効果。
    outside: Vec<(CardId, UseFrom, UseEffect)>,
}

#[derive(Debug)]
enum TestCard {
    Pokemon(TestPokemon),
    Energy(EnergyType),
    SpecialEnergy(SpecialEnergyDef),
    Trainer {
        kind: TrainerKind,
        /// どうぐとスタジアムが、場にあるかぎり働く効果。
        passives: Vec<Passive>,
        /// どうぐが、付いているかぎり出来事に合わせて働く効果。
        triggers: Vec<Trigger>,
        /// グッズとサポートを使うときの定義。
        usage: Option<Box<UseEffect>>,
    },
}

impl TestCatalog {
    /// 何も登録していない定義。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `id` にポケモンを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_pokemon(mut self, id: CardId, pokemon: TestPokemon) -> Self {
        let hps = self.hps.entry(pokemon.named_as.unwrap_or(id)).or_default();
        hps.push(pokemon.hp);
        hps.sort_unstable();
        hps.dedup();
        self.register(id, TestCard::Pokemon(pokemon))
    }

    /// `id` に `energy_type` の基本エネルギーを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_energy(self, id: CardId, energy_type: EnergyType) -> Self {
        self.register(id, TestCard::Energy(energy_type))
    }

    /// カード固有の処理 `id` を登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_custom(mut self, id: CustomId, function: CustomFn) -> Self {
        assert!(
            self.customs.insert(id, function).is_none(),
            "{id:?} を 2 度登録した"
        );
        self
    }

    /// `id` に、`provides` として `units` 個ぶん働く特殊エネルギーを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_special_energy(self, id: CardId, provides: Provides, units: u8) -> Self {
        self.add_special_energy_def(id, SpecialEnergyDef::new(provides, units))
    }

    /// `id` に、定義が `def` の特殊エネルギーを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_special_energy_def(self, id: CardId, def: SpecialEnergyDef) -> Self {
        self.register(id, TestCard::SpecialEnergy(def))
    }

    /// `id` に、使うと `usage` を行うグッズを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_item(self, id: CardId, usage: UseEffect) -> Self {
        self.add_usable(id, TrainerKind::Item, usage)
    }

    /// `id` に、使うと `usage` を行うサポートを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_supporter(self, id: CardId, usage: UseEffect) -> Self {
        self.add_usable(id, TrainerKind::Supporter, usage)
    }

    /// `id` に、おたがいのプレイヤーが自分の番ごとに 1 回 `usage` を使えるスタジアムを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_stadium_effect(self, id: CardId, usage: UseEffect) -> Self {
        self.add_usable(id, TrainerKind::Stadium, usage)
    }

    /// `id` に、場にあるかぎり `passives` が働くポケモンのどうぐを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_tool(self, id: CardId, passives: impl IntoIterator<Item = Passive>) -> Self {
        self.add_lasting(id, TrainerKind::Tool, passives)
    }

    /// `id` に、付いているかぎり `when` に `effect` を行うどうぐを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_tool_trigger(self, id: CardId, when: TriggerWhen, effect: Effect) -> Self {
        let card = TestCard::Trainer {
            kind: TrainerKind::Tool,
            passives: Vec::new(),
            triggers: vec![Trigger { when, effect }],
            usage: None,
        };
        self.register(id, card)
    }

    /// `id` に、出来事 `when` に合わせて `effect` が働くスタジアムを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_stadium_trigger(self, id: CardId, when: TriggerWhen, effect: Effect) -> Self {
        let card = TestCard::Trainer {
            kind: TrainerKind::Stadium,
            passives: Vec::new(),
            triggers: vec![Trigger { when, effect }],
            usage: None,
        };
        self.register(id, card)
    }

    /// `id` に、場にあるかぎり `passives` が働くスタジアムを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_stadium(self, id: CardId, passives: impl IntoIterator<Item = Passive>) -> Self {
        self.add_lasting(id, TrainerKind::Stadium, passives)
    }

    /// `cards` に、2 枚を組み合わせて 1 枚として場に出し、場にあるかぎり `passives` が働くスタジアムを登録する。
    /// 名前は 2 枚とも同じ。
    ///
    /// # Panics
    ///
    /// `cards` のどちらかをもう登録しているとき。
    #[must_use]
    pub fn add_paired_stadium(
        mut self,
        cards: [CardId; 2],
        passives: impl IntoIterator<Item = Passive>,
    ) -> Self {
        let [a, b] = cards;
        let passives: Vec<Passive> = passives.into_iter().collect();
        self.stadium_partners.extend([(a, b), (b, a)]);
        self.add_stadium(a, passives.clone())
            .add_stadium(b, passives)
    }

    /// 組み合わせて 1 匹になる `parts` の、どの 1 枚も `pokemon` と同じ定義にする。名前は同じ。
    ///
    /// # Panics
    ///
    /// `parts` のどれかをもう登録しているか、`parts` が空のとき。
    #[must_use]
    pub fn add_union(mut self, parts: &[CardId], pokemon: &TestPokemon) -> Self {
        let first = *parts.first().expect("種類が 1 つはある");
        for &part in parts {
            self.union_parts.insert(part, parts.to_vec());
            let mut pokemon = pokemon.clone();
            pokemon.stage = Stage::VUnion;
            pokemon.named_as = Some(first);
            pokemon.tags = CardTags::new([CardTag::RuleBox, CardTag::V, CardTag::VUnion])
                .expect("V-UNION の区分");
            self = self.add_pokemon(part, pokemon);
        }
        self
    }

    /// `id` に、上下の向きを選んで出し、場にあるかぎり `passives` が働くスタジアムを登録する。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_sided_stadium(
        mut self,
        id: CardId,
        passives: impl IntoIterator<Item = Passive>,
    ) -> Self {
        self.sided_stadiums.push(id);
        self.add_stadium(id, passives)
    }

    /// `card` の名前に、言葉 `part` がつくようにする。
    #[must_use]
    pub fn name_part(mut self, card: CardId, part: NamePartId) -> Self {
        self.name_parts.push((card, part));
        self
    }

    /// トレーナーズかエネルギーの `card` に、タグを付ける。ポケモンには [`TestPokemon::tags`] で付ける。
    ///
    /// # Panics
    ///
    /// タグの組が正しくないとき（[`CardTags::new`]）。
    #[must_use]
    pub fn tagged(mut self, card: CardId, tags: impl IntoIterator<Item = CardTag>) -> Self {
        let tags = CardTags::new(tags).expect("試験用のカードのタグの組");
        self.tags.insert(card, tags);
        self
    }

    /// どうぐか特殊エネルギー `card` を、`pokemon` のポケモンにだけつけられるようにする。
    #[must_use]
    pub fn attach_only_to(
        mut self,
        card: CardId,
        pokemon: impl IntoIterator<Item = CardId>,
    ) -> Self {
        self.attachable.insert(card, pokemon.into_iter().collect());
        self
    }

    /// 登録したグッズかサポート `card` に、`from` から使う効果を足す。
    #[must_use]
    pub fn used_from(mut self, card: CardId, from: UseFrom, usage: UseEffect) -> Self {
        self.outside.push((card, from, usage));
        self
    }

    /// 番のはじめに引いたときに、手札に加える前にだけ使えるグッズを足す。
    #[must_use]
    pub fn add_drawn_item(self, id: CardId, usage: UseEffect) -> Self {
        self.add_lasting(id, TrainerKind::Item, [])
            .used_from(id, UseFrom::Drawn, usage)
    }

    /// サイドからとったときに、手札に加える前にだけ使えるグッズを足す。
    #[must_use]
    pub fn add_prize_item(self, id: CardId, usage: UseEffect) -> Self {
        self.add_lasting(id, TrainerKind::Item, [])
            .used_from(id, UseFrom::Prize, usage)
    }

    fn add_usable(self, id: CardId, kind: TrainerKind, usage: UseEffect) -> Self {
        let card = TestCard::Trainer {
            kind,
            passives: Vec::new(),
            triggers: Vec::new(),
            usage: Some(Box::new(usage)),
        };
        self.register(id, card)
    }

    fn add_lasting(
        self,
        id: CardId,
        kind: TrainerKind,
        passives: impl IntoIterator<Item = Passive>,
    ) -> Self {
        let card = TestCard::Trainer {
            kind,
            passives: passives.into_iter().collect(),
            triggers: Vec::new(),
            usage: None,
        };
        self.register(id, card)
    }

    fn register(mut self, id: CardId, card: TestCard) -> Self {
        assert!(
            self.cards.insert(id, card).is_none(),
            "{id:?} を 2 度登録した"
        );
        self
    }

    /// 状態に渡す形にする。
    #[must_use]
    pub fn build(self) -> Arc<dyn CardCatalog> {
        Arc::new(self)
    }

    fn pokemon_def(&self, id: CardId) -> Option<&TestPokemon> {
        match self.cards.get(&id)? {
            TestCard::Pokemon(pokemon) => Some(pokemon),
            TestCard::Energy(_) | TestCard::SpecialEnergy(_) | TestCard::Trainer { .. } => None,
        }
    }
}

impl CardCatalog for TestCatalog {
    fn kind(&self, id: CardId) -> Option<CardKind> {
        Some(match self.cards.get(&id)? {
            TestCard::Pokemon(pokemon) => CardKind::Pokemon {
                stage: pokemon.stage,
                retreat: pokemon.retreat,
            },
            &TestCard::Energy(energy_type) => CardKind::BasicEnergy { energy_type },
            TestCard::SpecialEnergy(_) => CardKind::SpecialEnergy,
            &TestCard::Trainer { kind, .. } => CardKind::Trainer(kind),
        })
    }

    fn name_id(&self, id: CardId) -> Option<NameId> {
        let pokemon = self.pokemon_def(id).and_then(|pokemon| pokemon.named_as);
        let stadium = self.stadium_partners.get(&id).map(|&other| other.min(id));
        let named_as = pokemon.or(stadium);
        self.cards
            .contains_key(&id)
            .then(|| NameId(named_as.unwrap_or(id).0))
    }

    fn def_id(&self, id: CardId) -> Option<DefId> {
        self.cards.contains_key(&id).then_some(DefId(id.0))
    }

    fn pokemon(&self, id: CardId) -> Option<PokemonStats<'_>> {
        let pokemon = self.pokemon_def(id)?;
        Some(PokemonStats {
            hp: pokemon.hp,
            types: pokemon.types,
            weakness: pokemon.weakness,
            resistance: pokemon.resistance,
            attacks: &pokemon.attacks,
            prizes: pokemon.prizes,
            tags: pokemon.tags,
        })
    }

    fn named_pokemon(&self, id: CardId) -> Option<NamedPokemon<'_>> {
        let name = self.pokemon_def(id)?.named_as.unwrap_or(id);
        Some(NamedPokemon {
            name: CardName(name),
            hps: self.hps.get(&name)?,
        })
    }

    fn name_contains(&self, id: CardId, part: NamePartId) -> bool {
        self.name_parts.contains(&(id, part))
    }

    fn tags(&self, id: CardId) -> CardTags {
        match self.pokemon_def(id) {
            Some(pokemon) => pokemon.tags,
            None => self.tags.get(&id).copied().unwrap_or_default(),
        }
    }

    fn abilities(&self, id: CardId) -> &[Ability] {
        self.pokemon_def(id)
            .map_or(&[], |pokemon| pokemon.abilities.as_slice())
    }

    fn trainer_passives(&self, id: CardId) -> &[Passive] {
        match self.cards.get(&id) {
            Some(TestCard::Trainer { passives, .. }) => passives,
            Some(TestCard::Pokemon(_) | TestCard::Energy(_) | TestCard::SpecialEnergy(_))
            | None => &[],
        }
    }

    fn ancient_trait(&self, id: CardId) -> &[Passive] {
        self.pokemon_def(id)
            .map_or(&[], |pokemon| pokemon.ancient_trait.as_slice())
    }

    fn stadium_partner(&self, id: CardId) -> Option<CardId> {
        self.stadium_partners.get(&id).copied()
    }

    fn union_parts(&self, id: CardId) -> &[CardId] {
        self.union_parts.get(&id).map_or(&[], Vec::as_slice)
    }

    fn stadium_has_sides(&self, id: CardId) -> bool {
        self.sided_stadiums.contains(&id)
    }

    fn trainer_triggers(&self, id: CardId) -> &[Trigger] {
        match self.cards.get(&id) {
            Some(TestCard::Trainer { triggers, .. }) => triggers,
            Some(TestCard::Pokemon(_) | TestCard::Energy(_) | TestCard::SpecialEnergy(_))
            | None => &[],
        }
    }

    fn trainer_effect(&self, id: CardId) -> Option<&UseEffect> {
        match self.cards.get(&id)? {
            TestCard::Trainer { usage, .. } => usage.as_deref(),
            TestCard::Pokemon(_) | TestCard::Energy(_) | TestCard::SpecialEnergy(_) => None,
        }
    }

    fn trainer_effect_from(&self, id: CardId, from: UseFrom) -> Option<&UseEffect> {
        let mut outside = self.outside.iter();
        outside
            .find(|(card, place, _)| (*card, *place) == (id, from))
            .map(|(.., usage)| usage)
    }

    fn special_energy(&self, id: CardId) -> Option<&SpecialEnergyDef> {
        match self.cards.get(&id)? {
            TestCard::SpecialEnergy(def) => Some(def),
            TestCard::Pokemon(_) | TestCard::Energy(_) | TestCard::Trainer { .. } => None,
        }
    }

    fn can_attach(
        &self,
        card: CardId,
        pokemon: CardId,
        _has_type: &dyn Fn(EnergyType) -> bool,
    ) -> bool {
        self.attachable
            .get(&card)
            .is_none_or(|allowed| allowed.contains(&pokemon))
    }

    fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
        let Some(from) = self.pokemon_def(evolution).and_then(|p| p.evolves_from) else {
            return false;
        };
        self.pokemon_def(base).is_some() && self.name_id(from) == self.name_id(base)
    }

    fn evolutions(&self, base: CardId) -> Option<Evolutions> {
        let evolutions = self.cards.keys().copied();
        let evolutions = evolutions.filter(|&id| self.can_evolve_from(id, base));
        evolutions
            .map(|id| Evolutions {
                tags: self.tags(id),
                stage1: self
                    .pokemon_def(id)
                    .is_some_and(|p| p.stage == Stage::Stage1),
            })
            .reduce(Evolutions::or)
    }

    fn can_evolve_skipping_stage1(&self, evolution: CardId, base: CardId) -> bool {
        let def = |id| self.pokemon_def(id);
        let Some(stage1_name) = def(evolution)
            .filter(|p| p.stage == Stage::Stage2)
            .and_then(|p| p.evolves_from)
            .and_then(|from| self.name_id(from))
        else {
            return false;
        };
        if !def(base).is_some_and(|p| p.stage == Stage::Basic) {
            return false;
        }
        // 進化元の名前の 1 進化ポケモンのどれかが、`base` の名前から進化すればよい。
        self.cards.iter().any(|(&id, card)| match card {
            TestCard::Pokemon(p) => {
                p.stage == Stage::Stage1
                    && self.name_id(id) == Some(stage1_name)
                    && p.evolves_from.and_then(|from| self.name_id(from)) == self.name_id(base)
            }
            TestCard::Energy(_) | TestCard::SpecialEnergy(_) | TestCard::Trainer { .. } => false,
        })
    }

    fn attack_def(&self, id: CardId, attack: AttackIndex) -> Option<&AttackDef> {
        self.pokemon_def(id)?
            .defs
            .get(usize::from(attack.0))?
            .as_ref()
    }

    fn attack_name(&self, attack: AttackRef) -> Option<SkillNameId> {
        let names = &self.pokemon_def(attack.card)?.attack_names;
        *names.get(usize::from(attack.attack.0))?
    }

    fn custom_effect(&self, id: CustomId) -> Option<CustomFn> {
        self.customs.get(&id).copied()
    }
}

/// 試験用のポケモン。[`TestPokemon::basic`] から作り、変えたいところだけを変える。
#[derive(Debug, Clone)]
pub struct TestPokemon {
    stage: Stage,
    evolves_from: Option<CardId>,
    named_as: Option<CardId>,
    hp: Hp,
    types: PokemonTypes,
    weakness: Option<Weakness>,
    resistance: Option<Resistance>,
    retreat: RetreatCost,
    attacks: Vec<Attack>,
    /// ワザごとの定義。並びは `attacks` と同じ。`None` ならダメージの表記だけから作る。
    defs: Vec<Option<AttackDef>>,
    /// ワザごとの、名前の ID。並びは `attacks` と同じ。
    attack_names: Vec<Option<SkillNameId>>,
    abilities: Vec<Ability>,
    ancient_trait: Vec<Passive>,
    prizes: PrizeCount,
    tags: CardTags,
}

impl TestPokemon {
    /// `pokemon_type` で HP が `hp` のたねポケモン。弱点、抵抗力、ワザは無く、
    /// にげるためのエネルギーは 1 個、とられるサイドは 1 枚。
    #[must_use]
    pub fn basic(pokemon_type: EnergyType, hp: u16) -> Self {
        Self {
            stage: Stage::Basic,
            evolves_from: None,
            named_as: None,
            hp: Hp(hp),
            types: pokemon_type.into(),
            ancient_trait: Vec::new(),
            weakness: None,
            resistance: None,
            retreat: RetreatCost(1),
            attacks: Vec::new(),
            defs: Vec::new(),
            attack_names: Vec::new(),
            abilities: Vec::new(),
            prizes: PrizeCount(1),
            tags: CardTags::default(),
        }
    }

    /// `stage` に進化したポケモンにし、`base` と同じ名前のポケモンから進化するようにする。
    #[must_use]
    pub fn evolves_from(self, stage: Stage, base: CardId) -> Self {
        Self {
            stage,
            evolves_from: Some(base),
            ..self
        }
    }

    /// 進化段階を変える。進化元は決めない（山札を埋める進化ポケモンなどに使う）。
    #[must_use]
    pub fn stage(self, stage: Stage) -> Self {
        Self { stage, ..self }
    }

    /// 名前を `other` と同じにする。`other` 自身は名前を変えていないこと。
    #[must_use]
    pub fn named_as(self, other: CardId) -> Self {
        Self {
            named_as: Some(other),
            ..self
        }
    }

    /// 2 つ目のタイプを足す。
    #[must_use]
    pub fn also_type(self, second: EnergyType) -> Self {
        let first = self.types.iter().next();
        Self {
            types: PokemonTypes::new(first.unwrap_or(second), Some(second)),
            ..self
        }
    }

    /// 自身が受ける効果 `effects` の古代能力を持たせる。[`TestPokemon::tags`] の後に呼ぶ。
    ///
    /// # Panics
    ///
    /// タグの組が正しくないとき（[`CardTags::new`]）。
    #[must_use]
    pub fn ancient_trait(self, effects: impl IntoIterator<Item = ContinuousEffect>) -> Self {
        let passives = effects.into_iter();
        let this = |effect| Passive::new(Recipients::This, effect);
        Self {
            ancient_trait: passives.map(this).collect(),
            ..self
                .clone()
                .tags(self.tags.iter().chain([CardTag::AncientTrait]))
        }
    }

    /// 弱点を `energy_type` の `×times` にする。
    #[must_use]
    pub fn weak_to(self, energy_type: EnergyType, times: u16) -> Self {
        let modifier = WeaknessModifier::Times(times);
        Self {
            weakness: Some(Weakness {
                energy_type,
                modifier,
            }),
            ..self
        }
    }

    /// 抵抗力を `energy_type` の `－minus` にする。
    #[must_use]
    pub fn resists(self, energy_type: EnergyType, minus: u16) -> Self {
        Self {
            resistance: Some(Resistance { energy_type, minus }),
            ..self
        }
    }

    /// にげるためのエネルギーの数を変える。
    #[must_use]
    pub fn retreat(self, count: u8) -> Self {
        Self {
            retreat: RetreatCost(count),
            ..self
        }
    }

    /// きぜつしたときに相手がとるサイドの枚数を変える。
    #[must_use]
    pub fn prizes(self, count: u8) -> Self {
        Self {
            prizes: PrizeCount(count),
            ..self
        }
    }

    /// 持ち主を `owner` にする。[`TestPokemon::tags`] の後に呼ぶ。
    #[must_use]
    pub fn owned_by(self, owner: OwnerId) -> Self {
        Self {
            tags: self.tags.owned_by(Some(owner)),
            ..self
        }
    }

    /// タグを `tags` にする。
    ///
    /// # Panics
    ///
    /// タグの組が正しくないとき（[`CardTags::new`]）。
    #[must_use]
    pub fn tags(self, tags: impl IntoIterator<Item = CardTag>) -> Self {
        Self {
            tags: CardTags::new(tags).expect("試験用のポケモンのタグの組"),
            ..self
        }
    }

    /// 必要なエネルギーが `cost` で、記号の無いダメージ `damage` のワザを、ワザの並びの最後に足す。
    #[must_use]
    pub fn attack(self, cost: &[EnergyType], damage: u16) -> Self {
        self.attack_marked(cost, damage, None)
    }

    /// ダメージの表記が `damage` と `mark`（`30＋` なら 30 と `Plus`）のワザを足す。
    #[must_use]
    pub fn attack_marked(self, cost: &[EnergyType], damage: u16, mark: Option<DamageMark>) -> Self {
        self.add_attack(cost, Some(Damage { base: damage, mark }))
    }

    /// ダメージの表記が無いワザを足す。
    #[must_use]
    pub fn attack_without_damage(self, cost: &[EnergyType]) -> Self {
        self.add_attack(cost, None)
    }

    /// 最後に足したワザの名前を `name` にする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn attack_name(mut self, name: &str) -> Self {
        let attack = self.attacks.last_mut().expect("先にワザを足す");
        name.clone_into(&mut attack.name);
        self
    }

    /// 最後に足したワザの、名前の ID を `name` にする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn attack_name_id(mut self, name: SkillNameId) -> Self {
        *self.attack_names.last_mut().expect("先にワザを足す") = Some(name);
        self
    }

    /// 最後に足したワザに、ダメージ以外の効果（段階 5）を持たせる。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn effect(mut self, effect: Effect) -> Self {
        self.last_def().effects = Some(effect);
        self
    }

    /// 最後に足したワザに、「ダメージを与える前に」の効果（段階 3）を持たせる。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn before_damage(mut self, effect: Effect) -> Self {
        self.last_def().before_damage = Some(effect);
        self
    }

    /// 最後に足したワザのダメージを、表記の数ではなく `damage` にする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn damage(mut self, damage: impl IntoIterator<Item = DamageSpec>) -> Self {
        self.last_def().damage = damage.into_iter().collect();
        self
    }

    /// 最後に足したワザの、段階 3〜5 を行う順を変える。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn order(mut self, order: AttackOrder) -> Self {
        self.last_def().order = order;
        self
    }

    /// 最後に足したワザを、`condition` を満たすときだけ使えるようにする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn usable_when(mut self, condition: Cond) -> Self {
        self.last_def().condition = Some(condition);
        self
    }

    /// 最後に足したワザを、先攻プレイヤーの最初の番でも使えるようにする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn usable_on_first_turn(mut self) -> Self {
        self.last_def().first_turn = FirstTurn::Allowed;
        self
    }

    /// 最後に足したワザを、VSTAR パワーにする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn vstar_power(mut self) -> Self {
        self.last_def().vstar_power = true;
        self
    }

    /// 最後に足したワザを、GX ワザにする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn gx_attack(mut self) -> Self {
        self.last_def().gx_attack = true;
        self
    }

    /// 最後に足したワザを、ベンチにいても使えるようにする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn usable_from_bench(mut self) -> Self {
        self.last_def().usable_from_bench = true;
        self
    }

    /// 最後に足したワザを、ねむりでも使えるようにする。
    ///
    /// # Panics
    ///
    /// まだワザを足していないとき。
    #[must_use]
    pub fn usable_asleep(mut self) -> Self {
        self.last_def().usable_asleep = true;
        self
    }

    /// 最後に足したワザの定義。表記だけで決まらないワザ（「×」）は、何もしない定義から始める。
    fn last_def(&mut self) -> &mut AttackDef {
        self.defs
            .last_mut()
            .expect("定義を持たせるワザが無い")
            .get_or_insert_with(AttackDef::default)
    }

    /// 場にいるかぎり `passives` が働く特性を、特性の並びの最後に足す。名前は「特性」と並び順。
    #[must_use]
    pub fn ability(mut self, passives: impl IntoIterator<Item = Passive>) -> Self {
        let name = format!("特性{}", self.abilities.len());
        self.abilities.push(Ability {
            name,
            passives: passives.into_iter().collect(),
            ..Ability::default()
        });
        self
    }

    /// 名前が `name` で、番の中の行動として `usage` を `limit` の回数まで使える特性を、
    /// 特性の並びの最後に足す。
    #[must_use]
    pub fn activated_ability(mut self, name: &str, limit: AbilityLimit, usage: UseEffect) -> Self {
        self.abilities.push(Ability {
            name: name.to_owned(),
            passives: Vec::new(),
            activated: Some(Activated { limit, usage }),
            ..Ability::default()
        });
        self
    }

    /// `when` の出来事に合わせて `effect` が働く特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn trigger(mut self, when: TriggerWhen, effect: Effect) -> Self {
        self.abilities.push(Ability {
            triggers: vec![Trigger { when, effect }],
            ..Ability::default()
        });
        self
    }

    /// `when` の行動のあとに宣言して `effect` を使える特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn declared(mut self, when: DeclaredWhen, effect: Effect) -> Self {
        self.abilities.push(Ability {
            declared: Some(Declared::new(when, effect)),
            ..Ability::default()
        });
        self
    }

    /// 最後に足した特性を、「何匹いても、重ならない」にする。
    #[must_use]
    pub fn triggers_once(mut self) -> Self {
        if let Some(ability) = self.abilities.last_mut() {
            ability.name = "重ならない".to_owned();
            ability.triggers_once = true;
        }
        self
    }

    /// 対戦準備でバトル場に出せる特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn active_in_setup(mut self) -> Self {
        let ability = Ability {
            active_in_setup: true,
            ..Ability::default()
        };
        self.abilities.push(ability);
        self
    }

    /// 条件を満たせば手札からベンチに出せる特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn benched_from_hand(mut self, condition: Cond) -> Self {
        self.abilities.push(Ability {
            benched_from_hand: Some(condition),
            ..Ability::default()
        });
        self
    }

    /// 名前が `name` で、手札にあるときに自身をトラッシュして `usage` を使える特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn activated_in_hand(mut self, name: &str, usage: UseEffect) -> Self {
        let cost = usage.cost.clone().unwrap_or(UseCost::DiscardThis);
        self.abilities.push(Ability {
            name: name.to_owned(),
            activated_in_hand: Some(Activated {
                limit: AbilityLimit::Unlimited,
                usage: usage.cost(cost),
            }),
            ..Ability::default()
        });
        self
    }

    /// 名前が `name` で、手札にあるときに `usage` を番に 1 回、同じ名前のカード全体で使える特性を、特性の並びの
    /// 最後に足す。
    #[must_use]
    pub fn activated_in_hand_once(mut self, name: &str, usage: UseEffect) -> Self {
        self.abilities.push(Ability {
            name: name.to_owned(),
            activated_in_hand: Some(Activated {
                limit: AbilityLimit::OncePerTurnByName,
                usage,
            }),
            ..Ability::default()
        });
        self
    }

    /// 名前が `name` で、サイドをとったときに、手札に加える前に `usage` を使える特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn activated_as_prize(mut self, name: &str, usage: UseEffect) -> Self {
        self.abilities.push(Ability {
            name: name.to_owned(),
            activated_as_prize: Some(usage),
            ..Ability::default()
        });
        self
    }

    /// 名前が `name` で、場にも手札にも無いときに `from` から `usage` を使える特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn activated_from(mut self, name: &str, from: UseFrom, usage: UseEffect) -> Self {
        let ability = match from {
            UseFrom::Discard => Ability {
                activated_in_discard: Some(usage),
                ..Ability::default()
            },
            UseFrom::Drawn => Ability {
                activated_when_drawn: Some(usage),
                ..Ability::default()
            },
            UseFrom::Prize => Ability {
                activated_as_prize: Some(usage),
                ..Ability::default()
            },
        };
        self.abilities.push(Ability {
            name: name.to_owned(),
            ..ability
        });
        self
    }

    /// 名前が `name` で、手札の `into` に進化する前に `effect` を使える特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn before_evolving(mut self, name: &str, into: CardId, effect: Effect) -> Self {
        self.abilities.push(Ability {
            name: name.to_owned(),
            before_evolving: Some(BeforeEvolving { into, effect }),
            ..Ability::default()
        });
        self
    }

    /// 「〜の効果によってしか場に出せない」特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn enters_only_by_replacing(mut self) -> Self {
        self.abilities.push(Ability {
            enters_only_by_replacing: true,
            ..Ability::default()
        });
        self
    }

    fn add_attack(mut self, cost: &[EnergyType], damage: Option<Damage>) -> Self {
        self.attacks.push(Attack {
            name: format!("ワザ{}", self.attacks.len()),
            cost: cost.to_vec(),
            damage,
        });
        self.defs.push(AttackDef::printed(damage));
        self.attack_names.push(None);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: CardId = CardId(1);
    const EVOLVED: CardId = CardId(2);
    const SAME_NAME: CardId = CardId(3);
    const ENERGY: CardId = CardId(4);

    fn catalog() -> TestCatalog {
        TestCatalog::new()
            .add_pokemon(BASE, TestPokemon::basic(EnergyType::Fire, 60))
            .add_pokemon(
                EVOLVED,
                TestPokemon::basic(EnergyType::Fire, 90)
                    .evolves_from(Stage::Stage1, BASE)
                    .retreat(2),
            )
            .add_pokemon(
                SAME_NAME,
                TestPokemon::basic(EnergyType::Water, 70).named_as(BASE),
            )
            .add_energy(ENERGY, EnergyType::Fire)
    }

    #[test]
    fn registered_cards_are_known_and_others_are_not() {
        let catalog = catalog();
        assert_eq!(
            catalog.kind(EVOLVED),
            Some(CardKind::Pokemon {
                stage: Stage::Stage1,
                retreat: RetreatCost(2)
            })
        );
        assert_eq!(
            catalog.kind(ENERGY),
            Some(CardKind::BasicEnergy {
                energy_type: EnergyType::Fire
            })
        );
        assert_eq!(catalog.pokemon(BASE).unwrap().hp, Hp(60));
        assert!(catalog.pokemon(ENERGY).is_none());
        let unknown = CardId(99);
        assert_eq!(catalog.kind(unknown), None);
        assert_eq!(catalog.name_id(unknown), None);
        assert_eq!(catalog.def_id(unknown), None);
    }

    #[test]
    fn evolution_matches_by_name() {
        let catalog = catalog();
        assert_eq!(catalog.name_id(SAME_NAME), catalog.name_id(BASE));
        assert_ne!(catalog.def_id(SAME_NAME), catalog.def_id(BASE));
        assert!(catalog.can_evolve_from(EVOLVED, BASE));
        // 名前が同じなら、別のカードからも進化できる。
        assert!(catalog.can_evolve_from(EVOLVED, SAME_NAME));
        assert!(!catalog.can_evolve_from(BASE, EVOLVED));
        assert!(!catalog.can_evolve_from(EVOLVED, ENERGY));
    }

    #[test]
    fn attacks_keep_the_order_they_were_added() {
        let catalog = TestCatalog::new().add_pokemon(
            BASE,
            TestPokemon::basic(EnergyType::Fire, 60)
                .attack(&[EnergyType::Fire], 30)
                .attack_without_damage(&[]),
        );
        let attacks = catalog.pokemon(BASE).unwrap().attacks;
        assert_eq!(attacks.len(), 2);
        assert_eq!(
            attacks[0].damage,
            Some(Damage {
                base: 30,
                mark: None
            })
        );
        assert_eq!(attacks[1].damage, None);
    }

    #[test]
    #[should_panic(expected = "2 度登録")]
    fn registering_the_same_id_twice_panics() {
        let _ = TestCatalog::new()
            .add_energy(ENERGY, EnergyType::Fire)
            .add_energy(ENERGY, EnergyType::Water);
    }
}
