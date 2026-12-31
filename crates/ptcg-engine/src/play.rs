//! トレーナーズと起動の特性を使う（上級ガイド p.7、9〜11、56〜58、docs/design-effects.md 2.1）。
//!
//! 番の中の行動の一覧に出すかの判定（回数の制限、使える条件、コスト、使っても何も変わらない
//! と分かっているか）と、使ったあとの処理（コストを払い、効果を解決し、使ったカードを
//! トラッシュする）を持つ。手札のカードの種類ごとの処理は `trainer`、特性は `ability` が持つ。

mod ability;
mod outside;
mod trainer;

use serde::{Deserialize, Serialize};

use crate::applied::Origin;
use crate::attachment;
use crate::card::CardInstance;
use crate::catalog::{EffectSlot, UseCost, UseEffect, UseFrom};
use crate::config::RuleSet;
use crate::decision::{
    AbortReason, Choice, DecisionKind, EffectPrompt, InternalError, Outcome, PendingDecision, Picks,
};
use crate::effect::{
    CardFilter, ChoicePurpose, Effect, EffectFrame, Purpose, cabt_condition_holds,
    cabt_skips_check, can_enter_bench, holds_when_playing, may_change,
};
use crate::ids::{AbilityIndex, CardId, CardIdx, PlayerId, PokemonId};
use crate::knockout::KnockOutFrame;
use crate::stack::{Frame, Progress};
use crate::state::GameState;
use crate::trigger;
use crate::turn::TurnFrame;
use crate::zones::{Location, Zone};

pub(crate) use ability::{
    ability_choices, benched_from_hand, hand_ability_choices, is_declared, use_ability,
};
pub(crate) use outside::{
    discard_choices, drawn_choices, has_use_as_prize, prize_choices, use_drawn, use_in_discard,
    use_prize,
};
pub(crate) use trainer::{
    PlayWay, add_hand_choices, attach_tool, has_room_for_tool, play, played_together,
    replace_stadium, stadium_choice, supporter_usable, trainer_effect_usable, trainer_usage,
    use_stadium, use_supporter,
};

/// 使うときの処理の 1 段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum PlayFrame {
    /// コストとして、`player` の手札から `filter` のカードを 1 枚ずつ選んで、トラッシュするかロストゾーンに置く。
    PayCost {
        /// 使うトレーナーズか、特性を持つポケモンのカード。
        source: CardIdx,
        /// コストを払うプレイヤー。
        player: PlayerId,
        /// トラッシュできるカード。
        filter: CardFilter,
        /// トラッシュする枚数。
        count: u8,
        /// これまでにトラッシュした枚数。
        paid: u8,
        /// トラッシュせず、ロストゾーンに置くか。
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        lose: bool,
    },
    /// `energy` を番の中の行動でポケモンにつけるとき、同時につけるもう 1 枚を選ぶ。選ばなくてもよい。
    ChooseSecondEnergy {
        /// つけるエネルギー。
        energy: CardIdx,
        /// つけるポケモンのいちばん上のカード。
        to: CardIdx,
    },
    /// 手札からトラッシュするコストを払ったエネルギーを、番の中の行動でポケモンにつける。
    AttachEnergy {
        /// つけるエネルギー。
        energy: CardIdx,
        /// 同時につけるもう 1 枚。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        second: Option<CardIdx>,
        /// つけるポケモンのいちばん上のカード。
        to: CardIdx,
    },
    /// 効果を解決し終えたグッズかサポート `card` を、持ち主のトラッシュへ移す。
    Discard {
        /// 使ったカード。
        card: CardIdx,
    },
    /// 番のはじめに引いたかサイドからとって、特性を使ったポケモンが、場に出るなどして動いていなければ、手札に加える。
    AddToHand {
        /// 特性を使ったカード。
        card: CardIdx,
    },
}

impl PlayFrame {
    /// 使っているカード。両者が見ている。
    pub(crate) fn card(&self) -> CardIdx {
        match *self {
            PlayFrame::PayCost { source, .. } => source,
            PlayFrame::ChooseSecondEnergy { energy, .. }
            | PlayFrame::AttachEnergy { energy, .. } => energy,
            PlayFrame::Discard { card } | PlayFrame::AddToHand { card } => card,
        }
    }

    /// `viewer` に見えないカードから、コストを選んでいる途中か。
    pub(crate) fn hides_choice_from(&self, state: &GameState, viewer: PlayerId) -> bool {
        match *self {
            PlayFrame::PayCost { player, .. } => {
                let hand = state.zones(player).hand();
                hand.iter().any(|&card| !state.is_known(card, viewer))
            }
            PlayFrame::ChooseSecondEnergy { energy, .. } => {
                let owner = state.card(energy).map(CardInstance::owner);
                let mut hands = owner
                    .into_iter()
                    .flat_map(|owner| state.zones(owner).hand());
                hands.any(|&card| !state.is_known(card, viewer))
            }
            PlayFrame::AttachEnergy { .. }
            | PlayFrame::Discard { .. }
            | PlayFrame::AddToHand { .. } => false,
        }
    }

    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match *self {
            PlayFrame::PayCost {
                source,
                player,
                ref filter,
                count,
                paid,
                ..
            } => {
                let picks = Picks::exactly(count).with_picked(paid)?;
                let mut cards = cost_cards(state, player, filter, Some(source));
                cards.retain(|&card| !is_being_attached(state, card));
                let choices = picks.choices(
                    state
                        .distinct_cards(&cards, |_| true)
                        .into_iter()
                        .map(Choice::Card)
                        .collect(),
                )?;
                PendingDecision::new(
                    player,
                    DecisionKind::UseCost { source, count },
                    choices,
                    picks,
                )
            }
            PlayFrame::ChooseSecondEnergy { energy, to } => {
                let player = state.card(energy)?.owner();
                let cards = attachment::second_energies(state, player, energy, to);
                let cards = state.distinct_cards(&cards, |_| true).into_iter();
                let picks = Picks::up_to(1);
                let choices = picks.choices(cards.map(Choice::Card).collect())?;
                let kind = DecisionKind::EffectChoice {
                    source: to,
                    prompt: EffectPrompt::Cards,
                };
                PendingDecision::new(player, kind, choices, picks)
            }
            PlayFrame::AttachEnergy { .. }
            | PlayFrame::Discard { .. }
            | PlayFrame::AddToHand { .. } => None,
        }
    }

    /// 選んだカードの行き先。
    pub(crate) fn choice_purpose(&self) -> Option<ChoicePurpose> {
        match *self {
            PlayFrame::PayCost { lose, .. } => Some(ChoicePurpose::only(if lose {
                Purpose::ToLostZone
            } else {
                Purpose::Discard
            })),
            PlayFrame::ChooseSecondEnergy { .. } => Some(ChoicePurpose::only(Purpose::Attach)),
            PlayFrame::AttachEnergy { .. }
            | PlayFrame::Discard { .. }
            | PlayFrame::AddToHand { .. } => None,
        }
    }

    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self {
            // 払える場合だけ使えるので、払い終えずに判断が終わったのは食い違い。
            PlayFrame::PayCost { count, paid, .. } => {
                if paid != count {
                    return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
                }
            }
            // もう 1 枚を選べなくなっていれば、1 枚だけをつける。
            PlayFrame::ChooseSecondEnergy { energy, to } => attach(state, energy, None, to)?,
            PlayFrame::AttachEnergy { energy, second, to } => {
                let turn = state.turn().ok_or(InternalError::NotInTurn)?;
                let energies = std::iter::once(energy).chain(second);
                crate::turn::attach_from_hand(state, turn.player(), energies, to)?;
                trigger::queue_moves(state);
            }
            PlayFrame::Discard { card } => finish_using(state, card, Zone::Discard)?,
            PlayFrame::AddToHand { card } => finish_using(state, card, Zone::Hand)?,
        }
        Ok(Progress::Running)
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        if let PlayFrame::ChooseSecondEnergy { energy, to } = self {
            let second = if let Choice::Card(card) = choice {
                Some(card)
            } else if choice == Choice::Done {
                None
            } else {
                return Err(InternalError::UnexpectedChoice(choice));
            };
            return attach(state, energy, second, to);
        }
        let PlayFrame::PayCost {
            source,
            player,
            filter,
            count,
            paid,
            lose,
        } = self
        else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        let Choice::Card(card) = choice else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        let to = if lose { Zone::LostZone } else { Zone::Discard };
        state.move_card(
            card,
            Location::new(player, Zone::Hand),
            Location::new(player, to),
        )?;
        // 判断は払い終える前にだけ出すので、あふれない。
        state.push_frame(Frame::Play(PlayFrame::PayCost {
            source,
            player,
            filter,
            count,
            paid: paid.saturating_add(1),
            lose,
        }));
        Ok(())
    }

    /// 盤面と食い違っていないか。払った数がコストを超えていれば食い違い。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        match *self {
            PlayFrame::PayCost {
                source,
                player,
                ref filter,
                count,
                paid,
                lose,
            } => {
                let cost = if lose {
                    UseCost::LoseFromHand { count }
                } else {
                    let filter = filter.clone();
                    UseCost::DiscardFromHand { filter, count }
                };
                // 手札からエネルギーをつけるコスト。効果でつけることもある。
                let attaching = state.zones(player).hand().contains(&source)
                    && !lose
                    && attachment::hand_cost(state, source) == count;
                paid <= count
                    && (attaching
                        || state.turn().is_some_and(|turn| turn.player() == player)
                            && source_costs(state, player, source).contains(&cost))
            }
            PlayFrame::ChooseSecondEnergy { energy, to } => can_be_attached(state, energy, to),
            PlayFrame::AttachEnergy { energy, second, to } => {
                let second = second
                    .is_none_or(|second| second != energy && can_be_attached(state, second, to));
                second && can_be_attached(state, energy, to)
            }
            PlayFrame::Discard { card } | PlayFrame::AddToHand { card } => {
                state.card(card).is_some()
            }
        }
    }
}

/// 手番のプレイヤーが、手札の `energy` を自分の場の `to` につけようとしているとして、食い違っていないか。
fn can_be_attached(state: &GameState, energy: CardIdx, to: CardIdx) -> bool {
    state.turn().is_some_and(|turn| {
        let zones = state.zones(turn.player());
        zones.hand().contains(&energy) && zones.field().any(|pokemon| pokemon.card() == to)
    })
}

/// 手札の `card` が、コストを払ったあとでつけるエネルギーか。コストには選べない。
fn is_being_attached(state: &GameState, card: CardIdx) -> bool {
    state.has_frame(|frame| {
        matches!(frame, Frame::Play(PlayFrame::AttachEnergy { energy, second, .. })
            if *energy == card || *second == Some(card))
    })
}

/// 番の中の行動で、`player` の手札の `energy` を `to` につけ始める。同時にもう 1 枚つけられるなら、先に選ぶ。
pub(crate) fn start_attaching(
    state: &mut GameState,
    player: PlayerId,
    energy: CardIdx,
    to: CardIdx,
) {
    if attachment::second_energies(state, player, energy, to).is_empty() {
        attach_together(state, player, energy, None, to);
    } else {
        state.push_frame(Frame::Play(PlayFrame::ChooseSecondEnergy { energy, to }));
    }
}

/// 選んだエネルギーをつける。
fn attach(
    state: &mut GameState,
    energy: CardIdx,
    second: Option<CardIdx>,
    to: CardIdx,
) -> Result<(), InternalError> {
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    if let Some(second) = second {
        state.reveal(second, player.opponent())?;
    }
    if state.derived().energy_coin(player).is_some() {
        state.push_frame(Frame::Turn(TurnFrame::AttachCoins {
            energy,
            second,
            passed: None,
            to,
        }));
    } else {
        attach_together(state, player, energy, second, to);
    }
    Ok(())
}

/// `energy` と `second` をつけるためのコストを払ってから、同時につける。
pub(crate) fn attach_together(
    state: &mut GameState,
    player: PlayerId,
    energy: CardIdx,
    second: Option<CardIdx>,
    to: CardIdx,
) {
    state.push_frame(Frame::Play(PlayFrame::AttachEnergy { energy, second, to }));
    // あとに積むものを先に行う。
    for card in second.into_iter().chain([energy]) {
        if attachment::hand_cost(state, card) > 0 {
            state.push_frame(attachment_cost(state, player, card));
        }
    }
}

/// `player` の手札のエネルギー `energy` をつけるために、手札からトラッシュするフレーム。
pub(crate) fn attachment_cost(state: &GameState, player: PlayerId, energy: CardIdx) -> Frame {
    Frame::Play(PlayFrame::PayCost {
        source: energy,
        player,
        filter: CardFilter::Any,
        count: attachment::hand_cost(state, energy),
        paid: 0,
        lose: false,
    })
}

/// 使い終えた `card` を `to` へ動かす。効果でほかの領域へ動いていれば、そのままにする。
fn finish_using(state: &mut GameState, card: CardIdx, to: Zone) -> Result<(), InternalError> {
    let owner = state
        .card(card)
        .ok_or(crate::state::ZoneError::UnknownCard(card))?
        .owner();
    if state.zones(owner).contains(Zone::Playing, card) {
        let playing = Location::new(owner, Zone::Playing);
        state.move_card(card, playing, Location::new(owner, to))?;
    }
    Ok(())
}

/// `player` が使っている出どころ `source` のコスト。使っているグッズ・サポートか場のスタジアムなら
/// そのコスト、場のポケモンなら起動の特性のコスト、トラッシュのカードなら、そこで使う効果のコスト。
fn source_costs(state: &GameState, player: PlayerId, source: CardIdx) -> Vec<UseCost> {
    let zones = state.zones(player);
    let Some(id) = state.card(source).map(|card| card.id()) else {
        return Vec::new();
    };
    let is_stadium = PlayerId::ALL
        .into_iter()
        .any(|owner| state.zones(owner).stadium() == Some(source));
    if zones.playing().contains(&source) || is_stadium {
        return state
            .catalog()
            .trainer_effect(id)
            .and_then(|usage| usage.cost.clone())
            .into_iter()
            .collect();
    }
    if let Some(pokemon) = zones.field().find(|pokemon| pokemon.card() == source) {
        let ids = state
            .text_cards(pokemon)
            .filter_map(|card| state.card(card));
        return ids
            .flat_map(|card| state.catalog().abilities(card.id()))
            .filter_map(|ability| ability.activated.as_ref()?.usage.cost.clone())
            .collect();
    }
    if zones.discard().contains(&source) {
        let catalog = state.catalog();
        let abilities = catalog.abilities(id).iter();
        return abilities
            .filter_map(|ability| ability.used_from(UseFrom::Discard))
            .chain(catalog.trainer_effect_from(id, UseFrom::Discard))
            .filter_map(|usage| usage.cost.clone())
            .collect();
    }
    Vec::new()
}

/// 使う人と、効果の出どころ。
#[derive(Debug, Clone, Copy)]
struct User {
    player: PlayerId,
    /// 特性を持つポケモン。トレーナーズなら `None`。
    pokemon: Option<PokemonId>,
    /// 場に無いカードを使うなら、そのカード。手札にあれば、使うときには離れている。場の特性なら `None`。
    playing: Option<CardIdx>,
    /// 効果の書かれたカードと、その中の位置。
    text: (CardId, EffectSlot),
}

/// `usage` を今使えるか。使える条件を満たし、コストを払え、使っても何も変わらないと
/// 分かってはいない（上級ガイド p.7、9〜11）。互換モードでは、C++ 版の条件があれば、コストのほかはそれだけを確かめる。
fn usable(state: &GameState, usage: &UseEffect, user: User) -> bool {
    let User {
        player,
        pokemon,
        playing,
        text,
    } = user;
    let payable = || {
        let cost = usage.cost.as_ref();
        cost.is_none_or(|cost| can_pay(state, cost, user))
    };
    if let Some(holds) = cabt_condition_holds(state, text, player, pokemon, playing) {
        return holds && payable();
    }
    let cost = usage.cost.as_ref();
    holds_when_playing(state, &usage.condition, player, pokemon, playing)
        && payable()
        && (matches!(usage.cost, Some(UseCost::BenchThis | UseCost::ActiveThis))
            || rule_skips_check(state, usage)
            || may_change(state, &usage.effect, player, pokemon, playing, cost))
}

/// 設定のルールで、何も変わらないと分かっていても `usage` を使えるか
/// （docs/design.md 7 章「C++ 版との互換モード」）。
fn rule_skips_check(state: &GameState, usage: &UseEffect) -> bool {
    match state.config().rules {
        RuleSet::Official => false,
        RuleSet::CabtCompatible => cabt_skips_check(usage),
    }
}

fn can_pay(state: &GameState, cost: &UseCost, user: User) -> bool {
    match cost {
        UseCost::DiscardFromHand { filter, count } => {
            cost_cards(state, user.player, filter, user.playing).len() >= usize::from(*count)
        }
        UseCost::LoseFromHand { count } => {
            cost_cards(state, user.player, &CardFilter::Any, user.playing).len()
                >= usize::from(*count)
        }
        UseCost::KnockOutThis => user.pokemon.is_some(),
        UseCost::DiscardThis | UseCost::LoseThis => user.playing.is_some(),
        UseCost::BenchThis | UseCost::ActiveThis => user.playing.is_some_and(|card| {
            state.zones(user.player).bench_room() > 0
                && can_enter_bench(state, card, None)
                && state.derived().may_play_card(state, user.player, card)
        }),
    }
}

/// `player` の手札のうち、コストとしてトラッシュできるカード。`playing` は除く。
fn cost_cards(
    state: &GameState,
    player: PlayerId,
    filter: &CardFilter,
    playing: Option<CardIdx>,
) -> Vec<CardIdx> {
    state
        .zones(player)
        .hand()
        .iter()
        .copied()
        .filter(|&card| Some(card) != playing && crate::effect::matches_filter(state, card, filter))
        .collect()
}

/// `usage` のうち、使い始めてからも要る効果とコスト。条件はもう確かめてあるので、写さない。
fn effect_and_cost(usage: &UseEffect) -> (Effect, Option<UseCost>) {
    (usage.effect.clone(), usage.cost.clone())
}

/// 効果 `effect` を、コスト `cost` で使い始める。コストを払い、効果を解決し、`after` を行い、きぜつを確かめてから、
/// 番の中の行動を選ぶところにもどる。
fn start(
    state: &mut GameState,
    (effect, cost): (Effect, Option<UseCost>),
    origin: Origin,
    player: PlayerId,
    after: impl IntoIterator<Item = PlayFrame>,
) -> Result<(), InternalError> {
    // このカードを場に出すコストは、「このポケモン」を決める前に払う。
    let hand = Location::new(player, Zone::Hand);
    match cost {
        Some(UseCost::BenchThis) => {
            state.move_card(origin.card(), hand, Location::new(player, Zone::Bench))?;
        }
        Some(UseCost::ActiveThis) => state.enter_active(player, origin.card())?,
        Some(
            UseCost::DiscardFromHand { .. }
            | UseCost::LoseFromHand { .. }
            | UseCost::KnockOutThis
            | UseCost::DiscardThis
            | UseCost::LoseThis,
        )
        | None => {}
    }
    // 相手が出したスタジアムの効果も、使う人から見て「自分」と読む。
    let effect = EffectFrame::new(state, effect, origin)?.used_by(player);
    let cost = match cost {
        Some(UseCost::DiscardFromHand { filter, count }) => Some(PlayFrame::PayCost {
            source: origin.card(),
            player,
            filter,
            count,
            paid: 0,
            lose: false,
        }),
        Some(UseCost::LoseFromHand { count }) => Some(PlayFrame::PayCost {
            source: origin.card(),
            player,
            filter: CardFilter::Any,
            count,
            paid: 0,
            lose: true,
        }),
        // きぜつの処理は、効果のあとに積む確認で行う。
        Some(UseCost::KnockOutThis) => {
            state.knock_out(origin.card())?;
            None
        }
        Some(UseCost::DiscardThis) => {
            state.move_card(origin.card(), hand, Location::new(player, Zone::Discard))?;
            None
        }
        Some(UseCost::LoseThis) => {
            state.move_card(origin.card(), hand, Location::new(player, Zone::LostZone))?;
            None
        }
        Some(UseCost::BenchThis | UseCost::ActiveThis) | None => None,
    };
    let frames = cost
        .map(Frame::Play)
        .into_iter()
        .chain([Frame::Effect(effect)])
        .chain(after.into_iter().map(Frame::Play))
        .chain([
            Frame::KnockOut(KnockOutFrame::Check),
            Frame::Turn(crate::turn::TurnFrame::Main),
        ]);
    state.push_frames(frames.collect::<Vec<_>>().into_iter());
    Ok(())
}

/// 今の番に使った特性。起動の特性と、宣言して使う特性を記録する。番の始めに空にする。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct UsedAbilities(Vec<AbilityUse>);

/// 使った特性 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct AbilityUse {
    player: PlayerId,
    /// 使ったポケモン。手札かトラッシュで使ったなら `None`。
    pokemon: Option<PokemonId>,
    /// 特性を持っていたカード。進化したポケモンの特性は、別の特性として数える。
    card: CardIdx,
    ability: AbilityIndex,
}

impl UsedAbilities {
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// `player` が使った特性の、ポケモン、特性を持っていたカード、特性の並び順。使った順。
    pub(crate) fn by_player(
        &self,
        player: PlayerId,
    ) -> impl Iterator<Item = (Option<PokemonId>, CardIdx, AbilityIndex)> + '_ {
        self.0
            .iter()
            .filter(move |used| used.player == player)
            .map(|used| (used.pokemon, used.card, used.ability))
    }

    /// 使った特性を持っていたカード。
    pub(crate) fn cards(&self) -> impl Iterator<Item = CardIdx> + '_ {
        self.0.iter().map(|used| used.card)
    }

    /// 場に無い `card` で使った特性のうち、`forgets` を満たすものの記録を消す。
    pub(crate) fn forget_out_of_play(
        &mut self,
        card: CardIdx,
        forgets: impl Fn(AbilityIndex) -> bool,
    ) {
        self.0
            .retain(|used| used.pokemon.is_some() || used.card != card || !forgets(used.ability));
    }

    /// 場に無い `card` の `ability` 番目の特性を使ったか。
    pub(crate) fn used_out_of_play(&self, card: CardIdx, ability: AbilityIndex) -> bool {
        let mut used = self.0.iter();
        used.any(|used| used.pokemon.is_none() && used.card == card && used.ability == ability)
    }

    /// `player` が、場のポケモン `pokemon`（いちばん上のカードが `card`）か、手札かトラッシュの `card` の `ability` 番目の特性を
    /// 使ったと記録する。
    pub(crate) fn record(
        &mut self,
        player: PlayerId,
        pokemon: Option<PokemonId>,
        card: CardIdx,
        ability: AbilityIndex,
    ) {
        self.0.push(AbilityUse {
            player,
            pokemon,
            card,
            ability,
        });
    }
}

#[cfg(test)]
mod tests;
