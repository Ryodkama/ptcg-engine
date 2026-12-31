//! 場のポケモンが受けている効果の記録（docs/design-effects.md 9 章）。
//!
//! 記録は [`PokemonId`] に結びつけ、期間が過ぎたときと、にげる・入れ替え・進化・場を離れる
//! ときに消す。消す時点の判断は `state`（カードを動かす操作）と `turn`（番の終わり）が持つ。
//! 効果の中身と、それを派生値やダメージ計算に使う処理は、効果を作る Issue で足す。

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::catalog::{AbilityHolder, ContinuousEffect, Passive, Recipients, Trigger};
use crate::damage::guards_itself_later;
use crate::effect::Effect;
use crate::ids::{CardId, CardIdx, PlayerId, PokemonId};
use crate::state::{GameState, ZoneError};
use crate::turn::TurnInfo;
use crate::zones::FieldPokemon;

/// 効果が働く期間（docs/design-effects.md 9.2）。「自分」「相手」は、効果を使ったプレイヤーから見る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Duration {
    /// この番の間。
    ThisTurn,
    /// 次の相手の番の間。ポケモンチェックを含まない（上級ガイド p.51）。
    OpponentsNextTurn,
    /// 次の自分の番の間。ポケモンチェックを含まない（p.51）。
    OwnNextTurn,
    /// 次の相手の番の終わりまで。それまでのポケモンチェックでも働く（p.63）。
    UntilEndOfOpponentsNextTurn,
    /// 次の自分の番の終わりまで。それまでのポケモンチェックでも働く（p.62）。
    UntilEndOfOwnNextTurn,
    /// 次の相手の番の間で、効果を使ったポケモンがバトル場をはなれるまで（「このポケモンがバトル場をはなれたら、
    /// この効果はなくなる」）。プレイヤーが受ける効果にだけ使える。
    OpponentsNextTurnWhileUserActive,
    /// 効果を使ったポケモンがバトル場をはなれるまで（「この「●●」がバトル場をはなれるまで続き、重ならない」）。
    /// 同じポケモンからの同じ効果は重ならない。ポケモンが受ける効果にだけ使える。
    WhileUserActive,
    /// 場にいるかぎり。
    WhileInPlay,
    /// 対戦が終わるまで（「この対戦が終わるまで」）。プレイヤーが受ける効果に使う。ポケモンが受けるなら
    /// [`Duration::WhileInPlay`] と同じ。
    RestOfGame,
}

impl Duration {
    /// 今の番 `now` に `user` が使った効果の期間を、番の数で表す。
    /// 働く番が番の数の上限を超えて来ないときは `None`。
    fn span(self, now: TurnInfo, user: PlayerId) -> Option<Span> {
        let this = now.number_nonzero();
        let next_turn_of = |player: PlayerId| {
            let after = if now.player() == player { 2 } else { 1 };
            this.checked_add(after)
        };
        // 上限を超えた番は来ないので、「その番の終わりまで」は対戦の終わりまで働く。
        let through = |turn: Option<NonZeroU32>| Span::Through(turn.unwrap_or(NonZeroU32::MAX));
        Some(match self {
            Duration::ThisTurn => Span::During(this),
            Duration::OpponentsNextTurn | Duration::OpponentsNextTurnWhileUserActive => {
                Span::During(next_turn_of(user.opponent())?)
            }
            Duration::OwnNextTurn => Span::During(next_turn_of(user)?),
            Duration::UntilEndOfOpponentsNextTurn => through(next_turn_of(user.opponent())),
            Duration::UntilEndOfOwnNextTurn => through(next_turn_of(user)),
            Duration::WhileUserActive | Duration::WhileInPlay | Duration::RestOfGame => {
                Span::WhileInPlay
            }
        })
    }
}

/// 記録に持つ期間。自分・相手を解決し、番の数で持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Span {
    /// その番の中だけ。前後のポケモンチェックでは働かない。
    During(NonZeroU32),
    /// 使ったときから、その番の終わりまで。間のポケモンチェックでも働く。
    Through(NonZeroU32),
    /// 場にいるかぎり。プレイヤーが受けているなら、対戦が終わるまで。
    WhileInPlay,
}

/// 受けている効果が働く期間を、番の数で表したもの。番の数は [`TurnInfo::number`] と同じ数え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectPeriod {
    /// その番の中だけ。前後のポケモンチェックでは働かない。
    DuringTurn(u32),
    /// 受けたときから、その番の終わりまで。間のポケモンチェックでも働く。
    ThroughTurn(u32),
    /// 場にいるかぎり。プレイヤーが受けているなら、対戦が終わるまで。
    WhileInPlay,
}

impl From<Span> for EffectPeriod {
    fn from(span: Span) -> Self {
        match span {
            Span::During(turn) => Self::DuringTurn(turn.get()),
            Span::Through(turn) => Self::ThroughTurn(turn.get()),
            Span::WhileInPlay => Self::WhileInPlay,
        }
    }
}

impl EffectPeriod {
    /// 番の数が 0 なら `None`。
    fn span(self) -> Option<Span> {
        Some(match self {
            Self::DuringTurn(turn) => Span::During(NonZeroU32::new(turn)?),
            Self::ThroughTurn(turn) => Span::Through(NonZeroU32::new(turn)?),
            Self::WhileInPlay => Span::WhileInPlay,
        })
    }
}

/// 観測に出す、受けている効果の記録。
pub(crate) struct Recorded<'a> {
    pub(crate) kind: &'a AppliedKind,
    pub(crate) period: EffectPeriod,
    pub(crate) origin: Origin,
    pub(crate) user: Option<PlayerId>,
    /// バトル場をはなれたら、この効果が消えるポケモン。
    pub(crate) while_active: Option<PokemonId>,
}

/// 観測に出す、プレイヤーが受けている効果の記録。
pub(crate) struct RecordedOnPlayer<'a> {
    pub(crate) effect: &'a Passive,
    pub(crate) period: EffectPeriod,
    pub(crate) origin: Origin,
    pub(crate) except: &'a [PokemonId],
    /// `except` のうち、守られなくなったら受けるもの。
    pub(crate) sheltered: &'a [PokemonId],
    /// GX ワザの効果か。
    pub(crate) by_gx_attack: bool,
    /// 効果を使ったポケモンが、バトル場をはなれたら消えるか。
    pub(crate) while_user_active: bool,
}

impl Span {
    /// 最後に働く番。この番の終わりに消す。
    fn last_turn(self) -> Option<NonZeroU32> {
        match self {
            Span::During(turn) | Span::Through(turn) => Some(turn),
            Span::WhileInPlay => None,
        }
    }

    /// 番 `skipped` をとばすとき、その番に終わるはずだった期間を、2 つ後の番までにする。
    fn postponed(self, skipped: NonZeroU32) -> Self {
        let after = |turn: NonZeroU32| {
            if turn == skipped {
                turn.saturating_add(2)
            } else {
                turn
            }
        };
        match self {
            Span::During(turn) => Span::During(after(turn)),
            Span::Through(turn) => Span::Through(after(turn)),
            Span::WhileInPlay => Span::WhileInPlay,
        }
    }

    fn is_in_effect(self, turn: NonZeroU32, phase: Phase) -> bool {
        match self {
            Span::During(last) => turn == last && phase == Phase::Turn,
            Span::Through(last) => turn < last || (turn == last && phase == Phase::Turn),
            Span::WhileInPlay => true,
        }
    }
}

/// 番の数が同じ時点のうち、番の中か、その番の後のポケモンチェックか。
/// 番の終わり（p.62）は番の中に含める。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// 番の中。
    Turn,
    /// 番の後のポケモンチェック。
    Checkup,
}

/// 効果の出どころ。解除には使わず、防ぐ効果の判定（docs/design-effects.md 4 章）とログに使う。
/// 効果を使ったプレイヤーは、カードの持ち主とは限らない（相手が出したスタジアムの効果）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Origin {
    /// ワザ。ワザを使ったポケモンのいちばん上のカード。
    Attack(CardIdx),
    /// 特性。特性を持つポケモンのいちばん上のカード。
    Ability(CardIdx),
    /// トレーナーズ。使ったカード。
    Trainer(CardIdx),
    /// ポケモンのどうぐ。付いているどうぐのカード。
    Tool(CardIdx),
    /// 特殊エネルギー。付いている（いた）特殊エネルギーのカード。
    Energy(CardIdx),
}

impl Origin {
    /// 効果を持つカード。
    pub(crate) fn card(self) -> CardIdx {
        match self {
            Origin::Attack(card)
            | Origin::Ability(card)
            | Origin::Trainer(card)
            | Origin::Tool(card)
            | Origin::Energy(card) => card,
        }
    }
}

/// 受けている効果の中身。効果を作る Issue（#78〜#84）で場合を足す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AppliedKind {
    /// 試験用。数は効果を見分けるためだけに使う。
    #[cfg(test)]
    Test(u8),
    /// 期間のあいだ働く継続効果。派生値（`derived`）に反映する。
    Continuous(ContinuousEffect),
    /// 期間のあいだ働くリスナー。「このポケモン」は効果を受けているポケモン（`trigger`）。
    Listener(Box<Trigger>),
    /// ポケモンが持つようになった特性。「このポケモン」は効果を受けたポケモンで、持ったあとは特性として働く。
    Ability(Box<Passive>),
}

/// 場のポケモン 1 匹が受けている効果 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AppliedEffect {
    pokemon: PokemonId,
    kind: AppliedKind,
    span: Span,
    origin: Origin,
    /// 効果を使ったプレイヤー。前の版の保存データには無く、そのときは `origin` のカードの持ち主とする。
    #[serde(default)]
    user: Option<PlayerId>,
    /// バトル場をはなれたら、この効果が消えるポケモン。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    while_active: Option<PokemonId>,
}

/// 両者の場のポケモンが受けている効果。並びは受けた順。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct AppliedEffects(Vec<AppliedEffect>);

impl AppliedEffects {
    /// `pokemon` が `recorded` を受けていたことにする。期間の番の数が 0 なら、何もせず `false`。
    pub(crate) fn restore(&mut self, pokemon: PokemonId, recorded: Recorded<'_>) -> bool {
        let Some(span) = recorded.period.span() else {
            return false;
        };
        self.0.push(AppliedEffect {
            pokemon,
            kind: recorded.kind.clone(),
            span,
            origin: recorded.origin,
            user: recorded.user,
            while_active: recorded.while_active,
        });
        true
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// 期限付きのリスナーが行う効果。
    pub(crate) fn listeners(&self) -> impl Iterator<Item = &Effect> {
        self.0.iter().filter_map(|effect| match &effect.kind {
            AppliedKind::Listener(trigger) => Some(&trigger.effect),
            AppliedKind::Continuous(_) | AppliedKind::Ability(_) => None,
            #[cfg(test)]
            AppliedKind::Test(_) => None,
        })
    }

    /// `pokemon` のいちばん上のカード `card` が入れ替わる前に呼ぶ。並び順だけで表したワザに `card` を入れ、
    /// 入れ替わったあとも、同じ名前のワザにだけ働くようにする（「【ワザ名】が使えない」、上級ガイド p.33）。
    pub(crate) fn name_attacks_of(&mut self, pokemon: PokemonId, card: CardId) {
        for applied in &mut self.0 {
            if applied.pokemon == pokemon
                && let AppliedKind::Continuous(effect) = &mut applied.kind
            {
                *effect = effect.with_attacks_of(card);
            }
        }
    }

    /// `pokemon` が受けている効果をすべて消す。1 つでも消したら `true`。
    pub(crate) fn remove_pokemon(&mut self, pokemon: PokemonId) -> bool {
        let before = self.0.len();
        self.0.retain(|effect| effect.pokemon != pokemon);
        self.0.len() != before
    }

    /// `pokemon` が受けている効果のうち、ワザによるものを消す。1 つでも消したら `true`。ワザの効果で持った特性は、
    /// 場をはなれるまで残る（公式 Q&A のアンノーンVSTAR「スターサイファー」）。
    pub(crate) fn remove_attack_effects(&mut self, pokemon: PokemonId) -> bool {
        let before = self.0.len();
        self.0.retain(|effect| {
            effect.pokemon != pokemon
                || !matches!(effect.origin, Origin::Attack(_))
                || matches!(effect.kind, AppliedKind::Ability(_))
        });
        self.0.len() != before
    }

    /// バトル場をはなれた `pokemon` が、バトル場にいるかぎり働く効果を消す。
    pub(crate) fn left_active(&mut self, pokemon: PokemonId) {
        self.0.retain(|effect| effect.while_active != Some(pokemon));
    }

    /// 消えていない効果の、バトル場にいるはずのポケモン。
    pub(crate) fn needed_active(&self) -> impl Iterator<Item = PokemonId> + '_ {
        self.0.iter().filter_map(|effect| effect.while_active)
    }

    /// 受けている効果があるか。
    pub(crate) fn has_any(&self) -> bool {
        !self.0.is_empty()
    }

    /// 効果で特性を持ったポケモンがいるか。
    pub(crate) fn has_abilities(&self) -> bool {
        (self.0.iter()).any(|effect| matches!(effect.kind, AppliedKind::Ability(_)))
    }

    /// 番 `turn` の終わりで期限が切れる効果を消す。
    pub(crate) fn end_turn(&mut self, turn: NonZeroU32) {
        self.0
            .retain(|effect| effect.span.last_turn().is_none_or(|last| last > turn));
    }

    /// 番 `skipped` をとばすので、その番に働く効果を、次の同じプレイヤーの番に移す。
    pub(crate) fn postpone(&mut self, skipped: NonZeroU32) {
        for effect in &mut self.0 {
            effect.span = effect.span.postponed(skipped);
        }
    }

    /// 効果を受けているポケモンと、その効果が最後に働く番。受けた順。
    pub(crate) fn holders(&self) -> impl Iterator<Item = (PokemonId, Option<NonZeroU32>)> + '_ {
        self.0
            .iter()
            .map(|effect| (effect.pokemon, effect.span.last_turn()))
    }

    pub(crate) fn origins(&self) -> impl Iterator<Item = Origin> + '_ {
        self.0.iter().map(|effect| effect.origin)
    }
}

/// プレイヤー 1 人が受けている継続効果 1 つ（「次の相手の番、相手は手札からグッズを出して使えない」）。
/// ポケモンが受けている効果と違い、にげる・入れ替え・場を離れることでは、`while_active` があるほかは消えない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PlayerEffect {
    player: PlayerId,
    /// 受けるものと効果。「自分」は `player`。
    effect: Passive,
    span: Span,
    origin: Origin,
    /// 受けたときに場にいて、ワザの効果を受けなかったポケモン。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    except: Vec<PokemonId>,
    /// `except` のうち、場のポケモンに広く働く効果（「かぜのまもり」）に守られているだけのもの。守られなくなったら、
    /// 両方から外れて効果を受ける。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sheltered: Vec<PokemonId>,
    /// GX ワザの効果か。GX ワザだけを防ぐ効果（「フォースキャンセラー」）に、守られ続けているかを見る。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    by_gx_attack: bool,
    /// バトル場をはなれたら、この効果が消えるポケモン。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    while_active: Option<PokemonId>,
}

impl PlayerEffect {
    /// `player` が次に投げるコインの結果を選ぶ効果か。
    fn chooses_coin(&self, player: PlayerId) -> bool {
        self.player == player && self.effect.effect == ContinuousEffect::ChoosesNextCoin
    }
}

/// プレイヤーが受けている効果を受けないポケモンと、それを決めるワザの種類。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Exempt {
    /// 受けないポケモンすべて。
    pub(crate) all: Vec<PokemonId>,
    /// `all` のうち、守られなくなったら受けるもの。
    pub(crate) sheltered: Vec<PokemonId>,
    /// GX ワザの効果か。
    pub(crate) by_gx_attack: bool,
}

/// ポケモンが、ワザの効果をどの効果で防ぐか。
#[derive(Debug, Clone, Copy, Default)]
struct Guards {
    /// 自分だけに働く効果。
    itself: bool,
    /// 場のポケモンに広く働く効果。
    spread: bool,
}

/// 両者が受けている継続効果。並びは受けた順。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct PlayerEffects(Vec<PlayerEffect>);

impl PlayerEffects {
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// `player` が `effect` を受けていたことにする。期間の番の数が 0 なら、何もせず `false`。`while_active` が
    /// バトル場をはなれたら消える。
    pub(crate) fn restore(
        &mut self,
        player: PlayerId,
        effect: Passive,
        period: EffectPeriod,
        origin: Origin,
        except: Exempt,
        while_active: Option<PokemonId>,
    ) -> bool {
        let Some(span) = period.span() else {
            return false;
        };
        self.0.push(PlayerEffect {
            player,
            effect,
            span,
            origin,
            except: except.all,
            sheltered: except.sheltered,
            by_gx_attack: except.by_gx_attack,
            while_active,
        });
        true
    }

    /// バトル場をはなれた `pokemon` が、バトル場にいるかぎり働く効果を消す。
    pub(crate) fn left_active(&mut self, pokemon: PokemonId) {
        self.0.retain(|effect| effect.while_active != Some(pokemon));
    }

    /// コインをウラにする効果があるか。条件と期間は見ない。
    pub(crate) fn make_coins_tails(&self) -> bool {
        let mut effects = self.0.iter().map(|effect| effect.effect.effect);
        effects.any(|effect| effect == ContinuousEffect::CoinsAreTails)
    }

    /// `player` が次に投げるコインの結果を選べるなら、その効果のカード。
    pub(crate) fn coin_chooser(&self, player: PlayerId) -> Option<CardIdx> {
        let mut effects = self.0.iter();
        effects
            .find(|recorded| recorded.chooses_coin(player))
            .map(|recorded| recorded.origin.card())
    }

    /// `player` が次に投げるコインの結果を選ぶ効果をなくす。2 つ受けていても、選べるのは同じコインなので、すべてなくす。
    pub(crate) fn spend_coin_choice(&mut self, player: PlayerId) {
        self.0.retain(|recorded| !recorded.chooses_coin(player));
    }

    /// ついているエネルギーのタイプを変える効果があるか。条件と期間は見ない。
    pub(crate) fn change_energy_types(&self) -> bool {
        let mut effects = self.0.iter().map(|effect| effect.effect.effect);
        effects.any(|effect| matches!(effect, ContinuousEffect::EnergiesAre(_)))
    }

    /// `player` が受けている効果のうち、ワザによるものを消す。場の外の特性をなくす効果は、トラッシュにだけ残る
    /// （[`AbilityHolder::AnyInDiscard`]）。
    fn remove_attack_effects(&mut self, player: PlayerId) {
        self.0.retain_mut(|applied| {
            if applied.player != player || !matches!(applied.origin, Origin::Attack(_)) {
                return true;
            }
            let effect = &mut applied.effect.effect;
            let out_of_play = matches!(effect, ContinuousEffect::NegateAbilitiesOutOfPlay(_));
            if out_of_play {
                *effect = ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::AnyInDiscard);
            }
            out_of_play
        });
    }

    /// 消えていない効果の、バトル場にいるはずのポケモン。
    pub(crate) fn needed_active(&self) -> impl Iterator<Item = PokemonId> + '_ {
        self.0.iter().filter_map(|effect| effect.while_active)
    }

    /// 番 `turn` の終わりで期限が切れる効果を消す。
    pub(crate) fn end_turn(&mut self, turn: NonZeroU32) {
        self.0
            .retain(|effect| effect.span.last_turn().is_none_or(|last| last > turn));
    }

    /// [`AppliedEffects::postpone`] と同じ。
    pub(crate) fn postpone(&mut self, skipped: NonZeroU32) {
        for effect in &mut self.0 {
            effect.span = effect.span.postponed(skipped);
        }
    }

    /// 効果を受けているプレイヤーと、その効果が最後に働く番。受けた順。
    pub(crate) fn holders(&self) -> impl Iterator<Item = (PlayerId, Option<NonZeroU32>)> + '_ {
        self.0
            .iter()
            .map(|effect| (effect.player, effect.span.last_turn()))
    }

    /// 効果を受けなかったポケモン。場を離れたものも含む。
    pub(crate) fn excepted(&self) -> impl Iterator<Item = PokemonId> + '_ {
        self.0
            .iter()
            .flat_map(|effect| effect.except.iter().copied())
    }

    pub(crate) fn origins(&self) -> impl Iterator<Item = Origin> + '_ {
        self.0.iter().map(|effect| effect.origin)
    }
}

/// `player` が使った効果の、期間のあいだ働くリスナー 1 つ（「このカードを使った番の終わりに、〜」）。
/// 「自分」は `player`。どのポケモンも受けないので、「このポケモン」は無い。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PlayerListener {
    player: PlayerId,
    /// `player` に代わって選ぶ相手。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decider: Option<PlayerId>,
    trigger: Trigger,
    span: Span,
    origin: Origin,
}

/// 両者が使った効果の、期限付きのリスナー。並びは使った順。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct PlayerListeners(Vec<PlayerListener>);

impl PlayerListeners {
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `player` のリスナーがあったことにする。期間の番の数が 0 なら、何もせず `false`。
    pub(crate) fn restore(
        &mut self,
        player: PlayerId,
        trigger: Trigger,
        period: EffectPeriod,
        origin: Origin,
    ) -> bool {
        let Some(span) = period.span() else {
            return false;
        };
        self.0.push(PlayerListener {
            player,
            decider: None,
            trigger,
            span,
            origin,
        });
        true
    }

    /// 番 `turn` の終わりで期限が切れるリスナーを消す。
    pub(crate) fn end_turn(&mut self, turn: NonZeroU32) {
        self.0
            .retain(|listener| listener.span.last_turn().is_none_or(|last| last > turn));
    }

    /// [`AppliedEffects::postpone`] と同じ。
    pub(crate) fn postpone(&mut self, skipped: NonZeroU32) {
        for listener in &mut self.0 {
            listener.span = listener.span.postponed(skipped);
        }
    }

    /// リスナーを持つプレイヤーと、それが最後に働く番。使った順。
    pub(crate) fn holders(&self) -> impl Iterator<Item = (PlayerId, Option<NonZeroU32>)> + '_ {
        self.0
            .iter()
            .map(|listener| (listener.player, listener.span.last_turn()))
    }

    pub(crate) fn origins(&self) -> impl Iterator<Item = Origin> + '_ {
        self.0.iter().map(|listener| listener.origin)
    }

    /// リスナーが行う効果。
    pub(crate) fn effects(&self) -> impl Iterator<Item = &Effect> {
        self.0.iter().map(|listener| &listener.trigger.effect)
    }
}

impl GameState {
    /// `player` と、その場のポケモン（`except` をのぞく）にかかっているワザの効果をなくす。
    pub(crate) fn end_attack_effects(&mut self, player: PlayerId, except: &[CardIdx]) {
        let field: Vec<(PokemonId, CardIdx)> = (self.zones(player).field())
            .map(|pokemon| (pokemon.id(), pokemon.card()))
            .filter(|(_, card)| !except.contains(card))
            .collect();
        for (pokemon, card) in field {
            self.end_attack_effects_on(pokemon, card);
        }
        self.player_effects_mut().remove_attack_effects(player);
        self.player_listeners_mut().0.retain(|listener| {
            listener.player != player || !matches!(listener.origin, Origin::Attack(_))
        });
    }

    /// `player` か、その場のポケモンに、[`GameState::end_attack_effects`] でなくせる効果がかかっているか。
    pub(crate) fn has_attack_effects(&self, player: PlayerId) -> bool {
        let by_attack = |origin| matches!(origin, Origin::Attack(_));
        let mut on_player = self.player_effects().0.iter();
        let mut listeners = self.player_listeners().0.iter();
        let mut on_pokemon = self.effects().0.iter();
        let left = ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::AnyInDiscard);
        on_player.any(|applied| {
            applied.player == player && by_attack(applied.origin) && applied.effect.effect != left
        }) || listeners.any(|listener| listener.player == player && by_attack(listener.origin))
            || on_pokemon.any(|applied| {
                by_attack(applied.origin)
                    && !matches!(applied.kind, AppliedKind::Ability(_))
                    && (self.zones(player).field()).any(|pokemon| pokemon.id() == applied.pokemon)
            })
    }

    /// `player` が使った `origin` の効果のリスナーを、`duration` の間働かせる。働かせたら `true`。
    /// 場にいるかぎり働く期間と、働く番が来ない期間では働かせない。
    ///
    /// # Errors
    ///
    /// - 番の進行の間でない：[`ZoneError::NoTurn`]
    /// - `origin` のカードがアリーナに無い：[`ZoneError::UnknownCard`]
    pub(crate) fn listen_for_player(
        &mut self,
        player: PlayerId,
        decider: Option<PlayerId>,
        trigger: Trigger,
        duration: Duration,
        origin: Origin,
    ) -> Result<bool, ZoneError> {
        let now = self.turn().ok_or(ZoneError::NoTurn)?;
        self.card(origin.card())
            .ok_or(ZoneError::UnknownCard(origin.card()))?;
        let Some(span) = duration
            .span(now, player)
            .filter(|&span| span != Span::WhileInPlay)
        else {
            return Ok(false);
        };
        self.player_listeners_mut().0.push(PlayerListener {
            player,
            decider,
            trigger,
            span,
            origin,
        });
        Ok(true)
    }

    /// 今の番の `phase` に働いている、`player` のリスナー。使った順。
    pub(crate) fn listeners_of(
        &self,
        player: PlayerId,
        phase: Phase,
    ) -> impl Iterator<Item = (&Trigger, Origin, Option<PlayerId>)> + '_ {
        let turn = self.turn().map(TurnInfo::number_nonzero);
        let listeners = self.player_listeners().0.iter();
        listeners
            .filter(move |listener| {
                listener.player == player
                    && turn.is_some_and(|turn| listener.span.is_in_effect(turn, phase))
            })
            .map(|listener| (&listener.trigger, listener.origin, listener.decider))
    }

    /// `player` のリスナーと、期間、出どころ。まだ働く番が来ていないものも含み、使った順。
    pub(crate) fn recorded_listeners(
        &self,
        player: PlayerId,
    ) -> impl Iterator<Item = (&Trigger, EffectPeriod, Origin)> + '_ {
        let listeners = self.player_listeners().0.iter();
        listeners
            .filter(move |listener| listener.player == player)
            .map(|listener| (&listener.trigger, listener.span.into(), listener.origin))
    }

    /// `player` に、`user` が使った `origin` からの継続効果 `effect` を `duration` の間かける。`effect` の「自分」は
    /// `player`。場のポケモンのうち `except` は受けない。かけたら `true`。
    /// 場にいるかぎり働く期間と、働く番が来ない期間ではかけない。使ったポケモンがバトル場にいるかぎり働く効果は、
    /// `origin` がバトルポケモンのワザか特性でなければかけない。
    ///
    /// # Errors
    ///
    /// - 番の進行の間でない：[`ZoneError::NoTurn`]
    /// - `origin` のカードがアリーナに無い：[`ZoneError::UnknownCard`]
    pub(crate) fn apply_player_effect(
        &mut self,
        player: PlayerId,
        effect: Passive,
        duration: Duration,
        origin: Origin,
        user: PlayerId,
        except: Exempt,
    ) -> Result<bool, ZoneError> {
        let now = self.turn().ok_or(ZoneError::NoTurn)?;
        self.card(origin.card())
            .ok_or(ZoneError::UnknownCard(origin.card()))?;
        // 場にいるかぎり働く効果は、プレイヤーには終わりが無いので受け付けない。
        let Some(span) = duration
            .span(now, user)
            .filter(|&span| span != Span::WhileInPlay || duration == Duration::RestOfGame)
        else {
            return Ok(false);
        };
        let while_active = if duration == Duration::OpponentsNextTurnWhileUserActive {
            let active = self.active_user(origin);
            if active.is_none() {
                return Ok(false);
            }
            active
        } else {
            None
        };
        self.player_effects_mut().0.push(PlayerEffect {
            player,
            effect,
            span,
            origin,
            except: except.all,
            sheltered: except.sheltered,
            by_gx_attack: except.by_gx_attack,
            while_active,
        });
        Ok(true)
    }

    /// 場のポケモンに広く働く効果に守られなくなったポケモンが、受けなかったワザの効果を受けるようにする（公式 Q&A の
    /// スイクン「かぜのまもり」とゲッコウガ「かげぬい」）。
    #[inline]
    pub(crate) fn update_sheltered(&mut self) {
        // 守る効果のあるカードが無い対戦では、いつも空。
        let traits = self.catalog().traits_in_game();
        let (shelters, clears) = (traits.shelters_field, traits.clears_player);
        if clears {
            self.clear_player_effects();
        }
        if shelters {
            self.expose_unsheltered();
        }
    }

    /// 相手のワザの効果を受けなくなったプレイヤーから、すでに受けている効果をなくす。ポケモンが受けるものは残る（公式
    /// Q&A のガラガラと、ガマゲロゲEX「ブルブルパンチ」、コバルオンGX「てつのおきてGX」）。
    #[cold]
    fn clear_player_effects(&mut self) {
        if self.player_effects().0.is_empty() {
            return;
        }
        let kept = |effect: &PlayerEffect| {
            let Origin::Attack(attacker) = effect.origin else {
                return true;
            };
            let user = self.card(attacker).map(|card| card.owner());
            matches!(effect.effect.recipients, Recipients::Field(_))
                || user == Some(effect.player)
                || !self.derived().no_attack_effects(effect.player)
        };
        let kept: Vec<bool> = self.player_effects().0.iter().map(kept).collect();
        if kept.contains(&false) {
            let mut kept = kept.into_iter();
            let effects = &mut self.player_effects_mut().0;
            effects.retain(|_| kept.next().unwrap_or(true));
        }
    }

    #[cold]
    fn expose_unsheltered(&mut self) {
        // 受けたことで特性がなくなると、ほかのポケモンも守られなくなることがある。
        loop {
            let mut exposed: Vec<(usize, PokemonId, Guards)> = Vec::new();
            for (index, effect) in self.player_effects().0.iter().enumerate() {
                for &pokemon in &effect.sheltered {
                    let guards = self.guards_against(pokemon, effect);
                    if !guards.spread {
                        exposed.push((index, pokemon, guards));
                    }
                }
            }
            if exposed.is_empty() {
                return;
            }
            for (index, pokemon, guards) in exposed {
                if let Some(effect) = self.player_effects_mut().0.get_mut(index) {
                    effect.sheltered.retain(|&other| other != pokemon);
                    if !guards.itself {
                        effect.except.retain(|&other| other != pokemon);
                    }
                }
            }
        }
    }

    /// 場に出た `pokemon` が、`player` のポケモン全員が受けているワザの効果を防ぐなら、受けないようにする。場のポケモンに
    /// 広く働く効果で防ぐなら、守られなくなったときに受ける。
    #[inline]
    pub(crate) fn shelter_entered(&mut self, player: PlayerId, pokemon: PokemonId) {
        if !self.player_effects().0.is_empty() {
            self.shelter_from_lasting(player, pokemon);
        }
    }

    #[cold]
    fn shelter_from_lasting(&mut self, player: PlayerId, pokemon: PokemonId) {
        let mut guarded: Vec<(usize, Guards)> = Vec::new();
        for (index, effect) in self.player_effects().0.iter().enumerate() {
            if effect.player == player && matches!(effect.effect.recipients, Recipients::Field(_)) {
                guarded.push((index, self.guards_against(pokemon, effect)));
            }
        }
        for (index, guards) in guarded {
            let effect = self.player_effects_mut().0.get_mut(index);
            if let Some(effect) = effect.filter(|_| guards.itself || guards.spread) {
                effect.except.push(pokemon);
                if !guards.itself {
                    effect.sheltered.push(pokemon);
                }
            }
        }
    }

    /// 場のポケモン `pokemon` が、今の盤面で、ワザの効果 `effect` をどの効果で防ぐか。
    fn guards_against(&self, pokemon: PokemonId, effect: &PlayerEffect) -> Guards {
        let guards = || {
            let Origin::Attack(attacker) = effect.origin else {
                return None;
            };
            let user = self.card(attacker)?.owner();
            let (owner, on_field) = PlayerId::ALL.into_iter().find_map(|owner| {
                let mut field = self.zones(owner).field();
                Some((owner, field.find(|on| on.id() == pokemon)?))
            })?;
            let values = self.derived().pokemon(on_field.card())?;
            let by_gx = effect.by_gx_attack;
            Some(Guards {
                itself: guards_itself_later(self, values, owner, attacker, by_gx),
                spread: values.sheltered_from_attacks(user, owner, by_gx),
            })
        };
        guards().unwrap_or_default()
    }

    /// ワザか特性の効果 `origin` を使ったポケモン。バトル場にいなければ `None`。
    pub(crate) fn active_user(&self, origin: Origin) -> Option<PokemonId> {
        let card = match origin {
            Origin::Attack(card) | Origin::Ability(card) => card,
            Origin::Trainer(_) | Origin::Tool(_) | Origin::Energy(_) => return None,
        };
        let mut actives = PlayerId::ALL
            .into_iter()
            .filter_map(|player| self.zones(player).active());
        let user = actives.find(|pokemon| pokemon.card() == card);
        user.map(FieldPokemon::id)
    }

    /// `player` が、今の番の `phase` に受けて働いている継続効果と、それを受けないポケモン。受けた順。番の進行の
    /// 間でないときは空。
    pub(crate) fn effects_on_player(
        &self,
        player: PlayerId,
        phase: Phase,
    ) -> impl Iterator<Item = (&Passive, Origin, &[PokemonId])> + '_ {
        let turn = self.turn().map(TurnInfo::number_nonzero);
        self.player_effects().0.iter().filter_map(move |effect| {
            let in_effect = effect.player == player
                && turn.is_some_and(|turn| effect.span.is_in_effect(turn, phase));
            in_effect.then_some((&effect.effect, effect.origin, &effect.except[..]))
        })
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）に、`user` が使った `origin` からの効果 `kind` を `duration` の
    /// 間かける。
    ///
    /// # Errors
    ///
    /// - 番の進行の間でない：[`ZoneError::NoTurn`]
    /// - `origin` のカードがアリーナに無い：[`ZoneError::UnknownCard`]
    /// - `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    pub(crate) fn apply_effect(
        &mut self,
        pokemon: CardIdx,
        kind: AppliedKind,
        duration: Duration,
        origin: Origin,
        user: PlayerId,
    ) -> Result<(), ZoneError> {
        let now = self.turn().ok_or(ZoneError::NoTurn)?;
        self.card(origin.card())
            .ok_or(ZoneError::UnknownCard(origin.card()))?;
        let id = self
            .pokemon_id(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        // 働く番が来ない効果は、記録しても働かないので記録しない。使ったポケモンがバトル場にいるかぎり働く
        // 期間は、プレイヤーが受ける効果にだけある。
        let span = duration.span(now, user);
        let Some(span) = span.filter(|_| duration != Duration::OpponentsNextTurnWhileUserActive)
        else {
            return Ok(());
        };
        let while_active = if duration == Duration::WhileUserActive {
            let active = self.active_user(origin);
            let mut effects = self.effects().0.iter();
            let doubled = effects.any(|effect| {
                effect.pokemon == id && effect.kind == kind && effect.while_active == active
            });
            if active.is_none() || doubled {
                return Ok(());
            }
            active
        } else {
            None
        };
        self.effects_mut().0.push(AppliedEffect {
            pokemon: id,
            kind,
            span,
            origin,
            user: Some(user),
            while_active,
        });
        Ok(())
    }

    /// [`GameState::apply_effect`] と同じ。`origin` のカードの持ち主が使う。
    #[cfg(test)]
    pub(crate) fn apply_owners_effect(
        &mut self,
        pokemon: CardIdx,
        kind: AppliedKind,
        duration: Duration,
        origin: Origin,
    ) -> Result<(), ZoneError> {
        let card = origin.card();
        let owner = self.card(card).ok_or(ZoneError::UnknownCard(card))?.owner();
        self.apply_effect(pokemon, kind, duration, origin, owner)
    }

    /// 場のポケモン `pokemon` が、今の番の `phase` に受けて働いている効果。
    /// 受けた順。場にいないときと、番の進行の間でないときは空。
    pub(crate) fn effects_on(
        &self,
        pokemon: PokemonId,
        phase: Phase,
    ) -> impl Iterator<Item = (&AppliedKind, Origin)> + '_ {
        self.active_effects(pokemon, phase)
            .map(|effect| (&effect.kind, effect.origin))
    }

    fn active_effects(
        &self,
        pokemon: PokemonId,
        phase: Phase,
    ) -> impl Iterator<Item = &AppliedEffect> + '_ {
        let turn = self.turn().map(TurnInfo::number_nonzero);
        self.effects().0.iter().filter(move |effect| {
            effect.pokemon == pokemon
                && turn.is_some_and(|turn| effect.span.is_in_effect(turn, phase))
        })
    }

    /// `pokemon` が受けている効果。まだ働く番が来ていないものも含み、受けた順。
    pub(crate) fn recorded_effects(
        &self,
        pokemon: PokemonId,
    ) -> impl Iterator<Item = Recorded<'_>> + '_ {
        let effects = self.effects().0.iter();
        effects
            .filter(move |effect| effect.pokemon == pokemon)
            .map(|effect| Recorded {
                kind: &effect.kind,
                period: effect.span.into(),
                origin: effect.origin,
                user: self.user_of(effect),
                while_active: effect.while_active,
            })
    }

    /// `player` が受けている効果。受けた順。
    pub(crate) fn recorded_player_effects(
        &self,
        player: PlayerId,
    ) -> impl Iterator<Item = RecordedOnPlayer<'_>> + '_ {
        let effects = self.player_effects().0.iter();
        effects
            .filter(move |effect| effect.player == player)
            .map(|effect| RecordedOnPlayer {
                effect: &effect.effect,
                period: effect.span.into(),
                origin: effect.origin,
                except: &effect.except,
                sheltered: &effect.sheltered,
                by_gx_attack: effect.by_gx_attack,
                while_user_active: effect.while_active.is_some(),
            })
    }

    /// `player` の `recipients` が、この番の終わりまで、`effect` をもう受けているか。受けなかったポケモンがいても、
    /// もう 1 回かけたところで受けない。
    pub(crate) fn has_effect_this_turn(
        &self,
        player: PlayerId,
        recipients: &Recipients,
        effect: ContinuousEffect,
    ) -> bool {
        let turn = self.turn().map(TurnInfo::number_nonzero);
        self.player_effects().0.iter().any(|recorded| {
            let passive = &recorded.effect;
            recorded.player == player
                && passive.effect == effect
                && passive.recipients == *recipients
                && match recorded.span {
                    Span::During(until) | Span::Through(until) => Some(until) == turn,
                    Span::WhileInPlay => true,
                }
        })
    }

    /// `effect` を使ったプレイヤー。記録に無ければ、出どころのカードの持ち主。
    fn user_of(&self, effect: &AppliedEffect) -> Option<PlayerId> {
        let owner = || Some(self.card(effect.origin.card())?.owner());
        effect.user.or_else(owner)
    }

    /// `pokemon` が受けて働いているリスナーと、効果を使ったプレイヤー。並びは [`GameState::effects_on`]
    /// と同じ。
    pub(crate) fn listeners_on(
        &self,
        pokemon: PokemonId,
        phase: Phase,
    ) -> impl Iterator<Item = (&Trigger, Origin, PlayerId)> + '_ {
        self.active_effects(pokemon, phase).filter_map(|effect| {
            let AppliedKind::Listener(trigger) = &effect.kind else {
                return None;
            };
            Some((&**trigger, effect.origin, self.user_of(effect)?))
        })
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）の番号。
    pub(crate) fn pokemon_id(&self, pokemon: CardIdx) -> Option<PokemonId> {
        let location = self.find_pokemon(pokemon)?;
        let (_, field) = self.zones(location.player).find_pokemon(pokemon)?;
        Some(field.id())
    }
}

#[cfg(test)]
mod tests;
