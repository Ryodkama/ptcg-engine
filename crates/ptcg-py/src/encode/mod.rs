//! 観測と選べる行動を、数の配列にする（docs/design-runtime.md 4.5）。
//!
//! 答えるプレイヤーの観測と、そのプレイヤーの判断だけから作り、対戦の状態は受け取らない。カードの
//! 添字（`CardIdx`）は意味の無い番号なので、配列には出さず、同じ観測の中の行で指す。

mod cards;
mod effects;
mod rows;
mod schema;
mod vocabulary;

#[cfg(test)]
mod tests;

use ptcg_cards::{CardData, CardDb};
use ptcg_engine::{
    CardIdx, CardView, Choice, ChoicePurpose, CounterCondition, DecisionKind, EffectPrompt,
    HandSign, HiddenZone, Observation, OncePerTurn, PendingDecision, PlayerId, PlayerView,
    PokemonStatsView, PokemonView, SpecialCondition, WeaknessModifier,
};

use crate::hash::Fnv1a;

pub use cards::{card_features, card_number};
pub use schema::{SCHEMA_VERSION, Schema, schema};

use rows::{ActionRow, EntityRow, GlobalRow, HistoryRow, PokemonRow, ResolvingRow};
use schema::Column;
use vocabulary::{self as v, Zone};

/// 「無し」か「見えない」行。
const NO_ROW: i32 = -1;

/// 配列の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    /// 対戦全体。1 行。
    Globals,
    /// 見えているカード。場のポケモンが先頭に並ぶ。
    Entities,
    /// 場のポケモンの今の値。`entities` の先頭の行と、同じ順に並ぶ。
    Pokemon,
    /// 受けている効果。
    Effects,
    /// 解決している途中の効果。
    Resolving,
    /// きぜつ、使ったトレーナーズ、特性、ワザ。
    History,
    /// 選べる行動。
    Actions,
}

impl Table {
    /// すべての配列。
    pub const ALL: [Table; 7] = [
        Table::Globals,
        Table::Entities,
        Table::Pokemon,
        Table::Effects,
        Table::Resolving,
        Table::History,
        Table::Actions,
    ];

    /// Python での名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Table::Globals => "globals",
            Table::Entities => "entities",
            Table::Pokemon => "pokemon",
            Table::Effects => "effects",
            Table::Resolving => "resolving",
            Table::History => "history",
            Table::Actions => "actions",
        }
    }

    /// 1 行の値の数。
    #[must_use]
    pub fn width(self) -> usize {
        self.columns().len()
    }

    /// 幅をそろえるときに、足りない行を埋める 1 行。
    #[must_use]
    pub fn padding(self) -> Vec<i32> {
        let columns = self.columns().iter();
        columns.map(|column| column.meaning.padding()).collect()
    }

    fn columns(self) -> &'static [Column] {
        match self {
            Table::Globals => GlobalRow::COLUMNS,
            Table::Entities => EntityRow::COLUMNS,
            Table::Pokemon => PokemonRow::COLUMNS,
            Table::Effects => rows::EffectRow::COLUMNS,
            Table::Resolving => ResolvingRow::COLUMNS,
            Table::History => HistoryRow::COLUMNS,
            Table::Actions => ActionRow::COLUMNS,
        }
    }
}

/// 1 つの観測の配列。[`Encoding::fill`] のたびに、確保したメモリを使い回す。
#[derive(Debug, Clone, Default)]
pub struct Encoding {
    globals: Vec<i32>,
    entities: Vec<i32>,
    pokemon: Vec<i32>,
    effects: Vec<i32>,
    resolving: Vec<i32>,
    history: Vec<i32>,
    actions: Vec<i32>,
    /// 書いた `entities` の行の数。
    entity_count: i32,
    /// `CardIdx` ごとの `entities` の行と、カードの番号。書いている間だけ使う。
    places: Vec<Place>,
    /// 並べ替えるための置き場。カードの番号、領域の中の順、カード。
    sorted: Vec<(i32, Slot, CardView)>,
    /// もう選んだカードと、解決中の効果が持っているカード。書いている間だけ使う。
    picked: Vec<CardIdx>,
    held: Vec<CardIdx>,
}

/// 見えているカードの、行とカードの番号。
#[derive(Debug, Clone, Copy)]
struct Place {
    row: i32,
    card: i32,
}

/// 領域の中の順。分からなければ `at` は [`UNKNOWN_SLOT`] で、`min` と `max` がありうる範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Slot {
    at: i32,
    min: i32,
    max: i32,
}

impl Slot {
    const UNKNOWN: Self = Self::known(UNKNOWN_SLOT);

    const fn known(at: i32) -> Self {
        Self {
            at,
            min: at,
            max: at,
        }
    }
}

/// 見えないカード。
const NOWHERE: Place = Place {
    row: NO_ROW,
    card: 0,
};

impl Encoding {
    /// `table` の値。行を続けて並べる。
    #[must_use]
    pub fn values(&self, table: Table) -> &[i32] {
        match table {
            Table::Globals => &self.globals,
            Table::Entities => &self.entities,
            Table::Pokemon => &self.pokemon,
            Table::Effects => &self.effects,
            Table::Resolving => &self.resolving,
            Table::History => &self.history,
            Table::Actions => &self.actions,
        }
    }

    /// 選べる行動ごとの、内容から決まる値。並びの順の番号と違い、見えないカードの置き方だけが違う対戦の
    /// 間で比べられる。同じ値の行動は、同じカードの別の 1 枚を選ぶだけで、区別が要らない。
    pub(crate) fn action_keys(&self) -> impl Iterator<Item = i64> {
        let (globals, _) = self.globals.as_chunks();
        let purpose = globals.first().map(GlobalRow::read);
        let purpose = purpose.map_or(0, |row| row.decision_purpose);
        let (rows, _) = self.actions.as_chunks();
        rows.iter().map(ActionRow::read).map(move |action| {
            let mut hash = Fnv1a::new();
            let purpose = if action.purpose == 0 {
                purpose
            } else {
                action.purpose
            };
            for value in [action.action, action.number, purpose] {
                hash.add(&value.to_le_bytes());
            }
            for row in [action.source, action.target] {
                for value in self.whereabouts(row) {
                    hash.add(&value.to_le_bytes());
                }
            }
            i64::try_from(hash.finish() >> 1).unwrap_or(i64::MAX)
        })
    }

    /// `entities` の `row` 行目のカードと、その場所。手札などの中の順は、選ぶ意味を変えないので含めない。
    fn whereabouts(&self, row: i32) -> [i32; 6] {
        let (rows, _) = self.entities.as_chunks();
        let read = |row: i32| rows.get(usize::try_from(row).ok()?).map(EntityRow::read);
        let Some(card) = read(row) else {
            return [NO_ROW; 6];
        };
        // 場のポケモンだけは、同じカードでも別のもの。
        let field = [Zone::Active, Zone::Bench].map(v::zone_code);
        let pokemon = |row: &EntityRow| {
            if field.contains(&row.zone) {
                row.slot
            } else {
                NO_ROW
            }
        };
        let holder = read(card.holder);
        let (zone, slot) = holder.map_or((0, NO_ROW), |row| (row.zone, pokemon(&row)));
        [card.card, card.side, card.zone, pokemon(&card), zone, slot]
    }

    /// `observation` と、観測するプレイヤーが答える `decision` を書く。前の中身は消す。
    pub(crate) fn fill(
        &mut self,
        db: &CardDb,
        observation: &Observation,
        decision: Option<&PendingDecision>,
    ) {
        for values in [
            &mut self.globals,
            &mut self.entities,
            &mut self.pokemon,
            &mut self.effects,
            &mut self.resolving,
            &mut self.history,
            &mut self.actions,
        ] {
            values.clear();
        }
        self.entity_count = 0;
        self.places.clear();
        let index = |card: &CardView| card.idx();
        self.picked.clear();
        let picked = observation.picked().into_iter();
        self.picked
            .extend(picked.flat_map(|picked| picked.cards().iter().map(index)));
        self.held.clear();
        let resolving = observation.resolving().iter();
        self.held
            .extend(resolving.flat_map(|effect| effect.held().iter().map(index)));

        let turn = turn_number(observation);
        let me = observation.me();
        let sides = [me, me.opponent()].map(|player| Side {
            code: side(me, player),
            view: observation.player(player),
        });
        // 場のポケモンを先に並べ、付いているカードがその行を指せるようにする。
        for side in &sides {
            for (zone, slot, pokemon) in side.field() {
                self.add_pokemon(db, turn, side.code, zone, slot, pokemon);
            }
        }
        let mut holder = 0;
        for side in &sides {
            for (_, _, pokemon) in side.field() {
                self.add_attached(db, side.code, holder, pokemon);
                for effect in pokemon.effects() {
                    let row = rows::EffectRow {
                        side: side.code,
                        pokemon: holder,
                        user: effect.user().map_or(0, |user| self::side(me, user)),
                        ..effects::on_pokemon(db, turn, effect)
                    };
                    row.write(&mut self.effects);
                }
                holder += 1;
            }
        }
        for side in &sides {
            self.add_cards(db, side);
            for effect in side.view.effects() {
                let row = rows::EffectRow {
                    side: side.code,
                    pokemon: NO_ROW,
                    ..effects::on_player(db, turn, effect)
                };
                row.write(&mut self.effects);
            }
            for listener in side.view.listeners() {
                let row = rows::EffectRow {
                    side: side.code,
                    pokemon: NO_ROW,
                    user: side.code,
                    ..effects::of_player(db, turn, listener)
                };
                row.write(&mut self.effects);
            }
            self.add_history(db, turn, side);
        }
        self.add_resolving(db, observation);
        self.add_globals(db, observation, decision);
        if let Some(decision) = decision {
            self.add_actions(observation, decision);
        }
    }

    fn add_pokemon(
        &mut self,
        db: &CardDb,
        turn: i32,
        side: i32,
        zone: Zone,
        slot: i32,
        pokemon: &PokemonView,
    ) {
        let conditions = pokemon.conditions();
        let has = |condition| i32::from(conditions.has(condition));
        let counters = |condition| {
            conditions
                .inflicted_counters(condition)
                .map_or(-1, i32::from)
        };
        let entered = pokemon.entered_turn().map_or(0, number);
        let mut row = EntityRow {
            side,
            zone: v::zone_code(zone),
            slot,
            slot_min: slot,
            slot_max: slot,
            holder: NO_ROW,
            hp: pokemon.card().map_or(0, |card| printed_hp(db, card)),
            damage: number(pokemon.damage_counters().damage()),
            entered_turn: entered,
            entered_this_turn: i32::from(entered > 0 && entered == turn),
            poisoned: has(SpecialCondition::Poisoned),
            burned: has(SpecialCondition::Burned),
            asleep: has(SpecialCondition::Asleep),
            paralyzed: has(SpecialCondition::Paralyzed),
            confused: has(SpecialCondition::Confused),
            knocked_out: i32::from(pokemon.knocked_out()),
            poison_counters: counters(CounterCondition::Poisoned),
            burn_counters: counters(CounterCondition::Burned),
            confusion_counters: conditions.confusion_counters().map_or(-1, i32::from),
            sleep_coins: conditions.sleep_coins().map_or(-1, i32::from),
            paralyzed_turn: conditions.paralyzed_since().map_or(0, |t| number(t.get())),
            ..EntityRow::default()
        };
        for energy in pokemon.provided() {
            row.add_energy(energy.provides(), energy.units());
        }
        self.add_entity(db, pokemon.card(), row);
        pokemon_row(pokemon).write(&mut self.pokemon);
    }

    /// ポケモンに重なっているカードと、付いているカード。
    fn add_attached(&mut self, db: &CardDb, side: i32, holder: i32, pokemon: &PokemonView) {
        for (zone, cards) in [
            (Zone::EvolvedFrom, pokemon.evolved_from()),
            (Zone::United, pokemon.united_with()),
            (Zone::Energy, pokemon.energies()),
            (Zone::Tool, pokemon.tools()),
        ] {
            for (slot, &card) in (0..).zip(cards) {
                let slot = Slot::known(slot);
                self.add_entity(db, Some(card), plain_row(side, zone, slot, holder));
            }
        }
    }

    /// 場のポケモンのほかの領域。
    fn add_cards(&mut self, db: &CardDb, side: &Side<'_>) {
        let view = side.view;
        // 自分の手札だけは、並びのまま観測に入っている。
        if side.is_own() {
            self.add_ordered(db, side.code, Zone::Hand, view.hand().known());
        } else {
            self.add_unordered(db, side.code, Zone::Hand, view.hand());
        }
        // 2 枚を組み合わせたスタジアムは 2 行になる。はじめの行が、効果を使うときなどに指す行。
        let stadium = view.stadium().into_iter().chain(view.stadium_partner());
        for (slot, card) in (0..).zip(stadium) {
            let row = plain_row(side.code, Zone::Stadium, Slot::known(slot), NO_ROW);
            self.add_entity(db, Some(card), row);
        }
        self.add_ordered(db, side.code, Zone::Playing, view.playing());
        self.add_ordered(db, side.code, Zone::Discard, view.discard());
        self.add_ordered(db, side.code, Zone::Lost, view.lost_zone());
        self.add_unordered(db, side.code, Zone::Deck, view.deck());
        self.add_unordered(db, side.code, Zone::Prizes, view.prizes());
    }

    /// カードは動いていることがあり、観測にも添字が無いので、`entities` の行は指さない。ワザと特性を使った
    /// ポケモンがまだ場にいるときだけ、その行を指す。
    fn add_history(&mut self, db: &CardDb, turn: i32, side: &Side<'_>) {
        for knock_out in side.view.knock_outs() {
            let mut row = HistoryRow {
                record: KNOCKED_OUT,
                side: side.code,
                card: card_number(db, knock_out.card()),
                turn: number(knock_out.turn()),
                by_attack_damage: i32::from(knock_out.by_attack_damage()),
                pokemon: NO_ROW,
                index: -1,
                ..HistoryRow::default()
            };
            for &energy_type in knock_out.types() {
                row.add_type(energy_type);
            }
            row.write(&mut self.history);
        }
        for &card in side.view.played() {
            let row = HistoryRow {
                record: PLAYED,
                side: side.code,
                card: card_number(db, card),
                turn,
                pokemon: NO_ROW,
                index: -1,
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
        for used in side.view.used_abilities() {
            let row = HistoryRow {
                record: ABILITY_USED,
                side: side.code,
                card: card_number(db, used.card()),
                turn,
                pokemon: self.row_of(used.pokemon()),
                index: i32::from(used.ability().0),
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
        let earlier = side.view.earlier_attacks().iter().copied();
        let earlier = earlier.map(|used| (EARLIER_ATTACK_USED, used));
        let last = side.view.last_attack().map(|used| (ATTACK_USED, used));
        for (record, used) in earlier.chain(last) {
            let row = HistoryRow {
                record,
                side: side.code,
                card: card_number(db, used.card()),
                turn: number(used.turn()),
                pokemon: self.row_of(used.pokemon()),
                index: i32::from(used.attack().0),
                attack_card: card_number(db, used.of()),
                by_gx_effect: i32::from(used.by_gx_effect()),
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
        for &card in side.view.once_per_game() {
            let row = HistoryRow {
                record: ONCE_PER_GAME,
                side: side.code,
                card: card_number(db, card),
                pokemon: NO_ROW,
                index: -1,
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
        if side.view.vstar_power_used() {
            let row = HistoryRow {
                record: VSTAR_POWER_USED,
                side: side.code,
                pokemon: NO_ROW,
                index: -1,
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
        if side.view.gx_attack_used() {
            let row = HistoryRow {
                record: GX_ATTACK_USED,
                side: side.code,
                pokemon: NO_ROW,
                index: -1,
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
    }

    fn add_resolving(&mut self, db: &CardDb, observation: &Observation) {
        for effect in observation.resolving() {
            let (source, source_card) = effects::source(db, effect.source());
            let row = ResolvingRow {
                source,
                source_card,
                card: self.row_of(effect.card().map(CardView::idx)),
                attack: effect.attack().map_or(-1, |attack| i32::from(attack.0)),
                using_card: effect
                    .using()
                    .map_or(0, |attack| card_number(db, attack.card)),
                using_attack: effect
                    .using()
                    .map_or(-1, |attack| i32::from(attack.attack.0)),
                user: side(observation.me(), effect.user()),
            };
            row.write(&mut self.resolving);
        }
    }

    fn add_ordered(&mut self, db: &CardDb, side: i32, zone: Zone, cards: &[CardView]) {
        for (slot, &card) in (0..).zip(cards) {
            let slot = Slot::known(slot);
            self.add_entity(db, Some(card), plain_row(side, zone, slot, NO_ROW));
        }
    }

    /// 領域の中の順を、すべては知らないカード。観測の並びは、意味の無い `CardIdx` の順
    /// なので、カードの番号の順に並べ直す。位置を知っている山札とサイドのカードは、何枚目かを `slot` に入れる。
    /// 位置の組だけを知っているカードは、組の位置の範囲を入れる。
    fn add_unordered(&mut self, db: &CardDb, side: i32, zone: Zone, cards: &HiddenZone) {
        let is_face_up =
            |slot: Slot| u32::try_from(slot.at).is_ok_and(|slot| cards.face_up().contains(&slot));
        let mut sorted = std::mem::take(&mut self.sorted);
        sorted.clear();
        sorted.extend(
            cards
                .known()
                .iter()
                .map(|&card| (card_number(db, card.id()), slot_in(cards, card), card)),
        );
        sorted.sort_by_key(|&(number, slot, _)| (number, slot));
        for &(_, slot, card) in &sorted {
            let row = EntityRow {
                face_up: i32::from(is_face_up(slot)),
                ..plain_row(side, zone, slot, NO_ROW)
            };
            self.add_entity(db, Some(card), row);
        }
        self.sorted = sorted;
    }

    fn add_entity(&mut self, db: &CardDb, card: Option<CardView>, mut row: EntityRow) {
        let number = card.map_or(0, |card| card_number(db, card.id()));
        let place = Place {
            row: self.entity_count,
            card: number,
        };
        if let Some(card) = card {
            let index = usize::from(card.idx().0);
            if self.places.len() <= index {
                self.places.resize(index + 1, NOWHERE);
            }
            if let Some(slot) = self.places.get_mut(index) {
                *slot = place;
            }
            row.picked = i32::from(self.picked.contains(&card.idx()));
            row.held = i32::from(self.held.contains(&card.idx()));
        }
        row.card = number;
        row.write(&mut self.entities);
        self.entity_count += 1;
    }

    /// `card` の行の番号。無いか、見えていなければ [`NO_ROW`]。
    fn row_of(&self, card: Option<CardIdx>) -> i32 {
        card.map_or(NO_ROW, |card| self.place(card).row)
    }

    /// `card` の行。見えていなければ [`NOWHERE`]。
    fn place(&self, card: CardIdx) -> Place {
        let place = self.places.get(usize::from(card.0));
        place.copied().unwrap_or(NOWHERE)
    }

    fn add_globals(
        &mut self,
        db: &CardDb,
        observation: &Observation,
        decision: Option<&PendingDecision>,
    ) {
        let me = observation.me();
        let own = observation.player(me);
        let opponent = observation.player(me.opponent());
        let mut row = GlobalRow {
            turn: turn_number(observation),
            tiebreaks: i32::from(observation.tiebreaks()),
            own_hand: number(own.hand().count()),
            own_deck: number(own.deck().count()),
            own_prizes: number(own.prizes().count()),
            own_discard: number(own.discard().len()),
            own_lost_zone: number(own.lost_zone().len()),
            own_bench: number(own.bench().len()),
            own_bench_capacity: i32::from(own.bench_capacity()),
            own_has_basic: answer(own.setup().has_basic()),
            own_mulligans: i32::from(own.setup().mulligans()),
            opponent_hand: number(opponent.hand().count()),
            opponent_deck: number(opponent.deck().count()),
            opponent_prizes: number(opponent.prizes().count()),
            opponent_discard: number(opponent.discard().len()),
            opponent_lost_zone: number(opponent.lost_zone().len()),
            opponent_bench: number(opponent.bench().len()),
            opponent_bench_capacity: i32::from(opponent.bench_capacity()),
            opponent_has_basic: answer(opponent.setup().has_basic()),
            opponent_mulligans: i32::from(opponent.setup().mulligans()),
            decision_source: NO_ROW,
            decision_purpose_amount: -1,
            decision_remaining: -1,
            ..GlobalRow::default()
        };
        if let Some(turn) = observation.turn() {
            let used = |action| i32::from(turn.has_used(action));
            let stadium = turn.stadium_effect_used();
            row.turn_side = side(me, turn.player());
            row.first_side = side(me, turn.first_player());
            row.in_checkup = i32::from(turn.is_checkup());
            row.extra_turn = i32::from(turn.has_extra_turn());
            row.energy_attached = used(OncePerTurn::AttachEnergy);
            row.retreated = used(OncePerTurn::Retreat);
            row.supporter_played = used(OncePerTurn::PlaySupporter);
            row.stadium_played = used(OncePerTurn::PlayStadium);
            row.stadium_effect_used = i32::from(stadium.is_some());
            row.stadium_effect_card = stadium.map_or(0, |card| self.place(card).card);
        }
        let mut sides = PlayerId::ALL
            .map(|player| observation.player(player))
            .into_iter();
        row.stadium_turned = i32::from(sides.any(PlayerView::stadium_turned));
        row.first_attack = i32::from(observation.first_attack());
        if let Some(picked) = observation.picked() {
            row.effect_picker = side(me, picked.player());
            row.effect_picked = number(picked.count());
        }
        if let Some(decision) = decision {
            self.add_decision(db, &mut row, observation, decision);
        }
        if let Some(purpose) = observation.purpose() {
            add_purpose(&mut row, purpose);
        }
        row.write(&mut self.globals);
    }

    fn add_decision(
        &self,
        db: &CardDb,
        row: &mut GlobalRow,
        observation: &Observation,
        decision: &PendingDecision,
    ) {
        let kind = decision.kind();
        let picks = decision.picks();
        row.decision = v::decision_code(kind);
        row.picked = i32::from(picks.picked());
        row.min_picks = i32::from(picks.min());
        row.max_picks = i32::from(picks.max());
        let source = match kind {
            DecisionKind::ChooseTurnOrder
            | DecisionKind::FirstTurnCard
            | DecisionKind::Mulligan
            | DecisionKind::SetupActive
            | DecisionKind::SetupBench
            | DecisionKind::MainAction
            | DecisionKind::CheckupBefore
            | DecisionKind::DeclaredAbility
            | DecisionKind::TakenPrizes
            | DecisionKind::SecondAttack => return,
            DecisionKind::MulliganExtraDraw { max: count }
            | DecisionKind::RetreatEnergy { cost: count }
            | DecisionKind::TakePrize { count }
            | DecisionKind::TrimBench { count }
            | DecisionKind::TrimTools { count } => {
                row.decision_number = i32::from(count);
                return;
            }
            DecisionKind::NewActive { reason } => {
                row.decision_reason = v::new_active_code(reason);
                return;
            }
            DecisionKind::TriggerOrder { timing } => {
                row.decision_timing = v::timing_code(timing);
                return;
            }
            DecisionKind::DrawnCard { card } => card,
            DecisionKind::UseCost { source, count } => {
                row.decision_number = i32::from(count);
                source
            }
            DecisionKind::EffectChoice { source, prompt } => {
                row.decision_prompt = v::prompt_code(prompt);
                row.decision_number = match prompt {
                    EffectPrompt::Option { count } => i32::from(count),
                    EffectPrompt::Reflip { heads, tails } => {
                        row.decision_coins = number(heads.saturating_add(tails));
                        number(heads)
                    }
                    EffectPrompt::Prize { player } => i32::from(player != observation.me()),
                    EffectPrompt::Cards
                    | EffectPrompt::Pokemon
                    | EffectPrompt::Order
                    | EffectPrompt::Attack
                    | EffectPrompt::YesNo
                    | EffectPrompt::PokemonType
                    | EffectPrompt::CoinFace => 0,
                    EffectPrompt::RockPaperScissors { round } => number(round),
                    EffectPrompt::Hp { name } => {
                        row.decision_name = card_number(db, name.0);
                        0
                    }
                };
                source
            }
        };
        let source = self.place(source);
        row.decision_source = source.row;
        row.decision_source_card = source.card;
    }

    fn add_actions(&mut self, observation: &Observation, decision: &PendingDecision) {
        let own = observation.player(observation.me());
        let active = own.active().and_then(PokemonView::card);
        let active = active.map_or(NOWHERE, |card| self.place(card.idx()));
        let stadiums = PlayerId::ALL.map(|player| observation.player(player).stadium());
        let stadium = stadiums.into_iter().flatten().next();
        let stadium = stadium.map_or(NOWHERE, |card| self.place(card.idx()));
        // 選ぶサイドの持ち主。
        let prizes = if let DecisionKind::EffectChoice {
            prompt: EffectPrompt::Prize { player },
            ..
        } = decision.kind()
        {
            observation.player(player)
        } else {
            own
        };
        let prize = |slot: u8| {
            let mut placed = prizes.prizes().positions().iter();
            let found = placed.find(|place| place.from_top() == u32::from(slot));
            found.map(|place| place.card().idx())
        };
        let mut purposes = observation
            .purpose()
            .map_or(&[][..], ChoicePurpose::by_choice)
            .iter();
        for &choice in decision.choices() {
            let (source, target, number) = match choice {
                Choice::GoFirst
                | Choice::GoSecond
                | Choice::EndTurn
                | Choice::Done
                | Choice::Yes
                | Choice::No
                | Choice::OtherNumber => (NOWHERE, NOWHERE, None),
                Choice::Count(number) | Choice::Option(number) => {
                    (NOWHERE, NOWHERE, Some(number.into()))
                }
                // グー、チョキ、パーの順。
                Choice::HandSign(sign) => (
                    NOWHERE,
                    NOWHERE,
                    Some(match sign {
                        HandSign::Rock => 0,
                        HandSign::Scissors => 1,
                        HandSign::Paper => 2,
                    }),
                ),
                Choice::Number(number) => (NOWHERE, NOWHERE, Some(number)),
                Choice::PrizeSlot(slot) => {
                    let card = prize(slot).map_or(NOWHERE, |card| self.place(card));
                    (card, NOWHERE, Some(slot.into()))
                }
                Choice::Card(card)
                | Choice::PlayBasic { card }
                | Choice::Play { card }
                | Choice::PlayTogether { card }
                | Choice::PlayTurned { card }
                | Choice::UseInDiscard { card } => (self.place(card), NOWHERE, None),
                Choice::Evolve { card, target }
                | Choice::Attach {
                    energy: card,
                    to: target,
                }
                | Choice::AttachTool {
                    tool: card,
                    to: target,
                } => (self.place(card), self.place(target), None),
                Choice::Retreat => (active, NOWHERE, None),
                Choice::Attack { attack } => (active, NOWHERE, Some(attack.0.into())),
                Choice::AttackOf { card, attack } => {
                    (self.place(card), NOWHERE, Some(attack.0.into()))
                }
                Choice::BenchAttack {
                    pokemon,
                    of,
                    attack,
                } => {
                    let of = of.map_or(NOWHERE, |of| self.place(of));
                    (self.place(pokemon), of, Some(attack.0.into()))
                }
                Choice::UseAbility { pokemon, ability } => {
                    (self.place(pokemon), NOWHERE, Some(ability.0.into()))
                }
                Choice::UseStadium => (stadium, NOWHERE, None),
                Choice::DiscardFossil { pokemon } => (self.place(pokemon), NOWHERE, None),
            };
            let row = ActionRow {
                action: v::action_code(choice),
                source: source.row,
                target: target.row,
                source_card: source.card,
                target_card: target.card,
                number: number.map_or(-1, i32::from),
                purpose: purposes
                    .next()
                    .map_or(0, |&purpose| v::purpose_code(purpose)),
            };
            row.write(&mut self.actions);
        }
    }
}

fn add_purpose(row: &mut GlobalRow, purpose: &ChoicePurpose) {
    let mut uses = purpose.uses().iter();
    if let Some(first) = uses.next() {
        row.decision_purpose = v::purpose_code(first.purpose());
        row.decision_purpose_amount = first.amount().map_or(-1, number);
    }
    let mut next = || {
        uses.next()
            .map_or(0, |used| v::purpose_code(used.purpose()))
    };
    row.decision_purpose_second = next();
    row.decision_purpose_third = next();
    row.decision_remaining = purpose.remaining().map_or(-1, number);
}

/// 領域の中の順を知らない。
const UNKNOWN_SLOT: i32 = -1;

/// 1 人のプレイヤーの領域。
struct Side<'a> {
    code: i32,
    view: &'a PlayerView,
}

impl<'a> Side<'a> {
    fn is_own(&self) -> bool {
        self.code == OWN
    }

    /// 場のポケモンと、その領域、領域の中の順。
    fn field(&self) -> impl Iterator<Item = (Zone, i32, &'a PokemonView)> + use<'a> {
        let active = self.view.active().into_iter();
        let bench = (0..).zip(self.view.bench());
        active
            .map(|pokemon| (Zone::Active, 0, pokemon))
            .chain(bench.map(|(slot, pokemon)| (Zone::Bench, slot, pokemon)))
    }
}

/// `cards` の中の `card` の順について、分かっていること。
fn slot_in(cards: &HiddenZone, card: CardView) -> Slot {
    let mut positions = cards.positions().iter();
    if let Some(position) = positions.find(|position| position.card() == card) {
        return Slot::known(number(position.from_top()));
    }
    let mut groups = cards.groups().iter();
    let range = groups
        .find(|group| group.cards().contains(&card))
        .and_then(|group| group.from_top().first().zip(group.from_top().last()));
    range.map_or(Slot::UNKNOWN, |(&min, &max)| Slot {
        min: number(min),
        max: number(max),
        ..Slot::UNKNOWN
    })
}

fn plain_row(side: i32, zone: Zone, slot: Slot, holder: i32) -> EntityRow {
    EntityRow {
        side,
        zone: v::zone_code(zone),
        slot: slot.at,
        slot_min: slot.min,
        slot_max: slot.max,
        holder,
        ..EntityRow::default()
    }
}

/// 場のポケモンの今の値。準備の間は 0 で、行はある。
fn pokemon_row(pokemon: &PokemonView) -> PokemonRow {
    let turn = pokemon.this_turn();
    let mut row = PokemonRow {
        healed: i32::from(turn.healed()),
        moved_from_bench: i32::from(turn.moved_from_bench()),
        moved_from_bench_last_turn: i32::from(turn.moved_from_bench_last_turn()),
        retreated: i32::from(turn.retreated()),
        tool_attached_from_hand: i32::from(turn.tool_attached_from_hand()),
        coins_reflipped: i32::from(turn.coins_reflipped()),
        attack_damage_taken: i32::from(turn.attack_damage_taken().0).saturating_mul(10),
        damaged_in_active: i32::from(turn.damaged_in_active()),
        attack0_cost: -1,
        attack1_cost: -1,
        attack2_cost: -1,
        attack3_cost: -1,
        ..PokemonRow::default()
    };
    if let Some(stats) = pokemon.stats() {
        add_stats(&mut row, stats);
    }
    row
}

fn add_stats(row: &mut PokemonRow, stats: &PokemonStatsView) {
    row.known = 1;
    row.max_hp = stats.max_hp().map_or(0, |hp| i32::from(hp.0));
    row.retreat = stats.retreat_cost().map_or(0, |cost| i32::from(cost.0));
    if let Some(weakness) = stats.weakness() {
        row.weakness_type = v::energy_type_code(weakness.energy_type);
        match weakness.modifier {
            WeaknessModifier::Times(times) => row.weakness_times = i32::from(times),
            WeaknessModifier::Plus(plus) => row.weakness_plus = i32::from(plus),
        }
    }
    if let Some(resistance) = stats.resistance() {
        row.resistance_type = v::energy_type_code(resistance.energy_type);
        row.resistance_minus = i32::from(resistance.minus);
    }
    row.abilities_active = i32::from(stats.abilities_active());
    row.tools_active = i32::from(stats.tools_active());
    for &energy_type in stats.types() {
        row.add_type(energy_type);
    }
    let costs = [
        &mut row.attack0_cost,
        &mut row.attack1_cost,
        &mut row.attack2_cost,
        &mut row.attack3_cost,
    ];
    for (cost, &count) in costs.into_iter().zip(stats.attack_costs()) {
        *cost = i32::from(count);
    }
}

fn printed_hp(db: &CardDb, card: CardView) -> i32 {
    match db.get(card.id()) {
        Some(CardData::Pokemon(pokemon)) => i32::from(pokemon.hp.0),
        Some(CardData::Trainer(trainer)) => {
            (trainer.fossil.as_ref()).map_or(0, |fossil| i32::from(fossil.hp.0))
        }
        Some(CardData::BasicEnergy(_) | CardData::SpecialEnergy(_)) | None => 0,
    }
}

/// 語彙 [`v::SIDE`] の番号。
const OWN: i32 = 1;
const OPPONENT: i32 = 2;

fn side(me: PlayerId, player: PlayerId) -> i32 {
    if player == me { OWN } else { OPPONENT }
}

/// 語彙 [`v::HISTORY`] の番号。
const KNOCKED_OUT: i32 = 1;
const PLAYED: i32 = 2;
const ABILITY_USED: i32 = 3;
const ATTACK_USED: i32 = 4;
const ONCE_PER_GAME: i32 = 5;
const VSTAR_POWER_USED: i32 = 6;
const GX_ATTACK_USED: i32 = 7;
const EARLIER_ATTACK_USED: i32 = 8;

/// 語彙 [`v::ANSWER`] の番号。
fn answer(answer: Option<bool>) -> i32 {
    match answer {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    }
}

fn turn_number(observation: &Observation) -> i32 {
    observation.turn().map_or(0, |turn| number(turn.number()))
}

/// 配列の値にする。収まらない数は上限で止める。
fn number(value: impl TryInto<i32>) -> i32 {
    value.try_into().unwrap_or(i32::MAX)
}
