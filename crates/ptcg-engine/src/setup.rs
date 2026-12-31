//! 対戦の準備（上級ガイド p.14〜15「G 対戦準備」）。
//!
//! 先攻・後攻を決め、手札を配り、たねポケモンが無ければ引き直し、ポケモンを裏向きで出し、
//! サイドを置き、相手の引き直しの回数ぶん追加で引き、表にする。
//! 番の進行は持たず、最後に先攻の最初の番を始める。
//!
//! `RuleSet::CabtCompatible` では、先攻・後攻を選ぶ人と引き直しの手順を C++ 版に合わせる
//! （docs/design.md 7 章「C++ 版との互換モード」）。ルールの違いによる分岐は `cabt_procedure` を
//! 見る所だけに置く。

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::card::CardInstance;
use crate::catalog::{CardCatalog, CardKind};
use crate::config::RuleSet;
use crate::decision::{
    AbortReason, Choice, DecisionKind, InternalError, Outcome, PendingDecision, Picks,
};
use crate::event::Event;
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::rng::CoinFace;
use crate::stack::{Frame, Progress};
use crate::state::{GameState, ZoneError};
use crate::zones::{FieldPokemon, Location, Zone};

/// 最初に引く手札の枚数。
const HAND_SIZE: usize = 7;

/// 準備で置くサイドの枚数。タイブレークでも同じ（上級ガイド p.13）。
const PRIZE_COUNT: usize = 6;

/// 指定した手札の残りを、たねポケモンが入るまで切り直す回数の上限。
const MAX_REDEALS: u32 = 1_000;

/// 準備を最後まで進めるのに要る山札の枚数。手札とサイドを、追加で引く前に置ける数。
const MIN_DECK_SIZE: usize = HAND_SIZE + PRIZE_COUNT;

/// 準備の中で、プレイヤーが相手に伝えたこと。手札の中身とは別に、両者に見せる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SetupReport {
    has_basic: Option<bool>,
    mulligans: u16,
}

/// 知らないキーを断って [`SetupReport`] を読む。
#[derive(Deserialize)]
#[serde(remote = "SetupReport", deny_unknown_fields)]
pub(crate) struct StrictSetupReport {
    #[serde(default)]
    has_basic: Option<bool>,
    #[serde(default)]
    mulligans: u16,
}

impl SetupReport {
    /// 最後に伝えた、たねポケモンがあるかと、引き直した回数。
    #[must_use]
    pub fn new(has_basic: Option<bool>, mulligans: u16) -> Self {
        Self {
            has_basic,
            mulligans,
        }
    }

    /// 今の手札について伝えた、バトル場に出せるポケモンがあるか。まだ伝えていなければ `None`。たねポケモンが
    /// 無くても、バトル場にだけ出せるカードを出すと決めれば `true`。
    ///
    /// 上級ガイド p.14 の 5.：ポケモンを出す前に伝える。
    #[must_use]
    pub fn has_basic(self) -> Option<bool> {
        self.has_basic
    }

    /// 手札を見せて引き直した回数。おたがいに無かったときの引き直しも含む。
    /// 相手が追加で引ける枚数は、自分だけで引き直した回数で、これとは別に数える。
    #[must_use]
    pub fn mulligans(self) -> u16 {
        self.mulligans
    }

    fn declare(&mut self, has_basic: bool) {
        self.has_basic = Some(has_basic);
    }

    fn retract(&mut self) {
        self.has_basic = None;
    }

    fn count_mulligan(&mut self) {
        self.mulligans = self.mulligans.saturating_add(1);
    }
}

/// 準備の処理の 1 段。並びは、準備で起きる順。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SetupFrame {
    /// 最初の手札に入れるカード。次の [`SetupFrame::Deal`] が、配るときに取り出して使う。
    OpeningHands {
        /// プレイヤー 0 と 1 の分。空なら指定しない。
        hands: [Vec<CardId>; 2],
    },
    /// `player` が、先攻と後攻を決めるときに使うカード（「ファーストチケット」）を、デッキから使うかを選ぶ。
    FirstTurnCard {
        /// 選ぶプレイヤー。
        player: PlayerId,
        /// 先に選んだ相手が使ったか。
        #[serde(default)]
        opponent_used: bool,
    },
    /// コインを投げ、先攻・後攻を選ぶプレイヤーを決める。互換モードでは投げず、プレイヤー 0 が選ぶ。
    Start,
    /// `chooser` が先攻か後攻かを選ぶ。
    ChooseTurnOrder {
        /// コインで決まった、選ぶプレイヤー。
        chooser: PlayerId,
    },
    /// 両者が山札を切って 7 枚引く。
    Deal {
        /// 先攻のプレイヤー。
        first: PlayerId,
    },
    /// 両者の手札にたねポケモンがあるかで、次の手順を決める。
    CheckBasics {
        /// 先攻のプレイヤー。
        first: PlayerId,
    },
    /// `player` が、手札からバトル場に出せるポケモンがあるかを相手に伝える。バトル場にだけ出せるカード
    /// （[`Ability::active_in_setup`](crate::Ability::active_in_setup)）しか無ければ、引き直すかを先に選ぶ。
    Announce {
        /// 伝えるプレイヤー。
        player: PlayerId,
    },
    /// 両者が伝えたことから、次の手順を決める。
    Announced {
        /// 先攻のプレイヤー。
        first: PlayerId,
    },
    /// `player` だけが、手札を見せて山札にもどし、切って 7 枚引き直す。
    Mulligan {
        /// 引き直すプレイヤー。
        player: PlayerId,
        /// これより前に、`player` だけで引き直した回数。
        before: u16,
        /// 先攻のプレイヤー。
        first: PlayerId,
        /// C++ 版の手順で進めるか。準備の途中で設定が変わっても、積んだ手順と食い違わないよう、
        /// 引き直しを始めるときに決める。
        #[serde(default)]
        cabt: bool,
    },
    /// 引き直した `player` が伝えたことから、次の手順を決める。
    Redealt {
        /// 引き直したプレイヤー。
        player: PlayerId,
        /// `player` だけで引き直した回数。
        mulligans: u16,
        /// 先攻のプレイヤー。
        first: PlayerId,
        /// [`SetupFrame::Mulligan`] と同じ。
        cabt: bool,
    },
    /// バトル場に裏向きで出すたねポケモンを選ぶ。
    Active {
        /// 選ぶプレイヤー。
        player: PlayerId,
    },
    /// ベンチに裏向きで出すたねポケモンを、1 つずつ選ぶ。
    Bench {
        /// 選ぶプレイヤー。
        player: PlayerId,
        /// 選んだ数と、ベンチの空きによる上限。
        picks: Picks,
    },
    /// 山札の上から 6 枚を、裏のままサイドに置く。
    Prizes {
        /// 置くプレイヤー。
        player: PlayerId,
    },
    /// 相手が引き直した回数ぶんまで、追加で引く枚数を選ぶ。
    ExtraDraw {
        /// 引くプレイヤー。
        player: PlayerId,
        /// 相手だけで引き直した回数。
        mulligans: u16,
        /// このあと両者がベンチに出すので、引いた分だけをベンチに出す手順は無い（互換モード）。
        /// 準備の途中で設定が変わっても、積んだ手順と食い違わないよう、積むときに決める。
        #[serde(default)]
        benches_follow: bool,
    },
    /// 両者の場のポケモンを表にする。
    Reveal {
        /// 先攻のプレイヤー。
        first: PlayerId,
    },
}

impl SetupFrame {
    /// 決まっている先攻のプレイヤー。
    fn first(&self) -> Option<PlayerId> {
        match *self {
            SetupFrame::Deal { first }
            | SetupFrame::CheckBasics { first }
            | SetupFrame::Announced { first }
            | SetupFrame::Mulligan { first, .. }
            | SetupFrame::Redealt { first, .. }
            | SetupFrame::Reveal { first } => Some(first),
            SetupFrame::OpeningHands { .. }
            | SetupFrame::FirstTurnCard { .. }
            | SetupFrame::Start
            | SetupFrame::ChooseTurnOrder { .. }
            | SetupFrame::Announce { .. }
            | SetupFrame::Active { .. }
            | SetupFrame::Bench { .. }
            | SetupFrame::Prizes { .. }
            | SetupFrame::ExtraDraw { .. } => None,
        }
    }

    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match *self {
            SetupFrame::FirstTurnCard { player, .. } => {
                first_turn_card(state, player)?;
                PendingDecision::new(
                    player,
                    DecisionKind::FirstTurnCard,
                    vec![Choice::Yes, Choice::No],
                    Picks::ONE,
                )
            }
            SetupFrame::ChooseTurnOrder { chooser } => PendingDecision::new(
                chooser,
                DecisionKind::ChooseTurnOrder,
                vec![Choice::GoFirst, Choice::GoSecond],
                Picks::ONE,
            ),
            SetupFrame::Announce { player } if has_only_starters(state, player) => {
                PendingDecision::new(
                    player,
                    DecisionKind::Mulligan,
                    vec![Choice::Yes, Choice::No],
                    Picks::ONE,
                )
            }
            SetupFrame::Active { player } => PendingDecision::new(
                player,
                DecisionKind::SetupActive,
                hand_choices(state, player, |card| {
                    is_basic(state, card) || is_starter(state, goes_second(state, player), card)
                }),
                Picks::ONE,
            ),
            SetupFrame::Bench { player, picks } => {
                // 保存データでベンチの枠が減っていても、満杯のベンチに出す選択肢は出さない。
                let picks = picks.capped(bench_room(state, player));
                let second = goes_second(state, player);
                let placeable = hand_choices(state, player, |card| {
                    let instance = state.card(card);
                    instance
                        .is_some_and(|card| state.catalog().may_start_on_bench(card.id(), second))
                });
                let choices = picks.choices(placeable)?;
                PendingDecision::new(player, DecisionKind::SetupBench, choices, picks)
            }
            SetupFrame::ExtraDraw {
                player, mulligans, ..
            } => {
                let max = extra_draw_max(state, player, mulligans);
                PendingDecision::new(
                    player,
                    DecisionKind::MulliganExtraDraw { max },
                    (0..=max).map(Choice::Count).collect(),
                    Picks::ONE,
                )
            }
            SetupFrame::OpeningHands { .. }
            | SetupFrame::Start
            | SetupFrame::Deal { .. }
            | SetupFrame::CheckBasics { .. }
            | SetupFrame::Announce { .. }
            | SetupFrame::Announced { .. }
            | SetupFrame::Mulligan { .. }
            | SetupFrame::Redealt { .. }
            | SetupFrame::Prizes { .. }
            | SetupFrame::Reveal { .. } => None,
        }
    }

    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self {
            // 使えるカードが無い。
            SetupFrame::FirstTurnCard {
                player,
                opponent_used,
            } => after_first_turn_card(state, player, [opponent_used, false]),
            SetupFrame::Start => {
                let chooser = if cabt_procedure(state) {
                    PlayerId::P0
                } else {
                    let Some(face) = state.flip_coin() else {
                        state.push_frame(Frame::Setup(self));
                        return Ok(Progress::Flipping);
                    };
                    state.emit(Event::CoinFlipped { face });
                    match face {
                        CoinFace::Heads => PlayerId::P0,
                        CoinFace::Tails => PlayerId::P1,
                    }
                };
                state.push_frame(Frame::Setup(SetupFrame::ChooseTurnOrder { chooser }));
            }
            SetupFrame::Deal { first } => {
                let [hand0, hand1] = take_opening_hands(state);
                for player in turn_order(first) {
                    state.shuffle_deck(player);
                    let named = match player {
                        PlayerId::P0 => &hand0,
                        PlayerId::P1 => &hand1,
                    };
                    if !named.is_empty() {
                        stack_opening_hand(state, player, player != first, named);
                    }
                    draw(state, player, HAND_SIZE)?;
                }
                state.push_frame(Frame::Setup(SetupFrame::CheckBasics { first }));
            }
            // 上級ガイド p.14 の 5.：先攻、後攻の順に伝える。
            SetupFrame::CheckBasics { first } => {
                let announce = turn_order(first).map(|player| SetupFrame::Announce { player });
                let frames = announce
                    .into_iter()
                    .chain([SetupFrame::Announced { first }]);
                state.push_frames(frames.map(Frame::Setup));
            }
            SetupFrame::Announce { player } => {
                let found = has_basic(state, player);
                announce_basic(state, player, found);
            }
            SetupFrame::Announced { first } => place_or_mulligan(state, first)?,
            SetupFrame::Mulligan {
                player,
                before,
                first,
                cabt,
            } => mulligan(state, player, before, first, cabt)?,
            SetupFrame::Redealt {
                player,
                mulligans,
                first,
                cabt,
            } => after_mulligan(state, player, mulligans, first, cabt),
            SetupFrame::Prizes { player } => {
                for _ in 0..PRIZE_COUNT {
                    state.move_deck_top(player, Location::new(player, Zone::Prizes))?;
                }
            }
            SetupFrame::Reveal { first } => {
                for player in turn_order(first) {
                    let field: Vec<CardIdx> = state
                        .zones(player)
                        .field()
                        .map(FieldPokemon::card)
                        .collect();
                    for card in field {
                        state.turn_face_up(card)?;
                    }
                }
                state.start_first_turn(first);
            }
            // 配るときに取り出すので、ここには来ない。
            SetupFrame::OpeningHands { .. } => {}
            // 判断が自動で終わった。
            SetupFrame::Bench { .. } => {}
            // 必ず判断を出すフレームが出せなかった。ルールの処理の不具合。
            SetupFrame::ChooseTurnOrder { .. }
            | SetupFrame::Active { .. }
            | SetupFrame::ExtraDraw { .. } => {
                return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
            }
        }
        Ok(Progress::Running)
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        let unexpected = InternalError::UnexpectedChoice(choice);
        match self {
            SetupFrame::FirstTurnCard {
                player,
                opponent_used,
            } => {
                let used = choice == Choice::Yes;
                if !used && choice != Choice::No {
                    return Err(unexpected);
                }
                if let Some(card) = first_turn_card(state, player).filter(|_| used) {
                    let [deck, discard] =
                        [Zone::Deck, Zone::Discard].map(|zone| Location::new(player, zone));
                    state.move_card(card, deck, discard)?;
                }
                after_first_turn_card(state, player, [opponent_used, used]);
            }
            SetupFrame::ChooseTurnOrder { chooser } => {
                let first = if choice == Choice::GoFirst {
                    chooser
                } else if choice == Choice::GoSecond {
                    chooser.opponent()
                } else {
                    return Err(unexpected);
                };
                state.emit(Event::TurnOrderChosen { chooser, first });
                state.push_frame(Frame::Setup(SetupFrame::Deal { first }));
            }
            SetupFrame::Announce { player } => {
                let mulligan = choice == Choice::Yes;
                if !mulligan && choice != Choice::No {
                    return Err(unexpected);
                }
                announce_basic(state, player, !mulligan);
            }
            SetupFrame::Active { player } => {
                let Choice::Card(card) = choice else {
                    return Err(unexpected);
                };
                state.move_card_face_down(
                    card,
                    Location::new(player, Zone::Hand),
                    Location::new(player, Zone::Active),
                )?;
            }
            SetupFrame::Bench { player, picks } => {
                if choice == Choice::Done {
                    return Ok(());
                }
                let Choice::Card(card) = choice else {
                    return Err(unexpected);
                };
                state.move_card_face_down(
                    card,
                    Location::new(player, Zone::Hand),
                    Location::new(player, Zone::Bench),
                )?;
                state.push_frame(Frame::Setup(SetupFrame::Bench {
                    player,
                    picks: picks.after_pick(),
                }));
            }
            SetupFrame::ExtraDraw {
                player,
                benches_follow,
                ..
            } => {
                let Choice::Count(count) = choice else {
                    return Err(unexpected);
                };
                draw(state, player, usize::from(count))?;
                // 引いたたねポケモンは、ベンチに出せる（上級ガイド p.15 の 7.）。
                if count > 0 && !benches_follow {
                    state.push_frame(Frame::Setup(bench_setup(state, player)));
                }
            }
            SetupFrame::OpeningHands { .. }
            | SetupFrame::Start
            | SetupFrame::Deal { .. }
            | SetupFrame::CheckBasics { .. }
            | SetupFrame::Announced { .. }
            | SetupFrame::Mulligan { .. }
            | SetupFrame::Redealt { .. }
            | SetupFrame::Prizes { .. }
            | SetupFrame::Reveal { .. } => return Err(unexpected),
        }
        Ok(())
    }
}

/// タイブレーク（上級ガイド p.13）を始める。対戦をすべて最初からやり直すので、先攻・後攻も
/// 準備の最初（p.14 の 2.）から決め直す。
pub(crate) fn start_tiebreak(state: &mut GameState) -> Result<(), InternalError> {
    state.reset_for_tiebreak()?;
    let stack = state.stack_mut();
    stack.clear_frames();
    stack.count_tiebreak();
    let number = stack.tiebreaks();
    state.emit(Event::TiebreakStarted { number });
    push_start(state);
    Ok(())
}

/// 準備の最初の段を積む。先攻と後攻を決めるときに使うカードがあれば、コインを投げる前に使うかを選ぶ。どちらから
/// 選ぶかは公式の記述なし。互換モードでは使わない。
fn push_start(state: &mut GameState) {
    let used = state.catalog().traits_in_game().takes_first_turn && !cabt_procedure(state);
    state.push_frame(Frame::Setup(if used {
        SetupFrame::FirstTurnCard {
            player: PlayerId::P0,
            opponent_used: false,
        }
    } else {
        SetupFrame::Start
    }));
}

/// `player` のデッキの、先攻と後攻を決めるときに使えるカード。手札とサイドを置けなくなるなら使えない。
fn first_turn_card(state: &GameState, player: PlayerId) -> Option<CardIdx> {
    let deck = state.zones(player).deck();
    let takes = |card: &CardIdx| {
        let id = state.card(*card).map(CardInstance::id);
        id.is_some_and(|id| state.catalog().takes_first_turn(id))
    };
    let usable = deck.iter().copied().filter(takes).min();
    usable.filter(|_| deck.len() > MIN_DECK_SIZE)
}

/// `player` が、先攻と後攻を決めるときに使うカードを使うかを決めたあとの手順を積む。`used` は、相手と `player` が
/// 使ったか。1 人だけが使えばその人が先攻で、2 人とも使えば、使わないときと同じように決める（カードの効果文）。
fn after_first_turn_card(state: &mut GameState, player: PlayerId, used: [bool; 2]) {
    let [opponent_used, own_used] = used;
    let next = if player == PlayerId::P0 {
        SetupFrame::FirstTurnCard {
            player: PlayerId::P1,
            opponent_used: own_used,
        }
    } else if opponent_used == own_used {
        SetupFrame::Start
    } else {
        let first = if own_used { player } else { player.opponent() };
        state.emit(Event::TurnOrderChosen {
            chooser: first,
            first,
        });
        SetupFrame::Deal { first }
    };
    state.push_frame(Frame::Setup(next));
}

/// 上級ガイド p.14〜15 の 5.：両者が伝えたことから、ポケモンを出すか、引き直す。
fn place_or_mulligan(state: &mut GameState, first: PlayerId) -> Result<(), InternalError> {
    let second = first.opponent();
    let announced = |player| state.setup_report(player).has_basic() == Some(true);
    let (has_first, has_second) = (announced(first), announced(second));
    match (has_first, has_second) {
        (true, true) => {
            let active = [first, second].map(|player| SetupFrame::Active { player });
            let bench = [bench_setup(state, first), bench_setup(state, second)];
            let prizes = [first, second].map(|player| SetupFrame::Prizes { player });
            let placing = if cabt_procedure(state) {
                [active, prizes, bench]
            } else {
                [active, bench, prizes]
            };
            let frames = placing
                .into_iter()
                .flatten()
                .chain([SetupFrame::Reveal { first }]);
            state.push_frames(frames.map(Frame::Setup));
        }
        // おたがいに無いときは、手札を見せ合って山札にもどし、配り直す。引き直しの回数に数えない。
        (false, false) => {
            for player in turn_order(first) {
                ensure_basic_owned(state, player)?;
            }
            for player in turn_order(first) {
                count_mulligan(state, player);
                return_hand_revealed(state, player)?;
            }
            state.push_frame(Frame::Setup(SetupFrame::Deal { first }));
        }
        // 片方だけ無いときは、相手が先にサイドを置くところまで進めてから、引き直す。
        (has_first, _) => {
            let (lacking, ready) = if has_first {
                (second, first)
            } else {
                (first, second)
            };
            let cabt = cabt_procedure(state);
            let mulligan = SetupFrame::Mulligan {
                player: lacking,
                before: 0,
                first,
                cabt,
            };
            let frames = place_before_prizes(state, ready, cabt)
                .into_iter()
                .chain([SetupFrame::Prizes { player: ready }, mulligan]);
            state.push_frames(frames.map(Frame::Setup));
        }
    }
    Ok(())
}

/// 上級ガイド p.15 の 5.c.〜d.：`player` だけが手札を見せて山札にもどし、引き直す。
fn mulligan(
    state: &mut GameState,
    player: PlayerId,
    before: u16,
    first: PlayerId,
    cabt: bool,
) -> Result<(), InternalError> {
    ensure_basic_owned(state, player)?;
    count_mulligan(state, player);
    return_hand_revealed(state, player)?;
    state.shuffle_deck(player);
    draw(state, player, HAND_SIZE)?;
    let redealt = SetupFrame::Redealt {
        player,
        mulligans: before.saturating_add(1),
        first,
        cabt,
    };
    let frames = [SetupFrame::Announce { player }, redealt];
    state.push_frames(frames.into_iter().map(Frame::Setup));
    Ok(())
}

/// 引き直した `player` が、ポケモンを出すか、もう一度引き直す。
fn after_mulligan(
    state: &mut GameState,
    player: PlayerId,
    mulligans: u16,
    first: PlayerId,
    cabt: bool,
) {
    if state.setup_report(player).has_basic() != Some(true) {
        state.push_frame(Frame::Setup(SetupFrame::Mulligan {
            player,
            before: mulligans,
            first,
            cabt,
        }));
        return;
    }
    let extra_draw = SetupFrame::ExtraDraw {
        player: player.opponent(),
        mulligans,
        benches_follow: cabt,
    };
    let mut frames = place_before_prizes(state, player, cabt);
    frames.extend([SetupFrame::Prizes { player }, extra_draw]);
    if cabt {
        frames.extend([
            bench_setup(state, first),
            bench_setup(state, first.opponent()),
        ]);
    }
    frames.push(SetupFrame::Reveal { first });
    state.push_frames(frames.into_iter().map(Frame::Setup));
}

/// 準備の手順を C++ 版に合わせるか。準備で設定のルールを見るのは、ここだけ。
/// 引き直しのように手順を先に積むときは、積むときに見た結果をフレームに持たせる。
///
/// C++ 版は、常にプレイヤー 0 が先攻・後攻を選ぶ。両者ともバトル場に出したらサイドを置き、
/// 引き直しが終わって相手が追加で引く枚数を選んでから、先攻、後攻の順にベンチに出す。
fn cabt_procedure(state: &GameState) -> bool {
    match state.config().rules {
        RuleSet::Official => false,
        RuleSet::CabtCompatible => true,
    }
}

/// `player` がサイドを置く前に、場に出す手順。公式ではバトル場とベンチ（上級ガイド p.15 の 5.〜7.）、
/// 互換モードではバトル場だけ。
fn place_before_prizes(state: &GameState, player: PlayerId, cabt: bool) -> Vec<SetupFrame> {
    let active = SetupFrame::Active { player };
    if cabt {
        vec![active]
    } else {
        vec![active, bench_setup(state, player)]
    }
}

/// 引き直しても、たねポケモンが来ることはあるか。手札と山札に 1 枚も無ければ、引き直しが終わらない。
///
/// `GameState::new` と復元で確かめているので、ここで見つかるのはルールの処理の不具合。
fn ensure_basic_owned(state: &GameState, player: PlayerId) -> Result<(), InternalError> {
    let zones = state.zones(player);
    let any = zones
        .hand()
        .iter()
        .chain(zones.deck())
        .any(|&card| is_basic(state, card));
    if any {
        Ok(())
    } else {
        Err(InternalError::NoBasicPokemon(player))
    }
}

/// `first`、その相手の順。
fn turn_order(first: PlayerId) -> [PlayerId; 2] {
    [first, first.opponent()]
}

/// `player` が、手札にたねポケモンがあるかを相手に伝える。
fn announce_basic(state: &mut GameState, player: PlayerId, has_basic: bool) {
    state.setup_report_mut(player).declare(has_basic);
    state.emit(Event::BasicPokemonAnnounced { player, has_basic });
}

/// `player` の引き直しを数える。見せる手札より先に出す。
fn count_mulligan(state: &mut GameState, player: PlayerId) {
    state.setup_report_mut(player).count_mulligan();
    state.emit(Event::Mulligan { player });
}

fn has_basic(state: &GameState, player: PlayerId) -> bool {
    state
        .zones(player)
        .hand()
        .iter()
        .any(|&card| is_basic(state, card))
}

fn is_basic(state: &GameState, card: CardIdx) -> bool {
    state
        .card(card)
        .is_some_and(|instance| state.catalog().is_basic_pokemon(instance.id()))
}

/// たねポケモンではないが、対戦準備でバトル場に出せるカードか。`second` は、後攻プレイヤーのカードか。
fn is_starter(state: &GameState, second: bool, card: CardIdx) -> bool {
    let id = state.card(card).map(CardInstance::id);
    let mut placed = id.into_iter();
    placed.any(|id| (state.catalog()).may_start_in_active(id, second))
}

/// 準備の中で、`player` が後攻に決まっているか。まだ決めていないか、準備のあとなら `false`。
pub(crate) fn goes_second(state: &GameState, player: PlayerId) -> bool {
    let first = state.frames().find_map(|frame| match frame {
        Frame::Setup(setup) => setup.first(),
        Frame::Turn(_)
        | Frame::Attack(_)
        | Frame::Effect(_)
        | Frame::KnockOut(_)
        | Frame::Play(_)
        | Frame::Trigger(_)
        | Frame::Checkup(_) => None,
        #[cfg(test)]
        Frame::Test(_) => None,
    });
    first.is_some_and(|first| first != player)
}

/// 手札に、たねポケモンは無いが、対戦準備でバトル場に出せるカードがあるか。
fn has_only_starters(state: &GameState, player: PlayerId) -> bool {
    let mut hand = state.zones(player).hand().iter();
    let second = goes_second(state, player);
    !has_basic(state, player) && hand.any(|&card| is_starter(state, second, card))
}

/// 手札のカードのうち、`may_place` のものの選択肢。同じカードはまとめる（docs/design-decisions.md 5 章）。
fn hand_choices(
    state: &GameState,
    player: PlayerId,
    may_place: impl Fn(CardIdx) -> bool,
) -> Vec<Choice> {
    let kinds = |kind: CardKind| kind.is_pokemon() || kind.trainer().is_some();
    state
        .distinct_cards(state.zones(player).hand(), kinds)
        .into_iter()
        .filter(|&card| may_place(card))
        .map(Choice::Card)
        .collect()
}

/// 準備でベンチに出すフレーム。上限は今のベンチの空き。
fn bench_setup(state: &GameState, player: PlayerId) -> SetupFrame {
    SetupFrame::Bench {
        player,
        picks: Picks::up_to(bench_room(state, player)),
    }
}

fn bench_room(state: &GameState, player: PlayerId) -> u8 {
    state.zones(player).bench_room()
}

/// 追加で引ける枚数の最大。山札の枚数を超えては引けない。
fn extra_draw_max(state: &GameState, player: PlayerId, mulligans: u16) -> u8 {
    let deck = state.zones(player).deck().len();
    let max = usize::from(mulligans).min(deck);
    u8::try_from(max).unwrap_or(u8::MAX)
}

fn draw(state: &mut GameState, player: PlayerId, count: usize) -> Result<(), ZoneError> {
    for _ in 0..count {
        state.move_deck_top(player, Location::new(player, Zone::Hand))?;
    }
    Ok(())
}

/// すぐ下に積んである [`SetupFrame::OpeningHands`] を取り出す。
fn take_opening_hands(state: &mut GameState) -> [Vec<CardId>; 2] {
    let taken =
        state.pop_frame_if(|frame| matches!(frame, Frame::Setup(SetupFrame::OpeningHands { .. })));
    if let Some(Frame::Setup(SetupFrame::OpeningHands { hands })) = taken {
        hands
    } else {
        Default::default()
    }
}

/// 切った山札の上に、最初の手札にする 7 枚を置く。`named` のほかは無作為に決める。
///
/// 指定した手札を引き直しで失わないように、バトル場に出せるポケモンが無ければ、`named` のほかを
/// 切り直す。`second` は、`player` が後攻か。準備のフレームを取り出してから呼ぶので、[`goes_second`] では分からない。
fn stack_opening_hand(state: &mut GameState, player: PlayerId, second: bool, named: &[CardId]) {
    let mut rest = state.zones(player).deck().to_vec();
    let mut hand = Vec::with_capacity(HAND_SIZE);
    for &id in named {
        let same = rest.iter().copied().enumerate();
        let same = same.filter(|&(_, card)| state.card(card).is_some_and(|c| c.id() == id));
        // 山札の並びで選ぶと、残りの並びが偏るので、番号で選ぶ。
        if let Some((position, card)) = same.min_by_key(|&(_, card)| card) {
            rest.remove(position);
            hand.push(card);
        }
    }
    let may_start =
        |state: &GameState, card| is_basic(state, card) || is_starter(state, second, card);
    let random = HAND_SIZE.saturating_sub(hand.len());
    if random > 0 && !hand.iter().any(|&card| may_start(state, card)) {
        for _ in 0..MAX_REDEALS {
            let mut drawn = rest.iter().rev().take(random);
            if drawn.any(|&card| may_start(state, card)) {
                break;
            }
            state.rng_mut().shuffle(&mut rest);
        }
        // たねポケモンがごく少ない大きなデッキでも、必ず 1 枚は入れる。
        let mut drawn = rest.iter().rev().take(random);
        if !drawn.any(|&card| may_start(state, card))
            && let Some(basic) = rest.iter().position(|&card| is_basic(state, card))
        {
            let top = rest.len().saturating_sub(1);
            rest.swap(basic, top);
        }
    }
    rest.append(&mut hand);
    state.zones_mut(player).deck_mut().copy_from_slice(&rest);
}

/// 手札を相手に見せてから、山札にもどす。切るのは呼ぶ側。
fn return_hand_revealed(state: &mut GameState, player: PlayerId) -> Result<(), ZoneError> {
    let hand: Vec<CardIdx> = state.zones(player).hand().to_vec();
    let mut shown = hand.clone();
    state.sort_for_showing(&mut shown);
    for card in shown {
        state.reveal(card, player.opponent())?;
    }
    // 引き直したあとの手札については、まだ伝えていない。
    state.setup_report_mut(player).retract();
    for card in hand {
        state.move_card(
            card,
            Location::new(player, Zone::Hand),
            Location::new(player, Zone::Deck),
        )?;
    }
    Ok(())
}

impl GameState {
    /// 対戦を始める。両プレイヤーのデッキを山札に置き、最初の `step` から準備を進める。
    ///
    /// `decks` は `[プレイヤー 0, プレイヤー 1]` の順。対戦の中の偶然は、すべて `seed` から決まる。
    /// デッキの中の並びは結果に影響しない。カードの番号（[`CardIdx`]）も `seed` から振るので、番号から
    /// デッキの並びは分からない。
    /// デッキの枚数（60 枚）は確かめず、準備を最後まで進められるかだけを確かめる。
    ///
    /// # Errors
    ///
    /// - `catalog` に無いカード ID がある：[`NewGameError::UndefinedCard`]
    /// - 手札とサイドを置けない枚数（13 枚未満）：[`NewGameError::DeckTooSmall`]
    /// - たねポケモンが 1 枚も無い：[`NewGameError::NoBasicPokemon`]
    /// - 両者のカードが合わせて 65536 枚を超える：[`NewGameError::TooManyCards`]
    pub fn new(
        catalog: Arc<dyn CardCatalog>,
        decks: [Vec<CardId>; 2],
        seed: [u8; 32],
    ) -> Result<Self, NewGameError> {
        for (player, deck) in PlayerId::ALL.into_iter().zip(&decks) {
            if let Some(&id) = deck.iter().find(|&&id| catalog.kind(id).is_none()) {
                return Err(NewGameError::UndefinedCard { player, id });
            }
            if deck.len() < MIN_DECK_SIZE {
                return Err(NewGameError::DeckTooSmall {
                    player,
                    len: deck.len(),
                });
            }
            // たねポケモンが無いと、引き直しが終わらない。公式ではデッキに必ず入れる決まり。
            let has_basic = deck
                .iter()
                .any(|&id| catalog.kind(id).is_some_and(CardKind::is_basic_pokemon));
            if !has_basic {
                return Err(NewGameError::NoBasicPokemon(player));
            }
        }
        let decks = decks.map(|mut deck| {
            deck.sort_unstable();
            deck
        });
        // 山札に置くときの失敗は、カードの数が多すぎることだけ。
        let mut state =
            Self::with_decks(catalog, decks, seed).map_err(|_| NewGameError::TooManyCards)?;
        state.renumber_cards(seed);
        push_start(&mut state);
        Ok(state)
    }

    /// [`GameState::new`] と同じく対戦を始めるが、プレイヤー 0 と 1 の最初の手札に、`hands` のカードを
    /// 入れる。残りは無作為に決める。空なら、ふつうに配る。1 人で動きを確かめるときに使う。
    ///
    /// カードを指定したプレイヤーの手札には、バトル場に出せるポケモンが必ず入る。指定したカードに無ければ、
    /// 残りの中に入れるので、自分で引き直しを選ばないかぎり、指定した手札を失うことは無い。
    /// 7 枚すべてを指定するときは、先攻と後攻が決まる前に確かめるので、後攻だけが出せるカードは数えない。
    ///
    /// # Errors
    ///
    /// [`GameState::new`] の誤りのほかに、次のもの。
    ///
    /// - 7 枚より多く指定した：[`NewGameError::OpeningHandTooLarge`]
    /// - 指定したカードが、デッキに足りない：[`NewGameError::OpeningHandNotInDeck`]
    /// - 7 枚すべてを指定して、バトル場に出せるポケモンが無い：[`NewGameError::OpeningHandWithoutBasic`]
    pub fn with_opening_hands(
        catalog: Arc<dyn CardCatalog>,
        decks: [Vec<CardId>; 2],
        seed: [u8; 32],
        hands: [Vec<CardId>; 2],
    ) -> Result<Self, NewGameError> {
        let mut state = Self::new(catalog, decks.clone(), seed)?;
        for ((player, hand), deck) in PlayerId::ALL.into_iter().zip(&hands).zip(&decks) {
            let len = hand.len();
            if len > HAND_SIZE {
                return Err(NewGameError::OpeningHandTooLarge { player, len });
            }
            let count = |cards: &[CardId], id| cards.iter().filter(|&&card| card == id).count();
            if let Some(&id) = hand.iter().find(|&&id| count(hand, id) > count(deck, id)) {
                return Err(NewGameError::OpeningHandNotInDeck { player, id });
            }
            let catalog = state.catalog();
            // 後攻になるかは、まだ決まっていない。
            let starts = |id| catalog.may_start_in_active(id, false);
            let may_start = |&id: &CardId| catalog.is_basic_pokemon(id) || starts(id);
            if len == HAND_SIZE && !hand.iter().any(may_start) {
                return Err(NewGameError::OpeningHandWithoutBasic(player));
            }
        }
        state.stack_mut().clear_frames();
        state.push_frame(Frame::Setup(SetupFrame::OpeningHands { hands }));
        push_start(&mut state);
        Ok(state)
    }
}

/// 対戦を始められない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewGameError {
    /// カードの定義に無いカード ID がある。
    UndefinedCard {
        /// デッキの持ち主。
        player: PlayerId,
        /// 定義に無い ID。
        id: CardId,
    },
    /// 手札とサイドを置けるだけの枚数が無い。
    DeckTooSmall {
        /// デッキの持ち主。
        player: PlayerId,
        /// デッキの枚数。
        len: usize,
    },
    /// たねポケモンが 1 枚も無い。
    NoBasicPokemon(PlayerId),
    /// 両者のカードが合わせて、状態に置ける数（65536 枚）を超える。
    TooManyCards,
    /// 最初の手札に指定したカードが 7 枚より多い。
    OpeningHandTooLarge {
        /// 手札の持ち主。
        player: PlayerId,
        /// 指定した枚数。
        len: usize,
    },
    /// 最初の手札に指定したカードが、デッキに無いか、足りない。
    OpeningHandNotInDeck {
        /// 手札の持ち主。
        player: PlayerId,
        /// 足りないカード。
        id: CardId,
    },
    /// 最初の手札の 7 枚すべてを指定したが、バトル場に出せるポケモンが無い。
    OpeningHandWithoutBasic(PlayerId),
}

impl fmt::Display for NewGameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NewGameError::UndefinedCard { player, id } => {
                write!(f, "{player:?} のデッキのカード ID {} は定義に無い", id.0)
            }
            NewGameError::DeckTooSmall { player, len } => {
                write!(
                    f,
                    "{player:?} のデッキは {len} 枚で、{MIN_DECK_SIZE} 枚に足りない"
                )
            }
            NewGameError::NoBasicPokemon(player) => {
                write!(f, "{player:?} のデッキにたねポケモンが無い")
            }
            NewGameError::TooManyCards => write!(f, "両者のカードの数が多すぎる"),
            NewGameError::OpeningHandTooLarge { player, len } => write!(
                f,
                "{player:?} の最初の手札に {len} 枚を指定した（{HAND_SIZE} 枚まで）"
            ),
            NewGameError::OpeningHandNotInDeck { player, id } => write!(
                f,
                "{player:?} の最初の手札に指定したカード ID {} が、デッキに足りない",
                id.0
            ),
            NewGameError::OpeningHandWithoutBasic(player) => write!(
                f,
                "{player:?} の最初の手札に指定した {HAND_SIZE} 枚に、バトル場に出せるポケモンが無い"
            ),
        }
    }
}

impl std::error::Error for NewGameError {}

#[cfg(test)]
mod tests;
