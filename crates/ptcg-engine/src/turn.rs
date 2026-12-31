//! 番の進行。番の最初に山札を引き、番の中の行動を選び、番を終えて相手の番へ進む。
//!
//! 番の中の行動（たねポケモンを出す、進化させる、エネルギーをつける、にげる、ワザ）は `actions` が持つ。
//! トレーナーズと特性を使う処理は `play` が持つ。
//! ワザを宣言したあとの手順は `attack` が持つ。
//! 番の終わりの効果とポケモンチェックは `checkup` が持つ。

mod actions;

pub(crate) use actions::{attach_from_hand, evolution_timing_allows};

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::applied::Phase;
use crate::attack;
use crate::card::CardInstance;
use crate::catalog::{CardKind, ContinuousEffect, Stage};
use crate::checkup::CheckupFrame;
use crate::damage::DamageCounters;
use crate::decision::{
    AbortReason, Choice, DecisionKind, EffectPrompt, InternalError, NewActiveReason, Outcome,
    PendingDecision, Picks,
};
use crate::derived::PokemonDerived;
use crate::effect::{ChoicePurpose, Purpose};
use crate::event::Event;
use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::knockout;
use crate::play;
use crate::rng::CoinFace;
use crate::stack::{Frame, Progress};
use crate::state::GameState;
use crate::trigger;
use crate::victory::conclude;
use crate::zones::{Location, Zone};

/// 今の番の情報。準備が終わってから対戦の終わりまで、状態が持つ。両者に公開する。
///
/// 手番のプレイヤーは、番の数と先攻から決まるので持たない（食い違う状態を作れないようにする）。
/// この番にしたことは番ごとの情報なので、次の番へ進むときに消える。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnInfo {
    number: NonZeroU32,
    first: PlayerId,
    used: UsedThisTurn,
    /// 番の後のポケモンチェックに入ったか。番の終わりの効果は番の中に含める（p.62）。
    #[serde(default)]
    checkup: bool,
    /// 「使ったなら、番は終わる」の効果か、M進化のルールで、ほかの行動をせずに番を終えるか。
    #[serde(default, skip_serializing_if = "is_false")]
    ending: bool,
    /// この番が終わったら、同じプレイヤーがもう 1 回番を行うか。
    #[serde(default, skip_serializing_if = "is_false")]
    extra_turn: bool,
}

/// 前の版の保存データと観測の形を変えないよう、`false` は書かない。
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde が参照で呼ぶ")]
fn is_false(value: &bool) -> bool {
    !value
}

/// この番に使った、1 つの番に 1 回だけの行動。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
struct UsedThisTurn {
    attach_energy: bool,
    retreat: bool,
    #[serde(default)]
    supporter: bool,
    #[serde(default)]
    stadium: bool,
    /// 「自分の番ごとに1回」の効果を使ったスタジアム。同じ名前のスタジアムの効果は、この番はもう使えない。
    #[serde(default)]
    stadium_effect: Option<CardIdx>,
}

/// 1 つの番に 1 回だけできる行動（上級ガイド p.7〜11）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OncePerTurn {
    /// 手札のエネルギーをポケモンにつける。
    AttachEnergy,
    /// にげる。
    Retreat,
    /// 手札からサポートを出して使う。
    PlaySupporter,
    /// 手札からスタジアムを出す。
    PlayStadium,
}

impl OncePerTurn {
    pub(crate) const ALL: [Self; 4] = [
        Self::AttachEnergy,
        Self::Retreat,
        Self::PlaySupporter,
        Self::PlayStadium,
    ];
}

impl TurnInfo {
    /// 対戦の最初の番（先攻の最初の番）。
    pub(crate) fn first_turn(first: PlayerId) -> Self {
        Self {
            number: NonZeroU32::MIN,
            first,
            used: UsedThisTurn::default(),
            checkup: false,
            ending: false,
            extra_turn: false,
        }
    }

    /// `first` が先攻の対戦の、`number` 番目の番。テストで途中の番から始めるのに使う。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn nth(number: NonZeroU32, first: PlayerId) -> Self {
        Self {
            number,
            ..Self::first_turn(first)
        }
    }

    /// `first` が先攻の対戦の `number` 番目の番で、`used` の行動と、スタジアム `stadium_effect` の効果を
    /// 使ったあと。
    pub(crate) fn in_progress(
        number: NonZeroU32,
        first: PlayerId,
        used: &[OncePerTurn],
        stadium_effect: Option<CardIdx>,
    ) -> Self {
        let mut turn = Self {
            number,
            ..Self::first_turn(first)
        };
        for &action in used {
            turn.mark_used(action);
        }
        turn.used.stadium_effect = stadium_effect;
        turn
    }

    /// `number` 番目の番が `player` の番か。
    pub(crate) fn is_turn_of(self, player: PlayerId, number: NonZeroU32) -> bool {
        Self { number, ..self }.player() == player
    }

    /// 何番目の番か。先攻の最初の番が 1 で、番ごとに 1 つ増える。もう 1 回行う番は、相手の番のぶんをとばして
    /// 2 つ増える（奇数番目が先攻の番であることは変わらない）。
    #[must_use]
    pub fn number(self) -> u32 {
        self.number.get()
    }

    /// [`TurnInfo::number`] と同じ値。場のポケモンに出した番として持たせる形。
    pub(crate) fn number_nonzero(self) -> NonZeroU32 {
        self.number
    }

    /// この番を行うプレイヤー。
    #[must_use]
    pub fn player(self) -> PlayerId {
        if self.number.get() % 2 == 1 {
            self.first
        } else {
            self.first.opponent()
        }
    }

    /// 先攻のプレイヤー。
    #[must_use]
    pub fn first_player(self) -> PlayerId {
        self.first
    }

    /// 先攻の最初の番か。この番はワザを使えない。
    #[must_use]
    pub fn is_first_players_first_turn(self) -> bool {
        self.number == NonZeroU32::MIN
    }

    /// 後攻の最初の番か。
    #[must_use]
    pub fn is_second_players_first_turn(self) -> bool {
        self.number() == 2
    }

    /// この番に `action` をもう使ったか。
    #[must_use]
    pub fn has_used(self, action: OncePerTurn) -> bool {
        match action {
            OncePerTurn::AttachEnergy => self.used.attach_energy,
            OncePerTurn::Retreat => self.used.retreat,
            OncePerTurn::PlaySupporter => self.used.supporter,
            OncePerTurn::PlayStadium => self.used.stadium,
        }
    }

    /// この番に `action` を使ったことを記録する。
    fn mark_used(&mut self, action: OncePerTurn) {
        let flag = match action {
            OncePerTurn::AttachEnergy => &mut self.used.attach_energy,
            OncePerTurn::Retreat => &mut self.used.retreat,
            OncePerTurn::PlaySupporter => &mut self.used.supporter,
            OncePerTurn::PlayStadium => &mut self.used.stadium,
        };
        *flag = true;
    }

    /// この番に「自分の番ごとに1回」の効果を使ったスタジアム。同じ名前のスタジアムの効果は、この番は
    /// もう使えない。
    #[must_use]
    pub fn stadium_effect_used(self) -> Option<CardIdx> {
        self.used.stadium_effect
    }

    /// この番が終わったら、同じプレイヤーがもう 1 回番を行うか。
    #[must_use]
    pub fn has_extra_turn(self) -> bool {
        self.extra_turn
    }

    /// 次の番。この番にしたことは引き継がない。番の数があふれるなら `None`。
    fn next(self) -> Option<Self> {
        let step = if self.extra_turn { 2 } else { 1 };
        Some(Self {
            number: self.number.checked_add(step)?,
            first: self.first,
            used: UsedThisTurn::default(),
            checkup: false,
            ending: false,
            extra_turn: false,
        })
    }

    /// 番の後のポケモンチェックに入ったか。
    #[must_use]
    pub fn is_checkup(self) -> bool {
        self.checkup
    }

    /// 番の中か、その番の後のポケモンチェックか。受けている効果のうち働くものを決める。
    pub(crate) fn phase(self) -> Phase {
        if self.checkup {
            Phase::Checkup
        } else {
            Phase::Turn
        }
    }

    /// 番の終わりの効果を終え、ポケモンチェックに入る。
    pub(crate) fn begin_checkup(&mut self) {
        self.checkup = true;
    }
}

/// 番の進行の 1 段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TurnFrame {
    /// 番の最初に、山札を 1 枚引く。引けなければ負け。
    Draw,
    /// 番のはじめに引いた `card` を、手札に加える前に使うかを選ぶ。使えないか、使わなければ、番の中の行動へ進む。
    ///
    /// カードは手札に置いてあり、相手からは、引いて手札に加えたあとと見分けられない。
    Drawn {
        /// 引いたカード。
        card: CardIdx,
        /// 同時に引いた、まだ聞いていないもう 1 枚。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        also: Option<CardIdx>,
    },
    /// 番の中の行動を選ぶ。行動のあとは、番を終えるまでこのフレームをもう一度積む。
    Main,
    /// 手番のプレイヤーがにげるときに、コインを投げる。オモテなら、エネルギーのトラッシュへ進む。
    RetreatCoin {
        /// にげるためのエネルギーの数。
        cost: u8,
    },
    /// `player` が、これから効果で投げるコインの結果を選ばせる。選ぶのは、いつも手番のプレイヤー。効果はこの番に
    /// 使ったサポートのもので、相手が受けるのは「ハンドコントロール」で使わせたときだけなので、そのワザを使った
    /// プレイヤーが決める（#364）。
    ChooseCoin {
        /// 効果を受けていて、コインを投げるプレイヤー。
        player: PlayerId,
    },
    /// 手番のプレイヤーが手札のトレーナーズを使う前に、コインを投げる。オモテなら使い、ウラならトラッシュする。
    /// カードは手札にあるまま、相手に見せてある。
    TrainerCoin {
        /// トレーナーズを使う行動。
        choice: Choice,
    },
    /// 手番のプレイヤーが手札の `energy` を `to` につける前に、コインを投げる。オモテならつけ、ウラなら
    /// トラッシュする。
    AttachCoin { energy: CardIdx, to: CardIdx },
    /// 手札から同時につけるエネルギーについて、1 枚ごとにコインを投げる。
    AttachCoins {
        /// コインを投げるカード。
        energy: CardIdx,
        /// 次にコインを投げるカード。
        second: Option<CardIdx>,
        /// もうオモテが出たカード。
        passed: Option<CardIdx>,
        /// つける先のポケモン。
        to: CardIdx,
    },
    /// 進化する前の効果のあと、手番のプレイヤーが、手札の `card` を出して `target` を進化させる。カードは手札に
    /// あるまま、相手に見せてある。
    Evolve { card: CardIdx, target: CardIdx },
    /// 手番のプレイヤーがにげるために、バトルポケモンのエネルギーを 1 つずつ選んでトラッシュする。
    ///
    /// にげるプレイヤーは手番から導く。必要な数は、エネルギーをトラッシュすると変わりうるので、にげると
    /// 決めたときの数を持つ（ルミナスエネルギーは、ほかの特殊エネルギーがなくなるとすべてのタイプにもどり、
    /// ピクシーex「げつめんゾーン」でにげるためのエネルギーがなくなる）。
    RetreatEnergy {
        /// 必要な個数。
        cost: u8,
        /// これまでにトラッシュした個数。
        discarded: u8,
        /// これまでにトラッシュした枚数。前の版の保存データには無い。
        #[serde(default)]
        cards: u8,
    },
    /// 手番のプレイヤーが、にげたあとの新しいバトルポケモンをベンチから選び、入れ替える。
    RetreatSwitch,
    /// きぜつしたあと、空のバトル場に出すポケモンをベンチから選ぶ（#20）。
    /// 手番でないプレイヤーも選ぶので、プレイヤーを持つ。
    KnockedOutNewActive {
        /// 選ぶプレイヤー。
        player: PlayerId,
    },
    /// 番の中の行動のほかで得た機会の、宣言して使う特性を使う。
    DeclaredAbilities,
    /// 手札から進化させたか、ベンチに出したか、ベンチにもどったときに働くトリガーの前に、宣言して使う特性を
    /// 使うかを選ぶ。順番は、そのポケモンの持ち主が決める（公式 Q&A のロケット団のデンリュウ「ダークインパルス」と
    /// ヨルノズク「ほうせきさがし」、大口の沼とネオラントV「ルミナスサイン」）。進化させたとき以外は、順番で
    /// 結果が変わりうるときだけ聞く。
    DeclaredBeforeTriggers,
    /// 1 回目のワザのあと、ワザを 2 回連続で使えるポケモンが 2 回目を使うかを選ぶ。使えなければ何もしない。
    SecondAttack {
        /// 1 回目のワザを使ったポケモン。
        attacker: PokemonId,
        /// 1 回目が、自分のカードに書かれているワザか。
        own: bool,
    },
    /// 番を終える。番の終わりの効果とポケモンチェック（`checkup`）を積み、
    /// 終えてから [`TurnFrame::Ended`] へ進む。
    End,
    /// ポケモンチェックを終えたあと。相手の番へ進む。
    Ended,
}

/// 引いたカード 1 枚について聞いたあとに進むところ。`also` は、同時に引いた、まだ聞いていないカード。
fn after_drawn(also: Option<CardIdx>) -> TurnFrame {
    also.map_or(TurnFrame::Main, |card| TurnFrame::Drawn {
        card,
        also: None,
    })
}

impl TurnFrame {
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match *self {
            TurnFrame::Main => {
                let turn = state.turn().filter(|turn| !turn.ending)?;
                PendingDecision::new(
                    turn.player(),
                    DecisionKind::MainAction,
                    actions::main_actions(state, turn),
                    Picks::ONE,
                )
            }
            TurnFrame::Drawn { card, .. } => {
                let player = state.turn()?.player();
                let choices = play::drawn_choices(state, player, card);
                or_done(player, DecisionKind::DrawnCard { card }, choices)
            }
            TurnFrame::RetreatEnergy {
                cost,
                discarded,
                cards,
            } => {
                let player = state.turn()?.player();
                let (remaining, picks) =
                    actions::retreat_energy_choices(state, player, cost, discarded, cards)?;
                let choices = picks.choices(remaining)?;
                PendingDecision::new(player, DecisionKind::RetreatEnergy { cost }, choices, picks)
            }
            TurnFrame::RetreatSwitch => {
                let player = state.turn()?.player();
                new_active(state, player, NewActiveReason::Retreat)
            }
            TurnFrame::KnockedOutNewActive { player } => {
                new_active(state, player, NewActiveReason::KnockedOut)
            }
            // 聞かれなければ手札に使えるカードが無いと相手に分かるので、使えなくても、使わない選択だけで聞く。
            TurnFrame::DeclaredAbilities | TurnFrame::DeclaredBeforeTriggers => {
                let player = state.turn()?.player();
                if trigger::declared_in_public(state, player).is_empty() {
                    return None;
                }
                let mut choices = trigger::declared_choices(state, player, state.derived());
                choices.push(Choice::Done);
                PendingDecision::new(
                    player,
                    DecisionKind::DeclaredAbility,
                    choices,
                    Picks::up_to(1),
                )
            }
            TurnFrame::SecondAttack { attacker, own } => {
                let turn = state.turn()?;
                let choices = attack::second_attack_choices(state, turn, attacker, own);
                or_done(turn.player(), DecisionKind::SecondAttack, choices)
            }
            TurnFrame::ChooseCoin { player } => {
                let source = state.player_effects().coin_chooser(player)?;
                let prompt = EffectPrompt::CoinFace;
                let kind = DecisionKind::EffectChoice { source, prompt };
                let choices = (0..2).map(Choice::Option).collect();
                PendingDecision::new(state.turn()?.player(), kind, choices, Picks::ONE)
            }
            TurnFrame::Draw
            | TurnFrame::RetreatCoin { .. }
            | TurnFrame::TrainerCoin { .. }
            | TurnFrame::AttachCoin { .. }
            | TurnFrame::AttachCoins { .. }
            | TurnFrame::Evolve { .. }
            | TurnFrame::End
            | TurnFrame::Ended => None,
        }
    }

    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        let turn = state.turn().ok_or(InternalError::NotInTurn)?;
        match self {
            TurnFrame::Draw => {
                // 準備で裏向きに置いたポケモンは、公開してから継続効果が働くので、
                // 最初の番の山札を引く前に残り HP を確かめ、きぜつの処理を終えてからもう一度ここに来る。
                // 準備で表にしたポケモンや、番の終わりに切れた効果で働き始めた特性の順も、ここで決める。
                state.update_sheltered();
                state.update_ability_order();
                if knockout::any_knocked_out(state)? {
                    state.push_frame(Frame::Turn(TurnFrame::Draw));
                    knockout::check(state)?;
                    return Ok(Progress::Running);
                }
                let player = turn.player();
                let count = state.derived().turn_draw(player);
                // 「山札を引けない」番は、山札が無くても負けない（公式の記述なし）。
                if count == 0 {
                    state.push_frame(Frame::Turn(TurnFrame::Main));
                    return Ok(Progress::Running);
                }
                // 山札切れは番の最初に引くときだけ判定する（上級ガイド p.13、docs/design-effects.md 7.3）。
                let cannot_draw = state.zones(player).deck().is_empty().then_some(player);
                if let Some(progress) = conclude(state, cannot_draw)? {
                    return Ok(progress);
                }
                let hand = Location::new(player, Zone::Hand);
                let card = state.move_deck_top(player, hand)?;
                let mut also = None;
                for _ in 1..count {
                    if state.zones(player).deck().is_empty() {
                        break;
                    }
                    also = Some(state.move_deck_top(player, hand)?);
                }
                state.push_frame(Frame::Turn(
                    if state.catalog().traits_in_game().used_when_drawn {
                        TurnFrame::Drawn { card, also }
                    } else {
                        TurnFrame::Main
                    },
                ));
            }
            TurnFrame::Drawn { also, .. } => state.push_frame(Frame::Turn(after_drawn(also))),
            // 選ぶ効果がもう無ければ、ふつうに投げる。
            TurnFrame::ChooseCoin { .. } => {}
            TurnFrame::RetreatCoin { cost } => return actions::flip_to_retreat(state, cost),
            TurnFrame::TrainerCoin { choice } => return actions::flip_to_play(state, choice),
            TurnFrame::AttachCoin { energy, to } => {
                return actions::flip_to_attach(state, energy, to);
            }
            TurnFrame::AttachCoins {
                energy,
                second,
                passed,
                to,
            } => return actions::flip_to_attach_together(state, energy, second, passed, to),
            TurnFrame::Evolve { card, target } => {
                actions::evolve_from_hand(state, turn.player(), card, target)?;
                trigger::queue_moves(state);
            }
            // 選び終えて判断が自動で終わった。エネルギーが足りずに終わったのなら、
            // にげられるかの判定と食い違っている。
            TurnFrame::RetreatEnergy {
                cost, discarded, ..
            } => {
                if discarded < cost {
                    return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
                }
            }
            TurnFrame::Main if turn.ending => state.push_frame(Frame::Turn(TurnFrame::End)),
            // 番を終える行動はいつも選べ、ベンチにポケモンがいるときだけ新しいバトルポケモンを
            // 選ばせるので、判断を出せないのはルールの処理の不具合。
            TurnFrame::Main | TurnFrame::RetreatSwitch | TurnFrame::KnockedOutNewActive { .. } => {
                return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
            }
            // 使えるものが無い。
            TurnFrame::DeclaredAbilities => trigger::clear_opportunities(state),
            TurnFrame::DeclaredBeforeTriggers | TurnFrame::SecondAttack { .. } => {}
            // 番を終える行動でも、ワザのあとでも、ここを 1 度だけ通る。番の終わりの効果と
            // ポケモンチェックを行ってから、次の番へ進む（上級ガイド p.14、62）。
            TurnFrame::End => {
                state.push_frame(Frame::Turn(TurnFrame::Ended));
                state.push_frame(Frame::Checkup(CheckupFrame::new()));
            }
            TurnFrame::Ended => {
                // ポケモンチェックで働いた効果がかけた「この番」の効果も、次の番へ持ち越さない。
                state.end_effects(turn.number_nonzero());
                let next = turn.next().ok_or(InternalError::TurnOverflow)?;
                if turn.extra_turn {
                    state.skip_turn_after(turn);
                }
                state.emit(Event::TurnEnded {
                    player: turn.player(),
                });
                state.begin_turn(next);
            }
        }
        Ok(Progress::Running)
    }

    /// 選んだカードの行き先。
    pub(crate) fn choice_purpose(&self, state: &GameState) -> Option<ChoicePurpose> {
        match *self {
            TurnFrame::RetreatEnergy { .. } => {
                let decision = self.decision(state)?;
                let choices = decision.choices().iter();
                let by_choice: Vec<Purpose> = choices
                    .map(|&choice| {
                        if let Choice::Card(energy) = choice {
                            actions::retreat_energy_purpose(state, decision.player(), energy)
                        } else {
                            Purpose::Unknown
                        }
                    })
                    .collect();
                Some(ChoicePurpose::by_choice_of(by_choice).unless_the_same())
            }
            TurnFrame::Draw
            | TurnFrame::Drawn { .. }
            | TurnFrame::Main
            | TurnFrame::ChooseCoin { .. }
            | TurnFrame::RetreatCoin { .. }
            | TurnFrame::TrainerCoin { .. }
            | TurnFrame::AttachCoin { .. }
            | TurnFrame::AttachCoins { .. }
            | TurnFrame::Evolve { .. }
            | TurnFrame::RetreatSwitch
            | TurnFrame::KnockedOutNewActive { .. }
            | TurnFrame::DeclaredAbilities
            | TurnFrame::DeclaredBeforeTriggers
            | TurnFrame::SecondAttack { .. }
            | TurnFrame::End
            | TurnFrame::Ended => None,
        }
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        match self {
            TurnFrame::Main => actions::answer_main(state, choice),
            TurnFrame::Drawn { also, .. } if choice == Choice::Done => {
                state.push_frame(Frame::Turn(after_drawn(also)));
                Ok(())
            }
            TurnFrame::Drawn { also, .. } => {
                let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
                play::use_drawn(state, player, choice)?;
                // 使い終えたら、もう 1 枚について聞いてから、番の中の行動に進む。
                if also.is_some() {
                    for frame in state.frames_mut() {
                        if matches!(frame, Frame::Turn(TurnFrame::Main)) {
                            *frame = Frame::Turn(after_drawn(also));
                        }
                    }
                }
                Ok(())
            }
            TurnFrame::RetreatEnergy {
                cost,
                discarded,
                cards,
            } => actions::answer_retreat_energy(state, cost, discarded, cards, choice),
            TurnFrame::RetreatSwitch => {
                let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
                actions::answer_new_active(state, player, NewActiveReason::Retreat, choice)
            }
            TurnFrame::KnockedOutNewActive { player } => {
                actions::answer_new_active(state, player, NewActiveReason::KnockedOut, choice)
            }
            frame @ (TurnFrame::DeclaredAbilities | TurnFrame::DeclaredBeforeTriggers) => {
                actions::answer_declared(state, frame, choice)
            }
            TurnFrame::SecondAttack { .. } => actions::answer_second_attack(state, choice),
            TurnFrame::ChooseCoin { player } => {
                let face = if choice == Choice::Option(0) {
                    CoinFace::Heads
                } else if choice == Choice::Option(1) {
                    CoinFace::Tails
                } else {
                    return Err(InternalError::UnexpectedChoice(choice));
                };
                state.choose_coin(player, face);
                Ok(())
            }
            TurnFrame::Draw
            | TurnFrame::RetreatCoin { .. }
            | TurnFrame::TrainerCoin { .. }
            | TurnFrame::AttachCoin { .. }
            | TurnFrame::AttachCoins { .. }
            | TurnFrame::Evolve { .. }
            | TurnFrame::End
            | TurnFrame::Ended => Err(InternalError::UnexpectedChoice(choice)),
        }
    }
}

/// `choices` から 1 つを選ぶか、選ばずに進む判断。`choices` が空なら `None`。
fn or_done(player: PlayerId, kind: DecisionKind, choices: Vec<Choice>) -> Option<PendingDecision> {
    let picks = Picks::up_to(1);
    PendingDecision::new(player, kind, picks.choices(choices)?, picks)
}

/// `player` の新しいバトルポケモンをベンチから選ぶ判断。きぜつのあとは、相手が選ぶことがある
/// （[`Effect::ChooseNextActive`](crate::effect::Effect::ChooseNextActive)）。
fn new_active(
    state: &GameState,
    player: PlayerId,
    reason: NewActiveReason,
) -> Option<PendingDecision> {
    let by_opponent =
        reason == NewActiveReason::KnockedOut && state.zones(player).next_active_by_opponent();
    PendingDecision::new(
        if by_opponent {
            player.opponent()
        } else {
            player
        },
        DecisionKind::NewActive { reason },
        actions::new_active_choices(state, player),
        Picks::ONE,
    )
}

impl TurnFrame {
    /// 盤面から導く値と食い違っていないか。にげるためにトラッシュした枚数は、必要な個数を超えない。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        match *self {
            TurnFrame::RetreatEnergy {
                cost,
                discarded,
                cards,
            } => {
                if discarded > 0 {
                    // トラッシュし始めたあとは、今の必要な数と比べられない。
                    cards <= discarded.min(cost)
                } else {
                    let turn = state.turn();
                    turn.is_some_and(|turn| {
                        actions::retreat_cost(state, turn.player()) == Some(cost)
                    })
                }
            }
            TurnFrame::ChooseCoin { player } => {
                state.player_effects().coin_chooser(player).is_some()
            }
            TurnFrame::RetreatCoin { cost } => {
                let turn = state.turn();
                turn.is_some_and(|turn| actions::retreat_cost(state, turn.player()) == Some(cost))
            }
            // 手札にあるトレーナーズを使う行動だけを持つ。
            TurnFrame::TrainerCoin { choice } => state.turn().is_some_and(|turn| {
                actions::trainer_to_play(state, choice)
                    .is_some_and(|card| state.zones(turn.player()).hand().contains(&card))
            }),
            TurnFrame::AttachCoin { energy, to } => state.turn().is_some_and(|turn| {
                let zones = state.zones(turn.player());
                zones.hand().contains(&energy) && zones.find_pokemon(to).is_some()
            }),
            TurnFrame::AttachCoins {
                energy,
                second,
                passed,
                to,
            } => state.turn().is_some_and(|turn| {
                let zones = state.zones(turn.player());
                let mut others = second.into_iter().chain(passed);
                zones.hand().contains(&energy)
                    && others.all(|card| card != energy && zones.hand().contains(&card))
                    && zones.find_pokemon(to).is_some()
            }),
            TurnFrame::Evolve { card, target } => state.turn().is_some_and(|turn| {
                let zones = state.zones(turn.player());
                zones.hand().contains(&card) && zones.find_pokemon(target).is_some()
            }),
            TurnFrame::Drawn { card, also } => state.turn().is_some_and(|turn| {
                let hand = state.zones(turn.player()).hand();
                hand.contains(&card) && also.is_none_or(|also| hand.contains(&also))
            }),
            TurnFrame::Draw
            | TurnFrame::Main
            | TurnFrame::RetreatSwitch
            | TurnFrame::KnockedOutNewActive { .. }
            | TurnFrame::DeclaredAbilities
            | TurnFrame::DeclaredBeforeTriggers
            | TurnFrame::SecondAttack { .. }
            | TurnFrame::End
            | TurnFrame::Ended => true,
        }
    }
}

impl GameState {
    /// 準備を終え、先攻 `first` の最初の番を始める。
    pub(crate) fn start_first_turn(&mut self, first: PlayerId) {
        self.begin_turn(TurnInfo::first_turn(first));
    }

    /// `turn` を始め、最初に山札を引く。
    fn begin_turn(&mut self, turn: TurnInfo) {
        self.set_turn(turn);
        self.used_abilities_mut().clear();
        trigger::clear_opportunities(self);
        self.emit(Event::TurnStarted {
            number: turn.number(),
            player: turn.player(),
        });
        self.push_frame(Frame::Turn(TurnFrame::Draw));
    }

    /// 今の番に、スタジアム `card` の「自分の番ごとに1回」の効果を使ったことを記録する。
    pub(crate) fn mark_stadium_effect_used(&mut self, card: CardIdx) -> Result<(), InternalError> {
        let mut turn = self.turn().ok_or(InternalError::NotInTurn)?;
        turn.used.stadium_effect = Some(card);
        self.set_turn(turn);
        Ok(())
    }

    /// 今の番を、ほかの行動をせずに終える。きぜつの確認などを終えてから、番の終わりに進む。
    pub(crate) fn end_turn_early(&mut self) -> Result<(), InternalError> {
        let mut turn = self.turn().ok_or(InternalError::NotInTurn)?;
        turn.ending = true;
        self.set_turn(turn);
        Ok(())
    }

    /// 場のポケモンが `card` に進化したあとに呼ぶ。「このポケモンになったとき」の決まりを行う。
    pub(crate) fn apply_rules_on_evolving(&mut self, card: CardIdx) -> Result<(), InternalError> {
        self.heal_on_evolving(card)?;
        self.end_turn_by_mega_evolution(card)
    }

    /// 「このポケモンになったとき、このポケモンのHPをすべて回復する」（「Θマックス」）。
    fn heal_on_evolving(&mut self, card: CardIdx) -> Result<(), InternalError> {
        let Some(id) = self.card(card).map(CardInstance::id) else {
            return Ok(());
        };
        let mut passives = self.catalog().ancient_trait(id).iter();
        if !passives.any(|passive| passive.effect == ContinuousEffect::HealsOnEvolving) {
            return Ok(());
        }
        let values = self.derived().pokemon(card);
        if !values.is_some_and(PokemonDerived::cannot_heal) {
            self.heal(card, DamageCounters(u16::MAX))?;
        }
        Ok(())
    }

    /// 手番のプレイヤーのM進化ポケモンなら、番を終える（カードの
    /// ルール「M進化ポケモンになったとき、自分の番は終わる。」）。終わるかは進化した時点で決まり（公式 Q&A の
    /// フーディンソウルリンクとジュペッタ「どうぐかくし」）、途中の効果は最後まで行う（ポケモンブリーダーの育成）。
    fn end_turn_by_mega_evolution(&mut self, card: CardIdx) -> Result<(), InternalError> {
        let Some(instance) = self.card(card) else {
            return Ok(());
        };
        let (id, owner) = (instance.id(), instance.owner());
        let catalog = self.catalog();
        let is_mega = matches!(
            catalog.kind(id),
            Some(CardKind::Pokemon {
                stage: Stage::Mega,
                ..
            })
        );
        if !is_mega || self.turn().map(TurnInfo::player) != Some(owner) {
            return Ok(());
        }
        let values = self.derived().pokemon(card);
        if values.is_some_and(|values| values.turn_continues_on_evolving_into(catalog, id)) {
            return Ok(());
        }
        self.end_turn_early()
    }

    /// 今の番が終わったら、手番のプレイヤーがもう 1 回番を行うようにする。
    pub(crate) fn grant_extra_turn(&mut self) -> Result<(), InternalError> {
        let mut turn = self.turn().ok_or(InternalError::NotInTurn)?;
        turn.extra_turn = true;
        self.set_turn(turn);
        Ok(())
    }

    /// 今の番に `action` を使ったことを記録する。
    pub(crate) fn mark_used(&mut self, action: OncePerTurn) -> Result<(), InternalError> {
        let mut turn = self.turn().ok_or(InternalError::NotInTurn)?;
        turn.mark_used(action);
        self.set_turn(turn);
        Ok(())
    }

    /// 番の中か、番の後のポケモンチェックか。準備の間は番の中とする。
    pub(crate) fn phase(&self) -> Phase {
        self.turn().map_or(Phase::Turn, TurnInfo::phase)
    }
}

#[cfg(test)]
mod tests;
