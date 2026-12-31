//! 対戦にあるカードについて、定義から先に引いておいたこと。
//!
//! 定義を引くには、動的な呼び出しと、ID からの位置の検索が要る。同じカードを何度も調べるので、対戦に加わる
//! ときに 1 回だけ引いて表にする。

use super::{CardCatalog, CardKind, CardTags};
use crate::ids::{CardId, DefId, NameId};

/// カード 1 種類について、引いておいたこと。`has_` は、その定義があるか。無いときに、引かずに済ませる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Facts {
    id: CardId,
    pub(super) kind: Option<CardKind>,
    pub(super) name_id: Option<NameId>,
    pub(super) def_id: Option<DefId>,
    pub(super) tags: CardTags,
    pub(super) reads_counts: bool,
    pub(super) has_pokemon: bool,
    pub(super) has_abilities: bool,
    pub(super) has_trainer_passives: bool,
    pub(super) has_trainer_triggers: bool,
    pub(super) has_trainer_effect: bool,
    pub(super) has_special_energy: bool,
    pub(super) has_union_parts: bool,
}

impl Facts {
    fn of(catalog: &dyn CardCatalog, id: CardId) -> Self {
        Self {
            id,
            kind: catalog.kind(id),
            name_id: catalog.name_id(id),
            def_id: catalog.def_id(id),
            tags: catalog.tags(id),
            reads_counts: catalog.reads_counts(id),
            has_pokemon: catalog.pokemon(id).is_some(),
            has_abilities: !catalog.abilities(id).is_empty(),
            has_trainer_passives: !catalog.trainer_passives(id).is_empty(),
            has_trainer_triggers: !catalog.trainer_triggers(id).is_empty(),
            has_trainer_effect: catalog.trainer_effect(id).is_some(),
            has_special_energy: catalog.special_energy(id).is_some(),
            has_union_parts: !catalog.union_parts(id).is_empty(),
        }
    }
}

/// 置き場の数。`u8` の番号で、範囲を確かめずに引けるようにする。
const SLOTS: usize = 256;

/// 対戦にあるカードの [`Facts`] の表。カードの ID で引く。
#[derive(Clone)]
pub(super) struct FactTable {
    slots: [Option<Facts>; SLOTS],
    len: usize,
}

impl FactTable {
    pub(super) fn new() -> Self {
        Self {
            slots: [None; SLOTS],
            len: 0,
        }
    }

    /// 探し始める場所。同じ弾のカードは ID が続くので、下の桁だけでほとんど重ならない。
    #[inline]
    fn start(id: CardId) -> u8 {
        let [low, ..] = id.0.to_le_bytes();
        low
    }

    #[inline]
    #[allow(clippy::indexing_slicing, reason = "`u8` は、必ず置き場の数より小さい")]
    fn slot(&self, at: u8) -> Option<&Facts> {
        self.slots[usize::from(at)].as_ref()
    }

    /// `id` のカードについて引いておいたこと。表に無ければ `None`。
    #[inline]
    pub(super) fn get(&self, id: CardId) -> Option<&Facts> {
        let mut at = Self::start(id);
        // 半分は空いているので、必ず終わる。
        loop {
            let facts = self.slot(at)?;
            if facts.id == id {
                return Some(facts);
            }
            at = at.wrapping_add(1);
        }
    }

    /// 半分まで埋まっていて、もう入れないか。
    pub(super) fn is_full(&self) -> bool {
        self.len * 2 >= SLOTS
    }

    /// 表に無いカード `id` を入れる。いっぱいなら何もせず、使うたびに定義から引く。
    pub(super) fn insert(&mut self, catalog: &dyn CardCatalog, id: CardId) {
        if self.is_full() {
            return;
        }
        let mut at = Self::start(id);
        while self.slot(at).is_some() {
            at = at.wrapping_add(1);
        }
        if let Some(slot) = self.slots.get_mut(usize::from(at)) {
            *slot = Some(Facts::of(catalog, id));
            self.len += 1;
        }
    }

    /// 引いておいたことが、すべて今の定義と同じか。
    pub(super) fn matches(&self, catalog: &dyn CardCatalog) -> bool {
        let mut facts = self.slots.iter().flatten();
        facts.all(|facts| *facts == Facts::of(catalog, facts.id))
    }
}
