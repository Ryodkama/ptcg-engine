//! きぜつの処理（上級ガイド p.12「D きぜつ」、docs/design-effects.md 5 章、7.2）。
//!
//! 残り HP がなくなったポケモンについて、きぜつしたときの効果を行い、付いているカードごと
//! トラッシュし、サイドをとり、勝敗を判定し、空いたバトル場に次のバトルポケモンを出させるところまでを
//! 持つ。確かめる時点は呼ぶ側が決める（ワザの最後、効果を解決したあと、場のポケモンが変わる行動のあと）。
//!
//! 置き換える効果のうち、きぜつしてトラッシュするとき、とられるサイドの枚数、ワザのダメージで
//! きぜつするときの 3 つの差し込み口もここに置く。

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::applied::Phase;
use crate::attachment;
use crate::card::CardInstance;
use crate::catalog::{CardKind, ContinuousEffect, Hp};
use crate::config::RuleSet;
use crate::damage::DamageCounters;
use crate::decision::{
    AbortReason, Choice, DecisionKind, EffectPrompt, InternalError, Outcome, PendingDecision, Picks,
};
use crate::derived::{Derived, PokemonDerived};
use crate::effect::{ChoicePurpose, PrizeChange, Purpose};
use crate::event::Event;
use crate::history::KnockOutRecord;
use crate::ids::{CardId, CardIdx, PlayerId, PokemonId};
use crate::play;
use crate::stack::{Frame, Progress};
use crate::state::{GameState, ZoneError};
use crate::trigger::{self, TriggerEvent, TriggerTiming};
use crate::turn::TurnFrame;
use crate::victory::conclude;
use crate::zones::{FieldPokemon, Location, Pile, Zone};

/// きぜつの処理の 1 段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum KnockOutFrame {
    /// 3. 2. の効果のあと、きぜつしたポケモンを同時にトラッシュし、とられるサイドの枚数を決める。
    Trash {
        /// きぜつしたポケモン。
        knocked_out: Vec<KnockedOut>,
        /// ここまでにトラッシュしたポケモンのぶん、プレイヤー 0 と 1 がとるサイドの枚数。
        owed: Owed,
    },
    /// 4. `player` が、相手のきぜつしたポケモンのぶんのサイドを 1 枚ずつ位置で選び、手札に加える。
    ///
    /// きぜつしたポケモンはもうトラッシュにあり、盤面から導けないので、とる枚数を持つ。
    TakePrizes {
        /// とるプレイヤー。
        player: PlayerId,
        /// とる枚数。サイドの残りより多くはしない。
        count: u8,
        /// これまでにとった枚数。
        taken: u8,
        /// とる枚数のうち、手札に加えず、トラッシュする枚数。きぜつしたポケモンの効果で決まり、残りをとったあとで
        /// とる（公式の記述なし）。
        #[serde(default, skip_serializing_if = "is_zero")]
        discarded: u8,
        /// とったサイドのうち、手札に加える前に使うかを、とり終えたあとに選ぶもの。手札に置いてあり、相手からは、
        /// 手札に加えたあとと見分けられない。
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        usable: Vec<CardIdx>,
        /// 選んだサイドの位置のうち、選び終えてから、トラッシュとロストゾーンのどちらに置くかを選ぶもの。まだ
        /// サイドにあり、選び終えるまでオモテを見ない。トラッシュするぶんは続けて最後に選び、とったサイドを使うのは
        /// 選び終えたあとなので、選んでいる途中にサイドは動かず、位置はずれない。
        #[serde(default, skip_serializing_if = "Slots::is_empty")]
        placing: Slots,
    },
    /// `player` が、トラッシュすることになったサイド `card` を、ロストゾーンに置く効果も受けているので、オモテを
    /// 見て、どちらにするかを選ぶ（公式 Q&A のもくもくスモークとガメノデス「ロストブロック」）。
    DiscardOrLostZone {
        /// とるプレイヤー。
        player: PlayerId,
        /// とるサイド。まだサイドにある。
        card: CardIdx,
    },
    /// 前の版の保存データにだけある。`player` が、とるサイド `card` の「手札に加える前に使える」特性を使うかを選ぶ。
    PrizeAbility {
        /// とるプレイヤー。
        player: PlayerId,
        /// とるサイド。まだサイドにある。
        card: CardIdx,
        /// もう使ったか。使ったあともサイドに残っていれば、手札に加える。
        used: bool,
    },
    /// `player` が、ベンチの数が減ったぶん、自分のベンチポケモンを 1 匹ずつ選び、まとめてトラッシュする。
    TrimBench {
        /// 選ぶプレイヤー。
        player: PlayerId,
        /// トラッシュする数。
        count: u8,
        /// これまでに選んだポケモン。
        picked: Vec<PokemonId>,
    },
    /// `player` が、つけられる枚数を超えたぶん、`pokemon` についている「ポケモンのどうぐ」を 1 枚ずつ選び、
    /// まとめてトラッシュする。
    TrimTools {
        /// 選ぶプレイヤー。
        player: PlayerId,
        /// どうぐがついているポケモン。
        pokemon: PokemonId,
        /// トラッシュする枚数。
        count: u8,
        /// これまでに選んだどうぐ。
        picked: Vec<CardIdx>,
    },
    /// ベンチかどうぐを減らしたあとか、とったサイドを使ったあとで、きぜつの確認を続ける。
    Resume {
        /// ワザのダメージで残り HP がなくなったポケモン。
        damaged: Vec<(PokemonId, AttackKnockOut)>,
        /// 続けてきぜつしたときの、それまでにとることになったサイドの枚数。
        owed: Option<Owed>,
    },
    /// きぜつした `pokemon` と、ついているカードの行き先を変える効果のどれを先に行うかを、持ち主が選ぶ（公式 Q&A の
    /// ランクルスとロストシティ、バンギラスGX「ロストアウト」）。
    HandOrLostZone {
        /// きぜつしたポケモン。手札にもどす効果は、このポケモンのカードで選ぶ。
        pokemon: PokemonId,
        /// ロストゾーンに置く効果のカード。
        lost_by: CardIdx,
        /// ほかの効果のカード。ロストゾーンに置くもう 1 つの効果か、トラッシュされるときに手札にもどる、ついているカード。
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        others: Vec<CardIdx>,
        /// ポケモンを手札にもどす効果は、もう行ったか、働いていないか。
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        only_attached: bool,
    },
    /// 効果できぜつさせた `pokemon` のきぜつの処理を始め、トラッシュするときに、いちばん上のカードを `to` に
    /// つける（マルマイン「エネエネサンダー」）。
    AttachInstead {
        /// きぜつさせたポケモン。
        pokemon: PokemonId,
        /// つけるポケモン。
        to: PokemonId,
    },
    /// 勝敗を判定し、決まらなければ 5. 空のバトル場に次のバトルポケモンを出させる。
    Judge,
    /// 残り HP がなくなったポケモンがいれば、きぜつの処理を始める（上級ガイド p.12 の 1.）。
    /// ワザやポケモンチェックのほかで、効果を解決したあとに積む。
    Check,
}

/// サイドの位置の集まり。フレームを大きくすると、使わない対戦も遅くなるので、列では持たない。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Slots(u32);

impl Slots {
    fn bit(slot: u8) -> u32 {
        1_u32.checked_shl(u32::from(slot)).unwrap_or(0)
    }

    fn with(self, slot: u8) -> Self {
        Self(self.0 | Self::bit(slot))
    }

    fn contains(self, slot: u8) -> bool {
        self.0 & Self::bit(slot) != 0
    }

    fn is_empty(&self) -> bool {
        self.0 == 0
    }

    fn len(self) -> usize {
        usize::try_from(self.0.count_ones()).unwrap_or(usize::MAX)
    }

    /// どの位置も `prizes` 枚の中にあるか。
    fn are_within(self, prizes: usize) -> bool {
        (u32::BITS - self.0.leading_zeros())
            .try_into()
            .is_ok_and(|end: usize| end <= prizes)
    }
}

/// 使わない対戦の保存データを、前の版と同じにするため。
fn is_zero(count: &u8) -> bool {
    *count == 0
}

/// ワザのダメージを受けてきぜつしたことの記録。ダメージを受けた時点で決まる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttackKnockOut {
    /// ワザを使ったプレイヤー。
    pub(crate) user: PlayerId,
    /// バトル場で受けたか。
    pub(crate) in_active: bool,
    /// ワザを使ったポケモンの効果で、多くとるサイドの枚数。
    pub(crate) more_prizes: u8,
    /// きぜつするときもバトル場にいるなら、さらに多くとるサイドの枚数。
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) more_if_still_active: u8,
    /// ワザを使ったポケモンのカード。タグは持ち主を保存できないので、カードから引く。
    #[serde(default)]
    pub(crate) user_card: Option<CardId>,
    /// きぜつしたポケモンに、ダメージを受ける前はダメカンがのっていなかったか。
    #[serde(default)]
    pub(crate) at_full_hp: bool,
    /// ついているカードごとロストゾーンに置くなら、その効果を受けてワザを使ったポケモンのカード。きぜつの処理だけが使い、
    /// 記録には残さない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lost_by: Option<CardIdx>,
}

impl AttackKnockOut {
    /// きぜつするときに決まる、多くとるサイドの枚数を反映する。`in_active` は、今バトル場にいるか。
    fn settled(self, in_active: bool) -> Self {
        let more = if in_active {
            self.more_if_still_active
        } else {
            0
        };
        Self {
            more_prizes: self.more_prizes.saturating_add(more),
            more_if_still_active: 0,
            ..self
        }
    }
}

/// ワザのダメージを受けても、「きぜつせず、残り HP が 10 で残る」効果で残ったポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Survivor {
    pokemon: PokemonId,
    /// 残ったときの、いちばん上のカード。
    card: CardIdx,
    /// 残ったときにのっていたダメカン。
    counters: DamageCounters,
}

impl Survivor {
    /// ダメージを受けて残った、場のポケモン `card`。
    pub(crate) fn new(state: &GameState, card: CardIdx) -> Option<Self> {
        let at = state.find_pokemon(card)?;
        let (_, pokemon) = state.zones(at.player).find_pokemon(card)?;
        Some(Self {
            pokemon: pokemon.id(),
            card,
            counters: pokemon.damage_counters(),
        })
    }
}

/// きぜつしたポケモン 1 匹。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KnockedOut {
    pokemon: PokemonId,
    /// 相手がとるサイドの枚数。きぜつしたときに決まるので、きぜつしたときの効果でどうぐやエネルギーが
    /// 動いても変わらない。
    prizes: u8,
    /// トラッシュせず、手札にもどすか。`prizes` と同じく、きぜつしたときに決まる。
    to_hand: bool,
    /// 付いている基本エネルギーを、トラッシュせずに手札にもどす効果のカード。`to_hand` と同じく、きぜつしたときに
    /// 決まる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    energies_to_hand: Option<CardIdx>,
    /// トラッシュせず、ロストゾーンに置く効果のカード。`to_hand` と同じく、きぜつしたときに決まる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lost_by: Option<CardIdx>,
    /// ついているカードも、トラッシュせず、ロストゾーンに置く効果のカード（「ロストアウト」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    all_lost_by: Option<CardIdx>,
    /// `all_lost_by` の効果より先に、トラッシュされるときに手札にもどる効果を行う、ついているカード。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    returned_first: Vec<CardIdx>,
    /// 行き先を変える効果の順番のうち、決まったもの。
    #[serde(default, skip_serializing_if = "FirstMove::is_undecided")]
    first: FirstMove,
    /// サイドをとれないか。きぜつしたときの効果で多くとることも、できない。
    #[serde(default)]
    no_prizes: bool,
    /// 相手がとるサイドを、手札に加えず、トラッシュするか。`prizes` と同じく、きぜつしたときに決まる。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    prizes_discarded: bool,
    /// いちばん上のカードを、トラッシュする代わりにつける、場のポケモン。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    attach_to: Option<PokemonId>,
}

/// きぜつしたポケモンの行き先を変える効果のうち、先に行うもの。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum FirstMove {
    #[default]
    Undecided,
    /// ポケモンを手札にもどす。
    ToHand,
    /// ついているカードごとロストゾーンに置く。
    AllLost,
}

impl FirstMove {
    fn is_undecided(&self) -> bool {
        *self == FirstMove::Undecided
    }
}

/// きぜつしたポケモン `pokemon` の、相手がとるサイドの枚数を変える。きぜつしたときの効果が使う。もう処理を
/// 終えているか、サイドをとれないきぜつなら `false`。
pub(crate) fn change_prizes(
    state: &mut GameState,
    pokemon: PokemonId,
    change: PrizeChange,
) -> bool {
    let Some(ko) = pending(state, pokemon).filter(|ko| !ko.no_prizes) else {
        return false;
    };
    match change {
        PrizeChange::More(count) => ko.prizes = ko.prizes.saturating_add(count),
        PrizeChange::Fewer(count) => ko.prizes = ko.prizes.saturating_sub(count),
        PrizeChange::NoPrizes => {
            ko.prizes = 0;
            ko.no_prizes = true;
        }
    }
    true
}

/// トラッシュを待っている、きぜつした `pokemon`。
fn pending(state: &mut GameState, pokemon: PokemonId) -> Option<&mut KnockedOut> {
    let batches = state.frames_mut().filter_map(|frame| {
        if let Frame::KnockOut(KnockOutFrame::Trash { knocked_out, .. }) = frame {
            Some(knocked_out)
        } else {
            None
        }
    });
    batches.flatten().find(|ko| ko.pokemon == pokemon)
}

/// 行き先を変える効果の順番で結果が変わるのに、持ち主がまだ選んでいない、場のポケモン。
fn undecided_place(state: &GameState, knocked_out: &[KnockedOut]) -> Option<KnockOutFrame> {
    knocked_out.iter().find_map(|ko| {
        let mut sources = ko.lost_by.into_iter().chain(ko.all_lost_by);
        let lost_by = sources.next()?;
        if ko.first == FirstMove::AllLost {
            return None;
        }
        let card = field_card(state, ko.pokemon)?;
        let mut others: Vec<CardIdx> = sources.collect();
        let two_lost = !others.is_empty();
        let to_hand = ko.to_hand && ko.first.is_undecided();
        let mut has_attached = false;
        if ko.all_lost_by.is_some() {
            let attached = state.cards_attached_to(card);
            has_attached = attached
                .iter()
                .any(|card| !ko.returned_first.contains(card));
            let returns =
                |card: &CardIdx| !ko.returned_first.contains(card) && state.returns_to_hand(*card);
            // エネルギーポーチは、Uターンボードなどと同じく、どちらを先に行うかを選ぶ（類推。公式 Q&A に答えなし）。
            let has_basic = || !basic_energies_on(state, card).is_empty();
            let pouch = ko.energies_to_hand.filter(|_| has_basic());
            others.extend(pouch);
            others.extend(attached.into_iter().filter(returns));
        }
        let matters = to_hand || others.len() > usize::from(two_lost) || two_lost && has_attached;
        matters.then_some(KnockOutFrame::HandOrLostZone {
            pokemon: ko.pokemon,
            lost_by,
            others,
            only_attached: !to_hand,
        })
    })
}

/// 残り HP がなくなったポケモンがいれば、きぜつの処理を始める（上級ガイド p.12 の 1.〜2.）。
/// ワザのダメージによるきぜつは [`check_after_attack`] で始める。
pub(crate) fn check(state: &mut GameState) -> Result<(), InternalError> {
    begin(state, &[], None)
}

/// 「残り HP が 10 で残る」効果で残った `survivors` が、同じワザの効果で最大 HP が下がって残り HP がなくなって
/// いれば、残り HP が 10 になるようにダメカンを減らす（公式 Q&A のトドロクツキex「カラミティストーム」）。
/// 残ったあとにダメカンが増えたか、進化や退化をしたポケモンは、ふつうにきぜつする（公式の記述なし）。
pub(crate) fn keep_survivors(
    state: &mut GameState,
    survivors: &[Survivor],
) -> Result<(), InternalError> {
    for survivor in survivors {
        let top = field_card(state, survivor.pokemon);
        let Some(card) = top.filter(|&card| card == survivor.card) else {
            continue;
        };
        let derived = Arc::clone(state.derived());
        let Some((current, max_hp)) = current_and_max(state, &derived, card) else {
            continue;
        };
        if current > survivor.counters || !current.knocks_out(max_hp) {
            continue;
        }
        let kept = (max_hp.0 / 10).saturating_sub(1);
        let excess = DamageCounters(current.0.saturating_sub(kept));
        state.remove_damage_counters(card, excess)?;
    }
    Ok(())
}

/// ワザの最後のきぜつの確認。`damaged` は、このワザのダメージをのせて残り HP がなくなった
/// ポケモンで、ワザのダメージを受けてきぜつしたとする。
pub(crate) fn check_after_attack(
    state: &mut GameState,
    damaged: &[(PokemonId, AttackKnockOut)],
) -> Result<(), InternalError> {
    begin(state, damaged, None)
}

/// きぜつしたポケモンを見つけ、きぜつしたときの効果とトラッシュの段を積む。
/// `owed` は、続けてきぜつしたときの、それまでにとることになったサイドの枚数。
fn begin(
    state: &mut GameState,
    damaged: &[(PokemonId, AttackKnockOut)],
    owed: Option<Owed>,
) -> Result<(), InternalError> {
    let turn = state.turn().ok_or(InternalError::NotInTurn)?;
    // 継続効果の出どころが変わりうる区切りなので、働き始めた順もここで決める。
    state.update_sheltered();
    state.update_ability_order();
    // ベンチを減らすのは、きぜつの処理と、空いたバトル場に出すことより先（公式 Q&A のゼロの大空洞）。
    let trims = fit_field(state, turn.player());
    if !trims.is_empty() {
        state.push_frame(Frame::KnockOut(KnockOutFrame::Resume {
            damaged: damaged.to_vec(),
            owed,
        }));
        state.push_frames(trims.into_iter());
        return Ok(());
    }
    // 付いている先につけられないカードは、場の状態として、きぜつと同じ時点で確かめる。
    attachment::discard_unattachable_energy(state)?;
    attachment::discard_unattachable_gears(state)?;
    recover_immune(state);
    let order = next_turn_order(state)?;
    let batch = knocked_out_now(state, order)?;
    if batch.is_empty() {
        return finish(state, owed);
    }
    // 同時のきぜつは、どれも同じ場の様子で決める。
    let derived = Arc::clone(state.derived());
    // きぜつは同時なので、きぜつの出来事をすべて出してから、効果とトラッシュへの移動を行う。
    let mut knocked_out = Vec::with_capacity(batch.len());
    for (owner, card) in batch {
        let location = state.find_pokemon(card).ok_or(ZoneError::NotInPlay(card))?;
        let pokemon = state.pokemon_id(card).ok_or(ZoneError::NotInPlay(card))?;
        if let Some(pokemon) = state.pokemon_ref(card) {
            state.emit(Event::KnockedOut { pokemon, location });
        }
        let attack = damaged
            .iter()
            .find_map(|&(damaged, attack)| (damaged == pokemon).then_some(attack))
            .map(|attack| attack.settled(location.zone == Zone::Active));
        // ポケモンチェックはどちらの番にも含まないので、「前の番にきぜつしていた」に数えない（#142）。
        if turn.phase() == Phase::Turn {
            let types = derived.pokemon(card).map(|p| p.types().to_vec());
            let history = state.history_mut();
            history.record_knock_out(Some(turn), owner);
            history.record_knocked_out_pokemon(KnockOutRecord {
                turn: turn.number_nonzero(),
                owner,
                card,
                types: types.unwrap_or_default(),
                attack: attack.map(|attack| AttackKnockOut {
                    lost_by: None,
                    ..attack
                }),
            });
        }
        state.push_trigger_event(TriggerEvent::KnockedOut {
            pokemon,
            owner,
            attack,
        });
        let id = state
            .card(card)
            .map(CardInstance::id)
            .ok_or(ZoneError::UnknownCard(card))?;
        let catalog = state.catalog();
        let printed = catalog
            .pokemon(id)
            .ok_or(InternalError::NoPokemonStats(id))?
            .prizes
            .0;
        let values = derived.pokemon(card);
        let prizes = values.map_or(printed, |p| p.prizes_taken(printed, catalog, attack, owner));
        let once = values.map(|p| p.prizes_taken_once(catalog, attack, owner));
        let no_prizes = values.is_some_and(|p| p.takes_no_prizes(catalog, attack, owner));
        let to_hand = values.is_some_and(|p| p.knocked_out_to_hand(catalog, attack, owner));
        let energies_to_hand =
            values.and_then(|p| p.knocked_out_energies_to_hand(catalog, attack, owner));
        let lost_by = values.and_then(PokemonDerived::knocked_out_to_lost_zone);
        let prizes_discarded = values.is_some_and(|p| p.discards_prizes(catalog, attack, owner));
        knocked_out.push(KnockedOut {
            pokemon,
            prizes: change_once(state, owner, once.unwrap_or_default(), prizes),
            to_hand,
            energies_to_hand,
            lost_by,
            all_lost_by: attack.and_then(|attack| attack.lost_by),
            returned_first: Vec::new(),
            first: FirstMove::default(),
            no_prizes,
            prizes_discarded,
            attach_to: None,
        });
    }
    state.push_frame(Frame::KnockOut(KnockOutFrame::Trash {
        knocked_out,
        owed: owed.unwrap_or_default(),
    }));
    // 2. きぜつしたときの効果は、トラッシュの直前に行う。順番は番を行っているプレイヤーが
    // 決める（上級ガイド p.12、52）。
    trigger::queue(state, TriggerTiming::OnKnockOut);
    Ok(())
}

/// 場のポケモンとどうぐの数を、今の上限に合わせる。減らすものがあれば、選ぶ段を返す。どうぐは、ベンチを
/// 減らし終えてから見る。
pub(crate) fn fit_field(state: &mut GameState, current: PlayerId) -> Vec<Frame> {
    let trims = fit_bench(state, current);
    if trims.is_empty() {
        fit_tools(state, current)
    } else {
        trims
    }
}

/// ベンチの枠の数を、今働いている効果に合わせる。今のポケモンのほうが多いプレイヤーについては、トラッシュする
/// ポケモンを選ぶ段を返す。スタジアムで変わっていたなら、その持ち主から選ぶ。ほかは、番を行っている `current`
/// から選ぶ（ガイドに記述なし）。
pub(crate) fn fit_bench(state: &mut GameState, current: PlayerId) -> Vec<Frame> {
    let derived = state.derived();
    let capacities = PlayerId::ALL.map(|player| derived.bench_capacity(player));
    if let Some(owner) = derived.bench_stadium_owner() {
        for player in PlayerId::ALL {
            if state.zones(player).trims_first() != (player == owner) {
                state.zones_mut(player).set_trims_first(player == owner);
            }
        }
    }
    let mut trims = Vec::new();
    for (player, capacity) in PlayerId::ALL.into_iter().zip(capacities) {
        let zones = state.zones(player);
        let over = zones.bench().len().saturating_sub(usize::from(capacity));
        if over > 0 {
            let first = zones.trims_first();
            let count = u8::try_from(over).unwrap_or(u8::MAX);
            trims.push((
                !first,
                player != current,
                KnockOutFrame::TrimBench {
                    player,
                    count,
                    picked: Vec::new(),
                },
            ));
        } else if zones.bench_capacity() != capacity {
            state.zones_mut(player).set_bench_capacity(capacity);
        }
    }
    trims.sort_by_key(|&(first, current, _)| (first, current));
    let frames = trims.into_iter();
    frames.map(|(_, _, frame)| Frame::KnockOut(frame)).collect()
}

/// つけられる枚数より多くの「ポケモンのどうぐ」がついているポケモンについて、トラッシュするどうぐを選ぶ段。番を
/// 行っている `current` のポケモンから、場の並びの順（ガイドに記述なし）。
fn fit_tools(state: &GameState, current: PlayerId) -> Vec<Frame> {
    let mut trims = Vec::new();
    for player in [current, current.opponent()] {
        for pokemon in state.zones(player).field() {
            // ほとんどのポケモンには 1 枚以下しかついていない。
            if pokemon.tools().len() < 2 {
                continue;
            }
            let values = state.derived().pokemon(pokemon.card());
            let capacity = values.map_or(0, PokemonDerived::tool_capacity);
            let over = pokemon.tools().len().saturating_sub(capacity);
            if over > 0 {
                trims.push(Frame::KnockOut(KnockOutFrame::TrimTools {
                    player,
                    pokemon: pokemon.id(),
                    count: u8::try_from(over).unwrap_or(u8::MAX),
                    picked: Vec::new(),
                }));
            }
        }
    }
    trims
}

/// 「受けている特殊状態は、すべて回復する」効果を受けているバトルポケモンの、その特殊状態を回復する。
fn recover_immune(state: &mut GameState) {
    let mut recovered = Vec::new();
    for player in PlayerId::ALL {
        let Some(active) = state.zones(player).active() else {
            continue;
        };
        if active.conditions().is_empty() {
            continue;
        }
        let Some(derived) = state.derived().pokemon(active.card()) else {
            continue;
        };
        let conditions = active.conditions().iter();
        let recovers = conditions.filter(|&condition| derived.recovers_from(condition));
        recovered.extend(recovers.map(|condition| (active.card(), condition)));
    }
    for (card, condition) in recovered {
        state.recover_condition(card, condition);
    }
}

/// サイドをとる段と勝敗の判定の段を積む。`owed` が `None` ならきぜつしたポケモンはいない。
fn finish(state: &mut GameState, owed: Option<Owed>) -> Result<(), InternalError> {
    let Some(owed) = owed else {
        // 効果でバトルポケモンが場を離れたときも、勝敗を判定し、空いたバトル場を埋める。
        if PlayerId::ALL
            .into_iter()
            .any(|player| state.zones(player).active().is_none())
        {
            state.push_frames(std::iter::once(Frame::KnockOut(KnockOutFrame::Judge)));
        }
        return Ok(());
    };
    let mut frames = Vec::with_capacity(3);
    for player in prize_order(state)? {
        let remaining = u8::try_from(state.zones(player).prizes().len()).unwrap_or(u8::MAX);
        // サイドの残りより多くはとれない。
        let (kept, discarded) = owed.get(player);
        let count = kept.saturating_add(discarded).min(remaining);
        if count > 0 {
            frames.push(Frame::KnockOut(KnockOutFrame::TakePrizes {
                player,
                count,
                taken: 0,
                discarded: count.saturating_sub(kept),
                usable: Vec::new(),
                placing: Slots::default(),
            }));
        }
    }
    frames.push(Frame::KnockOut(KnockOutFrame::Judge));
    state.push_frames(frames.into_iter());
    Ok(())
}

/// 空のバトル場に、ベンチから次のバトルポケモンを出させる。両者とも空なら、次の番を行うプレイヤーから
/// 出す（上級ガイド p.12 の 4.）。ベンチも空のプレイヤーは出さず、勝敗の判定に任せる。
pub(crate) fn fill_empty_active(state: &mut GameState) -> Result<(), InternalError> {
    let order = next_turn_order(state)?;
    // 続けてきぜつしたときは、まだ選んでいない側の判断が残っているので、重ねて積まない。
    let pending = |player: PlayerId| {
        state.has_frame(|frame| *frame == Frame::Turn(TurnFrame::KnockedOutNewActive { player }))
    };
    let frames: Vec<Frame> = order
        .into_iter()
        .filter(|&player| {
            let zones = state.zones(player);
            zones.active().is_none() && !zones.bench().is_empty() && !pending(player)
        })
        .map(|player| Frame::Turn(TurnFrame::KnockedOutNewActive { player }))
        .collect();
    state.push_frames(frames.into_iter());
    Ok(())
}

/// 残り HP がなくなった場のポケモンがいるか。
pub(crate) fn any_knocked_out(state: &GameState) -> Result<bool, InternalError> {
    let order = next_turn_order(state)?;
    Ok(!knocked_out_now(state, order)?.is_empty())
}

/// 3. きぜつしたポケモンを同時にトラッシュし、相手がとるサイドの枚数を `owed` に足す。
///
/// とられる枚数と置き換える効果は、きぜつしたときに決めてある。サイドをとれなくする効果だけは、2. のあとに
/// 働き始めても数える。2. の効果で場を離れたポケモンは、
/// トラッシュせず、サイドもとられない（ガイドに記述なし）。
fn trash(
    state: &mut GameState,
    knocked_out: &[KnockedOut],
    owed: &mut Owed,
) -> Result<(), InternalError> {
    let mut moves = Vec::with_capacity(knocked_out.len());
    for ko in knocked_out {
        let Some(card) = field_card(state, ko.pokemon) else {
            continue;
        };
        // 持ち主は保存した値ではなくカードから引く。
        let owner = state
            .card(card)
            .ok_or(ZoneError::UnknownCard(card))?
            .owner();
        // 2. の効果で手札が 5 枚になっても、サイドをとれない（公式 Q&A の「まやかし」と希望のアミュレット）。
        // ワザの記録はもう無いので、どんなきぜつにも働く効果だけを見直す。
        let values = state.derived().pokemon(card);
        let no_prizes = values.is_some_and(|p| p.takes_no_prizes(state.catalog(), None, owner));
        if !no_prizes {
            owed.add(owner.opponent(), ko.prizes, ko.prizes_discarded);
        }
        moves.push((owner, card, ko));
    }
    let attached = moves
        .iter()
        .filter_map(|&(_, card, ko)| Some((card, ko.attach_to?)));
    let attached: Vec<_> = attached.collect();
    for (owner, card, ko) in moves {
        let from = state.find_pokemon(card).ok_or(ZoneError::NotInPlay(card))?;
        if ko.energies_to_hand.is_some() {
            return_basic_energies(state, card)?;
        }
        if ko.all_lost_by.is_some() {
            state.lose_attached(card, &ko.returned_first)?;
        }
        if ko.to_hand {
            state.return_pokemon_to_hand(card)?;
        } else if ko.lost_by.or(ko.all_lost_by).is_some() {
            state.lose_pokemon(card)?;
        } else {
            state.move_card(card, from, Location::new(owner, Zone::Discard))?;
        }
    }
    for (card, to) in attached {
        if let Some(to) = field_card(state, to)
            && let Some(owner) = state.card(card).map(CardInstance::owner)
        {
            state.attach_energy(card, Location::new(owner, Zone::Discard), to)?;
        }
    }
    Ok(())
}

/// 場のポケモン `pokemon`（いちばん上のカード）についている基本エネルギー。
fn basic_energies_on(state: &GameState, pokemon: CardIdx) -> Vec<CardIdx> {
    let zones = PlayerId::ALL.map(|player| state.zones(player).find_pokemon(pokemon));
    let attached = zones.into_iter().flatten();
    let is_basic = |&energy: &CardIdx| {
        let id = state.card(energy).map(CardInstance::id);
        let kind = id.and_then(|id| state.catalog().kind(id));
        matches!(kind, Some(CardKind::BasicEnergy { .. }))
    };
    let energies = attached.flat_map(|(_, pokemon)| pokemon.energies());
    energies.copied().filter(is_basic).collect()
}

/// 場のポケモン `pokemon`（いちばん上のカード）についている基本エネルギーを、持ち主の手札にもどす。
fn return_basic_energies(state: &mut GameState, pokemon: CardIdx) -> Result<(), ZoneError> {
    for energy in basic_energies_on(state, pokemon) {
        state.detach_energy(energy, Pile::Hand)?;
    }
    Ok(())
}

/// `owner` のポケモンのきぜつに、対戦中に 1 回だけ働く `effects`（効果を持つカードと、増減する枚数）を使い、
/// とられるサイドの枚数 `prizes` を変える。もう 0 枚でも、働いたことになる（公式 Q&A のメガゲンガーex
/// 「かげかくし」とレガシーエネルギー）。
fn change_once(
    state: &mut GameState,
    owner: PlayerId,
    effects: Vec<(CardIdx, i8)>,
    mut prizes: u8,
) -> u8 {
    for (card, amount) in effects {
        let Some(id) = state.card(card).map(CardInstance::id) else {
            continue;
        };
        let name = state.catalog().name_id(id);
        let used = state.history().once_per_game(owner).iter();
        if used
            .copied()
            .any(|used| state.catalog().name_id(used) == name)
        {
            continue;
        }
        state.history_mut().record_once_per_game(owner, id);
        prizes = prizes.saturating_add_signed(amount);
    }
    prizes
}

/// `first` の、続けて `then` のプレイヤーが、自分のサイドをその枚数とる段を積む。どちらもとったあとで勝敗を
/// 判定する。枚数は、残りの枚数以下。
///
/// サイドをとっている途中の効果なら、その段でとる枚数を増やす。勝敗と空いたバトル場は、それをとり終えてから見る。
pub(crate) fn take_prizes(
    state: &mut GameState,
    first: (PlayerId, u8),
    then: Option<(PlayerId, u8)>,
) {
    let takers = then.into_iter().chain([first]);
    let left: Vec<(PlayerId, u8)> = takers
        .filter(|&(player, count)| !take_more(state, player, count))
        .collect();
    if left.is_empty() {
        return;
    }
    state.push_frame(Frame::KnockOut(KnockOutFrame::Judge));
    for (player, count) in left {
        state.push_frame(Frame::KnockOut(KnockOutFrame::TakePrizes {
            player,
            count,
            taken: 0,
            discarded: 0,
            usable: Vec::new(),
            placing: Slots::default(),
        }));
    }
}

/// `player` がサイドをとっている途中なら、とる枚数を、残りの枚数まで `more` 枚増やして `true`。増えたぶんは、
/// きぜつでとるサイドではないので、トラッシュしない。
fn take_more(state: &mut GameState, player: PlayerId, more: u8) -> bool {
    let remaining = u8::try_from(state.zones(player).prizes().len()).unwrap_or(u8::MAX);
    let mut taking = state.frames_mut().filter_map(|frame| {
        if let Frame::KnockOut(KnockOutFrame::TakePrizes {
            player: taker,
            count,
            taken,
            discarded,
            ..
        }) = frame
            && *taker == player
        {
            if taken == count {
                *discarded = 0;
            }
            Some((count, *taken))
        } else {
            None
        }
    });
    let Some((count, taken)) = taking.next() else {
        return false;
    };
    let most = taken.saturating_add(remaining);
    *count = count.saturating_add(more).min(most);
    true
}

/// 残り HP のある場のポケモン `target` が、ダメカンを `counters` 個のせるときぜつするか。
pub(crate) fn is_lethal(
    state: &GameState,
    derived: &Derived,
    target: CardIdx,
    counters: DamageCounters,
) -> bool {
    current_and_max(state, derived, target).is_some_and(|(current, max_hp)| {
        !current.knocks_out(max_hp) && current.saturating_add(counters).knocks_out(max_hp)
    })
}

/// HP がまんたんの `target` を、残り HP 10 で残して、そのあとトラッシュするどうぐ。
pub(crate) fn survival_tool(
    state: &GameState,
    derived: &Derived,
    target: CardIdx,
) -> Option<CardIdx> {
    let survives = derived.pokemon(target)?.has_survival_tool();
    let (current, _) = current_and_max(state, derived, target)?;
    if !survives || current != DamageCounters::default() {
        return None;
    }
    let at = state.find_pokemon(target)?;
    let (_, pokemon) = state.zones(at.player).find_pokemon(target)?;
    let saves = |tool: &&CardIdx| {
        let passives = state
            .card(**tool)
            .map_or(&[][..], |tool| state.catalog().trainer_passives(tool.id()));
        let mut passives = passives.iter();
        passives.any(|passive| passive.effect == ContinuousEffect::SurviveAttackThenDiscard)
    };
    pokemon.tools().iter().find(saves).copied()
}

/// 場のポケモン `target` に `counters` 個のせるとき、残り HP が 10 になるところまでに減らした数。
/// 最大 HP が 10 以下なら、のせない。
pub(crate) fn counters_to_survive(
    state: &GameState,
    derived: &Derived,
    target: CardIdx,
    counters: DamageCounters,
) -> DamageCounters {
    let Some((current, max_hp)) = current_and_max(state, derived, target) else {
        return counters;
    };
    let limit = DamageCounters(max_hp.0 / 10).0.saturating_sub(1);
    DamageCounters(limit.saturating_sub(current.0).min(counters.0))
}

/// 場のポケモン `target` にのっているダメカンと、最大 HP。
fn current_and_max(
    state: &GameState,
    derived: &Derived,
    target: CardIdx,
) -> Option<(DamageCounters, Hp)> {
    let at = state.find_pokemon(target)?;
    let (_, pokemon) = state.zones(at.player).find_pokemon(target)?;
    let max_hp = derived.pokemon(target)?.max_hp()?;
    Some((pokemon.damage_counters(), max_hp))
}

/// ワザのダメージで場のポケモン `target`（いちばん上のカード）にのせるダメカンの数。
/// 「きぜつせず、残り HP が 10 で残る」効果を受けていれば、残り HP が 10 になるところまでに減らす
/// （docs/design-effects.md 5 章）。`derived` は、ダメカンをのせる前の派生値。
///
/// 同じ効果が 2 つ以上働いても結果は同じなので、順番は決めない。
pub(crate) fn attack_damage_counters(
    state: &GameState,
    derived: &Derived,
    target: CardIdx,
    counters: DamageCounters,
) -> Result<DamageCounters, InternalError> {
    let user = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let location = state
        .find_pokemon(target)
        .ok_or(ZoneError::NotInPlay(target))?;
    let current = state
        .zones(location.player)
        .find_pokemon(target)
        .ok_or(ZoneError::NotInPlay(target))?
        .1
        .damage_counters();
    let Some(pokemon) = derived.pokemon(target) else {
        return Ok(counters);
    };
    let Some(max_hp) = pokemon.max_hp() else {
        return Ok(counters);
    };
    let full_hp = current == DamageCounters::default();
    if !current.saturating_add(counters).knocks_out(max_hp)
        || !pokemon.survives_attack(user, location.player, full_hp)
    {
        return Ok(counters);
    }
    Ok(counters_to_survive(state, derived, target, counters))
}

/// 番号が `pokemon` の場のポケモンの、いちばん上のカード。
fn field_card(state: &GameState, pokemon: PokemonId) -> Option<CardIdx> {
    PlayerId::ALL.into_iter().find_map(|player| {
        state
            .zones(player)
            .field()
            .find(|on_field| on_field.id() == pokemon)
            .map(FieldPokemon::card)
    })
}

/// プレイヤーごとの、とることになったサイドの枚数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Owed {
    p0: u8,
    p1: u8,
    /// 手札に加えず、トラッシュするぶん。`p0` と `p1` には含まない。
    #[serde(default, skip_serializing_if = "nothing_discarded")]
    discarded: [u8; 2],
}

fn nothing_discarded(discarded: &[u8; 2]) -> bool {
    *discarded == [0; 2]
}

impl Owed {
    /// 手札に加える枚数と、トラッシュする枚数。
    fn get(self, player: PlayerId) -> (u8, u8) {
        match player {
            PlayerId::P0 => (self.p0, self.discarded[0]),
            PlayerId::P1 => (self.p1, self.discarded[1]),
        }
    }

    fn add(&mut self, player: PlayerId, count: u8, discarded: bool) {
        let owed = match (player, discarded) {
            (PlayerId::P0, false) => &mut self.p0,
            (PlayerId::P1, false) => &mut self.p1,
            (PlayerId::P0, true) => &mut self.discarded[0],
            (PlayerId::P1, true) => &mut self.discarded[1],
        };
        *owed = owed.saturating_add(count);
    }
}

/// 次の番を行うプレイヤー、その相手の順。きぜつの処理は番の中か、番を終えたあとのポケモンチェックで行う。
/// もう 1 回番を行うなら、次も今の手番のプレイヤー（公式 Q&A のディアルガGX「タイムレスGX」とアローラ
/// サンドパン）。
fn next_turn_order(state: &GameState) -> Result<[PlayerId; 2], InternalError> {
    let turn = state.turn().ok_or(InternalError::NotInTurn)?;
    let now = turn.player();
    let next = if turn.has_extra_turn() {
        now
    } else {
        now.opponent()
    };
    Ok([next, next.opponent()])
}

/// 同時にきぜつしたときに、サイドをとるプレイヤーの順。
///
/// 公式では、次の番を行うプレイヤー、相手の順にとる（docs/design-decisions.md 11.2 の 4.）。
/// 互換モードでは、C++ 版と同じく、どちらの番でも後攻、先攻の順にとる（docs/design.md 7 章
/// 「同時のきぜつのサイド」）。
fn prize_order(state: &GameState) -> Result<[PlayerId; 2], InternalError> {
    match state.config().rules {
        RuleSet::Official => next_turn_order(state),
        RuleSet::CabtCompatible => {
            let second = state
                .turn()
                .ok_or(InternalError::NotInTurn)?
                .first_player()
                .opponent();
            Ok([second, second.opponent()])
        }
    }
}

/// 残り HP がなくなったか、効果できぜつさせられた場のポケモンの、持ち主といちばん上のカード。
/// `order` のプレイヤーの順に、バトル場、ベンチの順で並べる。
fn knocked_out_now(
    state: &GameState,
    order: [PlayerId; 2],
) -> Result<Vec<(PlayerId, CardIdx)>, InternalError> {
    let mut knocked_out = Vec::new();
    let derived = state.derived();
    // 最大 HP は継続効果を反映した値で比べる。効果で 0 になれば、ダメカンが無くてもきぜつする。
    for player in order {
        for pokemon in state.zones(player).field() {
            let card = pokemon.card();
            if pokemon.is_knocked_out_by_effect() {
                knocked_out.push((player, card));
                continue;
            }
            let Some(max_hp) = derived.pokemon(card).and_then(PokemonDerived::max_hp) else {
                // 定義が無ければ最大 HP が分からない。ダメカンが無ければきぜつしていないとみなし、
                // ワザの定義を持たない場面（進化だけのテストなど）でも確かめられるようにする。
                if pokemon.damage_counters() == DamageCounters::default() {
                    continue;
                }
                let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
                return Err(InternalError::NoPokemonStats(id));
            };
            if pokemon.damage_counters().knocks_out(max_hp) {
                knocked_out.push((player, card));
            }
        }
    }
    Ok(knocked_out)
}

impl KnockOutFrame {
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match *self {
            KnockOutFrame::TakePrizes {
                player,
                count,
                taken,
                ref usable,
                ..
            } if taken == count => ask_taken(state, player, usable),
            KnockOutFrame::TakePrizes {
                player,
                count,
                taken,
                placing,
                ..
            } => {
                let picks = Picks::exactly(count).with_picked(taken)?;
                let choices = picks.choices(prize_slots(state, player, placing))?;
                PendingDecision::new(player, DecisionKind::TakePrize { count }, choices, picks)
            }
            KnockOutFrame::DiscardOrLostZone { player, card } => {
                let kind = DecisionKind::EffectChoice {
                    source: card,
                    prompt: EffectPrompt::Option { count: 2 },
                };
                let choices = [DISCARD_IT, LOSE_IT].map(Choice::Option).to_vec();
                PendingDecision::new(player, kind, choices, Picks::ONE)
            }
            KnockOutFrame::PrizeAbility { used: true, .. } => None,
            KnockOutFrame::PrizeAbility {
                player,
                card,
                used: false,
            } => ask_taken(state, player, &[card]),
            KnockOutFrame::TrimBench {
                player,
                count,
                ref picked,
            } => {
                let taken = u8::try_from(picked.len()).unwrap_or(u8::MAX);
                let picks = Picks::exactly(count).with_picked(taken)?;
                let bench = state.zones(player).bench().iter();
                let left = bench.filter(|pokemon| !picked.contains(&pokemon.id()));
                let choices = left.map(|pokemon| Choice::Card(pokemon.card())).collect();
                let choices = picks.choices(choices)?;
                PendingDecision::new(player, DecisionKind::TrimBench { count }, choices, picks)
            }
            KnockOutFrame::TrimTools {
                player,
                pokemon,
                count,
                ref picked,
            } => {
                let taken = u8::try_from(picked.len()).unwrap_or(u8::MAX);
                let picks = Picks::exactly(count).with_picked(taken)?;
                let tools = attached_tools(state, player, pokemon).iter();
                let left = tools.filter(|tool| !picked.contains(tool));
                let choices = picks.choices(left.copied().map(Choice::Card).collect())?;
                PendingDecision::new(player, DecisionKind::TrimTools { count }, choices, picks)
            }
            KnockOutFrame::HandOrLostZone {
                pokemon,
                lost_by,
                ref others,
                only_attached,
            } => {
                let card = field_card(state, pokemon)?;
                let owner = state.card(card)?.owner();
                let kind = DecisionKind::TriggerOrder {
                    timing: TriggerTiming::OnKnockOut,
                };
                let to_hand = (!only_attached).then_some(card);
                let sources = to_hand.into_iter().chain([lost_by]);
                let sources = sources.chain(others.iter().copied());
                let choices = sources.map(Choice::Card).collect();
                PendingDecision::new(owner, kind, choices, Picks::ONE)
            }
            KnockOutFrame::Trash { .. }
            | KnockOutFrame::Resume { .. }
            | KnockOutFrame::Judge
            | KnockOutFrame::AttachInstead { .. }
            | KnockOutFrame::Check => None,
        }
    }

    /// 選んだサイドか、きぜつしたポケモンの行き先。
    pub(crate) fn choice_purpose(&self, state: &GameState) -> Option<ChoicePurpose> {
        match *self {
            KnockOutFrame::TakePrizes { count, taken, .. } if taken == count => None,
            KnockOutFrame::TakePrizes {
                player,
                count,
                taken,
                discarded,
                ..
            } => Some(ChoicePurpose::only(
                if is_discarded(count, taken, discarded) {
                    Purpose::Discard
                } else if state.derived().loses_prizes(player) {
                    Purpose::ToLostZone
                } else {
                    Purpose::ToHand
                },
            )),
            // `decision` の選択肢と同じ並び。
            KnockOutFrame::HandOrLostZone {
                pokemon,
                ref others,
                only_attached,
                ..
            } => {
                let attached = field_card(state, pokemon)
                    .map_or_else(Vec::new, |card| state.cards_attached_to(card));
                let to_hand = (!only_attached).then_some(Purpose::ToHand);
                let others = others.iter().map(|other| {
                    if attached.contains(other) {
                        Purpose::ToHand
                    } else {
                        Purpose::ToLostZone
                    }
                });
                let purposes = to_hand.into_iter().chain([Purpose::ToLostZone]);
                Some(ChoicePurpose::by_choice_of(
                    purposes.chain(others).collect(),
                ))
            }
            KnockOutFrame::DiscardOrLostZone { .. } => Some(ChoicePurpose::by_choice_of(vec![
                Purpose::Discard,
                Purpose::ToLostZone,
            ])),
            KnockOutFrame::Trash { .. }
            | KnockOutFrame::PrizeAbility { .. }
            | KnockOutFrame::TrimBench { .. }
            | KnockOutFrame::TrimTools { .. }
            | KnockOutFrame::Resume { .. }
            | KnockOutFrame::Judge
            | KnockOutFrame::AttachInstead { .. }
            | KnockOutFrame::Check => None,
        }
    }

    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self {
            KnockOutFrame::Trash {
                knocked_out,
                mut owed,
            } => {
                if let Some(choice) = undecided_place(state, &knocked_out) {
                    let trash = KnockOutFrame::Trash { knocked_out, owed };
                    state.push_frame(Frame::KnockOut(trash));
                    state.push_frame(Frame::KnockOut(choice));
                    return Ok(Progress::Running);
                }
                trash(state, &knocked_out, &mut owed)?;
                // 最大 HP を増やす特性の持ち主がトラッシュされたり、2. の効果でダメカンがのったりして、
                // ほかのポケモンの残り HP がなくなることがある。それもきぜつの処理をし、サイドと勝敗は
                // まとめて扱う（ガイドに記述なし）。
                begin(state, &[], Some(owed))?;
            }
            KnockOutFrame::TakePrizes { count, taken, .. } => {
                // 選び終え、使えるカードも無くて判断が自動で終わった。サイドが尽きて終わったのなら、とる枚数を
                // サイドの残りまでにしたことと食い違っている。
                if taken != count {
                    return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
                }
            }
            KnockOutFrame::PrizeAbility { player, card, .. } => {
                put_taken_prize(state, player, card)?;
            }
            KnockOutFrame::Judge => {
                // 勝敗は、サイドをとったあと、次のバトルポケモンを出す前に判定する
                // （docs/design-effects.md 7.2、7.3）。
                if let Some(progress) = conclude(state, None)? {
                    return Ok(progress);
                }
                fill_empty_active(state)?;
            }
            // 場を離れていれば、選ばない。
            KnockOutFrame::HandOrLostZone { .. } | KnockOutFrame::DiscardOrLostZone { .. } => {}
            KnockOutFrame::Check => check(state)?,
            KnockOutFrame::AttachInstead { pokemon, to } => {
                begin(state, &[], None)?;
                if let Some(ko) = pending(state, pokemon) {
                    // 手札にもどす効果などより、つけるこの効果が先に決まっている。
                    ko.to_hand = false;
                    ko.lost_by = None;
                    ko.all_lost_by = None;
                    ko.attach_to = Some(to);
                }
            }
            KnockOutFrame::Resume { damaged, owed } => begin(state, &damaged, owed)?,
            KnockOutFrame::TrimTools {
                pokemon, picked, ..
            } => {
                if let Some(card) = field_card(state, pokemon) {
                    for tool in picked {
                        state.discard_tool(card, tool)?;
                    }
                }
            }
            // 選び終えて判断が自動で終わった。
            KnockOutFrame::TrimBench { player, picked, .. } => {
                for pokemon in picked {
                    if let Some(card) = field_card(state, pokemon) {
                        let from = state.find_pokemon(card).ok_or(ZoneError::NotInPlay(card))?;
                        state.move_card(card, from, Location::new(player, Zone::Discard))?;
                    }
                }
            }
        }
        Ok(Progress::Running)
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        if let KnockOutFrame::TrimBench {
            player,
            count,
            mut picked,
        } = self
        {
            let Choice::Card(card) = choice else {
                return Err(InternalError::UnexpectedChoice(choice));
            };
            picked.push(state.pokemon_id(card).ok_or(ZoneError::NotInPlay(card))?);
            state.push_frame(Frame::KnockOut(KnockOutFrame::TrimBench {
                player,
                count,
                picked,
            }));
            return Ok(());
        }
        if let KnockOutFrame::TrimTools {
            player,
            pokemon,
            count,
            mut picked,
        } = self
        {
            let Choice::Card(card) = choice else {
                return Err(InternalError::UnexpectedChoice(choice));
            };
            picked.push(card);
            state.push_frame(Frame::KnockOut(KnockOutFrame::TrimTools {
                player,
                pokemon,
                count,
                picked,
            }));
            return Ok(());
        }
        if let KnockOutFrame::HandOrLostZone { pokemon, .. } = self {
            let Choice::Card(first) = choice else {
                return Err(InternalError::UnexpectedChoice(choice));
            };
            let top = field_card(state, pokemon);
            if let Some(ko) = pending(state, pokemon) {
                if top == Some(first) {
                    ko.lost_by = None;
                    ko.first = FirstMove::ToHand;
                } else if ko.lost_by == Some(first) {
                    ko.to_hand = false;
                    ko.all_lost_by = None;
                } else if ko.all_lost_by == Some(first) {
                    ko.lost_by = None;
                    ko.energies_to_hand = None;
                    if ko.first == FirstMove::ToHand {
                        // ポケモンは手札にもどすので、ついているカードだけを置く（公式 Q&A のスプラッシュ
                        // エネルギーと「ロストアウト」）。
                        let returned = ko.returned_first.clone();
                        if let Some(top) = top {
                            state.lose_attached(top, &returned)?;
                        }
                    } else {
                        ko.to_hand = false;
                        ko.first = FirstMove::AllLost;
                    }
                } else if ko.energies_to_hand == Some(first) {
                    ko.energies_to_hand = None;
                    if let Some(top) = top {
                        return_basic_energies(state, top)?;
                    }
                } else {
                    ko.returned_first.push(first);
                }
            }
            return Ok(());
        }
        if let KnockOutFrame::PrizeAbility { player, card, .. } = self {
            put_taken_prize(state, player, card)?;
            if choice == Choice::Done {
                return Ok(());
            }
            check_before_judging(state);
            return play::use_prize(state, player, choice);
        }
        if let KnockOutFrame::DiscardOrLostZone { player, card } = self {
            let to = if choice == Choice::Option(LOSE_IT) {
                Zone::LostZone
            } else {
                Zone::Discard
            };
            return move_prize(state, player, card, to);
        }
        let KnockOutFrame::TakePrizes {
            player,
            count,
            taken,
            discarded,
            mut usable,
            mut placing,
        } = self
        else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        if taken == count {
            if choice == Choice::Done {
                return Ok(());
            }
            // 残りを使うかは、この効果を終えてから聞く（公式 Q&A のドリームボール 2 枚）。
            let used = used_prize(choice);
            usable.retain(|&card| Some(card) != used);
            state.push_frame(Frame::KnockOut(KnockOutFrame::TakePrizes {
                player,
                count,
                taken,
                discarded,
                usable,
                placing,
            }));
            check_before_judging(state);
            return play::use_prize(state, player, choice);
        }
        let Choice::PrizeSlot(slot) = choice else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        let card = *state
            .zones(player)
            .prizes()
            .get(usize::from(slot))
            .ok_or(InternalError::UnexpectedChoice(choice))?;
        // ポケモンチェックは、どちらの番にも含まない。
        if let Some(turn) = state.turn().filter(|turn| turn.phase() == Phase::Turn) {
            state.history_mut().record_prize(turn, player);
        }
        let discards = is_discarded(count, taken, discarded);
        if !discards && play::has_use_as_prize(state, player, card) {
            usable.push(card);
        }
        // 判断はとった枚数が count に届く前にだけ出すので、あふれない。
        let taken = taken.saturating_add(1);
        let asks_place = discards && state.derived().loses_prizes(player);
        if asks_place {
            placing = placing.with(slot);
        }
        let to_place = if taken == count {
            std::mem::take(&mut placing)
        } else {
            Slots::default()
        };
        state.push_frame(Frame::KnockOut(KnockOutFrame::TakePrizes {
            player,
            count,
            taken,
            discarded,
            usable,
            placing,
        }));
        if asks_place {
            return ask_places(state, player, to_place);
        }
        if discards {
            return move_prize(state, player, card, Zone::Discard);
        }
        put_taken_prize(state, player, card)
    }

    /// 相手がとったサイドを使うかを選んでいることを忘れ、手札に加え終えたことにする。忘れたら `true`。
    pub(crate) fn forget_usable_prizes(&mut self, taker: PlayerId) -> bool {
        if let KnockOutFrame::TakePrizes { player, usable, .. } = self
            && *player == taker
        {
            let forgot = !usable.is_empty();
            usable.clear();
            forgot
        } else {
            false
        }
    }

    /// とる枚数をとり終え、使うかを聞くサイドも残っていないか。
    pub(crate) fn has_taken_all(&self) -> bool {
        matches!(self, KnockOutFrame::TakePrizes { count, taken, usable, .. }
            if taken == count && usable.is_empty())
    }

    /// `me` に見えないカードについて、相手が選んでいるか。
    pub(crate) fn hides_choice_from(&self, me: PlayerId) -> bool {
        match *self {
            KnockOutFrame::PrizeAbility {
                player,
                used: false,
                ..
            }
            | KnockOutFrame::DiscardOrLostZone { player, .. } => player != me,
            KnockOutFrame::Trash { .. }
            | KnockOutFrame::TakePrizes { .. }
            | KnockOutFrame::PrizeAbility { .. }
            | KnockOutFrame::TrimBench { .. }
            | KnockOutFrame::TrimTools { .. }
            | KnockOutFrame::Resume { .. }
            | KnockOutFrame::HandOrLostZone { .. }
            | KnockOutFrame::Judge
            | KnockOutFrame::AttachInstead { .. }
            | KnockOutFrame::Check => false,
        }
    }

    /// 盤面と食い違っていないか。とった枚数がとる枚数を超えず、残りをとれるだけのサイドがある。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        match *self {
            KnockOutFrame::TakePrizes {
                player,
                count,
                taken,
                ref usable,
                placing,
                ..
            } => {
                let prizes = state.zones(player).prizes().len();
                let own =
                    |&card: &CardIdx| state.card(card).is_some_and(|card| card.owner() == player);
                taken <= count
                    && usize::from(count - taken) + placing.len() <= prizes
                    && placing.len() <= usize::from(taken)
                    && (taken < count || placing.is_empty())
                    && placing.are_within(prizes)
                    && usable.iter().all(own)
            }
            KnockOutFrame::DiscardOrLostZone { player, card } => {
                state.zones(player).prizes().contains(&card)
            }
            KnockOutFrame::PrizeAbility { player, card, used } => {
                used || state.zones(player).prizes().contains(&card)
            }
            // 2. の効果で場を離れたポケモンは一覧に残るので、場にいるかは見ない。
            KnockOutFrame::Trash {
                ref knocked_out, ..
            } => {
                !knocked_out.is_empty()
                    && knocked_out.iter().enumerate().all(|(i, ko)| {
                        knocked_out
                            .get(..i)
                            .is_some_and(|before| before.iter().all(|b| b.pokemon != ko.pokemon))
                    })
            }
            // 選んだポケモンは、選び終えるまでベンチにいる。
            KnockOutFrame::TrimBench {
                player, ref picked, ..
            } => {
                let bench = state.zones(player).bench();
                let mut picked = picked.iter();
                picked.all(|&id| bench.iter().any(|pokemon| pokemon.id() == id))
            }
            KnockOutFrame::TrimTools {
                player,
                pokemon,
                ref picked,
                ..
            } => {
                let tools = attached_tools(state, player, pokemon);
                picked.iter().all(|tool| tools.contains(tool))
            }
            KnockOutFrame::HandOrLostZone { pokemon, .. } => field_card(state, pokemon).is_some(),
            KnockOutFrame::Resume { .. }
            | KnockOutFrame::AttachInstead { .. }
            | KnockOutFrame::Judge
            | KnockOutFrame::Check => true,
        }
    }
}

/// とったサイド `cards` を、手札に加える前に使うかを聞く。使えるものが無ければ聞かない。
fn ask_taken(state: &GameState, player: PlayerId, cards: &[CardIdx]) -> Option<PendingDecision> {
    if cards.is_empty() {
        return None;
    }
    let picks = Picks::up_to(1);
    let choices = picks.choices(play::prize_choices(state, player, cards))?;
    PendingDecision::new(player, DecisionKind::TakenPrizes, choices, picks)
}

/// とったサイドを使うので、サイドをとり終えて勝敗を判定する前に、きぜつをもう一度確かめる。
fn check_before_judging(state: &mut GameState) {
    // 効果の途中でとったサイドなら、きぜつの確認は、その効果のあとに行う。
    if state.has_frame(|frame| matches!(frame, Frame::Effect(_) | Frame::Attack(_))) {
        return;
    }
    let next = state.frames_mut().find(|frame| {
        matches!(
            frame,
            Frame::KnockOut(KnockOutFrame::Judge | KnockOutFrame::Resume { .. })
        )
    });
    if let Some(judge) = next.filter(|frame| **frame == Frame::KnockOut(KnockOutFrame::Judge)) {
        // 判定は、確認のあとに積み直す。
        *judge = Frame::KnockOut(KnockOutFrame::Resume {
            damaged: Vec::new(),
            owed: Some(Owed::default()),
        });
    }
}

/// とったサイドを使う `choice` の、使うカード。
fn used_prize(choice: Choice) -> Option<CardIdx> {
    if let Choice::UseAbility { pokemon: card, .. }
    | Choice::Play { card }
    | Choice::Attach { energy: card, .. } = choice
    {
        Some(card)
    } else {
        None
    }
}

/// とったサイド `card` を、まだサイドにあれば、`player` の手札に加える。相手の効果があれば、代わりに
/// ロストゾーンに置く。知識は `move_card` が更新する。
fn put_taken_prize(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
) -> Result<(), InternalError> {
    if state.zones(player).prizes().contains(&card) {
        let to = if state.derived().loses_prizes(player) {
            Zone::LostZone
        } else {
            Zone::Hand
        };
        move_prize(state, player, card, to)?;
    }
    Ok(())
}

/// `player` のサイドのうち、`slots` の位置のカードのオモテをすべて見せてから、位置の順に 1 枚ずつ置き場所を聞く。
fn ask_places(state: &mut GameState, player: PlayerId, slots: Slots) -> Result<(), InternalError> {
    let prizes = (0..).zip(state.zones(player).prizes());
    let chosen = prizes.filter(|&(slot, _)| slots.contains(slot));
    let cards: Vec<CardIdx> = chosen.map(|(_, &card)| card).collect();
    for &card in &cards {
        state.reveal_in_place(card, player)?;
    }
    // ◇のカードは、どちらを選んでもロストゾーンに置くので、聞かない。
    let discard = Location::new(player, Zone::Discard);
    let (asked, lost): (Vec<CardIdx>, Vec<CardIdx>) = cards
        .into_iter()
        .partition(|&card| state.resting_place(card, discard) == discard);
    for card in lost {
        move_prize(state, player, card, Zone::LostZone)?;
    }
    for &card in asked.iter().rev() {
        let place = KnockOutFrame::DiscardOrLostZone { player, card };
        state.push_frame(Frame::KnockOut(place));
    }
    Ok(())
}

/// [`KnockOutFrame::DiscardOrLostZone`] の選択肢。
const DISCARD_IT: u8 = 0;
const LOSE_IT: u8 = 1;

/// `count` 枚のうち `taken` 枚をとったあとの 1 枚が、最後にとってトラッシュする `discarded` 枚に入るか。
fn is_discarded(count: u8, taken: u8, discarded: u8) -> bool {
    taken >= count.saturating_sub(discarded)
}

/// `player` のサイド `card` を、同じプレイヤーの `to` へ動かす。
fn move_prize(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    to: Zone,
) -> Result<(), InternalError> {
    let [prizes, to] = [Zone::Prizes, to].map(|zone| Location::new(player, zone));
    state.move_card(card, prizes, to)?;
    Ok(())
}

/// `player` の場の `pokemon` についている「ポケモンのどうぐ」。
fn attached_tools(state: &GameState, player: PlayerId, pokemon: PokemonId) -> &[CardIdx] {
    let mut field = state.zones(player).field();
    let found = field.find(|on_field| on_field.id() == pokemon);
    found.map_or(&[], FieldPokemon::tools)
}

/// サイドの位置。裏向きなのでカードではなく位置で選び、位置はまとめない
/// （docs/design-decisions.md 2.2、5 章）。もう選んだ `picked` は選べない。
fn prize_slots(state: &GameState, player: PlayerId, picked: Slots) -> Vec<Choice> {
    (0..state.zones(player).prizes().len())
        .filter_map(|i| u8::try_from(i).ok())
        .filter(|&slot| !picked.contains(slot))
        .map(Choice::PrizeSlot)
        .collect()
}

#[cfg(test)]
mod tests;
