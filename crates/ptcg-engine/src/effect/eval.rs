//! 効果の木の式と条件を、今の盤面で求める。状態は変えない。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use crate::applied::Origin;
use crate::attachment::can_attach;
use crate::attack::{AttackDef, attack_def, cabt_allows, limited_use_left};
use crate::card::CardInstance;
use crate::catalog::{
    CardKind, CardTag, EnergyFilter, EnergyType, Evolutions, Hp, Provides, Stage, TrainerKind,
};
use crate::config::RuleSet;
use crate::damage::DamageCounters;
use crate::derived::{EnergyUnit, PokemonDerived};
use crate::history::{Happening, KnockOutRecord, UsedAttack};
use crate::ids::{AttackIndex, AttackRef, CardId, CardIdx, PlayerId, PokemonId, Skill};
use crate::knockout::AttackKnockOut;
use crate::play::{has_room_for_tool, supporter_usable};
use crate::state::GameState;
use crate::trigger::EventFacts;
use crate::turn::{TurnInfo, evolution_timing_allows};
use crate::zones::{FieldPokemon, Zone};

use super::frame::trainer_kind;
use super::tree::{
    AttackSource, CardFilter, CardSource, CardZone, Cmp, Cond, EvolveTiming, Expr, LastAttacker,
    PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, Target, Var,
};

/// 変数に入れた値。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Value {
    /// カード。並びは見た順か選んだ順。
    Cards(Vec<CardIdx>),
    /// 場のポケモン。並びは選んだ順。
    Pokemon(Vec<PokemonId>),
    /// 数。
    Counters(u32),
    /// コインの結果。
    Coins {
        /// オモテの数。
        heads: u32,
        /// ウラの数。
        tails: u32,
    },
    /// 選んだワザ。
    Attack(AttackRef),
    /// ダメカンを取り除いたポケモンと、取り除いた数。1 個も取り除けなかったポケモンは入れない。
    Removed(Vec<(PokemonId, DamageCounters)>),
}

impl Cmp {
    /// `a` と `b` が、この比べ方を満たすか。
    pub(super) fn holds(self, a: u32, b: u32) -> bool {
        match self {
            Cmp::Eq => a == b,
            Cmp::Ne => a != b,
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }
}

/// 1 つの効果の解決の中の変数。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Vars(BTreeMap<Var, Value>);

impl Vars {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn set(&mut self, var: Var, value: Value) {
        self.0.insert(var, value);
    }

    pub(crate) fn clear(&mut self, var: Var) {
        self.0.remove(&var);
    }

    /// 変数に入れたカード。カードでないか、入れていなければ空。
    pub(crate) fn cards(&self, var: Var) -> &[CardIdx] {
        match self.0.get(&var) {
            Some(Value::Cards(cards)) => cards,
            Some(
                Value::Pokemon(_)
                | Value::Counters(_)
                | Value::Coins { .. }
                | Value::Attack(_)
                | Value::Removed(_),
            )
            | None => &[],
        }
    }

    /// どの選択でも、1 つも選んでいないか。選択のほかの値があれば `false`。
    pub(crate) fn nothing_chosen(&self) -> bool {
        self.0.values().all(|value| match value {
            Value::Cards(cards) => cards.is_empty(),
            Value::Pokemon(pokemon) => pokemon.is_empty(),
            Value::Counters(_) | Value::Coins { .. } | Value::Attack(_) | Value::Removed(_) => {
                false
            }
        })
    }

    /// どれかの変数に入っているポケモン。
    pub(crate) fn all_pokemon(&self) -> impl Iterator<Item = PokemonId> + '_ {
        self.0
            .values()
            .flat_map(|value| match value {
                Value::Pokemon(pokemon) => pokemon.as_slice(),
                Value::Cards(_)
                | Value::Counters(_)
                | Value::Coins { .. }
                | Value::Attack(_)
                | Value::Removed(_) => &[],
            })
            .copied()
    }

    /// カードを入れた変数。1 枚も選ばなかったものも含む。
    pub(crate) fn card_vars(&self) -> Vec<Var> {
        let is_cards = |value: &Value| match value {
            Value::Cards(_) => true,
            Value::Pokemon(_)
            | Value::Counters(_)
            | Value::Coins { .. }
            | Value::Attack(_)
            | Value::Removed(_) => false,
        };
        self.0
            .iter()
            .filter(|(_, value)| is_cards(value))
            .map(|(&var, _)| var)
            .collect()
    }

    /// 変数に入れたポケモン。ポケモンでないか、入れていなければ空。
    pub(crate) fn pokemon(&self, var: Var) -> &[PokemonId] {
        match self.0.get(&var) {
            Some(Value::Pokemon(pokemon)) => pokemon,
            Some(
                Value::Cards(_)
                | Value::Counters(_)
                | Value::Coins { .. }
                | Value::Attack(_)
                | Value::Removed(_),
            )
            | None => &[],
        }
    }

    /// 変数に入れたコインのオモテとウラの数。コインでないか、入れていなければ 0。
    pub(crate) fn coins(&self, var: Var) -> (u32, u32) {
        match self.0.get(&var) {
            Some(&Value::Coins { heads, tails }) => (heads, tails),
            Some(
                Value::Cards(_)
                | Value::Pokemon(_)
                | Value::Counters(_)
                | Value::Attack(_)
                | Value::Removed(_),
            )
            | None => (0, 0),
        }
    }

    /// 変数に入れたワザ。
    pub(crate) fn attack(&self, var: Var) -> Option<AttackRef> {
        match self.0.get(&var) {
            Some(&Value::Attack(attack)) => Some(attack),
            Some(
                Value::Cards(_)
                | Value::Pokemon(_)
                | Value::Counters(_)
                | Value::Coins { .. }
                | Value::Removed(_),
            )
            | None => None,
        }
    }

    /// 変数に入れた、ダメカンを取り除いたポケモンと数。取り除いた数でないか、入れていなければ空。
    pub(crate) fn removed(&self, var: Var) -> &[(PokemonId, DamageCounters)] {
        match self.0.get(&var) {
            Some(Value::Removed(removed)) => removed,
            Some(
                Value::Cards(_)
                | Value::Pokemon(_)
                | Value::Counters(_)
                | Value::Coins { .. }
                | Value::Attack(_),
            )
            | None => &[],
        }
    }

    /// くり返しやコインの回数になる数が、どれも 1 つの効果で起こる範囲か。
    pub(super) fn are_small(&self) -> bool {
        const MOST: u32 = 1_000;
        self.0.values().all(|value| match value {
            &Value::Counters(count) => count <= MOST,
            &Value::Coins { heads, tails } => heads <= MOST && tails <= MOST,
            Value::Removed(removed) => total(removed) <= MOST,
            Value::Cards(_) | Value::Pokemon(_) | Value::Attack(_) => true,
        })
    }

    /// 変数に入れたものの数。取り除いたダメカンなら、その数。
    fn count(&self, var: Var) -> u32 {
        let len = |len: usize| u32::try_from(len).unwrap_or(u32::MAX);
        match self.0.get(&var) {
            Some(Value::Cards(cards)) => len(cards.len()),
            Some(Value::Pokemon(pokemon)) => len(pokemon.len()),
            Some(&Value::Coins { heads, tails }) => heads.saturating_add(tails),
            Some(&Value::Counters(counters)) => counters,
            Some(Value::Removed(removed)) => total(removed),
            Some(Value::Attack(_)) => 1,
            None => 0,
        }
    }
}

/// 取り除いたダメカンの合計。
fn total(removed: &[(PokemonId, DamageCounters)]) -> u32 {
    removed.iter().fold(0, |sum, &(_, counters)| {
        sum.saturating_add(counters.0.into())
    })
}

/// `owner` が手札から使ったサポートか、`owner` のポケモンが使うワザの効果 `origin` を、相手プレイヤーとその手札が
/// 受けないか。
pub(super) fn opponent_ignores(state: &GameState, origin: Origin, owner: PlayerId) -> bool {
    if !state.catalog().traits_in_game().shields_player {
        return false;
    }
    match origin {
        Origin::Trainer(card) => {
            trainer_kind(state, card) == Some(TrainerKind::Supporter)
                && state.derived().no_supporter_effects(owner.opponent())
        }
        Origin::Attack(_) => state.derived().no_attack_effects(owner.opponent()),
        Origin::Ability(_) | Origin::Tool(_) | Origin::Energy(_) => false,
    }
}

/// 式と条件を求めるときの文脈。効果を使ったプレイヤーと出どころのポケモン、変数。
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    pub(crate) state: &'a GameState,
    pub(crate) owner: PlayerId,
    pub(crate) pokemon: Option<PokemonId>,
    pub(crate) vars: &'a Vars,
    /// 手札から使おうとしているトレーナーズ。使うと手札を離れるので、手札のカードに数えない。
    pub(crate) playing: Option<CardIdx>,
    /// 効果の出どころ。使う前の判定では、手札から使うトレーナーズのほかは `None`。
    pub(crate) source: Option<Origin>,
    /// 解決しているワザのダメージできぜつするポケモン。
    pub(crate) knocked_out: &'a [(PokemonId, AttackKnockOut)],
    /// 解決しているワザが、相手のバトルポケモンに与えたダメージの合計。
    pub(crate) damage_dealt: u32,
    /// 変数に入っていても、もう動かせないカード（`EffectFrame::pass_damage`）。
    pub(crate) out_of_reach: &'a [CardIdx],
    /// 解決しているワザまでに使ったワザ。
    pub(crate) attacks: UsedAttacks<'a>,
    /// 効果が働いた出来事。
    pub(crate) event: EventFacts,
}

/// 宣言したワザと、その効果で使ったワザ。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct UsedAttacks<'a> {
    /// 使った順。最後が、解決しているワザ。
    pub(crate) used: &'a [AttackRef],
    /// `used` のうち、最後に盤面が変わるか、コインを投げるより前に使ったワザの数。
    pub(crate) before_change: usize,
}

impl<'a> UsedAttacks<'a> {
    /// もう一度選んでも、同じ選択をくり返すだけのワザ。
    fn repeating(self) -> &'a [AttackRef] {
        self.used.get(self.before_change..).unwrap_or_default()
    }

    /// 始めの選択として、宣言したワザの効果で選んでいるなら、そのワザ。C++ 版は、宣言するときに、ここで選ぶ
    /// ワザまで決める。
    fn declaring(self) -> Option<AttackRef> {
        match self.used {
            &[declared] if self.before_change == 0 => Some(declared),
            _ => None,
        }
    }
}

impl<'a> Scope<'a> {
    pub(crate) fn player(&self, spec: PlayerSpec) -> PlayerId {
        match spec {
            PlayerSpec::You => self.owner,
            PlayerSpec::Opponent => self.owner.opponent(),
        }
    }

    /// `player` の手札のうち、使おうとしているトレーナーズを除いたもの。
    fn hand(&self, player: PlayerSpec) -> impl Iterator<Item = CardIdx> + 'a {
        let playing = self.playing;
        let hand = self.state.zones(self.player(player)).hand();
        hand.iter()
            .copied()
            .filter(move |&card| Some(card) != playing)
    }

    /// `from` のカードに書かれているワザ。カードの並びの順で、同じカードはまとめる。
    ///
    /// 選んで使う（`to_use`）ときは、すでに使ったワザと同じ定義のワザを除く。盤面が変わらないので、同じ選択を
    /// くり返すだけになる（ピクシー「ゆびをふる」どうしなど。ガイドと Q&A に記述なし）。C++ 版も、宣言した
    /// ワザから選ぶときのほかは除く。
    pub(crate) fn attack_options(
        &self,
        from: &AttackSource,
        to_use: bool,
    ) -> Vec<(CardIdx, AttackRef)> {
        let state = self.state;
        let from_any = from.any_attack();
        let except_gx = !std::ptr::eq(from, from_any);
        let from = from_any;
        let cards: Vec<CardIdx> = match from {
            &AttackSource::Pokemon(group, filter) => {
                let pokemon = self.pokemon_group(group, filter).into_iter();
                pokemon
                    .flat_map(|pokemon| state.text_cards(pokemon))
                    .collect()
            }
            &AttackSource::EvolvedFrom(target) => {
                let pokemon = self.targets(target).into_iter();
                let cards = pokemon.flat_map(|pokemon| pokemon.evolved_from());
                cards.copied().collect()
            }
            AttackSource::Cards(var, filter) => {
                let cards = self.vars.cards(*var).iter().copied();
                cards
                    .filter(|&card| self.matches(card, filter, &[]))
                    .collect()
            }
            // 重ねても同じで、`any_attack` が外している。
            AttackSource::ExceptGx(_) => Vec::new(),
        };
        let no_gx = to_use && self.cannot_use_gx();
        let mut seen: Vec<CardId> = Vec::new();
        let mut options = Vec::new();
        for card in cards {
            let Some(id) = state.card(card).map(CardInstance::id) else {
                continue;
            };
            if seen.contains(&id) || is_unknown_card(state, card, id) {
                continue;
            }
            seen.push(id);
            let attacks = state.catalog().pokemon(id).map_or(0, |p| p.attacks.len());
            options.extend(
                (0..u8::try_from(attacks).unwrap_or(u8::MAX))
                    .map(|attack| AttackRef {
                        card: id,
                        attack: AttackIndex(attack),
                    })
                    .filter(|&attack| {
                        attack_def(state, attack).is_some_and(|def| {
                            self.offers(from, attack, &def)
                                && !(def.gx_attack && (except_gx || no_gx))
                                && (!to_use || self.may_be_used(&def))
                        })
                    })
                    .map(|attack| (card, attack)),
            );
        }
        options
    }

    /// 1 つ前の番に `player` のポケモンが使ったワザのうち、このワザとして使えるものと、その番に何番目に使ったか。
    /// `order` があれば、その番目のものだけ。
    pub(crate) fn recorded_attacks(
        &self,
        player: PlayerSpec,
        except_gx: bool,
        order: Option<u8>,
    ) -> Vec<(u8, AttackRef)> {
        let state = self.state;
        let no_gx = except_gx || self.cannot_use_gx();
        let history = state.history();
        let used = history.attacks_last_turn(state.turn(), self.player(player));
        (0..)
            .zip(used)
            .filter(|&(at, _)| order.is_none_or(|order| order == at))
            .filter_map(|(at, used)| {
                let card = used.of.or_else(|| Some(state.card(used.card?)?.id()))?;
                let attack = used.attack;
                Some((at, AttackRef { card, attack }))
            })
            .filter(|&(_, attack)| {
                attack_def(state, attack)
                    .is_some_and(|def| !(no_gx && def.gx_attack) && self.may_be_used(&def))
            })
            .collect()
    }

    /// 効果を使っているポケモンの、今の値。
    fn user_values(&self) -> Option<&'a PokemonDerived> {
        let user = self.pokemon.and_then(|id| field_pokemon(self.state, id))?;
        self.state.derived().pokemon(user.card())
    }

    /// 効果を使っているポケモンが、GX ワザを使えない効果を受けているか。
    fn cannot_use_gx(&self) -> bool {
        self.user_values()
            .is_some_and(PokemonDerived::cannot_use_gx_attacks)
    }

    /// `def` のワザを、このワザとして使えるか。
    fn may_be_used(&self, def: &AttackDef) -> bool {
        let state = self.state;
        let declaring =
            state.config().rules == RuleSet::CabtCompatible && self.attacks.declaring().is_some();
        let mut repeating = self.attacks.repeating().iter();
        if !declaring && repeating.any(|&used| attack_def(state, used).as_deref() == Some(def)) {
            return false;
        }
        // すでに VSTAR パワーを使っていれば、そのワザは選べない（公式 Q&A のレジドラゴVSTAR「りゅうむそう」）。
        // GX ワザも同じ（公式 Q&A のミュウツー&ミュウGX「パーフェクション」）。
        // GX ワザの効果で選ぶなら、その 1 回は今使っているワザのものなので、GX ワザも選べる（公式 Q&A のゾロアークGX
        // 「トリックスターGX」と「れいとうビームGX」）。ほかのワザを選ぶ VSTAR パワーのワザは無い。
        let mut using = self.attacks.used.iter();
        def.gx_attack && using.any(|&used| attack_def(state, used).is_some_and(|def| def.gx_attack))
            || limited_use_left(state, self.owner, self.user_values(), def)
    }

    /// 設定のルールで、このワザとして使うワザに `attack` を選ばせるか。C++ 版は、宣言するときに選んだワザまで
    /// 決めるので、宣言させないワザは、このワザとしても選ばせない。
    fn offers(&self, from: &AttackSource, attack: AttackRef, def: &AttackDef) -> bool {
        match (
            self.state.config().rules,
            from,
            self.attacks.declaring(),
            self.pokemon,
        ) {
            (RuleSet::CabtCompatible, AttackSource::Pokemon(..), Some(declared), Some(pokemon)) => {
                cabt_allows(self.state, self.owner, pokemon, &[declared, attack], def)
            }
            (RuleSet::Official | RuleSet::CabtCompatible, _, _, _) => true,
        }
    }

    /// 対象の場のポケモン。今は場にいないものは除く。
    pub(crate) fn targets(&self, target: Target) -> Vec<&'a FieldPokemon> {
        let state = self.state;
        match target {
            Target::This => self
                .pokemon
                .and_then(|id| field_pokemon(state, id))
                .into_iter()
                .collect(),
            Target::Active(player) => state
                .zones(self.player(player))
                .active()
                .into_iter()
                .collect(),
            Target::Bench(player) => state.zones(self.player(player)).bench().iter().collect(),
            Target::Field(player) => state.zones(self.player(player)).field().collect(),
            Target::BothFields => [PlayerSpec::You, PlayerSpec::Opponent]
                .into_iter()
                .flat_map(|player| state.zones(self.player(player)).field())
                .collect(),
            Target::FieldExceptThis(player) => {
                let field = state.zones(self.player(player)).field();
                field
                    .filter(|pokemon| Some(pokemon.id()) != self.pokemon)
                    .collect()
            }
            // 何度選んだポケモンも、1 匹として数える。
            Target::Chosen(var) => {
                let chosen = self.vars.pokemon(var);
                let first = |&(at, id): &(usize, &PokemonId)| {
                    !chosen.iter().take(at).any(|before| before == id)
                };
                let chosen = chosen.iter().enumerate().filter(first);
                let chosen = chosen.filter_map(|(_, &id)| field_pokemon(state, id));
                let put_in_play = self.vars.cards(var).iter().filter_map(|&card| {
                    let zones = PlayerId::ALL.into_iter().map(|player| state.zones(player));
                    zones
                        .filter_map(|zones| zones.find_pokemon(card))
                        .map(|(_, pokemon)| pokemon)
                        .next()
                });
                chosen.chain(put_in_play).collect()
            }
            Target::EventPokemon => {
                let pokemon = self.event.pokemon;
                pokemon
                    .and_then(|id| field_pokemon(state, id))
                    .into_iter()
                    .collect()
            }
            Target::AttackUser => state
                .turn()
                .and_then(|turn| {
                    let used = state.history().last_attack(turn.player())?;
                    (used.turn == turn.number_nonzero()).then_some(used)
                })
                .and_then(|used| {
                    field_pokemon(state, used.pokemon)
                        .filter(|pokemon| used.card.is_none_or(|card| card == pokemon.card()))
                })
                .into_iter()
                .collect(),
        }
    }

    /// 選ぶ元の場のポケモンのうち、`filter` を満たすもの。バトル場、ベンチの順。
    pub(crate) fn pokemon_group(
        &self,
        group: PokemonGroup,
        filter: PokemonFilter,
    ) -> Vec<&'a FieldPokemon> {
        let zones = |spec| self.state.zones(self.player(spec));
        let pokemon: Vec<&FieldPokemon> = match group {
            PokemonGroup::Active(player) => zones(player).active().into_iter().collect(),
            PokemonGroup::Bench(player) => zones(player).bench().iter().collect(),
            PokemonGroup::Field(player) => zones(player).field().collect(),
            PokemonGroup::BothFields => zones(PlayerSpec::You)
                .field()
                .chain(zones(PlayerSpec::Opponent).field())
                .collect(),
            PokemonGroup::BothBenches => {
                let benches = [PlayerSpec::You, PlayerSpec::Opponent].map(|p| zones(p).bench());
                benches.into_iter().flatten().collect()
            }
        };
        let least = matches!(filter, PokemonFilter::LeastRemainingHpExceptThis).then(|| {
            let others = pokemon.iter().filter(|p| Some(p.id()) != self.pokemon);
            others.filter_map(|p| self.remaining_hp(p)).min()
        });
        // 派生値は重いので、タイプで絞るときだけ求める。
        let reads_type = matches!(
            filter,
            PokemonFilter::OfType(_)
                | PokemonFilter::OtherOfType(..)
                | PokemonFilter::EvolvedOfType(_)
        );
        let derived = reads_type.then(|| self.state.derived());
        let is_of_type = |pokemon: &FieldPokemon, wanted| {
            derived
                .as_ref()
                .and_then(|derived| derived.pokemon(pokemon.card()))
                .is_some_and(|values| values.types().contains(&wanted))
        };
        pokemon
            .into_iter()
            .filter(|pokemon| match filter {
                PokemonFilter::Any => true,
                PokemonFilter::Damaged => pokemon.damage_counters().0 > 0,
                PokemonFilter::Other(var) => self.is_other(var, pokemon),
                PokemonFilter::OtherWithTag(var, tag) => {
                    self.is_other(var, pokemon) && pokemon_has_tag(self.state, pokemon, tag)
                }
                PokemonFilter::OtherOfType(var, wanted) => {
                    self.is_other(var, pokemon) && is_of_type(pokemon, wanted)
                }
                PokemonFilter::NameContains(part) => self
                    .state
                    .card(pokemon.card())
                    .is_some_and(|card| self.state.catalog().name_contains(card.id(), part)),
                PokemonFilter::SameName(card) => same_name(self.state, pokemon.card(), card),
                PokemonFilter::OfType(wanted) => is_of_type(pokemon, wanted),
                PokemonFilter::WithTag(tag) => pokemon_has_tag(self.state, pokemon, tag),
                PokemonFilter::OfStage(wanted) => self
                    .state
                    .card(pokemon.card())
                    .and_then(|instance| self.state.catalog().stage(instance.id()))
                    .is_some_and(|stage| stage == wanted),
                PokemonFilter::EvolvesIntoCard(evolution) => {
                    let base = self.state.card(pokemon.card());
                    base.is_some_and(|base| {
                        self.state.catalog().can_evolve_from(evolution, base.id())
                    })
                }
                PokemonFilter::EvolvableOfStage(wanted) => {
                    timing_allows(self.state, pokemon)
                        && self.matches(pokemon.card(), &CardFilter::PokemonOfStage(wanted), &[])
                }
                PokemonFilter::Evolvable => {
                    timing_allows(self.state, pokemon) && self.evolutions(pokemon).is_some()
                }
                PokemonFilter::EvolvableIntoTag(tag) => {
                    timing_allows(self.state, pokemon)
                        && (self.evolutions(pokemon)).is_some_and(|found| found.tags.contains(tag))
                }
                PokemonFilter::BasicEvolvableIntoStage1 => {
                    let basic = CardFilter::PokemonOfStage(Stage::Basic);
                    timing_allows(self.state, pokemon)
                        && self.matches(pokemon.card(), &basic, &[])
                        && (self.evolutions(pokemon)).is_some_and(|found| found.stage1)
                }
                PokemonFilter::DamagedWithTag(tag) => {
                    pokemon.damage_counters().0 > 0 && pokemon_has_tag(self.state, pokemon, tag)
                }
                PokemonFilter::SkipsStage1Into(var) => self
                    .vars
                    .cards(var)
                    .first()
                    .is_some_and(|&card| may_skip_stage1(self.state, card, pokemon)),
                PokemonFilter::SkipsStage1AnyTimeInto(var) => {
                    let card = self.vars.cards(var).first();
                    card.is_some_and(|&card| skips_stage1(self.state, card, pokemon))
                }
                PokemonFilter::EvolvesInto(var, timing) => self
                    .vars
                    .cards(var)
                    .first()
                    .is_some_and(|&card| evolves_into(self.state, card, pokemon, timing)),
                PokemonFilter::Evolved => !pokemon.evolved_from().is_empty(),
                PokemonFilter::EvolvedOfType(wanted) => {
                    !pokemon.evolved_from().is_empty() && is_of_type(pokemon, wanted)
                }
                PokemonFilter::WithDamageCounters(count) => pokemon.damage_counters().0 == count,
                PokemonFilter::RemainingHpAtMost(most) => {
                    self.remaining_hp(pokemon).is_some_and(|hp| hp <= most)
                }
                PokemonFilter::DamagedOrInCondition => needs_healing(pokemon),
                PokemonFilter::MaxHpIs(wanted) => {
                    let values = self.state.derived().pokemon(pokemon.card());
                    values.is_some_and(|values| values.max_hp() == Some(wanted))
                }
                PokemonFilter::LeastRemainingHpExceptThis => {
                    Some(pokemon.id()) != self.pokemon && least == Some(self.remaining_hp(pokemon))
                }
                PokemonFilter::AllOf(traits) => self.has_traits(pokemon, traits),
                PokemonFilter::WithSkill(skill) => self.has_skill(pokemon, skill),
                PokemonFilter::TakesTool(tool) => {
                    let tool = self.vars.cards(tool).first();
                    tool.is_some_and(|&tool| takes_moved_tool(self.state, tool, pokemon))
                }
                PokemonFilter::WithToolOrSpecialEnergy => {
                    let special = |&card: &CardIdx| {
                        let kind = self.state.card(card);
                        let catalog = self.state.catalog();
                        let kind = kind.and_then(|card| catalog.kind_attached(card.id()));
                        matches!(kind, Some(CardKind::SpecialEnergy))
                    };
                    !pokemon.tools().is_empty() || pokemon.energies().iter().any(special)
                }
                PokemonFilter::SharesTypeWithField(player)
                | PokemonFilter::SharesTypeWithActive(player) => {
                    let zones = self.state.zones(self.player(player));
                    let in_active = matches!(filter, PokemonFilter::SharesTypeWithActive(_));
                    let bench = if in_active { &[][..] } else { zones.bench() };
                    let field = zones.active().into_iter().chain(bench);
                    let derived = self.state.derived();
                    let types = |pokemon: &FieldPokemon| {
                        derived
                            .pokemon(pokemon.card())
                            .map_or(&[][..], PokemonDerived::types)
                    };
                    let own = types(pokemon);
                    let mut others = field.flat_map(types);
                    others.any(|other| own.contains(other))
                }
            })
            .collect()
    }

    /// [`Scope::pokemon_group`] のうち、変数 `energy` のカードをつける先に選べるもの。互換モードだけ、
    /// 付いていないカードをつけられるポケモンに絞る（[`Effect::ChooseReceiver`]）。
    pub(crate) fn receivers(
        &self,
        group: PokemonGroup,
        filter: PokemonFilter,
        energy: Option<Var>,
    ) -> Vec<&'a FieldPokemon> {
        let state = self.state;
        let mut pokemon = self.pokemon_group(group, filter);
        match state.config().rules {
            RuleSet::Official => return pokemon,
            RuleSet::CabtCompatible => {}
        }
        for &card in energy.map_or(&[][..], |energy| self.vars.cards(energy)) {
            let attached = PlayerId::ALL
                .into_iter()
                .any(|player| state.zones(player).holder_of_energy(card).is_some());
            if !attached {
                pokemon.retain(|pokemon| can_attach(state, card, pokemon.card()));
            }
        }
        pokemon
    }

    /// 場の `pokemon` から進化するカードについて分かること。進化するカードが無ければ `None`。
    fn evolutions(&self, pokemon: &FieldPokemon) -> Option<Evolutions> {
        let card = self.state.card(pokemon.card())?;
        self.state.catalog().evolutions(card.id())
    }

    /// 場のポケモンが、`traits` の条件をすべて満たすか。
    fn has_traits(&self, pokemon: &FieldPokemon, traits: PokemonTraits) -> bool {
        let state = self.state;
        let card = pokemon.card();
        let values = |matches: &dyn Fn(&PokemonDerived) -> bool| {
            state.derived().pokemon(card).is_some_and(matches)
        };
        // 派生値を使わない条件を先に見る。
        self.card_has_traits(card, traits, |tag| pokemon_has_tag(state, pokemon, tag))
            && !(traits.except_this && Some(pokemon.id()) == self.pokemon)
            && (!traits.damaged || pokemon.damage_counters().0 > 0)
            && has_types(traits, &|wanted| {
                values(&|values| values.types().contains(&wanted))
            })
            && (!traits.with_ability || values(&PokemonDerived::abilities_active))
            && traits.energy.is_none_or(|energy| match energy {
                EnergyFilter::Attached => !pokemon.energies().is_empty(),
                EnergyFilter::NotAttached => pokemon.energies().is_empty(),
                EnergyFilter::Special => pokemon
                    .energies()
                    .iter()
                    .any(|&energy| !self.matches(energy, &CardFilter::BasicEnergy, &[])),
                EnergyFilter::AtLeast { energy_type, count } => {
                    values(&|values| values.energy().count_of(energy_type) >= u32::from(count))
                }
                EnergyFilter::Basic => pokemon
                    .energies()
                    .iter()
                    .any(|&energy| self.matches(energy, &CardFilter::BasicEnergy, &[])),
                EnergyFilter::BasicOf(energy_type) => pokemon.energies().iter().any(|&energy| {
                    self.matches(energy, &CardFilter::BasicEnergyOf(energy_type), &[])
                }),
                EnergyFilter::Named(named) => (pokemon.energies().iter())
                    .any(|&energy| self.matches(energy, &CardFilter::SameName(named), &[])),
                EnergyFilter::OfEither(first, second) => values(&|values| {
                    let energy = values.energy();
                    energy.count_of(first) > 0 || energy.count_of(second) > 0
                }),
                EnergyFilter::TotalAtLeast(count) => {
                    values(&|values| values.energy().total() >= u32::from(count))
                }
                EnergyFilter::AtMost(count) => {
                    values(&|values| values.energy().total() <= u32::from(count))
                }
            })
            && (!traits.with_tool || !pokemon.tools().is_empty())
            && (!traits.tool_room || has_room_for_tool(self.state, pokemon))
            && (!traits.without_tool || pokemon.tools().is_empty())
            && (!traits.damaged_or_in_condition || needs_healing(pokemon))
            && traits.tool.is_none_or(|tool| {
                let mut tools = pokemon.tools().iter();
                tools.any(|&card| self.matches(card, &CardFilter::SameName(tool), &[]))
            })
            && traits.remaining_hp.is_none_or(|(cmp, hp)| {
                self.remaining_hp(pokemon)
                    .is_some_and(|remaining| cmp.holds(remaining.0.into(), hp.0.into()))
            })
            && traits
                .max_hp_at_least
                .is_none_or(|least| values(&|values| values.max_hp() >= Some(least)))
            && traits
                .retreat_cost
                .is_none_or(|cost| values(&|values| values.retreat_cost() == Some(cost)))
            && traits.same_name_as_field.is_none_or(|player| {
                let mut field = state.zones(self.player(player)).field();
                let id = state.card(card).map(CardInstance::id);
                id.is_some_and(|id| field.any(|other| same_name(state, other.card(), id)))
            })
    }

    /// `traits` のうち、カードと、タグ（`has_tag`）で決まる条件（進化段階、タグ、名前）を `card` が満たすか。
    fn card_has_traits(
        &self,
        card: CardIdx,
        traits: PokemonTraits,
        has_tag: impl Fn(CardTag) -> bool,
    ) -> bool {
        let state = self.state;
        traits
            .stage
            .is_none_or(|stage| self.matches(card, &CardFilter::PokemonOfStage(stage), &[]))
            && !(traits.evolved && self.matches(card, &CardFilter::BasicPokemon, &[]))
            && traits.tag.is_none_or(&has_tag)
            && !traits.except_tag.is_some_and(&has_tag)
            && traits.name.is_none_or(|name| {
                let other = traits.or_name;
                same_name(state, card, name)
                    || other.is_some_and(|other| same_name(state, card, other))
            })
            && traits
                .name_part
                .is_none_or(|part| self.matches(card, &CardFilter::NameContains(part), &[]))
            && traits
                .except_name
                .is_none_or(|name| !same_name(state, card, name))
    }

    /// 場のポケモンが、ワザか特性 `skill` を持つか。
    fn has_skill(&self, pokemon: &FieldPokemon, skill: Skill) -> bool {
        let active = match skill {
            Skill::Attack(_) => true,
            Skill::Ability(_) => {
                let derived = self.state.derived();
                let values = derived.pokemon(pokemon.card());
                values.is_some_and(PokemonDerived::abilities_active)
            }
        };
        let filter = CardFilter::WithSkill(skill);
        let mut cards = self.state.text_cards(pokemon);
        active && cards.any(|card| self.matches(card, &filter, &[]))
    }

    /// 残り HP。最大 HP が分からなければ `None`。
    fn remaining_hp(&self, pokemon: &FieldPokemon) -> Option<Hp> {
        let max = self.state.derived().pokemon(pokemon.card())?.max_hp()?;
        let lost = pokemon.damage_counters().0.saturating_mul(10);
        Some(Hp(max.0.saturating_sub(lost)))
    }

    /// 前の番にきぜつしたポケモン `record` が、`filter` を満たすか。今の盤面で決まる条件は満たさない。
    fn knocked_out_matches(&self, record: &KnockOutRecord, filter: PokemonFilter) -> bool {
        let state = self.state;
        match filter {
            PokemonFilter::Any => true,
            PokemonFilter::SameName(card) => same_name(state, record.card, card),
            PokemonFilter::WithTag(tag) => has_tag(state, record.card, tag),
            PokemonFilter::OfType(wanted) => record.types.contains(&wanted),
            PokemonFilter::OfStage(wanted) => {
                self.matches(record.card, &CardFilter::PokemonOfStage(wanted), &[])
            }
            PokemonFilter::NameContains(part) => {
                self.matches(record.card, &CardFilter::NameContains(part), &[])
            }
            // 今の盤面で決まる条件が 1 つでもあれば満たさない。
            PokemonFilter::AllOf(traits) => {
                let recorded = PokemonTraits {
                    energy_type: traits.energy_type,
                    or_type: traits.or_type,
                    third_type: traits.third_type,
                    except_type: traits.except_type,
                    name_part: traits.name_part,
                    stage: traits.stage,
                    evolved: traits.evolved,
                    tag: traits.tag,
                    except_tag: traits.except_tag,
                    name: traits.name,
                    or_name: traits.or_name,
                    except_name: traits.except_name,
                    ..PokemonTraits::default()
                };
                traits == recorded
                    && self.card_has_traits(record.card, traits, |tag| {
                        has_tag(state, record.card, tag)
                    })
                    && has_types(traits, &|wanted| record.types.contains(&wanted))
            }
            PokemonFilter::WithSkill(skill @ Skill::Attack(_)) => {
                self.matches(record.card, &CardFilter::WithSkill(skill), &[])
            }
            PokemonFilter::SharesTypeWithField(_)
            | PokemonFilter::SharesTypeWithActive(_)
            | PokemonFilter::WithToolOrSpecialEnergy
            | PokemonFilter::TakesTool(_)
            | PokemonFilter::WithSkill(Skill::Ability(_))
            | PokemonFilter::Damaged
            | PokemonFilter::Other(_)
            | PokemonFilter::OtherWithTag(..)
            | PokemonFilter::OtherOfType(..)
            | PokemonFilter::DamagedWithTag(_)
            | PokemonFilter::SkipsStage1Into(_)
            | PokemonFilter::SkipsStage1AnyTimeInto(_)
            | PokemonFilter::EvolvesInto(..)
            | PokemonFilter::EvolvableOfStage(_)
            | PokemonFilter::Evolvable
            | PokemonFilter::EvolvableIntoTag(_)
            | PokemonFilter::BasicEvolvableIntoStage1
            | PokemonFilter::EvolvesIntoCard(_)
            | PokemonFilter::Evolved
            | PokemonFilter::EvolvedOfType(_)
            | PokemonFilter::WithDamageCounters(_)
            | PokemonFilter::RemainingHpAtMost(_)
            | PokemonFilter::MaxHpIs(_)
            | PokemonFilter::DamagedOrInCondition
            | PokemonFilter::LeastRemainingHpExceptThis => false,
        }
    }

    /// `pokemon` が、変数 `var` のポケモンでも、`var` のカードが付いているポケモンでもないか。
    fn is_other(&self, var: Var, pokemon: &FieldPokemon) -> bool {
        let cards = self.vars.cards(var);
        !self.vars.pokemon(var).contains(&pokemon.id())
            && !pokemon.cards().any(|card| cards.contains(&card))
    }

    /// 選ぶ元のカードのうち、`filter` を満たすもの。同じカードもまとめない。
    pub(crate) fn source_cards(&self, from: CardSource, filter: &CardFilter) -> Vec<CardIdx> {
        self.source_cards_after(from, filter, &[])
    }

    /// [`Scope::source_cards`] と同じだが、同じ選択で `picked` を選んだあとに選べるもの。
    /// `picked` 自身も、条件を満たせば含む。
    pub(crate) fn source_cards_after(
        &self,
        from: CardSource,
        filter: &CardFilter,
        picked: &[CardIdx],
    ) -> Vec<CardIdx> {
        let state = self.state;
        let keep = |card: &CardIdx| self.matches(*card, filter, picked);
        let cards: Vec<CardIdx> = match from {
            // 枚数が多いので、写す前に絞る。
            CardSource::Zone { player, zone } => {
                let zones = state.zones(self.player(player));
                return match zone {
                    // 山札は上から順にする。
                    CardZone::Deck => zones.deck().iter().rev().copied().filter(keep).collect(),
                    CardZone::Hand => self.hand(player).filter(keep).collect(),
                    // 手札にも山札にももどせないカードは、選べない。
                    CardZone::Discard => {
                        let id = |card| state.card(card).map(CardInstance::id);
                        let stays = |&card: &CardIdx| {
                            id(card).is_some_and(|id| state.catalog().stays_in_discard(id))
                        };
                        let cards = zones.discard().iter().copied().filter(keep);
                        cards.filter(|card| !stays(card)).collect()
                    }
                    CardZone::LostZone => zones.lost_zone().iter().copied().filter(keep).collect(),
                };
            }
            CardSource::WholeDiscard(player) => {
                let discard = state.zones(self.player(player)).discard();
                return discard.iter().copied().filter(keep).collect();
            }
            CardSource::Looked(var) => self
                .vars
                .cards(var)
                .iter()
                .copied()
                .filter(|&card| in_deck(state, card))
                .collect(),
            CardSource::Attached(target) => self
                .targets(target)
                .into_iter()
                .flat_map(|pokemon| pokemon.energies().iter().copied())
                .collect(),
            CardSource::Tools(target) => self
                .targets(target)
                .into_iter()
                .flat_map(|pokemon| pokemon.tools().iter().copied())
                .collect(),
            CardSource::ThisCard => self.source.map(Origin::card).into_iter().collect(),
            CardSource::Playing => {
                let used = |card: &CardIdx| {
                    (PlayerId::ALL.into_iter())
                        .any(|player| state.zones(player).contains(Zone::Playing, *card))
                };
                self.source
                    .map(Origin::card)
                    .into_iter()
                    .filter(used)
                    .collect()
            }
            CardSource::Stadium => PlayerId::ALL
                .into_iter()
                .filter_map(|player| state.zones(player).stadium())
                .collect(),
            CardSource::StadiumOf(player) => state
                .zones(self.player(player))
                .stadium()
                .into_iter()
                .collect(),
            CardSource::Chosen(var) => self.vars.cards(var).to_vec(),
        };
        cards.into_iter().filter(keep).collect()
    }

    /// [`Scope::source_cards_after`] のうち、選べるもの。もう動かせないカードは、数えても選べない。
    pub(crate) fn selectable_cards(
        &self,
        from: CardSource,
        filter: &CardFilter,
        picked: &[CardIdx],
    ) -> Vec<CardIdx> {
        let mut cards = self.source_cards_after(from, filter, picked);
        cards.retain(|card| !self.out_of_reach.contains(card));
        cards
    }

    /// 変数に入れた、動かすカード。ポケモンを入れていれば、場にいるもののいちばん上のカード。
    pub(crate) fn cards_to_move(&self, var: Var) -> Vec<CardIdx> {
        let cards = self.vars.cards(var);
        if !cards.is_empty() {
            return cards.to_vec();
        }
        self.targets(Target::Chosen(var))
            .into_iter()
            .map(FieldPokemon::card)
            .collect()
    }

    pub(crate) fn eval(&self, expr: &Expr) -> u32 {
        let total = |values: Vec<u32>| values.into_iter().fold(0_u32, u32::saturating_add);
        let len = |len: usize| u32::try_from(len).unwrap_or(u32::MAX);
        match expr {
            &Expr::Const(value) => u32::from(value),
            &Expr::Heads(var) => self.vars.coins(var).0,
            &Expr::Tails(var) => self.vars.coins(var).1,
            &Expr::Count(var) => self.vars.count(var),
            Expr::CountOf(var, filter) => len(self
                .vars
                .cards(*var)
                .iter()
                .filter(|&&card| self.matches(card, filter, &[]))
                .count()),
            &Expr::TypesOf(var) => {
                let mut types = Vec::new();
                for &card in self.vars.cards(var) {
                    let id = self.state.card(card).map(CardInstance::id);
                    for found in id.into_iter().flat_map(|id| card_types(self.state, id)) {
                        if !types.contains(&found) {
                            types.push(found);
                        }
                    }
                }
                len(types.len())
            }
            &Expr::EnergiesAmong(var, energy_type) => {
                let cards = self.vars.cards(var);
                let count = |player| {
                    self.energies(Target::Field(player), |values| {
                        values.energy().count_among(cards, energy_type)
                    })
                };
                count(PlayerSpec::You).saturating_add(count(PlayerSpec::Opponent))
            }
            &Expr::CardsIn { player, zone } => {
                let zones = self.state.zones(self.player(player));
                len(match zone {
                    CardZone::Deck => zones.deck().len(),
                    CardZone::Hand => self.hand(player).count(),
                    CardZone::Discard => zones.discard().len(),
                    CardZone::LostZone => zones.lost_zone().len(),
                })
            }
            Expr::CardsMatching { from, filter } => {
                len(self.source_cards(from.counted(), filter).len())
            }
            // 効果を受けない手札は見えないので、選べるカードも無い。
            Expr::SelectableCards {
                from:
                    CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                ..
            } if (self.source)
                .is_some_and(|source| opponent_ignores(self.state, source, self.owner)) =>
            {
                0
            }
            Expr::SelectableCards { from, filter } => {
                len(self.selectable_cards(*from, filter, &[]).len())
            }
            &Expr::PokemonCount(target) => len(self.targets(target).len()),
            &Expr::PokemonMatching { from, filter } => len(self.pokemon_group(from, filter).len()),
            &Expr::BenchRoom(player) => {
                u32::from(self.state.zones(self.player(player)).bench_room())
            }
            &Expr::PrizesRemaining(player) => {
                len(self.state.zones(self.player(player)).prizes().len())
            }
            &Expr::FaceDownPrizes(player) => {
                let prizes = self.state.zones(self.player(player)).prizes().iter();
                len(prizes
                    .filter(|&&card| !self.state.is_face_up_prize(card))
                    .count())
            }
            &Expr::PrizesTakenLastTurn(player) => {
                let (turn, player) = (self.state.turn(), self.player(player));
                self.state
                    .history()
                    .prizes_taken_last_turn(turn, player)
                    .into()
            }
            &Expr::DamageCounters(target) => total(
                self.targets(target)
                    .iter()
                    .map(|pokemon| u32::from(pokemon.damage_counters().0))
                    .collect(),
            ),
            Expr::CountersReceived => u32::from(self.event.counters.0),
            &Expr::AttackDamageTaken(target) => {
                let (state, turn) = (self.state, self.state.turn());
                let taken = |pokemon: &&FieldPokemon| {
                    let owner = state.find_pokemon(pokemon.card())?.player;
                    let taken = state
                        .history()
                        .attack_damage_taken(turn, owner, pokemon.id());
                    Some(u32::from(taken.0))
                };
                total(self.targets(target).iter().filter_map(taken).collect())
            }
            &Expr::TimesPicked { picked, pokemon } => {
                let counted = self.vars.pokemon(pokemon).first();
                let picked = self.vars.pokemon(picked).iter();
                len(picked.filter(|&id| Some(id) == counted).count())
            }
            &Expr::Energies(target) => self.energies(target, |values| values.energy().total()),
            &Expr::EnergiesOf(target, energy_type) => {
                self.energies(target, |values| values.energy().count_of(energy_type))
            }
            &Expr::EnergiesOfEither(target, first, second) => self.energies(target, |values| {
                values.energy().count_of_either(first, second)
            }),
            &Expr::EnergiesOverCostOf(energy_type) => {
                let spare = self.attacks.used.first().and_then(|&attack| {
                    crate::attack::spare_energies(self.state, self.pokemon?, attack, energy_type)
                });
                spare.unwrap_or(0)
            }
            &Expr::TypesOn(target) => {
                let mut found = Vec::new();
                for pokemon in self.targets(target) {
                    let values = self.state.derived().pokemon(pokemon.card());
                    for &energy_type in values.map_or(&[][..], PokemonDerived::types) {
                        if !found.contains(&energy_type) {
                            found.push(energy_type);
                        }
                    }
                }
                len(found.len())
            }
            &Expr::RetreatCost(target) => {
                let derived = self.state.derived();
                total(
                    self.targets(target)
                        .iter()
                        .filter_map(|pokemon| derived.pokemon(pokemon.card())?.retreat_cost())
                        .map(|cost| u32::from(cost.0))
                        .collect(),
                )
            }
            &Expr::RemainingCounters(target) => total(
                self.targets(target)
                    .into_iter()
                    .filter_map(|pokemon| self.remaining_hp(pokemon))
                    .map(|hp| u32::from(hp.0 / 10))
                    .collect(),
            ),
            Expr::DamageDealt => self.damage_dealt,
            &Expr::PrintedHpOf(var) => {
                let ids = self.vars.cards(var).iter();
                let ids = ids.filter_map(|&card| Some((card, self.state.card(card)?.id())));
                let ids = ids.filter(|&(card, id)| !is_unknown_card(self.state, card, id));
                let catalog = self.state.catalog();
                let printed = ids.map(|(_, id)| {
                    let kind = catalog.kind(id).filter(|kind| kind.is_pokemon());
                    let stats = kind.and_then(|_| catalog.pokemon(id));
                    stats.map_or(0, |stats| u32::from(stats.hp.0))
                });
                printed.fold(0, u32::saturating_add)
            }
            Expr::Holds(cond) => u32::from(self.holds(cond)),
            Expr::Add(a, b) => self.eval(a).saturating_add(self.eval(b)),
            Expr::Sub(a, b) => self.eval(a).saturating_sub(self.eval(b)),
            Expr::Mul(a, b) => self.eval(a).saturating_mul(self.eval(b)),
            Expr::Min(a, b) => self.eval(a).min(self.eval(b)),
        }
    }

    /// 対象のポケモンごとに `count` で数えたエネルギーの合計。
    fn energies(&self, target: Target, count: impl Fn(&PokemonDerived) -> u32) -> u32 {
        let targets = self.targets(target);
        // 派生値は重いので、エネルギーの付いたポケモンがいるときだけ求める。
        if targets.iter().all(|pokemon| pokemon.energies().is_empty()) {
            return 0;
        }
        let derived = self.state.derived();
        targets
            .iter()
            .filter_map(|pokemon| derived.pokemon(pokemon.card()))
            .fold(0, |sum, values| sum.saturating_add(count(values)))
    }

    pub(crate) fn holds(&self, cond: &Cond) -> bool {
        let turn = self.state.turn();
        let history = self.state.history();
        let any_happened = |target: Target, happening| {
            self.targets(target)
                .iter()
                .any(|pokemon| history.happened(turn, pokemon.id(), happening))
        };
        let any_happened_last_turn = |target: Target, happening| {
            self.targets(target)
                .iter()
                .any(|pokemon| history.happened_last_turn(turn, pokemon.id(), happening))
        };
        match cond {
            Cond::And(conds) => conds.iter().all(|cond| self.holds(cond)),
            Cond::Or(conds) => conds.iter().any(|cond| self.holds(cond)),
            Cond::Not(cond) => !self.holds(cond),
            Cond::Compare(a, cmp, b) => cmp.holds(self.eval(a), self.eval(b)),
            // 相手の番に使うとき（[`Effect::LetOpponentUse`]）の「前の相手の番」は、2 つ前の番で、記録が無い。
            &Cond::KnockedOutLastTurn(player) | &Cond::KnockedOutLastTurnWhere { player, .. }
                if turn.is_some_and(|turn| turn.player() != self.player(player)) =>
            {
                false
            }
            &Cond::KnockedOutLastTurn(player) => {
                history.knocked_out_last_turn(turn, self.player(player))
            }
            &Cond::KnockedOutLastTurnWhere {
                player,
                pokemon,
                when,
            } => history
                .knock_outs_last_turn(turn, self.player(player))
                .any(|record| {
                    when.holds(self.state.catalog(), record.attack, record.owner)
                        && self.knocked_out_matches(record, pokemon)
                }),
            // ダメージのあとの効果で最大 HP が増えれば、きぜつしないことがある。
            &Cond::KnockedOutByThisAttack(player) => {
                let field = self.state.zones(self.player(player)).field();
                field
                    .filter(|p| self.knocked_out.iter().any(|&(id, _)| id == p.id()))
                    .any(|p| self.remaining_hp(p) == Some(Hp(0)))
            }
            Cond::SecondPlayersFirstTurn => {
                turn.is_some_and(TurnInfo::is_second_players_first_turn)
            }
            Cond::PlayedThisTurn(player, filter) => history
                .played_this_turn(turn, self.player(*player))
                .any(|card| self.matches(card, filter, &[])),
            Cond::AttackedLastTurn {
                player,
                user,
                attack,
            } => self.attacked_last_turn(*player, *user, attack.as_deref()),
            &Cond::EvolvedFrom(target, card) => self.targets(target).iter().any(|pokemon| {
                pokemon.was_evolved()
                    && turn.is_some_and(|turn| pokemon.entered_turn() == Some(turn.number()))
                    && pokemon
                        .evolved_from()
                        .last()
                        .is_some_and(|&base| same_name(self.state, base, card))
            }),
            &Cond::HasPreEvolution(target) => {
                let mut targets = self.targets(target).into_iter();
                targets.any(|pokemon| !pokemon.evolved_from().is_empty())
            }
            &Cond::SameNameMayRemain(player) => {
                let mut field = self.state.zones(self.player(player)).field();
                // 化石は、山札ではポケモンではない（公式 Q&A のカビゴンドール）。
                field.any(|pokemon| {
                    let card = self.state.card(pokemon.card());
                    card.is_some_and(|card| !self.state.catalog().is_fossil(card.id()))
                        && may_remain(self.state, self.owner, pokemon.card())
                })
            }
            &Cond::ToolAttachedFromHand(target) => {
                any_happened(target, Happening::ToolAttachedFromHand)
            }
            &Cond::FirstTurnOf(player) => {
                turn.is_some_and(|turn| turn.number() <= 2 && turn.player() == self.player(player))
            }
            // 進化した番は場のポケモンが持つ。下にカードが重なっていて、それが今の番なら、
            // この番に進化した。
            &Cond::Evolved(target) => self.targets(target).iter().any(|pokemon| {
                pokemon.was_evolved()
                    && turn.is_some_and(|turn| pokemon.entered_turn() == Some(turn.number()))
            }),
            &Cond::MovedFromBench(target) => any_happened(target, Happening::MovedFromBench),
            &Cond::MovedFromBenchLastTurn(target) => {
                any_happened_last_turn(target, Happening::MovedFromBench)
            }
            &Cond::RetreatedLastTurn(target) => {
                any_happened_last_turn(target, Happening::Retreated)
            }
            &Cond::DamagedInActive(target) => self.targets(target).iter().any(|pokemon| {
                let owner = self.state.find_pokemon(pokemon.card());
                owner.is_some_and(|at| {
                    let history = self.state.history();
                    history.damaged_in_active(turn, at.player, pokemon.id())
                })
            }),
            &Cond::AttackCoinTails(target) => any_happened(target, Happening::AttackCoinTails),
            &Cond::Healed(target) => any_happened(target, Happening::Healed),
            &Cond::InCondition(target, condition) => {
                self.targets(target).iter().any(|pokemon| match condition {
                    Some(condition) => pokemon.conditions().has(condition),
                    None => !pokemon.conditions().is_empty(),
                })
            }
            &Cond::IsActive(target) => self.targets(target).iter().any(|pokemon| {
                self.state
                    .find_pokemon(pokemon.card())
                    .is_some_and(|at| at.zone == Zone::Active)
            }),
            &Cond::Resists(target, wanted) => {
                let derived = self.state.derived();
                self.targets(target).iter().any(|pokemon| {
                    let values = derived.pokemon(pokemon.card());
                    let resistance = values.and_then(PokemonDerived::resistance);
                    resistance.is_some_and(|resistance| resistance.energy_type == wanted)
                })
            }
            &Cond::WeakToTypeOf(weak, of) => {
                let derived = self.state.derived();
                let of = self.targets(of);
                let types: Vec<EnergyType> = (of.iter())
                    .filter_map(|pokemon| derived.pokemon(pokemon.card()))
                    .flat_map(PokemonDerived::types)
                    .copied()
                    .collect();
                self.targets(weak).iter().any(|pokemon| {
                    let values = derived.pokemon(pokemon.card());
                    let weakness = values.and_then(PokemonDerived::weakness);
                    weakness.is_some_and(|weakness| types.contains(&weakness.energy_type))
                })
            }
            &Cond::Matches(target, filter) => {
                let matching = self.pokemon_group(PokemonGroup::BothFields, filter);
                self.targets(target)
                    .iter()
                    .any(|pokemon| matching.iter().any(|found| found.id() == pokemon.id()))
            }
            &Cond::EnergiesOverCost(more) => {
                let declared = self.attacks.used.first();
                let cost = declared.and_then(|&attack| {
                    crate::attack::energies_needed(self.state, self.pokemon?, attack)
                });
                let attached = self.eval(&Expr::Energies(Target::This));
                cost.is_some_and(|cost| attached >= cost.saturating_add(more.into()))
            }
            Cond::EnergiesOverCostOfEach(types) => {
                let declared = self.attacks.used.first();
                let holds = declared.and_then(|&attack| {
                    crate::attack::has_spare_of_each(self.state, self.pokemon?, attack, types)
                });
                holds.unwrap_or(false)
            }
            &Cond::HasEnergyFor(attack) => {
                let user = self.pokemon.zip(self.vars.attack(attack));
                user.is_some_and(|(pokemon, attack)| {
                    crate::attack::has_printed_energy(self.state, self.owner, pokemon, attack)
                })
            }
            Cond::UsedAbilityNamed(player, part) => {
                self.state
                    .used_abilities()
                    .used_name(self.state, self.player(*player), |name| {
                        name.contains(part.as_str())
                    })
            }
            Cond::OpponentIsAffected => {
                let affects = |origin| !opponent_ignores(self.state, origin, self.owner);
                self.source.is_none_or(affects)
            }
            Cond::HandsShareName => {
                let names = |player| {
                    let hand = self.hand(player);
                    hand.filter_map(|card| {
                        let id = self.state.card(card)?.id();
                        self.state.catalog().name_id(id)
                    })
                };
                let own: Vec<_> = names(PlayerSpec::You).collect();
                names(PlayerSpec::Opponent).any(|name| own.contains(&name))
            }
            &Cond::VstarPowerUsed(player) => {
                self.state.history().vstar_power_used(self.player(player))
            }
            &Cond::GxAttackUsed(player) => self.state.history().gx_attack_used(self.player(player)),
            Cond::UnderEffectThisTurn {
                player,
                recipients,
                effect,
            } => {
                let player = self.player(*player);
                (self.state).has_effect_this_turn(player, recipients, **effect)
            }
            &Cond::GxAttackedLastTurn(player) => {
                let any = Cond::AttackedLastTurn {
                    player,
                    user: LastAttacker::Any,
                    attack: None,
                };
                // 2 回連続で使ったなら、どちらかが GX ワザであればよい。
                let (history, player) = (self.state.history(), self.player(player));
                let earlier = history.earlier_attacks(player);
                let mut used = earlier.chain(history.last_attack(player));
                self.holds(&any) && used.any(|used| used.by_gx_effect || self.is_gx_attack(used))
            }
        }
    }
}

/// 場のポケモンに付いているエネルギー `card` の、働くタイプと個数。付いていなければ `None`。
pub(crate) fn attached_unit(state: &GameState, card: CardIdx) -> Option<EnergyUnit> {
    let (_, holder) = PlayerId::ALL
        .into_iter()
        .find_map(|player| state.zones(player).holder_of_energy(card))?;
    state.derived().pokemon(holder)?.energy().unit(card)
}

/// `printed` タイプの基本エネルギー `card` の、今のタイプ。ポケモンについている間は、タイプを変える特性に従う
/// （公式 Q&A のサザンドラ「ダークオーラ」とフレフワン「フェアリートランス」、ダークライLV.X「ダークシャドー」）。
fn basic_energy_type(state: &GameState, card: CardIdx, printed: EnergyType) -> EnergyType {
    // ついているポケモンを探すのは重いので、変える特性があるときだけにする。
    let by_card = state.catalog().traits_in_game().changes_energy_types;
    if !by_card && !state.player_effects().change_energy_types() {
        return printed;
    }
    match attached_unit(state, card).map(|unit| unit.provides) {
        Some(Provides::Type(energy_type)) => energy_type,
        _ => printed,
    }
}

/// ダメカンがのっているか、特殊状態か。
fn needs_healing(pokemon: &FieldPokemon) -> bool {
    pokemon.damage_counters().0 > 0 || !pokemon.conditions().is_empty()
}

impl Scope<'_> {
    /// 使ったワザ `used` が GX ワザか。
    fn is_gx_attack(&self, used: UsedAttack) -> bool {
        let own = used.card.and_then(|card| self.state.card(card));
        let card = used.of.or_else(|| Some(own?.id()));
        card.and_then(|card| self.state.catalog().attack_def(card, used.attack))
            .is_some_and(|attack| attack.gx_attack)
    }

    /// [`Cond::AttackedLastTurn`] の判定。今の番に使ったワザは、手順の終わりに記録するので、解決の間は
    /// 最後の記録が前の番のもの。
    fn attacked_last_turn(
        &self,
        player: PlayerSpec,
        user: LastAttacker,
        attack: Option<&str>,
    ) -> bool {
        let state = self.state;
        let player = self.player(player);
        let used = state.turn().and_then(|turn| {
            let back = if turn.player() == player { 2 } else { 1 };
            let previous = turn.number().checked_sub(back)?;
            let used = state.history().last_attack(player)?;
            (used.turn.get() == previous).then_some(used)
        });
        let Some(used) = used else {
            return false;
        };
        let by_user = match user {
            LastAttacker::Any => true,
            LastAttacker::This => Some(used.pokemon) == self.pokemon,
            LastAttacker::OtherWithTag(tag) => {
                Some(used.pokemon) != self.pokemon
                    && used.card.is_some_and(|card| has_tag(state, card, tag))
            }
            LastAttacker::Named(name) => used.card.is_some_and(|card| same_name(state, card, name)),
        };
        by_user
            && attack.is_none_or(|name| {
                let card = used.of.or_else(|| Some(state.card(used.card?)?.id()));
                card.and_then(|card| state.catalog().pokemon(card))
                    .and_then(|stats| stats.attacks.get(usize::from(used.attack.0)))
                    .is_some_and(|attack| attack.name == name)
            })
    }
}

/// `traits` のタイプの条件を満たすか。`is` は、このタイプか。
fn has_types(traits: PokemonTraits, is: &dyn Fn(EnergyType) -> bool) -> bool {
    traits.energy_type.is_none_or(|wanted| {
        is(wanted) || traits.or_type.is_some_and(is) || traits.third_type.is_some_and(is)
    }) && !traits.except_type.is_some_and(is)
}

/// 番号が `id` の場のポケモン。
pub(crate) fn field_pokemon(state: &GameState, id: PokemonId) -> Option<&FieldPokemon> {
    PlayerId::ALL.into_iter().find_map(|player| {
        state
            .zones(player)
            .field()
            .find(|pokemon| pokemon.id() == id)
    })
}

/// 場のポケモン `pokemon`（いちばん上のカード）が、カード `card` と同じ名前か。
/// 名前の分からないカードは、どの名前とも同じとしない。
pub(crate) fn same_name(state: &GameState, pokemon: CardIdx, card: CardId) -> bool {
    let catalog = state.catalog();
    let name = state
        .card(pokemon)
        .and_then(|instance| catalog.name_id(instance.id()));
    name.is_some_and(|name| catalog.name_id(card) == Some(name))
}

/// ポケモンのカード `pokemon` と同じ名前のカードが、`owner` の見えていない領域に残っているかもしれないか。
/// 場、トラッシュ、ロストゾーンは、相手にも見えている。
fn may_remain(state: &GameState, owner: PlayerId, pokemon: CardIdx) -> bool {
    /// 名前が違っても、合わせて 1 枚しかデッキに入れられない区分。
    const ONE_PER_DECK: [CardTag; 2] = [CardTag::Radiant, CardTag::Star];
    let zones = state.zones(owner);
    let visible = || {
        let field = zones.field();
        field
            .flat_map(|pokemon| {
                pokemon
                    .evolved_from()
                    .iter()
                    .chain(pokemon.united_with())
                    .copied()
                    .chain([pokemon.card()])
            })
            .chain(zones.discard().iter().copied())
            .chain(zones.lost_zone().iter().copied())
    };
    let one_per_deck = ONE_PER_DECK
        .into_iter()
        .any(|tag| has_tag(state, pokemon, tag) && visible().any(|card| has_tag(state, card, tag)));
    let copies = if has_tag(state, pokemon, CardTag::PrismStar) {
        1
    } else {
        4
    };
    let same = visible().filter(|&card| {
        let id = state.card(card).map(CardInstance::id);
        id.is_some_and(|id| same_name(state, pokemon, id))
    });
    !one_per_deck && same.count() < copies
}

/// 場のポケモン `pokemon` が、タグ `tag` を持つか。
pub(crate) fn pokemon_has_tag(state: &GameState, pokemon: &FieldPokemon, tag: CardTag) -> bool {
    let card = pokemon.card();
    has_tag(state, card, tag)
        // カードに書かれていないタグを足すのは、どうぐだけ。
        || !pokemon.tools().is_empty()
            && (state.derived().pokemon(card)).and_then(PokemonDerived::added_tag) == Some(tag)
}

/// カード `pokemon` が、タグ `tag` を持つか。
fn has_tag(state: &GameState, pokemon: CardIdx, tag: CardTag) -> bool {
    state
        .card(pokemon)
        .is_some_and(|instance| state.catalog().tags(instance.id()).contains(tag))
}

/// 2 進化 `card` を、場のたねポケモン `pokemon` へ、今 1 進化をとばして進化させてよいか。
/// 進化の時期の制限（上級ガイド p.8）を守る。
pub(crate) fn may_skip_stage1(state: &GameState, card: CardIdx, pokemon: &FieldPokemon) -> bool {
    timing_allows(state, pokemon) && skips_stage1(state, card, pokemon)
}

/// [`may_skip_stage1`] と同じで、時期の制限を守らない。
fn skips_stage1(state: &GameState, card: CardIdx, pokemon: &FieldPokemon) -> bool {
    can_skip_stage1(state, card, pokemon.card())
        && may_leave_hand_to_evolve(state, card, pokemon.card())
}

/// `card` を場に出せて、手札にあるなら、出して場の `pokemon` を進化させられるか。
pub(crate) fn may_leave_hand_to_evolve(state: &GameState, card: CardIdx, pokemon: CardIdx) -> bool {
    let Some(instance) = state.card(card) else {
        return false;
    };
    let owner = instance.owner();
    let in_hand = state.zones(owner).hand().contains(&card);
    let derived = state.derived();
    derived.may_put_in_play(state.catalog(), owner, instance.id())
        && (!in_hand
            || (derived.may_evolve_from_hand(owner)
                && derived.may_play_card(state, owner, card)
                && !derived
                    .pokemon(pokemon)
                    .is_some_and(PokemonDerived::cannot_evolve_by_hand)))
}

/// 2 進化 `card` を、場のたねポケモンのいちばん上のカード `base` へ、1 進化をとばして進化できるか。
/// 時期の制限は見ない。
pub(crate) fn can_skip_stage1(state: &GameState, card: CardIdx, base: CardIdx) -> bool {
    let catalog = state.catalog();
    let id = |card| state.card(card).map(CardInstance::id);
    match (id(card), id(base)) {
        (Some(evolution), Some(base)) => {
            catalog.kind(evolution).is_some_and(|kind| {
                matches!(
                    kind,
                    CardKind::Pokemon {
                        stage: Stage::Stage2,
                        ..
                    }
                )
            }) && catalog.stage(base) == Some(Stage::Basic)
                && catalog.can_evolve_skipping_stage1(evolution, base)
                && !enters_only_by_replacing(state, card)
        }
        (None, _) | (_, None) => false,
    }
}

/// 今の番に、進化の時期の制限（上級ガイド p.8）で `pokemon` を進化させてよいか。
fn timing_allows(state: &GameState, pokemon: &FieldPokemon) -> bool {
    state
        .turn()
        .is_some_and(|turn| evolution_timing_allows(turn, pokemon))
}

/// `card` へ、場の `pokemon` がそのまま進化できるか。
fn evolves_into(
    state: &GameState,
    card: CardIdx,
    pokemon: &FieldPokemon,
    timing: EvolveTiming,
) -> bool {
    let id = |card| state.card(card).map(CardInstance::id);
    let in_time = match timing {
        EvolveTiming::AnyTime => true,
        EvolveTiming::ByRule => timing_allows(state, pokemon),
    };
    in_time
        && id(card)
            .zip(id(pokemon.card()))
            .is_some_and(|(evolution, base)| state.catalog().can_evolve_from(evolution, base))
        && !enters_only_by_replacing(state, card)
        && may_leave_hand_to_evolve(state, card, pokemon.card())
}

/// `card` が持ち主の山札にあるか。
fn in_deck(state: &GameState, card: CardIdx) -> bool {
    state
        .card(card)
        .is_some_and(|instance| state.zones(instance.owner()).deck().contains(&card))
}

/// `card` が `filter` を満たすか。選んでいる途中でないときに使う。
pub(crate) fn matches_filter(state: &GameState, card: CardIdx, filter: &CardFilter) -> bool {
    let Some(owner) = state.card(card).map(CardInstance::owner) else {
        return false;
    };
    let scope = Scope {
        state,
        owner,
        pokemon: None,
        vars: &Vars::default(),
        playing: None,
        source: None,
        knocked_out: &[],
        damage_dealt: 0,
        out_of_reach: &[],
        attacks: UsedAttacks::default(),
        event: EventFacts::default(),
    };
    scope.matches(card, filter, &[])
}

impl Scope<'_> {
    /// `card` が、同じ選択で `picked` を選んだあとに `filter` を満たすか。
    fn matches(&self, card: CardIdx, filter: &CardFilter, picked: &[CardIdx]) -> bool {
        let state = self.state;
        let Some(id) = state.card(card).map(|instance| instance.id()) else {
            return false;
        };
        // 見えないカードは定義が無い（[`InformationSet`](crate::InformationSet)）が、枚数には数える。
        if *filter == CardFilter::Any {
            return true;
        }
        let catalog = state.catalog();
        let Some(mut kind) = catalog.kind(id) else {
            return false;
        };
        // 化石は、場に出ているときだけポケモン。
        if kind.trainer().is_some()
            && catalog.pokemon(id).is_some()
            && state.find_pokemon(card).is_some()
        {
            kind = catalog.kind_in_play(id).unwrap_or(kind);
        }
        if kind.is_pokemon() && catalog.has_attached_pokemon() {
            kind = kind_where_it_is(state, card, id, kind);
        }
        match filter {
            CardFilter::Any => true,
            CardFilter::Pokemon => kind.is_pokemon(),
            CardFilter::BasicPokemon => kind.is_basic_pokemon(),
            CardFilter::PokemonOfType(wanted) => {
                let stats = catalog.pokemon(id).filter(|_| kind.is_pokemon());
                stats.is_some_and(|stats| stats.types.contains(*wanted))
            }
            CardFilter::PokemonWithTag(tag) => kind.is_pokemon() && catalog.tags(id).contains(*tag),
            CardFilter::WithTag(tag) => catalog.tags(id).contains(*tag),
            CardFilter::NameContains(part) => catalog.name_contains(id, *part),
            CardFilter::SameName(named) => catalog
                .name_id(id)
                .is_some_and(|name| catalog.name_id(*named) == Some(name)),
            CardFilter::BasicEnergy => kind.is_basic_energy(),
            CardFilter::BasicEnergyOf(wanted) => match kind {
                CardKind::BasicEnergy { energy_type } => {
                    basic_energy_type(state, card, energy_type) == *wanted
                }
                CardKind::Pokemon { .. } | CardKind::SpecialEnergy | CardKind::Trainer(_) => false,
            },
            CardFilter::EnergyOf(wanted) => match kind {
                CardKind::BasicEnergy { energy_type } => {
                    basic_energy_type(state, card, energy_type) == *wanted
                }
                CardKind::SpecialEnergy => {
                    attached_unit(state, card).is_some_and(|unit| unit.provides.includes(*wanted))
                }
                CardKind::Pokemon { .. } | CardKind::Trainer(_) => false,
            },
            CardFilter::AttachableFromHand => state.card(card).is_some_and(|instance| {
                let derived = state.derived();
                let owner = instance.owner();
                derived.may_play_card(state, owner, card)
                    && (kind.trainer()).is_none_or(|kind| derived.may_play(owner, kind))
            }),
            CardFilter::CanBeBenched => {
                can_enter_bench(state, card, self.source)
                    && state.card(card).is_some_and(|instance| {
                        let owner = instance.owner();
                        !state.zones(owner).hand().contains(&card)
                            || state.derived().may_play_card(state, owner, card)
                    })
            }
            CardFilter::ResistsType(_)
            | CardFilter::HpAtMost(_)
            | CardFilter::RetreatCostIs(_)
            | CardFilter::PokemonWithAbility
            | CardFilter::WithSkill(_)
                if is_unknown_card(state, card, id) =>
            {
                false
            }
            CardFilter::ResistsType(wanted) => {
                let stats = catalog.pokemon(id).filter(|_| kind.is_pokemon());
                let resistance = stats.and_then(|stats| stats.resistance);
                resistance.is_some_and(|resistance| resistance.energy_type == *wanted)
            }
            CardFilter::PokemonOfBasicEnergyOn(target) => {
                let stats = catalog.pokemon(id).filter(|_| kind.is_pokemon());
                stats.is_some_and(|stats| {
                    let of_types = stats.types.iter().map(CardFilter::BasicEnergyOf);
                    let of_types: SmallVec<[CardFilter; 2]> = of_types.collect();
                    let mut holders = self.targets(*target).into_iter();
                    holders.any(|holder| {
                        let mut energies = holder.energies().iter();
                        energies.any(|&energy| {
                            let mut of_types = of_types.iter();
                            of_types.any(|of_type| self.matches(energy, of_type, &[]))
                        })
                    })
                })
            }
            CardFilter::PokemonOfStage(wanted) => {
                matches!(kind, CardKind::Pokemon { stage, .. } if stage == *wanted)
            }
            CardFilter::HpAtMost(most) => {
                let stats = catalog.pokemon(id).filter(|_| kind.is_pokemon());
                stats.is_some_and(|stats| stats.hp.0 <= most.0)
            }
            CardFilter::RetreatCostIs(wanted) => {
                matches!(kind, CardKind::Pokemon { retreat, .. } if retreat == *wanted)
            }
            CardFilter::Trainer(wanted) => kind.trainer() == Some(*wanted),
            CardFilter::AnyTrainer => kind.trainer().is_some(),
            CardFilter::DifferentTypeFromPicked => differs_in_type(state, id, picked),
            CardFilter::DifferentTypeFrom(cards) => {
                differs_in_type(state, id, self.vars.cards(*cards))
            }
            CardFilter::AllOf(filters) => filters
                .iter()
                .all(|filter| self.matches(card, filter, picked)),
            CardFilter::AnyOf(filters) => filters
                .iter()
                .any(|filter| self.matches(card, filter, picked)),
            CardFilter::Not(filter) => !self.matches(card, filter, picked),
            CardFilter::PokemonWithAbility => {
                kind.is_pokemon()
                    && !catalog.abilities(id).is_empty()
                    && !ability_negated_out_of_play(state, card)
            }
            CardFilter::WithSkill(skill) => {
                catalog.has_skill(id, *skill)
                    && match skill {
                        Skill::Attack(_) => true,
                        Skill::Ability(_) => !ability_negated_out_of_play(state, card),
                    }
            }
            CardFilter::SameNameAsField(player) => {
                let mut field = state.zones(self.player(*player)).field();
                kind.is_pokemon() && field.any(|pokemon| same_name(state, pokemon.card(), id))
            }
            CardFilter::SharesTypeWithField(player) => {
                let stats = catalog.pokemon(id).filter(|_| kind.is_pokemon());
                stats.is_some_and(|stats| {
                    let derived = state.derived();
                    let mut field = state.zones(self.player(*player)).field();
                    field.any(|pokemon| {
                        let values = derived.pokemon(pokemon.card());
                        let mut types = values.into_iter().flat_map(PokemonDerived::types);
                        types.any(|&energy_type| stats.types.contains(energy_type))
                    })
                })
            }
            CardFilter::EvolvesFromCard(base) => {
                kind.is_pokemon() && catalog.can_evolve_from(id, *base)
            }
            CardFilter::EvolvesFromNameContains(part) => {
                kind.is_pokemon() && catalog.evolves_from_name_containing(id, *part)
            }
            CardFilter::DifferentNameFromPicked => {
                !picked.iter().any(|&other| same_name(state, other, id))
            }
            CardFilter::SameNameAsDiscarded(player) => {
                let is_pokemon = |card: &CardIdx| {
                    let id = state.card(*card).map(CardInstance::id);
                    id.and_then(|id| catalog.kind(id))
                        .is_some_and(CardKind::is_pokemon)
                };
                let mut discarded = state.zones(self.player(*player)).discard().iter();
                kind.is_pokemon()
                    && discarded.any(|card| is_pokemon(card) && same_name(state, *card, id))
            }
            CardFilter::UsableSupporter => state
                .card(card)
                .is_some_and(|instance| supporter_usable(state, instance.owner(), card)),
            CardFilter::OtherStadium(var) => {
                kind.trainer() == Some(TrainerKind::Stadium)
                    && catalog.stadium_partner(id).is_none()
                    && !(self.vars.cards(*var).iter()).any(|&other| same_name(state, other, id))
            }
            CardFilter::NotChosen(var) => !self.vars.cards(*var).contains(&card),
            CardFilter::EvolvesFrom(target, timing) => self
                .targets(*target)
                .into_iter()
                .any(|pokemon| evolves_into(state, card, pokemon, *timing)),
            CardFilter::SkipsStage1 => state.card(card).is_some_and(|instance| {
                state
                    .zones(instance.owner())
                    .field()
                    .any(|pokemon| may_skip_stage1(state, card, pokemon))
            }),
            CardFilter::SkipsStage1AnyTime => state.card(card).is_some_and(|instance| {
                let mut field = state.zones(instance.owner()).field();
                field.any(|pokemon| skips_stage1(state, card, pokemon))
            }),
            CardFilter::PokemonOfTypeAmong(energies) => {
                let stats = catalog.pokemon(id).filter(|_| kind.is_pokemon());
                stats.is_some_and(|stats| {
                    stats.types.iter().any(|energy_type| {
                        let of_type = CardFilter::BasicEnergyOf(energy_type);
                        let mut energies = self.vars.cards(*energies).iter();
                        energies.any(|&energy| self.matches(energy, &of_type, &[]))
                    })
                })
            }
        }
    }
}

/// `kind` の種類の `card` が場のポケモンについているなら、ついているときの種類。
#[cold]
fn kind_where_it_is(state: &GameState, card: CardIdx, id: CardId, kind: CardKind) -> CardKind {
    let attached = PlayerId::ALL.into_iter().any(|player| {
        let zones = state.zones(player);
        zones.holder_of_tool(card).is_some() || zones.holder_of_energy(card).is_some()
    });
    let attached = attached.then(|| state.catalog().kind_attached(id));
    attached.flatten().unwrap_or(kind)
}

/// 場のポケモンについているどうぐ `tool` を、同じ側の別の `pokemon` につけ替えられるか。
pub(crate) fn takes_moved_tool(state: &GameState, tool: CardIdx, pokemon: &FieldPokemon) -> bool {
    let holder = PlayerId::ALL.into_iter().find_map(|player| {
        let (_, holder) = state.zones(player).holder_of_tool(tool)?;
        Some((player, holder))
    });
    let at = state.find_pokemon(pokemon.card());
    holder.zip(at).is_some_and(|((player, holder), at)| {
        player == at.player
            && holder != pokemon.card()
            && has_room_for_tool(state, pokemon)
            && can_attach(state, tool, pokemon.card())
    })
}

/// 場に出ていない `card`（ID は `id`）の、名前とタイプと区分のほかを調べられないか。
fn is_unknown_card(state: &GameState, card: CardIdx, id: CardId) -> bool {
    state.catalog().is_unknown_out_of_play(id) && state.find_pokemon(card).is_none()
}

/// 手札かトラッシュにある `card` の特性が、なくなっているか。場、山札、サイドのカードなら `false`。
fn ability_negated_out_of_play(state: &GameState, card: CardIdx) -> bool {
    state.card(card).is_some_and(|instance| {
        let owner = instance.owner();
        let zones = state.zones(owner);
        let derived = state.derived();
        let negated =
            |zone| derived.negates_out_of_play(state.catalog(), owner, instance.id(), zone);
        (zones.hand().contains(&card) && negated(Zone::Hand))
            || (zones.discard().contains(&card) && negated(Zone::Discard))
    })
}

/// `card` を、`source` の効果でベンチに出せるか。ベンチの空きと、手札から出せなくする効果は見ない。
pub(crate) fn can_enter_bench(state: &GameState, card: CardIdx, source: Option<Origin>) -> bool {
    state.card(card).is_some_and(|instance| {
        let (catalog, id) = (state.catalog(), instance.id());
        catalog.can_be_benched(id)
            && (state.derived()).may_put_in_play(catalog, instance.owner(), id)
    }) && enters_by(state, card, source)
}

/// `card` を、入れ替える効果でしか場に出せないか。その特性がなくなっていれば、ふつうに出せる（公式 Q&A の
/// イルカマンexとダストオキシン）。
pub(crate) fn enters_only_by_replacing(state: &GameState, card: CardIdx) -> bool {
    let id = state.card(card).map(CardInstance::id);
    id.is_some_and(|id| state.catalog().enters_only_by_replacing(id))
        && !ability_negated_out_of_play(state, card)
}

/// `source` の効果で、`card` をベンチに出すことを、場への出し方を限る特性がさまたげないか。
fn enters_by(state: &GameState, card: CardIdx, source: Option<Origin>) -> bool {
    if !enters_only_by_replacing(state, card) {
        return true;
    }
    let Some(Origin::Ability(by)) = source else {
        return false;
    };
    let id = |card| state.card(card).map(CardInstance::id);
    id(card)
        .zip(id(by))
        .is_some_and(|(id, by)| state.catalog().benched_by_ability_of(id, by))
}

/// `id` のタイプが、`others` のどれとも違うか。2 つのタイプを持つポケモンは、どちらのタイプも重ならないとき（公式
/// Q&A のサニーゴ「みんなあつまれ」）。タイプの無いカードは、どのカードとも違うとする。
fn differs_in_type(state: &GameState, id: CardId, others: &[CardIdx]) -> bool {
    let own = card_types(state, id);
    let mut others = others.iter().filter_map(|&other| state.card(other));
    !others.any(|other| {
        let mut types = card_types(state, other.id()).into_iter();
        types.any(|other| own.contains(&other))
    })
}

/// カードのタイプ。ポケモンのタイプか、基本エネルギーのタイプ。ほかのカードには無い。
fn card_types(state: &GameState, id: CardId) -> SmallVec<[EnergyType; 2]> {
    let catalog = state.catalog();
    match catalog.kind(id) {
        Some(CardKind::Pokemon { .. }) => {
            let stats = catalog.pokemon(id).into_iter();
            stats.flat_map(|stats| stats.types.iter()).collect()
        }
        Some(CardKind::BasicEnergy { energy_type }) => [energy_type].into_iter().collect(),
        Some(CardKind::SpecialEnergy | CardKind::Trainer(_)) | None => SmallVec::new(),
    }
}
