//! ワザ（上級ガイド p.4〜5「ワザを使う手順」、docs/design-effects.md 2 章）。
//!
//! 宣言できるワザの一覧と、宣言したあとの手順を処理のスタックの段階（[`AttackStage`]）として持つ。
//! ワザの定義（[`AttackDef`]）は、ダメージと効果を分けて持ち、どちらも 1 つの効果を解決する
//! フレームで、変数を引き継ぎながら行う。

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use crate::applied::Origin;
use crate::card::CardInstance;
use crate::catalog::{
    Attack, AttackLender, BaseDamageChange, CardTag, Damage, DamageMark, EffectSlot, EnergyType,
    FirstTurn, PokemonAction, Stage,
};
use crate::condition::SpecialCondition;
use crate::config::RuleSet;
use crate::damage::{AttackerEnergy, AttackerHp, DamageCounters, DamageSpec};
use crate::decision::{Choice, InternalError, Outcome, PendingDecision};
use crate::derived::{Cost, CostBasis, Derived, PokemonDerived, TwiceWith};
use crate::effect::{
    Advance, ChoicePurpose, Cond, Effect, EffectFrame, Expr, Flips, PlayerSpec, Target,
    cabt_attack_may_change, cabt_condition_holds, field_pokemon, holds_now,
};
use crate::event::Event;
use crate::ids::{AttackIndex, AttackRef, CardId, CardIdx, PlayerId, PokemonId};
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
    /// 「〜なら、悪エネルギー1個で使える」の、条件と、必要なエネルギー。もとの数でも使える。
    pub alternate_cost: Option<(Cond, Vec<EnergyType>)>,
    /// VSTAR パワーのワザか。「対戦中、自分は VSTAR パワーを1回しか使えない」。
    pub vstar_power: bool,
    /// GX ワザか。「対戦中、自分は GX ワザを1回しか使えない」。
    pub gx_attack: bool,
    /// 「このワザは、このポケモンがベンチにいても使える」か。
    pub usable_from_bench: bool,
    /// 「このワザは、このポケモンがねむりでも使える」か。
    pub usable_asleep: bool,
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

/// 初めにコインを投げる `effect` を、その命令と残りに分ける。前に特殊状態にするだけなら、投げる結果は変わらないので、
/// 初めのコインとみなす。投げる回数は、ダメージを与えても変わらないものだけ。
fn split_first_flip(effect: Effect) -> Option<(Effect, Effect)> {
    if let Effect::Seq(mut effects) = effect {
        let mut order = effects.iter();
        let first = order.position(|effect| !matches!(effect, Effect::ApplyCondition { .. }))?;
        let (flip, rest) = split_first_flip(effects.remove(first))?;
        effects.insert(first, rest);
        Some((flip, Effect::Seq(effects)))
    } else if let Effect::FlipCoins { flips, .. } = &effect
        && matches!(
            flips,
            Flips::Times(Expr::Const(_) | Expr::Energies(_)) | Flips::UntilTails
        )
    {
        Some((effect, Effect::seq([])))
    } else {
        None
    }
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

/// ワザ `attack` の定義。カードの定義に無ければ、ダメージの表記から作る。ポケモンでないか、その並び順の
/// ワザが無いか、表記だけでは決まらなければ `None`。
pub(crate) fn attack_def(state: &GameState, attack: AttackRef) -> Option<Cow<'_, AttackDef>> {
    let AttackRef { card, attack } = attack;
    let printed = printed_attack(state, AttackRef { card, attack })?;
    match state.catalog().attack_def(card, attack) {
        Some(def) => Some(Cow::Borrowed(def)),
        None => AttackDef::printed(printed.damage).map(Cow::Owned),
    }
}

/// カードの表記のワザ `attack`。
fn printed_attack(state: &GameState, attack: AttackRef) -> Option<&Attack> {
    let attacks = state.catalog().attacks(attack.card);
    attacks.get(usize::from(attack.attack.0))
}

/// `pokemon` が持つワザのうち、`attack` か、それと同じ名前のものの並び順。引きついだワザは、いちばん上のカードに
/// 書かれているワザの続きに数える。
fn own_attack(state: &GameState, pokemon: &FieldPokemon, attack: AttackRef) -> Option<AttackIndex> {
    let id = |card| state.card(card).map(CardInstance::id);
    let own = id(pokemon.card())?;
    if own == attack.card {
        return Some(attack.attack);
    }
    let inherited = state.inherited_card(pokemon).and_then(id);
    if inherited == Some(attack.card) {
        let attacks = state.catalog().attacks(own);
        let index = attacks.len().saturating_add(attack.attack.0.into());
        return u8::try_from(index).ok().map(AttackIndex);
    }
    let name = &printed_attack(state, attack)?.name;
    let attacks = state.catalog().attacks(own);
    let inherited = inherited.map_or(&[][..], |card| state.catalog().attacks(card));
    let mut all = attacks.iter().chain(inherited);
    let index = all.position(|attack| attack.name == *name)?;
    u8::try_from(index).ok().map(AttackIndex)
}

/// 場のポケモン `pokemon` が、ワザ `attack` を使うのに要るエネルギーの数。増減する効果を反映する。
pub(crate) fn energies_needed(
    state: &GameState,
    pokemon: PokemonId,
    attack: AttackRef,
) -> Option<u32> {
    Some(cost_of(state, pokemon, attack)?.total())
}

/// `player` の場のポケモン `pokemon` に、カードに書かれている、ワザ `attack` に必要なエネルギーがついているか。
/// 効果文の条件で決まるエネルギー（[`AttackDef::alternate_cost`]）でもよい。
pub(crate) fn has_printed_energy(
    state: &GameState,
    player: PlayerId,
    pokemon: PokemonId,
    attack: AttackRef,
) -> bool {
    let printed = printed_attack(state, attack);
    let values =
        field_pokemon(state, pokemon).and_then(|pokemon| state.derived().pokemon(pokemon.card()));
    printed.zip(values).is_some_and(|(printed, values)| {
        let pays = |cost: &[EnergyType]| values.energy().pays(&Cost::printed(cost));
        pays(&printed.cost)
            || alternate_cost(state, player, pokemon, attack).is_some_and(|cost| pays(&cost))
    })
}

/// `player` の場のポケモン `pokemon` が効果文の条件を満たすときの、ワザ `attack` に必要なエネルギー。条件が
/// 無いか、満たさなければ `None`。
fn alternate_cost(
    state: &GameState,
    player: PlayerId,
    pokemon: PokemonId,
    attack: AttackRef,
) -> Option<Vec<EnergyType>> {
    // ダメージの表記だけのワザには無いので、定義を作らずに見る。
    let def = state.catalog().attack_def(attack.card, attack.attack)?;
    let (cond, cost) = def.alternate_cost.as_ref()?;
    holds_now(state, cond, player, Some(pokemon)).then(|| cost.clone())
}

/// 場のポケモン `pokemon` についている `energy_type` のエネルギーのうち、ワザ `attack` を使うのに要らない個数。
pub(crate) fn spare_energies(
    state: &GameState,
    pokemon: PokemonId,
    attack: AttackRef,
    energy_type: EnergyType,
) -> Option<u32> {
    let cost = cost_of(state, pokemon, attack)?;
    let card = field_pokemon(state, pokemon)?.card();
    let attached = state.derived().pokemon(card)?.energy();
    Some(attached.spare_of(energy_type, &cost))
}

/// 場のポケモン `pokemon` に、ワザ `attack` を使うのに要るエネルギーのほかに、`types` のエネルギーが 1 個ずつ
/// ついているか。
pub(crate) fn has_spare_of_each(
    state: &GameState,
    pokemon: PokemonId,
    attack: AttackRef,
    types: &[EnergyType],
) -> Option<bool> {
    let cost = cost_of(state, pokemon, attack)?;
    let card = field_pokemon(state, pokemon)?.card();
    let attached = state.derived().pokemon(card)?.energy();
    Some(attached.pays_besides(&cost, types))
}

/// 場のポケモン `pokemon` が、ワザ `attack` を使うのに要るエネルギー。増減する効果を反映する。
fn cost_of(state: &GameState, pokemon: PokemonId, attack: AttackRef) -> Option<Cost> {
    let pokemon = field_pokemon(state, pokemon)?;
    let printed = printed_attack(state, attack)?;
    let own = own_attack(state, pokemon, attack);
    let derived = state.derived().pokemon(pokemon.card())?;
    let named = derived.named_cost_change(state.catalog(), attack);
    Some(derived.attack_cost(own, named, &printed.cost, CostBasis::Printed))
}

/// 手番のプレイヤーが宣言できるワザ。並びはバトルポケモンのワザの並びで、効果で使えるほかのカードのワザ、
/// ベンチポケモンがベンチから使えるワザが続く。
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
    let card = active.card();
    let (Some(own), Some(derived)) = (
        state.card(card).map(CardInstance::id),
        derived.pokemon(card),
    ) else {
        return Vec::new();
    };
    let declaring = Declaring {
        state,
        turn,
        user: active,
        derived,
        forbidden: derived.forbidden_attacks(own),
    };
    let mut choices: Vec<Choice> = declaring
        .usable(own)
        .map(|attack| Choice::Attack { attack })
        .collect();
    // 同じカードのワザは、1 つの選択肢にまとめる。
    let mut seen: SmallVec<[CardId; 4]> = SmallVec::from_slice(&[own]);
    for card in lenders(state, player, active, derived) {
        let Some(id) = state.card(card).map(CardInstance::id) else {
            continue;
        };
        if !seen.contains(&id) {
            seen.push(id);
            let attacks = declaring.usable(id);
            choices.extend(attacks.map(|attack| Choice::AttackOf { card, attack }));
        }
    }
    if state.catalog().traits_in_game().attacks_from_bench {
        let bench = state.zones(player).bench().iter();
        choices.extend(bench.flat_map(|pokemon| bench_attacks(state, turn, pokemon)));
    }
    choices
}

/// ベンチの `pokemon` が、ベンチから宣言できるワザ。効果で使えるほかのカードのワザも、ベンチから使える（公式 Q&A の
/// ミュウex「きおくのらせん」とフーディンex「ディメンションハンド」）。
fn bench_attacks(state: &GameState, turn: TurnInfo, pokemon: &FieldPokemon) -> Vec<Choice> {
    let user = pokemon.card();
    let id = |card| state.card(card).map(CardInstance::id);
    let (Some(own), Some(derived)) = (id(user), state.derived().pokemon(user)) else {
        return Vec::new();
    };
    let lent = lenders(state, turn.player(), pokemon, derived).into_iter();
    let cards = lent.filter_map(|card| Some((Some(card), id(card)?)));
    let mut seen = Vec::new();
    let mut choices = Vec::new();
    for (of, card) in std::iter::once((None, own)).chain(cards) {
        let attacks = (0..).zip(state.catalog().attacks(card));
        let from_bench: Vec<AttackIndex> = attacks
            .map(|(index, _)| AttackIndex(index))
            .filter(|&attack| {
                let def = state.catalog().attack_def(card, attack);
                def.is_some_and(|def| def.usable_from_bench)
            })
            .collect();
        // ほとんどのカードには無いので、使えるかを求める前に省く。
        if from_bench.is_empty() || seen.contains(&card) {
            continue;
        }
        seen.push(card);
        let declaring = Declaring {
            state,
            turn,
            user: pokemon,
            derived,
            forbidden: derived.forbidden_attacks(own),
        };
        let usable = from_bench.into_iter();
        let usable = usable.filter(|&attack| declaring.may_use(AttackRef { card, attack }));
        choices.extend(usable.map(|attack| Choice::BenchAttack {
            pokemon: user,
            of,
            attack,
        }));
    }
    choices
}

/// 場の `user` が、いちばん上のカードのほかに、ワザを使えるカード。BREAK進化ポケモンが引きつぐカードのあとに、効果で
/// 使えるカードが、進化前のカード（下から）、ベンチ、どうぐ、場のたねポケモン、おたがいの場、
/// 相手のバトルポケモン、トラッシュのたねポケモンの順に続く。
fn lenders(
    state: &GameState,
    player: PlayerId,
    user: &FieldPokemon,
    derived: &PokemonDerived,
) -> Vec<CardIdx> {
    let mut cards = Vec::from_iter(state.inherited_card(user));
    if derived.may_use_attacks_of(AttackLender::EvolvedFrom) {
        cards.extend(user.evolved_from());
    }
    if derived.may_use_attacks_of(AttackLender::OwnBench) {
        let bench = state.zones(player).bench().iter();
        cards.extend(bench.flat_map(|pokemon| state.text_cards(pokemon)));
    }
    cards.extend(derived.usable_tools());
    let catalog = state.catalog();
    let is_basic = |&card: &CardIdx| {
        let id = state.card(card).map(CardInstance::id);
        id.is_some_and(|id| catalog.stage(id) == Some(Stage::Basic))
    };
    if derived.may_use_attacks_of(AttackLender::OwnBasics) {
        let field = state.zones(player).field().map(FieldPokemon::card);
        cards.extend(field.filter(is_basic));
    }
    let discard = || state.zones(player).discard().iter().copied();
    if derived.may_use_attacks_of(AttackLender::OwnDiscardedBasicsOfAnyKind) {
        cards.extend(discard().filter(is_basic));
    }
    if derived.may_use_attacks_of(AttackLender::OwnBenchedOrDiscardedGxOrEx) {
        let is_gx = |&card: &CardIdx| {
            let id = state.card(card).map(CardInstance::id);
            id.is_some_and(|id| catalog.tags(id).contains(CardTag::GxOrOldEx))
        };
        let bench = state.zones(player).bench().iter();
        let bench = bench.flat_map(|pokemon| state.text_cards(pokemon));
        cards.extend(bench.chain(discard()).filter(is_gx));
    }
    if derived.may_use_attacks_of(AttackLender::BothFields) {
        for player in [player, player.opponent()] {
            let field = state.zones(player).field();
            cards.extend(field.flat_map(|pokemon| state.text_cards(pokemon)));
        }
    }
    if derived.may_use_attacks_of(AttackLender::OpponentsActive) {
        let active = state.zones(player.opponent()).active().into_iter();
        cards.extend(active.flat_map(|pokemon| state.text_cards(pokemon)));
    }
    if derived.may_use_attacks_of(AttackLender::OwnDiscardedBasics) {
        let without_rule = |&card: &CardIdx| {
            let id = state.card(card).map(CardInstance::id);
            !id.is_some_and(|id| catalog.tags(id).contains(CardTag::RuleBox))
        };
        cards.extend(discard().filter(is_basic).filter(without_rule));
    }
    cards
}

/// ワザを宣言しようとしているポケモン。
struct Declaring<'a> {
    state: &'a GameState,
    turn: TurnInfo,
    user: &'a FieldPokemon,
    derived: &'a PokemonDerived,
    /// 「【ワザ名】が使えない」効果で使えないワザ。
    forbidden: Vec<AttackRef>,
}

impl Declaring<'_> {
    /// カード `card` に書かれているワザのうち、宣言できるもの。
    fn usable(&self, card: CardId) -> impl Iterator<Item = AttackIndex> {
        let count = self.state.catalog().attacks(card).len();
        (0..u8::try_from(count).unwrap_or(u8::MAX))
            .map(AttackIndex)
            .filter(move |&attack| self.may_use(AttackRef { card, attack }))
    }

    fn may_use(&self, attack: AttackRef) -> bool {
        let Some(printed) = printed_attack(self.state, attack) else {
            return false;
        };
        // 「このポケモンが「●●」を使うための」効果は、同じ名前のワザに働く。
        let own = own_attack(self.state, self.user, attack);
        let named = (self.derived).named_cost_change(self.state.catalog(), attack);
        let cost = (self.derived).attack_cost(own, named, &printed.cost, CostBasis::Printed);
        let pays = |cost: &Cost| self.derived.energy().pays(cost);
        let conditional = || {
            let cost = alternate_cost(self.state, self.turn.player(), self.user.id(), attack)?;
            Some((self.derived).attack_cost(None, 0, &cost, CostBasis::Conditional))
        };
        if !pays(&cost) && !conditional().is_some_and(|cost| pays(&cost)) {
            return false;
        }
        let named = |attack| printed_attack(self.state, attack).map(|attack| &attack.name);
        if self
            .forbidden
            .iter()
            .any(|&forbidden| forbidden == attack || named(forbidden) == Some(&printed.name))
        {
            return false;
        }
        let chosen = |&only: &AttackRef| only == attack || named(only) == Some(&printed.name);
        if !self.derived.only_attacks().iter().all(chosen) {
            return false;
        }
        let Some(def) = attack_def(self.state, attack) else {
            return false;
        };
        let player = self.turn.player();
        if !limited_use_left(self.state, player, Some(self.derived), &def)
            || (def.gx_attack && self.derived.cannot_use_gx_attacks())
        {
            return false;
        }
        // ねむり・マヒのポケモンはワザを宣言できない（上級ガイド p.4）。
        let by_rule = (!self.user.conditions().restricts(PokemonAction::Attack)
            || self.derived.may_attack_asleep_or_paralyzed()
            || (def.usable_asleep && self.user.conditions().has(SpecialCondition::Asleep)))
            && (!self.turn.is_first_players_first_turn()
                || def.first_turn == FirstTurn::Allowed
                || self.derived.may_attack_on_first_turn());
        self.derived.may(PokemonAction::Attack, by_rule)
            && condition_holds(self.state, &def, player, self.user.id())
            && rule_allows(self.state, player, self.user.id(), attack, &def)
    }
}

/// ワザ `def` が対戦中に 1 回だけ使えるもの（VSTAR パワーか GX ワザ）なら、`player` がまだ使っていないか、もう
/// 1 回使える効果を `user` が受けているか。2 つは別に数える（公式 Q&A のアルセウスVSTAR）。
pub(crate) fn limited_use_left(
    state: &GameState,
    player: PlayerId,
    user: Option<&PokemonDerived>,
    def: &AttackDef,
) -> bool {
    let again = || user.is_some_and(PokemonDerived::may_use_gx_attack_again);
    !(def.vstar_power && state.history().vstar_power_used(player)
        || def.gx_attack && state.history().gx_attack_used(player) && !again())
}

/// ワザ `undone` を、使わなかったことにする。`player` がそれより前の `kept` で GX ワザを使っていなければ、また使える。
/// `user` がもう 1 回使える効果を受けていれば、前にも使っているので、記録は消さない。
pub(crate) fn restore_gx_attack(
    state: &mut GameState,
    player: PlayerId,
    user: Option<PokemonId>,
    kept: &[AttackRef],
    undone: &[AttackRef],
) {
    let has_gx = |attacks: &[AttackRef]| {
        let mut defs = attacks.iter().filter_map(|&used| attack_def(state, used));
        defs.any(|def| def.gx_attack)
    };
    let user = user.and_then(|user| field_pokemon(state, user));
    let again = user
        .and_then(|user| state.derived().pokemon(user.card()))
        .is_some_and(PokemonDerived::may_use_gx_attack_again);
    if has_gx(undone) && !has_gx(kept) && !again {
        state.history_mut().forget_gx_attack(player);
    }
}

/// ワザに書かれている、使える条件を満たすか。
fn condition_holds(
    state: &GameState,
    def: &AttackDef,
    player: PlayerId,
    pokemon: PokemonId,
) -> bool {
    let condition = def.condition.as_ref();
    condition.is_none_or(|cond| holds_now(state, cond, player, Some(pokemon)))
}

/// 設定のルールで、宣言できる条件を満たしたワザ `attack` を選ばせるか。
fn rule_allows(
    state: &GameState,
    player: PlayerId,
    pokemon: PokemonId,
    attack: AttackRef,
    def: &AttackDef,
) -> bool {
    match state.config().rules {
        RuleSet::Official => true,
        RuleSet::CabtCompatible => cabt_allows(state, player, pokemon, &[attack], def),
    }
}

/// C++ 版がワザを選ばせるか（docs/design.md 7 章「効果を最後まで解決できないワザ」）。
///
/// C++ 版は、数字のダメージが書かれていないワザだけ、カードごとに手で書いた条件（山札がある、
/// ベンチに空きがあるなど）を確かめる。効果の木にはその条件が無いので、[`cabt_attack_may_change`]
/// で近似する。近似で合わないワザは、カードの定義が持つ条件を使う。`attacks` は、宣言したワザと、その効果で
/// 選んだワザで、最後が `def` のワザ。
pub(crate) fn cabt_allows(
    state: &GameState,
    player: PlayerId,
    pokemon: PokemonId,
    attacks: &[AttackRef],
    def: &AttackDef,
) -> bool {
    let attack = attacks.last().copied();
    let printed = attack.and_then(|attack| printed_attack(state, attack)?.damage);
    if printed.is_some() {
        return true;
    }
    let holds = attack.and_then(|AttackRef { card, attack }| {
        let text = (card, EffectSlot::Attack(attack));
        cabt_condition_holds(state, text, player, Some(pokemon), None)
    });
    if let Some(holds) = holds {
        return holds;
    }
    let parts: Vec<Effect> = def.parts().iter().filter_map(|&p| def.effect(p)).collect();
    parts.is_empty() || cabt_attack_may_change(state, &parts, player, Some(pokemon), attacks)
}

/// ワザを 2 回連続で使えるバトルポケモンが、2 回目に使えるワザ。`attacker` は 1 回目のワザを使ったポケモンで、
/// `own` は、1 回目が自分のカードに書かれているか、引きついだワザか。
///
/// 1 回目のワザのあとの盤面で判定する。きぜつしたか、バトル場を離れたか、特性がなくなっていれば使えない
/// （公式 Q&A のカミッチュ「おまつりおんど」）。1 回目がこんらんなどで失敗して、使ったことにならなければ、
/// そのまま番を終える（上級ガイド p.5、39）。互換モードでは、C++ 版と同じく失敗しても使える。
pub(crate) fn second_attack_choices(
    state: &GameState,
    turn: TurnInfo,
    attacker: PokemonId,
    own: bool,
) -> Vec<Choice> {
    let player = turn.player();
    let derived = state.derived();
    let active = state.zones(player).active();
    let Some((active, twice)) = active
        .filter(|active| active.id() == attacker)
        .and_then(|active| Some((active, derived.pokemon(active.card())?.attacks_twice()?)))
    else {
        return Vec::new();
    };
    let used = match state.config().rules {
        RuleSet::Official => state
            .history()
            .last_attack(player)
            .is_some_and(|used| used.turn == turn.number_nonzero()),
        RuleSet::CabtCompatible => true,
    };
    let own_only = match twice {
        TwiceWith::OwnAttacks => true,
        TwiceWith::AnyAttack => false,
    };
    if !used || (own_only && !own) {
        return Vec::new();
    }
    let inherited = state.inherited_card(active);
    let mut choices = attack_choices(state, turn, derived);
    choices.retain(|choice| {
        if let Choice::AttackOf { card, .. } = choice {
            return !own_only || inherited == Some(*card);
        }
        matches!(choice, Choice::Attack { .. })
    });
    choices
}

/// 宣言するワザ。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Declaration {
    /// ベンチから使うなら、そのポケモン。
    pub(crate) from_bench: Option<CardIdx>,
    /// ほかのカードに書かれているワザなら、そのカード。
    pub(crate) of: Option<CardIdx>,
    /// ワザの並び順。
    pub(crate) attack: AttackIndex,
    /// 2 回連続で使うワザの、2 回目か。
    pub(crate) second: bool,
}

/// ワザを宣言する。ワザのあとは番が終わる（上級ガイド p.4）。ワザを 2 回連続で使えるポケモンなら、その前に
/// 2 回目を使うかを選ぶ。
///
/// # Errors
///
/// 手番のプレイヤーのバトルポケモンがいない：[`InternalError::NoActive`]
pub(crate) fn declare(
    state: &mut GameState,
    declaration: Declaration,
) -> Result<(), InternalError> {
    let Declaration {
        from_bench,
        of,
        attack,
        second,
    } = declaration;
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let active = state.zones(player).active().map(FieldPokemon::card);
    let card = from_bench
        .or(active)
        .ok_or(InternalError::NoActive(player))?;
    let attacker = state.pokemon_id(card).ok_or(ZoneError::NotInPlay(card))?;
    let is_own = of.is_none_or(|of| {
        let user = field_pokemon(state, attacker);
        user.and_then(|user| state.inherited_card(user)) == Some(of)
    });
    let of = match of {
        Some(of) => Some(state.card(of).ok_or(ZoneError::UnknownCard(of))?.id()),
        None => None,
    };
    if let Some(pokemon) = state.pokemon_ref(card) {
        state.emit(Event::AttackUsed {
            pokemon,
            attack,
            of,
        });
    }
    let own = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
    let mut resolver = EffectFrame::new(state, Effect::seq([]), Origin::Attack(card))?;
    resolver.use_attack(AttackRef {
        card: of.unwrap_or(own),
        attack,
    });
    // 2 回目なら、番を終えるフレームは 1 回目に積んである。
    if !second {
        state.push_frame(Frame::Turn(TurnFrame::End));
        state.push_frame(Frame::Turn(TurnFrame::SecondAttack {
            attacker,
            own: is_own,
        }));
    }
    // きぜつのあとにバトル場に出たポケモンの特性は、番を終える前に使う（公式 Q&A のテツノブジンex）。
    state.push_frame(Frame::Turn(TurnFrame::DeclaredAbilities));
    state.push_frame(Frame::Attack(AttackFrame {
        attacker,
        card,
        attack,
        of,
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
    /// 宣言したときの、ワザを使うポケモンのいちばん上のカード。
    card: CardIdx,
    attack: AttackIndex,
    /// ほかのカードに書かれているワザを宣言したなら、そのカード。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    of: Option<CardId>,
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
    next_part: u8,
    /// 段階 3〜5 の効果とダメージを解決するフレーム。変数と、ダメージを受けたポケモンを持つ。
    resolver: EffectFrame,
    /// 段階 2a で、オモテが出たコインの数。次のコインから続けるのに使う。
    #[serde(default)]
    fail_coins: u8,
}

/// ワザの手順の中の位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttackPlace {
    stage: AttackStage,
    next_part: u8,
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
                        self.remember_start(state);
                        self.spend_limited_use(state)?;
                        self.enter_next_part(state)?;
                    }
                    None => return Ok(self.wait_for_coin(state)),
                },
                AttackStage::BeforeDamage | AttackStage::Damage | AttackStage::Effects => {
                    let advance = self.ctx.resolver.advance(state)?;
                    if let Some(place) = self.ctx.resolver.take_restart() {
                        self.stage = place.stage;
                        self.ctx.next_part = place.next_part;
                    }
                    match advance {
                        Advance::Waiting => {
                            state.push_frame(Frame::Attack(self));
                            return Ok(Progress::Running);
                        }
                        Advance::Flipping => return Ok(self.wait_for_coin(state)),
                        first @ (Advance::TakingPrizes { .. }
                        | Advance::PayingToAttach { .. }
                        | Advance::UsingSupporter { .. }) => {
                            state.push_frame(Frame::Attack(self));
                            first.push_frames(state)?;
                            return Ok(Progress::Running);
                        }
                        Advance::Won(player) => {
                            return Ok(Progress::Finished(Outcome::Win(player)));
                        }
                        Advance::Done => {}
                    }
                    if let Some(attack) = self.ctx.resolver.take_next_attack() {
                        self.copy(state, attack)?;
                    // 失敗しても、それまでに与えたダメージの「受けたとき」は段階 6 で照合する。
                    } else if self.ctx.resolver.attack_failed() {
                        self.stage = AttackStage::AfterEffects;
                    } else {
                        self.enter_next_part(state)?;
                    }
                    // 部分の効果でつけたエネルギーの「エネルギーをつけるたび」は、次の部分の前に行う
                    // （上級ガイド p.54）。
                    state.push_frame(Frame::Attack(self));
                    trigger::queue_moves(state);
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
                            self.of,
                        );
                        if self.ctx.resolver.borrows_gx_attack(state) {
                            state.history_mut().mark_gx_by_effect(player);
                        }
                    }
                    // 段階 6。ワザのダメージを受けたポケモンの効果を、きぜつの確認の前に行う（上級ガイド p.5、51〜52）。
                    self.stage = AttackStage::FillActive;
                    state.push_frame(Frame::Attack(self));
                    trigger::queue(state, TriggerTiming::OnDamaged);
                    // ワザの効果で入れ替わったポケモンの特性は、効果のあと、ダメージを受けたときの効果より先に
                    // 使う。ガイドに記述が無く、C++ 版に合わせる。
                    state.push_frame(Frame::Turn(TurnFrame::DeclaredAbilities));
                    return Ok(Progress::Running);
                }
                AttackStage::FillActive => {
                    // ベンチを減らすのは、次のバトルポケモンを出すことより先（公式 Q&A のゼロの大空洞）。多く
                    // ついているどうぐも同じにする（ガイドに記述なし）。
                    let current = state.turn().ok_or(InternalError::NotInTurn)?.player();
                    let trims = knockout::fit_field(state, current);
                    if !trims.is_empty() {
                        state.push_frame(Frame::Attack(self));
                        state.push_frames(trims.into_iter());
                        return Ok(Progress::Running);
                    }
                    self.stage = AttackStage::KnockOut;
                    state.push_frame(Frame::Attack(self));
                    knockout::fill_empty_active(state)?;
                    return Ok(Progress::Running);
                }
                AttackStage::KnockOut => {
                    knockout::keep_survivors(state, self.ctx.resolver.survivors())?;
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
        let owner = state.card(card)?.owner();
        for source in sources.into_iter().skip(self.ctx.fail_coins.into()) {
            let face = state.flip_effect_coin(owner)?;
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

    /// 段階 2b。こんらんならコインを投げ、ウラならワザを使おうとしたポケモンにダメカンをのせ、失敗にする。
    /// 数は、こんらんにした効果が決めていなければ 3 個。ワザを使ったことにはならない（上級ガイド p.5）。コインの結果を待つなら `None`。
    fn fails_by_confusion(&self, state: &mut GameState) -> Result<Option<bool>, InternalError> {
        const CONFUSION_COUNTERS: u8 = 3;
        let confused = field_pokemon(state, self.attacker)
            .filter(|pokemon| pokemon.conditions().has(SpecialCondition::Confused));
        let Some(pokemon) = confused else {
            return Ok(Some(false));
        };
        let card = pokemon.card();
        let counters = pokemon.conditions().confusion_counters();
        let counters = DamageCounters(counters.unwrap_or(CONFUSION_COUNTERS).into());
        let Some(face) = state.flip_coin_of(card) else {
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
        state.put_damage_counters(card, counters, None)?;
        Ok(Some(true))
    }

    /// 今解決しているワザ。前の版の保存データには無いので、無ければ宣言したワザ。
    fn current(&self, state: &GameState) -> Option<AttackRef> {
        self.ctx.resolver.attack().or_else(|| {
            Some(AttackRef {
                card: state.card(self.card)?.id(),
                attack: self.attack,
            })
        })
    }

    /// 効果で選んだワザ `attack` を、このワザとして使う。書かれている使える条件を満たさなければ、何もせずに
    /// ワザを終える（公式 Q&A のギラティナ「カオスクローラー」）。
    fn copy(&mut self, state: &mut GameState, attack: AttackRef) -> Result<(), InternalError> {
        self.ctx.resolver.pass(AttackPlace {
            stage: self.stage,
            next_part: self.ctx.next_part,
        });
        self.ctx.resolver.use_attack(attack);
        self.ctx.next_part = 0;
        let user = field_pokemon(state, self.attacker).map(FieldPokemon::card);
        if let Some(pokemon) = user.and_then(|card| state.pokemon_ref(card)) {
            state.emit(Event::AttackCopied { pokemon, attack });
        }
        let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
        let usable = attack_def(state, attack)
            .is_some_and(|def| condition_holds(state, &def, player, self.attacker));
        if usable {
            self.spend_limited_use(state)?;
            self.enter_next_part(state)
        } else {
            self.stage = AttackStage::AfterEffects;
            Ok(())
        }
    }

    /// 今のワザの `part` で行う効果。先に投げたコインは除く。
    fn part_effect(&self, def: &AttackDef, part: AttackPart) -> Option<Effect> {
        let effect = def.effect(part)?;
        if part == AttackPart::Effects && self.ctx.resolver.flipped_early() {
            split_first_flip(effect.clone()).map_or(Some(effect), |(_, rest)| Some(rest))
        } else {
            Some(effect)
        }
    }

    /// 今のワザが VSTAR パワーか GX ワザなら、使ったと記録する。コインやこんらんで失敗したワザは数えず、相手のポケモンの
    /// ワザを使ったときは、使ったプレイヤーのものに数える（公式 Q&A のオイルかけ、キュウコンV「きゅうびへんげ」）。
    fn spend_limited_use(&mut self, state: &mut GameState) -> Result<(), InternalError> {
        let attack = self.current(state);
        let def = attack.and_then(|attack| attack_def(state, attack));
        let (vstar_power, gx_attack) =
            def.map_or((false, false), |def| (def.vstar_power, def.gx_attack));
        if vstar_power || gx_attack {
            let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
            let history = state.history_mut();
            if vstar_power {
                // コインを投げる VSTAR パワーのワザは無いので、もどす手順は持たない。
                self.ctx.resolver.forget_first_coins();
                history.record_vstar_power(player);
            }
            if gx_attack {
                history.record_gx_attack(player);
            }
        }
        Ok(())
    }

    /// 次の部分の段階に進む。行うことの無い部分は飛ばし、部分が残っていなければ段階 6 に進む。
    fn enter_next_part(&mut self, state: &GameState) -> Result<(), InternalError> {
        let def = self
            .current(state)
            .and_then(|attack| attack_def(state, attack))
            .ok_or(InternalError::NoAttack(self.attack))?;
        while let Some(&part) = def.parts().get(usize::from(self.ctx.next_part)) {
            self.ctx.next_part = self.ctx.next_part.saturating_add(1);
            if let Some(mut effect) = self.part_effect(&def, part) {
                match part {
                    AttackPart::BeforeDamage => {}
                    AttackPart::Damage => {
                        self.change_base(state, &mut effect);
                        // 効果のあとのダメージなら、もう場にいないことがある。
                        if let Some(energy) = self.energy(state) {
                            self.ctx.resolver.remember_energy(Some(energy));
                        }
                        // ダメージを与えると前のコインまでもどせないので、続く効果のコインを先に投げる。
                        if self.ctx.resolver.may_restart()
                            && def
                                .parts()
                                .iter()
                                .skip(self.ctx.next_part.into())
                                .any(|&part| part == AttackPart::Effects)
                            && let Some((flip, _)) =
                                def.effect(AttackPart::Effects).and_then(split_first_flip)
                        {
                            self.ctx.resolver.set_flipped_early();
                            effect = Effect::seq([flip, effect]);
                        }
                    }
                    AttackPart::Effects => {
                        let mut passed = def.parts().iter().take(usize::from(self.ctx.next_part));
                        if state.catalog().traits_in_game().never_discarded
                            && passed.any(|&part| part == AttackPart::Damage)
                            && def.effect(AttackPart::Damage).is_some()
                        {
                            self.ctx.resolver.pass_damage(state);
                        }
                        if !self.ctx.resolver.remembers_energy() {
                            self.ctx.resolver.remember_energy(self.energy(state));
                        }
                    }
                }
                self.ctx.resolver.start(effect);
                self.stage = part.stage();
                return Ok(());
            }
        }
        self.stage = AttackStage::AfterEffects;
        Ok(())
    }

    /// ワザを使い始めたときの HP で変わる効果が対戦にあれば、使うポケモンの今の HP を覚える。
    fn remember_start(&mut self, state: &GameState) {
        if !state.catalog().traits_in_game().strengthens_hurt_user {
            return;
        }
        let user = field_pokemon(state, self.attacker).map(FieldPokemon::card);
        let hp = user.and_then(|card| AttackerHp::now(state, state.derived(), card));
        self.ctx.resolver.remember_start(hp);
    }

    /// ワザを使っているポケモンの、今のエネルギー。
    fn energy(&self, state: &GameState) -> Option<AttackerEnergy> {
        let card = field_pokemon(state, self.attacker)?.card();
        AttackerEnergy::now(state, state.derived(), card)
    }

    /// 「このポケモンの「●●」のダメージは「+50」される」を受けていれば、相手のバトルポケモンへのダメージの素点に
    /// 反映する。
    ///
    /// 「●●」は、宣言したワザの名前で比べる。効果で使えるようになったほかのカードのワザにも働くが、「このワザとして
    /// 使う」で選んだワザには働かない（公式 Q&A のミュウex「オールマイティー」とピクシー「ゆびをふる」が使う
    /// 「コメットパンチ」）。
    fn change_base(&self, state: &GameState, damage: &mut Effect) {
        let changes = field_pokemon(state, self.attacker).and_then(|pokemon| {
            let id = state.card(pokemon.card())?.id();
            let values = state.derived().pokemon(pokemon.card())?;
            Some(values.attack_damage_changes(id))
        });
        let own = state.card(self.card).map(CardInstance::id);
        let declared = own.map(|own| AttackRef {
            card: self.of.unwrap_or(own),
            attack: self.attack,
        });
        let used = declared.filter(|_| self.current(state) == declared);
        let (Some(changes), Some(used)) = (changes, used) else {
            return;
        };
        let name = |attack| printed_attack(state, attack).map(|attack| &attack.name);
        // 「●●になる」は最も大きい値、「＋●●」は合計。
        let mut change = None;
        for (changed, next) in changes {
            if changed == used || name(changed) == name(used) {
                let (becomes, more): (Option<u16>, u16) = change.unwrap_or_default();
                change = Some(match next {
                    BaseDamageChange::Become(damage) => (becomes.max(Some(damage)), more),
                    BaseDamageChange::More(added) => (becomes, more.saturating_add(added)),
                });
            }
        }
        let Some((becomes, more)) = change else {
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

    pub(crate) fn resolver_mut(&mut self) -> &mut EffectFrame {
        &mut self.ctx.resolver
    }

    /// 今の部分のあとに行う部分の効果。
    fn later_parts(&self, state: &GameState) -> Vec<Effect> {
        let def = self
            .current(state)
            .and_then(|attack| attack_def(state, attack));
        def.iter()
            .flat_map(|def| {
                let parts = def.parts().iter().skip(self.ctx.next_part.into());
                parts.filter_map(|&part| self.part_effect(def, part))
            })
            .collect()
    }

    /// 待っている選択の目的。[`EffectFrame::choice_purpose`] を参照。
    pub(crate) fn choice_purpose(&self, state: &GameState) -> Option<ChoicePurpose> {
        let later = self.later_parts(state);
        self.ctx.resolver.choice_purpose(state, &later)
    }

    /// 効果の変数のうち、`viewer` に見えないカードが入っていて、もう読まないものを空にする。
    pub(crate) fn drop_unread_cards(&mut self, state: &GameState, viewer: PlayerId) {
        let later = self.later_parts(state);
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
            AttackStage::FailCoin | AttackStage::Confusion => {
                let zones = state.zones(player);
                let is_user = |pokemon: &FieldPokemon| {
                    pokemon.id() == self.attacker && pokemon.card() == self.card
                };
                let attack = self.current(state);
                let def = attack.and_then(|attack| attack_def(state, attack));
                zones.active().is_some_and(is_user)
                    || (def.is_some_and(|def| def.usable_from_bench)
                        && zones.bench().iter().any(is_user))
            }
            AttackStage::BeforeDamage
            | AttackStage::Damage
            | AttackStage::Effects
            | AttackStage::AfterEffects => on_field.is_none_or(|pokemon| {
                pokemon.card() == self.card || pokemon.evolved_from().contains(&self.card)
            }),
            // 「このカードと入れ替える」特性で、いちばん上のカードが変わることがある。
            AttackStage::OnDamaged | AttackStage::FillActive | AttackStage::KnockOut => true,
        };
        state
            .card(self.card)
            .is_some_and(|card| card.owner() == player)
            && attacker_matches
            && self
                .current(state)
                .is_some_and(|attack| attack_def(state, attack).is_some())
            && self.ctx.resolver.origin() == Origin::Attack(self.card)
            && self.ctx.resolver.pokemon() == Some(self.attacker)
            && self.ctx.resolver.is_consistent(state)
    }
}

#[cfg(test)]
mod tests;
