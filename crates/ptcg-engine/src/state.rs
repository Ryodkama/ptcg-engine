//! ゲームの状態。カードの置き場（アリーナ）と、両プレイヤーの領域を持つ。
//!
//! 担当するのは、カードを領域の間で動かす操作（場のポケモンにつける、入れ替えるを含む）と、
//! それに伴う各プレイヤーの知識の更新、「どのカードもちょうど 1 つの場所にある」の検査まで。
//! 処理のスタックは持つが、その進め方は `stack` が担当する。
//! 乱数は、複製と保存に含めるために状態が持つ。カードの定義は `Arc` で共有して持ち、保存しない。
//! ルール（いつ、何を動かせるか）は持たない。

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt;
use std::num::{NonZeroU8, NonZeroU32};

use arrayvec::ArrayVec;

use smallvec::{SmallVec, smallvec};

use serde::de::{Error as _, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use std::sync::Arc;

use crate::applied::{AppliedEffects, Origin, PlayerEffects, PlayerListeners};
use crate::attachment::is_flare_gear;
use crate::cached::Cached;
use crate::card::CardInstance;
use crate::catalog::{CardCatalog, CardKind, CardTag, Catalog, ContinuousEffect, Hp, TrainerKind};
use crate::condition::SpecialCondition;
use crate::config::GameConfig;
use crate::damage::DamageCounters;
use crate::decision::PendingDecision;
use crate::derived::{Derived, DerivedCache, PokemonDerived, compute_derived};
use crate::event::{Event, EventQueue, PokemonRef};
use crate::history::{Happening, History};
use crate::ids::{CardId, CardIdx, PlayerId, PokemonId};
use crate::knockout::KnockOutFrame;
use crate::play::UsedAbilities;
use crate::rng::GameRng;
use crate::setup::SetupReport;
use crate::shared::Shared;
use crate::stack::{Frame, Stack};
use crate::trigger::{self, AttachedFromHand, TriggerEvent, Triggers};
use crate::turn::{TurnFrame, TurnInfo};
use crate::zones::{
    DeckEnd, FieldPokemon, Location, MAX_BENCH, Pile, PlayerZones, Removed, UncheckedPlayerZones,
    Zone,
};

/// アリーナに置けるカードの数の上限。[`CardIdx`]（`u16`）で指せる数（65536 枚）。
pub(crate) const MAX_CARDS: usize = 1 << u16::BITS;

/// 同じカード ID のカードをまとめたときに残す 1 枚。
pub(crate) struct DistinctCard {
    pub(crate) card: CardIdx,
    pub(crate) id: CardId,
    pub(crate) kind: CardKind,
    /// 渡された並びでの位置。
    position: usize,
}

/// ゲームの状態。複製（`Clone`）と serde での保存（[`GameState::restore`] で復元）ができる。
///
/// カードの定義は `Arc` で共有して持ち、保存しない。比べるときも定義は見ない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    /// カードの定義。
    catalog: Catalog,
    /// 対戦の様子と、最後に出した判断。判断は `core` のすべてから決まるので、どこを変えても消える。
    core: Cached<Core, Option<PendingDecision>>,
    /// まだ取り出していない出来事。状態の外へ出す出力なので、保存しない。
    events: EventQueue,
}

/// 対戦の様子。`GameState` のうち、保存して比べる部分。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Core {
    /// 盤面と、そこから求めた派生値。複製は派生値を共有する。
    board: Cached<Board, DerivedCache>,
    /// 処理のスタックと、判断待ちなどの進み具合。
    stack: Stack,
    /// 対戦の中の偶然に使う、ただ 1 つの乱数。
    rng: GameRng,
    /// プレイヤー 0 と 1 が、準備の中で相手に伝えたこと。
    setup_reports: [SetupReport; 2],
    /// 次に場に出るポケモンに振る番号。振るたびに 1 つ増える。
    next_pokemon_id: PokemonId,
    /// トリガーの照合を待つ出来事と、宣言して使う特性の機会。
    triggers: Triggers,
}

/// 盤面。派生値は、ここにあるものだけから決まる。大きいものは、複製した状態と共有する。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Board {
    /// カードの置き場。添字が [`CardIdx`]。
    cards: Shared<Vec<CardInstance>>,
    /// プレイヤー 0 と 1 の領域。
    players: [Shared<PlayerZones>; 2],
    /// 今の番。準備の間は `None`。
    turn: Option<TurnInfo>,
    /// 場のポケモンが受けている効果。
    effects: AppliedEffects,
    /// プレイヤーが受けている効果。
    player_effects: PlayerEffects,
    /// プレイヤーが使った効果の、期限付きのリスナー。
    player_listeners: PlayerListeners,
    /// 効果の条件に使う、これまでに起きたこと。
    history: History,
    /// 今の番に使った起動の特性。
    used_abilities: UsedAbilities,
    /// 働いている、特性をなくす効果などの出どころ。働き始めた順（docs/design-effects.md 8.3）。
    ability_order: Vec<CardIdx>,
}

/// 保存する形。フィールドの分け方を変えても保存の形が変わらないように、[`UncheckedGameState`] と
/// そろえて平らに並べる。
#[derive(Serialize)]
#[serde(rename = "GameState")]
struct SavedGameState<'a> {
    cards: &'a [CardInstance],
    players: [&'a PlayerZones; 2],
    stack: &'a Stack,
    rng: &'a GameRng,
    setup_reports: &'a [SetupReport; 2],
    turn: &'a Option<TurnInfo>,
    next_pokemon_id: PokemonId,
    effects: &'a AppliedEffects,
    player_effects: &'a PlayerEffects,
    #[serde(skip_serializing_if = "PlayerListeners::is_empty")]
    player_listeners: &'a PlayerListeners,
    history: &'a History,
    used_abilities: &'a UsedAbilities,
    #[serde(skip_serializing_if = "<[CardIdx]>::is_empty")]
    ability_order: &'a [CardIdx],
    triggers: &'a Triggers,
}

impl Serialize for GameState {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // フィールドを足したときに、保存するかを決め忘れないよう、すべて書き出す。
        let Core {
            board,
            stack,
            rng,
            setup_reports,
            next_pokemon_id,
            triggers,
        } = &*self.core;
        let Board {
            cards,
            players: [p0, p1],
            turn,
            effects,
            player_effects,
            player_listeners,
            history,
            used_abilities,
            ability_order,
        } = &**board;
        SavedGameState {
            cards,
            players: [p0, p1],
            stack,
            rng,
            setup_reports,
            turn,
            next_pokemon_id: *next_pokemon_id,
            effects,
            player_effects,
            player_listeners,
            history,
            used_abilities,
            ability_order,
            triggers,
        }
        .serialize(serializer)
    }
}

/// 復元の途中の形。[`SavedGameState`] と同じフィールドを持ち、不変条件を確かめる前の値を受け取る。
/// 名前を `GameState` にそろえ、保存と復元で同じ構造体の名前にする。
///
/// 領域は条件を確かめずに読み、重複やベンチの枠などは、復元の最後の
/// [`GameState::check_invariants`] でまとめて 1 回だけ確かめる。
#[derive(Deserialize)]
#[serde(rename = "GameState")]
pub(crate) struct UncheckedGameState {
    #[serde(deserialize_with = "deserialize_bounded_cards")]
    cards: Vec<CardInstance>,
    players: [UncheckedPlayerZones; 2],
    stack: Stack,
    rng: GameRng,
    setup_reports: [SetupReport; 2],
    turn: Option<TurnInfo>,
    next_pokemon_id: PokemonId,
    effects: AppliedEffects,
    #[serde(default)]
    player_effects: PlayerEffects,
    #[serde(default)]
    player_listeners: PlayerListeners,
    // 記録を持つ前に保存した状態も読めるようにする。
    #[serde(default)]
    history: History,
    #[serde(default)]
    used_abilities: UsedAbilities,
    #[serde(default)]
    ability_order: Vec<CardIdx>,
    triggers: Triggers,
}

impl UncheckedGameState {
    /// 条件を確かめずに状態にする。呼ぶ側が、そのあとで条件を確かめる。
    pub(crate) fn into_state_unchecked(self, catalog: Arc<dyn CardCatalog>) -> GameState {
        let UncheckedGameState {
            cards,
            players: [p0, p1],
            stack,
            rng,
            setup_reports,
            turn,
            next_pokemon_id,
            effects,
            player_effects,
            player_listeners,
            history,
            used_abilities,
            ability_order,
            triggers,
        } = self;
        let catalog = catalog_of(catalog, &cards);
        let board = Board {
            cards: Shared::new(cards),
            players: [p0, p1].map(|zones| Shared::new(zones.into_zones_unchecked())),
            turn,
            effects,
            player_effects,
            player_listeners,
            history,
            used_abilities,
            ability_order,
        };
        let core = Core {
            board: Cached::new(board),
            stack,
            rng,
            setup_reports,
            next_pokemon_id,
            triggers,
        };
        GameState {
            catalog,
            core: Cached::new(core),
            events: EventQueue::default(),
        }
    }
}

/// `cards` で対戦する状態が持つ、カードの定義。
fn catalog_of(catalog: Arc<dyn CardCatalog>, cards: &[CardInstance]) -> Catalog {
    let mut catalog = Catalog::new(catalog);
    for card in cards {
        catalog.add_card(card.id());
    }
    catalog
}

/// 番の中の行動を待っている状態の材料。
pub(crate) struct MainActionParts {
    pub(crate) cards: Vec<CardInstance>,
    pub(crate) players: [PlayerZones; 2],
    pub(crate) turn: TurnInfo,
    pub(crate) effects: AppliedEffects,
    pub(crate) player_effects: PlayerEffects,
    pub(crate) player_listeners: PlayerListeners,
    pub(crate) history: History,
    pub(crate) used_abilities: UsedAbilities,
    pub(crate) ability_order: Vec<CardIdx>,
    pub(crate) setup_reports: [SetupReport; 2],
    pub(crate) next_pokemon_id: PokemonId,
    pub(crate) triggers: Triggers,
    pub(crate) tiebreaks: u16,
    pub(crate) config: GameConfig,
}

impl MainActionParts {
    /// 条件を確かめずに状態にする。呼ぶ側が、そのあとで条件を確かめる。
    pub(crate) fn into_state_unchecked(self, catalog: Arc<dyn CardCatalog>) -> GameState {
        let catalog = catalog_of(catalog, &self.cards);
        let board = Board {
            cards: Shared::new(self.cards),
            players: self.players.map(Shared::new),
            turn: Some(self.turn),
            effects: self.effects,
            player_effects: self.player_effects,
            player_listeners: self.player_listeners,
            history: self.history,
            used_abilities: self.used_abilities,
            ability_order: self.ability_order,
        };
        let core = Core {
            board: Cached::new(board),
            stack: Stack::waiting_for_main_action(self.tiebreaks, self.config),
            rng: GameRng::from_seed([0; 32]),
            setup_reports: self.setup_reports,
            next_pokemon_id: self.next_pokemon_id,
            triggers: self.triggers,
        };
        GameState {
            catalog,
            core: Cached::new(core),
            events: EventQueue::default(),
        }
    }
}

/// アリーナのカードの列を、[`MAX_CARDS`] を超えた時点でエラーにしながら読む。
///
/// 壊れた保存データで巨大な列を最後まで読み込み、メモリを使い切らないようにする。
fn deserialize_bounded_cards<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<CardInstance>, D::Error> {
    deserializer.deserialize_seq(BoundedCardsVisitor)
}

struct BoundedCardsVisitor;

impl<'de> Visitor<'de> for BoundedCardsVisitor {
    type Value = Vec<CardInstance>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{MAX_CARDS} 枚以下のカードの列")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        // 長さの申告は信用できないので、確保は上限までにとどめる。
        let mut cards = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(MAX_CARDS));
        while let Some(card) = seq.next_element()? {
            if cards.len() == MAX_CARDS {
                return Err(A::Error::invalid_length(MAX_CARDS + 1, &self));
            }
            cards.push(card);
        }
        Ok(cards)
    }
}

impl GameState {
    /// 保存した状態を、カードの定義 `catalog` と合わせて復元する。
    ///
    /// 定義は保存しないので、保存したときと同じ定義を渡す。
    ///
    /// # Errors
    ///
    /// 形が違うときと、[`GameState::check_invariants`] の違反があるとき。
    pub fn restore<'de, D: Deserializer<'de>>(
        deserializer: D,
        catalog: Arc<dyn CardCatalog>,
    ) -> Result<Self, D::Error> {
        let state = UncheckedGameState::deserialize(deserializer)?.into_state_unchecked(catalog);
        state.check_invariants().map_err(|violations| {
            D::Error::custom(format!("状態の不変条件の違反：{violations:?}"))
        })?;
        Ok(state)
    }

    /// 両プレイヤーのデッキのカードを、それぞれの山札に置いた状態を作る。処理のスタックは空。
    ///
    /// `decks` は `[プレイヤー 0, プレイヤー 1]` の順。各デッキの末尾のカードが山札の上になる。
    /// デッキの中身は確かめない（確かめるのは [`GameState::new`]）。
    ///
    /// # Errors
    ///
    /// 両者のカードが合わせて [`CardIdx`] で指せる数（65536 枚）を超えると
    /// [`ZoneError::TooManyCards`] を返す。
    pub(crate) fn with_decks(
        catalog: Arc<dyn CardCatalog>,
        decks: [Vec<CardId>; 2],
        seed: [u8; 32],
    ) -> Result<Self, ZoneError> {
        let board = Board {
            cards: Shared::default(),
            players: Default::default(),
            turn: None,
            effects: AppliedEffects::default(),
            player_effects: PlayerEffects::default(),
            player_listeners: PlayerListeners::default(),
            history: History::default(),
            used_abilities: UsedAbilities::default(),
            ability_order: Vec::new(),
        };
        let core = Core {
            board: Cached::new(board),
            stack: Stack::default(),
            rng: GameRng::from_seed(seed),
            setup_reports: [SetupReport::default(); 2],
            next_pokemon_id: PokemonId(0),
            triggers: Triggers::default(),
        };
        let mut state = Self {
            catalog: Catalog::new(catalog),
            core: Cached::new(core),
            events: EventQueue::default(),
        };
        let [deck0, deck1] = decks;
        for (player, deck) in [(PlayerId::P0, deck0), (PlayerId::P1, deck1)] {
            for id in deck {
                let idx = state.push_card(CardInstance::new(id, player))?;
                // 山札には上限が無いので、必ず置ける。
                state.zones_mut(player).insert(Zone::Deck, idx);
            }
        }
        Ok(state)
    }

    /// カードの番号（[`CardIdx`]）を、持ち主ごとに無作為に振り直す。対戦を始める前にだけ呼ぶ。
    ///
    /// 番号は、見えたカードを追えるように観測に出る。デッキの並びの順のままだと、同じカードを続けて書いた
    /// デッキでは、近い番号のカードが同じカードだと推測できる。
    pub(crate) fn renumber_cards(&mut self, seed: [u8; 32]) {
        let mut rng = GameRng::for_numbering(seed);
        for player in PlayerId::ALL {
            // 始める前なので、カードはどれも山札にある。
            let old = self.zones(player).deck().to_vec();
            let mut new = old.clone();
            rng.shuffle(&mut new);
            let ids: Vec<Option<CardId>> = old
                .iter()
                .map(|&card| self.card(card).map(CardInstance::id))
                .collect();
            for (&card, id) in new.iter().zip(ids) {
                if let (Some(card), Some(id)) = (self.core.board.cards.get_mut(card.as_usize()), id)
                {
                    card.assume(id);
                }
            }
            self.zones_mut(player).deck_mut().copy_from_slice(&new);
        }
    }

    /// `card` が指すカード。アリーナに無ければ `None`。
    #[must_use]
    pub fn card(&self, card: CardIdx) -> Option<&CardInstance> {
        self.core.board.cards.get(card.as_usize())
    }

    /// `card` の、誰が知っているかと位置の記録を変えるために借りる。
    fn card_mut(&mut self, card: CardIdx) -> Option<&mut CardInstance> {
        self.core.board.minor_mut().cards.get_mut(card.as_usize())
    }

    /// アリーナのすべてのカード。添字が [`CardIdx`] に対応する。
    #[must_use]
    pub fn cards(&self) -> &[CardInstance] {
        &self.core.board.cards
    }

    /// `player` の領域。
    #[must_use]
    pub fn zones(&self, player: PlayerId) -> &PlayerZones {
        match player {
            PlayerId::P0 => &self.core.board.players[0],
            PlayerId::P1 => &self.core.board.players[1],
        }
    }

    pub(crate) fn zones_mut(&mut self, player: PlayerId) -> &mut PlayerZones {
        match player {
            PlayerId::P0 => &mut self.core.board.players[0],
            PlayerId::P1 => &mut self.core.board.players[1],
        }
    }

    /// `from` から `to` へカードを動かすために借りる、`player` の領域。
    fn zones_mut_to_move(&mut self, player: PlayerId, from: Zone, to: Zone) -> &mut PlayerZones {
        let board = if is_pile(from) && is_pile(to) {
            self.core.board.minor_mut()
        } else {
            &mut *self.core.board
        };
        match player {
            PlayerId::P0 => &mut board.players[0],
            PlayerId::P1 => &mut board.players[1],
        }
    }

    /// アリーナのカードと、両者の領域。見えないカードを置き直すのに使う。
    pub(crate) fn cards_and_zones_mut(
        &mut self,
    ) -> (&mut [CardInstance], &mut [Shared<PlayerZones>; 2]) {
        let Board { cards, players, .. } = &mut *self.core.board;
        (cards, players)
    }

    /// 両者が見たことのあるカードのうち、状態が場の外の記録から指しているもの。今は見えない領域に
    /// あることもある。
    pub(crate) fn recorded_cards(&self) -> Vec<CardIdx> {
        // フィールドを足したときに、カードを指すかを決め忘れないよう、すべて書き出す。
        let Core {
            board,
            stack: _,
            rng: _,
            setup_reports: _,
            next_pokemon_id: _,
            // ポケモンの番号だけを持つ。
            triggers: _,
        } = &*self.core;
        let Board {
            cards: _,
            players: _,
            turn,
            effects,
            player_effects,
            player_listeners,
            history,
            used_abilities,
            ability_order,
        } = &**board;
        turn.and_then(TurnInfo::stadium_effect_used)
            .into_iter()
            .chain(effects.origins().map(Origin::card))
            .chain(player_effects.origins().map(Origin::card))
            .chain(player_listeners.origins().map(Origin::card))
            .chain(used_abilities.cards())
            .chain(history.public_cards())
            .chain(ability_order.iter().copied())
            .collect()
    }

    pub(crate) fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// `player` が準備の中で相手に伝えたこと。
    #[must_use]
    pub fn setup_report(&self, player: PlayerId) -> SetupReport {
        match player {
            PlayerId::P0 => self.core.setup_reports[0],
            PlayerId::P1 => self.core.setup_reports[1],
        }
    }

    pub(crate) fn setup_report_mut(&mut self, player: PlayerId) -> &mut SetupReport {
        match player {
            PlayerId::P0 => &mut self.core.setup_reports[0],
            PlayerId::P1 => &mut self.core.setup_reports[1],
        }
    }

    /// 今の番。準備の間は `None`。
    #[must_use]
    pub fn turn(&self) -> Option<TurnInfo> {
        self.core.board.turn
    }

    /// 場のポケモン（いちばん上のカードが `card`）の、継続効果を反映した最大 HP。場にいないか、
    /// 定義に HP が無ければ `None`。
    #[must_use]
    pub fn max_hp(&self, card: CardIdx) -> Option<Hp> {
        self.derived().pokemon(card)?.max_hp()
    }

    /// 今の派生値。盤面が変わるまで、求めたものを使い直す。
    pub(crate) fn derived(&self) -> &Arc<Derived> {
        self.core.board.cache().get_or_compute(self)
    }

    /// 覚えている派生値が、今の盤面から求め直した値と同じか。覚えていなければ `true`。
    fn derived_is_current(&self) -> bool {
        let remembered = self.core.board.cache().now();
        remembered.is_none_or(|derived| *derived == compute_derived(self, self.phase()))
    }

    pub(crate) fn set_turn(&mut self, turn: TurnInfo) {
        self.core.board.turn = Some(turn);
    }

    pub(crate) fn rng_mut(&mut self) -> &mut GameRng {
        &mut self.core.rng
    }

    /// 乱数の状態が `other` と同じか。
    pub(crate) fn same_rng(&self, other: &GameState) -> bool {
        self.core.rng == other.core.rng
    }

    pub(crate) fn stack(&self) -> &Stack {
        &self.core.stack
    }

    pub(crate) fn stack_mut(&mut self) -> &mut Stack {
        &mut self.core.stack
    }

    /// 今の様子で最後に出した判断。覚えていなければ `None`。
    pub(crate) fn offered(&self) -> Option<&PendingDecision> {
        self.core.cache().as_ref()
    }

    /// 今の様子で出した判断を覚える。[`Core`] のどこかを変えると消える。
    pub(crate) fn remember_offered(&mut self, decision: PendingDecision) {
        self.core.remember(Some(decision));
    }

    pub(crate) fn events(&self) -> &EventQueue {
        &self.events
    }

    pub(crate) fn events_mut(&mut self) -> &mut EventQueue {
        &mut self.events
    }

    /// 両者に見える出来事を出す。
    pub(crate) fn emit(&mut self, event: Event) {
        self.events.push(event);
    }

    pub(crate) fn effects(&self) -> &AppliedEffects {
        &self.core.board.effects
    }

    pub(crate) fn effects_mut(&mut self) -> &mut AppliedEffects {
        &mut self.core.board.effects
    }

    pub(crate) fn player_effects(&self) -> &PlayerEffects {
        &self.core.board.player_effects
    }

    pub(crate) fn player_effects_mut(&mut self) -> &mut PlayerEffects {
        &mut self.core.board.player_effects
    }

    pub(crate) fn player_listeners(&self) -> &PlayerListeners {
        &self.core.board.player_listeners
    }

    pub(crate) fn player_listeners_mut(&mut self) -> &mut PlayerListeners {
        &mut self.core.board.minor_mut().player_listeners
    }

    /// 番 `turn` の終わりで期限が切れる効果を、ポケモンとプレイヤーの両方から消す。
    pub(crate) fn end_effects(&mut self, turn: NonZeroU32) {
        self.core.board.effects.end_turn(turn);
        self.core.board.player_effects.end_turn(turn);
        self.core.board.player_listeners.end_turn(turn);
    }

    /// 番 `turn` の次に、同じプレイヤーがもう 1 回番を行う前に呼ぶ。その番の数は 2 つ進むので、とばした番に働く
    /// はずだった効果を次の相手の番に、前の相手の番の記録をとばした番に移す（公式 Q&A のチャーレムVと、
    /// ミミッキュ「まねっこ」、オカルトマニア）。
    pub(crate) fn skip_turn_after(&mut self, turn: TurnInfo) {
        if let Some(skipped) = turn.number_nonzero().checked_add(1) {
            self.core.board.effects.postpone(skipped);
            self.core.board.player_effects.postpone(skipped);
            self.core.board.player_listeners.postpone(skipped);
            self.history_mut().move_to_skipped(skipped);
        }
    }

    pub(crate) fn history(&self) -> &History {
        &self.core.board.history
    }

    pub(crate) fn history_mut(&mut self) -> &mut History {
        &mut self.core.board.minor_mut().history
    }

    pub(crate) fn used_abilities(&self) -> &UsedAbilities {
        &self.core.board.used_abilities
    }

    pub(crate) fn used_abilities_mut(&mut self) -> &mut UsedAbilities {
        &mut self.core.board.minor_mut().used_abilities
    }

    /// 働いている、特性をなくす効果などの出どころ。働き始めた順。
    pub(crate) fn ability_order(&self) -> &[CardIdx] {
        &self.core.board.ability_order
    }

    /// 働き始めた効果と、働かなくなった効果を、[`Self::ability_order`] に反映する。継続効果の出どころが変わりうる
    /// 区切りごとと、効果の 1 段ごとに呼ぶ。
    #[inline]
    pub(crate) fn update_ability_order(&mut self) {
        // 順番で結果が変わるカードが無い対戦では、いつも空。
        if self.catalog.traits_in_game().ability_order_matters {
            self.reorder_abilities();
        }
    }

    #[cold]
    fn reorder_abilities(&mut self) {
        let now = self.derived().ability_order();
        if now != self.ability_order() {
            let now = now.to_vec();
            self.core.board.ability_order = now;
        }
    }

    pub(crate) fn triggers(&self) -> &Triggers {
        &self.core.triggers
    }

    pub(crate) fn triggers_mut(&mut self) -> &mut Triggers {
        &mut self.core.triggers
    }

    /// 次に場に出るポケモンに振る番号。振れる番号が尽きていれば [`ZoneError::TooManyPokemon`]。
    /// 振ったら [`GameState::issue_pokemon_id`] で進める。
    fn unissued_pokemon_id(&self) -> Result<PokemonId, ZoneError> {
        if self.core.next_pokemon_id.0 == u32::MAX {
            return Err(ZoneError::TooManyPokemon);
        }
        Ok(self.core.next_pokemon_id)
    }

    /// [`GameState::unissued_pokemon_id`] で確かめた番号を振り、次の番号へ進める。
    fn issue_pokemon_id(
        &mut self,
        card: CardIdx,
        entered_turn: Option<NonZeroU32>,
    ) -> FieldPokemon {
        let id = self.core.next_pokemon_id;
        // 呼ぶ前に u32::MAX でないことを確かめている。
        self.core.next_pokemon_id = PokemonId(id.0.saturating_add(1));
        FieldPokemon::new(card, id, entered_turn)
    }

    /// 場のポケモン `pokemon`（いちばん上のカードが `card`）が受けていた効果をすべて解除する
    /// （docs/design-effects.md 9.3）。特殊状態も、`kept` のほかは回復する（あそびかた「特殊状態」）。
    fn clear_effects(&mut self, pokemon: PokemonId, card: CardIdx, kept: &[SpecialCondition]) {
        self.clear_conditions(pokemon, card, kept);
        let cleared = self.core.board.effects.remove_pokemon(pokemon);
        self.report_cleared(cleared, pokemon, card);
    }

    /// ベンチにもどった場のポケモン `pokemon`（いちばん上のカード `card`）の、特殊状態と、受けているワザの効果を
    /// 解除する。トレーナーズや特性の効果は、ベンチにもどっても残る（公式 Q&A のアセロラのいたずら、クエスパトラ
    /// 「みきわめ」）。
    fn clear_attack_effects(&mut self, pokemon: PokemonId, card: CardIdx) {
        self.clear_conditions(pokemon, card, &[]);
        self.end_attack_effects_on(pokemon, card);
    }

    /// 場のポケモン `pokemon`（いちばん上のカード `card`）が受けているワザの効果をなくす。特殊状態は残る。
    pub(crate) fn end_attack_effects_on(&mut self, pokemon: PokemonId, card: CardIdx) {
        let cleared = self.core.board.effects.remove_attack_effects(pokemon);
        self.report_cleared(cleared, pokemon, card);
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）の、進化・退化しても回復しない特殊状態。
    fn kept_conditions(&self, pokemon: CardIdx) -> Vec<SpecialCondition> {
        let values = self.derived().pokemon(pokemon);
        values.map_or(Vec::new(), |values| values.kept_conditions().to_vec())
    }

    fn report_cleared(&mut self, cleared: bool, pokemon: PokemonId, card: CardIdx) {
        if cleared && let Some(card) = self.card_view(card) {
            self.emit(Event::EffectsCleared {
                pokemon: PokemonRef::new(pokemon, card),
            });
        }
    }

    /// アリーナにカードを足して、持ち主の山札の上に置く。ルールの処理には無い操作で、
    /// カードの総数の確認を試すためにだけ使う。
    #[cfg(test)]
    pub(crate) fn add_card_to_deck(&mut self, id: CardId, owner: PlayerId) -> CardIdx {
        let idx = self.push_card(CardInstance::new(id, owner)).unwrap();
        self.zones_mut(owner).insert(Zone::Deck, idx);
        idx
    }

    /// タイブレーク（上級ガイド p.13）のために、準備の前にもどす。カードはすべて持ち主の山札に
    /// 最初と同じ順でもどし、だれにも知られていない状態にする。乱数と処理のスタックは残す。
    pub(crate) fn reset_for_tiebreak(&mut self) -> Result<(), ZoneError> {
        // フィールドを足したときに、もどすか残すかを決め忘れないよう、すべて書き出す。
        // 取り出す前の出来事は残し、続けてタイブレークの出来事を出す。
        let Core {
            board,
            stack: _,
            rng: _,
            setup_reports,
            // 番号は振り直さず、前の対戦のポケモンと取り違えないようにする。
            next_pokemon_id: _,
            triggers,
        } = &mut *self.core;
        let Board {
            cards,
            players,
            turn,
            effects,
            player_effects,
            player_listeners,
            history,
            used_abilities,
            ability_order,
        } = &mut **board;
        *players = Default::default();
        *setup_reports = [SetupReport::default(); 2];
        *turn = None;
        *effects = AppliedEffects::default();
        *player_effects = PlayerEffects::default();
        *player_listeners = PlayerListeners::default();
        *history = History::default();
        *used_abilities = UsedAbilities::default();
        ability_order.clear();
        *triggers = Triggers::default();
        let owners: Vec<PlayerId> = cards
            .iter_mut()
            .map(|card| {
                *card = CardInstance::new(card.id(), card.owner());
                card.owner()
            })
            .collect();
        for (i, owner) in owners.into_iter().enumerate() {
            let idx = u16::try_from(i).map_err(|_| ZoneError::TooManyCards)?;
            self.zones_mut(owner).insert(Zone::Deck, CardIdx(idx));
        }
        Ok(())
    }

    /// これから対戦のカードを `ids` にすることを、カードの定義に伝える。
    pub(crate) fn expect_cards(&mut self, ids: &[CardId]) {
        for &id in ids {
            self.catalog.add_card(id);
        }
    }

    fn push_card(&mut self, card: CardInstance) -> Result<CardIdx, ZoneError> {
        let idx =
            u16::try_from(self.core.board.cards.len()).map_err(|_| ZoneError::TooManyCards)?;
        self.catalog.add_card(card.id());
        self.core.board.cards.push(card);
        Ok(CardIdx(idx))
    }

    /// `card` を `from` から `to` へ動かす。山札へは上に、ほかの領域へは末尾に置く。
    ///
    /// 場から動かすときは、`card` が上にあるポケモンを、付いているカードごと動かす。
    /// 場へ動かすならそのまま置き、ほかの領域へなら、付いているカードもすべてその領域へ移す
    /// （[`FieldPokemon::cards`] の順）。
    ///
    /// 場の外から場に出たポケモンには、新しい番号を振る。バトル場からベンチにもどるか、
    /// 場を離れたポケモンは、受けていた効果を解除する。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// - `card` がアリーナに無い：[`ZoneError::UnknownCard`]
    /// - `from` と `to` が同じ：[`ZoneError::SameLocation`]
    /// - `card` が `from` に無い（場では、ポケモンのいちばん上のカードでない）：[`ZoneError::NotInLocation`]
    /// - `to` に空きが無い（バトル場にポケモンがいる、ベンチが満杯）：[`ZoneError::LocationFull`]
    /// - 場に出すのに、振れる番号が尽きた：[`ZoneError::TooManyPokemon`]
    pub(crate) fn move_card(
        &mut self,
        card: CardIdx,
        from: Location,
        to: Location,
    ) -> Result<(), ZoneError> {
        self.move_card_facing(card, from, to, Facing::Up, DeckEnd::Top, Sight::default())
    }

    /// `card` を `from` から `to` へ動かす。`watchers` は、どのカードが動くかを知っていて、動かしたあとも
    /// そのカードを知っている（「相手に見せて、手札に加える」、選んだ人から見た選んだカード）。
    /// 山札へは `end` に置く。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// [`GameState::move_card`] と同じ。山札の中で置き直すのは [`ZoneError::SameLocation`]。
    pub(crate) fn move_card_watched<'a>(
        &mut self,
        card: CardIdx,
        from: Location,
        to: Location,
        end: DeckEnd,
        sight: impl Into<Sight<'a>>,
    ) -> Result<(), ZoneError> {
        self.move_card_facing(card, from, to, Facing::Up, end, sight.into())
    }

    /// `card` を `from` から、持ち主の山札の `end` へ動かす。`from` が持ち主の山札なら、山札の中で
    /// 置き直す。`watchers` は、どのカードが動くかを知っている。
    ///
    /// 置き直しでは、山札のどのカードを知っているかは変わらない。`watchers` のほかには、どれが動いたかが
    /// 分からないので、その山札の位置の知識を失う。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// [`GameState::move_card`] と同じ。
    pub(crate) fn move_to_deck<'a>(
        &mut self,
        card: CardIdx,
        from: Location,
        end: DeckEnd,
        sight: impl Into<Sight<'a>>,
    ) -> Result<(), ZoneError> {
        let sight = sight.into();
        let owner = self.card(card).ok_or(ZoneError::UnknownCard(card))?.owner();
        let to = Location::new(owner, Zone::Deck);
        if from != to {
            return self.move_card_facing(card, from, to, Facing::Up, end, sight);
        }
        if !self.zones(owner).contains(Zone::Deck, card) {
            return Err(ZoneError::NotInLocation {
                card,
                location: from,
            });
        }
        let blind = self.blind_viewers(card, from, to, Facing::Up, sight);
        self.leave_deck(card, owner, sight, &blind);
        let zones = self.zones_mut(owner);
        zones.remove(Zone::Deck, card);
        zones.insert_deck(card, end);
        for viewer in PlayerId::ALL {
            if sight.watchers.contains(viewer)
                && let Some(instance) = self.card_mut(card)
            {
                instance.set_known(viewer, true);
            }
        }
        self.settle_position(card, to, &blind);
        self.emit_move(card, from, to, blind);
        Ok(())
    }

    /// `card` を `from` から `to` へ裏向きで動かす。準備でポケモンを場に置くときに使い、
    /// 置いた場の持ち主だけが知る。表にするのは [`GameState::turn_face_up`]。
    ///
    /// # Errors
    ///
    /// - `to` がバトル場でもベンチでもない：[`ZoneError::FaceDownOutsideField`]
    /// - そのほかは [`GameState::move_card`] と同じ。
    pub(crate) fn move_card_face_down(
        &mut self,
        card: CardIdx,
        from: Location,
        to: Location,
    ) -> Result<(), ZoneError> {
        match to.zone {
            Zone::Active | Zone::Bench => {
                self.move_card_facing(card, from, to, Facing::Down, DeckEnd::Top, Sight::default())
            }
            Zone::Deck
            | Zone::Hand
            | Zone::Discard
            | Zone::Prizes
            | Zone::Stadium
            | Zone::Playing
            | Zone::LostZone => Err(ZoneError::FaceDownOutsideField(to)),
        }
    }

    /// 場を離れるポケモン `pokemon` に付いているフレア団ハイパーギアを、持ち主のトラッシュへ移す。
    fn detach_gears(&mut self, pokemon: CardIdx) -> Result<(), ZoneError> {
        if !self.catalog.traits_in_game().attached_to_opponent {
            return Ok(());
        }
        let holder = PlayerId::ALL
            .into_iter()
            .find_map(|player| self.zones(player).find_pokemon(pokemon));
        let Some((_, holder)) = holder else {
            return Ok(());
        };
        let tools = holder.tools().iter().copied();
        let gears: Vec<CardIdx> = tools.filter(|&tool| is_flare_gear(self, tool)).collect();
        for gear in gears {
            self.discard_tool(pokemon, gear)?;
        }
        Ok(())
    }

    /// `card` を `to` に置くとき、実際に置く場所。
    ///
    /// ◇（プリズムスター）のカードは、トラッシュに行くとき、代わりにロストゾーンに置く。場、手札、山札、サイドの
    /// どこから、どんな理由で行くときも同じなので、カードを置く処理はすべてここを通す。
    /// 「場からトラッシュされるとき、手札にもどす」特殊エネルギーも、場にあるあいだに、ここで決める。
    pub(crate) fn resting_place(&self, card: CardIdx, to: Location) -> Location {
        // このルールの無い対戦で、カードを動かすたびにタグを調べない。
        let traits = self.catalog.traits_in_game();
        if to.zone != Zone::Discard || !(traits.never_discarded || traits.returned_when_discarded) {
            return to;
        }
        let id = self.card(card).map(CardInstance::id);
        if id.is_some_and(|id| self.catalog.tags(id).contains(CardTag::PrismStar)) {
            Location::new(to.player, Zone::LostZone)
        } else if traits.returned_when_discarded && self.returns_when_discarded(card) {
            Location::new(to.player, Zone::Hand)
        } else {
            to
        }
    }

    /// 場のポケモンについている `card` が、トラッシュされるときに手札にもどる特殊エネルギーかどうぐか。その効果が
    /// なくなっているか（公式 Q&A のヨノワール「ゴーストブリーチ」、ジュペッタ「どうぐかくし」）、手札にもどせない
    /// ポケモンについていれば、もどらない。
    fn returns_when_discarded(&self, card: CardIdx) -> bool {
        let id = self.card(card).map(CardInstance::id);
        let passives = id.map_or(&[][..], |id| self.catalog.trainer_passives(id));
        if (passives.iter()).any(|passive| passive.effect == ContinuousEffect::DiscardedToHand) {
            let mut zones = PlayerId::ALL.into_iter().map(|player| self.zones(player));
            let holder = zones.find_map(|zones| zones.holder_of_tool(card));
            return holder.is_some_and(|(_, holder)| {
                let values = self.derived().pokemon(holder);
                values.is_some_and(|v| !v.tool_negated(card) && !v.cannot_return_to_hand())
            });
        }
        let returned = |card: &CardInstance| {
            let energy = self.catalog.special_energy(card.id());
            energy.is_some_and(|def| def.returned_when_discarded)
        };
        let holder = || {
            let mut zones = PlayerId::ALL.into_iter().map(|player| self.zones(player));
            zones.find_map(|zones| zones.holder_of_energy(card))
        };
        self.card(card).is_some_and(returned)
            && holder().is_some_and(|(_, holder)| {
                let values = self.derived().pokemon(holder);
                values.is_some_and(|values| {
                    !values.special_energy_negated() && !values.cannot_return_to_hand()
                })
            })
    }

    fn move_card_facing(
        &mut self,
        card: CardIdx,
        from: Location,
        to: Location,
        facing: Facing,
        end: DeckEnd,
        sight: Sight<'_>,
    ) -> Result<(), ZoneError> {
        if self.card(card).is_none() {
            return Err(ZoneError::UnknownCard(card));
        }
        if from == self.resting_place(card, to) {
            return Err(ZoneError::SameLocation(from));
        }
        let zones = self.zones(from.player);
        if !zones.contains(from.zone, card) {
            return Err(ZoneError::NotInLocation {
                card,
                location: from,
            });
        }
        if !self.zones(to.player).has_room(to.zone) && !self.completes_stadium(card, to) {
            return Err(ZoneError::LocationFull(to));
        }
        // 場に出るカードには新しい番号を振るので、振れるかを先に確かめる。
        if is_field(to.zone) && !is_field(from.zone) {
            self.unissued_pokemon_id()?;
        }
        if is_field(from.zone) && !is_field(to.zone) {
            self.detach_gears(card)?;
        }
        let zones = self.zones(from.player);
        // ポケモンと一緒に動くカードでも、行き先はカードごとに決まる。
        let with_viewers = |moved| {
            let to = self.resting_place(moved, to);
            (
                moved,
                to,
                self.blind_viewers(moved, from, to, facing, sight),
            )
        };
        // ほとんどは 1 枚だけ動く。
        let moving: SmallVec<[(CardIdx, Location, ArrayVec<PlayerId, 2>); 1]> = match from.zone {
            Zone::Active | Zone::Bench => match zones.find_pokemon(card) {
                Some((_, pokemon)) => pokemon.cards().map(with_viewers).collect(),
                None => smallvec![with_viewers(card)],
            },
            Zone::Deck
            | Zone::Hand
            | Zone::Discard
            | Zone::Prizes
            | Zone::Playing
            | Zone::LostZone => {
                smallvec![with_viewers(card)]
            }
            // 組み合わせたスタジアムは、2 枚とも動く。
            Zone::Stadium => zones.cards(Zone::Stadium).map(with_viewers).collect(),
        };
        // 上で、from にあることと to に空きがあることを確かめたので、取り除くのも置くのも成功する。
        // from と to は違う場所なので、取り除いても to の空きは変わらない。
        let turn_number = self.turn_number();
        if from.zone == Zone::Deck
            && let Some((_, _, blind)) = moving.first()
        {
            self.leave_deck(card, from.player, sight, blind);
        }
        let Some(removed) = self
            .zones_mut_to_move(from.player, from.zone, to.zone)
            .remove(from.zone, card)
        else {
            return Err(ZoneError::NotInLocation {
                card,
                location: from,
            });
        };
        match removed {
            Removed::Pokemon(mut pokemon) => {
                // ベンチにもどるとワザの効果を、場を離れるとすべての効果を解除する。場を離れたポケモンの
                // 番号はもう使わない（上級ガイド p.8、24、docs/design-effects.md 9.3）。
                let returns_to_bench = from.zone == Zone::Active && to.zone == Zone::Bench;
                if from.zone == Zone::Active && to.zone != Zone::Active {
                    self.core.board.player_effects.left_active(pokemon.id());
                    self.core.board.effects.left_active(pokemon.id());
                }
                if returns_to_bench {
                    // 領域から取り除いたあとなので、特殊状態はここで回復させる。
                    self.recover_all(&mut pokemon);
                }
                if returns_to_bench {
                    self.clear_attack_effects(pokemon.id(), pokemon.card());
                } else if !is_field(to.zone) {
                    self.clear_effects(pokemon.id(), pokemon.card(), &[]);
                }
                if from.zone == Zone::Bench && to.zone == Zone::Active {
                    let turn = self.core.board.turn;
                    self.history_mut()
                        .record(turn, pokemon.id(), Happening::MovedFromBench);
                }
                let to_zones = self.zones_mut(to.player);
                if is_field(to.zone) {
                    to_zones.insert_pokemon(to.zone, pokemon);
                } else {
                    for &(moved, to, _) in &moving {
                        to_zones.insert_at(to.zone, moved, end);
                    }
                }
            }
            Removed::Card(moved) => {
                if is_field(to.zone) {
                    let pokemon = self.issue_pokemon_id(moved, turn_number);
                    let id = pokemon.id();
                    self.zones_mut(to.player).insert_pokemon(to.zone, pokemon);
                    self.shelter_entered(to.player, id);
                } else {
                    let to_zones = self.zones_mut_to_move(to.player, from.zone, to.zone);
                    for &(moved, to, _) in &moving {
                        to_zones.insert_at(to.zone, moved, end);
                    }
                }
            }
        }
        for (moved, to, blind) in &moving {
            self.update_knowledge(*moved, from, *to, facing, sight.watchers, blind);
        }
        // 場の中の移動では、付いているカードはポケモンと一緒に動くので、いちばん上のカードだけを出す。
        let field_to_field = is_field(from.zone) && is_field(to.zone);
        for (moved, to, blind) in moving {
            if !field_to_field || moved == card {
                self.emit_move(moved, from, to, blind);
            }
        }
        if from.zone == Zone::Bench && to.zone == Zone::Active {
            trigger::open_move_opportunities(self, to.player, Some(card), None);
        }
        if to.zone == Zone::Bench && !is_field(from.zone) && turn_number.is_some() {
            let basic = self
                .card(card)
                .and_then(|card| self.catalog.kind_in_play(card.id()));
            let pokemon = self.pokemon_id(card);
            if let Some(pokemon) = pokemon.filter(|_| basic.is_some_and(CardKind::is_basic_pokemon))
            {
                self.push_trigger_event(TriggerEvent::BasicPutOnBench {
                    pokemon,
                    owner: to.player,
                    from_hand: from.zone == Zone::Hand,
                });
            }
        }
        Ok(())
    }

    /// `card` を `to` に置くと、そこに 1 枚だけあるスタジアムとの組み合わせがそろうか。
    fn completes_stadium(&self, card: CardIdx, to: Location) -> bool {
        let zones = self.zones(to.player);
        let id = |card: CardIdx| self.card(card).map(CardInstance::id);
        to.zone == Zone::Stadium
            && zones.stadium_partner().is_none()
            && id(card).is_some()
            && id(card) == self.wanted_partner(to.player)
    }

    /// `player` が出したスタジアムと、組み合わせていなければならないカード。
    fn wanted_partner(&self, player: PlayerId) -> Option<CardId> {
        let stadium = self.card(self.zones(player).stadium()?)?;
        self.catalog.stadium_partner(stadium.id())
    }

    /// 持ち主の手札、山札、サイドにある `cards` を、この順に、誰にも見せずに山札のいちばん下へ動かす。もどす順を
    /// 切って決めた効果で使うので、持ち主にも、どれがどこに行ったかを伏せる。どこにも無いカードは
    /// 飛ばす。動かした枚数を返す。
    ///
    /// もどしたカードの組を知っている側（`sight` の `watchers` と、手札の持ち主）は、下のその枚数の
    /// どこかにあることを知っている。
    pub(crate) fn hide_at_deck_bottom<'a>(
        &mut self,
        cards: &[CardIdx],
        sight: impl Into<Sight<'a>>,
    ) -> usize {
        let sight = sight.into();
        let mut among: Option<Vec<CardIdx>> = sight.among.map(<[CardIdx]>::to_vec);
        let mut hidden: Vec<(CardIdx, ArrayVec<PlayerId, 2>)> = Vec::new();
        for &card in cards {
            let Some(owner) = self.card(card).map(CardInstance::owner) else {
                continue;
            };
            let Some(zone) = [Zone::Hand, Zone::Deck, Zone::Prizes]
                .into_iter()
                .find(|&zone| self.zones(owner).contains(zone, card))
            else {
                continue;
            };
            let (from, to) = (Location::new(owner, zone), Location::new(owner, Zone::Deck));
            let sight = Sight {
                among: among.as_deref(),
                ..sight
            };
            let blind = self.blind_viewers(card, from, to, Facing::Up, sight);
            if zone == Zone::Deck {
                self.leave_deck(card, owner, sight, &blind);
            }
            let zones = self.zones_mut_to_move(owner, zone, Zone::Deck);
            zones.remove(zone, card);
            zones.insert_deck(card, DeckEnd::Bottom);
            if from != to {
                self.forget_used_in_discard(card, from, to);
                self.update_known_cards(card, from, sight.watchers, &blind);
            }
            if let Some(instance) = self.card_mut(card) {
                instance.set_face_up(false);
                for viewer in PlayerId::ALL {
                    instance.forget_position(viewer);
                }
            }
            if let Some(among) = &mut among {
                among.retain(|&other| other != card);
            }
            self.emit_move(card, from, to, PlayerId::ALL.into_iter().collect());
            hidden.push((card, blind));
        }
        for viewer in PlayerId::ALL {
            if hidden.iter().all(|(_, blind)| !blind.contains(&viewer)) {
                let cards: Vec<CardIdx> = hidden.iter().map(|&(card, _)| card).collect();
                self.group_positions(&cards, viewer);
            }
        }
        hidden.len()
    }

    /// どのカードかを知っている `viewer` が、`cards` が今それらのある山札の位置の組にあることを知る。1 枚なら、
    /// その位置を知る。切る前に選んだカードは `known` が消えていることがあるので、ここで立て直す。一部だけを
    /// 組にすると、組の位置から、残りの位置が分かってしまう。
    fn group_positions(&mut self, cards: &[CardIdx], viewer: PlayerId) {
        // 番号は、この人の知っている組だけから決めるので、番号からは何も分からない。
        let used: Vec<u8> = self
            .core
            .board
            .cards
            .iter()
            .filter_map(|card| card.group_of(viewer).map(NonZeroU8::get))
            .collect();
        let group = (1..=u8::MAX)
            .find(|number| !used.contains(number))
            .and_then(NonZeroU8::new);
        for &card in cards {
            if let Some(instance) = self.card_mut(card) {
                instance.set_known(viewer, true);
                if cards.len() == 1 {
                    instance.set_placed(viewer, true);
                } else {
                    instance.set_group(viewer, group);
                }
            }
        }
    }

    /// `owner` の山札で、`viewer` が知っている位置の組。山札の並びでの位置と、添字の順のカード。
    pub(crate) fn deck_group_slots(
        &self,
        owner: PlayerId,
        viewer: PlayerId,
    ) -> Vec<(Vec<usize>, Vec<CardIdx>)> {
        let mut groups: BTreeMap<NonZeroU8, (Vec<usize>, Vec<CardIdx>)> = BTreeMap::new();
        for (slot, &card) in self.zones(owner).deck().iter().enumerate() {
            if let Some(group) = self.card(card).and_then(|card| card.group_of(viewer)) {
                let (slots, cards) = groups.entry(group).or_default();
                slots.push(slot);
                cards.push(card);
            }
        }
        groups
            .into_values()
            .map(|(slots, mut cards)| {
                cards.sort_unstable();
                (slots, cards)
            })
            .collect()
    }

    /// カードの移動を、`blind` のプレイヤーにはカードを伏せて出す。
    fn emit_move(
        &mut self,
        card: CardIdx,
        from: Location,
        to: Location,
        blind: ArrayVec<PlayerId, 2>,
    ) {
        if let Some(card) = self.card_view(card) {
            self.events
                .push_hidden(Event::CardMoved { card, from, to }, blind);
        }
    }

    /// `from` の `energy` を、場のポケモン `pokemon`（いちばん上のカード）につける。
    /// 場のカードは公開なので、両者が知る。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// - `energy` がアリーナに無い：[`ZoneError::UnknownCard`]
    /// - `from` がバトル場かベンチ：[`ZoneError::AttachFromField`]
    /// - `energy` が `from` に無い：[`ZoneError::NotInLocation`]
    /// - `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    pub(crate) fn attach_energy(
        &mut self,
        energy: CardIdx,
        from: Location,
        pokemon: CardIdx,
    ) -> Result<(), ZoneError> {
        self.attach_energy_seen(energy, from, pokemon, Sight::default())
    }

    /// [`GameState::attach_energy`] と同じ。`sight` は、山札のどこから取ったかの、両者に分かること。
    ///
    /// # Errors
    ///
    /// [`GameState::attach_energy`] と同じ。
    pub(crate) fn attach_energy_seen(
        &mut self,
        energy: CardIdx,
        from: Location,
        pokemon: CardIdx,
        sight: Sight<'_>,
    ) -> Result<(), ZoneError> {
        if self.card(energy).is_none() {
            return Err(ZoneError::UnknownCard(energy));
        }
        if is_field(from.zone) {
            return Err(ZoneError::AttachFromField(from));
        }
        if !self.zones(from.player).contains(from.zone, energy) {
            return Err(ZoneError::NotInLocation {
                card: energy,
                location: from,
            });
        }
        let to = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let blind = self.blind_viewers(energy, from, to, Facing::Up, sight);
        if from.zone == Zone::Deck {
            self.leave_deck(energy, from.player, sight, &blind);
        }
        // 上で、from にあることと pokemon が場にいることを確かめた。
        self.zones_mut(from.player).remove(from.zone, energy);
        if let Some(target) = self.zones_mut(to.player).pokemon_mut(pokemon) {
            target.attach_energy(energy);
        }
        self.update_knowledge(energy, from, to, Facing::Up, Watchers::NOBODY, &blind);
        // 行動でつけても、効果でつけてもよい（公式 Q&A のイーブイ「おうえん」とメテノ）。
        if from.zone == Zone::Hand && from.player == to.player {
            trigger::open_attached_opportunities(self, pokemon, energy);
        }
        if let Some(id) = self.pokemon_id(pokemon) {
            self.push_trigger_event(TriggerEvent::EnergyAttached {
                pokemon: id,
                owner: to.player,
                from_hand: (from.zone == Zone::Hand).then_some(AttachedFromHand {
                    energy,
                    benched: to.zone == Zone::Bench,
                }),
            });
        }
        if let (Some(energy), Some(pokemon)) = (self.card_view(energy), self.pokemon_ref(pokemon)) {
            self.emit(Event::EnergyAttached {
                energy,
                from,
                pokemon,
            });
        }
        Ok(())
    }

    /// `from` のどうぐ `tool` を、場のポケモン `pokemon`（いちばん上のカード）につける。
    /// 場のカードは公開なので、両者が知る。つけられるか（種類、数）はルールの側で確かめる。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// [`GameState::attach_energy`] と同じ。
    pub(crate) fn attach_tool(
        &mut self,
        tool: CardIdx,
        from: Location,
        pokemon: CardIdx,
    ) -> Result<(), ZoneError> {
        if self.card(tool).is_none() {
            return Err(ZoneError::UnknownCard(tool));
        }
        if is_field(from.zone) {
            return Err(ZoneError::AttachFromField(from));
        }
        if !self.zones(from.player).contains(from.zone, tool) {
            return Err(ZoneError::NotInLocation {
                card: tool,
                location: from,
            });
        }
        let to = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let blind = self.blind_viewers(tool, from, to, Facing::Up, Sight::default());
        if from.zone == Zone::Deck {
            self.leave_deck(tool, from.player, Sight::default(), &blind);
        }
        // 上で、from にあることと pokemon が場にいることを確かめた。
        self.zones_mut(from.player).remove(from.zone, tool);
        if let Some(target) = self.zones_mut(to.player).pokemon_mut(pokemon) {
            target.attach_tool(tool);
        }
        self.update_knowledge(tool, from, to, Facing::Up, Watchers::NOBODY, &blind);
        if let (Some(tool), Some(pokemon)) = (self.card_view(tool), self.pokemon_ref(pokemon)) {
            self.emit(Event::ToolAttached {
                tool,
                from,
                pokemon,
            });
        }
        Ok(())
    }

    /// 場のポケモンに付いている `energy` を、場のポケモン `pokemon`（いちばん上のカード）に
    /// つけ替える。同じポケモンには、つけ替えない。
    ///
    /// # Errors
    ///
    /// - `energy` が、どの場のポケモンにも付いていない：[`ZoneError::NotAttached`]
    /// - `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    /// - `energy` が、もう `pokemon` に付いている：[`ZoneError::SameLocation`]
    pub(crate) fn move_energy(
        &mut self,
        energy: CardIdx,
        pokemon: CardIdx,
    ) -> Result<(), ZoneError> {
        let Some((from, holder)) = PlayerId::ALL.into_iter().find_map(|player| {
            let (zone, holder) = self.zones(player).holder_of_energy(energy)?;
            Some((Location::new(player, zone), holder))
        }) else {
            return Err(ZoneError::NotAttached(energy));
        };
        let to = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        if holder == pokemon {
            return Err(ZoneError::SameLocation(from));
        }
        let previous = self.pokemon_ref(holder);
        if let Some(source) = self.zones_mut(from.player).pokemon_mut(holder) {
            source.detach_energy(energy);
        }
        if let Some(target) = self.zones_mut(to.player).pokemon_mut(pokemon) {
            target.attach_energy(energy);
        }
        // 場から場への移動なので、両者とも知ったまま。
        if let (Some(energy), Some(from), Some(to)) =
            (self.card_view(energy), previous, self.pokemon_ref(pokemon))
        {
            self.emit(Event::EnergyMoved { energy, from, to });
        }
        Ok(())
    }

    /// 場のポケモンに付いているどうぐ `tool` を、場のポケモン `pokemon`（いちばん上のカード）につけ替える。
    ///
    /// # Errors
    ///
    /// [`GameState::move_energy`] と同じ。
    pub(crate) fn move_tool(&mut self, tool: CardIdx, pokemon: CardIdx) -> Result<(), ZoneError> {
        let Some((from, holder)) = PlayerId::ALL.into_iter().find_map(|player| {
            let (zone, holder) = self.zones(player).holder_of_tool(tool)?;
            Some((Location::new(player, zone), holder))
        }) else {
            return Err(ZoneError::NotAttached(tool));
        };
        let to = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        if holder == pokemon {
            return Err(ZoneError::SameLocation(from));
        }
        if let Some(source) = self.zones_mut(from.player).pokemon_mut(holder) {
            source.detach_tool(tool);
        }
        if let Some(target) = self.zones_mut(to.player).pokemon_mut(pokemon) {
            target.attach_tool(tool);
        }
        if let (Some(tool), Some(pokemon)) = (self.card_view(tool), self.pokemon_ref(pokemon)) {
            self.emit(Event::ToolAttached {
                tool,
                from,
                pokemon,
            });
        }
        Ok(())
    }

    /// 場のポケモンに付いている `energy` を、持ち主のトラッシュへ移す。
    ///
    /// # Errors
    ///
    /// `energy` が、どの場のポケモンにも付いていない：[`ZoneError::NotAttached`]
    pub(crate) fn discard_energy(&mut self, energy: CardIdx) -> Result<(), ZoneError> {
        self.detach_energy(energy, Pile::Discard)
    }

    /// 場のポケモンに付いている `energy` を、持ち主の `pile` へ移す。
    ///
    /// # Errors
    ///
    /// `energy` が、どの場のポケモンにも付いていない：[`ZoneError::NotAttached`]
    pub(crate) fn detach_energy(&mut self, energy: CardIdx, pile: Pile) -> Result<(), ZoneError> {
        let owner = self
            .card(energy)
            .ok_or(ZoneError::UnknownCard(energy))?
            .owner();
        let Some((from, holder)) = PlayerId::ALL.into_iter().find_map(|player| {
            let (zone, holder) = self.zones(player).holder_of_energy(energy)?;
            Some((Location::new(player, zone), holder))
        }) else {
            return Err(ZoneError::NotAttached(energy));
        };
        let (zone, end) = pile.place();
        let to = self.resting_place(energy, Location::new(owner, zone));
        let blind = self.blind_viewers(energy, from, to, Facing::Up, Sight::default());
        if let Some(pokemon) = self.zones_mut(from.player).pokemon_mut(holder) {
            pokemon.detach_energy(energy);
        }
        self.zones_mut(owner).insert_at(to.zone, energy, end);
        self.update_knowledge(energy, from, to, Facing::Up, Watchers::NOBODY, &blind);
        if to.zone != Zone::Discard {
            self.emit_move(energy, from, to, blind);
        } else if let (Some(energy), Some(pokemon)) =
            (self.card_view(energy), self.pokemon_ref(holder))
        {
            self.emit(Event::EnergyDiscarded { energy, pokemon });
        }
        Ok(())
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）に付いているどうぐ `tool` を、持ち主のトラッシュへ移す。
    ///
    /// # Errors
    ///
    /// - `pokemon` が場のポケモンでない：[`ZoneError::NotInPlay`]
    /// - `tool` が `pokemon` に付いていない：[`ZoneError::NotAttached`]
    pub(crate) fn discard_tool(
        &mut self,
        pokemon: CardIdx,
        tool: CardIdx,
    ) -> Result<(), ZoneError> {
        self.detach_tool(pokemon, tool, Pile::Discard)
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）に付いているどうぐ `tool` を、持ち主の `pile` へ移す。
    /// フレア団ハイパーギアは、`pile` に関わらずトラッシュに置く（カードの効果文）。
    ///
    /// # Errors
    ///
    /// [`GameState::discard_tool`] と同じ。
    pub(crate) fn detach_tool(
        &mut self,
        pokemon: CardIdx,
        tool: CardIdx,
        pile: Pile,
    ) -> Result<(), ZoneError> {
        let from = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let owner = self.card(tool).ok_or(ZoneError::UnknownCard(tool))?.owner();
        let pile = if is_flare_gear(self, tool) {
            Pile::Discard
        } else {
            pile
        };
        let (zone, end) = pile.place();
        let to = self.resting_place(tool, Location::new(owner, zone));
        let blind = self.blind_viewers(tool, from, to, Facing::Up, Sight::default());
        let detached = self
            .zones_mut(from.player)
            .pokemon_mut(pokemon)
            .is_some_and(|on_field| on_field.detach_tool(tool));
        if !detached {
            return Err(ZoneError::NotAttached(tool));
        }
        self.zones_mut(owner).insert_at(to.zone, tool, end);
        self.update_knowledge(tool, from, to, Facing::Up, Watchers::NOBODY, &blind);
        self.emit_move(tool, from, to, blind);
        Ok(())
    }

    /// `from` の `card` を、場のポケモン `pokemon`（いちばん上のカード）に重ねて進化させる。
    /// 付いているカードと番号は残り、受けていた効果は解除し、出した番は今の番になる。
    /// 場のカードは公開なので、両者が知る。
    /// 進化できるか（進化元、時期）はルールの側で確かめる。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// - `card` がアリーナに無い：[`ZoneError::UnknownCard`]
    /// - `from` がバトル場かベンチ：[`ZoneError::EvolveFromField`]
    /// - `card` が `from` に無い：[`ZoneError::NotInLocation`]
    /// - `pokemon` が、`from` のプレイヤーの場のポケモンでない：[`ZoneError::NotInPlay`]
    /// - 番の進行の間でない：[`ZoneError::NoTurn`]
    pub(crate) fn evolve(
        &mut self,
        card: CardIdx,
        from: Location,
        pokemon: CardIdx,
    ) -> Result<(), ZoneError> {
        if self.card(card).is_none() {
            return Err(ZoneError::UnknownCard(card));
        }
        if is_field(from.zone) {
            return Err(ZoneError::EvolveFromField(from));
        }
        if !self.zones(from.player).contains(from.zone, card) {
            return Err(ZoneError::NotInLocation {
                card,
                location: from,
            });
        }
        let Some((zone, evolving)) = self.zones(from.player).find_pokemon(pokemon) else {
            return Err(ZoneError::NotInPlay(pokemon));
        };
        let id = evolving.id();
        let turn = self.turn_number().ok_or(ZoneError::NoTurn)?;
        let kept = self.kept_conditions(pokemon);
        let to = Location::new(from.player, zone);
        let blind = self.blind_viewers(card, from, to, Facing::Up, Sight::default());
        if from.zone == Zone::Deck {
            self.leave_deck(card, from.player, Sight::default(), &blind);
        }
        // 上で、from にあることと pokemon が場にいることを確かめた。
        self.zones_mut(from.player).remove(from.zone, card);
        if let Some(target) = self.zones_mut(from.player).pokemon_mut(pokemon) {
            target.evolve(card, turn);
        }
        // 進化しても同じポケモンだが、受けていた効果は解除する（上級ガイド p.9、33）。
        self.clear_effects(id, pokemon, &kept);
        self.history_mut().forget(id);
        self.update_knowledge(card, from, to, Facing::Up, Watchers::NOBODY, &blind);
        if let (Some(card), Some(base)) = (self.card_view(card), self.card_view(pokemon)) {
            self.emit(Event::Evolved {
                card,
                from,
                pokemon: PokemonRef::new(id, base),
            });
        }
        // 下に重なったカードは表向きなので、裏向きのままだった保存データでも公開にする。
        self.turn_face_up(pokemon)
    }

    /// `player` のトラッシュの `card` をベンチに出し、同じトラッシュの `others` を組み合わせて、1 匹のポケモンにする。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// `others` のどれかがトラッシュに無い：[`ZoneError::NotInLocation`]。`card` は [`GameState::move_card`] と同じ。
    pub(crate) fn unite(
        &mut self,
        player: PlayerId,
        card: CardIdx,
        others: &[CardIdx],
    ) -> Result<(), ZoneError> {
        let [from, to] = [Zone::Discard, Zone::Bench].map(|zone| Location::new(player, zone));
        let zones = self.zones(player);
        let missing = |&&other: &&CardIdx| !zones.contains(Zone::Discard, other) || other == card;
        if let Some(&card) = others.iter().find(missing) {
            return Err(ZoneError::NotInLocation {
                card,
                location: from,
            });
        }
        self.move_card(card, from, to)?;
        for &other in others {
            let zones = self.zones_mut(player);
            zones.remove(Zone::Discard, other);
            if let Some(pokemon) = zones.pokemon_mut(card) {
                pokemon.unite(other);
            }
            self.update_knowledge(other, from, to, Facing::Up, Watchers::NOBODY, &[]);
            self.emit_move(other, from, to, ArrayVec::new());
        }
        Ok(())
    }

    /// 今の番の数。準備の間は `None`。
    fn turn_number(&self) -> Option<NonZeroU32> {
        self.core.board.turn.map(TurnInfo::number_nonzero)
    }

    /// `player` の手札の `card` を、直接バトル場に出す。バトルポケモンがいれば、空いているベンチにもどす。
    ///
    /// # Errors
    ///
    /// [`GameState::move_card`] と同じ。
    pub(crate) fn enter_active(
        &mut self,
        player: PlayerId,
        card: CardIdx,
    ) -> Result<(), ZoneError> {
        let place = |zone| Location::new(player, zone);
        let active = self.zones(player).active();
        let benched = active.map(|active| (active.id(), active.card()));
        if let Some((_, benched)) = benched {
            self.move_card(benched, place(Zone::Active), place(Zone::Bench))?;
        }
        self.move_card(card, place(Zone::Hand), place(Zone::Active))?;
        if let Some((pokemon, benched)) = benched {
            let facing = self.zones(player.opponent()).active();
            let facing = facing.map(FieldPokemon::id);
            self.push_trigger_event(TriggerEvent::Benched {
                pokemon,
                owner: player,
                facing,
            });
            self.update_sheltered();
            trigger::open_move_opportunities(self, player, None, Some(benched));
        }
        Ok(())
    }

    /// `player` のバトルポケモンと、ベンチの `bench_card` が上にあるポケモンを入れ替える。
    /// 付いているカードは、それぞれのポケモンに付いたまま。ベンチが満員でも入れ替えられる。
    /// ベンチにもどるポケモンは、受けていた効果を解除する。
    ///
    /// # Errors
    ///
    /// - バトル場にポケモンがいない：[`ZoneError::EmptyLocation`]
    /// - `bench_card` がベンチのポケモンのいちばん上のカードでない：[`ZoneError::NotInLocation`]
    pub(crate) fn switch_active(
        &mut self,
        player: PlayerId,
        bench_card: CardIdx,
    ) -> Result<(), ZoneError> {
        let zones = self.zones(player);
        let Some(active) = zones.active().map(FieldPokemon::id) else {
            return Err(ZoneError::EmptyLocation(Location::new(
                player,
                Zone::Active,
            )));
        };
        if !zones.contains(Zone::Bench, bench_card) {
            return Err(ZoneError::NotInLocation {
                card: bench_card,
                location: Location::new(player, Zone::Bench),
            });
        }
        let benched = zones.active().map(FieldPokemon::card);
        let promoted = zones
            .find_pokemon(bench_card)
            .map(|(_, pokemon)| pokemon.id());
        // 両方とも場に残り、表向きのまま位置が変わるだけなので、知識は変わらない。
        self.zones_mut(player).switch_active(bench_card);
        // ベンチにもどるポケモンだけが、受けていたワザの効果を解除する（上級ガイド p.8、25〜26）。
        if let Some(benched) = benched {
            self.clear_attack_effects(active, benched);
            self.core.board.player_effects.left_active(active);
            self.core.board.effects.left_active(active);
        }
        if let Some(promoted) = promoted {
            let turn = self.core.board.turn;
            self.history_mut()
                .record(turn, promoted, Happening::MovedFromBench);
        }
        if let (Some(active), Some(benched)) = (
            self.pokemon_ref(bench_card),
            benched.and_then(|card| self.pokemon_ref(card)),
        ) {
            self.emit(Event::Switched {
                player,
                active,
                benched,
            });
        }
        if let Some(pokemon) = benched.and_then(|card| self.pokemon_id(card)) {
            let facing = self.zones(player.opponent()).active();
            let facing = facing.map(FieldPokemon::id);
            self.push_trigger_event(TriggerEvent::Benched {
                pokemon,
                owner: player,
                facing,
            });
        }
        // 守る特性を持つポケモンが下がったら、出たポケモンの特性を使えるかを決める前に、効果を受ける。
        self.update_sheltered();
        trigger::open_move_opportunities(self, player, Some(bench_card), benched);
        Ok(())
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）のいちばん上のカードを、持ち主の手札か山札かトラッシュの `card` と
    /// 入れ替え、もとのカードを `card` があった領域（山札なら上）に置く。もとのカードがトラッシュに行けなければ、
    /// ロストゾーンに置く（公式 Q&A のクチナシ）。組み合わせて 1 匹になっていたカードは、すべて同じように動く。
    /// ほかはすべてそのまま引きつぐ。`card` がどこにも無いか、1 枚で 1 匹のポケモンになるカードでなければ、
    /// 何もせず `false`。
    ///
    /// # Errors
    ///
    /// `pokemon` が場のポケモンでない：[`ZoneError::NotInPlay`]
    pub(crate) fn replace_card(
        &mut self,
        card: CardIdx,
        pokemon: CardIdx,
    ) -> Result<bool, ZoneError> {
        let at = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let is_pokemon = self
            .card(card)
            .map(CardInstance::id)
            .filter(|&id| self.catalog.union_parts(id).is_empty())
            .and_then(|id| self.catalog.kind(id))
            .is_some_and(CardKind::is_pokemon);
        let from = [Zone::Hand, Zone::Deck, Zone::Discard]
            .into_iter()
            .find(|&zone| self.zones(at.player).contains(zone, card));
        let Some(zone) = from.filter(|_| is_pokemon) else {
            return Ok(false);
        };
        let from = Location::new(at.player, zone);
        let blind = self.blind_viewers(card, from, at, Facing::Up, Sight::default());
        if zone == Zone::Deck {
            self.leave_deck(card, at.player, Sight::default(), &blind);
        }
        if let (Some(id), Some(old)) = (self.pokemon_id(pokemon), self.card(pokemon)) {
            let old = old.id();
            self.effects_mut().name_attacks_of(id, old);
        }
        let zones = self.zones_mut(at.player);
        zones.remove(zone, card);
        let target = zones.pokemon_mut(pokemon);
        let united = target.map_or_else(Vec::new, |target| target.replace_card(card));
        let used = self.used_abilities().inherited(self, card);
        *self.used_abilities_mut() = used;
        let left = self.resting_place(pokemon, from);
        self.zones_mut(at.player)
            .insert_at(left.zone, pokemon, DeckEnd::Top);
        self.update_knowledge(card, from, at, Facing::Up, Watchers::NOBODY, &blind);
        self.update_knowledge(pokemon, at, left, Facing::Up, Watchers::EVERYONE, &[]);
        if let (Some(new), Some(old)) = (self.pokemon_ref(card), self.card_view(pokemon)) {
            self.emit(Event::CardReplaced {
                pokemon: new,
                old,
                with: from,
            });
        }
        if left != from {
            self.emit_move(pokemon, from, left, ArrayVec::new());
        }
        for other in united {
            let left = self.resting_place(other, from);
            self.zones_mut(at.player)
                .insert_at(left.zone, other, DeckEnd::Top);
            self.update_knowledge(other, at, left, Facing::Up, Watchers::EVERYONE, &[]);
            self.emit_move(other, at, left, ArrayVec::new());
        }
        Ok(true)
    }

    /// 持ち主の手札の `card` を、場のポケモン `pokemon`（いちばん上のカード）の上にかさね、そのポケモンにする。進化では
    /// ないので、付いているカード、ダメカン、特殊状態、受けている効果、場に出た番は、すべて残る（公式 Q&A の
    /// メタモン「へんしん」）。`card` が手札に無ければ、何もせず `false`。
    ///
    /// # Errors
    ///
    /// `pokemon` が場のポケモンでない：[`ZoneError::NotInPlay`]
    pub(crate) fn cover(&mut self, card: CardIdx, pokemon: CardIdx) -> Result<bool, ZoneError> {
        let at = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let hand = Location::new(at.player, Zone::Hand);
        if !self.zones(at.player).contains(Zone::Hand, card) {
            return Ok(false);
        }
        let blind = self.blind_viewers(card, hand, at, Facing::Up, Sight::default());
        if let (Some(id), Some(old)) = (self.pokemon_id(pokemon), self.card(pokemon)) {
            let old = old.id();
            self.effects_mut().name_attacks_of(id, old);
        }
        let zones = self.zones_mut(at.player);
        zones.remove(Zone::Hand, card);
        if let Some(target) = zones.pokemon_mut(pokemon) {
            target.cover(card);
        }
        self.update_knowledge(card, hand, at, Facing::Up, Watchers::NOBODY, &blind);
        if let (Some(new), Some(old)) = (self.pokemon_ref(card), self.card_view(pokemon)) {
            self.emit(Event::CardReplaced {
                pokemon: new,
                old,
                with: at,
            });
        }
        Ok(true)
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）のいちばん上の進化カードをはがし、持ち主の `to` に置く。
    /// 付いているカードとダメカンは残り、受けていた効果と特殊状態は解除する（上級ガイド p.9、33）。進化前の
    /// カードが無ければ、何もせず `false`。
    ///
    /// # Errors
    ///
    /// - `pokemon` が場のポケモンでない：[`ZoneError::NotInPlay`]
    /// - 番の進行の間でない：[`ZoneError::NoTurn`]
    pub(crate) fn devolve(&mut self, pokemon: CardIdx, to: Pile) -> Result<bool, ZoneError> {
        let at = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let turn = self.turn_number().ok_or(ZoneError::NoTurn)?;
        let id = self
            .pokemon_id(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let kept = self.kept_conditions(pokemon);
        let target = self.zones(at.player).field().find(|p| p.id() == id);
        let inherited = target.and_then(|target| self.inherited_card(target));
        if let Some(inherited) = inherited {
            self.used_abilities_mut().forget_inherited(id, inherited);
        }
        let zones = self.zones_mut(at.player);
        let removed = zones.pokemon_mut(pokemon).and_then(|p| p.devolve(turn));
        let Some(removed) = removed else {
            return Ok(false);
        };
        let (zone, end) = to.place();
        let to = self.resting_place(removed, Location::new(at.player, zone));
        self.zones_mut(at.player).insert_at(to.zone, removed, end);
        self.update_knowledge(removed, at, to, Facing::Up, Watchers::EVERYONE, &[]);
        let base = self.zones(at.player).field().find(|p| p.id() == id);
        if let Some(base) = base.map(FieldPokemon::card) {
            self.clear_effects(id, base, &kept);
            self.history_mut().forget(id);
            if let (Some(card), Some(pokemon)) = (self.card_view(removed), self.pokemon_ref(base)) {
                self.emit(Event::Devolved { card, to, pokemon });
            }
        }
        Ok(true)
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）の、ポケモンのカードを持ち主の手札にもどし、ほかのカードを
    /// すべてトラッシュする。
    ///
    /// # Errors
    ///
    /// `pokemon` が場のポケモンでない：[`ZoneError::NotInPlay`]
    pub(crate) fn return_pokemon_to_hand(&mut self, pokemon: CardIdx) -> Result<(), ZoneError> {
        self.move_only_pokemon(pokemon, Zone::Hand)
    }

    /// バトル場の `card`（場に出したトレーナーズ）を持ち主の山札の下にもどし、ついているカードをすべてトラッシュする。
    ///
    /// # Errors
    ///
    /// `card` が場のポケモンでない：[`ZoneError::NotInPlay`]
    pub(crate) fn return_doll_to_deck(&mut self, card: CardIdx) -> Result<(), ZoneError> {
        let from = self.discard_attached(card)?;
        self.move_to_deck(card, from, DeckEnd::Bottom, Sight::default())
    }

    /// [`GameState::return_pokemon_to_hand`] と同じだが、手札にもどさず、ロストゾーンに置く。
    ///
    /// # Errors
    ///
    /// `pokemon` が場のポケモンでない：[`ZoneError::NotInPlay`]
    pub(crate) fn lose_pokemon(&mut self, pokemon: CardIdx) -> Result<(), ZoneError> {
        self.move_only_pokemon(pokemon, Zone::LostZone)
    }

    /// 場のポケモン `pokemon` のいちばん上のカードをロストゾーンに置き、ほかのカードをすべてトラッシュする。
    ///
    /// # Errors
    ///
    /// `pokemon` が場のポケモンでない：[`ZoneError::NotInPlay`]
    pub(crate) fn lose_top_card(&mut self, pokemon: CardIdx) -> Result<(), ZoneError> {
        let from = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let discard = Location::new(from.player, Zone::Discard);
        self.move_card(pokemon, from, discard)?;
        // ◇ のカードなら、もうロストゾーンにある。
        if self.zones(from.player).contains(Zone::Discard, pokemon) {
            self.move_card(pokemon, discard, Location::new(from.player, Zone::LostZone))?;
        }
        Ok(())
    }

    /// 場のポケモン `pokemon` についているエネルギーとどうぐ。
    pub(crate) fn cards_attached_to(&self, pokemon: CardIdx) -> Vec<CardIdx> {
        let mut zones = PlayerId::ALL.into_iter().map(|player| self.zones(player));
        let on_field = zones.find_map(|zones| Some(zones.find_pokemon(pokemon)?.1));
        on_field.map_or_else(Vec::new, |pokemon| {
            let attached = pokemon.energies().iter().chain(pokemon.tools());
            attached.copied().collect()
        })
    }

    /// 場のポケモン `pokemon` についているカードを、`kept` のほかは、すべてロストゾーンに置く。
    pub(crate) fn lose_attached(
        &mut self,
        pokemon: CardIdx,
        kept: &[CardIdx],
    ) -> Result<(), ZoneError> {
        let (_, on_field) = PlayerId::ALL
            .into_iter()
            .find_map(|player| self.zones(player).find_pokemon(pokemon))
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let (energies, tools) = (on_field.energies().to_vec(), on_field.tools().to_vec());
        for energy in energies {
            if !kept.contains(&energy) {
                self.detach_energy(energy, Pile::LostZone)?;
            }
        }
        for tool in tools {
            if !kept.contains(&tool) {
                self.detach_tool(pokemon, tool, Pile::LostZone)?;
            }
        }
        Ok(())
    }

    /// 場の `card` が、トラッシュされるときに手札にもどるか。
    pub(crate) fn returns_to_hand(&self, card: CardIdx) -> bool {
        self.catalog.traits_in_game().returned_when_discarded && self.returns_when_discarded(card)
    }

    /// 場のポケモン `pokemon` のポケモンのカードだけを持ち主の `to` に動かし、ほかのカードをトラッシュする。
    fn move_only_pokemon(&mut self, pokemon: CardIdx, to: Zone) -> Result<(), ZoneError> {
        let from = self.discard_attached(pokemon)?;
        self.move_card(pokemon, from, Location::new(from.player, to))
    }

    /// 場のポケモン `pokemon` についているカードをすべてトラッシュし、`pokemon` のいる場所を返す。
    fn discard_attached(&mut self, pokemon: CardIdx) -> Result<Location, ZoneError> {
        let from = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let (energies, tools) = self
            .zones(from.player)
            .find_pokemon(pokemon)
            .map(|(_, pokemon)| (pokemon.energies().to_vec(), pokemon.tools().to_vec()))
            .unwrap_or_default();
        for energy in energies {
            self.discard_energy(energy)?;
        }
        for tool in tools {
            self.discard_tool(pokemon, tool)?;
        }
        Ok(from)
    }

    /// `player` のサイドをすべて、切って山札の下にもどし、同じ枚数を山札の上から、裏のままサイドに置く。サイドが
    /// 無ければ `false`。
    pub(crate) fn replace_prizes(&mut self, player: PlayerId) -> Result<bool, ZoneError> {
        let mut prizes = self.zones(player).prizes().to_vec();
        self.rng_mut().shuffle(&mut prizes);
        let sight = Sight {
            watchers: Watchers::NOBODY,
            among: None,
        };
        self.hide_at_deck_bottom(&prizes, sight);
        for _ in &prizes {
            self.move_deck_top(player, Location::new(player, Zone::Prizes))?;
        }
        Ok(!prizes.is_empty())
    }

    /// `player` の、ウラになっているサイドを、状態の乱数で切り、空いた所に置き直す。どのカードがあるかの知識は
    /// 残り、位置の知識は消える。
    pub(crate) fn shuffle_prizes(&mut self, player: PlayerId) {
        let prizes = self.zones(player).prizes().to_vec();
        let (slots, mut cards): (Vec<usize>, Vec<CardIdx>) = (prizes.into_iter().enumerate())
            .filter(|&(_, card)| !self.is_face_up_prize(card))
            .unzip();
        self.rng_mut().shuffle(&mut cards);
        let zones = self.zones_mut(player);
        for &card in &cards {
            zones.remove(Zone::Prizes, card);
        }
        for (slot, &card) in slots.into_iter().zip(&cards) {
            zones.insert_prize(slot, card);
        }
        for card in cards {
            if let Some(instance) = self.card_mut(card) {
                for viewer in PlayerId::ALL {
                    instance.forget_position(viewer);
                }
            }
        }
        self.emit(Event::PrizesShuffled { player });
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）に、`attacker` のワザのダメージでダメカンを
    /// `counters` 個のせる。
    ///
    /// # Errors
    ///
    /// `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    pub(crate) fn place_damage_counters(
        &mut self,
        pokemon: CardIdx,
        counters: DamageCounters,
        attacker: Option<CardIdx>,
    ) -> Result<(), ZoneError> {
        let placed = self.add_damage_counters(pokemon, counters)?;
        if placed != DamageCounters::default()
            && let Some(pokemon) = self.pokemon_ref(pokemon)
        {
            self.emit(Event::Damaged {
                pokemon,
                counters: placed,
                attacker: attacker.and_then(|card| self.pokemon_ref(card)),
            });
        }
        Ok(())
    }

    /// ワザのダメージではなく、効果で場のポケモン `pokemon`（いちばん上のカード）にダメカンを
    /// `counters` 個のせる。弱点・抵抗力などは計算しない（上級ガイド p.27）。のせた数を返す。
    ///
    /// # Errors
    ///
    /// `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    pub(crate) fn put_damage_counters(
        &mut self,
        pokemon: CardIdx,
        counters: DamageCounters,
        source: Option<CardIdx>,
    ) -> Result<DamageCounters, ZoneError> {
        let placed = self.add_damage_counters(pokemon, counters)?;
        if placed != DamageCounters::default()
            && let Some(pokemon) = self.pokemon_ref(pokemon)
        {
            self.emit(Event::DamageCountersPlaced {
                pokemon,
                counters: placed,
                source: source.and_then(|card| self.card_view(card)),
            });
        }
        Ok(placed)
    }

    /// ダメカンをのせ、実際に増えた数を返す。上限で止まったときは、のせる数より少ない。
    fn add_damage_counters(
        &mut self,
        pokemon: CardIdx,
        counters: DamageCounters,
    ) -> Result<DamageCounters, ZoneError> {
        let location = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let target = self
            .zones_mut(location.player)
            .pokemon_mut(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let before = target.damage_counters();
        target.place_damage_counters(counters);
        Ok(DamageCounters(
            target.damage_counters().0.saturating_sub(before.0),
        ))
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）を、効果できぜつさせる。きぜつの処理は、次の確認
    /// （`knockout`）で行う。すでに同じ状態なら `false`。
    ///
    /// # Errors
    ///
    /// `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    pub(crate) fn knock_out(&mut self, pokemon: CardIdx) -> Result<bool, ZoneError> {
        let location = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let target = self
            .zones_mut(location.player)
            .pokemon_mut(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let newly = !target.is_knocked_out_by_effect();
        target.knock_out();
        Ok(newly)
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）のダメカンを、多くても `counters` 個取り除く
    /// （HP を回復する）。取り除いた数を返す。1 個以上取り除いたら、この番に回復したと記録する
    /// （上級ガイド p.65、10 以上の回復）。
    ///
    /// # Errors
    ///
    /// `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    pub(crate) fn heal(
        &mut self,
        pokemon: CardIdx,
        counters: DamageCounters,
    ) -> Result<DamageCounters, ZoneError> {
        let location = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let target = self
            .zones_mut(location.player)
            .pokemon_mut(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let removed = target.remove_damage_counters(counters);
        let id = target.id();
        if removed != DamageCounters::default() {
            let turn = self.core.board.turn;
            self.history_mut().record(turn, id, Happening::Healed);
            if let Some(pokemon) = self.pokemon_ref(pokemon) {
                self.emit(Event::Healed {
                    pokemon,
                    counters: removed,
                });
            }
        }
        Ok(removed)
    }

    /// `pokemon` から、のっているダメカンを `counters` 個まで取り除く。回復ではないので、
    /// 「回復していたなら」の記録はしない。取り除いた数を返す。
    pub(crate) fn remove_damage_counters(
        &mut self,
        pokemon: CardIdx,
        counters: DamageCounters,
    ) -> Result<DamageCounters, ZoneError> {
        let location = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        let removed = self
            .zones_mut(location.player)
            .pokemon_mut(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?
            .remove_damage_counters(counters);
        if removed != DamageCounters::default()
            && let Some(pokemon) = self.pokemon_ref(pokemon)
        {
            self.emit(Event::DamageCountersRemoved {
                pokemon,
                counters: removed,
            });
        }
        Ok(removed)
    }

    /// いちばん上のカードが `pokemon` の場のポケモンの場所。
    pub(crate) fn find_pokemon(&self, pokemon: CardIdx) -> Option<Location> {
        PlayerId::ALL.into_iter().find_map(|player| {
            let (zone, _) = self.zones(player).find_pokemon(pokemon)?;
            Some(Location::new(player, zone))
        })
    }

    /// 同じカードのうち、どの 1 枚を使うかの順。小さいものから使う（docs/design-decisions.md 5 章）。
    ///
    /// 知っているプレイヤーの多いもの、その中で `CardIdx` の小さいものが先。相手が知っている 1 枚を先に動かせば、
    /// 手札に残るカードについて何も伝わらない（7.1）。
    pub(crate) fn copy_rank(&self, card: CardIdx) -> impl Ord + use<> {
        let knowers = self.card(card).map_or(0, |instance| {
            let players = PlayerId::ALL.into_iter();
            players.filter(|&p| instance.is_known_by(p)).count()
        });
        (Reverse(knowers), card)
    }

    /// `cards` のうち `keep` を満たすカードを、同じカード ID ごとに 1 枚にまとめる。並びは `cards` の順
    /// （docs/design-decisions.md 5 章）。
    ///
    /// 残すのは、[`GameState::copy_rank`] の最も小さい 1 枚。
    pub(crate) fn distinct_cards(
        &self,
        cards: &[CardIdx],
        keep: impl Fn(CardKind) -> bool,
    ) -> Vec<CardIdx> {
        let kept = self.distinct_kinds(cards, keep).into_iter();
        kept.map(|distinct| distinct.card).collect()
    }

    /// [`GameState::distinct_cards`] のカードと、その ID と種類。
    pub(crate) fn distinct_kinds(
        &self,
        cards: &[CardIdx],
        keep: impl Fn(CardKind) -> bool,
    ) -> SmallVec<[DistinctCard; 16]> {
        // 種類は少ないので、並びのまま探す。
        let mut kept: SmallVec<[DistinctCard; 16]> = SmallVec::new();
        for (i, &card) in cards.iter().enumerate() {
            let Some(id) = self.card(card).map(CardInstance::id) else {
                continue;
            };
            if let Some(best) = kept.iter_mut().find(|kept| kept.id == id) {
                if self.copy_rank(card) < self.copy_rank(best.card) {
                    (best.card, best.position) = (card, i);
                }
            } else if let Some(kind) = self.catalog.kind(id).filter(|&kind| keep(kind)) {
                kept.push(DistinctCard {
                    card,
                    id,
                    kind,
                    position: i,
                });
            }
        }
        kept.sort_unstable_by_key(|distinct| distinct.position);
        kept
    }

    /// `player` の山札の上のカードを `to` へ動かし、そのカードを返す。
    ///
    /// 失敗したときは状態を変えない。
    ///
    /// # Errors
    ///
    /// - 山札が無い：[`ZoneError::EmptyLocation`]
    /// - そのほかは [`GameState::move_card`] と同じ。
    pub(crate) fn move_deck_top(
        &mut self,
        player: PlayerId,
        to: Location,
    ) -> Result<CardIdx, ZoneError> {
        let from = Location::new(player, Zone::Deck);
        let Some(&top) = self.zones(player).deck().last() else {
            return Err(ZoneError::EmptyLocation(from));
        };
        if self.card(top).is_none() {
            return Err(ZoneError::UnknownCard(top));
        }
        let to = self.resting_place(top, to);
        if from == to {
            return Err(ZoneError::SameLocation(from));
        }
        if !self.zones(to.player).has_room(to.zone) {
            return Err(ZoneError::LocationFull(to));
        }
        if is_field(to.zone) {
            self.unissued_pokemon_id()?;
        }
        // いちばん上のカードが動くことは両者に分かるので、位置を知っていれば、どのカードかも分かる。
        let among = [top];
        let sight = Sight {
            among: Some(&among),
            ..Sight::default()
        };
        let blind = self.blind_viewers(top, from, to, Facing::Up, sight);
        self.leave_deck(top, player, sight, &blind);
        // 上で山札が空でないことを確かめたので、取り出すのは top。
        // to は山札ではないので、取り出しても to の空きは変わらず、必ず置ける。
        self.zones_mut_to_move(player, from.zone, to.zone)
            .pop_deck_top();
        if is_field(to.zone) {
            let pokemon = self.issue_pokemon_id(top, self.turn_number());
            let id = pokemon.id();
            self.zones_mut(to.player).insert_pokemon(to.zone, pokemon);
            self.shelter_entered(to.player, id);
        } else {
            self.zones_mut_to_move(to.player, from.zone, to.zone)
                .insert(to.zone, top);
        }
        self.update_knowledge(top, from, to, Facing::Up, Watchers::NOBODY, &blind);
        self.emit_move(top, from, to, blind);
        Ok(top)
    }

    /// `player` が山札のいちばん下のカードを引く。山札が無ければ、何もせずに `false`。
    pub(crate) fn draw_deck_bottom(&mut self, player: PlayerId) -> Result<bool, ZoneError> {
        let Some(&bottom) = self.zones(player).deck().first() else {
            return Ok(false);
        };
        // いちばん下のカードが動くことは、両者に分かる。
        let among = [bottom];
        let sight = Sight {
            among: Some(&among),
            ..Sight::default()
        };
        let [from, to] = [Zone::Deck, Zone::Hand].map(|zone| Location::new(player, zone));
        self.move_card_facing(bottom, from, to, Facing::Up, DeckEnd::Top, sight)?;
        Ok(true)
    }

    /// `card` を `from` から `to` へ動かすのが見えないプレイヤー。動かす前に呼ぶ。
    ///
    /// `sight` で知っているか、移動先でカードが見えるか、移動元でどのカードか分かっていれば、見える。
    fn blind_viewers(
        &self,
        card: CardIdx,
        from: Location,
        to: Location,
        facing: Facing,
        sight: Sight<'_>,
    ) -> ArrayVec<PlayerId, 2> {
        PlayerId::ALL
            .into_iter()
            .filter(|&viewer| {
                let sees_source = match from.zone {
                    Zone::Hand => from.player == viewer,
                    Zone::Active
                    | Zone::Bench
                    | Zone::Discard
                    | Zone::Stadium
                    | Zone::Playing
                    | Zone::LostZone => self
                        .card(card)
                        .is_some_and(|instance| instance.is_known_by(viewer)),
                    Zone::Deck => sight.is_only(card) && self.has_pinned(card, from.player, viewer),
                    // 何枚目のサイドが動くかは、両者に見える。
                    Zone::Prizes => self
                        .card(card)
                        .is_some_and(|instance| instance.is_placed_by(viewer)),
                };
                !sight.watchers.contains(viewer)
                    && !sees_source
                    && !sees_destination(to, facing, viewer)
            })
            .collect()
    }

    /// `owner` の山札の `card` がある位置に、どのカードがあるかを、`viewer` が知っているか。
    fn has_pinned(&self, card: CardIdx, owner: PlayerId, viewer: PlayerId) -> bool {
        let Some(instance) = self.card(card) else {
            return false;
        };
        let is_alone = |group| {
            let deck = self.zones(owner).deck().iter();
            let members = deck.filter(|&&other| {
                self.card(other)
                    .is_some_and(|other| other.group_of(viewer) == Some(group))
            });
            members.count() == 1
        };
        instance.is_placed_by(viewer) || instance.group_of(viewer).is_some_and(is_alone)
    }

    /// `owner` の山札から `card` を抜く前に、抜いたあとは分からなくなる位置の知識を消す。
    ///
    /// 何枚目が抜けるかを知っていれば、残りの位置はずれるだけなので消さない。知らなければ、抜けたかも
    /// しれない位置の範囲（`sight` の `among`。無ければ山札のどこでも）にある知識を消す。範囲の外は、
    /// 何枚ずれるかが分かるので残る。範囲は両者に分かることだけで決まるので、残った知識から、範囲の中の
    /// どれが抜けたかは分からない。
    fn leave_deck(&mut self, card: CardIdx, owner: PlayerId, sight: Sight<'_>, blind: &[PlayerId]) {
        let Board { cards, players, .. } = self.core.board.minor_mut();
        // 1 枚ごとに共有を確かめないよう、先に借りる。
        let cards = cards.as_mut_slice();
        let zones = match owner {
            PlayerId::P0 => &players[0],
            PlayerId::P1 => &players[1],
        };
        let deck = zones.deck();
        let anchored = |cards: &[CardInstance], viewer| {
            deck.iter().any(|&other| {
                cards
                    .get(other.as_usize())
                    .is_some_and(|instance| instance.is_anchored_by(viewer))
            })
        };
        for viewer in PlayerId::ALL {
            let sees = !blind.contains(&viewer);
            let moved = cards.get(card.as_usize());
            let placed = moved.is_some_and(|instance| instance.is_placed_by(viewer));
            // 抜ける位置がこの 1 枚に決まっていて、その位置の知識が無ければ、消すものは無い。
            let nothing_there = sight.is_only(card)
                && moved.is_none_or(|instance| !instance.is_anchored_by(viewer));
            if nothing_there || (sees && placed) || !anchored(cards, viewer) {
                continue;
            }
            let possible = |other: &CardIdx| sight.among.is_none_or(|among| among.contains(other));
            let first = deck.iter().position(possible).unwrap_or(0);
            let last = deck.iter().rposition(possible);
            let range = first..last.map_or(deck.len(), |last| last.saturating_add(1));
            // 抜ける位置が 1 つに決まっていて、カードも見えるなら、同じ組のほかのカードは残りの位置にある。
            let only_card = sees && range.len() == 1;
            let mut broken: Vec<NonZeroU8> = Vec::new();
            for &other in deck.get(range).unwrap_or_default() {
                if let Some(instance) = cards.get_mut(other.as_usize()) {
                    if !only_card {
                        broken.extend(instance.group_of(viewer));
                    }
                    instance.forget_position(viewer);
                }
            }
            for &other in deck {
                if let Some(instance) = cards.get_mut(other.as_usize())
                    && instance
                        .group_of(viewer)
                        .is_some_and(|group| broken.contains(&group))
                {
                    instance.set_group(viewer, None);
                }
            }
        }
    }

    /// 動かしたあとの知識の変化（docs/design-decisions.md 7.1）。山札から動かすときは、動かす前に
    /// [`GameState::leave_deck`] を呼んでおく。
    fn update_knowledge(
        &mut self,
        card: CardIdx,
        from: Location,
        to: Location,
        facing: Facing,
        watchers: Watchers,
        blind: &[PlayerId],
    ) {
        self.forget_used_in_discard(card, from, to);
        self.update_known_cards(card, from, watchers.or_seeing(to, facing), blind);
        self.settle_position(card, to, blind);
        self.deduce_prizes(from.player);
    }

    /// `card` がトラッシュを離れたら、トラッシュで使った特性の記録を消す。もどってくれば、同じ番にまた使える
    /// （公式 Q&A のタマタマ「ぞうしょく」）。
    fn forget_used_in_discard(&mut self, card: CardIdx, from: Location, to: Location) {
        if from.zone != Zone::Discard
            || to.zone == Zone::Discard
            || !self.used_abilities().cards().any(|used| used == card)
        {
            return;
        }
        let Some(id) = self.card(card).map(CardInstance::id) else {
            return;
        };
        let abilities = self.catalog.abilities(id);
        let used = &mut self.core.board.minor_mut().used_abilities;
        used.forget_out_of_play(card, |ability| {
            let ability = abilities.get(usize::from(ability.0));
            ability.is_some_and(|ability| ability.activated_in_discard.is_some())
        });
    }

    /// 山札の上か下か、サイドに置いた `card` の位置を、移動が見えて、そのカードを知っている側が知る。
    fn settle_position(&mut self, card: CardIdx, to: Location, blind: &[PlayerId]) {
        if let Some(moved) = self.card_mut(card) {
            moved.set_face_up(false);
            let ordered = matches!(to.zone, Zone::Deck | Zone::Prizes);
            for viewer in PlayerId::ALL {
                let placed = ordered && moved.is_known_by(viewer) && !blind.contains(&viewer);
                moved.forget_position(viewer);
                moved.set_placed(viewer, placed);
            }
        }
    }

    /// `player` が自分の山札のカードをすべて知っていれば、サイドに何があるかも知る。
    ///
    /// 自分のデッキのカードのうち、自分に見えないのは山札とサイドだけなので、デッキリストから見えている
    /// カードを引いた残りがサイドになる。並びは分からない。知ったことは、山札を切っても変わらない。
    fn deduce_prizes(&mut self, player: PlayerId) {
        let zones = self.zones(player);
        // 山札は下から順に見せるので、上から確かめれば、見せている途中ではすぐに終わる。
        let knows_deck = zones
            .deck()
            .iter()
            .rev()
            .all(|&card| self.is_known(card, player));
        if !knows_deck
            || zones
                .prizes()
                .iter()
                .all(|&card| self.is_known(card, player))
        {
            return;
        }
        for card in zones.prizes().to_vec() {
            if let Some(instance) = self.card_mut(card) {
                instance.set_known(player, true);
            }
        }
    }

    /// 動かしたあとの、どのカードを知っているかの変化。
    ///
    /// `knowing`（移動を知っている側と、移動先でカードが見える側）は、そのカードを知る。移動が見えない側
    /// （`blind`）は、動いたカードと、移動元に残ったカードのうち、動いたかもしれないカードの知識を失う。
    /// どれが動いたかを区別できず、残すと知識の差から何が動いたか分かってしまうため。山札の、抜けていない
    /// と分かる位置にあるカード（[`GameState::leave_deck`] のあとも位置を知っているカード）は残す。
    ///
    /// 非公開の領域の知識は、同じカード ID の何枚を知っているかとして扱う。移動が見える側も、
    /// 知らない 1 枚が動いたなら、移動元に残った同じカードの知識を 1 枚ぶん失う。
    /// 同じカードのどれが動いても、残りの知識が同じになるようにするため。
    fn update_known_cards(
        &mut self,
        card: CardIdx,
        from: Location,
        knowing: Watchers,
        blind: &[PlayerId],
    ) {
        let Board { cards, players, .. } = self.core.board.minor_mut();
        // 1 枚ごとに共有を確かめないよう、先に借りる。
        let cards = cards.as_mut_slice();
        let Some(moved) = cards.get(card.as_usize()) else {
            return;
        };
        let id = moved.id();
        let knew = PlayerId::ALL.map(|viewer| moved.is_known_by(viewer));
        for viewer in PlayerId::ALL {
            if knowing.contains(viewer)
                && let Some(instance) = cards.get_mut(card.as_usize())
            {
                instance.set_known(viewer, true);
            }
        }
        let zones = match from.player {
            PlayerId::P0 => &players[0],
            PlayerId::P1 => &players[1],
        };
        let remaining: &[CardIdx] = match from.zone {
            Zone::Hand => zones.hand(),
            Zone::Deck => zones.deck(),
            Zone::Prizes => zones.prizes(),
            // 公開の領域は並びが見えるので、ほかのカードと取り違えない。
            Zone::Active
            | Zone::Bench
            | Zone::Discard
            | Zone::Stadium
            | Zone::Playing
            | Zone::LostZone => &[],
        };
        // 残ったカードのうち、動いたカードと取り違えうるもの。
        let confusable = |instance: &CardInstance, viewer: PlayerId| {
            instance.is_known_by(viewer) && !instance.is_anchored_by(viewer)
        };
        for &viewer in blind {
            if let Some(instance) = cards.get_mut(card.as_usize()) {
                instance.set_known(viewer, false);
            }
            for &other in remaining {
                if let Some(instance) = cards.get_mut(other.as_usize())
                    && confusable(instance, viewer)
                {
                    instance.set_known(viewer, false);
                }
            }
        }
        for (viewer, knew) in PlayerId::ALL.into_iter().zip(knew) {
            if knew || blind.contains(&viewer) {
                continue;
            }
            // どれを消しても知っている枚数は同じなので、添字の最も大きい 1 枚に決める。
            let forgotten = remaining
                .iter()
                .copied()
                .filter(|&other| {
                    cards
                        .get(other.as_usize())
                        .is_some_and(|instance| instance.id() == id && confusable(instance, viewer))
                })
                .max();
            if let Some(instance) = forgotten.and_then(|other| cards.get_mut(other.as_usize())) {
                instance.set_known(viewer, false);
            }
        }
    }

    /// `player` の山札を、状態の乱数で切る。
    ///
    /// 山札のどのカードも、両者とも知らない状態になる。持ち主の知識も消すのは、
    /// 山札の上から裏向きで動かしたカード（サイドなど）を、残りの知識との差から特定させないため。
    /// 持ち主が山札の中身を知っていることは、デッキリストから分かる（docs/design-decisions.md 7.1）。
    pub(crate) fn shuffle_deck(&mut self, player: PlayerId) {
        let Core { board, rng, .. } = &mut *self.core;
        let Board { cards, players, .. } = board.minor_mut();
        // 1 枚ごとに共有を確かめないよう、先に借りる。
        let cards = cards.as_mut_slice();
        let zones = match player {
            PlayerId::P0 => &mut players[0],
            PlayerId::P1 => &mut players[1],
        };
        rng.shuffle(zones.deck_mut());
        for &card in zones.deck() {
            if let Some(instance) = cards.get_mut(card.as_usize()) {
                for viewer in PlayerId::ALL {
                    instance.set_known(viewer, false);
                }
            }
        }
        self.emit(Event::DeckShuffled { player });
    }

    /// `card` を `viewer` に見せる（「相手に見せる」効果、山札を見る効果）。
    /// 見せたあと、`viewer` はそのカードが今の領域にあると知っている。
    ///
    /// # Errors
    ///
    /// `card` がアリーナに無い：[`ZoneError::UnknownCard`]
    pub(crate) fn reveal(&mut self, card: CardIdx, viewer: PlayerId) -> Result<(), ZoneError> {
        let instance = self.card_mut(card).ok_or(ZoneError::UnknownCard(card))?;
        // 見る側と、前から知っている側には、どのカードか見える。
        let blind = PlayerId::ALL
            .into_iter()
            .filter(|&player| player != viewer && !instance.is_known_by(player))
            .collect();
        instance.set_known(viewer, true);
        let owner = instance.owner();
        if let Some(card) = self.card_view(card) {
            self.events.push_hidden(
                Event::CardRevealed {
                    card,
                    owner,
                    to: viewer,
                },
                blind,
            );
        }
        if viewer == owner {
            self.deduce_prizes(owner);
        }
        Ok(())
    }

    /// `card` を全員に見せる。持ち主の相手には、前から知っているカードでも、見せたことを出来事で伝える。
    /// 同じ効果で見たばかりのプレイヤー `just_seen` には、重ねて伝えない。
    ///
    /// # Errors
    ///
    /// [`GameState::reveal`] と同じ。
    pub(crate) fn show(
        &mut self,
        card: CardIdx,
        just_seen: Option<PlayerId>,
    ) -> Result<(), ZoneError> {
        let owner = self.card(card).ok_or(ZoneError::UnknownCard(card))?.owner();
        for viewer in PlayerId::ALL {
            let again = viewer != owner && just_seen != Some(viewer);
            if again || !self.is_known(card, viewer) {
                self.reveal(card, viewer)?;
            }
        }
        Ok(())
    }

    /// 山札かサイドの決まった位置の `card` を `viewer` に見せる。位置も知る。
    ///
    /// # Errors
    ///
    /// [`GameState::reveal`] と同じ。
    pub(crate) fn reveal_in_place(
        &mut self,
        card: CardIdx,
        viewer: PlayerId,
    ) -> Result<(), ZoneError> {
        self.reveal(card, viewer)?;
        if let Some(instance) = self.card_mut(card) {
            instance.set_placed(viewer, true);
        }
        Ok(())
    }

    /// `viewer` が、もう見た `card` の、今の領域での位置も知る。
    pub(crate) fn learn_place(&mut self, card: CardIdx, viewer: PlayerId) {
        let instance = self.card_mut(card);
        if let Some(instance) = instance.filter(|card| card.is_known_by(viewer)) {
            instance.set_placed(viewer, true);
        }
    }

    /// `player` のサイドのうち、`card` がオモテになっているか。
    pub(crate) fn is_face_up_prize(&self, card: CardIdx) -> bool {
        self.card(card).is_some_and(CardInstance::is_face_up)
    }

    /// サイドの `card` をオモテにする。対戦が終わるまで、オモテのまま。
    pub(crate) fn turn_prize_face_up(&mut self, card: CardIdx) {
        self.set_prize_face_up(card);
        if let Some(card) = self.card_view(card) {
            self.emit(Event::TurnedFaceUp { card });
        }
    }

    fn set_prize_face_up(&mut self, card: CardIdx) {
        if let Some(instance) = self.card_mut(card) {
            for viewer in PlayerId::ALL {
                instance.set_known(viewer, true);
                instance.set_placed(viewer, true);
            }
            instance.set_face_up(true);
        }
    }

    /// サイドの `prize` を持ち主の手札に加え、手札か使用中の `card` を同じ位置に置く。オモテだったサイドは、入れ替えても
    /// オモテのまま。`watchers` は、手札のどのカードが動くかを知っている。どちらかがもう無ければ、何もせず
    /// `false`。
    pub(crate) fn swap_prize(&mut self, prize: CardIdx, card: CardIdx, watchers: Watchers) -> bool {
        let Some(owner) = self.card(prize).map(CardInstance::owner) else {
            return false;
        };
        let (prizes, hand) = (
            Location::new(owner, Zone::Prizes),
            Location::new(owner, Zone::Hand),
        );
        let zones = self.zones(owner);
        let slot = zones.prizes().iter().position(|&other| other == prize);
        let held = [Zone::Hand, Zone::Playing];
        let held = held.into_iter().find(|&zone| zones.contains(zone, card));
        let Some((slot, held)) = slot.zip(held.map(|zone| Location::new(owner, zone))) else {
            return false;
        };
        let face_up = self.is_face_up_prize(prize);
        let blind = self.blind_viewers(prize, prizes, hand, Facing::Up, Sight::default());
        let zones = self.zones_mut(owner);
        zones.remove(Zone::Prizes, prize);
        zones.insert(Zone::Hand, prize);
        self.update_knowledge(prize, prizes, hand, Facing::Up, Watchers::NOBODY, &blind);
        self.emit_move(prize, prizes, hand, blind);
        let blind = self.blind_viewers(card, held, prizes, Facing::Up, watchers.into());
        let zones = self.zones_mut(owner);
        zones.remove(held.zone, card);
        zones.insert_prize(slot, card);
        self.update_knowledge(card, held, prizes, Facing::Up, watchers, &blind);
        if face_up {
            self.set_prize_face_up(card);
        }
        let blind = if face_up { ArrayVec::new() } else { blind };
        self.emit_move(card, held, prizes, blind);
        true
    }

    /// 手札かトラッシュの `card` を、ウラにして持ち主のサイドの後ろに置く。`watchers` は、どのカードが動くかを知って
    /// いる。どちらにも無ければ、何もせず `false`。
    pub(crate) fn put_in_prizes(
        &mut self,
        card: CardIdx,
        watchers: Watchers,
    ) -> Result<bool, ZoneError> {
        let owner = self.card(card).ok_or(ZoneError::UnknownCard(card))?.owner();
        let from = [Zone::Hand, Zone::Discard]
            .into_iter()
            .find(|&zone| self.zones(owner).contains(zone, card));
        let Some(from) = from.map(|zone| Location::new(owner, zone)) else {
            return Ok(false);
        };
        let prizes = Location::new(owner, Zone::Prizes);
        self.move_card_watched(card, from, prizes, DeckEnd::Top, watchers)?;
        Ok(true)
    }

    /// ウラのサイド `prize` を、持ち主の山札のいちばん上のカードと、ウラのまま入れ替える。何枚目のサイドと、
    /// いちばん上のカードが動くことは、両者に見える。入れ替えられなければ、何もせず `false`。
    pub(crate) fn swap_prize_with_deck_top(&mut self, prize: CardIdx) -> bool {
        let Some(owner) = self.card(prize).map(CardInstance::owner) else {
            return false;
        };
        let [prizes, deck] = [Zone::Prizes, Zone::Deck].map(|zone| Location::new(owner, zone));
        let zones = self.zones(owner);
        let slot = zones.prizes().iter().position(|&other| other == prize);
        let Some((slot, &top)) = slot.zip(zones.deck().last()) else {
            return false;
        };
        if self.is_face_up_prize(prize) {
            return false;
        }
        let blind_to_prize = self.blind_viewers(prize, prizes, deck, Facing::Up, Sight::default());
        self.zones_mut(owner).remove(Zone::Prizes, prize);
        self.update_knowledge(
            prize,
            prizes,
            deck,
            Facing::Up,
            Watchers::NOBODY,
            &blind_to_prize,
        );
        let only = [top];
        let sight = Sight {
            watchers: Watchers::NOBODY,
            among: Some(&only),
        };
        let blind_to_top = self.blind_viewers(top, deck, prizes, Facing::Up, sight);
        self.leave_deck(top, owner, sight, &blind_to_top);
        let zones = self.zones_mut(owner);
        zones.remove(Zone::Deck, top);
        zones.insert_at(Zone::Deck, prize, DeckEnd::Top);
        zones.insert_prize(slot, top);
        self.update_knowledge(
            top,
            deck,
            prizes,
            Facing::Up,
            Watchers::NOBODY,
            &blind_to_top,
        );
        self.emit_move(prize, prizes, deck, blind_to_prize);
        self.emit_move(top, deck, prizes, blind_to_top);
        true
    }

    /// `cards` を、カード ID、番号の順に並べる。見えない領域のカードを続けて見せるときに使い、領域の中の
    /// 並び（いつ引いたかなど）が、出来事の順から分からないようにする。
    pub(crate) fn sort_for_showing(&self, cards: &mut [CardIdx]) {
        cards.sort_unstable_by_key(|&card| (self.card(card).map(CardInstance::id), card));
    }

    /// 裏向きの `card` を表にする。両者が知る（準備で、サイドを置いたあと）。
    /// もう両者が知っていれば何もしない。
    ///
    /// # Errors
    ///
    /// `card` がアリーナに無い：[`ZoneError::UnknownCard`]
    pub(crate) fn turn_face_up(&mut self, card: CardIdx) -> Result<(), ZoneError> {
        let instance = self.card_mut(card).ok_or(ZoneError::UnknownCard(card))?;
        if PlayerId::ALL
            .into_iter()
            .all(|player| instance.is_known_by(player))
        {
            return Ok(());
        }
        for viewer in PlayerId::ALL {
            instance.set_known(viewer, true);
        }
        if let Some(card) = self.card_view(card) {
            self.emit(Event::TurnedFaceUp { card });
        }
        Ok(())
    }

    /// `player` のベンチの枠の数を変える（スタジアムが出たときや、なくなったとき）。
    ///
    /// 枠が減ってベンチのポケモンが多すぎるとき、どれをトラッシュするかはルールの側で決め、
    /// 先にトラッシュしてから呼ぶ。
    ///
    /// # Errors
    ///
    /// - `capacity` が [`MAX_BENCH`] を超える：[`ZoneError::InvalidBenchCapacity`]
    /// - 今のベンチの枚数が `capacity` を超える：[`ZoneError::BenchOverCapacity`]
    #[cfg(test)]
    pub(crate) fn set_bench_capacity(
        &mut self,
        player: PlayerId,
        capacity: u8,
    ) -> Result<(), ZoneError> {
        if usize::from(capacity) > MAX_BENCH {
            return Err(ZoneError::InvalidBenchCapacity(capacity));
        }
        let zones = self.zones_mut(player);
        if zones.bench().len() > usize::from(capacity) {
            return Err(ZoneError::BenchOverCapacity { player, capacity });
        }
        zones.set_bench_capacity(capacity);
        Ok(())
    }

    /// 不変条件を確かめる。
    ///
    /// - アリーナのカードの数が、[`CardIdx`] で指せる数（65536 枚）以下。
    /// - アリーナのどのカードも、ちょうど 1 つの場所（領域か、場のポケモンの下か、付いている）にあり、
    ///   カードの定義に ID がある。
    /// - 領域にある添字は、どれもアリーナを指す。
    /// - ベンチの枠の数が [`MAX_BENCH`] 以下で、ベンチの枚数が枠の数以下。
    /// - どのカードも、持ち主の領域にある。
    /// - トラッシュのカードは両者が、手札と場のポケモンのカードは領域の持ち主が知っている。
    ///   場のポケモンは準備の間は裏向きのことがあるので、番の情報があるときだけ相手の知識も
    ///   確かめる。ポケモンの下に重なるカードと付いているカードは、表向きでしか置かれないので
    ///   両者が知っている。
    /// - 場のポケモンのいちばん上のカードと下に重なるカードはポケモンで、付いているカードは
    ///   エネルギーかポケモンのどうぐ。スタジアムの置き場のカードはスタジアムで、場に 1 枚まで。
    /// - 効果の解決とワザの途中でなく判断待ちなら、残り HP がなくなったポケモンが場にいない。
    /// - 場のポケモンを出した番は、今の番より後でない。準備の間は記録が無い。
    /// - 場のポケモンの番号は互いに違い、どれも振り済み（次に振る番号より小さい）。
    /// - 受けている効果は、どれも場のポケモンのもので、期限が切れていない。準備の間は無い。
    /// - 位置を知っているのは、山札かサイドにあって、知っているカードだけ。オモテのサイドの位置は、両者が
    ///   知っている。
    /// - 準備の間は、どちらのプレイヤーもたねポケモンを持っている。
    /// - 準備の間は番の情報が無く、番の進行の間は番の情報がある。
    /// - フレームが、盤面から導く値と食い違わない。
    /// - 判断待ちなら、今の盤面で選択肢がある。
    /// - 対戦のどのカードについても、定義から先に引いておいたことがあり、今の定義と同じ。
    /// - 覚えている派生値と判断が、今の盤面から作り直したものと同じ。
    ///
    /// # Errors
    ///
    /// 破れている条件をすべて、見つけた順に返す。
    pub fn check_invariants(&self) -> Result<(), Vec<InvariantViolation>> {
        let mut violations = Vec::new();
        let resolving_effect = self.has_frame(|frame| {
            matches!(
                frame,
                Frame::Effect(_)
                    | Frame::Attack(_)
                    | Frame::Trigger(_)
                    | Frame::Checkup(_)
                    | Frame::Turn(TurnFrame::RetreatEnergy { .. } | TurnFrame::RetreatSwitch)
                    // ベンチを減らしてから、きぜつの処理をする（公式 Q&A のゼロの大空洞）。
                    | Frame::KnockOut(
                        KnockOutFrame::TrimBench { .. }
                            | KnockOutFrame::TrimTools { .. }
                            | KnockOutFrame::HandOrLostZone { .. }
                            // とったサイドを使ったあとの確認が残っている。
                            | KnockOutFrame::Resume { .. }
                    )
            )
        });
        if !(self.catalog).is_current(self.cards().iter().map(CardInstance::id)) {
            violations.push(InvariantViolation::StaleCatalog);
        }
        if self.core.board.cards.len() > MAX_CARDS {
            violations.push(InvariantViolation::TooManyCards {
                len: self.core.board.cards.len(),
            });
        }
        // 残り HP は、継続効果を反映した最大 HP で求める。準備の間は裏向きで効果が働かないので見ない。
        // 効果とワザ、にげる途中では、きぜつの確認はまだ来ていない（上級ガイド p.5、12）。
        let derived =
            (self.is_waiting() && !self.in_setup() && !resolving_effect).then(|| self.derived());
        // カードごとに、置かれている場所の数を数える。
        let mut counts = vec![0_u32; self.core.board.cards.len()];
        for player in PlayerId::ALL {
            let zones = self.zones(player);
            let tops: Vec<CardIdx> = zones.field().map(FieldPokemon::card).collect();
            for zone in Zone::ALL {
                let location = Location::new(player, zone);
                for card in zones.cards(zone) {
                    match counts.get_mut(card.as_usize()) {
                        Some(count) => *count = count.saturating_add(1),
                        None => violations.push(InvariantViolation::UnknownCard { card, location }),
                    }
                    // カードはいつも持ち主の領域に置かれる。相手のポケモンに付くのは、フレア団ハイパーギアだけ。
                    let is_foreign = self
                        .card(card)
                        .is_some_and(|instance| instance.owner() != player);
                    let is_gear = is_field(zone) && is_flare_gear(self, card);
                    if is_foreign != is_gear {
                        violations.push(InvariantViolation::WrongOwner { card, location });
                    }
                    if self.resting_place(card, location) != location {
                        violations.push(InvariantViolation::InDiscard(card));
                    }
                    for viewer in PlayerId::ALL {
                        let wrong = self.card(card).is_some_and(|instance| {
                            let ordered = zone == Zone::Deck
                                || zone == Zone::Prizes && instance.group_of(viewer).is_none();
                            let anchored = instance.is_anchored_by(viewer);
                            let hidden_face_up =
                                instance.is_face_up() && !instance.is_placed_by(viewer);
                            anchored && !(ordered && instance.is_known_by(viewer)) || hidden_face_up
                        });
                        if wrong {
                            violations.push(InvariantViolation::PlacedWithoutKnowing {
                                card,
                                player: viewer,
                            });
                        }
                    }
                    // 裏向きで置くのは準備の間だけで、番の進行の間は場のカードがみな表向き。
                    let face_up = self.core.board.turn.is_some() || !tops.contains(&card);
                    let viewers = if is_field(zone) && face_up {
                        &PlayerId::ALL
                    } else {
                        must_know(location)
                    };
                    for &viewer in viewers {
                        if self
                            .card(card)
                            .is_some_and(|instance| !instance.is_known_by(viewer))
                        {
                            violations.push(InvariantViolation::NotKnown {
                                card,
                                player: viewer,
                                location,
                            });
                        }
                    }
                }
            }
            for pokemon in zones.field() {
                for card in
                    std::iter::once(pokemon.card()).chain(pokemon.evolved_from().iter().copied())
                {
                    let is_pokemon = self
                        .card(card)
                        .and_then(|instance| self.catalog.kind_in_play(instance.id()))
                        .is_none_or(CardKind::is_pokemon);
                    if !is_pokemon {
                        violations.push(InvariantViolation::NotPokemon {
                            card,
                            pokemon: pokemon.card(),
                        });
                    }
                }
                if !self.is_united_correctly(pokemon) {
                    violations.push(InvariantViolation::WrongUnion {
                        pokemon: pokemon.card(),
                    });
                }
                if derived
                    .as_ref()
                    .is_some_and(|derived| is_knocked_out(derived, pokemon))
                {
                    violations.push(InvariantViolation::KnockedOutInPlay {
                        pokemon: pokemon.card(),
                    });
                }
                if pokemon.entered_turn() > self.core.board.turn.map(TurnInfo::number) {
                    violations.push(InvariantViolation::EnteredLater {
                        pokemon: pokemon.card(),
                    });
                }
                // 特殊状態になるのはバトルポケモンだけ（あそびかた「特殊状態」）。
                let on_bench = zones
                    .bench()
                    .iter()
                    .any(|bench| bench.card() == pokemon.card());
                if on_bench && !pokemon.conditions().is_empty() {
                    violations.push(InvariantViolation::ConditionOnBench {
                        pokemon: pokemon.card(),
                    });
                }
                if pokemon.conditions().paralyzed_since().map(NonZeroU32::get)
                    > self.core.board.turn.map(TurnInfo::number)
                    || (self.core.board.turn.is_none() && !pokemon.conditions().is_empty())
                {
                    violations.push(InvariantViolation::ConditionLater {
                        pokemon: pokemon.card(),
                    });
                }
                for &card in pokemon.energies() {
                    if !self.is_attached_as(card, CardKind::is_energy) {
                        violations.push(InvariantViolation::AttachedNotEnergy {
                            card,
                            pokemon: pokemon.card(),
                        });
                    }
                }
                for &card in pokemon.tools() {
                    let is_tool = |kind: CardKind| kind.trainer() == Some(TrainerKind::Tool);
                    if !self.is_attached_as(card, is_tool) {
                        violations.push(InvariantViolation::AttachedNotTool {
                            card,
                            pokemon: pokemon.card(),
                        });
                    }
                }
            }
            if let Some(card) = zones.stadium()
                && !self.has_kind(card, |kind| kind.trainer() == Some(TrainerKind::Stadium))
            {
                violations.push(InvariantViolation::NotStadium(card));
            }
            let partner = zones.stadium_partner();
            let partner_id = partner
                .and_then(|card| self.card(card))
                .map(CardInstance::id);
            if partner_id != self.wanted_partner(player) {
                violations.push(InvariantViolation::WrongStadiumPartner { player, partner });
            }
            let stadium = zones.stadium().and_then(|card| self.card(card));
            let has_sides = |stadium: &CardInstance| self.catalog.stadium_has_sides(stadium.id());
            if zones.stadium_turned() && !stadium.is_some_and(has_sides) {
                violations.push(InvariantViolation::StadiumWithoutSides(player));
            }
            let capacity = zones.bench_capacity();
            if usize::from(capacity) > MAX_BENCH {
                violations.push(InvariantViolation::InvalidBenchCapacity { player, capacity });
            } else if zones.bench().len() > usize::from(capacity) {
                violations.push(InvariantViolation::BenchOverCapacity { player, capacity });
            }
        }
        let stadiums = PlayerId::ALL
            .into_iter()
            .filter(|&player| self.zones(player).stadium().is_some())
            .count();
        if stadiums > 1 {
            violations.push(InvariantViolation::TwoStadiums);
        }
        // 効果を使ったスタジアムは、そのあと場を離れていてもよい。
        if let Some(card) = self.turn().and_then(TurnInfo::stadium_effect_used)
            && !self.has_kind(card, |kind| kind.trainer() == Some(TrainerKind::Stadium))
        {
            violations.push(InvariantViolation::NotStadium(card));
        }
        self.check_pokemon_ids(&mut violations);
        for (i, &count) in counts.iter().enumerate() {
            // CardIdx で指せない添字のカードは、上で TooManyCards として報告した。
            // どの領域からも指せないので、1 枚ずつの Missing にはしない。
            let Ok(raw) = u16::try_from(i) else {
                break;
            };
            let card = CardIdx(raw);
            if let Some(instance) = self.card(card)
                && self.catalog.kind(instance.id()).is_none()
            {
                violations.push(InvariantViolation::UndefinedCard {
                    card,
                    id: instance.id(),
                });
            }
            match count {
                0 => violations.push(InvariantViolation::Missing(card)),
                1 => {}
                _ => violations.push(InvariantViolation::Duplicated { card, count }),
            }
        }
        // 準備の間は、たねポケモンが無いと引き直しが終わらない。
        if self.in_setup() {
            for player in PlayerId::ALL {
                let owns_basic = self.core.board.cards.iter().any(|instance| {
                    instance.owner() == player && self.catalog.is_basic_pokemon(instance.id())
                });
                if !owns_basic {
                    violations.push(InvariantViolation::NoBasicPokemonInSetup(player));
                }
            }
        }
        if self.in_setup() && self.core.board.turn.is_some() {
            violations.push(InvariantViolation::TurnDuringSetup);
        }
        if self.in_turns() && self.core.board.turn.is_none() {
            violations.push(InvariantViolation::NoTurn);
        }
        if self.has_frame(|frame| match frame {
            Frame::Turn(turn) => !turn.is_consistent(self),
            Frame::Attack(attack) => !attack.is_consistent(self),
            Frame::KnockOut(knockout) => !knockout.is_consistent(self),
            Frame::Effect(effect) => !effect.is_consistent(self),
            Frame::Play(play) => !play.is_consistent(self),
            Frame::Trigger(trigger) => !trigger.is_consistent(self),
            Frame::Checkup(checkup) => !checkup.is_consistent(self),
            Frame::Setup(_) => false,
            #[cfg(test)]
            Frame::Test(_) => false,
        }) {
            violations.push(InvariantViolation::InconsistentFrame);
        }
        // 判断は盤面から作るので、盤面の条件が成り立つときだけ確かめる。
        if violations.is_empty() && !self.waiting_has_decision() {
            violations.push(InvariantViolation::NoDecision);
        }
        // 派生値が古ければ、判断も古い派生値から作り直してしまうので、先に確かめる。
        if violations.is_empty() && !self.derived_is_current() {
            violations.push(InvariantViolation::StaleDerived);
        }
        if violations.is_empty() && !self.offered_is_current() {
            violations.push(InvariantViolation::StaleDecision);
        }
        if violations.is_empty() {
            Ok(())
        } else {
            Err(violations)
        }
    }
}

/// `step` と `apply` の前の状態のうち、あとで比べるもの。
#[cfg(debug_assertions)]
pub(crate) struct Baseline {
    /// 各カードの ID と持ち主。
    cards: Vec<(CardId, PlayerId)>,
    /// 不変条件を満たしていたか。
    valid: bool,
}

#[cfg(debug_assertions)]
impl GameState {
    /// `step` と `apply` の前に呼び、[`GameState::assert_invariants`] に渡す。
    pub(crate) fn baseline(&self) -> Baseline {
        Baseline {
            cards: self.card_roster(),
            valid: self.check_invariants().is_ok(),
        }
    }

    fn card_roster(&self) -> Vec<(CardId, PlayerId)> {
        self.core
            .board
            .cards
            .iter()
            .map(|instance| (instance.id(), instance.owner()))
            .collect()
    }

    /// `step` と `apply` のあとに呼び、ルールの処理が状態を壊していれば panic する
    /// （docs/design-decisions.md 2.12）。
    ///
    /// 確かめるのは、`before` からカードの総数と各カードの ID・持ち主が変わっていないことと、
    /// `before` で満たしていた不変条件をまだ満たしていること。前から壊れていた状態は、壊した
    /// 処理がほかにあるので責めない。打ち切った対戦も確かめない。打ち切りがすでに不具合を
    /// 知らせており、処理の途中で止まった状態は不変条件を満たさないことがあるため。
    #[expect(
        clippy::panic,
        reason = "デバッグビルドで、ルールの処理の不具合を起きた直後に止めて見つけるため"
    )]
    pub(crate) fn assert_invariants(&self, before: &Baseline) {
        if self.is_aborted() {
            return;
        }
        // M1 ではカードを生み出す効果が無いので、カードは増えも減りもしない。
        if self.card_roster() != before.cards {
            panic!(
                "カードの総数か、カードの ID・持ち主が変わった：{} 枚から {} 枚",
                before.cards.len(),
                self.core.board.cards.len()
            );
        }
        if before.valid
            && let Err(violations) = self.check_invariants()
        {
            panic!("状態の不変条件の違反：{violations:?}");
        }
    }
}

impl GameState {
    /// 組み合わせて 1 匹になるポケモンなら、すべての種類が順にそろい、ほかのポケモンなら、合わせて 1 匹になっている
    /// カードが、どれも上にかさねられるものか。
    fn is_united_correctly(&self, pokemon: &FieldPokemon) -> bool {
        let Some(id) = self.card(pokemon.card()).map(CardInstance::id) else {
            return true;
        };
        let def = |id| self.catalog.def_id(id);
        let parts = self.catalog.union_parts(id);
        let mut others = pokemon.united_with().iter();
        if parts.is_empty() {
            let id = |card: CardIdx| self.card(card).map(CardInstance::id);
            return others.all(|&card| id(card).is_none_or(|id| self.catalog.may_be_covered(id)));
        }
        let others = others.map(|&card| self.card(card).and_then(|card| def(card.id())));
        let wanted = parts.iter().map(|&part| def(part));
        wanted.eq(std::iter::once(def(id)).chain(others))
    }

    /// `card` の種類が `is` を満たすか。アリーナに無いか定義に無いカードは満たさない。
    fn has_kind(&self, card: CardIdx, is: impl Fn(CardKind) -> bool) -> bool {
        self.card(card)
            .and_then(|instance| self.catalog.kind(instance.id()))
            .is_some_and(is)
    }

    /// ポケモンについている `card` の種類が `is` を満たすか。
    fn is_attached_as(&self, card: CardIdx, is: impl Fn(CardKind) -> bool) -> bool {
        self.card(card)
            .and_then(|instance| self.catalog.kind_attached(instance.id()))
            .is_some_and(is)
    }

    /// 場のポケモンの番号と、受けている効果の不変条件を確かめる。
    fn check_pokemon_ids(&self, violations: &mut Vec<InvariantViolation>) {
        let mut ids: Vec<PokemonId> = PlayerId::ALL
            .into_iter()
            .flat_map(|player| self.zones(player).field().map(FieldPokemon::id))
            .collect();
        // 効果を受けなかったポケモンは、場を離れても番号が残る。
        let excepted = self.core.board.player_effects.excepted();
        for id in ids.iter().copied().chain(excepted) {
            if id >= self.core.next_pokemon_id {
                violations.push(InvariantViolation::UnissuedPokemonId(id));
            }
        }
        ids.sort_unstable();
        for pair in ids.windows(2) {
            if let [first, second] = *pair
                && first == second
            {
                violations.push(InvariantViolation::DuplicatedPokemonId(first));
            }
        }
        let turn = self.core.board.turn.map(TurnInfo::number_nonzero);
        for (pokemon, last_turn) in self.core.board.effects.holders() {
            if ids.binary_search(&pokemon).is_err() {
                violations.push(InvariantViolation::EffectNotInPlay(pokemon));
            }
            let expired = match (turn, last_turn) {
                (None, _) => true,
                (Some(turn), Some(last)) => last < turn,
                (Some(_), None) => false,
            };
            if expired {
                violations.push(InvariantViolation::ExpiredEffect(pokemon));
            }
        }
        let actives = PlayerId::ALL.map(|player| self.zones(player).active().map(FieldPokemon::id));
        let needed = self.core.board.player_effects.needed_active();
        for pokemon in needed.chain(self.core.board.effects.needed_active()) {
            if !actives.contains(&Some(pokemon)) {
                violations.push(InvariantViolation::EffectNotInPlay(pokemon));
            }
        }
        // 対戦が終わるまで続くのは、継続効果だけ。
        let on_players = self.core.board.player_effects.holders();
        let on_players = on_players.map(|(player, last)| (player, last, true));
        let listeners = self.core.board.player_listeners.holders();
        let listeners = listeners.map(|(player, last)| (player, last, false));
        for (player, last_turn, may_last) in on_players.chain(listeners) {
            let expired = match (turn, last_turn) {
                (Some(turn), Some(last)) => last < turn,
                (Some(_), None) => !may_last,
                (None, _) => true,
            };
            if expired {
                violations.push(InvariantViolation::ExpiredPlayerEffect(player));
            }
        }
    }
}

/// 場のポケモンの残り HP がなくなっているか。定義にワザとダメージ計算の定義が無ければ
/// 判定できないので `false` を返し、きぜつの処理の打ち切りに任せる。
fn is_knocked_out(derived: &Derived, pokemon: &FieldPokemon) -> bool {
    derived
        .pokemon(pokemon.card())
        .and_then(PokemonDerived::max_hp)
        .is_some_and(|hp| pokemon.damage_counters().knocks_out(hp))
}

/// `location` にあるカードを、必ず知っているプレイヤー（docs/design-decisions.md 7.1）。
fn must_know(location: Location) -> &'static [PlayerId] {
    match location.zone {
        Zone::Discard | Zone::Stadium | Zone::Playing | Zone::LostZone => &PlayerId::ALL,
        Zone::Hand | Zone::Active | Zone::Bench => match location.player {
            PlayerId::P0 => &[PlayerId::P0],
            PlayerId::P1 => &[PlayerId::P1],
        },
        Zone::Deck | Zone::Prizes => &[],
    }
}

/// 中のカードを入れ替えても、数える効果が無ければ派生値が変わらない領域か。サイドは、残りの枚数を比べるので違う。
fn is_pile(zone: Zone) -> bool {
    match zone {
        Zone::Deck | Zone::Hand | Zone::Discard | Zone::Playing | Zone::LostZone => true,
        Zone::Active | Zone::Bench | Zone::Prizes | Zone::Stadium => false,
    }
}

/// 場のポケモンを置く領域か。
fn is_field(zone: Zone) -> bool {
    match zone {
        Zone::Active | Zone::Bench => true,
        Zone::Deck
        | Zone::Hand
        | Zone::Discard
        | Zone::Prizes
        | Zone::Stadium
        | Zone::Playing
        | Zone::LostZone => false,
    }
}

/// `to` に `facing` で置かれたカードが、`viewer` に見えるか。
fn sees_destination(to: Location, facing: Facing, viewer: PlayerId) -> bool {
    match (to.zone, facing) {
        (
            Zone::Active
            | Zone::Bench
            | Zone::Discard
            | Zone::Stadium
            | Zone::Playing
            | Zone::LostZone,
            Facing::Up,
        ) => true,
        (
            Zone::Active
            | Zone::Bench
            | Zone::Discard
            | Zone::Hand
            | Zone::Stadium
            | Zone::Playing
            | Zone::LostZone,
            Facing::Down,
        )
        | (Zone::Hand, Facing::Up) => to.player == viewer,
        (Zone::Deck | Zone::Prizes, Facing::Up | Facing::Down) => false,
    }
}

/// 置くときの向き。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Facing {
    /// 表向き。公開の領域なら両者が見る。
    Up,
    /// 裏向き。置いた領域の持ち主だけが見る。
    Down,
}

/// カードがどこにあったかによらず、どのカードが動くかを知っているプレイヤー。動かすカードを選んだ人と、
/// 見せられた人。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Watchers([bool; 2]);

impl Watchers {
    pub(crate) const NOBODY: Self = Self([false; 2]);
    pub(crate) const EVERYONE: Self = Self([true; 2]);

    pub(crate) fn only(player: PlayerId) -> Self {
        Self(PlayerId::ALL.map(|other| other == player))
    }

    /// `player` を加える。
    pub(crate) fn with(self, player: PlayerId) -> Self {
        Self(PlayerId::ALL.map(|other| other == player || self.contains(other)))
    }

    /// `to` に `facing` で置かれたカードが見えるプレイヤーを加える。
    fn or_seeing(self, to: Location, facing: Facing) -> Self {
        Self(
            PlayerId::ALL
                .map(|viewer| self.contains(viewer) || sees_destination(to, facing, viewer)),
        )
    }

    pub(crate) fn contains(self, player: PlayerId) -> bool {
        match player {
            PlayerId::P0 => self.0[0],
            PlayerId::P1 => self.0[1],
        }
    }
}

/// カードを動かすときに、置き場のほかから分かること。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Sight<'a> {
    /// どのカードが動くかを知っているプレイヤー。
    pub(crate) watchers: Watchers,
    /// 山札から動かすときに、両者に分かっている範囲。動くのは、このうちの 1 枚。どの位置のカードかは、
    /// 両者に分かる（いちばん上の 1 枚、上から見た何枚か）。`None` は、山札のどこからでもありうること。
    pub(crate) among: Option<&'a [CardIdx]>,
}

impl Sight<'_> {
    /// 動くのが `card` だけに決まっているか。
    fn is_only(self, card: CardIdx) -> bool {
        self.among == Some(&[card])
    }
}

impl From<Watchers> for Sight<'_> {
    fn from(watchers: Watchers) -> Self {
        Self {
            watchers,
            among: None,
        }
    }
}

/// 領域の操作の失敗。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneError {
    /// カードの数が [`CardIdx`] で指せる数を超えた。
    TooManyCards,
    /// アリーナに無いカードを指した。
    UnknownCard(CardIdx),
    /// 動かす元と先が同じ場所。
    SameLocation(Location),
    /// カードが、動かす元の場所に無い。
    NotInLocation {
        /// 動かそうとしたカード。
        card: CardIdx,
        /// 動かす元として指定した場所。
        location: Location,
    },
    /// 取り出す場所にカードが無い。
    EmptyLocation(Location),
    /// 置く場所に空きが無い。
    LocationFull(Location),
    /// 裏向きで置けるのは、バトル場とベンチだけ。
    FaceDownOutsideField(Location),
    /// ベンチの枠の数が [`MAX_BENCH`] を超える。
    InvalidBenchCapacity(u8),
    /// ベンチのポケモンが、新しい枠の数より多い。
    BenchOverCapacity {
        /// ベンチの持ち主。
        player: PlayerId,
        /// 新しい枠の数。
        capacity: u8,
    },
    /// 場のポケモンを、エネルギーとしてほかのポケモンにはつけられない。
    AttachFromField(Location),
    /// 場のポケモンのいちばん上のカードではない。
    NotInPlay(CardIdx),
    /// どの場のポケモンにも付いていない。
    NotAttached(CardIdx),
    /// 場のポケモンを、ほかのポケモンに重ねて進化させることはできない。
    EvolveFromField(Location),
    /// 番の進行の間でないので、出した番を記録できない。
    NoTurn,
    /// 場のポケモンに振れる番号が尽きた。
    TooManyPokemon,
}

impl fmt::Display for ZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZoneError::TooManyCards => write!(f, "カードの数が多すぎる"),
            ZoneError::UnknownCard(card) => write!(f, "{card:?} はアリーナに無い"),
            ZoneError::SameLocation(location) => {
                write!(f, "動かす元と先が同じ場所 {location:?}")
            }
            ZoneError::NotInLocation { card, location } => {
                write!(f, "{card:?} は {location:?} に無い")
            }
            ZoneError::EmptyLocation(location) => write!(f, "{location:?} にカードが無い"),
            ZoneError::LocationFull(location) => write!(f, "{location:?} に空きが無い"),
            ZoneError::FaceDownOutsideField(location) => {
                write!(f, "{location:?} には裏向きで置けない")
            }
            ZoneError::InvalidBenchCapacity(capacity) => {
                write!(f, "ベンチの枠の数 {capacity} は {MAX_BENCH} を超える")
            }
            ZoneError::BenchOverCapacity { player, capacity } => {
                write!(
                    f,
                    "{player:?} のベンチのポケモンが枠の数 {capacity} より多い"
                )
            }
            ZoneError::AttachFromField(location) => {
                write!(f, "{location:?} のポケモンはつけられない")
            }
            ZoneError::NotInPlay(card) => write!(f, "{card:?} は場のポケモンではない"),
            ZoneError::NotAttached(card) => write!(f, "{card:?} はポケモンに付いていない"),
            ZoneError::EvolveFromField(location) => {
                write!(f, "{location:?} のポケモンは重ねられない")
            }
            ZoneError::NoTurn => write!(f, "番の進行の間でない"),
            ZoneError::TooManyPokemon => write!(f, "場のポケモンに振れる番号が尽きた"),
        }
    }
}

impl std::error::Error for ZoneError {}

/// 不変条件の違反。[`GameState::check_invariants`] が返す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvariantViolation {
    /// アリーナのカードの数が、[`CardIdx`] で指せる数（65536 枚）を超える。
    TooManyCards {
        /// アリーナのカードの数。
        len: usize,
    },
    /// カードがどの領域にも無い。
    Missing(CardIdx),
    /// カードが 2 つ以上の場所にある（同じ領域に 2 回ある場合を含む）。
    Duplicated {
        /// 重なっているカード。
        card: CardIdx,
        /// 置かれている場所の数。
        count: u32,
    },
    /// 領域に、アリーナに無いカードの添字がある。
    UnknownCard {
        /// アリーナに無い添字。
        card: CardIdx,
        /// その添字がある場所。
        location: Location,
    },
    /// トラッシュに行けないカードが、トラッシュにある。
    InDiscard(CardIdx),
    /// ベンチの枠の数が [`MAX_BENCH`] を超える。
    InvalidBenchCapacity {
        /// ベンチの持ち主。
        player: PlayerId,
        /// 枠の数。
        capacity: u8,
    },
    /// ベンチのポケモンが枠の数より多い。
    BenchOverCapacity {
        /// ベンチの持ち主。
        player: PlayerId,
        /// 枠の数。
        capacity: u8,
    },
    /// 知っているはずのプレイヤーが、カードを知らない。
    NotKnown {
        /// 知られていないカード。
        card: CardIdx,
        /// 知っているはずのプレイヤー。
        player: PlayerId,
        /// カードのある場所。
        location: Location,
    },
    /// カードの ID が、カードの定義に無い。
    UndefinedCard {
        /// 定義の無いカード。
        card: CardIdx,
        /// そのカードの ID。
        id: CardId,
    },
    /// 準備の間なのに、プレイヤーのカードにたねポケモンが無い。引き直しが終わらない。
    NoBasicPokemonInSetup(PlayerId),
    /// 準備の間なのに、番の情報がある。
    TurnDuringSetup,
    /// 番の進行の間なのに、番の情報が無い。
    NoTurn,
    /// 場のポケモンに、エネルギーとしてエネルギーでないカードが付いている。
    AttachedNotEnergy {
        /// 付いているカード。
        card: CardIdx,
        /// 付いている場のポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// 場のポケモンに、どうぐとしてポケモンのどうぐでないカードが付いている。
    AttachedNotTool {
        /// 付いているカード。
        card: CardIdx,
        /// 付いている場のポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// スタジアムの置き場か、この番に効果を使ったスタジアムの記録に、スタジアムでないカードがある。
    NotStadium(CardIdx),
    /// 場にスタジアムが 2 枚以上ある。
    TwoStadiums,
    /// 上下の向きの無いスタジアムか、スタジアムの無い置き場が、相手に向けて出したことになっている。
    StadiumWithoutSides(PlayerId),
    /// 2 枚を組み合わせるスタジアムが 1 枚だけで場にあるか、組み合わせるカードでないカードと一緒にある。
    WrongStadiumPartner {
        /// スタジアムを出したプレイヤー。
        player: PlayerId,
        /// 組み合わせているカード。
        partner: Option<CardIdx>,
    },
    /// フレームが、盤面から導く値と食い違う（にげる途中でトラッシュした数がコストを超える、など）。
    InconsistentFrame,
    /// 判断待ちのフレームが、今の盤面で選択肢を作れない。
    NoDecision,
    /// 対戦のカードについて定義から先に引いておいたこと（種類、性質、効果が聞く時期など）が、足りないか、今の定義と違う。
    StaleCatalog,
    /// 覚えている派生値が、今の盤面から求め直した値と違う。
    StaleDerived,
    /// 覚えている判断が、今の盤面から作り直した判断と違う。
    StaleDecision,
    /// 場のポケモンを出した番が、今の番より後（準備の間は、番が記録されている）。
    EnteredLater {
        /// 場のポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// ベンチのポケモンが特殊状態になっている。
    ConditionOnBench {
        /// ベンチのポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// 準備の間に特殊状態になっているか、マヒを受けた番が今の番より後。
    ConditionLater {
        /// 場のポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// 山札の位置を知っているという記録が、山札に無いか、知らないカードにある。
    PlacedWithoutKnowing {
        /// そのカード。
        card: CardIdx,
        /// 位置を知っているとされるプレイヤー。
        player: PlayerId,
    },
    /// カードが、持ち主でないプレイヤーの領域にある。
    WrongOwner {
        /// そのカード。
        card: CardIdx,
        /// カードのある場所。
        location: Location,
    },
    /// 場のポケモンのいちばん上のカードか下に重なるカードが、ポケモンでない。
    NotPokemon {
        /// ポケモンでないカード。
        card: CardIdx,
        /// その場のポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// 組み合わせて 1 匹になるポケモンの種類がそろっていないか、1 枚で 1 匹になるポケモンに組み合わせたカードがある。
    WrongUnion {
        /// 場のポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// 判断待ちなのに、残り HP がなくなったポケモンが場に残っている。きぜつの処理が漏れている。
    KnockedOutInPlay {
        /// 場のポケモンのいちばん上のカード。
        pokemon: CardIdx,
    },
    /// 2 匹以上の場のポケモンが、同じ番号を持つ。
    DuplicatedPokemonId(PokemonId),
    /// 場のポケモンの番号が、まだ振っていない番号（次に振る番号以上）。
    UnissuedPokemonId(PokemonId),
    /// 場にいないポケモンの番号に、効果が残っている。
    EffectNotInPlay(PokemonId),
    /// 期限の切れた効果が残っているか、準備の間に効果がある。
    ExpiredEffect(PokemonId),
    /// プレイヤーが受けている効果のうち、期限の切れたものが残っているか、準備の間にある。
    ExpiredPlayerEffect(PlayerId),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::testing::{all_basic, restore, restore_json};

    fn deck(ids: &[u32]) -> Vec<CardId> {
        ids.iter().copied().map(CardId).collect()
    }

    /// プレイヤー 0 に 10 枚、プレイヤー 1 に 10 枚のデッキを持たせた状態。
    fn sample_state() -> GameState {
        GameState::with_decks(all_basic(), [deck(&[1; 10]), deck(&[2; 10])], [0; 32]).unwrap()
    }

    fn loc(player: PlayerId, zone: Zone) -> Location {
        Location::new(player, zone)
    }

    /// カードが加わったのに、聞く時期か性質を足し忘れた状態は、不変条件の違反になる。
    #[test]
    fn timings_and_traits_must_cover_every_card() {
        use crate::catalog::{
            ContinuousEffect, EnergyType, Passive, Recipients, TriggerWhen, Whose,
        };
        use crate::effect::Effect;
        use crate::testing::{TestCatalog, TestPokemon};

        let tails = Passive::new(
            Recipients::Players(Whose::Opponent),
            ContinuousEffect::CoinsAreTails,
        );
        let cards = TestCatalog::new()
            .add_pokemon(CardId(1), TestPokemon::basic(EnergyType::Fire, 100))
            .add_tool(CardId(3), [tails])
            .add_tool_trigger(CardId(2), TriggerWhen::Checkup, Effect::Seq(Vec::new()))
            .build();
        let decks = [deck(&[1; 10]), deck(&[1, 2, 3])];
        let state = GameState::with_decks(cards, decks, [0; 32]).unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
        for forget in [Catalog::forget_heard_timings, Catalog::forget_rare_traits] {
            let mut state = state.clone();
            forget(&mut state.catalog);
            let stale = vec![InvariantViolation::StaleCatalog];
            assert_eq!(state.check_invariants(), Err(stale));
        }
    }

    #[test]
    fn cards_in_the_game_must_be_told_to_the_catalog() {
        let mut state = sample_state();
        assert_eq!(state.check_invariants(), Ok(()));
        state.catalog = Catalog::new(all_basic());
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::StaleCatalog])
        );
    }

    #[test]
    fn remembered_derived_values_must_match_the_board() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        state.move_deck_top(p0, loc(p0, Zone::Active)).unwrap();
        state.derived();
        assert_eq!(state.check_invariants(), Ok(()));
        let stale = DerivedCache::holding(Derived::default());
        state.core.board.remember(stale);
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::StaleDerived])
        );
        // 保存はしないので、復元すれば求め直す。
        let json = serde_json::to_string(&state).unwrap();
        assert!(restore_json(&json).is_ok());
    }

    #[test]
    fn new_puts_every_card_in_its_owners_deck() {
        let state = sample_state();
        assert_eq!(state.cards().len(), 20);
        for player in PlayerId::ALL {
            for &card in state.zones(player).deck() {
                assert_eq!(state.card(card).unwrap().owner(), player);
            }
        }
        // デッキの末尾が山札の上。
        let state =
            GameState::with_decks(all_basic(), [deck(&[1, 2, 3]), deck(&[])], [0; 32]).unwrap();
        let top = *state.zones(PlayerId::P0).deck().last().unwrap();
        assert_eq!(state.card(top).unwrap().id(), CardId(3));
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn too_many_cards_is_an_error() {
        let big = vec![CardId(1); 40_000];
        assert_eq!(
            GameState::with_decks(all_basic(), [big.clone(), big], [0; 32]),
            Err(ZoneError::TooManyCards)
        );
    }

    #[test]
    fn moving_cards_keeps_every_card_in_exactly_one_zone() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let p1 = PlayerId::P1;

        // 手札を 7 枚引き、サイドを 2 枚置く。
        for _ in 0..7 {
            state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        }
        for _ in 0..2 {
            state.move_deck_top(p0, loc(p0, Zone::Prizes)).unwrap();
        }
        // 手札からバトル場、ベンチ、トラッシュへ。
        let hand = state.zones(p0).hand().to_vec();
        state
            .move_card(hand[0], loc(p0, Zone::Hand), loc(p0, Zone::Active))
            .unwrap();
        state
            .move_card(hand[1], loc(p0, Zone::Hand), loc(p0, Zone::Bench))
            .unwrap();
        state
            .move_card(hand[2], loc(p0, Zone::Hand), loc(p0, Zone::Discard))
            .unwrap();
        // バトル場とベンチを入れ替える（にげるのように、いったんベンチへ）。
        state
            .move_card(hand[0], loc(p0, Zone::Active), loc(p0, Zone::Bench))
            .unwrap();
        state
            .move_card(hand[1], loc(p0, Zone::Bench), loc(p0, Zone::Active))
            .unwrap();
        // 手札を山札に戻す。
        state
            .move_card(hand[3], loc(p0, Zone::Hand), loc(p0, Zone::Deck))
            .unwrap();
        // 相手も引く。
        state.move_deck_top(p1, loc(p1, Zone::Hand)).unwrap();

        let zones = state.zones(p0);
        assert_eq!(zones.hand().len(), 3);
        assert_eq!(zones.deck().len(), 2);
        assert_eq!(zones.prizes().len(), 2);
        assert_eq!(zones.active().map(FieldPokemon::card), Some(hand[1]));
        assert_eq!(
            zones
                .bench()
                .iter()
                .map(FieldPokemon::card)
                .collect::<Vec<_>>(),
            [hand[0]]
        );
        assert_eq!(zones.discard(), &[hand[2]]);
        assert_eq!(zones.deck().last(), Some(&hand[3]));
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn unknown_card_is_an_error() {
        let mut state = sample_state();
        let before = state.clone();
        let result = state.move_card(
            CardIdx(999),
            loc(PlayerId::P0, Zone::Deck),
            loc(PlayerId::P0, Zone::Hand),
        );
        assert_eq!(result, Err(ZoneError::UnknownCard(CardIdx(999))));
        assert_eq!(state, before);
    }

    #[test]
    fn card_not_in_from_is_an_error() {
        let mut state = sample_state();
        let card = state.zones(PlayerId::P0).deck()[0];
        let before = state.clone();
        // 山札にあるカードを、手札から動かそうとする。
        let result = state.move_card(
            card,
            loc(PlayerId::P0, Zone::Hand),
            loc(PlayerId::P0, Zone::Discard),
        );
        assert_eq!(
            result,
            Err(ZoneError::NotInLocation {
                card,
                location: loc(PlayerId::P0, Zone::Hand),
            })
        );
        // 空のバトル場から動かそうとする。
        let result = state.move_card(
            card,
            loc(PlayerId::P0, Zone::Active),
            loc(PlayerId::P0, Zone::Discard),
        );
        assert!(matches!(result, Err(ZoneError::NotInLocation { .. })));
        // 相手の山札から動かそうとする。
        let result = state.move_card(
            card,
            loc(PlayerId::P1, Zone::Deck),
            loc(PlayerId::P1, Zone::Hand),
        );
        assert!(matches!(result, Err(ZoneError::NotInLocation { .. })));
        assert_eq!(state, before);
    }

    #[test]
    fn same_location_is_an_error() {
        let mut state = sample_state();
        let card = state.zones(PlayerId::P0).deck()[0];
        let deck = loc(PlayerId::P0, Zone::Deck);
        assert_eq!(
            state.move_card(card, deck, deck),
            Err(ZoneError::SameLocation(deck))
        );
    }

    #[test]
    fn drawing_from_empty_deck_is_an_error() {
        let mut state =
            GameState::with_decks(all_basic(), [deck(&[1]), deck(&[])], [0; 32]).unwrap();
        let hand = loc(PlayerId::P0, Zone::Hand);
        state.move_deck_top(PlayerId::P0, hand).unwrap();
        let before = state.clone();
        assert_eq!(
            state.move_deck_top(PlayerId::P0, hand),
            Err(ZoneError::EmptyLocation(loc(PlayerId::P0, Zone::Deck)))
        );
        assert_eq!(
            state.move_deck_top(PlayerId::P1, loc(PlayerId::P1, Zone::Hand)),
            Err(ZoneError::EmptyLocation(loc(PlayerId::P1, Zone::Deck)))
        );
        assert_eq!(state, before);
    }

    #[test]
    fn full_bench_is_an_error() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let bench = loc(p0, Zone::Bench);
        for _ in 0..5 {
            state.move_deck_top(p0, bench).unwrap();
        }
        let before = state.clone();
        assert_eq!(
            state.move_deck_top(p0, bench),
            Err(ZoneError::LocationFull(bench))
        );
        assert_eq!(state, before);

        // スタジアムで 8 枠になれば、あと 3 枚置ける。
        state.set_bench_capacity(p0, 8).unwrap();
        for _ in 0..3 {
            state.move_deck_top(p0, bench).unwrap();
        }
        assert_eq!(
            state.move_deck_top(p0, bench),
            Err(ZoneError::LocationFull(bench))
        );
        assert_eq!(state.zones(p0).bench().len(), 8);
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn occupied_active_is_an_error() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let active = loc(p0, Zone::Active);
        state.move_deck_top(p0, active).unwrap();
        let before = state.clone();
        assert_eq!(
            state.move_deck_top(p0, active),
            Err(ZoneError::LocationFull(active))
        );
        assert_eq!(state, before);
    }

    #[test]
    fn prizes_can_hold_more_than_six_cards() {
        // 準備で置くサイドは 6 枚だが、効果でサイドにカードを足すことがあるので、上限は無い。
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let prizes = loc(p0, Zone::Prizes);
        for _ in 0..7 {
            state.move_deck_top(p0, prizes).unwrap();
        }
        assert_eq!(state.zones(p0).prizes().len(), 7);
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn drawing_to_the_deck_itself_is_an_error() {
        let mut state = sample_state();
        let deck = loc(PlayerId::P0, Zone::Deck);
        let before = state.clone();
        assert_eq!(
            state.move_deck_top(PlayerId::P0, deck),
            Err(ZoneError::SameLocation(deck))
        );
        assert_eq!(state, before);
    }

    #[test]
    fn bench_capacity_out_of_range_is_an_error() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        assert_eq!(
            state.set_bench_capacity(p0, 9),
            Err(ZoneError::InvalidBenchCapacity(9))
        );
        for _ in 0..5 {
            state.move_deck_top(p0, loc(p0, Zone::Bench)).unwrap();
        }
        // ベンチに 5 匹いるときに 4 枠へは減らせない。
        assert_eq!(
            state.set_bench_capacity(p0, 4),
            Err(ZoneError::BenchOverCapacity {
                player: p0,
                capacity: 4
            })
        );
        assert_eq!(state.zones(p0).bench_capacity(), 5);
    }

    #[test]
    fn broken_states_are_detected() {
        let p0 = PlayerId::P0;

        // 同じカードが 2 つの領域にある。知識の条件が無いサイドに重ねる。
        let mut state = sample_state();
        let card = state.zones(p0).deck()[0];
        assert!(state.zones_mut(p0).insert(Zone::Prizes, card));
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::Duplicated { card, count: 2 }])
        );

        // カードがどの領域にも無い。
        let mut state = sample_state();
        let card = state.zones(p0).deck()[0];
        assert!(state.zones_mut(p0).remove(Zone::Deck, card).is_some());
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::Missing(card)])
        );

        // 領域に、アリーナに無い添字がある。
        let mut state = sample_state();
        assert!(state.zones_mut(p0).insert(Zone::Discard, CardIdx(500)));
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::UnknownCard {
                card: CardIdx(500),
                location: loc(p0, Zone::Discard),
            }])
        );

        // ベンチの枠の数より多くいる。
        let mut state = sample_state();
        state.set_bench_capacity(p0, 8).unwrap();
        for _ in 0..6 {
            state.move_deck_top(p0, loc(p0, Zone::Bench)).unwrap();
        }
        state.zones_mut(p0).set_bench_capacity(5);
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::BenchOverCapacity {
                player: p0,
                capacity: 5
            }])
        );

        // アリーナのカードが CardIdx で指せる数を超える。
        // 指せる 65536 枚は山札に置き、指せない 1 枚だけが余る。
        let mut state =
            GameState::with_decks(all_basic(), [deck(&[]), deck(&[])], [0; 32]).unwrap();
        let len = usize::from(u16::MAX) + 2;
        state.expect_cards(&[CardId(1)]);
        *state.core.board.cards = vec![CardInstance::new(CardId(1), p0); len];
        for raw in 0..=u16::MAX {
            assert!(state.zones_mut(p0).insert(Zone::Deck, CardIdx(raw)));
        }
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::TooManyCards { len }])
        );

        // ベンチの枠の数が範囲を超える。
        let mut state = sample_state();
        state.zones_mut(p0).set_bench_capacity(9);
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::InvalidBenchCapacity {
                player: p0,
                capacity: 9
            }])
        );
    }

    #[test]
    fn a_card_in_another_players_zone_is_detected() {
        // カードはいつも持ち主の領域に置かれる。
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let p1 = PlayerId::P1;
        let card = state.zones(p0).deck()[0];
        state
            .move_card(card, loc(p0, Zone::Deck), loc(p1, Zone::Prizes))
            .unwrap();
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::WrongOwner {
                card,
                location: loc(p1, Zone::Prizes),
            }])
        );
    }

    #[test]
    fn a_field_pokemon_made_of_non_pokemon_cards_is_detected() {
        use crate::catalog::testing::{BASIC, ENERGY, sample};
        let p0 = PlayerId::P0;
        let deck = vec![ENERGY, ENERGY, BASIC];
        let mut state = GameState::with_decks(sample(), [deck, Vec::new()], [0; 32]).unwrap();
        let top = state.move_deck_top(p0, loc(p0, Zone::Active)).unwrap();
        let energy = state.move_deck_top(p0, loc(p0, Zone::Bench)).unwrap();
        let under = state.move_deck_top(p0, loc(p0, Zone::Discard)).unwrap();
        let mut value = serde_json::to_value(&state).unwrap();
        value["players"][0]["discard"] = serde_json::json!([]);
        value["players"][0]["active"]["evolved_from"] = serde_json::json!([under.0]);
        let error = GameState::restore(value, sample()).unwrap_err();
        let message = error.to_string();
        // ベンチのエネルギーと、バトルポケモンの下に重なるエネルギーの 2 つ。
        assert!(
            message.contains(&format!(
                "NotPokemon {{ card: {energy:?}, pokemon: {energy:?} }}"
            )),
            "{message}"
        );
        assert!(
            message.contains(&format!(
                "NotPokemon {{ card: {under:?}, pokemon: {top:?} }}"
            )),
            "{message}"
        );
    }

    #[test]
    fn face_down_field_cards_are_detected_once_turns_begin() {
        // 裏向きで置くのは準備の間だけ（docs/design-decisions.md 2.7）。
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let card = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        state
            .move_card_face_down(card, loc(p0, Zone::Hand), loc(p0, Zone::Active))
            .unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
        state.set_turn(TurnInfo::first_turn(p0));
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::NotKnown {
                card,
                player: PlayerId::P1,
                location: loc(p0, Zone::Active),
            }])
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "カードの総数か、カードの ID・持ち主が変わった：20 枚から 21 枚")]
    fn adding_a_card_is_caught_by_the_debug_check() {
        let mut state = sample_state();
        let before = state.baseline();
        // 山札にも置くので、どのカードもちょうど 1 つの場所にある、は破れない。
        state.add_card_to_deck(CardId(1), PlayerId::P0);
        assert_eq!(state.check_invariants(), Ok(()));
        state.assert_invariants(&before);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "カードの総数か、カードの ID・持ち主が変わった")]
    fn changing_a_cards_owner_is_caught_by_the_debug_check() {
        let mut state = sample_state();
        let before = state.baseline();
        let card = state.zones(PlayerId::P0).deck()[0];
        state.core.board.cards[card.as_usize()] = CardInstance::new(CardId(1), PlayerId::P1);
        state.assert_invariants(&before);
    }

    /// `card` を知っているプレイヤー。
    fn knowers(state: &GameState, card: CardIdx) -> Vec<PlayerId> {
        let instance = state.card(card).unwrap();
        PlayerId::ALL
            .into_iter()
            .filter(|&player| instance.is_known_by(player))
            .collect()
    }

    #[test]
    fn knowledge_follows_where_cards_go() {
        // docs/design-decisions.md 7.1 の表。
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let p1 = PlayerId::P1;
        let top = *state.zones(p0).deck().last().unwrap();
        assert_eq!(knowers(&state, top), []);

        // 自分の手札に入ると、持ち主だけが知る。
        let drawn = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        assert_eq!(knowers(&state, drawn), [p0]);

        // 山札に戻しても、持ち主は知ったまま。
        state
            .move_card(drawn, loc(p0, Zone::Hand), loc(p0, Zone::Deck))
            .unwrap();
        assert_eq!(knowers(&state, drawn), [p0]);

        // 公開の領域に置かれると、両者が知る。
        for zone in [Zone::Active, Zone::Bench, Zone::Discard] {
            let card = state.move_deck_top(p0, loc(p0, zone)).unwrap();
            assert_eq!(knowers(&state, card), [p0, p1], "{zone:?}");
        }

        // 公開のまま手札に戻ると、相手も知ったまま。
        let bench = state.zones(p0).bench()[0].card();
        state
            .move_card(bench, loc(p0, Zone::Bench), loc(p0, Zone::Hand))
            .unwrap();
        assert_eq!(knowers(&state, bench), [p0, p1]);

        // 準備のサイドは、だれも知らない。
        let prize = state.move_deck_top(p0, loc(p0, Zone::Prizes)).unwrap();
        assert_eq!(knowers(&state, prize), []);

        // 見せると、見せられた側も知る。
        let hand = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        state.reveal(hand, p1).unwrap();
        assert_eq!(knowers(&state, hand), [p0, p1]);
        assert_eq!(
            state.reveal(CardIdx(999), p1),
            Err(ZoneError::UnknownCard(CardIdx(999)))
        );
    }

    /// 相手の手札にある同じカード 2 枚のうち、`known` を相手が知っている状態で、`moved` を
    /// トラッシュしたあとの、相手から見た手札。
    fn opponent_view_after_discarding(known: &[usize], moved: usize) -> crate::observe::HiddenZone {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let p1 = PlayerId::P1;
        let hand: Vec<CardIdx> = (0..2)
            .map(|_| state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap())
            .collect();
        assert_eq!(
            state.card(hand[0]).unwrap().id(),
            state.card(hand[1]).unwrap().id()
        );
        for &i in known {
            state.reveal(hand[i], p1).unwrap();
        }
        state
            .move_card(hand[moved], loc(p0, Zone::Hand), loc(p0, Zone::Discard))
            .unwrap();
        state.observe(p1).player(p0).hand().clone()
    }

    #[test]
    fn which_copy_leaves_the_hand_does_not_change_what_the_opponent_knows() {
        // docs/design-decisions.md 7.1：非公開の領域の知識は、同じカードの枚数として扱う。
        // 1 枚だけ知っていて 1 枚出たなら、残りの 1 枚が同じカードかは分からない。
        for known in [0, 1] {
            for moved in [0, 1] {
                let view = opponent_view_after_discarding(&[known], moved);
                assert_eq!(view.count(), 1);
                assert_eq!(view.known(), [], "知っていた {known}、出した {moved}");
            }
        }
        // 2 枚とも知っていれば、どちらが出ても残りの 1 枚を知っている。
        let ids = [0, 1].map(|moved| {
            let view = opponent_view_after_discarding(&[0, 1], moved);
            view.known()
                .iter()
                .map(|card| card.id())
                .collect::<Vec<_>>()
        });
        assert_eq!(ids[0], [CardId(1)]);
        assert_eq!(ids[0], ids[1]);
    }

    #[test]
    fn the_copy_the_opponent_knows_represents_the_same_cards() {
        // docs/design-decisions.md 5 章：同じカードの選択肢には、相手が知っている 1 枚を使う。
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let hand: Vec<CardIdx> = (0..2)
            .map(|_| state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap())
            .collect();
        let smallest = *hand.iter().min().unwrap();
        let largest = *hand.iter().max().unwrap();
        assert_eq!(state.distinct_cards(&hand, |_| true), [smallest]);
        state.reveal(largest, PlayerId::P1).unwrap();
        assert_eq!(state.distinct_cards(&hand, |_| true), [largest]);
    }

    #[test]
    fn a_revealed_move_into_a_hidden_zone_keeps_everyones_knowledge() {
        // 「相手に見せて、手札に加える」。見せずに加えると、相手は知らない。
        let p0 = PlayerId::P0;
        let p1 = PlayerId::P1;
        for revealed in [true, false] {
            let mut state = sample_state();
            state.take_events();
            let card = state.zones(p0).deck()[0];
            let (from, to) = (loc(p0, Zone::Deck), loc(p0, Zone::Hand));
            if revealed {
                state
                    .move_card_watched(card, from, to, DeckEnd::Top, Watchers::EVERYONE)
                    .unwrap();
            } else {
                state.move_card(card, from, to).unwrap();
            }
            let expected = if revealed { vec![p0, p1] } else { vec![p0] };
            assert_eq!(knowers(&state, card), expected);
            assert_eq!(state.check_invariants(), Ok(()));
            let events = state.take_events().view(p1);
            let shown = Event::CardMoved {
                card: state.card_view(card).unwrap(),
                from,
                to,
            };
            assert_eq!(events == [shown], revealed);
        }
    }

    #[test]
    fn shuffling_clears_both_players_knowledge_of_the_deck() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let p1 = PlayerId::P1;
        let mut returned = Vec::new();
        for _ in 0..3 {
            returned.push(state.move_deck_top(p0, loc(p0, Zone::Discard)).unwrap());
        }
        let in_hand = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        state.reveal(in_hand, p1).unwrap();
        for &card in &returned {
            state
                .move_card(card, loc(p0, Zone::Discard), loc(p0, Zone::Deck))
                .unwrap();
        }
        let before: Vec<CardIdx> = state.zones(p0).deck().to_vec();

        state.shuffle_deck(p0);

        let mut after = state.zones(p0).deck().to_vec();
        assert_ne!(after, before, "このシードでは並びが変わる");
        after.sort_unstable();
        let mut sorted = before;
        sorted.sort_unstable();
        assert_eq!(after, sorted);
        for &card in &returned {
            assert_eq!(knowers(&state, card), []);
        }
        // 山札の上から裏向きでサイドに置いても、持ち主にも分からない。
        let prize = state.move_deck_top(p0, loc(p0, Zone::Prizes)).unwrap();
        assert_eq!(knowers(&state, prize), []);
        // 山札の外のカードの知識は変えない。
        assert_eq!(knowers(&state, in_hand), [p0, p1]);
        // 相手の山札は切っていないので、そのまま。
        assert_eq!(state.zones(p1).deck(), sample_state().zones(p1).deck());
    }

    #[test]
    fn face_down_cards_are_known_only_by_the_owner_until_turned_up() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let card = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        state
            .move_card_face_down(card, loc(p0, Zone::Hand), loc(p0, Zone::Active))
            .unwrap();
        assert_eq!(knowers(&state, card), [p0]);
        assert_eq!(state.check_invariants(), Ok(()));
        state.turn_face_up(card).unwrap();
        assert_eq!(knowers(&state, card), PlayerId::ALL);
        assert_eq!(
            state.turn_face_up(CardIdx(999)),
            Err(ZoneError::UnknownCard(CardIdx(999)))
        );
    }

    #[test]
    fn face_down_only_onto_the_field() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        let card = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        let before = state.clone();
        for zone in [Zone::Deck, Zone::Discard, Zone::Prizes] {
            assert_eq!(
                state.move_card_face_down(card, loc(p0, Zone::Hand), loc(p0, zone)),
                Err(ZoneError::FaceDownOutsideField(loc(p0, zone)))
            );
        }
        assert_eq!(state, before);
        state
            .move_card_face_down(card, loc(p0, Zone::Hand), loc(p0, Zone::Bench))
            .unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn the_rng_is_part_of_the_state() {
        // 複製しても保存・復元しても、同じ並びに切れる。
        let mut state = sample_state();
        state.shuffle_deck(PlayerId::P0);
        let mut copy = state.clone();
        let json = serde_json::to_string(&state).unwrap();
        let mut restored = restore_json(&json).unwrap();
        for player in PlayerId::ALL {
            state.shuffle_deck(player);
            copy.shuffle_deck(player);
            restored.shuffle_deck(player);
        }
        assert_eq!(copy, state);
        assert_eq!(restored, state);
        // シードが違えば、並びも違う。
        let mut other =
            GameState::with_decks(all_basic(), [deck(&[1; 10]), deck(&[2; 10])], [1; 32]).unwrap();
        let mut same_seed = sample_state();
        other.shuffle_deck(PlayerId::P0);
        same_seed.shuffle_deck(PlayerId::P0);
        assert_ne!(
            other.zones(PlayerId::P0).deck(),
            same_seed.zones(PlayerId::P0).deck()
        );
    }

    #[test]
    fn knowledge_that_must_hold_is_checked() {
        let p0 = PlayerId::P0;
        let p1 = PlayerId::P1;
        let mut state = played_state();
        let hand = state.zones(p0).hand()[0];
        let discard = state.zones(p1).discard()[0];
        let active = state.zones(p0).active().unwrap().card();
        state.core.board.cards[hand.as_usize()].set_known(p0, false);
        state.core.board.cards[discard.as_usize()].set_known(p0, false);
        state.core.board.cards[active.as_usize()].set_known(p0, false);
        // 場は裏向きのことがあるので、相手が知らなくてもよい。
        let bench = state.zones(p0).bench()[0].card();
        state.core.board.cards[bench.as_usize()].set_known(p1, false);
        assert_eq!(
            state.check_invariants(),
            Err(vec![
                InvariantViolation::NotKnown {
                    card: hand,
                    player: p0,
                    location: loc(p0, Zone::Hand),
                },
                InvariantViolation::NotKnown {
                    card: active,
                    player: p0,
                    location: loc(p0, Zone::Active),
                },
                InvariantViolation::NotKnown {
                    card: discard,
                    player: p0,
                    location: loc(p1, Zone::Discard),
                },
            ])
        );

        // ロストゾーンのカードは、両者が知っている。
        let mut state = played_state();
        let lost = loc(p1, Zone::LostZone);
        state
            .move_card(discard, loc(p1, Zone::Discard), lost)
            .unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
        state.core.board.cards[discard.as_usize()].set_known(p0, false);
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::NotKnown {
                card: discard,
                player: p0,
                location: lost,
            }])
        );

        // 保存データで手札のカードを持ち主が知らないことにすると、復元できない。
        let state = played_state();
        let mut value = serde_json::to_value(&state).unwrap();
        value["cards"][hand.as_usize()]["known"] = serde_json::json!([false, true]);
        let error = restore(value).unwrap_err();
        assert!(error.to_string().contains("NotKnown"), "{error}");
    }

    /// 領域をひととおり使った状態。
    fn played_state() -> GameState {
        let mut state = sample_state();
        for player in PlayerId::ALL {
            state
                .move_deck_top(player, loc(player, Zone::Hand))
                .unwrap();
            state
                .move_deck_top(player, loc(player, Zone::Prizes))
                .unwrap();
            state
                .move_deck_top(player, loc(player, Zone::Active))
                .unwrap();
            state
                .move_deck_top(player, loc(player, Zone::Bench))
                .unwrap();
            state
                .move_deck_top(player, loc(player, Zone::Discard))
                .unwrap();
        }
        state.set_bench_capacity(PlayerId::P1, 8).unwrap();
        state
    }

    /// プレイヤー 0 のバトル場にたねポケモン、ベンチにもう 1 匹、手札にエネルギー 2 枚がある状態。
    /// 返すのは状態と、バトルポケモン、ベンチのポケモン、エネルギー 2 枚。
    fn field_state() -> (GameState, CardIdx, CardIdx, [CardIdx; 2]) {
        use crate::catalog::testing::{BASIC, ENERGY, OTHER_BASIC, sample};
        let p0 = PlayerId::P0;
        let deck = vec![ENERGY, ENERGY, OTHER_BASIC, BASIC];
        let mut state = GameState::with_decks(sample(), [deck, Vec::new()], [0; 32]).unwrap();
        let active = state.move_deck_top(p0, loc(p0, Zone::Active)).unwrap();
        let bench = state.move_deck_top(p0, loc(p0, Zone::Bench)).unwrap();
        let first = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        let second = state.move_deck_top(p0, loc(p0, Zone::Hand)).unwrap();
        (state, active, bench, [first, second])
    }

    #[test]
    fn attaching_energy_makes_it_public_and_keeps_one_place() {
        let (mut state, active, bench, [first, second]) = field_state();
        let p0 = PlayerId::P0;
        let hand = loc(p0, Zone::Hand);
        state.attach_energy(first, hand, active).unwrap();
        state.attach_energy(second, hand, bench).unwrap();
        assert_eq!(state.zones(p0).active().unwrap().energies(), [first]);
        assert_eq!(state.zones(p0).bench()[0].energies(), [second]);
        assert!(state.zones(p0).hand().is_empty());
        assert_eq!(knowers(&state, first), PlayerId::ALL);
        assert_eq!(state.find_pokemon(bench), Some(loc(p0, Zone::Bench)));
        assert_eq!(state.find_pokemon(first), None);
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn attaching_energy_rejects_what_cannot_be_attached() {
        let (mut state, active, bench, [first, _]) = field_state();
        let p0 = PlayerId::P0;
        let hand = loc(p0, Zone::Hand);
        let before = state.clone();
        assert_eq!(
            state.attach_energy(CardIdx(999), hand, active),
            Err(ZoneError::UnknownCard(CardIdx(999)))
        );
        // 手札に無いカード。
        assert_eq!(
            state.attach_energy(first, loc(p0, Zone::Discard), active),
            Err(ZoneError::NotInLocation {
                card: first,
                location: loc(p0, Zone::Discard)
            })
        );
        // 場のポケモンでないものにはつけられない。
        assert_eq!(
            state.attach_energy(first, hand, first),
            Err(ZoneError::NotInPlay(first))
        );
        // 場のポケモンを、ほかのポケモンにはつけられない。
        assert_eq!(
            state.attach_energy(bench, loc(p0, Zone::Bench), active),
            Err(ZoneError::AttachFromField(loc(p0, Zone::Bench)))
        );
        assert_eq!(state, before);
    }

    #[test]
    fn discarding_energy_moves_it_to_its_owners_discard() {
        let (mut state, active, _, [first, second]) = field_state();
        let p0 = PlayerId::P0;
        let hand = loc(p0, Zone::Hand);
        state.attach_energy(first, hand, active).unwrap();
        state.attach_energy(second, hand, active).unwrap();
        state.discard_energy(second).unwrap();
        assert_eq!(state.zones(p0).active().unwrap().energies(), [first]);
        assert_eq!(state.zones(p0).discard(), [second]);
        assert_eq!(state.check_invariants(), Ok(()));
        // 付いていないカードはトラッシュできない。
        let before = state.clone();
        assert_eq!(
            state.discard_energy(second),
            Err(ZoneError::NotAttached(second))
        );
        assert_eq!(
            state.discard_energy(CardIdx(999)),
            Err(ZoneError::UnknownCard(CardIdx(999)))
        );
        assert_eq!(state, before);
    }

    #[test]
    fn switching_keeps_attached_cards_and_works_with_a_full_bench() {
        let (mut state, active, bench, [first, _]) = field_state();
        let p0 = PlayerId::P0;
        state
            .attach_energy(first, loc(p0, Zone::Hand), active)
            .unwrap();
        // 枠を 1 にして、ベンチを満員にする。
        state.set_bench_capacity(p0, 1).unwrap();
        assert_eq!(state.zones(p0).bench_room(), 0);

        state.switch_active(p0, bench).unwrap();
        let zones = state.zones(p0);
        assert_eq!(zones.active().map(FieldPokemon::card), Some(bench));
        assert_eq!(zones.bench()[0].card(), active);
        assert_eq!(zones.bench()[0].energies(), [first]);
        assert_eq!(state.check_invariants(), Ok(()));

        let before = state.clone();
        assert_eq!(
            state.switch_active(p0, first),
            Err(ZoneError::NotInLocation {
                card: first,
                location: loc(p0, Zone::Bench)
            })
        );
        assert_eq!(
            state.switch_active(PlayerId::P1, active),
            Err(ZoneError::EmptyLocation(loc(PlayerId::P1, Zone::Active)))
        );
        assert_eq!(state, before);
    }

    #[test]
    fn a_pokemon_leaves_the_field_with_all_its_cards() {
        // 場を離れるときは、付いているカードも一緒に移る（きぜつは上級ガイド p.12）。
        let (mut state, active, bench, [first, second]) = field_state();
        let p0 = PlayerId::P0;
        let hand = loc(p0, Zone::Hand);
        state.attach_energy(first, hand, active).unwrap();
        state.attach_energy(second, hand, bench).unwrap();

        state
            .move_card(active, loc(p0, Zone::Active), loc(p0, Zone::Discard))
            .unwrap();
        assert_eq!(state.zones(p0).active(), None);
        assert_eq!(state.zones(p0).discard(), [active, first]);

        // 公開のまま手札にもどるので、相手も知ったまま。
        state.move_card(bench, loc(p0, Zone::Bench), hand).unwrap();
        assert_eq!(state.zones(p0).hand(), [bench, second]);
        assert_eq!(knowers(&state, second), PlayerId::ALL);
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn a_pokemon_moves_between_field_zones_with_its_cards() {
        let (mut state, active, bench, [first, _]) = field_state();
        let p0 = PlayerId::P0;
        state
            .attach_energy(first, loc(p0, Zone::Hand), bench)
            .unwrap();
        state
            .move_card(active, loc(p0, Zone::Active), loc(p0, Zone::Discard))
            .unwrap();
        state
            .move_card(bench, loc(p0, Zone::Bench), loc(p0, Zone::Active))
            .unwrap();
        assert_eq!(state.zones(p0).active().unwrap().energies(), [first]);
        // 付いているカードだけを、領域から直接は動かせない。
        let before = state.clone();
        assert_eq!(
            state.move_card(first, loc(p0, Zone::Active), loc(p0, Zone::Discard)),
            Err(ZoneError::NotInLocation {
                card: first,
                location: loc(p0, Zone::Active)
            })
        );
        assert_eq!(state, before);
    }

    #[test]
    fn cards_under_an_evolved_pokemon_are_kept_observed_and_discarded_together() {
        // 進化（#18）で重なるカードの持ち方。保存データで重ねて確かめる。
        use crate::catalog::testing::{BASIC, STAGE1, sample};
        let p0 = PlayerId::P0;
        let deck = vec![BASIC, STAGE1];
        let mut state = GameState::with_decks(sample(), [deck, Vec::new()], [0; 32]).unwrap();
        let top = state.move_deck_top(p0, loc(p0, Zone::Active)).unwrap();
        let under = state.move_deck_top(p0, loc(p0, Zone::Discard)).unwrap();
        let mut value = serde_json::to_value(&state).unwrap();
        value["players"][0]["discard"] = serde_json::json!([]);
        value["players"][0]["active"]["evolved_from"] = serde_json::json!([under.0]);
        let mut state = GameState::restore(value, sample()).unwrap();
        assert_eq!(state.zones(p0).active().unwrap().evolved_from(), [under]);

        let observation = state.observe(PlayerId::P1);
        let seen = observation.player(p0).active().unwrap().evolved_from();
        assert_eq!(seen.iter().map(|c| c.idx()).collect::<Vec<_>>(), [under]);

        state
            .move_card(top, loc(p0, Zone::Active), loc(p0, Zone::Discard))
            .unwrap();
        assert_eq!(state.zones(p0).discard(), [top, under]);
        assert_eq!(state.check_invariants(), Ok(()));
    }

    #[test]
    fn clone_equals_original() {
        let state = played_state();
        let copy = state.clone();
        assert_eq!(copy, state);
    }

    #[test]
    fn serde_round_trip_restores_the_same_state() {
        let state = played_state();
        let json = serde_json::to_string(&state).unwrap();
        let restored = restore_json(&json).unwrap();
        assert_eq!(restored, state);
        assert_eq!(restored.check_invariants(), Ok(()));
    }

    #[test]
    fn deserializing_a_broken_state_fails() {
        let state = played_state();
        let card = state.zones(PlayerId::P0).hand()[0];

        // 手札のカードを、トラッシュにも書き足す（同じカードが 2 か所にある）。
        let mut value = serde_json::to_value(&state).unwrap();
        value["players"][0]["discard"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!(card.0));
        assert!(restore(value).is_err());

        // 手札からカードを消す（どこにも無いカードがある）。
        let mut value = serde_json::to_value(&state).unwrap();
        value["players"][0]["hand"].as_array_mut().unwrap().clear();
        assert!(restore(value).is_err());

        // 同じ領域に同じカードが 2 回ある。
        let mut value = serde_json::to_value(&state).unwrap();
        value["players"][0]["hand"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!(card.0));
        assert!(restore(value).is_err());

        // ベンチの枠の数が MAX_BENCH を超える。
        let mut value = serde_json::to_value(&state).unwrap();
        value["players"][0]["bench_capacity"] = serde_json::json!(9);
        assert!(restore(value).is_err());

        // ベンチの枚数（1 枚）が枠の数を超える。
        let mut value = serde_json::to_value(&state).unwrap();
        value["players"][0]["bench_capacity"] = serde_json::json!(0);
        assert!(restore(value).is_err());

        // 書き換えなければ復元できる。
        let value = serde_json::to_value(&state).unwrap();
        assert_eq!(restore(value).unwrap(), state);
    }

    #[test]
    fn deserializing_too_many_bench_cards_fails() {
        let mut state = sample_state();
        let p0 = PlayerId::P0;
        state.set_bench_capacity(p0, 8).unwrap();
        for _ in 0..8 {
            state.move_deck_top(p0, loc(p0, Zone::Bench)).unwrap();
        }
        assert_eq!(state.zones(p0).bench().len(), 8);
        let mut value = serde_json::to_value(&state).unwrap();
        // ベンチに 9 枚目を書き足す。ArrayVec の容量を超えるので読み込めない。
        value["players"][0]["bench"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!(0));
        assert!(restore(value).is_err());
    }

    #[test]
    fn deserializing_too_many_cards_fails() {
        // 上限ちょうどの 65536 枚に 1 枚足す。領域が空なので、上限が無ければ
        // Missing の違反になるが、その前にカードの列を読む段階でエラーになる。
        let cards = vec![CardInstance::new(CardId(1), PlayerId::P0); MAX_CARDS + 1];
        let empty = PlayerZones::default();
        let value = serde_json::json!({ "cards": cards, "players": [empty, empty] });
        let error = restore(value).unwrap_err();
        assert!(error.to_string().contains("invalid length"), "{error}");
    }

    /// `{"cards":[` のあとに、カードを 1 枚ずつ求められた分だけ出す読み込み元。
    /// `limit` 枚出したら列を閉じる（上限の検査が無くても終わるように）。
    struct CountingCards {
        chunk: Vec<u8>,
        pos: usize,
        produced: usize,
        limit: usize,
        /// 最後の `}` まで渡したカードの数。serde_json は列を閉じるときに次の 1 バイトを
        /// 先読みするので、渡し始めたカードではなく、渡し終えたカードを数える。
        completed: usize,
    }

    impl std::io::Read for CountingCards {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.pos == self.chunk.len() {
                self.chunk = if self.produced == self.limit {
                    // 一度だけ閉じ、そのあとは終わり（0 バイト）を返す。
                    self.produced += 1;
                    b"]}".to_vec()
                } else if self.produced > self.limit {
                    return Ok(0);
                } else {
                    self.produced += 1;
                    br#"{"id":1,"owner":"P0","known":[false,false]},"#.to_vec()
                };
                self.pos = 0;
            }
            let rest = &self.chunk[self.pos..];
            let n = rest.len().min(buf.len());
            buf[..n].copy_from_slice(&rest[..n]);
            // カード 1 枚の中の `}` は、末尾の 1 つだけ。
            self.completed += rest[..n].iter().filter(|&&b| b == b'}').count();
            self.pos += n;
            Ok(n)
        }
    }

    #[test]
    fn deserializing_too_many_cards_stops_at_the_first_extra_card() {
        let mut reader = CountingCards {
            chunk: br#"{"cards":["#.to_vec(),
            pos: 0,
            produced: 0,
            limit: MAX_CARDS * 2,
            completed: 0,
        };
        let result = GameState::restore(
            &mut serde_json::Deserializer::from_reader(&mut reader),
            all_basic(),
        );
        assert!(result.is_err());
        // 上限 + 1 枚目を読んだところで止まり、その先のカードは読まない。
        assert_eq!(reader.completed, MAX_CARDS + 1);
    }
}
