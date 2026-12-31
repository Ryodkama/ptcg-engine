//! [`Situation`] から [`InformationSet`] を組み立てる。
//!
//! カードを 1 枚ずつ置いて [`UNKNOWN`] を含む状態を作り、最後に不変条件を確かめる。

use std::num::{NonZeroU8, NonZeroU32};
use std::sync::Arc;

use super::super::limits::{Excess, check_counts};
use super::super::saved::BrokenBase;
use super::super::{InformationSet, UNKNOWN, of, of_mut, sorted, subtract};
use super::{
    DeckSituation, DeclarableAbility, KnockOutSituation, LastAttackSituation, OpponentKnowledge,
    PokemonSituation, PrizeKnowledge, PrizeSituation, PublicSide, Scene, SeenCard, Situation,
    SituationError, SourceCard,
};
use crate::applied::{
    AppliedEffects, AppliedKind, Exempt, Origin, PlayerEffects, PlayerListeners, Recorded,
};
use crate::card::CardInstance;
use crate::catalog::{Ability, CardCatalog, CardTag, stadium_cards};
use crate::damage::DamageCounters;
use crate::effect::work;
use crate::history::{Happening, History, KnockOutRecord, UsedAttack, last_own_turn};
use crate::ids::{AbilityIndex, AttackIndex, CardId, CardIdx, PlayerId, PokemonId};
use crate::knockout::AttackKnockOut;
use crate::observe::PokemonEffect;
use crate::play::UsedAbilities;
use crate::state::{MAX_CARDS, MainActionParts};
use crate::trigger::Triggers;
use crate::turn::TurnInfo;
use crate::zones::{FieldPokemon, MAX_BENCH, PlayerZones, Zone};

/// 枠の数を決めるまでの、ベンチの枠の数。
#[expect(clippy::cast_possible_truncation, reason = "8 なので収まる")]
const MOST_BENCH: u8 = MAX_BENCH as u8;

impl Situation {
    /// 見えるものだけを残した対戦の様子を組み立てる。同じ場面の対戦から [`GameState::information_set`] で
    /// 作ったものと、カードの番号のほかは同じになる。
    ///
    /// [`GameState::information_set`]: crate::GameState::information_set
    ///
    /// # Errors
    ///
    /// 番の中の行動を選ぶ場面でないとき、書いたことどうしかカードの定義と合わないとき。どんな書き方でも
    /// panic しない。
    pub fn information_set(
        &self,
        catalog: Arc<dyn CardCatalog>,
    ) -> Result<InformationSet, SituationError> {
        self.build(catalog, &mut (0..=u16::MAX).map(CardIdx))
    }

    /// `numbers` は、置く順のカードの番号。
    pub(super) fn build(
        &self,
        catalog: Arc<dyn CardCatalog>,
        numbers: &mut dyn Iterator<Item = CardIdx>,
    ) -> Result<InformationSet, SituationError> {
        match self.scene {
            Scene::MainAction => {}
            scene @ (Scene::Setup | Scene::Resolving | Scene::Finished) => {
                return Err(SituationError::Scene(scene));
            }
        }
        let number =
            NonZeroU32::new(self.turn.number).ok_or(SituationError::Turn(self.turn.number))?;
        self.check_size()?;
        if self.config.max_decisions == Some(0) {
            return Err(SituationError::NoDecisions);
        }
        for (player, prizes) in [
            (self.me, &self.own.prizes),
            (self.me.opponent(), &self.opponent.prizes),
        ] {
            if prizes.count == 0 {
                return Err(SituationError::NoPrizes(player));
            }
        }
        let mut table = Table::new(self.me, number, catalog.as_ref(), numbers);
        table.place_own(self)?;
        table.place_opponent(self)?;
        let mut log = Log::default();
        let stadium_effect = self.turn.stadium_effect;
        let stadium_effect = stadium_effect.map(|card| table.find(card)).transpose()?;
        let turn = TurnInfo::in_progress(number, self.turn.first, &self.turn.used, stadium_effect);
        for (player, side) in table.sides(self) {
            table.record(player, side, turn, &mut log)?;
        }
        let triggers = table.opportunities(turn.player(), &self.turn.declarable_abilities)?;
        let ability_order = self.ability_order.iter();
        let ability_order = ability_order.map(|&seen| table.find_source(seen));
        let ability_order = ability_order.collect::<Result<_, _>>()?;
        let gone = table.next_pokemon_id;
        let parts = MainActionParts {
            cards: table.finish(),
            players: table.zones,
            turn,
            effects: log.effects,
            player_effects: log.player_effects,
            player_listeners: log.player_listeners,
            history: log.history,
            used_abilities: log.used_abilities,
            ability_order,
            setup_reports: PlayerId::ALL.map(|player| {
                if player == self.me {
                    self.own.public.setup
                } else {
                    self.opponent.public.setup
                }
            }),
            // 場を離れたポケモンの番号も、これから場に出るポケモンに振らない。
            next_pokemon_id: following(gone),
            triggers,
            tiebreaks: self.tiebreaks,
            config: self.config,
        };
        let base = parts.into_state_unchecked(catalog);
        let mut info = InformationSet::from_base(base, self.me).map_err(|error| match error {
            BrokenBase::NoBasicPokemon => SituationError::NoBasicPokemon,
            BrokenBase::Violations(violations) => SituationError::Contradiction(violations),
            BrokenBase::TooLarge(excess) => SituationError::TooLarge(excess),
            BrokenBase::Hidden(error) => SituationError::Hidden(error),
        })?;
        self.set_bench_capacities(&mut info)?;
        self.set_trims_first(&mut info)?;
        Ok(info)
    }

    /// ベンチの枠の数を、場のスタジアムと特性から決める。
    fn set_bench_capacities(&self, info: &mut InformationSet) -> Result<(), SituationError> {
        let sides = [
            (self.me, &self.own.public),
            (self.me.opponent(), &self.opponent.public),
        ];
        for (player, side) in sides {
            let actual = info.base.derived().bench_capacity(player);
            if let Some(written) = side.bench_capacity.filter(|&written| written != actual) {
                return Err(SituationError::BenchCapacity {
                    player,
                    written,
                    actual,
                });
            }
            let zones = info.base.zones_mut(player);
            if zones.bench().len() > usize::from(actual) {
                return Err(SituationError::BenchOverCapacity(player));
            }
            zones.set_bench_capacity(actual);
        }
        Ok(())
    }

    /// おたがいのベンチを減らすときに、どちらから選ぶかを決める。
    fn set_trims_first(&self, info: &mut InformationSet) -> Result<(), SituationError> {
        let sides = [
            (self.me, &self.own.public),
            (self.me.opponent(), &self.opponent.public),
        ];
        let written = |(player, side): (PlayerId, &PublicSide)| {
            side.trims_first.filter(|&first| first).map(|_| player)
        };
        let owner = info.base.derived().bench_stadium_owner();
        let first = owner.or_else(|| sides.into_iter().find_map(written));
        for (player, side) in sides {
            let is_first = first == Some(player);
            if side.trims_first.is_some_and(|written| written != is_first) {
                return Err(SituationError::TrimsFirst(player));
            }
            info.base.zones_mut(player).set_trims_first(is_first);
        }
        Ok(())
    }
}

impl Situation {
    /// 組み立てる前に、量の上限を確かめる。
    fn check_size(&self) -> Result<(), SituationError> {
        let sides = [&self.own.public, &self.opponent.public];
        let (mut records, mut effects) = (self.turn.declarable_abilities.len(), 0_usize);
        records = records.saturating_add(self.ability_order.len());
        for side in sides {
            let knocked_out = side.knock_outs.iter().map(|record| record.types.len());
            records = [
                side.knock_outs.len(),
                side.prizes_taken.len(),
                side.played.len(),
                side.once_per_game.len(),
                side.used_abilities.len(),
            ]
            .into_iter()
            .chain(knocked_out)
            .fold(records, usize::saturating_add);
            effects = side
                .field()
                .map(|pokemon| pokemon.effects.len())
                .chain([side.effects.len(), side.listeners.len()])
                .fold(effects, usize::saturating_add);
        }
        check_counts(records, effects).map_err(SituationError::TooLarge)?;
        // 深すぎる木は、写すだけでもスタックがあふれる。
        let mut applied = sides
            .into_iter()
            .flat_map(PublicSide::field)
            .flat_map(|pokemon| &pokemon.effects);
        let fits = applied.all(|applied| match &applied.effect {
            PokemonEffect::Continuous(_) | PokemonEffect::Ability(_) => true,
            PokemonEffect::Listener(trigger) => work(&trigger.effect).is_some(),
        });
        let mut listeners = sides.into_iter().flat_map(|side| &side.listeners);
        if fits && listeners.all(|listener| work(&listener.trigger.effect).is_some()) {
            Ok(())
        } else {
            Err(SituationError::TooLarge(Excess::EffectTree))
        }
    }
}

/// 両者の、受けている効果と、これまでに起きたこと。
#[derive(Default)]
struct Log {
    effects: AppliedEffects,
    player_effects: PlayerEffects,
    player_listeners: PlayerListeners,
    history: History,
    used_abilities: UsedAbilities,
}

/// カードを置いている途中の盤面。
struct Table<'a> {
    me: PlayerId,
    turn: NonZeroU32,
    catalog: &'a dyn CardCatalog,
    numbers: &'a mut dyn Iterator<Item = CardIdx>,
    /// 番号と、そのカード。置いた順。
    cards: Vec<(CardIdx, CardInstance)>,
    zones: [PlayerZones; 2],
    /// 場のポケモンごとの、上から順のカードと、付いているカード。
    field: [Vec<(PokemonId, Vec<CardIdx>)>; 2],
    next_pokemon_id: PokemonId,
}

/// 1 人の、まだ中身を決めていない所。
struct Gaps {
    prizes: Vec<Option<CardIdx>>,
    /// 山札の、上から順の中身。
    deck: Vec<Option<CardIdx>>,
}

impl Gaps {
    fn count(&self) -> usize {
        let slots = self.prizes.iter().chain(&self.deck);
        slots.filter(|slot| slot.is_none()).count()
    }
}

impl<'a> Table<'a> {
    fn new(
        me: PlayerId,
        turn: NonZeroU32,
        catalog: &'a dyn CardCatalog,
        numbers: &'a mut dyn Iterator<Item = CardIdx>,
    ) -> Self {
        Self {
            me,
            turn,
            catalog,
            numbers,
            cards: Vec::new(),
            zones: Default::default(),
            field: Default::default(),
            next_pokemon_id: PokemonId(0),
        }
    }

    /// 自分、相手の順の、両者に見えるもの。
    fn sides<'s>(&self, situation: &'s Situation) -> [(PlayerId, &'s PublicSide); 2] {
        [
            (self.me, &situation.own.public),
            (self.me.opponent(), &situation.opponent.public),
        ]
    }

    fn check_defined(&self, id: CardId) -> Result<(), SituationError> {
        match self.catalog.kind(id) {
            Some(_) if id != UNKNOWN => Ok(()),
            _ => Err(SituationError::UndefinedCard(id)),
        }
    }

    /// `id` のカードに、使う特性の `ability` 番があるか。
    fn check_ability(&self, id: CardId, ability: AbilityIndex) -> Result<(), SituationError> {
        self.check_defined(id)?;
        let found = self.catalog.abilities(id).get(usize::from(ability.0));
        let used = |found: &&Ability| {
            found.activated.is_some()
                || found.declared.is_some()
                || found.activated_in_hand.is_some()
        };
        match found.filter(used) {
            Some(_) => Ok(()),
            None => Err(SituationError::NoSuchAbility { id, ability }),
        }
    }

    /// `id` のカードに、`attack` 番のワザがあるか。どうぐに書かれているワザも含む。
    fn check_attack(&self, id: CardId, attack: AttackIndex) -> Result<(), SituationError> {
        self.check_defined(id)?;
        let attacks = match self.catalog.pokemon(id) {
            Some(stats) => stats.attacks,
            None => self.catalog.tool_attacks(id),
        };
        match attacks.get(usize::from(attack.0)) {
            Some(_) => Ok(()),
            None => Err(SituationError::NoSuchAttack { id, attack }),
        }
    }

    /// 今の番までの番の数。
    fn past_turn(&self, turn: u32) -> Result<NonZeroU32, SituationError> {
        NonZeroU32::new(turn)
            .filter(|&turn| turn <= self.turn)
            .ok_or(SituationError::Turn(turn))
    }

    /// `owner` のカードを 1 枚作る。`knows` は、知っているプレイヤー。
    fn card(
        &mut self,
        owner: PlayerId,
        id: CardId,
        knows: &[PlayerId],
    ) -> Result<CardIdx, SituationError> {
        self.check_defined(id)?;
        self.unchecked_card(owner, id, knows)
    }

    fn unchecked_card(
        &mut self,
        owner: PlayerId,
        id: CardId,
        knows: &[PlayerId],
    ) -> Result<CardIdx, SituationError> {
        let idx = self.numbers.next().ok_or(SituationError::TooManyCards)?;
        let mut card = CardInstance::new(id, owner);
        for &player in knows {
            card.set_known(player, true);
        }
        self.cards.push((idx, card));
        Ok(idx)
    }

    fn open_cards(
        &mut self,
        owner: PlayerId,
        ids: &[CardId],
    ) -> Result<Vec<CardIdx>, SituationError> {
        let ids = ids.iter();
        ids.map(|&id| self.card(owner, id, &PlayerId::ALL))
            .collect()
    }

    /// 最後に作ったカード。
    fn last_card(&mut self, change: impl FnOnce(&mut CardInstance)) {
        if let Some((_, card)) = self.cards.last_mut() {
            change(card);
        }
    }

    fn own_hand(&mut self, situation: &Situation) -> Result<(), SituationError> {
        for card in &situation.own.hand {
            let me = self.me;
            let idx = self.card(me, card.id, knowers(&me, card.known_to_opponent))?;
            of_mut(&mut self.zones, self.me).insert(Zone::Hand, idx);
        }
        Ok(())
    }

    fn place_own(&mut self, situation: &Situation) -> Result<(), SituationError> {
        let (me, own) = (self.me, &situation.own);
        for &id in &own.deck_list {
            self.check_defined(id)?;
        }
        self.public(me, &own.public)?;
        self.own_hand(situation)?;
        let gaps = self.known_piles(me, &own.prizes, &own.deck)?;
        let mine = self.cards.iter().map(|(_, card)| card);
        let mine = mine.filter(|card| card.owner() == me).map(CardInstance::id);
        let catalog = self.catalog;
        let theirs = situation.opponent.public.field();
        let given = theirs.flat_map(|pokemon| pokemon.tools.iter().copied());
        let given = given.filter(|&tool| is_flare_gear(catalog, tool));
        let seen = sorted(mine.chain(given));
        let placed = seen.len().saturating_add(gaps.count());
        let rest = subtract(sorted(own.deck_list.iter().copied()), seen)
            .map_err(|id| SituationError::MissingCard { owner: me, id })?;
        if rest.len() != gaps.count() {
            let listed = own.deck_list.len();
            return Err(SituationError::DeckSize { placed, listed });
        }
        self.fill(me, gaps, &rest)
    }

    fn place_opponent(&mut self, situation: &Situation) -> Result<(), SituationError> {
        let (them, theirs) = (self.me.opponent(), &situation.opponent);
        self.public(them, &theirs.public)?;
        for &id in &theirs.hand.known {
            let idx = self.card(them, id, &PlayerId::ALL)?;
            of_mut(&mut self.zones, them).insert(Zone::Hand, idx);
        }
        let too_many_known = |zone| SituationError::TooManyKnown { player: them, zone };
        let hand = size(theirs.hand.count)?
            .checked_sub(theirs.hand.known.len())
            .ok_or(too_many_known(Zone::Hand))?;
        let gaps = self.known_piles(them, &theirs.prizes, &theirs.deck)?;
        let hidden = hand.saturating_add(gaps.count());
        if self.cards.len().saturating_add(hidden) > MAX_CARDS {
            return Err(SituationError::TooManyCards);
        }
        let mut rest = theirs.unlocated.clone();
        for &id in &rest {
            self.check_defined(id)?;
        }
        if let Some(&id) = rest.get(hidden) {
            return Err(SituationError::MissingCard { owner: them, id });
        }
        rest.resize(hidden, UNKNOWN);
        let (in_hand, rest) = rest.split_at_checked(hand).unwrap_or_default();
        for &id in in_hand {
            let idx = self.unchecked_card(them, id, &[them])?;
            of_mut(&mut self.zones, them).insert(Zone::Hand, idx);
        }
        self.fill(them, gaps, rest)
    }

    /// 両者に見えるカードを置く。
    fn public(&mut self, player: PlayerId, side: &PublicSide) -> Result<(), SituationError> {
        let zones = of_mut(&mut self.zones, player);
        // 枠の数は、両者の場がそろってから決める（`set_bench_capacities`）。
        zones.set_bench_capacity(MOST_BENCH);
        for (number, pokemon) in side.field().enumerate() {
            let made = self.pokemon(player, pokemon)?;
            let zone = if number == 0 {
                Zone::Active
            } else {
                Zone::Bench
            };
            if !of_mut(&mut self.zones, player).insert_pokemon(zone, made) {
                return Err(SituationError::BenchOverCapacity(player));
            }
        }
        for idx in self.open_cards(player, &side.discard)? {
            of_mut(&mut self.zones, player).insert(Zone::Discard, idx);
        }
        for idx in self.open_cards(player, &side.lost_zone)? {
            of_mut(&mut self.zones, player).insert(Zone::LostZone, idx);
        }
        let stadium = side.stadium.map(|id| stadium_cards(self.catalog, id));
        for idx in self.open_cards(player, &stadium.unwrap_or_default())? {
            of_mut(&mut self.zones, player).insert(Zone::Stadium, idx);
        }
        if side.stadium_turned {
            of_mut(&mut self.zones, player).turn_stadium();
        }
        Ok(())
    }

    fn pokemon(
        &mut self,
        player: PlayerId,
        pokemon: &PokemonSituation,
    ) -> Result<FieldPokemon, SituationError> {
        let id = self.next_pokemon_id;
        self.next_pokemon_id = following(id);
        let card = self.card(player, pokemon.card, &PlayerId::ALL)?;
        let evolved_from = self.open_cards(player, &pokemon.evolved_from)?;
        let others = match pokemon.united_with.as_slice() {
            [] => self.catalog.union_parts(pokemon.card).get(1..),
            written => Some(written),
        };
        let united_with = self.open_cards(player, others.unwrap_or_default())?;
        let energies = self.open_cards(player, &pokemon.energies)?;
        let mut tools = Vec::new();
        for &tool in &pokemon.tools {
            // フレア団ハイパーギアは、相手がつけたカード。
            let owner = if is_flare_gear(self.catalog, tool) {
                player.opponent()
            } else {
                player
            };
            tools.push(self.card(owner, tool, &PlayerId::ALL)?);
        }
        let entered = pokemon.entered_turn;
        let entered = entered.map(|turn| self.past_turn(turn)).transpose()?;
        let mut made =
            FieldPokemon::new(card, id, entered).with_cards(&evolved_from, &energies, &tools);
        for other in united_with {
            made.unite(other);
        }
        made.set_devolved(pokemon.devolved);
        made.place_damage_counters(pokemon.damage_counters);
        *made.conditions_mut() = pokemon.conditions;
        of_mut(&mut self.field, player).push((id, made.cards().collect()));
        Ok(made)
    }

    /// 分かっているサイドと山札のカードを置く。
    fn known_piles(
        &mut self,
        player: PlayerId,
        prizes: &PrizeSituation,
        deck: &DeckSituation,
    ) -> Result<Gaps, SituationError> {
        let (me, them) = (self.me, self.me.opponent());
        let too_many_known = |zone| SituationError::TooManyKnown { player, zone };
        let mut prize_slots = vec![None; size(prizes.count)?];
        for place in &prizes.places {
            let (both, face_up) = match place.known_to {
                PrizeKnowledge::OnlyMe => (false, false),
                PrizeKnowledge::Both => (true, false),
                PrizeKnowledge::FaceUp => (true, true),
            };
            let idx = self.card(player, place.id, knowers(&me, both))?;
            self.last_card(|card| {
                card.set_placed(me, true);
                card.set_placed(them, both);
                card.set_face_up(face_up);
            });
            let slot = usize::try_from(place.slot).ok();
            let slot = slot.and_then(|slot| prize_slots.get_mut(slot));
            let slot = slot.filter(|slot| slot.is_none());
            *slot.ok_or(SituationError::PrizeSlot {
                player,
                slot: place.slot,
            })? = Some(idx);
        }
        let mut free = prize_slots.iter_mut().filter(|slot| slot.is_none());
        for &id in &prizes.known {
            let idx = self.card(player, id, &[me])?;
            *free.next().ok_or(too_many_known(Zone::Prizes))? = Some(idx);
        }
        let mut slots = vec![None; size(deck.count)?];
        let mut put = |from_top: u32, idx: CardIdx| {
            let slot = usize::try_from(from_top).ok();
            let slot = slot.and_then(|slot| slots.get_mut(slot));
            match slot.filter(|slot| slot.is_none()) {
                Some(slot) => *slot = Some(idx),
                None => return Err(SituationError::DeckPosition { player, from_top }),
            }
            Ok(())
        };
        for place in &deck.places {
            let knows: &[PlayerId] = match place.opponent {
                OpponentKnowledge::Nothing => &[me],
                OpponentKnowledge::Card
                | OpponentKnowledge::Place
                | OpponentKnowledge::Group(_) => &PlayerId::ALL,
            };
            let idx = self.card(player, place.id, knows)?;
            self.last_card(|card| {
                card.set_placed(me, true);
                match place.opponent {
                    OpponentKnowledge::Nothing | OpponentKnowledge::Card => {}
                    OpponentKnowledge::Place => card.set_placed(them, true),
                    OpponentKnowledge::Group(group) => card.set_group(them, Some(group)),
                }
            });
            put(place.from_top, idx)?;
        }
        for (number, group) in (1..).zip(&deck.groups) {
            let number = u8::try_from(number).ok().and_then(NonZeroU8::new);
            let number = number.filter(|_| group.from_top.len() == group.cards.len());
            let number = number.ok_or(SituationError::DeckGroups(player))?;
            for (&from_top, card) in group.from_top.iter().zip(&group.cards) {
                let idx = self.card(player, card.id, knowers(&me, card.known_to_opponent))?;
                self.last_card(|card| card.set_group(me, Some(number)));
                put(from_top, idx)?;
            }
        }
        let mut free = slots.iter_mut().filter(|slot| slot.is_none());
        for card in &deck.unplaced {
            let idx = self.card(player, card.id, knowers(&me, card.known_to_opponent))?;
            *free.next().ok_or(too_many_known(Zone::Deck))? = Some(idx);
        }
        Ok(Gaps {
            prizes: prize_slots,
            deck: slots,
        })
    }

    /// 残りのカード `rest` を、だれも知らないカードとしてサイドと山札に置く。
    fn fill(
        &mut self,
        player: PlayerId,
        gaps: Gaps,
        rest: &[CardId],
    ) -> Result<(), SituationError> {
        let mut rest = rest.iter();
        let mut filled = |slots: Vec<Option<CardIdx>>| -> Result<Vec<CardIdx>, SituationError> {
            let mut cards = Vec::with_capacity(slots.len());
            for slot in slots {
                cards.push(match slot {
                    Some(idx) => idx,
                    None => {
                        let id = rest.next().copied().unwrap_or(UNKNOWN);
                        self.unchecked_card(player, id, &[])?
                    }
                });
            }
            Ok(cards)
        };
        let (prizes, deck) = (filled(gaps.prizes)?, filled(gaps.deck)?);
        for idx in prizes {
            of_mut(&mut self.zones, player).insert(Zone::Prizes, idx);
        }
        // 山札は末尾が上。
        for idx in deck.into_iter().rev() {
            of_mut(&mut self.zones, player).insert(Zone::Deck, idx);
        }
        Ok(())
    }

    /// 前に見えたことのあるカード。相手のカードがどこにも見えなければ、見えない領域のどこかにあるとする。
    fn find(&mut self, seen: SeenCard) -> Result<CardIdx, SituationError> {
        self.find_except(seen, &[])
    }

    /// 場で働いている効果の出どころ。
    fn find_source(&mut self, seen: SeenCard) -> Result<CardIdx, SituationError> {
        if seen.pokemon.is_some() {
            return self.find(seen);
        }
        let SeenCard { owner, id, .. } = seen;
        let stadium = of(&self.zones, owner).stadium();
        let found = stadium.filter(|&card| self.find_in(&[card], id).is_some());
        found.ok_or(SituationError::MissingCard { owner, id })
    }

    /// [`Self::find`] と同じ。`taken` のカードは、ほかに無いときだけ選ぶ。
    fn find_except(
        &mut self,
        seen: SeenCard,
        taken: &[CardIdx],
    ) -> Result<CardIdx, SituationError> {
        let SeenCard { owner, id, pokemon } = seen;
        self.check_defined(id)?;
        let field = of(&self.field, owner);
        if let Some(number) = pokemon {
            let cards = field.get(usize::from(number));
            let cards = cards.map(|(_, cards)| cards.as_slice());
            let found = self.find_in(cards.unwrap_or_default(), id);
            return found.ok_or(SituationError::NoSuchPokemon {
                player: owner,
                pokemon: number,
            });
        }
        // 番号が無いのは、もう場にいないという意味なので、場は最後に探す。
        let found = self
            .cards
            .iter()
            .filter(|(_, card)| card.owner() == owner && card.id() == id)
            .min_by_key(|(idx, card)| {
                let on_field = field.iter().any(|(_, cards)| cards.contains(idx));
                (taken.contains(idx), on_field, !card.is_known_by(self.me))
            });
        let found = found.map(|&(idx, _)| idx);
        if let Some(idx) = found.filter(|idx| !taken.contains(idx)) {
            return Ok(idx);
        }
        let unknown = self
            .cards
            .iter_mut()
            .find(|(_, card)| card.owner() == owner && card.id() == UNKNOWN);
        if let Some((idx, card)) = unknown {
            card.assume(id);
            return Ok(*idx);
        }
        found.ok_or(SituationError::MissingCard { owner, id })
    }

    fn find_in(&self, cards: &[CardIdx], id: CardId) -> Option<CardIdx> {
        let has_id = |card: &CardIdx| {
            let made = self.cards.iter().find(|(idx, _)| idx == card);
            made.is_some_and(|(_, made)| made.id() == id)
        };
        cards.iter().copied().find(has_id)
    }

    fn origin(&mut self, source: SourceCard) -> Result<Origin, SituationError> {
        self.origin_except(source, &[])
    }

    fn origin_except(
        &mut self,
        source: SourceCard,
        taken: &[CardIdx],
    ) -> Result<Origin, SituationError> {
        Ok(match source {
            SourceCard::Attack(card) => Origin::Attack(self.find_except(card, taken)?),
            SourceCard::Ability(card) => Origin::Ability(self.find_except(card, taken)?),
            SourceCard::Trainer(card) => Origin::Trainer(self.find_except(card, taken)?),
            SourceCard::Tool(card) => Origin::Tool(self.find_except(card, taken)?),
            SourceCard::Energy(card) => Origin::Energy(self.find_except(card, taken)?),
        })
    }

    /// ワザか特性の効果 `source` を使ったポケモン。バトル場をはなれたら消える効果なので、出どころのカードの持ち主の
    /// バトルポケモン。退化などでカードだけが動いていることもあるので、`source` の番号は見ない。
    fn active_user(&self, source: SourceCard) -> Result<PokemonId, SituationError> {
        match source {
            SourceCard::Attack(card) | SourceCard::Ability(card) => {
                let (id, _) = self.user(card.owner, 0)?;
                Ok(*id)
            }
            SourceCard::Trainer(card) | SourceCard::Tool(card) | SourceCard::Energy(card) => {
                Err(SituationError::NoSuchPokemon {
                    player: card.owner,
                    pokemon: card.pokemon.unwrap_or(0),
                })
            }
        }
    }

    /// `player` の場の `pokemon` 番のポケモンと、そのときいちばん上にあったカード `id`。`pokemon` が無ければ、
    /// もう場にいないポケモン。
    fn past_user(
        &mut self,
        player: PlayerId,
        pokemon: Option<u8>,
        id: CardId,
    ) -> Result<(PokemonId, CardIdx), SituationError> {
        let anywhere = SeenCard {
            owner: player,
            id,
            pokemon: None,
        };
        let Some(number) = pokemon else {
            return Ok((self.next_pokemon_id, self.find(anywhere)?));
        };
        let (user, cards) = self.user(player, number)?;
        let (user, card) = (*user, self.find_in(cards, id));
        // 退化して、カードだけが場を離れていることもある。
        Ok((user, card.map_or_else(|| self.find(anywhere), Ok)?))
    }

    /// `player` の `number` 番の場のポケモンと、重なっているカード。
    fn user(
        &self,
        player: PlayerId,
        number: u8,
    ) -> Result<&(PokemonId, Vec<CardIdx>), SituationError> {
        let found = of(&self.field, player).get(usize::from(number));
        found.ok_or(SituationError::NoSuchPokemon {
            player,
            pokemon: number,
        })
    }

    /// `player` の、受けている効果と、これまでに起きたことを `log` に足す。
    fn record(
        &mut self,
        player: PlayerId,
        side: &PublicSide,
        turn: TurnInfo,
        log: &mut Log,
    ) -> Result<(), SituationError> {
        let ids: Vec<PokemonId> = of(&self.field, player).iter().map(|(id, _)| *id).collect();
        for (id, pokemon) in ids.into_iter().zip(side.field()) {
            self.record_pokemon(player, id, pokemon, turn, log)?;
        }
        for effect in &side.effects {
            let origin = self.origin(effect.source)?;
            let mut except = Exempt {
                by_gx_attack: effect.by_gx_attack,
                ..Exempt::default()
            };
            for &number in effect.except.iter().chain(&effect.sheltered) {
                let (id, _) = *self.user(player, number)?;
                if !except.all.contains(&id) {
                    except.all.push(id);
                }
                if effect.sheltered.contains(&number) && !except.sheltered.contains(&id) {
                    except.sheltered.push(id);
                }
            }
            let while_active = if effect.while_user_active {
                Some(self.active_user(effect.source)?)
            } else {
                None
            };
            let (passive, period) = (effect.effect.clone(), effect.period);
            let kept =
                log.player_effects
                    .restore(player, passive, period, origin, except, while_active);
            if !kept {
                return Err(SituationError::Turn(0));
            }
        }
        // 同時に働くときの順番は出どころのカードで選ぶので、同じ名前でも別のカードにする。
        let mut taken = Vec::new();
        for listener in &side.listeners {
            let origin = self.origin_except(listener.source, &taken)?;
            taken.push(origin.card());
            let (trigger, period) = (listener.trigger.clone(), listener.period);
            let listeners = &mut log.player_listeners;
            if !listeners.restore(player, trigger, period, origin) {
                return Err(SituationError::Turn(0));
            }
        }
        let knock_outs = side.knock_outs.iter();
        let mut knock_outs = knock_outs
            .map(|record| self.knock_out(player, record))
            .collect::<Result<Vec<_>, _>>()?;
        knock_outs.sort_by_key(|record| record.turn);
        let played = side.played.iter();
        let played = played.map(|&id| {
            self.find(SeenCard {
                owner: player,
                id,
                pokemon: None,
            })
        });
        let played = played.collect::<Result<Vec<_>, _>>()?;
        for &id in &side.once_per_game {
            self.check_defined(id)?;
        }
        let mut used_attack = |used: LastAttackSituation| {
            if let Some(id) = used.of {
                self.check_defined(id)?;
            }
            self.check_attack(used.of.unwrap_or(used.card), used.attack)?;
            let number = self.past_turn(used.turn)?;
            if !turn.is_turn_of(player, number) {
                let turn = used.turn;
                return Err(SituationError::AttackTurn { player, turn });
            }
            let (pokemon, card) = self.past_user(player, used.pokemon, used.card)?;
            Ok(UsedAttack {
                turn: number,
                pokemon,
                attack: used.attack,
                card: Some(card),
                of: used.of,
                by_gx_effect: used.by_gx_effect,
            })
        };
        // 先に使ったワザは、最後のワザと同じ番のもの。
        let last_turn = side.last_attack.map(|last| last.turn);
        let mut earlier = side.earlier_attacks.iter();
        if let Some(used) = earlier.find(|used| Some(used.turn) != last_turn) {
            let turn = used.turn;
            return Err(SituationError::AttackTurn { player, turn });
        }
        let earlier = side.earlier_attacks.iter().copied().map(&mut used_attack);
        let earlier = earlier.collect::<Result<Vec<_>, _>>()?;
        let attack = side.last_attack.map(used_attack).transpose()?;
        let mut once_per_game = side.once_per_game.clone();
        // 組み合わせるポケモンは、対戦中に 1 回の出し方でしか場に出ないので、場にいれば、もう出している。
        for pokemon in side.field() {
            let id = pokemon.card;
            let mut recorded = once_per_game.iter();
            let name = self.catalog.name_id(id);
            if !self.catalog.union_parts(id).is_empty()
                && !recorded.any(|&other| self.catalog.name_id(other) == name)
            {
                once_per_game.push(id);
            }
        }
        log.history.restore_player(
            turn,
            player,
            knock_outs,
            played,
            once_per_game,
            earlier.into_iter().chain(attack).collect(),
        );
        if side.vstar_power_used {
            log.history.record_vstar_power(player);
        }
        if side.gx_attack_used {
            log.history.record_gx_attack(player);
        }
        for taken in &side.prizes_taken {
            let number = self.past_turn(taken.turn)?;
            log.history.add_prizes(number, player, taken.count);
        }
        for used in &side.used_abilities {
            self.check_ability(used.card, used.ability)?;
            let (pokemon, card) = self.past_user(player, used.pokemon, used.card)?;
            log.used_abilities
                .record(player, Some(pokemon), card, used.ability);
        }
        Ok(())
    }

    fn record_pokemon(
        &mut self,
        owner: PlayerId,
        id: PokemonId,
        pokemon: &PokemonSituation,
        turn: TurnInfo,
        log: &mut Log,
    ) -> Result<(), SituationError> {
        for (happened, happening) in [
            (pokemon.moved_from_bench, Happening::MovedFromBench),
            (pokemon.healed, Happening::Healed),
            (
                pokemon.tool_attached_from_hand,
                Happening::ToolAttachedFromHand,
            ),
        ] {
            if happened {
                log.history.record(Some(turn), id, happening);
            }
        }
        let previous = NonZeroU32::new(turn.number().saturating_sub(1));
        for (happened, on, happening) in [
            (
                pokemon.moved_from_bench_last_turn,
                previous,
                Happening::MovedFromBench,
            ),
            (
                pokemon.retreated,
                last_own_turn(turn, owner),
                Happening::Retreated,
            ),
        ] {
            if happened {
                let on = on.ok_or(SituationError::Turn(0))?;
                log.history.add_record(on, id, happening);
            }
        }
        let taken = pokemon.attack_damage_taken;
        let in_active = pokemon.damaged_in_active;
        if (taken != DamageCounters::default() || in_active)
            && !log
                .history
                .restore_attack_damage(turn, owner, id, taken, in_active)
        {
            return Err(SituationError::Turn(0));
        }
        for effect in &pokemon.effects {
            let kind = match &effect.effect {
                PokemonEffect::Continuous(effect) => AppliedKind::Continuous(*effect),
                PokemonEffect::Listener(trigger) => AppliedKind::Listener(trigger.clone()),
                PokemonEffect::Ability(ability) => AppliedKind::Ability(ability.clone()),
            };
            let recorded = Recorded {
                kind: &kind,
                period: effect.period,
                origin: self.origin(effect.source)?,
                user: Some(effect.user),
                while_active: if effect.while_user_active {
                    Some(self.active_user(effect.source)?)
                } else {
                    None
                },
            };
            if !log.effects.restore(id, recorded) {
                return Err(SituationError::Turn(0));
            }
        }
        Ok(())
    }

    fn opportunities(
        &self,
        player: PlayerId,
        abilities: &[DeclarableAbility],
    ) -> Result<Triggers, SituationError> {
        let mut opportunities = Vec::with_capacity(abilities.len());
        for open in abilities {
            let holder = of(&self.field, player).get(usize::from(open.pokemon));
            let holder = holder
                .and_then(|(id, cards)| Some((*id, *cards.get(usize::from(open.inherited))?)));
            let (id, card) = holder.ok_or(SituationError::NoSuchPokemon {
                player,
                pokemon: open.pokemon,
            })?;
            let made = self.cards.iter().find(|&&(idx, _)| idx == card);
            if let Some((_, made)) = made {
                self.check_ability(made.id(), open.ability)?;
            }
            let energy = match open.energy {
                Some(slot) => {
                    let pokemon = of(&self.zones, player).field().find(|p| p.id() == id);
                    let energies = pokemon.map_or(&[][..], FieldPokemon::energies);
                    let energy = energies.get(usize::from(slot)).copied();
                    Some(energy.ok_or(SituationError::NoSuchPokemon {
                        player,
                        pokemon: open.pokemon,
                    })?)
                }
                None => None,
            };
            opportunities.push((id, card, open.ability, energy));
        }
        Ok(Triggers::with_opportunities(opportunities))
    }

    fn knock_out(
        &mut self,
        owner: PlayerId,
        record: &KnockOutSituation,
    ) -> Result<KnockOutRecord, SituationError> {
        let user_card = record.attack.and_then(|attack| attack.user_card);
        if let Some(id) = user_card {
            self.check_defined(id)?;
        }
        Ok(KnockOutRecord {
            turn: self.past_turn(record.turn)?,
            owner,
            card: self.find(SeenCard {
                owner,
                id: record.card,
                pokemon: None,
            })?,
            types: record.types.clone(),
            attack: record.attack.map(|attack| AttackKnockOut {
                user: attack.user,
                in_active: attack.in_active,
                more_prizes: attack.more_prizes,
                more_if_still_active: 0,
                user_card,
                at_full_hp: attack.at_full_hp,
                lost_by: None,
            }),
        })
    }

    /// 番号の順のカード。
    fn finish(&mut self) -> Vec<CardInstance> {
        let mut cards = std::mem::take(&mut self.cards);
        cards.sort_unstable_by_key(|&(idx, _)| idx);
        cards.into_iter().map(|(_, card)| card).collect()
    }
}

/// `me` が知っているカードを知っているプレイヤー。
fn knowers(me: &PlayerId, known_to_opponent: bool) -> &[PlayerId] {
    if known_to_opponent {
        &PlayerId::ALL
    } else {
        std::slice::from_ref(me)
    }
}

/// 領域の枚数。カードの数の上限を超えるものは、置き場を確保する前に断る。
fn size(count: u32) -> Result<usize, SituationError> {
    let count = usize::try_from(count).ok();
    count
        .filter(|&count| count <= MAX_CARDS)
        .ok_or(SituationError::TooManyCards)
}

fn following(id: PokemonId) -> PokemonId {
    PokemonId(id.0.saturating_add(1))
}

/// `id` がフレア団ハイパーギアか。相手のポケモンにつけるので、付いているポケモンの相手のカード。
fn is_flare_gear(catalog: &dyn CardCatalog, id: CardId) -> bool {
    catalog.tags(id).contains(CardTag::FlareGear)
}
