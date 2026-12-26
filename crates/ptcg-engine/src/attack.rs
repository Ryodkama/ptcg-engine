//! ワザ（上級ガイド p.4〜5「ワザを使う手順」、docs/design-effects.md 2 章）。
//!
//! 宣言できるワザの一覧と、宣言したあとの手順を処理のスタックの段階（[`AttackStage`]）として持つ。
//! ワザの定義（[`AttackDef`]）は、ダメージと効果を分けて持ち、どちらも 1 つの効果を解決する
//! フレームで、変数を引き継ぎながら行う。

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::applied::Origin;
use crate::catalog::{Damage, DamageMark, FirstTurn, PokemonAction};
use crate::condition::SpecialCondition;
use crate::config::RuleSet;
use crate::damage::{DamageCounters, DamageSpec};
use crate::decision::{Choice, InternalError, PendingDecision};
use crate::derived::{CostBasis, Derived};
use crate::effect::{
    Advance, Cond, Effect, EffectFrame, Expr, PlayerSpec, Target, cabt_attack_may_change,
    field_pokemon, holds_now,
};
use crate::event::Event;
use crate::ids::{AttackIndex, CardIdx, PlayerId, PokemonId};
use crate::knockout;
use crate::rng::CoinFace;
use crate::stack::{Frame, Progress};
use crate::state::{GameState, ZoneError};
use crate::trigger::{self, TriggerTiming};
use crate::turn::{TurnFrame, TurnInfo};
use crate::zones::FieldPokemon;

/// ワザの定義（docs/design-effects.md 2.2）。効果文の「ダメージ追加」「×」「ベンチにも」
/// 「このポケモンにも」などはダメージ計算の一部なので（上級ガイド p.17〜22）、効果とは分けて持つ。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttackDef {
    /// 段階 3「ダメージを与える前に」の効果。
    pub before_damage: Option<Effect>,
    /// 段階 4 のダメージ。並びの順に与える。
    pub damage: Vec<DamageSpec>,
    /// 段階 5 のダメージ以外の効果。
    pub effects: Option<Effect>,
    /// 段階 3〜5 を行う順。
    pub order: AttackOrder,
    /// 使える条件（「このワザは、後攻プレイヤーの最初の番には使えない」）。`None` ならいつでも使える。
    pub condition: Option<Cond>,
    /// 先攻プレイヤーの最初の番に使えるか。
    pub first_turn: FirstTurn,
}

/// ワザの段階 3〜5 を行う順。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AttackOrder {
    /// ガイドの順（上級ガイド p.5）。ダメージを与える前に、ダメージ、効果。
    #[default]
    Standard,
    /// 効果文の順。効果のあとにダメージが書かれたワザに使う。ダメージも通常の計算を通す
    /// （ガイドに記述なし、docs/design-effects.md 2.2）。
    Explicit(Vec<AttackPart>),
}

/// ワザの定義の部分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackPart {
    /// [`AttackDef::before_damage`]。
    BeforeDamage,
    /// [`AttackDef::damage`]。
    Damage,
    /// [`AttackDef::effects`]。
    Effects,
}

impl AttackDef {
    /// ダメージの表記 `damage` だけで決まるワザの定義。表記が無ければ何もしない。
    ///
    /// 「＋」「−」は表記の数を素点にする（docs/design-decisions.md 2.10）。「×」は効果文が無いと
    /// 素点が決まらないので `None`。
    #[must_use]
    pub fn printed(damage: Option<Damage>) -> Option<Self> {
        let Some(damage) = damage else {
            return Some(Self::default());
        };
        match damage.mark {
            Some(DamageMark::Times) => None,
            Some(DamageMark::Plus | DamageMark::Minus) | None => Some(Self {
                damage: vec![DamageSpec::to_opponent_active(damage.base)],
                ..Self::default()
            }),
        }
    }

    fn parts(&self) -> &[AttackPart] {
        const STANDARD: [AttackPart; 3] = [
            AttackPart::BeforeDamage,
            AttackPart::Damage,
            AttackPart::Effects,
        ];
        match &self.order {
            AttackOrder::Standard => &STANDARD,
            AttackOrder::Explicit(parts) => parts,
        }
    }

    /// `part` で解決する効果。何もしない部分なら `None`。
    fn effect(&self, part: AttackPart) -> Option<Effect> {
        match part {
            AttackPart::BeforeDamage => self.before_damage.clone(),
            AttackPart::Damage => (!self.damage.is_empty())
                .then(|| Effect::seq(self.damage.iter().cloned().map(Effect::Damage))),
            AttackPart::Effects => self.effects.clone(),
        }
    }
}

/// カード `card` の `attack` 番目のワザの定義。カードの定義に無ければ、ダメージの表記から作る。
/// ポケモンでないか、その並び順のワザが無いか、表記だけでは決まらなければ `None`。
fn attack_def(state: &GameState, card: CardIdx, attack: AttackIndex) -> Option<Cow<'_, AttackDef>> {
    let id = state.card(card)?.id();
    let catalog = state.catalog();
    let printed = catalog.pokemon(id)?.attacks.get(usize::from(attack.0))?;
    match catalog.attack_def(id, attack) {
        Some(def) => Some(Cow::Borrowed(def)),
        None => AttackDef::printed(printed.damage).map(Cow::Owned),
    }
}

/// 手番のプレイヤーが宣言できるワザ。並びはバトルポケモンのワザの並び。
///
/// 先攻の最初の番と、ねむり・マヒのときは、ワザを使えない（あそびかた、docs/design-decisions.md 2.8）。
/// 「先攻プレイヤーの最初の番でも使える」は、先攻の最初の番の制限だけを外す。
/// ワザを使える効果があれば使え、使えない効果があれば使えない（上級ガイド p.4、17）。
/// 効果を最後まで解決できないワザも宣言できる（上級ガイド p.7、9〜11、docs/design.md 7 章）。
/// 互換モードでは、C++ 版が選ばせないワザを除く（[`cabt_allows`]）。
pub(crate) fn attack_choices(state: &GameState, turn: TurnInfo, derived: &Derived) -> Vec<Choice> {
    let player = turn.player();
    let Some(active) = state.zones(player).active() else {
        return Vec::new();
    };
    // ねむり・マヒのポケモンはワザを宣言できない（上級ガイド p.4）。
    let able = !active.conditions().restricts(PokemonAction::Attack);
    let first_turn = turn.is_first_players_first_turn();
    let card = active.card();
    let Some(stats) = state
        .card(card)
        .and_then(|c| state.catalog().pokemon(c.id()))
    else {
        return Vec::new();
    };
    let Some(derived) = derived.pokemon(card) else {
        return Vec::new();
    };
    let pokemon = active.id();
    stats
        .attacks
        .iter()
        .enumerate()
        .filter_map(|(i, attack)| Some((AttackIndex(u8::try_from(i).ok()?), attack)))
        .filter(|&(index, attack)| {
            let cost = derived.attack_cost(index, &attack.cost, CostBasis::Printed);
            derived.may_use_attack(index)
                && derived.energy().pays(&cost)
                && attack_def(state, card, index).is_some_and(|def| {
                    let by_rule = able
                        && (!first_turn
                            || def.first_turn == FirstTurn::Allowed
                            || derived.may_attack_on_first_turn());
                    let condition = def.condition.as_ref();
                    derived.may(PokemonAction::Attack, by_rule)
                        && condition
                            .is_none_or(|cond| holds_now(state, cond, player, Some(pokemon)))
                        && rule_allows(state, player, card, attack.damage, &def)
                })
        })
        .map(|(attack, _)| Choice::Attack { attack })
        .collect()
}

/// 設定のルールで、宣言できる条件を満たしたワザ `def`（ダメージの表記は `printed`）を選ばせるか。
fn rule_allows(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    printed: Option<Damage>,
    def: &AttackDef,
) -> bool {
    match state.config().rules {
        RuleSet::Official => true,
        RuleSet::CabtCompatible => cabt_allows(state, player, card, printed, def),
    }
}

/// C++ 版がワザを選ばせるか（docs/design.md 7 章「効果を最後まで解決できないワザ」）。
///
/// C++ 版は、数字のダメージが書かれていないワザだけ、カードごとに手で書いた条件（山札がある、
/// ベンチに空きがあるなど）を確かめる。効果の木にはその条件が無いので、[`cabt_attack_may_change`]
/// で近似する。
fn cabt_allows(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    printed: Option<Damage>,
    def: &AttackDef,
) -> bool {
    let parts: Vec<Effect> = def.parts().iter().filter_map(|&p| def.effect(p)).collect();
    printed.is_some()
        || parts.is_empty()
        || cabt_attack_may_change(state, &parts, player, state.pokemon_id(card))
}

/// ワザを宣言する。ワザのあとは番が終わる（上級ガイド p.4）。
///
/// # Errors
///
/// 手番のプレイヤーのバトルポケモンがいない：[`InternalError::NoActive`]
pub(crate) fn declare(state: &mut GameState, attack: AttackIndex) -> Result<(), InternalError> {
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let card = state
        .zones(player)
        .active()
        .ok_or(InternalError::NoActive(player))?
        .card();
    let attacker = state.pokemon_id(card).ok_or(ZoneError::NotInPlay(card))?;
    if let Some(pokemon) = state.pokemon_ref(card) {
        state.emit(Event::AttackUsed { pokemon, attack });
    }
    let resolver = EffectFrame::new(state, Effect::seq([]), Origin::Attack(card))?;
    state.push_frame(Frame::Turn(TurnFrame::End));
    state.push_frame(Frame::Attack(AttackFrame {
        attacker,
        card,
        attack,
        stage: AttackStage::FailCoin,
        ctx: AttackCtx {
            used: false,
            next_part: 0,
            resolver,
            fail_coins: 0,
        },
    }));
    Ok(())
}

/// 宣言したワザの手順の 1 段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttackFrame {
    /// ワザを使うポケモン。
    attacker: PokemonId,
    /// 宣言したときの、ワザを使うポケモンのいちばん上のカード。ワザの定義はこのカードから引く。
    card: CardIdx,
    attack: AttackIndex,
    stage: AttackStage,
    ctx: AttackCtx,
}

/// ワザの手順の中で引き継ぐもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AttackCtx {
    /// ワザを使ったことになるか。相手の効果による失敗とこんらんでは使ったことにならず、
    /// ワザ自身の条件による失敗では使ったことになる（上級ガイド p.39）。
    used: bool,
    /// 次に行う部分の、[`AttackDef`] の部分の並びでの位置。
    next_part: usize,
    /// 段階 3〜5 の効果とダメージを解決するフレーム。変数と、ダメージを受けたポケモンを持つ。
    resolver: EffectFrame,
    /// 段階 2a で、オモテが出たコインの数。次のコインから続けるのに使う。
    #[serde(default)]
    fail_coins: usize,
}

/// ワザの手順の段階（docs/design-effects.md 2.1）。段階 1 の宣言は、選べる行動
/// （[`attack_choices`]）と [`declare`] が受け持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AttackStage {
    /// 2a. 「ワザを使うとき、コインを投げ、ウラならそのワザは失敗」の効果のコイン（上級ガイド p.4〜5）。
    FailCoin,
    /// 2b. こんらんのコイン（上級ガイド p.5）。
    Confusion,
    /// 3. ダメージを与える前に。
    BeforeDamage,
    /// 4. ダメージ計算。
    Damage,
    /// 5. ダメージ以外の効果。
    Effects,
    /// ワザのダメージと効果のあと。ワザの効果でトラッシュした特殊エネルギーの効果を行う。
    AfterEffects,
    /// 6. ダメージを受けたときの効果。
    OnDamaged,
    /// ワザの効果で空いたバトル場に、次のバトルポケモンを出す。きぜつの処理より先に行う
    /// （公式 Q&A のブロロロームex「スピードブレイク」）。
    FillActive,
    /// 7. きぜつの確認（上級ガイド p.5、p.12）。
    KnockOut,
}

impl AttackPart {
    fn stage(self) -> AttackStage {
        match self {
            AttackPart::BeforeDamage => AttackStage::BeforeDamage,
            AttackPart::Damage => AttackStage::Damage,
            AttackPart::Effects => AttackStage::Effects,
        }
    }
}

impl AttackFrame {
    /// 今の盤面で出す判断。段階 3〜5 の効果が選択を待っているときだけ出す。
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match self.stage {
            AttackStage::BeforeDamage | AttackStage::Damage | AttackStage::Effects => {
                self.ctx.resolver.decision(state)
            }
            AttackStage::FailCoin
            | AttackStage::Confusion
            | AttackStage::AfterEffects
            | AttackStage::OnDamaged
            | AttackStage::FillActive
            | AttackStage::KnockOut => None,
        }
    }

    /// 選択を待つか、ワザの手順を終えるまで行う。
    pub(crate) fn run(mut self, state: &mut GameState) -> Result<Progress, InternalError> {
        loop {
            match self.stage {
                AttackStage::FailCoin => {
                    self.stage = match self.fails_by_coin(state) {
                        Some(true) => AttackStage::KnockOut,
                        Some(false) => AttackStage::Confusion,
                        None => return Ok(self.wait_for_coin(state)),
                    };
                }
                AttackStage::Confusion => match self.fails_by_confusion(state)? {
                    Some(true) => self.stage = AttackStage::KnockOut,
                    Some(false) => {
                        self.ctx.used = true;
                        self.enter_next_part(state)?;
                    }
                    None => return Ok(self.wait_for_coin(state)),
                },
                AttackStage::BeforeDamage | AttackStage::Damage | AttackStage::Effects => {
                    match self.ctx.resolver.advance(state)? {
                        Advance::Waiting => {
                            state.push_frame(Frame::Attack(self));
                            return Ok(Progress::Running);
                        }
                        Advance::Flipping => return Ok(self.wait_for_coin(state)),
                        Advance::Done => {}
                    }
                    // 失敗しても、それまでに与えたダメージの「受けたとき」は段階 6 で照合する。
                    if self.ctx.resolver.attack_failed() {
                        self.stage = AttackStage::AfterEffects;
                    } else {
                        self.enter_next_part(state)?;
                    }
                    // 部分の効果でつけたエネルギーの「エネルギーをつけるたび」は、次の部分の前に行う
                    // （上級ガイド p.54）。
                    state.push_frame(Frame::Attack(self));
                    trigger::queue(state, TriggerTiming::OnAttachEnergy);
                    return Ok(Progress::Running);
                }
                AttackStage::AfterEffects => {
                    self.stage = AttackStage::OnDamaged;
                    state.push_frame(Frame::Attack(self));
                    trigger::queue(state, TriggerTiming::AfterAttack);
                    return Ok(Progress::Running);
                }
                AttackStage::OnDamaged => {
                    // 段階 6 の効果が「ワザを使ったポケモン」を指せるよう、照合の前に記録する。
                    if self.ctx.used {
                        let turn = state.turn();
                        let player = turn.ok_or(InternalError::NotInTurn)?.player();
                        state.history_mut().record_attack(
                            turn,
                            player,
                            self.attacker,
                            self.card,
                            self.attack,
                        );
                    }
                    // 段階 6。ワザのダメージを受けたポケモンの効果を、きぜつの確認の前に行う（上級ガイド p.5、51〜52）。
                    self.stage = AttackStage::FillActive;
                    state.push_frame(Frame::Attack(self));
                    trigger::queue(state, TriggerTiming::OnDamaged);
                    return Ok(Progress::Running);
                }
                AttackStage::FillActive => {
                    self.stage = AttackStage::KnockOut;
                    state.push_frame(Frame::Attack(self));
                    knockout::fill_empty_active(state)?;
                    return Ok(Progress::Running);
                }
                AttackStage::KnockOut => {
                    knockout::check_after_attack(state, self.ctx.resolver.knocked_out_by_damage())?;
                    return Ok(Progress::Running);
                }
            }
        }
    }

    /// 出した判断に、検証済みの `choice` で答える。
    pub(crate) fn answer(
        mut self,
        state: &mut GameState,
        choice: Choice,
    ) -> Result<(), InternalError> {
        match self.stage {
            AttackStage::BeforeDamage | AttackStage::Damage | AttackStage::Effects => {
                self.ctx.resolver.answer_in_place(state, choice)?;
                state.push_frame(Frame::Attack(self));
                Ok(())
            }
            AttackStage::FailCoin
            | AttackStage::Confusion
            | AttackStage::AfterEffects
            | AttackStage::OnDamaged
            | AttackStage::FillActive
            | AttackStage::KnockOut => Err(InternalError::UnexpectedChoice(choice)),
        }
    }

    /// 今の段階のまま、コインの結果を待つ。
    fn wait_for_coin(self, state: &mut GameState) -> Progress {
        state.push_frame(Frame::Attack(self));
        Progress::Flipping
    }

    /// 段階 2a。受けている「ウラならワザは失敗」の効果ごとにコインを投げ、ウラが出たら失敗にする。
    /// コインの結果を待つなら `None`。
    fn fails_by_coin(&mut self, state: &mut GameState) -> Option<bool> {
        let Some(card) = field_pokemon(state, self.attacker).map(FieldPokemon::card) else {
            return Some(false);
        };
        let sources = state
            .derived()
            .pokemon(card)
            .map(|values| values.attack_coins().to_vec())
            .unwrap_or_default();
        for source in sources.into_iter().skip(self.ctx.fail_coins) {
            let face = state.flip_coin()?;
            if let Some(source) = state.card_view(source.card()) {
                state.emit(Event::EffectCoinFlipped { source, face });
            }
            if face == CoinFace::Tails {
                return Some(true);
            }
            self.ctx.fail_coins = self.ctx.fail_coins.saturating_add(1);
        }
        Some(false)
    }

    /// 段階 2b。こんらんならコインを投げ、ウラならワザを使おうとしたポケモンにダメカンを 3 個のせ、
    /// 失敗にする。ワザを使ったことにはならない（上級ガイド p.5）。コインの結果を待つなら `None`。
    fn fails_by_confusion(&self, state: &mut GameState) -> Result<Option<bool>, InternalError> {
        const CONFUSION_COUNTERS: DamageCounters = DamageCounters(3);
        let Some(card) = field_pokemon(state, self.attacker)
            .filter(|pokemon| pokemon.conditions().has(SpecialCondition::Confused))
            .map(FieldPokemon::card)
        else {
            return Ok(Some(false));
        };
        let Some(face) = state.flip_coin() else {
            return Ok(None);
        };
        if let Some(pokemon) = state.pokemon_ref(card) {
            state.emit(Event::ConditionCoinFlipped {
                pokemon,
                condition: SpecialCondition::Confused,
                face,
            });
        }
        if face == CoinFace::Heads {
            return Ok(Some(false));
        }
        state.put_damage_counters(card, CONFUSION_COUNTERS)?;
        Ok(Some(true))
    }

    /// 次の部分の段階に進む。行うことの無い部分は飛ばし、部分が残っていなければ段階 6 に進む。
    fn enter_next_part(&mut self, state: &GameState) -> Result<(), InternalError> {
        let def = attack_def(state, self.card, self.attack)
            .ok_or(InternalError::NoAttack(self.attack))?;
        while let Some(&part) = def.parts().get(self.ctx.next_part) {
            self.ctx.next_part = self.ctx.next_part.saturating_add(1);
            if let Some(mut effect) = def.effect(part) {
                if part == AttackPart::Damage {
                    self.change_base(state, &mut effect);
                }
                self.ctx.resolver.start(effect);
                self.stage = part.stage();
                return Ok(());
            }
        }
        self.stage = AttackStage::AfterEffects;
        Ok(())
    }

    /// 「このポケモンの「●●」のダメージは「+50」される」を受けていれば、相手のバトルポケモンへのダメージの素点に
    /// 反映する。
    fn change_base(&self, state: &GameState, damage: &mut Effect) {
        let derived = state.derived();
        let change = field_pokemon(state, self.attacker)
            .and_then(|pokemon| derived.pokemon(pokemon.card()))
            .map(|values| values.attack_damage_change(self.attack));
        let Some((becomes, more)) = change.filter(|&change| change != (None, 0)) else {
            return;
        };
        let specs = if let Effect::Seq(specs) = damage {
            specs.as_mut_slice()
        } else {
            std::slice::from_mut(damage)
        };
        let main = specs.iter_mut().find_map(|spec| {
            if let Effect::Damage(spec) = spec
                && spec.target == Target::Active(PlayerSpec::Opponent)
            {
                Some(&mut spec.base)
            } else {
                None
            }
        });
        if let Some(base) = main {
            let printed = std::mem::replace(base, Expr::Const(0));
            let changed = becomes.map_or(printed, Expr::Const);
            *base = Expr::Add(Box::new(changed), Box::new(Expr::Const(more)));
        }
    }

    /// 宣言したカード。両者が見ている。
    pub(crate) fn card(&self) -> CardIdx {
        self.card
    }

    /// 宣言したワザ。
    pub(crate) fn attack(&self) -> AttackIndex {
        self.attack
    }

    /// 段階 3〜5 の効果とダメージを解決するフレーム。
    pub(crate) fn resolver(&self) -> &EffectFrame {
        &self.ctx.resolver
    }

    /// 効果の変数のうち、`viewer` に見えないカードが入っていて、もう読まないものを空にする。
    pub(crate) fn drop_unread_cards(&mut self, state: &GameState, viewer: PlayerId) {
        let def = attack_def(state, self.card, self.attack);
        let later: Vec<Effect> = def
            .iter()
            .flat_map(|def| {
                let parts = def.parts().iter().skip(self.ctx.next_part);
                parts.filter_map(|&part| def.effect(part))
            })
            .collect();
        self.ctx.resolver.drop_unread_cards(state, viewer, &later);
    }

    /// 盤面と食い違っていないか。宣言したカードが手番のプレイヤーのもので、そのワザの定義があり、
    /// 効果の出どころも同じカード。段階 3 より前なら、ワザを使うポケモンはバトル場にいて、いちばん上の
    /// カードは宣言したカード。段階 3 からは、ワザの効果で場を離れるか、宣言したカードの上に進化して
    /// いてもよい。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        let Some(turn) = state.turn() else {
            return false;
        };
        let player = turn.player();
        let on_field = field_pokemon(state, self.attacker);
        let attacker_matches = match self.stage {
            AttackStage::FailCoin | AttackStage::Confusion => state
                .zones(player)
                .active()
                .is_some_and(|active| active.id() == self.attacker && active.card() == self.card),
            AttackStage::BeforeDamage
            | AttackStage::Damage
            | AttackStage::Effects
            | AttackStage::AfterEffects
            | AttackStage::OnDamaged
            | AttackStage::FillActive
            | AttackStage::KnockOut => on_field.is_none_or(|pokemon| {
                pokemon.card() == self.card || pokemon.evolved_from().contains(&self.card)
            }),
        };
        state
            .card(self.card)
            .is_some_and(|card| card.owner() == player)
            && attacker_matches
            && attack_def(state, self.card, self.attack).is_some()
            && self.ctx.resolver.origin() == Origin::Attack(self.card)
            && self.ctx.resolver.pokemon() == Some(self.attacker)
            && self.ctx.resolver.is_consistent(state)
    }
}

#[cfg(test)]
mod tests;
