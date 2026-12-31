//! 手札のトレーナーズを使う：グッズ、サポート、スタジアム、ポケモンのどうぐ（上級ガイド p.10〜11）。

use std::ops::Deref;

use crate::applied::Origin;
use crate::attachment::{can_attach, is_flare_gear};
use crate::card::CardInstance;
use crate::catalog::{CardKind, ContinuousEffect, EffectSlot, FirstTurn, TrainerKind, UseEffect};
use crate::decision::{Choice, InternalError};
use crate::derived::Derived;
use crate::effect::{Effect, EffectFrame, Expr, PlayerSpec, effect_with_cost};
use crate::event::Event;
use crate::history::Happening;
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::knockout::KnockOutFrame;
use crate::stack::Frame;
use crate::state::{GameState, ZoneError};
use crate::trigger;
use crate::turn::{OncePerTurn, TurnFrame, TurnInfo};
use crate::zones::{FieldPokemon, Location, Zone};

use super::{PlayFrame, User, effect_and_cost, start, usable};

/// 手札のトレーナーズ `card`（種類は `kind`）で選べる行動。
pub(crate) fn hand_choices(
    state: &GameState,
    turn: TurnInfo,
    derived: &Derived,
    card: CardIdx,
    kind: TrainerKind,
) -> Vec<Choice> {
    let player = turn.player();
    // 「手札から●●を出して使えない」はプレイヤーが受ける（上級ガイド p.37）。
    if !derived.may_play(player, kind) || !derived.may_play_card(state, player, card) {
        return Vec::new();
    }
    let playable = match kind {
        TrainerKind::Item => {
            let Some(usage) = trainer_usage(state, card) else {
                return Vec::new();
            };
            let mut choices = Vec::new();
            if usable_from_hand(state, player, card, &usage) {
                choices.push(Choice::Play { card });
            }
            if let Some(usage) = &usage.or_together
                && usable_from_hand(state, player, card, usage)
            {
                choices.push(Choice::PlayTogether { card });
            }
            return choices;
        }
        // サポートは番に 1 枚で、先攻の最初の番は、使えると書かれたカードのほかは使えない
        // （上級ガイド p.10）。
        TrainerKind::Supporter => {
            (!turn.is_first_players_first_turn() || allowed_on_first_turn(state, card))
                && supporters_left(state, turn, player)
                && trainer_usage(state, card)
                    .is_some_and(|usage| usable_from_hand(state, player, card, &usage))
        }
        TrainerKind::Stadium => {
            let playable = stadium_may_enter(state, turn, card)
                && !same_name_in_play(state, card)
                && played_together(state, player, card, false).is_some();
            if playable
                && (state.card(card))
                    .is_some_and(|card| state.catalog().stadium_has_sides(card.id()))
            {
                return vec![Choice::Play { card }, Choice::PlayTurned { card }];
            }
            playable
        }
        TrainerKind::Tool => {
            // フレア団ハイパーギアは、相手のポケモンにつける。
            let side = if is_flare_gear(state, card) {
                player.opponent()
            } else {
                player
            };
            return state
                .zones(side)
                .field()
                .filter(|pokemon| can_attach_tool(state, card, pokemon))
                .map(|pokemon| Choice::AttachTool {
                    tool: card,
                    to: pokemon.card(),
                })
                .collect();
        }
    };
    if playable {
        vec![Choice::Play { card }]
    } else {
        Vec::new()
    }
}

/// 手札のグッズかサポート `card` を、同時に使う枚数がそろっていて、定義 `usage` で使えるか。
fn usable_from_hand(state: &GameState, player: PlayerId, card: CardIdx, usage: &UseEffect) -> bool {
    copies_in_hand(state, player, card, usize::from(usage.copies)).is_some()
        && trainer_usable(state, player, card, Some(card), usage)
}

/// `player` が手札の `card` を使うときに、同時に使うカード。`card` がはじめだが、組み合わせて出すスタジアムは、
/// 場に置く順。足りなければ `None`。`together` は、1 枚でも使えるものを何枚か同時に使うか。
pub(crate) fn played_together(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    together: bool,
) -> Option<Vec<CardIdx>> {
    let id = state.card(card)?.id();
    if state.catalog().stadium_partner(id).is_some() {
        // 「2種類の「伝説の溶岩洞」を組み合わせて、1枚のスタジアムとして場に出す」（カードのルール）。
        let halves = state.catalog().stadium_cards(id).into_iter();
        return halves
            .map(|half| {
                if half == id {
                    Some(card)
                } else {
                    in_hand(state, player, half)
                }
            })
            .collect();
    }
    let usage = trainer_usage(state, card);
    let copies = usage.map_or(1, |usage| match &usage.or_together {
        Some(usage) if together => usize::from(usage.copies),
        _ => usize::from(usage.copies),
    });
    copies_in_hand(state, player, card, copies)
}

/// 手札の `card` と、同じ名前のカードを合わせて `copies` 枚。`card` がはじめ。足りなければ `None`。
fn copies_in_hand(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    copies: usize,
) -> Option<Vec<CardIdx>> {
    if copies == 1 {
        return Some(vec![card]);
    }
    let hand = state.zones(player).hand().iter().copied();
    let others = hand.filter(|&other| other != card && same_name(state, other, card));
    let mut others: Vec<_> = others.collect();
    others.sort_unstable_by_key(|&other| state.copy_rank(other));
    let cards: Vec<_> = [card].into_iter().chain(others).take(copies).collect();
    (cards.len() == copies).then_some(cards)
}

/// `player` の手札にある `id` のカードのうち、選択肢にするのと同じ 1 枚（[`GameState::copy_rank`]）。
fn in_hand(state: &GameState, player: PlayerId, id: CardId) -> Option<CardIdx> {
    let hand = state.zones(player).hand().iter().copied();
    hand.filter(|&card| state.card(card).is_some_and(|card| card.id() == id))
        .min_by_key(|&card| state.copy_rank(card))
}

/// グッズかサポート `card` の効果を、`player` が今使えるか。手札から使うなら、`playing` はそのカード。
pub(crate) fn trainer_effect_usable(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    playing: Option<CardIdx>,
) -> bool {
    trainer_usage(state, card)
        .is_some_and(|usage| trainer_usable(state, player, card, playing, &usage))
}

/// グッズかサポート `card` を、定義 `usage` で、`player` が今使えるか。
fn trainer_usable(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    playing: Option<CardIdx>,
    usage: &UseEffect,
) -> bool {
    let Some(id) = state.card(card).map(|instance| instance.id()) else {
        return false;
    };
    let user = User {
        player,
        pokemon: None,
        playing,
        text: (id, EffectSlot::Trainer),
    };
    usable(state, usage, user)
}

/// `player` が、効果で手札のサポート `card` を使えるか。番に使える枚数と、先攻の最初の番の決まりは当てはめない。
pub(crate) fn supporter_usable(state: &GameState, player: PlayerId, card: CardIdx) -> bool {
    let supporter = TrainerKind::Supporter;
    let kind = state.card(card).map(CardInstance::id);
    let kind = kind.and_then(|id| state.catalog().kind(id));
    kind.and_then(CardKind::trainer) == Some(supporter)
        && state.zones(player).hand().contains(&card)
        && state.derived().may_play(player, supporter)
        && state.derived().may_play_card(state, player, card)
        && trainer_usage(state, card)
            .is_some_and(|usage| usable_from_hand(state, player, card, &usage))
}

/// 相手の効果で、`player` が手札のサポート `card` を使う。選ぶのは相手で、コストのカードも選ぶ。
pub(crate) fn use_supporter(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
) -> Result<(), InternalError> {
    let effect = effect_with_cost(state, card)
        .ok_or(InternalError::UnexpectedChoice(Choice::Play { card }))?;
    let hand = Location::new(player, Zone::Hand);
    state.move_card(card, hand, Location::new(player, Zone::Playing))?;
    let turn = state.turn();
    state.history_mut().record_played(turn, player, card);
    let effect = EffectFrame::new(state, effect, Origin::Trainer(card))?
        .used_by(player)
        .decided_by(Some(player.opponent()));
    state.push_frame(Frame::Play(PlayFrame::Discard { card }));
    state.push_frame(Frame::Effect(effect));
    Ok(())
}

/// トレーナーズを使うときの定義。
///
/// 選択肢を作るたびに作るので、変わった定義は `Box` に入れて小さくする。`Cow` では、変えない対戦が 1% 遅くなる。
pub(crate) enum TrainerUsage<'a> {
    /// カードに書かれているとおり。
    Printed(&'a UseEffect),
    /// ほかのカードの効果で変わっている。
    Changed(Box<UseEffect>),
}

impl Deref for TrainerUsage<'_> {
    type Target = UseEffect;

    fn deref(&self) -> &UseEffect {
        match self {
            TrainerUsage::Printed(usage) => usage,
            TrainerUsage::Changed(usage) => usage,
        }
    }
}

/// グッズかサポートかスタジアム `card` を使うときの定義。手札のサポートは、効果が変わっていることがある。
pub(crate) fn trainer_usage(state: &GameState, card: CardIdx) -> Option<TrainerUsage<'_>> {
    let instance = state.card(card)?;
    let (id, owner) = (instance.id(), instance.owner());
    let usage = state.catalog().trainer_effect(id)?;
    if state.catalog().traits_in_game().changes_supporters
        && let Some(count) = state.derived().supporters_only_draw(owner)
        && state.catalog().kind(id) == Some(CardKind::Trainer(TrainerKind::Supporter))
        && state.zones(owner).hand().contains(&card)
    {
        return Some(TrainerUsage::Changed(draw_only(count)));
    }
    Some(TrainerUsage::Printed(usage))
}

/// 「自分の山札を `count` 枚引く。」だけの効果。
#[cold]
fn draw_only(count: u8) -> Box<UseEffect> {
    Box::new(UseEffect::new(Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(count.into()),
    }))
}

/// `card` に「先攻プレイヤーの最初の番でも使える」と書かれているか。
fn allowed_on_first_turn(state: &GameState, card: CardIdx) -> bool {
    state
        .card(card)
        .and_then(|instance| state.catalog().trainer_effect(instance.id()))
        .is_some_and(|usage| usage.first_turn == FirstTurn::Allowed)
}

/// スタジアム `card` を、番に 1 枚の決まりと、カードに書かれた決まりの上で場に出せるか。
fn stadium_may_enter(state: &GameState, turn: TurnInfo, card: CardIdx) -> bool {
    let catalog = state.catalog();
    let Some(id) = state.card(card).map(CardInstance::id) else {
        return false;
    };
    let Some(replaced) = catalog.stadium_replaces(id) else {
        return !turn.has_used(OncePerTurn::PlayStadium);
    };
    // 相手が出したものでもよい（公式 Q&A のアンジュフラエッテ）。
    let mut in_play = PlayerId::ALL
        .into_iter()
        .filter_map(|player| state.card(state.zones(player).stadium()?));
    in_play.any(|stadium| {
        let name = catalog.name_id(stadium.id());
        name.is_some() && name == catalog.name_id(replaced)
    })
}

/// 場に、`card` と同じ名前のスタジアムがあるか（上級ガイド p.10）。
fn same_name_in_play(state: &GameState, card: CardIdx) -> bool {
    PlayerId::ALL
        .into_iter()
        .filter_map(|player| state.zones(player).stadium())
        .any(|stadium| same_name(state, stadium, card))
}

/// `a` と `b` が同じ名前のカードか。名前が分からなければ同じとみなす。
fn same_name(state: &GameState, a: CardIdx, b: CardIdx) -> bool {
    let name = |card: CardIdx| {
        state
            .card(card)
            .and_then(|instance| state.catalog().name_id(instance.id()))
    };
    match (name(a), name(b)) {
        (Some(a), Some(b)) => a == b,
        (None, _) | (_, None) => true,
    }
}

fn can_attach_tool(state: &GameState, tool: CardIdx, pokemon: &FieldPokemon) -> bool {
    has_room_for_tool(state, pokemon)
        && can_attach(state, tool, pokemon.card())
        && !knocked_out_by_attaching(state, tool, pokemon)
}

/// 手札の `tool` をつけると、最大 HP が小さくなって `pokemon` がきぜつするか。きぜつするなら手札からは
/// つけられない（公式 Q&A の英雄のメダル）。どうぐの効果がなくなっていても同じ（公式 Q&A のジャミングタワーと
/// フラダリラボ）。
fn knocked_out_by_attaching(state: &GameState, tool: CardIdx, pokemon: &FieldPokemon) -> bool {
    let Some(card) = state.card(tool) else {
        return false;
    };
    let passives = state.catalog().trainer_passives(card.id()).iter();
    let mut effects = passives.map(|passive| passive.effect);
    if !effects.any(|effect| matches!(effect, ContinuousEffect::MaxHp(amount) if amount < 0)) {
        return false;
    }
    let from = Location::new(card.owner(), Zone::Hand);
    let mut after = state.clone();
    if after.attach_tool(tool, from, pokemon.card()).is_err() {
        return false;
    }
    let hp = after
        .derived()
        .max_hp_as_if_active(after.catalog(), pokemon.card(), tool);
    hp.is_some_and(|hp| pokemon.damage_counters().knocks_out(hp))
}

/// 場の `pokemon` に、「ポケモンのどうぐ」をもう 1 枚つけられるか。
pub(crate) fn has_room_for_tool(state: &GameState, pokemon: &FieldPokemon) -> bool {
    let values = state.derived().pokemon(pokemon.card());
    values.is_some_and(|values| pokemon.tools().len() < values.tool_capacity())
}

/// 手札のトレーナーズの使い方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayWay {
    /// ふつうに使う。
    Plain,
    /// 1 枚でも使えるグッズを、何枚か同時に使う。
    Together,
    /// 上側の効果を相手に向けて、スタジアムを出す。
    Turned,
}

/// 手札の `card` を使う。グッズとサポートは使っている途中の置き場に移して効果を解決し、
/// スタジアムは場に出す。行動を選ぶところにもどるフレームまで積む。
pub(crate) fn play(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    way: PlayWay,
) -> Result<(), InternalError> {
    let together = way == PlayWay::Together;
    let id = state
        .card(card)
        .ok_or(crate::state::ZoneError::UnknownCard(card))?
        .id();
    let hand = Location::new(player, Zone::Hand);
    match state.catalog().kind(id).and_then(CardKind::trainer) {
        Some(TrainerKind::Stadium) => {
            let cards = played_together(state, player, card, together)
                .ok_or(InternalError::UnexpectedChoice(Choice::Play { card }))?;
            let discarded = state.derived().discards_next_stadium(player);
            replace_stadium(state, &cards, hand, way == PlayWay::Turned)?;
            state.mark_used(OncePerTurn::PlayStadium)?;
            let turn = state.turn();
            // どちらを選んでも、両者に見える記録が同じになるように、場のスタジアムを指すカードで残す。
            if let Some(&stadium) = cards.first() {
                state.history_mut().record_played(turn, player, stadium);
            }
            // 出したスタジアムの効果は、はたらく前になくなる（公式 Q&A の混沌のうねりと崩れたスタジアム）。
            if discarded && let Some(&stadium) = cards.first() {
                let from = Location::new(player, Zone::Stadium);
                state.move_card(stadium, from, Location::new(player, Zone::Discard))?;
            }
            // 出どころが変わって、残り HP がなくなることがある。きぜつを確かめてから次の行動を選ぶ。
            state.push_frame(Frame::Turn(TurnFrame::Main));
            state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
            Ok(())
        }
        Some(kind @ (TrainerKind::Item | TrainerKind::Supporter)) => {
            let usage = trainer_usage(state, card)
                .and_then(|usage| {
                    let usage = if together {
                        usage.or_together.as_deref()
                    } else {
                        Some(&*usage)
                    };
                    usage.map(effect_and_cost)
                })
                .ok_or(InternalError::NoTrainerEffect(id))?;
            let cards = played_together(state, player, card, together)
                .ok_or(InternalError::UnexpectedChoice(Choice::Play { card }))?;
            let turn = state.turn();
            for &card in &cards {
                state.move_card(card, hand, Location::new(player, Zone::Playing))?;
                state.history_mut().record_played(turn, player, card);
            }
            if kind == TrainerKind::Supporter {
                state.mark_used(OncePerTurn::PlaySupporter)?;
            }
            let after = cards.into_iter().map(|card| PlayFrame::Discard { card });
            start(state, usage, Origin::Trainer(card), player, after)
        }
        Some(TrainerKind::Tool) | None => {
            Err(InternalError::UnexpectedChoice(Choice::Play { card }))
        }
    }
}

/// `from` の `cards` を、`from` のプレイヤーのスタジアムとして場に出す。場のスタジアムは、出した人のトラッシュへ
/// 移してから入れ替える。
pub(crate) fn replace_stadium(
    state: &mut GameState,
    cards: &[CardIdx],
    from: Location,
    turned: bool,
) -> Result<(), ZoneError> {
    for owner in PlayerId::ALL {
        if let Some(old) = state.zones(owner).stadium() {
            state.move_card(
                old,
                Location::new(owner, Zone::Stadium),
                Location::new(owner, Zone::Discard),
            )?;
        }
    }
    for &card in cards {
        state.move_card(card, from, Location::new(from.player, Zone::Stadium))?;
    }
    if turned {
        state.zones_mut(from.player).turn_stadium();
    }
    Ok(())
}

/// `player` が、この番にサポートをまだ使えるか。
fn supporters_left(state: &GameState, turn: TurnInfo, player: PlayerId) -> bool {
    if !turn.has_used(OncePerTurn::PlaySupporter) {
        return true;
    }
    let most = usize::from(state.derived().supporters_a_turn(player));
    if most <= 1 {
        return false;
    }
    let is_supporter = |card: &CardIdx| {
        let kind = state.card(*card).map(CardInstance::id);
        let kind = kind.and_then(|id| state.catalog().kind(id));
        kind.and_then(CardKind::trainer) == Some(TrainerKind::Supporter)
    };
    let played = state.history().played_this_turn(state.turn(), player);
    played.filter(is_supporter).count() < most
}

/// 場のスタジアムと、その「自分の番ごとに1回」使える効果。スタジアムが無いか、効果が無ければ `None`。
fn stadium_effect(state: &GameState) -> Option<(CardIdx, &crate::catalog::UseEffect)> {
    let card = PlayerId::ALL
        .into_iter()
        .find_map(|player| state.zones(player).stadium())?;
    let id = state.card(card)?.id();
    let usage = state.catalog().trainer_effect(id)?;
    (!state.derived().stadiums_negated()).then_some((card, usage))
}

/// 手番のプレイヤーが、場のスタジアムの効果を使えるか。どちらが出したスタジアムでも、
/// おたがいのプレイヤーが自分の番に 1 回使える。回数は効果文ごとなので、この番に使ったのが
/// 別の名前のスタジアムなら使える。
pub(crate) fn stadium_choice(state: &GameState, turn: TurnInfo) -> Option<Choice> {
    let (card, usage) = stadium_effect(state)?;
    if turn
        .stadium_effect_used()
        .is_some_and(|used| same_name(state, used, card))
    {
        return None;
    }
    let user = User {
        player: turn.player(),
        pokemon: None,
        playing: None,
        text: (state.card(card)?.id(), EffectSlot::Trainer),
    };
    usable(state, usage, user).then_some(Choice::UseStadium)
}

/// `player` が場のスタジアムの効果を使う。スタジアムは場に残る。
pub(crate) fn use_stadium(state: &mut GameState, player: PlayerId) -> Result<(), InternalError> {
    let (card, usage) = stadium_effect(state)
        .map(|(card, usage)| (card, effect_and_cost(usage)))
        .ok_or(InternalError::UnexpectedChoice(Choice::UseStadium))?;
    state.mark_stadium_effect_used(card)?;
    state.emit(Event::StadiumUsed { player });
    start(state, usage, Origin::Trainer(card), player, [])
}

/// 手札のどうぐ `tool` を、場のポケモン `pokemon` につける。
pub(crate) fn attach_tool(
    state: &mut GameState,
    player: PlayerId,
    tool: CardIdx,
    pokemon: CardIdx,
) -> Result<(), InternalError> {
    state.attach_tool(tool, Location::new(player, Zone::Hand), pokemon)?;
    trigger::open_tool_opportunities(state, pokemon, tool);
    let (turn, holder) = (state.turn(), state.pokemon_id(pokemon));
    if let Some(holder) = holder {
        let happening = Happening::ToolAttachedFromHand;
        state.history_mut().record(turn, holder, happening);
    }
    Ok(())
}
