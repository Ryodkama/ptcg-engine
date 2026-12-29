//! 出来事の列（docs/design-decisions.md 10 章）。状態の変化を、起きた順に [`Event`] として並べる。
//!
//! 出来事は状態を変える共通の処理（カードを動かす、山札を切る、見せる、など）とルールの処理が
//! 状態の中のキューに出し、呼ぶ側が [`GameState::take_events`] で状態の外へ取り出す。
//! キューは状態の比較と保存に含めず、複製しない（docs/design-runtime.md 4.2）。
//!
//! 見えない移動は、出したときの知識で「見えないプレイヤー」を記録しておき、
//! プレイヤーごとの列（[`EventLog::view`]）ではカードを伏せる。トリガーの照合に使う出来事は `trigger` が別に持つ。

use std::mem;

use arrayvec::ArrayVec;
use serde::{Deserialize, Serialize};

use crate::catalog::{Hp, UseFrom};
use crate::condition::SpecialCondition;
use crate::damage::DamageCounters;
use crate::decision::{HandSign, Outcome};
use crate::effect::field_pokemon;
use crate::ids::{
    AbilityIndex, AttackIndex, AttackRef, CardId, CardIdx, CardName, PlayerId, PokemonId,
};
use crate::observe::CardView;
use crate::rng::CoinFace;
use crate::state::GameState;
use crate::zones::{FieldPokemon, Location};

/// 状態の変化 1 つ。
///
/// カードの移動の名前は移動元と移動先で表す。山札から手札は「引く」、手札から場は「場に出す」、
/// サイドから手札は「サイドをとる」。場のポケモンが場の中で動くとき（ベンチからバトル場）は
/// いちばん上のカードの 1 件で、付いているカードも一緒に動く。場からほかの領域へ動くときは、
/// 付いているカードも 1 枚ずつ出す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// コインを投げた。準備で、先攻・後攻を選ぶプレイヤーを決めるとき。効果のコインは
    /// [`Event::EffectCoinFlipped`]。
    CoinFlipped {
        /// 出た面。
        face: CoinFace,
    },
    /// 先攻・後攻が決まった。
    TurnOrderChosen {
        /// 選んだプレイヤー。
        chooser: PlayerId,
        /// 先攻のプレイヤー。
        first: PlayerId,
    },
    /// 手札にたねポケモンがあるかを相手に伝えた（上級ガイド p.14 の 5.）。
    BasicPokemonAnnounced {
        /// 伝えたプレイヤー。
        player: PlayerId,
        /// たねポケモンがあるか。
        has_basic: bool,
    },
    /// 手札を見せて引き直す（上級ガイド p.15）。見せたカードは続く [`Event::CardRevealed`] で出す。
    Mulligan {
        /// 引き直すプレイヤー。
        player: PlayerId,
    },
    /// 山札を切った。
    DeckShuffled {
        /// 山札の持ち主。
        player: PlayerId,
    },
    /// ウラになっているサイドを切って、置き直した。
    PrizesShuffled {
        /// サイドの持ち主。
        player: PlayerId,
    },
    /// カードが動いた。
    CardMoved {
        /// 動いたカード。
        card: CardView,
        /// 移動元。
        from: Location,
        /// 移動先。
        to: Location,
    },
    /// 見えないカードが動いた。プレイヤーごとの列にだけ出る。
    HiddenCardMoved {
        /// 移動元。
        from: Location,
        /// 移動先。
        to: Location,
    },
    /// カードを `to` に見せた。
    CardRevealed {
        /// 見せたカード。
        card: CardView,
        /// カードの持ち主。
        owner: PlayerId,
        /// 見たプレイヤー。
        to: PlayerId,
    },
    /// 見えないカードを `to` に見せた。プレイヤーごとの列にだけ出る。
    HiddenCardRevealed {
        /// カードの持ち主。
        owner: PlayerId,
        /// 見たプレイヤー。
        to: PlayerId,
    },
    /// 選んだカードの名前だけを、相手に伝えた。どのカードかは伝えていない。
    NameTold {
        /// 伝えたプレイヤー。
        player: PlayerId,
        /// 伝えた名前。
        name: CardName,
    },
    /// 名前を伝えられたポケモンの HP を答えた。
    HpAnswered {
        /// 答えたプレイヤー。
        player: PlayerId,
        /// 答えた HP。その名前のどのカードの HP でもない数なら `None`。
        hp: Option<Hp>,
    },
    /// ジャンケンで、両者が手を出した。両者が選び終えてから、まとめて出す。同じ手なら、あいこ。
    HandSignsShown {
        /// ジャンケンをする効果を使ったプレイヤー。
        player: PlayerId,
        /// `player` の手。
        sign: HandSign,
        /// 相手の手。
        opponents: HandSign,
    },
    /// 裏向きの場のポケモンを表にした（準備で、サイドを置いたあと）。
    TurnedFaceUp {
        /// 表にしたカード。
        card: CardView,
    },
    /// 番が始まった。
    TurnStarted {
        /// 何番目の番か。
        number: u32,
        /// 番を行うプレイヤー。
        player: PlayerId,
    },
    /// 場のポケモンに手札などからエネルギーをつけた。
    EnergyAttached {
        /// つけたエネルギー。
        energy: CardView,
        /// エネルギーがあった場所。
        from: Location,
        /// つけた先のポケモン。
        pokemon: PokemonRef,
    },
    /// 場のポケモンに付いているエネルギーを、ほかの場のポケモンにつけ替えた。
    EnergyMoved {
        /// つけ替えたエネルギー。
        energy: CardView,
        /// 付いていたポケモン。
        from: PokemonRef,
        /// つけ替えた先のポケモン。
        to: PokemonRef,
    },
    /// 場のポケモンに手札からポケモンのどうぐをつけた。
    ToolAttached {
        /// つけたどうぐ。
        tool: CardView,
        /// どうぐがあった場所。
        from: Location,
        /// つけた先のポケモン。
        pokemon: PokemonRef,
    },
    /// 起動の特性か、宣言して使う特性（「〜したとき、1 回使える」）を使った。
    AbilityUsed {
        /// 特性を使うポケモン。
        pokemon: PokemonRef,
        /// 特性の並び順。
        ability: AbilityIndex,
        /// 付いているどうぐに書かれている特性なら、そのどうぐ。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<CardId>,
    },
    /// 手札にあるときに使う特性を手札から使ったか、サイドをとったときに使う特性を、手札に加える前に使った。
    HandAbilityUsed {
        /// 使ったプレイヤー。
        player: PlayerId,
        /// 特性を持つカード。使ったので、両者に見える。
        card: CardView,
        /// 特性の並び順。
        ability: AbilityIndex,
    },
    /// 場にも手札にも無いカードの、特性かトレーナーズの効果を使った。エネルギーをつけたなら
    /// [`Event::EnergyAttached`]。
    UsedOutsidePlay {
        /// 使ったプレイヤー。
        player: PlayerId,
        /// 使ったカード。両者に見える。
        card: CardView,
        /// カードのあった所。
        from: UseFrom,
        /// 特性なら、その並び順。トレーナーズの効果なら `None`。
        ability: Option<AbilityIndex>,
    },
    /// 特性をなくす特性どうしで、互いの特性をなくしあうようになった。ガイドに規定が無く、両方とも
    /// なくなるとした扱い（docs/design-effects.md 8.3）が働いたことを示す。きぜつの確認のたびに
    /// 盤面を見て、前に見たときに無かった組だけを出す。
    AbilitiesNegatedEachOther {
        /// なくしあう 2 匹。
        pokemon: [PokemonRef; 2],
    },
    /// 場のポケモンに付いているエネルギーを、持ち主のトラッシュへ移した。
    EnergyDiscarded {
        /// トラッシュしたエネルギー。
        energy: CardView,
        /// 付いていたポケモン。
        pokemon: PokemonRef,
    },
    /// 場のポケモンを進化させた。
    Evolved {
        /// 重ねたカード。
        card: CardView,
        /// 重ねたカードがあった場所。
        from: Location,
        /// 進化したポケモン。カードは進化前のいちばん上のカード。番号は進化しても変わらない。
        pokemon: PokemonRef,
    },
    /// バトルポケモンとベンチのポケモンを入れ替えた。
    Switched {
        /// 場の持ち主。
        player: PlayerId,
        /// 新しいバトルポケモン（ベンチにいたポケモン）。
        active: PokemonRef,
        /// ベンチに移ったポケモン。
        benched: PokemonRef,
    },
    /// 場のスタジアムの、番ごとに 1 回使える効果を使った。
    StadiumUsed {
        /// 使ったプレイヤー。
        player: PlayerId,
    },
    /// にげることを選んだ。続いて、エネルギーのトラッシュと入れ替えを出す。
    Retreat {
        /// にげるプレイヤー。
        player: PlayerId,
    },
    /// ワザを使った（宣言した）。
    AttackUsed {
        /// ワザを使うポケモン。
        pokemon: PokemonRef,
        /// ワザの並び順。
        attack: AttackIndex,
        /// ほかのカードに書かれているワザなら、そのカード。
        of: Option<CardId>,
    },
    /// 場のポケモンのいちばん上のカードを山札かトラッシュのカードと入れ替え、もとのカードを、そのカードが
    /// あった領域（山札なら上）に置いた。
    CardReplaced {
        /// 入れ替えたあとのポケモン。
        pokemon: PokemonRef,
        /// もとのカード。
        old: CardView,
        /// 新しいカードがあり、もとのカードを置いた領域。
        with: Location,
    },
    /// 場のポケモンを退化させた。
    Devolved {
        /// はがしたカード。
        card: CardView,
        /// はがしたカードを置いた領域。
        to: Location,
        /// 退化したポケモン。カードは、退化したあとのいちばん上のカード。
        pokemon: PokemonRef,
    },
    /// ワザの効果で選んだワザを、そのワザとして使った。
    AttackCopied {
        /// ワザを使っているポケモン。
        pokemon: PokemonRef,
        /// 選んだワザ。
        attack: AttackRef,
    },
    /// ワザのダメージで、ダメカンをのせた。0 個のときは出さない。
    Damaged {
        /// ダメージを受けたポケモン。
        pokemon: PokemonRef,
        /// のせたダメカンの数。
        counters: DamageCounters,
        /// ワザを使ったポケモン。
        attacker: Option<PokemonRef>,
    },
    /// ワザのダメージではなく、効果でダメカンをのせた。0 個のときは出さない。
    DamageCountersPlaced {
        /// ダメカンをのせたポケモン。
        pokemon: PokemonRef,
        /// のせたダメカンの数。
        counters: DamageCounters,
        /// のせた効果の出どころのカード。特殊状態でのせたときは `None`。
        source: Option<CardView>,
    },
    /// 効果で HP を回復した（ダメカンを取り除いた）。0 個のときは出さない。
    Healed {
        /// 回復したポケモン。
        pokemon: PokemonRef,
        /// 取り除いたダメカンの数。
        counters: DamageCounters,
    },
    /// 効果でダメカンを取り除いた。回復ではない（ダメカンをのせ替えるときなど）。0 個のときは出さない。
    DamageCountersRemoved {
        /// 取り除いたポケモン。
        pokemon: PokemonRef,
        /// 取り除いたダメカンの数。
        counters: DamageCounters,
    },
    /// 効果で、ダメカンを `from` から `to` にのせ替えた。1 個も取り除けなかったときは出さない。
    /// [`Event::DamageCountersRemoved`] と [`Event::DamageCountersPlaced`] のあとに、両者をまとめて示す。
    /// 増えたダメカンや減ったダメカンとして、もう 1 度数えない。
    DamageCountersMoved {
        /// 取り除いたポケモン。
        from: PokemonRef,
        /// のせる先に選んだポケモン。
        to: PokemonRef,
        /// `from` から取り除いた数。
        counters: DamageCounters,
        /// そのうち `to` にのせた数。`to` が効果を受けなければ 0 で、残りはなくなる（上級ガイド p.28）。
        placed: DamageCounters,
    },
    /// ポケモンが受けていた効果を、ベンチにもどる（ワザの効果だけ）・進化・退化・場を離れることで解除した
    /// （docs/design-effects.md 9.3）。受けていた効果が無ければ出さない。期限が切れて消えたときも出さない。
    EffectsCleared {
        /// 効果を受けていたポケモン。カードは解除したときのいちばん上のカード（進化では進化前）。
        pokemon: PokemonRef,
    },
    /// 効果でコインを投げた。準備のコインは [`Event::CoinFlipped`]。
    EffectCoinFlipped {
        /// コインを投げさせた効果の出どころのカード。
        source: CardView,
        /// 出た面。
        face: CoinFace,
    },
    /// バトルポケモンが特殊状態になった。
    ConditionApplied {
        /// 特殊状態になったポケモン。
        pokemon: PokemonRef,
        /// なった特殊状態。
        condition: SpecialCondition,
    },
    /// 特殊状態から回復した。ねむり・マヒ・こんらんがほかのものに置き換わったときと、
    /// ベンチにもどるか進化してすべて回復したときも出す。
    ConditionRecovered {
        /// 回復したポケモン。進化したときのカードは進化前のいちばん上のカード。
        pokemon: PokemonRef,
        /// 回復した特殊状態。
        condition: SpecialCondition,
    },
    /// 特殊状態のためにコインを投げた（やけど・ねむりのポケモンチェック、こんらんのワザ）。
    ConditionCoinFlipped {
        /// 特殊状態のポケモン。
        pokemon: PokemonRef,
        /// コインを投げさせた特殊状態。
        condition: SpecialCondition,
        /// 出た面。
        face: CoinFace,
    },
    /// ポケモンがきぜつした。トラッシュへの移動は続く [`Event::CardMoved`] で出す。
    KnockedOut {
        /// きぜつしたポケモン。
        pokemon: PokemonRef,
        /// きぜつしたときにいた場所。
        location: Location,
    },
    /// 番を終えた。
    TurnEnded {
        /// 番を終えたプレイヤー。
        player: PlayerId,
    },
    /// 引き分けのあと、タイブレーク（上級ガイド p.13）を始めた。カードはすべて持ち主の山札に
    /// もどり、準備の最初からやり直す。もどす移動は 1 枚ずつは出さない。
    TiebreakStarted {
        /// 何回目のタイブレークか。1 から数える。
        number: u16,
    },
    /// 対戦が終わった。
    GameEnded {
        /// 結果。
        outcome: Outcome,
    },
}

/// 出来事が指す場のポケモン。場に出たときの番号（docs/design-effects.md 9.1）と、
/// そのときのいちばん上のカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonRef {
    id: PokemonId,
    card: CardView,
}

impl PokemonRef {
    pub(crate) fn new(id: PokemonId, card: CardView) -> Self {
        Self { id, card }
    }

    /// 場のポケモンの番号。場を離れるまで変わらない。
    #[must_use]
    pub fn id(self) -> PokemonId {
        self.id
    }

    /// いちばん上のカード。
    #[must_use]
    pub fn card(self) -> CardView {
        self.card
    }
}

impl Event {
    /// `viewer` から見た形。見えないカードの移動と見せたカードは、カードを伏せる。
    ///
    /// 伏せるのは、カードを持つ出来事のうち、見えないことがあるものだけ。ほかは公開の領域の
    /// カードか公開の情報なので、そのまま見せる。漏れを防ぐため、すべての場合を書く。
    fn view(self, blind: &[PlayerId], viewer: PlayerId) -> Event {
        let hidden = blind.contains(&viewer);
        match self {
            Event::CardMoved { from, to, .. } if hidden => Event::HiddenCardMoved { from, to },
            Event::CardRevealed { owner, to, .. } if hidden => {
                Event::HiddenCardRevealed { owner, to }
            }
            Event::CardMoved { .. }
            | Event::CardRevealed { .. }
            | Event::HiddenCardMoved { .. }
            | Event::HiddenCardRevealed { .. }
            | Event::CoinFlipped { .. }
            | Event::TurnOrderChosen { .. }
            | Event::BasicPokemonAnnounced { .. }
            | Event::Mulligan { .. }
            | Event::DeckShuffled { .. }
            | Event::PrizesShuffled { .. }
            | Event::NameTold { .. }
            | Event::HpAnswered { .. }
            | Event::HandSignsShown { .. }
            | Event::TurnedFaceUp { .. }
            | Event::TurnStarted { .. }
            | Event::EnergyAttached { .. }
            | Event::EnergyDiscarded { .. }
            | Event::EnergyMoved { .. }
            | Event::ToolAttached { .. }
            | Event::AbilityUsed { .. }
            | Event::HandAbilityUsed { .. }
            | Event::UsedOutsidePlay { .. }
            | Event::AbilitiesNegatedEachOther { .. }
            | Event::Evolved { .. }
            | Event::Switched { .. }
            | Event::StadiumUsed { .. }
            | Event::Retreat { .. }
            | Event::AttackUsed { .. }
            | Event::AttackCopied { .. }
            | Event::CardReplaced { .. }
            | Event::Devolved { .. }
            | Event::Damaged { .. }
            | Event::DamageCountersPlaced { .. }
            | Event::Healed { .. }
            | Event::DamageCountersRemoved { .. }
            | Event::DamageCountersMoved { .. }
            | Event::EffectsCleared { .. }
            | Event::EffectCoinFlipped { .. }
            | Event::ConditionApplied { .. }
            | Event::ConditionRecovered { .. }
            | Event::ConditionCoinFlipped { .. }
            | Event::KnockedOut { .. }
            | Event::TurnEnded { .. }
            | Event::TiebreakStarted { .. }
            | Event::GameEnded { .. } => self,
        }
    }
}

/// 出来事をキューに出すか。強化学習と探索では出さない設定にできる。
/// 出さないときも、状態の変化と結果は同じ（docs/design-decisions.md 10.4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EventRecording {
    /// 出す。
    #[default]
    On,
    /// 出さない。
    Off,
}

/// 出した出来事と、出したときにそのカードが見えなかったプレイヤー。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    event: Event,
    blind: ArrayVec<PlayerId, 2>,
}

/// 状態の中の、まだ取り出していない出来事。
///
/// 状態の外へ出すための出力で、状態の一部ではない。状態を複製しても複製せず（空になる）、
/// 比べるときは見ず（いつも等しい）、保存しない。出すかどうかの設定と、前に見た組だけを複製する。
#[derive(Debug, Default)]
pub(crate) struct EventQueue {
    recording: EventRecording,
    entries: Vec<Entry>,
    /// 前に見たときに、互いの特性をなくしあっていた組。複製では引き継ぎ、`apply_many` の中の
    /// 複製でも同じ組を出し直さない。保存はしないので、復元した状態では続いている組をもう 1 度出す。
    mutual_negation: Vec<(CardIdx, CardIdx)>,
}

impl Clone for EventQueue {
    fn clone(&self) -> Self {
        Self {
            recording: self.recording,
            entries: Vec::new(),
            mutual_negation: self.mutual_negation.clone(),
        }
    }
}

impl PartialEq for EventQueue {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for EventQueue {}

impl EventQueue {
    /// 両者に見える出来事を出す。
    pub(crate) fn push(&mut self, event: Event) {
        self.push_hidden(event, ArrayVec::new());
    }

    /// `blind` のプレイヤーにはカードを伏せる出来事を出す。
    pub(crate) fn push_hidden(&mut self, event: Event, blind: ArrayVec<PlayerId, 2>) {
        match self.recording {
            EventRecording::On => self.entries.push(Entry { event, blind }),
            EventRecording::Off => {}
        }
    }

    /// `earlier` のあとに、今の出来事を続ける。
    pub(crate) fn prepend(&mut self, earlier: EventQueue) {
        let later = mem::replace(&mut self.entries, earlier.entries);
        self.entries.extend(later);
    }
}

/// 取り出した出来事の列。全体の列と、プレイヤーごとの列を作れる。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventLog {
    entries: Vec<Entry>,
}

impl EventLog {
    /// すべての出来事。見えないカードも伏せない。記録と C++ 版との比較に使い、
    /// プレイヤーには見せない。
    pub fn events(&self) -> impl Iterator<Item = Event> + '_ {
        self.entries.iter().map(|entry| entry.event)
    }

    /// `viewer` に見せてよい形の出来事の列。見えなかったカードは、添字も ID も出さない。
    #[must_use]
    pub fn view(&self, viewer: PlayerId) -> Vec<Event> {
        self.entries
            .iter()
            .map(|entry| entry.event.view(&entry.blind, viewer))
            .collect()
    }

    /// 出来事の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 出来事が無いか。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl GameState {
    /// いちばん上のカードが `card` の場のポケモン。場にいなければ `None`。
    pub(crate) fn pokemon_ref(&self, card: CardIdx) -> Option<PokemonRef> {
        let id = PlayerId::ALL
            .into_iter()
            .find_map(|player| self.zones(player).find_pokemon(card))?
            .1
            .id();
        Some(PokemonRef::new(id, self.card_view(card)?))
    }

    /// `removed` のポケモンから取り除いたダメカンを、`to` のポケモン（いちばん上のカード）に合わせて
    /// `placed` 個のせたことを、のせ替えとして出来事に出す。
    pub(crate) fn report_moved_counters(
        &mut self,
        removed: &[(PokemonId, DamageCounters)],
        to: CardIdx,
        placed: DamageCounters,
    ) {
        if removed.is_empty() || self.events().recording == EventRecording::Off {
            return;
        }
        let Some(to) = self.pokemon_ref(to) else {
            return;
        };
        let mut left = placed.0;
        for &(id, counters) in removed {
            let placed = left.min(counters.0);
            left -= placed;
            let from = field_pokemon(self, id).map(FieldPokemon::card);
            if let Some(from) = from.and_then(|card| self.pokemon_ref(card)) {
                self.emit(Event::DamageCountersMoved {
                    from,
                    to,
                    counters,
                    placed: DamageCounters(placed),
                });
            }
        }
    }

    /// 特性どうしで互いの特性をなくしあう組のうち、前に見たときに無かったものを出来事に出す
    /// （docs/design-effects.md 8.3）。派生値は状態を変えずに求めるので、出すのはここで行う。
    /// 出来事を出さない設定では、派生値を求めない。
    pub(crate) fn report_mutual_negation(&mut self) {
        if self.events_mut().recording == EventRecording::Off {
            self.events_mut().mutual_negation.clear();
            return;
        }
        let now = self.derived().mutual_negation().to_vec();
        for &(a, b) in &now {
            if self.events_mut().mutual_negation.contains(&(a, b)) {
                continue;
            }
            if let (Some(a), Some(b)) = (self.pokemon_ref(a), self.pokemon_ref(b)) {
                self.emit(Event::AbilitiesNegatedEachOther { pokemon: [a, b] });
            }
        }
        self.events_mut().mutual_negation = now;
    }

    /// まだ取り出していない出来事を、起きた順に取り出す。キューは空になる。
    pub fn take_events(&mut self) -> EventLog {
        EventLog {
            entries: mem::take(&mut self.events_mut().entries),
        }
    }

    /// 続いているので、もう [`Event::AbilitiesNegatedEachOther`] を出さない組。状態の保存には入らない。
    /// 復元したあとの出来事も同じにするときは、合わせて保存し、[`GameState::set_reported_negations`] で戻す。
    #[must_use]
    pub fn reported_negations(&self) -> &[(CardIdx, CardIdx)] {
        &self.events().mutual_negation
    }

    /// [`GameState::reported_negations`] を戻す。
    pub fn set_reported_negations(&mut self, pairs: Vec<(CardIdx, CardIdx)>) {
        self.events_mut().mutual_negation = pairs;
    }

    /// 出来事をキューに出すかを変える。`Off` にしても、出してある出来事は残る。
    /// 保存しないので、復元した状態は `On` になる。
    pub fn set_event_recording(&mut self, recording: EventRecording) {
        self.events_mut().recording = recording;
    }
}

#[cfg(test)]
mod tests;
