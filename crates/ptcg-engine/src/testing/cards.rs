//! 試験用のカードを登録する [`TestCatalog`]。

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::attack::{AttackDef, AttackOrder};
use crate::catalog::{
    Ability, Attack, CardCatalog, CardKind, Damage, DamageMark, Declared, DeclaredWhen, EnergyType,
    Hp, Passive, PokemonStats, PrizeCount, Resistance, RetreatCost, Stage, Trigger, TriggerWhen,
    Weakness, WeaknessModifier,
};
use crate::damage::DamageSpec;
use crate::effect::{CustomFn, CustomId, Effect};
use crate::ids::{AttackIndex, CardId, DefId, NameId};

/// 登録したカードだけを知っている、テスト用のカードの定義。
///
/// 名前の ID と効果の ID は、指定しなければカード ID と同じ値にする（どのカードも名前が違う）。
#[derive(Debug, Default)]
pub struct TestCatalog {
    cards: BTreeMap<CardId, TestCard>,
    customs: BTreeMap<CustomId, CustomFn>,
}

#[derive(Debug)]
enum TestCard {
    Pokemon(TestPokemon),
    Energy(EnergyType),
    /// どうぐかスタジアム。場にあるかぎり働く効果だけを持つ。
    Trainer(Vec<Passive>),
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
    pub fn add_pokemon(self, id: CardId, pokemon: TestPokemon) -> Self {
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

    /// `id` に、場にあるかぎり `passives` が働くどうぐかスタジアムを登録する。
    ///
    /// カードの種類（[`CardKind`]）はトレーナーズを使う Issue（#84）で足すので、まだ山札や場には置けない。
    /// 継続効果の出どころとして、派生値のテストだけが使う。
    ///
    /// # Panics
    ///
    /// `id` をもう登録しているとき。
    #[must_use]
    pub fn add_trainer(self, id: CardId, passives: impl IntoIterator<Item = Passive>) -> Self {
        self.register(id, TestCard::Trainer(passives.into_iter().collect()))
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
            TestCard::Energy(_) | TestCard::Trainer(_) => None,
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
            TestCard::Trainer(_) => return None,
        })
    }

    fn name_id(&self, id: CardId) -> Option<NameId> {
        let named_as = self.pokemon_def(id).and_then(|pokemon| pokemon.named_as);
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
            pokemon_type: pokemon.pokemon_type,
            weakness: pokemon.weakness,
            resistance: pokemon.resistance,
            attacks: &pokemon.attacks,
            prizes: pokemon.prizes,
        })
    }

    fn abilities(&self, id: CardId) -> &[Ability] {
        self.pokemon_def(id)
            .map_or(&[], |pokemon| pokemon.abilities.as_slice())
    }

    fn trainer_passives(&self, id: CardId) -> &[Passive] {
        match self.cards.get(&id) {
            Some(TestCard::Trainer(passives)) => passives,
            Some(TestCard::Pokemon(_) | TestCard::Energy(_)) | None => &[],
        }
    }

    fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
        let Some(from) = self.pokemon_def(evolution).and_then(|p| p.evolves_from) else {
            return false;
        };
        self.pokemon_def(base).is_some() && self.name_id(from) == self.name_id(base)
    }

    fn attack_def(&self, id: CardId, attack: AttackIndex) -> Option<&AttackDef> {
        self.pokemon_def(id)?
            .defs
            .get(usize::from(attack.0))?
            .as_ref()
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
    pokemon_type: EnergyType,
    weakness: Option<Weakness>,
    resistance: Option<Resistance>,
    retreat: RetreatCost,
    attacks: Vec<Attack>,
    /// ワザごとの定義。並びは `attacks` と同じ。`None` ならダメージの表記だけから作る。
    defs: Vec<Option<AttackDef>>,
    abilities: Vec<Ability>,
    prizes: PrizeCount,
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
            pokemon_type,
            weakness: None,
            resistance: None,
            retreat: RetreatCost(1),
            attacks: Vec::new(),
            defs: Vec::new(),
            abilities: Vec::new(),
            prizes: PrizeCount(1),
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

    /// 最後に足したワザの定義。表記だけで決まらないワザ（「×」）は、何もしない定義から始める。
    fn last_def(&mut self) -> &mut AttackDef {
        self.defs
            .last_mut()
            .expect("定義を持たせるワザが無い")
            .get_or_insert_with(AttackDef::default)
    }

    /// 場にいるかぎり `passives` が働く特性を、特性の並びの最後に足す。
    #[must_use]
    pub fn ability(mut self, passives: impl IntoIterator<Item = Passive>) -> Self {
        self.abilities.push(Ability {
            passives: passives.into_iter().collect(),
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
            declared: Some(Declared { when, effect }),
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
