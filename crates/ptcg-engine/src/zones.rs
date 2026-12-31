//! プレイヤーごとの領域（山札、手札、トラッシュ、サイド、バトル場、ベンチ）。
//!
//! 領域はカードの添字（[`CardIdx`]）だけを持つ。バトル場とベンチは、場のポケモン 1 匹ずつ
//! （[`FieldPokemon`]）を持ち、その下に重なる進化前と付いているエネルギーもそこに持つ。
//! カードを領域の間で動かす操作と、「どのカードもちょうど 1 つの場所にある」の検査は
//! `state` が担当する。ロストゾーンは、使う Issue で足す。

use std::num::NonZeroU32;

use arrayvec::ArrayVec;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use smallvec::{Array, SmallVec};

use crate::condition::SpecialConditions;
use crate::damage::DamageCounters;
use crate::ids::{CardIdx, PlayerId, PokemonId};

/// ベンチの最大の枠の数。スタジアムで増えたとき（8 枠）を含む。
pub const MAX_BENCH: usize = 8;

/// ベンチの通常の枠の数。
pub const DEFAULT_BENCH_CAPACITY: u8 = 5;

/// 領域の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Zone {
    /// 山札。
    Deck,
    /// 手札。
    Hand,
    /// トラッシュ。
    Discard,
    /// サイド。
    Prizes,
    /// バトル場。
    Active,
    /// ベンチ。
    Bench,
    /// スタジアム。場に 1 枚だけで、出したプレイヤーの領域に置く。2 枚を組み合わせたスタジアムも 1 枚と数える。
    Stadium,
    /// 使っている途中のグッズとサポート。効果を解決し終えたらトラッシュする。
    Playing,
    /// ロストゾーン。オモテで置き、対戦中は使えず、ほかの領域に動かない（公式 Q&A のカリン）。
    LostZone,
}

impl Zone {
    /// すべての領域の種類。
    pub const ALL: [Zone; 9] = [
        Zone::Deck,
        Zone::Hand,
        Zone::Discard,
        Zone::Prizes,
        Zone::Active,
        Zone::Bench,
        Zone::Stadium,
        Zone::Playing,
        Zone::LostZone,
    ];
}

/// カードのある場所。どのプレイヤーの、どの領域か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Location {
    /// 領域を持つプレイヤー。
    pub player: PlayerId,
    /// 領域の種類。
    pub zone: Zone,
}

impl Location {
    /// `player` の `zone`。
    #[must_use]
    pub fn new(player: PlayerId, zone: Zone) -> Self {
        Self { player, zone }
    }
}

/// 山札の上か下か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeckEnd {
    /// 上。
    Top,
    /// 下。
    Bottom,
}

/// 場のポケモンから外したカードを置く領域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pile {
    /// 手札。
    Hand,
    /// トラッシュ。
    Discard,
    /// ロストゾーン。
    LostZone,
    /// 山札の上か下。
    Deck(DeckEnd),
}

impl Pile {
    /// 領域と、置くときの端。山札のほかは端で変わらない。
    pub(crate) fn place(self) -> (Zone, DeckEnd) {
        match self {
            Pile::Hand => (Zone::Hand, DeckEnd::Top),
            Pile::Discard => (Zone::Discard, DeckEnd::Top),
            Pile::LostZone => (Zone::LostZone, DeckEnd::Top),
            Pile::Deck(end) => (Zone::Deck, end),
        }
    }
}

/// 場のポケモン 1 匹。いちばん上のカードと、そのポケモンに付いているカードをまとめて持つ。
///
/// 場を離れるときは、付いているカードも一緒に動く。にげる・入れ替えではまとめて動き、
/// 付いているカードとダメカンは残る（上級ガイド p.7〜9、docs/design-effects.md 9.3）。
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldPokemon {
    card: CardIdx,
    id: PokemonId,
    /// 下から順。はじめの `beneath` 枚のほかは、進化（#18）で重なったもの。
    evolved_from: EvolvedFrom,
    /// つけた順。
    energies: AttachedEnergies,
    /// 付いているポケモンのどうぐ。つけた順。
    #[serde(default)]
    tools: AttachedTools,
    /// 場に出した番か、進化した番。準備で置いたポケモンは `None`。
    /// その番には進化できない（あそびかた「ポケモンを進化させる」、上級ガイド p.8）。
    entered_turn: Option<NonZeroU32>,
    /// 退化してから進化していないか。`entered_turn` は、退化した番も指す。
    #[serde(default)]
    devolved: bool,
    damage: DamageCounters,
    /// 特殊状態。バトル場にいるときだけ持つ。
    #[serde(default)]
    conditions: SpecialConditions,
    /// 効果できぜつさせられ、きぜつの処理を待っているか。
    #[serde(default)]
    knocked_out: bool,
    /// `evolved_from` のうち、進化前ではないカードの枚数。組み合わせて 1 匹になっているほかのカード（ポケモン
    /// V-UNION。種類の順）か、上にかさねたポケモンになったカード（メタモン「へんしん」）。
    #[serde(
        default,
        alias = "united",
        deserialize_with = "read_beneath",
        skip_serializing_if = "is_zero"
    )]
    beneath: u8,
}

/// 前の版は、組み合わせて 1 匹になっているか（`united`）だけを保存していた。
fn read_beneath<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Count(u8),
        United(bool),
    }
    Ok(match Saved::deserialize(deserializer)? {
        Saved::Count(count) => count,
        // ポケモン V-UNION は、4 種類を 1 枚ずつ組み合わせる。
        Saved::United(united) => 3 * u8::from(united),
    })
}

// 2 進化の下に重なるのは 2 枚。エネルギーは 4 個までなら、ヒープを確保せずに複製できる。
type EvolvedFrom = SmallVec<[CardIdx; 2]>;
fn is_zero(count: &u8) -> bool {
    *count == 0
}

type AttachedEnergies = SmallVec<[CardIdx; 4]>;
type AttachedTools = SmallVec<[CardIdx; 1]>;

/// カードの列をまとめて写す。`SmallVec` の `clone` は 1 枚ずつ写すので、状態の複製の時間の多くを占める。
fn copy_cards<A: Array<Item = CardIdx>>(cards: &SmallVec<A>) -> SmallVec<A> {
    SmallVec::from_slice(cards)
}

impl Clone for FieldPokemon {
    fn clone(&self) -> Self {
        Self {
            evolved_from: copy_cards(&self.evolved_from),
            energies: copy_cards(&self.energies),
            tools: copy_cards(&self.tools),
            ..*self
        }
    }
}

impl FieldPokemon {
    /// `card` だけの、何も付いていないポケモン。`id` は新しく振った番号、`entered_turn` は場に出した番。
    pub(crate) fn new(card: CardIdx, id: PokemonId, entered_turn: Option<NonZeroU32>) -> Self {
        Self {
            card,
            id,
            evolved_from: SmallVec::new(),
            energies: SmallVec::new(),
            tools: SmallVec::new(),
            entered_turn,
            devolved: false,
            damage: DamageCounters::default(),
            conditions: SpecialConditions::default(),
            knocked_out: false,
            beneath: 0,
        }
    }

    /// 下から順の進化前と、つけた順のエネルギーとどうぐを持たせる。
    pub(crate) fn with_cards(
        self,
        evolved_from: &[CardIdx],
        energies: &[CardIdx],
        tools: &[CardIdx],
    ) -> Self {
        Self {
            evolved_from: SmallVec::from_slice(evolved_from),
            energies: SmallVec::from_slice(energies),
            tools: SmallVec::from_slice(tools),
            ..self
        }
    }

    /// いちばん上のカード。選択肢や効果では、このカードでポケモンを指す。
    #[must_use]
    pub fn card(&self) -> CardIdx {
        self.card
    }

    /// 場のポケモンの番号。進化しても入れ替えても変わらない。
    #[must_use]
    pub fn id(&self) -> PokemonId {
        self.id
    }

    /// 下に重なっている進化前のカード。下から順。
    #[must_use]
    pub fn evolved_from(&self) -> &[CardIdx] {
        if self.beneath == 0 {
            return &self.evolved_from;
        }
        self.evolved_from.get(self.beneath()..).unwrap_or_default()
    }

    /// 進化前ではないのに、[`FieldPokemon::card`] と合わせて 1 匹のポケモンになっているカード。組み合わせたカード
    /// （種類の順）か、上にかさねたポケモンになったカード（下から順）。
    #[must_use]
    pub fn united_with(&self) -> &[CardIdx] {
        if self.beneath == 0 {
            return &[];
        }
        self.evolved_from.get(..self.beneath()).unwrap_or_default()
    }

    fn beneath(&self) -> usize {
        usize::from(self.beneath).min(self.evolved_from.len())
    }

    /// `card` を組み合わせる。
    pub(crate) fn unite(&mut self, card: CardIdx) {
        self.evolved_from.insert(self.beneath(), card);
        self.beneath = self.beneath.saturating_add(1);
    }

    /// `card` を上にかさねて、そのポケモンになる。もとのカードは、進化前ではないカードとして下に残る。
    pub(crate) fn cover(&mut self, card: CardIdx) {
        let old = std::mem::replace(&mut self.card, card);
        self.unite(old);
    }

    /// 付いているエネルギー。並びはつけた順。
    #[must_use]
    pub fn energies(&self) -> &[CardIdx] {
        &self.energies
    }

    /// 付いているポケモンのどうぐ。並びはつけた順。
    #[must_use]
    pub fn tools(&self) -> &[CardIdx] {
        &self.tools
    }

    /// のっているダメカン。
    #[must_use]
    pub fn damage_counters(&self) -> DamageCounters {
        self.damage
    }

    /// 特殊状態。
    #[must_use]
    pub fn conditions(&self) -> &SpecialConditions {
        &self.conditions
    }

    /// 効果できぜつさせられ、きぜつの処理を待っているか。両者に見えている。
    #[must_use]
    pub fn is_knocked_out_by_effect(&self) -> bool {
        self.knocked_out
    }

    pub(crate) fn knock_out(&mut self) {
        self.knocked_out = true;
    }

    pub(crate) fn conditions_mut(&mut self) -> &mut SpecialConditions {
        &mut self.conditions
    }

    pub(crate) fn place_damage_counters(&mut self, counters: DamageCounters) {
        self.damage = self.damage.saturating_add(counters);
    }

    /// ダメカンを、多くても `counters` 個取り除き、取り除いた数を返す。
    pub(crate) fn remove_damage_counters(&mut self, counters: DamageCounters) -> DamageCounters {
        let removed = DamageCounters(self.damage.0.min(counters.0));
        self.damage = DamageCounters(self.damage.0.saturating_sub(removed.0));
        removed
    }

    /// 場に出した番か、進化した番。準備で置いたポケモンは `None`。
    #[must_use]
    pub fn entered_turn(&self) -> Option<u32> {
        self.entered_turn.map(NonZeroU32::get)
    }

    /// `card` を上に重ねて進化する。エネルギーなど付いているものは残る（docs/design-effects.md 9.3）。
    pub(crate) fn evolve(&mut self, card: CardIdx, turn: NonZeroU32) {
        self.evolved_from.push(self.card);
        self.card = card;
        self.entered_turn = Some(turn);
        self.devolved = false;
    }

    /// いちばん上の進化カードをはがし、下のカードを上にする。その番には進化できない。進化前のカードが無ければ
    /// `None`。
    pub(crate) fn devolve(&mut self, turn: NonZeroU32) -> Option<CardIdx> {
        if self.evolved_from().is_empty() {
            return None;
        }
        let base = self.evolved_from.pop()?;
        self.entered_turn = Some(turn);
        self.devolved = true;
        Some(std::mem::replace(&mut self.card, base))
    }

    /// 進化していて、最後に場に出てから退化していないか。
    pub(crate) fn was_evolved(&self) -> bool {
        !self.evolved_from().is_empty() && !self.devolved
    }

    pub(crate) fn set_devolved(&mut self, devolved: bool) {
        self.devolved = devolved;
    }

    /// 退化してから進化していないか。
    #[must_use]
    pub fn devolved(&self) -> bool {
        self.devolved
    }

    /// いちばん上のカードを `card` に替える。[`FieldPokemon::united_with`] のカードは、はずして返す。ほかはすべて
    /// 残る。
    pub(crate) fn replace_card(&mut self, card: CardIdx) -> Vec<CardIdx> {
        self.card = card;
        let beneath = self.beneath();
        self.beneath = 0;
        self.evolved_from.drain(..beneath).collect()
    }

    /// このポケモンのすべてのカード。上のカード、進化前（上から順）か組み合わせているカード、エネルギー、どうぐの順。
    /// 場を離れるときは、この順に移る。
    pub(crate) fn cards(&self) -> impl Iterator<Item = CardIdx> + '_ {
        std::iter::once(self.card)
            .chain(self.evolved_from.iter().rev().copied())
            .chain(self.energies.iter().copied())
            .chain(self.tools.iter().copied())
    }

    pub(crate) fn attach_tool(&mut self, tool: CardIdx) {
        self.tools.push(tool);
    }

    pub(crate) fn attach_energy(&mut self, energy: CardIdx) {
        self.energies.push(energy);
    }

    /// 付いているどうぐ `tool` を外す。付いていなければ `false`。
    pub(crate) fn detach_tool(&mut self, tool: CardIdx) -> bool {
        let Some(position) = self.tools.iter().position(|&t| t == tool) else {
            return false;
        };
        self.tools.remove(position);
        true
    }

    /// 付いているエネルギー `energy` を外す。付いていなければ `false`。
    pub(crate) fn detach_energy(&mut self, energy: CardIdx) -> bool {
        let Some(position) = self.energies.iter().position(|&e| e == energy) else {
            return false;
        };
        self.energies.remove(position);
        true
    }
}

/// 領域から取り除いたもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Removed {
    /// 山札、手札、トラッシュ、サイドの 1 枚。
    Card(CardIdx),
    /// バトル場かベンチのポケモン。付いているカードを含む。
    Pokemon(FieldPokemon),
}

// 山札、手札、トラッシュ、サイドは、インラインの大きさまではヒープを確保しない配列にする
// （design-runtime.md 4.2）。状態の複製でメモリの確保を減らすためで、超えたときはヒープに移る。
// CardIdx は 2 バイトなので、インラインの分は 1 人あたり (64 + 16 + 32 + 8) × 2 = 240 バイト。
// - 山札 64：デッキは 60 枚で、対戦の始めから終わりまで 64 枚に収まることが多い。
// - 手札 16：初手の 7 枚に、引いたりサーチしたりした分を足しても、多くの場合に収まる。
// - トラッシュ 32：対戦の後半には超えることがあるが、山札と同じ 64 にすると状態が大きくなりすぎる。
// - サイド 8：準備で置くのは 6 枚。効果で足されても多くの場合に収まる。
// smallvec 1 系で const_generics の機能なしに使える大きさから選んだ。
// 速さを計測して、必要なら見直す。
type DeckCards = SmallVec<[CardIdx; 64]>;
type HandCards = SmallVec<[CardIdx; 16]>;
type DiscardCards = SmallVec<[CardIdx; 32]>;
type PrizeCards = SmallVec<[CardIdx; 8]>;
type PlayingCards = SmallVec<[CardIdx; 1]>;
// 使わない対戦が多いので、`SmallVec` がいちばん小さくなる大きさにする。
type LostCards = SmallVec<[CardIdx; 8]>;

/// 1 人のプレイヤーの領域。
///
/// 中身を変えるのは `GameState` の操作だけにし、外からは読むだけにする。
///
/// 復元のときは、領域だけで判定できる条件（ベンチの枠の数が [`MAX_BENCH`] 以下で、
/// ベンチの枚数が枠の数以下）を確かめ、違反があれば復元のエラーにする。
/// アリーナとの整合は `GameState` の復元で確かめる（`GameState` の復元では、
/// 領域の条件もそこでまとめて確かめる）。
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct PlayerZones {
    /// 末尾が山札の上。
    deck: DeckCards,
    hand: HandCards,
    discard: DiscardCards,
    /// 準備で置くのは 6 枚だが、効果で足されることがあるので上限を設けない。
    prizes: PrizeCards,
    active: Option<FieldPokemon>,
    bench: ArrayVec<FieldPokemon, MAX_BENCH>,
    /// 今のベンチの枠の数。`MAX_BENCH` 以下。
    bench_capacity: u8,
    /// ベンチの数を最後に変えたスタジアムが、このプレイヤーのものか。おたがいがベンチを減らすときは、
    /// このプレイヤーから行う。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    trims_first: bool,
    /// きぜつのあとでバトル場に出すポケモンを、相手が選ぶか。出すまで続く。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    next_active_by_opponent: bool,
    /// このプレイヤーが出したスタジアム。場のスタジアムは両者を合わせて 1 枚まで。
    stadium: Option<CardIdx>,
    /// `stadium` と組み合わせて 1 枚のスタジアムになっているカード。
    #[serde(skip_serializing_if = "Option::is_none")]
    stadium_partner: Option<CardIdx>,
    /// `stadium` の上側に書かれた効果を、相手に向けているか。上下の向きを選んで出すスタジアムだけ。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stadium_turned: bool,
    /// 使っている途中のグッズとサポート。
    playing: PlayingCards,
    #[serde(skip_serializing_if = "SmallVec::is_empty")]
    lost_zone: LostCards,
}

impl Clone for PlayerZones {
    fn clone(&self) -> Self {
        Self {
            deck: copy_cards(&self.deck),
            hand: copy_cards(&self.hand),
            discard: copy_cards(&self.discard),
            prizes: copy_cards(&self.prizes),
            playing: copy_cards(&self.playing),
            lost_zone: copy_cards(&self.lost_zone),
            active: self.active.clone(),
            bench: self.bench.clone(),
            ..*self
        }
    }
}

/// 復元の途中の形。`PlayerZones` と同じフィールドを持ち、条件を確かめる前の値を受け取る。
/// 名前を `PlayerZones` にそろえ、保存と復元で同じ構造体の名前にする。
///
/// `GameState` の復元はこの形で読み、領域の条件をアリーナとの整合と合わせて
/// `GameState::check_invariants` で 1 回だけ確かめる。
#[derive(Deserialize)]
#[serde(rename = "PlayerZones")]
pub(crate) struct UncheckedPlayerZones {
    deck: DeckCards,
    hand: HandCards,
    discard: DiscardCards,
    prizes: PrizeCards,
    active: Option<FieldPokemon>,
    bench: ArrayVec<FieldPokemon, MAX_BENCH>,
    bench_capacity: u8,
    #[serde(default)]
    trims_first: bool,
    #[serde(default)]
    next_active_by_opponent: bool,
    // スタジアムと使っている途中のカードを持つ前に保存した状態も読めるようにする。
    #[serde(default)]
    stadium: Option<CardIdx>,
    #[serde(default)]
    stadium_partner: Option<CardIdx>,
    #[serde(default)]
    stadium_turned: bool,
    #[serde(default)]
    playing: PlayingCards,
    // 前の版で保存した状態には無い。
    #[serde(default)]
    lost_zone: LostCards,
}

impl UncheckedPlayerZones {
    /// 条件を確かめずに `PlayerZones` にする。呼ぶ側が、そのあとで条件を確かめる。
    pub(crate) fn into_zones_unchecked(self) -> PlayerZones {
        let Self {
            deck,
            hand,
            discard,
            prizes,
            active,
            bench,
            bench_capacity,
            trims_first,
            next_active_by_opponent,
            stadium,
            stadium_partner,
            stadium_turned,
            playing,
            lost_zone,
        } = self;
        PlayerZones {
            deck,
            hand,
            discard,
            prizes,
            active,
            bench,
            bench_capacity,
            trims_first,
            next_active_by_opponent,
            stadium,
            stadium_partner,
            stadium_turned,
            playing,
            lost_zone,
        }
    }
}

impl<'de> Deserialize<'de> for PlayerZones {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let zones = UncheckedPlayerZones::deserialize(deserializer)?.into_zones_unchecked();
        let bench_capacity = zones.bench_capacity;
        if usize::from(bench_capacity) > MAX_BENCH {
            return Err(D::Error::custom(format!(
                "ベンチの枠の数 {bench_capacity} は {MAX_BENCH} を超える"
            )));
        }
        // 同じプレイヤーの領域の中で、同じカードが 2 回以上あってはならない。
        // 両プレイヤーにまたがる重複とアリーナとの整合は、GameState の復元で確かめる。
        let mut all: Vec<CardIdx> = Zone::ALL
            .iter()
            .flat_map(|&zone| zones.cards(zone))
            .collect();
        all.sort_unstable();
        if let Some(pair) = all.windows(2).find(|pair| pair.first() == pair.last()) {
            return Err(D::Error::custom(format!(
                "同じカード {:?} が領域に 2 回以上ある",
                pair.first()
            )));
        }
        if zones.bench.len() > usize::from(bench_capacity) {
            return Err(D::Error::custom(format!(
                "ベンチの {} 枚が枠の数 {bench_capacity} を超える",
                zones.bench.len()
            )));
        }
        // 場のポケモンの番号も、同じプレイヤーの場で重ならない。両プレイヤーにまたがる重複は
        // GameState の復元で確かめる。
        let mut ids: Vec<PokemonId> = zones.field().map(FieldPokemon::id).collect();
        ids.sort_unstable();
        if let Some(pair) = ids.windows(2).find(|pair| pair.first() == pair.last()) {
            return Err(D::Error::custom(format!(
                "同じ番号 {:?} の場のポケモンが 2 匹以上いる",
                pair.first()
            )));
        }
        Ok(zones)
    }
}

impl Default for PlayerZones {
    fn default() -> Self {
        Self {
            deck: SmallVec::new(),
            hand: SmallVec::new(),
            discard: SmallVec::new(),
            prizes: SmallVec::new(),
            active: None,
            bench: ArrayVec::new(),
            bench_capacity: DEFAULT_BENCH_CAPACITY,
            trims_first: false,
            next_active_by_opponent: false,
            stadium: None,
            stadium_partner: None,
            stadium_turned: false,
            playing: SmallVec::new(),
            lost_zone: SmallVec::new(),
        }
    }
}

impl PlayerZones {
    /// 山札。先頭が山札の下、末尾が山札の上。
    #[must_use]
    pub fn deck(&self) -> &[CardIdx] {
        &self.deck
    }

    /// 手札。並びは加えた順。
    #[must_use]
    pub fn hand(&self) -> &[CardIdx] {
        &self.hand
    }

    /// トラッシュ。並びはトラッシュした順。
    #[must_use]
    pub fn discard(&self) -> &[CardIdx] {
        &self.discard
    }

    /// ロストゾーン。並びは置いた順。
    #[must_use]
    pub fn lost_zone(&self) -> &[CardIdx] {
        &self.lost_zone
    }

    /// サイド。
    #[must_use]
    pub fn prizes(&self) -> &[CardIdx] {
        &self.prizes
    }

    /// バトル場のポケモン。いなければ `None`。
    #[must_use]
    pub fn active(&self) -> Option<&FieldPokemon> {
        self.active.as_ref()
    }

    /// ベンチのポケモン。並びは出した順で、入れ替えたポケモンは入れ替えた相手の位置に入る。
    #[must_use]
    pub fn bench(&self) -> &[FieldPokemon] {
        &self.bench
    }

    /// このプレイヤーが出した、場のスタジアム。2 枚を組み合わせたスタジアムも、このカードで指す。
    #[must_use]
    pub fn stadium(&self) -> Option<CardIdx> {
        self.stadium
    }

    /// 場のスタジアムと組み合わせているカード。1 枚のスタジアムなら `None`。
    #[must_use]
    pub fn stadium_partner(&self) -> Option<CardIdx> {
        self.stadium_partner
    }

    /// 場のスタジアムの、上側に書かれた効果を相手に向けているか。
    #[must_use]
    pub fn stadium_turned(&self) -> bool {
        self.stadium_turned
    }

    /// 場のスタジアムの、上側に書かれた効果を相手に向ける。
    pub(crate) fn turn_stadium(&mut self) {
        self.stadium_turned = true;
    }

    /// 使っている途中のグッズとサポート。
    #[must_use]
    pub fn playing(&self) -> &[CardIdx] {
        &self.playing
    }

    /// 今のベンチの枠の数（通常は 5、スタジアムなどで変わる）。
    #[must_use]
    pub fn bench_capacity(&self) -> u8 {
        self.bench_capacity
    }

    /// ベンチの空きの数。
    #[must_use]
    pub fn bench_room(&self) -> u8 {
        let room = usize::from(self.bench_capacity).saturating_sub(self.bench.len());
        // ベンチの枠は u8 なので、空きも u8 に収まる。
        u8::try_from(room).unwrap_or(u8::MAX)
    }

    /// バトル場、ベンチの順に、場のポケモン。
    pub(crate) fn field(&self) -> impl Iterator<Item = &FieldPokemon> {
        self.active.iter().chain(&self.bench)
    }

    /// `zone` にあるすべてのカード。場では、ポケモンに付いているカードも含む。
    pub(crate) fn cards(&self, zone: Zone) -> impl Iterator<Item = CardIdx> + '_ {
        let (pile, field): (&[CardIdx], &[FieldPokemon]) = match zone {
            Zone::Deck => (&self.deck, &[]),
            Zone::Hand => (&self.hand, &[]),
            Zone::Discard => (&self.discard, &[]),
            Zone::Prizes => (&self.prizes, &[]),
            Zone::Active => (&[], self.active.as_slice()),
            Zone::Bench => (&[], &self.bench),
            Zone::Stadium => (self.stadium.as_slice(), &[]),
            Zone::Playing => (&self.playing, &[]),
            Zone::LostZone => (&self.lost_zone, &[]),
        };
        let partner = self.stadium_partner.filter(|_| zone == Zone::Stadium);
        pile.iter()
            .copied()
            .chain(partner)
            .chain(field.iter().flat_map(FieldPokemon::cards))
    }

    /// `card` を `zone` から取り出せるか。場では、ポケモンのいちばん上のカードだけを取り出せる。組み合わせた
    /// スタジアムも、[`PlayerZones::stadium`] で 2 枚とも取り出す。
    pub(crate) fn contains(&self, zone: Zone, card: CardIdx) -> bool {
        match zone {
            Zone::Deck => self.deck.contains(&card),
            Zone::Hand => self.hand.contains(&card),
            Zone::Discard => self.discard.contains(&card),
            Zone::Prizes => self.prizes.contains(&card),
            Zone::Active => self.active.as_ref().is_some_and(|p| p.card == card),
            Zone::Bench => self.bench.iter().any(|p| p.card == card),
            Zone::Stadium => self.stadium == Some(card),
            Zone::Playing => self.playing.contains(&card),
            Zone::LostZone => self.lost_zone.contains(&card),
        }
    }

    /// いちばん上のカードが `card` の場のポケモンと、その領域。
    pub(crate) fn find_pokemon(&self, card: CardIdx) -> Option<(Zone, &FieldPokemon)> {
        if let Some(active) = self.active.as_ref().filter(|p| p.card == card) {
            return Some((Zone::Active, active));
        }
        self.bench
            .iter()
            .find(|p| p.card == card)
            .map(|p| (Zone::Bench, p))
    }

    /// いちばん上のカードが `card` の場のポケモン。
    pub(crate) fn pokemon_mut(&mut self, card: CardIdx) -> Option<&mut FieldPokemon> {
        self.active
            .iter_mut()
            .chain(&mut self.bench)
            .find(|p| p.card == card)
    }

    /// エネルギー `energy` が付いている場のポケモンの領域。
    pub(crate) fn holder_of_energy(&self, energy: CardIdx) -> Option<(Zone, CardIdx)> {
        if let Some(active) = &self.active
            && active.energies.contains(&energy)
        {
            return Some((Zone::Active, active.card));
        }
        self.bench
            .iter()
            .find(|p| p.energies.contains(&energy))
            .map(|p| (Zone::Bench, p.card))
    }

    /// どうぐ `tool` が付いている場のポケモンの領域。
    pub(crate) fn holder_of_tool(&self, tool: CardIdx) -> Option<(Zone, CardIdx)> {
        let active = self.active.iter().map(|pokemon| (Zone::Active, pokemon));
        let bench = self.bench.iter().map(|pokemon| (Zone::Bench, pokemon));
        active
            .chain(bench)
            .find(|(_, pokemon)| pokemon.tools.contains(&tool))
            .map(|(zone, pokemon)| (zone, pokemon.card))
    }

    /// `zone` にもう 1 枚（場なら 1 匹）置けるか。
    pub(crate) fn has_room(&self, zone: Zone) -> bool {
        match zone {
            Zone::Deck
            | Zone::Hand
            | Zone::Discard
            | Zone::Prizes
            | Zone::Playing
            | Zone::LostZone => true,
            Zone::Stadium => self.stadium.is_none(),
            Zone::Active => self.active.is_none(),
            Zone::Bench => {
                self.bench.len() < usize::from(self.bench_capacity) && !self.bench.is_full()
            }
        }
    }

    /// `zone` から `card` を取り除く。場では、`card` が上にあるポケモンを付いているカードごと
    /// 取り除く。無ければ `None` を返し、何も変えない。
    pub(crate) fn remove(&mut self, zone: Zone, card: CardIdx) -> Option<Removed> {
        fn index_of(cards: &[CardIdx], card: CardIdx) -> Option<usize> {
            cards.iter().position(|&c| c == card)
        }
        match zone {
            Zone::Deck => {
                let position = index_of(&self.deck, card)?;
                self.deck.remove(position);
            }
            Zone::Hand => {
                let position = index_of(&self.hand, card)?;
                self.hand.remove(position);
            }
            Zone::Discard => {
                let position = index_of(&self.discard, card)?;
                self.discard.remove(position);
            }
            Zone::Prizes => {
                let position = index_of(&self.prizes, card)?;
                self.prizes.remove(position);
            }
            Zone::Stadium => {
                if self.stadium != Some(card) {
                    return None;
                }
                self.stadium = None;
                self.stadium_partner = None;
                self.stadium_turned = false;
            }
            Zone::Playing => {
                let position = index_of(&self.playing, card)?;
                self.playing.remove(position);
            }
            Zone::LostZone => {
                let position = index_of(&self.lost_zone, card)?;
                self.lost_zone.remove(position);
            }
            Zone::Active => {
                if self.active.as_ref()?.card != card {
                    return None;
                }
                return self.active.take().map(Removed::Pokemon);
            }
            Zone::Bench => {
                let position = self.bench.iter().position(|p| p.card == card)?;
                return Some(Removed::Pokemon(self.bench.remove(position)));
            }
        }
        Some(Removed::Card(card))
    }

    /// `zone` に `card` を置く。山札なら上に、ほかは末尾に置く。スタジアムがあれば、それと組み合わせるカードとして
    /// 置く。場には番号が要るので
    /// [`PlayerZones::insert_pokemon`] で置き、ここでは `false` を返して何も変えない。
    pub(crate) fn insert(&mut self, zone: Zone, card: CardIdx) -> bool {
        match zone {
            Zone::Deck => self.deck.push(card),
            Zone::Hand => self.hand.push(card),
            Zone::Discard => self.discard.push(card),
            Zone::Prizes => self.prizes.push(card),
            Zone::Playing => self.playing.push(card),
            Zone::LostZone => self.lost_zone.push(card),
            Zone::Stadium => {
                let place = if self.stadium.is_none() {
                    &mut self.stadium
                } else {
                    &mut self.stadium_partner
                };
                if place.is_some() {
                    return false;
                }
                *place = Some(card);
            }
            Zone::Active | Zone::Bench => return false,
        }
        true
    }

    /// サイドの `slot` 番目に `card` を入れる。
    pub(crate) fn insert_prize(&mut self, slot: usize, card: CardIdx) {
        self.prizes.insert(slot.min(self.prizes.len()), card);
    }

    /// `zone` に `card` を置く。山札なら `end` の側に置き、ほかは [`PlayerZones::insert`] と同じ。
    pub(crate) fn insert_at(&mut self, zone: Zone, card: CardIdx, end: DeckEnd) -> bool {
        match zone {
            Zone::Deck => {
                self.insert_deck(card, end);
                true
            }
            Zone::Hand
            | Zone::Discard
            | Zone::Prizes
            | Zone::Active
            | Zone::Bench
            | Zone::Stadium
            | Zone::Playing
            | Zone::LostZone => self.insert(zone, card),
        }
    }

    /// 山札の `end` の側に `card` を置く。
    pub(crate) fn insert_deck(&mut self, card: CardIdx, end: DeckEnd) {
        match end {
            // 山札は末尾が上。
            DeckEnd::Top => self.deck.push(card),
            DeckEnd::Bottom => self.deck.insert(0, card),
        }
    }

    /// 場の `zone` に `pokemon` を置く。場でないか空きが無ければ `false` を返し、何も変えない。
    pub(crate) fn insert_pokemon(&mut self, zone: Zone, pokemon: FieldPokemon) -> bool {
        if !self.has_room(zone) {
            return false;
        }
        match zone {
            Zone::Active => {
                self.active = Some(pokemon);
                true
            }
            Zone::Bench => self.bench.try_push(pokemon).is_ok(),
            Zone::Deck
            | Zone::Hand
            | Zone::Discard
            | Zone::Prizes
            | Zone::Stadium
            | Zone::Playing
            | Zone::LostZone => false,
        }
    }

    /// バトルポケモンと、ベンチの `bench_card` が上にあるポケモンを入れ替える。ベンチの枠を
    /// 使わないので、ベンチが満員でも入れ替えられる。どちらかがいなければ `false` を返し、何も変えない。
    pub(crate) fn switch_active(&mut self, bench_card: CardIdx) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        let Some(benched) = self.bench.iter_mut().find(|p| p.card == bench_card) else {
            return false;
        };
        std::mem::swap(active, benched);
        true
    }

    /// 山札を切り混ぜるための、並びを書き換えられる山札。
    pub(crate) fn deck_mut(&mut self) -> &mut [CardIdx] {
        &mut self.deck
    }

    pub(crate) fn hand_mut(&mut self) -> &mut [CardIdx] {
        &mut self.hand
    }

    pub(crate) fn prizes_mut(&mut self) -> &mut [CardIdx] {
        &mut self.prizes
    }

    /// 場のポケモンのいちばん上のカード。バトル場、ベンチの順。裏向きのポケモンを入れ替えるのに使う。
    pub(crate) fn field_cards_mut(&mut self) -> impl Iterator<Item = &mut CardIdx> {
        self.active
            .iter_mut()
            .chain(&mut self.bench)
            .map(|pokemon| &mut pokemon.card)
    }

    /// 山札の上のカードを取り除いて返す。山札が無ければ `None`。
    pub(crate) fn pop_deck_top(&mut self) -> Option<CardIdx> {
        self.deck.pop()
    }

    pub(crate) fn set_trims_first(&mut self, first: bool) {
        self.trims_first = first;
    }

    pub(crate) fn trims_first(&self) -> bool {
        self.trims_first
    }

    pub(crate) fn set_next_active_by_opponent(&mut self, by_opponent: bool) {
        self.next_active_by_opponent = by_opponent;
    }

    pub(crate) fn next_active_by_opponent(&self) -> bool {
        self.next_active_by_opponent
    }

    /// ベンチの枠の数を変える。呼ぶ側が範囲（`MAX_BENCH` 以下で、今の枚数以上）を確かめる。
    pub(crate) fn set_bench_capacity(&mut self, capacity: u8) {
        self.bench_capacity = capacity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 何も付いていない、番号がカードの添字と同じポケモン。
    fn pokemon(card: u16) -> FieldPokemon {
        FieldPokemon::new(CardIdx(card), PokemonId(u32::from(card)), None)
    }

    /// 前の版の保存データの、組み合わせて 1 匹になっているポケモンも読める。
    #[test]
    fn a_united_pokemon_of_an_older_save_is_read() {
        let mut union = pokemon(0);
        for card in 1..4 {
            union.unite(CardIdx(card));
        }
        let mut saved = serde_json::to_value(&union).unwrap();
        assert_eq!(saved["beneath"], 3);
        let fields = saved.as_object_mut().unwrap();
        fields.remove("beneath");
        fields.insert("united".to_owned(), true.into());
        let read: FieldPokemon = serde_json::from_value(saved).unwrap();
        assert_eq!(read, union);
    }

    #[test]
    fn field_needs_a_pokemon_not_a_bare_card() {
        let mut zones = PlayerZones::default();
        assert!(!zones.insert(Zone::Active, CardIdx(0)));
        assert!(!zones.insert(Zone::Bench, CardIdx(0)));
        assert_eq!(zones, PlayerZones::default());
    }

    #[test]
    fn bench_has_room_up_to_capacity() {
        let mut zones = PlayerZones::default();
        for i in 0..5 {
            assert!(zones.insert_pokemon(Zone::Bench, pokemon(i)));
        }
        assert!(!zones.has_room(Zone::Bench));
        assert!(!zones.insert_pokemon(Zone::Bench, pokemon(5)));
        assert_eq!(zones.bench().len(), 5);

        // スタジアムで 8 枠に増えたとき。
        zones.set_bench_capacity(8);
        for i in 5..8 {
            assert!(zones.insert_pokemon(Zone::Bench, pokemon(i)));
        }
        assert!(!zones.insert_pokemon(Zone::Bench, pokemon(8)));
    }

    #[test]
    fn active_holds_one_card() {
        let mut zones = PlayerZones::default();
        assert!(zones.insert_pokemon(Zone::Active, pokemon(0)));
        assert!(!zones.insert_pokemon(Zone::Active, pokemon(1)));
        assert_eq!(zones.active().map(FieldPokemon::card), Some(CardIdx(0)));
        assert_eq!(zones.remove(Zone::Active, CardIdx(1)), None);
        assert_eq!(
            zones.remove(Zone::Active, CardIdx(0)),
            Some(Removed::Pokemon(pokemon(0)))
        );
        assert_eq!(zones.active(), None);
    }

    #[test]
    fn removing_a_pokemon_takes_its_attached_cards() {
        let mut zones = PlayerZones::default();
        let mut pokemon = pokemon(0);
        pokemon.attach_energy(CardIdx(1));
        pokemon.attach_energy(CardIdx(2));
        assert!(zones.insert_pokemon(Zone::Bench, pokemon.clone()));
        assert_eq!(
            zones.cards(Zone::Bench).collect::<Vec<_>>(),
            [CardIdx(0), CardIdx(1), CardIdx(2)]
        );
        // 付いているカードは、領域から直接は取り出せない。
        assert!(!zones.contains(Zone::Bench, CardIdx(1)));
        assert_eq!(zones.remove(Zone::Bench, CardIdx(1)), None);
        assert_eq!(
            zones.remove(Zone::Bench, CardIdx(0)),
            Some(Removed::Pokemon(pokemon))
        );
        assert!(zones.bench().is_empty());
    }

    #[test]
    fn switching_works_with_a_full_bench_and_keeps_attached_cards() {
        let mut zones = PlayerZones::default();
        let mut active = pokemon(10);
        active.attach_energy(CardIdx(11));
        assert!(zones.insert_pokemon(Zone::Active, active.clone()));
        for i in 0..5 {
            assert!(zones.insert_pokemon(Zone::Bench, pokemon(i)));
        }
        assert_eq!(zones.bench_room(), 0);
        assert!(zones.switch_active(CardIdx(2)));
        assert_eq!(zones.active(), Some(&pokemon(2)));
        // 入れ替えた相手の位置に入る。
        assert_eq!(zones.bench().get(2), Some(&active));
        assert_eq!(zones.bench().len(), 5);
        // ベンチにいないポケモンとは入れ替えられない。
        let before = zones.clone();
        assert!(!zones.switch_active(CardIdx(11)));
        assert!(!zones.switch_active(CardIdx(99)));
        assert_eq!(zones, before);
        // バトル場が空なら入れ替えられない。
        let mut empty = PlayerZones::default();
        assert!(empty.insert_pokemon(Zone::Bench, pokemon(0)));
        assert!(!empty.switch_active(CardIdx(0)));
    }

    #[test]
    fn deserializing_checks_bench_capacity() {
        let mut zones = PlayerZones::default();
        for i in 0..5 {
            assert!(zones.insert_pokemon(Zone::Bench, pokemon(i)));
        }
        let value = serde_json::to_value(&zones).unwrap();
        assert_eq!(
            serde_json::from_value::<PlayerZones>(value.clone()).unwrap(),
            zones
        );

        // 枠の数が MAX_BENCH を超える。
        let mut broken = value.clone();
        broken["bench_capacity"] = serde_json::json!(9);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());

        // ベンチの枚数が枠の数を超える。
        let mut broken = value;
        broken["bench_capacity"] = serde_json::json!(4);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());
    }

    #[test]
    fn deserializing_rejects_a_card_twice_in_one_players_zones() {
        let mut zones = PlayerZones::default();
        assert!(zones.insert(Zone::Hand, CardIdx(0)));
        assert!(zones.insert_pokemon(Zone::Bench, pokemon(1)));
        let value = serde_json::to_value(&zones).unwrap();
        assert_eq!(
            serde_json::from_value::<PlayerZones>(value.clone()).unwrap(),
            zones
        );

        // 別の領域に同じカードがある（手札とトラッシュ）。
        let mut broken = value.clone();
        broken["discard"] = serde_json::json!([0]);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());

        // 同じ領域に同じカードが 2 回ある。
        let mut broken = value.clone();
        broken["hand"] = serde_json::json!([0, 0]);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());

        // バトル場とベンチに同じカードがある。
        let mut broken = value.clone();
        broken["active"] = serde_json::to_value(pokemon(1)).unwrap();
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());

        // ポケモンに付いているカードが、手札にもある。
        let mut broken = value;
        broken["bench"][0]["energies"] = serde_json::json!([0]);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());
    }

    #[test]
    fn deserializing_rejects_two_pokemon_with_the_same_id() {
        let mut zones = PlayerZones::default();
        assert!(zones.insert_pokemon(Zone::Active, pokemon(0)));
        assert!(zones.insert_pokemon(Zone::Bench, pokemon(1)));
        let mut value = serde_json::to_value(&zones).unwrap();
        value["bench"][0]["id"] = serde_json::json!(0);
        assert!(serde_json::from_value::<PlayerZones>(value).is_err());
    }

    #[test]
    fn remove_keeps_order_of_others() {
        let mut zones = PlayerZones::default();
        for i in 0..4 {
            assert!(zones.insert(Zone::Hand, CardIdx(i)));
        }
        assert_eq!(
            zones.remove(Zone::Hand, CardIdx(1)),
            Some(Removed::Card(CardIdx(1)))
        );
        assert_eq!(zones.hand(), &[CardIdx(0), CardIdx(2), CardIdx(3)]);
        assert_eq!(zones.remove(Zone::Hand, CardIdx(1)), None);
    }
}
