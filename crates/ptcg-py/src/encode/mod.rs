//! 観測と選べる行動を、数の配列にする（docs/design-runtime.md 4.5）。
//!
//! 答えるプレイヤーの観測と、そのプレイヤーの判断だけから作り、対戦の状態は受け取らない。カードの
//! 添字（`CardIdx`）はデッキの並びの順なので、配列には出さず、同じ対戦の中の行で指す。

mod cards;
mod effects;
mod rows;
mod schema;
mod vocabulary;

#[cfg(test)]
mod tests;

use ptcg_cards::{CardData, CardDb};
use ptcg_engine::{
    CardIdx, CardView, Choice, CounterCondition, DecisionKind, EffectPrompt, HiddenZone,
    Observation, OncePerTurn, PendingDecision, PlayerId, PlayerView, PokemonView, SpecialCondition,
};

use crate::hash::Fnv1a;

pub use cards::{card_features, card_number};
pub use schema::{SCHEMA_VERSION, Schema, schema};

use rows::{ActionRow, EntityRow, GlobalRow, HistoryRow};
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
    /// 受けている効果。
    Effects,
    /// きぜつと、使ったトレーナーズ。
    History,
    /// 選べる行動。
    Actions,
}

impl Table {
    /// すべての配列。
    pub const ALL: [Table; 5] = [
        Table::Globals,
        Table::Entities,
        Table::Effects,
        Table::History,
        Table::Actions,
    ];

    /// Python での名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Table::Globals => "globals",
            Table::Entities => "entities",
            Table::Effects => "effects",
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
            Table::Effects => rows::EffectRow::COLUMNS,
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
    effects: Vec<i32>,
    history: Vec<i32>,
    actions: Vec<i32>,
    /// 書いた `entities` の行の数。
    entity_count: i32,
    /// `CardIdx` ごとの `entities` の行と、カードの番号。書いている間だけ使う。
    places: Vec<Place>,
    /// 並べ替えるための置き場。カードの番号、領域の中の順、カード。
    sorted: Vec<(i32, Slot, CardView)>,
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
            Table::Effects => &self.effects,
            Table::History => &self.history,
            Table::Actions => &self.actions,
        }
    }

    /// 選べる行動ごとの、内容から決まる値。並びの順の番号と違い、見えないカードの置き方だけが違う対戦の
    /// 間で比べられる。同じ値の行動は、同じカードの別の 1 枚を選ぶだけで、区別が要らない。
    pub(crate) fn action_keys(&self) -> impl Iterator<Item = i64> {
        let (rows, _) = self.actions.as_chunks();
        rows.iter().map(ActionRow::read).map(|action| {
            let mut hash = Fnv1a::new();
            for value in [action.action, action.number] {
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
            &mut self.effects,
            &mut self.history,
            &mut self.actions,
        ] {
            values.clear();
        }
        self.entity_count = 0;
        self.places.clear();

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
            self.add_history(db, turn, side);
        }
        self.add_globals(observation, decision);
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
            paralyzed_turn: conditions.paralyzed_since().map_or(0, |t| number(t.get())),
            ..EntityRow::default()
        };
        for energy in pokemon.provided() {
            row.add_energy(energy.provides(), energy.units());
        }
        self.add_entity(db, pokemon.card(), row);
    }

    /// ポケモンに重なっているカードと、付いているカード。
    fn add_attached(&mut self, db: &CardDb, side: i32, holder: i32, pokemon: &PokemonView) {
        for (zone, cards) in [
            (Zone::EvolvedFrom, pokemon.evolved_from()),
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
        self.add_ordered(db, side.code, Zone::Stadium, view.stadium().as_slice());
        self.add_ordered(db, side.code, Zone::Playing, view.playing());
        self.add_ordered(db, side.code, Zone::Discard, view.discard());
        self.add_unordered(db, side.code, Zone::Deck, view.deck());
        self.add_unordered(db, side.code, Zone::Prizes, view.prizes());
    }

    /// カードは動いていることがあり、観測にも添字が無いので、`entities` の行は指さない。
    fn add_history(&mut self, db: &CardDb, turn: i32, side: &Side<'_>) {
        for knock_out in side.view.knock_outs() {
            let mut row = HistoryRow {
                record: KNOCKED_OUT,
                side: side.code,
                card: card_number(db, knock_out.card()),
                turn: number(knock_out.turn()),
                by_attack_damage: i32::from(knock_out.by_attack_damage()),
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
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
        for &card in side.view.once_per_game() {
            let row = HistoryRow {
                record: ONCE_PER_GAME,
                side: side.code,
                card: card_number(db, card),
                ..HistoryRow::default()
            };
            row.write(&mut self.history);
        }
    }

    fn add_ordered(&mut self, db: &CardDb, side: i32, zone: Zone, cards: &[CardView]) {
        for (slot, &card) in (0..).zip(cards) {
            let slot = Slot::known(slot);
            self.add_entity(db, Some(card), plain_row(side, zone, slot, NO_ROW));
        }
    }

    /// 領域の中の順を、すべては知らないカード。観測の並びは `CardIdx` の順、つまりデッキの順なので、
    /// カードの番号の順に並べ直す。位置を知っている山札のカードは、上から何枚目かを `slot` に入れる。
    /// 位置の組だけを知っているカードは、組の位置の範囲を入れる。
    fn add_unordered(&mut self, db: &CardDb, side: i32, zone: Zone, cards: &HiddenZone) {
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
            self.add_entity(db, Some(card), plain_row(side, zone, slot, NO_ROW));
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
        }
        row.card = number;
        row.write(&mut self.entities);
        self.entity_count += 1;
    }

    /// `card` の行。見えていなければ [`NOWHERE`]。
    fn place(&self, card: CardIdx) -> Place {
        let place = self.places.get(usize::from(card.0));
        place.copied().unwrap_or(NOWHERE)
    }

    fn add_globals(&mut self, observation: &Observation, decision: Option<&PendingDecision>) {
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
            own_bench: number(own.bench().len()),
            own_bench_capacity: i32::from(own.bench_capacity()),
            own_has_basic: answer(own.setup().has_basic()),
            own_mulligans: i32::from(own.setup().mulligans()),
            opponent_hand: number(opponent.hand().count()),
            opponent_deck: number(opponent.deck().count()),
            opponent_prizes: number(opponent.prizes().count()),
            opponent_discard: number(opponent.discard().len()),
            opponent_bench: number(opponent.bench().len()),
            opponent_bench_capacity: i32::from(opponent.bench_capacity()),
            opponent_has_basic: answer(opponent.setup().has_basic()),
            opponent_mulligans: i32::from(opponent.setup().mulligans()),
            decision_source: NO_ROW,
            ..GlobalRow::default()
        };
        if let Some(turn) = observation.turn() {
            let used = |action| i32::from(turn.has_used(action));
            let stadium = turn.stadium_effect_used();
            row.turn_side = side(me, turn.player());
            row.first_side = side(me, turn.first_player());
            row.in_checkup = i32::from(turn.is_checkup());
            row.energy_attached = used(OncePerTurn::AttachEnergy);
            row.retreated = used(OncePerTurn::Retreat);
            row.supporter_played = used(OncePerTurn::PlaySupporter);
            row.stadium_played = used(OncePerTurn::PlayStadium);
            row.stadium_effect_used = i32::from(stadium.is_some());
            row.stadium_effect_card = stadium.map_or(0, |card| self.place(card).card);
        }
        if let Some(decision) = decision {
            self.add_decision(&mut row, decision);
        }
        row.write(&mut self.globals);
    }

    fn add_decision(&self, row: &mut GlobalRow, decision: &PendingDecision) {
        let kind = decision.kind();
        let picks = decision.picks();
        row.decision = v::decision_code(kind);
        row.picked = i32::from(picks.picked());
        row.min_picks = i32::from(picks.min());
        row.max_picks = i32::from(picks.max());
        let source = match kind {
            DecisionKind::ChooseTurnOrder
            | DecisionKind::SetupActive
            | DecisionKind::SetupBench
            | DecisionKind::MainAction
            | DecisionKind::CheckupBefore => return,
            DecisionKind::MulliganExtraDraw { max: count }
            | DecisionKind::RetreatEnergy { cost: count }
            | DecisionKind::TakePrize { count } => {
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
            DecisionKind::UseCost { source, count } => {
                row.decision_number = i32::from(count);
                source
            }
            DecisionKind::EffectChoice { source, prompt } => {
                row.decision_prompt = v::prompt_code(prompt);
                row.decision_number = match prompt {
                    EffectPrompt::Option { count } => i32::from(count),
                    EffectPrompt::Cards
                    | EffectPrompt::Pokemon
                    | EffectPrompt::Order
                    | EffectPrompt::YesNo => 0,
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
        for &choice in decision.choices() {
            let (source, target, number) = match choice {
                Choice::GoFirst
                | Choice::GoSecond
                | Choice::EndTurn
                | Choice::Done
                | Choice::Yes
                | Choice::No => (NOWHERE, NOWHERE, None),
                Choice::Count(number) | Choice::PrizeSlot(number) | Choice::Option(number) => {
                    (NOWHERE, NOWHERE, Some(number))
                }
                Choice::Card(card) | Choice::PlayBasic { card } | Choice::Play { card } => {
                    (self.place(card), NOWHERE, None)
                }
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
                Choice::Attack { attack } => (active, NOWHERE, Some(attack.0)),
                Choice::UseAbility { pokemon, ability } => {
                    (self.place(pokemon), NOWHERE, Some(ability.0))
                }
                Choice::UseStadium => (stadium, NOWHERE, None),
            };
            let row = ActionRow {
                action: v::action_code(choice),
                source: source.row,
                target: target.row,
                source_card: source.card,
                target_card: target.card,
                number: number.map_or(-1, i32::from),
            };
            row.write(&mut self.actions);
        }
    }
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

fn printed_hp(db: &CardDb, card: CardView) -> i32 {
    match db.get(card.id()) {
        Some(CardData::Pokemon(pokemon)) => i32::from(pokemon.hp.0),
        Some(CardData::BasicEnergy(_) | CardData::Trainer(_) | CardData::SpecialEnergy(_))
        | None => 0,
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
const ONCE_PER_GAME: i32 = 3;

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
