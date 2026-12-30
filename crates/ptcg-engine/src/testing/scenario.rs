//! 盤面を組み立てる [`Scenario`] と、組み立てた対戦を進めて確かめる [`Game`]。

use std::num::NonZeroU32;
use std::sync::Arc;

use crate::applied::Origin;
use crate::catalog::{CardCatalog, stadium_cards};
use crate::condition::SpecialCondition;
use crate::config::{GameConfig, RuleSet};
use crate::damage::DamageCounters;
use crate::decision::{Choice, DecisionKind, Outcome, PendingDecision, StepResult};
use crate::effect::{Effect, EffectFrame};
use crate::ids::{AttackIndex, CardId, CardIdx, PlayerId};
use crate::knockout::{KnockOutFrame, fit_bench};
use crate::rng::CoinFace;
use crate::stack::Frame;
use crate::state::GameState;
use crate::trigger::Triggers;
use crate::turn::{TurnFrame, TurnInfo};
use crate::zones::{DEFAULT_BENCH_CAPACITY, FieldPokemon, Location, Zone};

/// 番を行う側。[`Scenario`] は、いつもこのプレイヤーの番から始める。
pub const YOU: PlayerId = PlayerId::P0;
/// 番を行う側の相手。
pub const OPPONENT: PlayerId = PlayerId::P1;

/// テスト用の盤面の組み立て。両者の場、手札、山札の順、サイド、トラッシュと、番の数、
/// コインの結果を決めて [`Scenario::build`] で対戦を作る。
///
/// 盤面はルールを通さずに直接置くので、場のポケモンは番より前から場にいたことになる。
#[must_use]
pub struct Scenario {
    catalog: Arc<dyn CardCatalog>,
    sides: [Side; 2],
    turn: NonZeroU32,
    from_turn_start: bool,
    coins: Vec<CoinFace>,
    seed: [u8; 32],
    config: GameConfig,
}

impl Scenario {
    /// `catalog` のカードで組み立てる。何も決めなければ、両者の場も手札も空で、
    /// [`YOU`] の 2 番目の番（後攻の最初の番）の行動を待つところから始める。
    pub fn new(catalog: Arc<dyn CardCatalog>) -> Self {
        Self {
            catalog,
            sides: [Side::default(), Side::default()],
            turn: NonZeroU32::MIN.saturating_add(1),
            from_turn_start: false,
            coins: Vec::new(),
            seed: [0; 32],
            config: GameConfig::default(),
        }
    }

    /// [`YOU`] の盤面。
    pub fn you(mut self, side: Side) -> Self {
        self.sides[0] = side;
        self
    }

    /// [`OPPONENT`] の盤面。
    pub fn opponent(mut self, side: Side) -> Self {
        self.sides[1] = side;
        self
    }

    /// 番の数。奇数なら [`YOU`] が先攻、偶数なら後攻になる。1 なら先攻の最初の番。
    ///
    /// # Panics
    ///
    /// `number` が 0 のとき。
    pub fn turn(mut self, number: u32) -> Self {
        self.turn = NonZeroU32::new(number).expect("番の数は 1 から");
        self
    }

    /// 番の最初に山札を引くところから始める。決めなければ、引いたあとの行動を待つところから。
    pub fn from_turn_start(mut self) -> Self {
        self.from_turn_start = true;
        self
    }

    /// これから投げるコインの結果を、投げる順に決める。使い切ったら乱数で投げる。
    /// 与えた結果は保存しない。
    pub fn coins(mut self, faces: impl IntoIterator<Item = CoinFace>) -> Self {
        self.coins.extend(faces);
        self
    }

    /// 山札を切るのに使う乱数のシード。決めなければすべて 0。
    pub fn seed(mut self, seed: [u8; 32]) -> Self {
        self.seed = seed;
        self
    }

    /// 対戦の設定。決めなければ既定の設定。
    pub fn config(mut self, config: GameConfig) -> Self {
        self.config = config;
        self
    }

    /// C++ 版との互換モード（docs/design.md 7 章「C++ 版との互換モード」）にする。ほかの設定は変えない。
    pub fn cabt_compatible(mut self) -> Self {
        self.config.rules = RuleSet::CabtCompatible;
        self
    }

    /// 盤面を作る。
    ///
    /// # Panics
    ///
    /// 盤面が置けない（ベンチが多すぎる、カードが多すぎる）か、不変条件を満たさないとき。
    #[must_use]
    pub fn build(mut self) -> Game {
        for side in &mut self.sides {
            let stadium = side.stadium.first();
            if let Some(cards) = stadium.map(|&id| stadium_cards(self.catalog.as_ref(), id)) {
                side.stadium = cards.to_vec();
            }
        }
        let decks = self.sides.each_ref().map(Side::deck_list);
        let mut state = GameState::with_decks(Arc::clone(&self.catalog), decks, self.seed)
            .expect("カードが多すぎる")
            .with_config(self.config);
        // 特殊状態は前の番に受けたことにする。
        let since = NonZeroU32::new(self.turn.get().saturating_sub(1)).unwrap_or(NonZeroU32::MIN);
        for (player, side) in PlayerId::ALL.into_iter().zip(&self.sides) {
            // ベンチを広げるスタジアムは後から置くので、先に広げておく。
            if side.bench.len() > usize::from(DEFAULT_BENCH_CAPACITY) {
                let zones = state.zones_mut(player);
                zones.set_bench_capacity(u8::try_from(side.bench.len()).unwrap_or(u8::MAX));
            }
            side.place(&mut state, player, since);
        }
        // 盤面はルールを通さずに置いたので、置いたときの出来事は残さず、トリガーにも照合しない。
        state.take_events();
        *state.triggers_mut() = Triggers::default();
        let first = if self.turn.get() % 2 == 1 {
            YOU
        } else {
            OPPONENT
        };
        state.set_turn(TurnInfo::nth(self.turn, first));
        let trims = fit_bench(&mut state, first);
        assert!(trims.is_empty(), "ベンチが多すぎる");
        let frame = if self.from_turn_start {
            TurnFrame::Draw
        } else {
            TurnFrame::Main
        };
        state.push_frame(Frame::Turn(frame));
        state.rng_mut().force_coins(self.coins);
        if let Err(violations) = state.check_invariants() {
            panic!("組み立てた盤面が不変条件を満たさない：{violations:?}");
        }
        Game {
            state,
            catalog: self.catalog,
        }
    }
}

/// 1 人のプレイヤーの盤面。[`Side::new`] から作る。
#[derive(Debug, Clone, Default)]
#[must_use]
pub struct Side {
    active: Option<PokemonSpec>,
    bench: Vec<PokemonSpec>,
    hand: Vec<CardId>,
    deck: Vec<CardId>,
    prizes: Vec<CardId>,
    discard: Vec<CardId>,
    stadium: Vec<CardId>,
    lost_zone: Vec<CardId>,
}

impl Side {
    /// 何も無い盤面。
    pub fn new() -> Self {
        Self::default()
    }

    /// バトルポケモン。
    pub fn active(self, pokemon: impl Into<PokemonSpec>) -> Self {
        Self {
            active: Some(pokemon.into()),
            ..self
        }
    }

    /// ベンチの右端にポケモンを足す。
    pub fn bench(mut self, pokemon: impl Into<PokemonSpec>) -> Self {
        self.bench.push(pokemon.into());
        self
    }

    /// 手札。並びは手札の順。
    pub fn hand(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.hand.extend(cards);
        self
    }

    /// 山札。先頭が山札の上で、番の最初に引くのは先頭のカード。
    pub fn deck(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.deck.extend(cards);
        self
    }

    /// サイド。並びが、サイドをとるときの位置（[`Choice::PrizeSlot`]）になる。
    /// 空のままだと、勝敗を判定したときにサイドをとり切った勝ちになる。
    pub fn prizes(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.prizes.extend(cards);
        self
    }

    /// トラッシュ。並びはトラッシュした順。
    pub fn discard(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.discard.extend(cards);
        self
    }

    /// ロストゾーン。並びは置いた順。
    pub fn lost_zone(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.lost_zone.extend(cards);
        self
    }

    /// 場に出ているスタジアム。2 枚を組み合わせるスタジアムは、どちらか 1 枚を渡せば、もう 1 枚も置く。
    pub fn stadium(self, card: CardId) -> Self {
        Self {
            stadium: vec![card],
            ..self
        }
    }

    /// 山札以外のカードを置く順。[`Side::place`] はこの順に山札から動かす。
    fn placed(&self) -> impl Iterator<Item = CardId> + '_ {
        let field = self.active.iter().chain(&self.bench);
        field
            .flat_map(PokemonSpec::cards)
            .chain(self.hand.iter().copied())
            .chain(self.prizes.iter().copied())
            .chain(self.discard.iter().copied())
            .chain(self.stadium.iter().copied())
            .chain(self.lost_zone.iter().copied())
    }

    /// 状態を作るときの山札。置くカードを下に、山札のカードを上にする。
    fn deck_list(&self) -> Vec<CardId> {
        let mut cards: Vec<CardId> = self.placed().collect();
        cards.extend(self.deck.iter().rev());
        cards
    }

    /// 山札の下にある置くカードを、[`Side::placed`] の順に置き場へ動かす。
    fn place(&self, state: &mut GameState, player: PlayerId, since: NonZeroU32) {
        let deck = Location::new(player, Zone::Deck);
        let mut cards = state.zones(player).deck().to_vec().into_iter();
        let mut next = || cards.next().expect("置くカードは山札の下にある");
        let move_to = |state: &mut GameState, card, zone| {
            state
                .move_card(card, deck, Location::new(player, zone))
                .expect("盤面に置けない");
        };
        let field = self.active.iter().map(|spec| (Zone::Active, spec));
        for (zone, spec) in field.chain(self.bench.iter().map(|spec| (Zone::Bench, spec))) {
            let pokemon = next();
            move_to(state, pokemon, zone);
            let mut top = pokemon;
            for _ in &spec.evolved_from {
                let card = next();
                state.set_turn(TurnInfo::nth(since, player));
                state.evolve(card, deck, top).expect("重ねられない");
                top = card;
            }
            let pokemon = top;
            for _ in &spec.united_with {
                let zones = state.zones_mut(player);
                let card = next();
                zones.remove(Zone::Deck, card);
                zones.pokemon_mut(pokemon).expect("場にいる").unite(card);
                state.turn_face_up(card).expect("山札にあった");
            }
            // 場にいるなら、対戦中に 1 回の出し方をもう使っている。
            if !spec.united_with.is_empty() {
                state.history_mut().record_once_per_game(player, spec.id);
            }
            for _ in &spec.energies {
                let energy = next();
                state
                    .attach_energy(energy, deck, pokemon)
                    .expect("エネルギーをつけられない");
            }
            for _ in &spec.tools {
                let tool = next();
                state
                    .attach_tool(tool, deck, pokemon)
                    .expect("どうぐをつけられない");
            }
            state
                .place_damage_counters(pokemon, spec.counters, None)
                .expect("場にいる");
            if zone == Zone::Active {
                let target = state
                    .zones_mut(player)
                    .pokemon_mut(pokemon)
                    .expect("場にいる");
                for &condition in &spec.conditions {
                    target.conditions_mut().inflict(condition, None, since);
                }
            }
        }
        for (zone, count) in [
            (Zone::Hand, self.hand.len()),
            (Zone::Prizes, self.prizes.len()),
            (Zone::Discard, self.discard.len()),
            (Zone::Stadium, self.stadium.len()),
            (Zone::LostZone, self.lost_zone.len()),
        ] {
            for _ in 0..count {
                let card = next();
                move_to(state, card, zone);
            }
        }
    }
}

/// 場のポケモン 1 匹。[`pokemon`] か、カード ID からの変換で作る。
#[derive(Debug, Clone)]
#[must_use]
pub struct PokemonSpec {
    id: CardId,
    evolved_from: Vec<CardId>,
    united_with: Vec<CardId>,
    energies: Vec<CardId>,
    tools: Vec<CardId>,
    counters: DamageCounters,
    conditions: Vec<SpecialCondition>,
}

/// `id` のポケモン。エネルギーもダメカンも無い。
pub fn pokemon(id: CardId) -> PokemonSpec {
    PokemonSpec {
        id,
        evolved_from: Vec::new(),
        united_with: Vec::new(),
        energies: Vec::new(),
        tools: Vec::new(),
        counters: DamageCounters(0),
        conditions: Vec::new(),
    }
}

impl From<CardId> for PokemonSpec {
    fn from(id: CardId) -> Self {
        pokemon(id)
    }
}

impl PokemonSpec {
    /// 下に重なっているカード。下から順。前の番に進化したことにする。
    pub fn evolved_from(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.evolved_from.extend(cards);
        self
    }

    /// 組み合わせて 1 匹になっているほかのカード。種類の順。
    pub fn united_with(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.united_with.extend(cards);
        self
    }

    /// ついているエネルギー。
    pub fn energies(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.energies.extend(cards);
        self
    }

    /// ついているどうぐ。
    pub fn tools(mut self, cards: impl IntoIterator<Item = CardId>) -> Self {
        self.tools.extend(cards);
        self
    }

    /// のっているダメカンの数。
    ///
    /// 残り HP がなくなる数をのせると、最初の判断の前にきぜつの処理が要る盤面になり、
    /// [`Scenario::build`] のあとの最初の `step` が不変条件の確認で止まる。そうした場面は、
    /// 判断を待っている間に [`Game::place_damage_counters`] でのせて作る。
    pub fn counters(self, count: u16) -> Self {
        Self {
            counters: DamageCounters(count),
            ..self
        }
    }

    /// 受けている特殊状態。並びの順に受ける。前の番に受けたことにするので、マヒは
    /// [`Scenario::turn`] の番が持ち主の番なら、その番のあとのポケモンチェックで回復する。
    /// 前の番が無い 1 番目の番では、その番に受けたことにする。
    /// 特殊状態になるのはバトルポケモンだけなので、ベンチでは受けない。
    pub fn condition(mut self, condition: SpecialCondition) -> Self {
        self.conditions.push(condition);
        self
    }

    fn cards(&self) -> impl Iterator<Item = CardId> + '_ {
        self.evolved_from
            .iter()
            .copied()
            .chain([self.id])
            .chain(self.united_with.iter().copied())
            .chain(self.energies.iter().copied())
            .chain(self.tools.iter().copied())
    }
}

/// [`Scenario`] で作った対戦。行動を入力し、結果を確かめる。
///
/// 入力や確認が食い違えば panic して、テストを失敗にする。
#[derive(Clone)]
pub struct Game {
    state: GameState,
    catalog: Arc<dyn CardCatalog>,
}

impl std::fmt::Debug for Game {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Game")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Game {
    /// 途中の状態 `state` から続ける。
    #[cfg(test)]
    pub(crate) fn from_state(state: GameState, catalog: Arc<dyn CardCatalog>) -> Self {
        Self { state, catalog }
    }

    /// 今の状態。
    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// 今の状態を、ルールを通さずに変えるとき。
    pub fn state_mut(&mut self) -> &mut GameState {
        &mut self.state
    }

    /// 対戦のカードの定義。保存した状態を復元するときに渡す。
    #[must_use]
    pub fn catalog(&self) -> Arc<dyn CardCatalog> {
        Arc::clone(&self.catalog)
    }

    /// 判断待ちか、対戦の終わりまで進める。
    pub fn step(&mut self) -> StepResult {
        self.state.step()
    }

    /// 判断待ちまで進め、その判断を返す。
    ///
    /// # Panics
    ///
    /// 判断待ちにならないとき。
    pub fn decision(&mut self) -> PendingDecision {
        match self.step() {
            StepResult::Decision(decision) => decision,
            other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
                panic!("判断待ちではない：{other:?}")
            }
        }
    }

    /// 判断待ちまで進め、答えるプレイヤーと判断の種類を返す。
    pub fn waiting(&mut self) -> (PlayerId, DecisionKind) {
        let decision = self.decision();
        (decision.player(), decision.kind())
    }

    /// 対戦の終わりまで進め、結果を返す。
    ///
    /// # Panics
    ///
    /// 判断待ちか偶然の分岐で止まったとき。
    pub fn outcome(&mut self) -> Outcome {
        match self.step() {
            StepResult::Finished(outcome) => outcome,
            other @ (StepResult::Decision(_) | StepResult::Chance(_)) => {
                panic!("対戦が終わっていない：{other:?}")
            }
        }
    }

    /// 判断待ちまで進め、`choice` で答える。
    ///
    /// # Panics
    ///
    /// 判断待ちにならないか、`choice` が選択肢に無いとき。
    pub fn apply(&mut self, choice: Choice) {
        let decision = self.decision();
        assert!(
            decision.offers(choice),
            "{choice:?} は選択肢に無い：{decision:?}"
        );
        self.state
            .apply(choice)
            .unwrap_or_else(|error| panic!("{choice:?} を受け付けない：{error}"));
    }

    /// 判断待ちまで進め、`choice` が選択肢にあるかを返す。
    pub fn offers(&mut self, choice: Choice) -> bool {
        self.decision().offers(choice)
    }

    /// 手札にある最初の `id` のトレーナーズを使う。
    ///
    /// # Panics
    ///
    /// 手札に無いか、使えないとき。
    pub fn play(&mut self, id: CardId) {
        let player = self.decision().player();
        let card = self.in_hand(player, id);
        self.apply(Choice::Play { card });
    }

    /// バトルポケモンの `index` 番目のワザを使う。
    pub fn use_attack(&mut self, index: u8) {
        self.apply(Choice::Attack {
            attack: AttackIndex(index),
        });
    }

    /// 番を終える。
    pub fn end_turn(&mut self) {
        self.apply(Choice::EndTurn);
    }

    /// `slot` の位置のサイドをとる。
    pub fn take_prize(&mut self, slot: u8) {
        self.apply(Choice::PrizeSlot(slot));
    }

    /// カード `card` を選ぶ（新しいバトルポケモンなど）。
    pub fn choose(&mut self, card: CardIdx) {
        self.apply(Choice::Card(card));
    }

    /// 今の判断で使えるワザの並び順。
    pub fn offered_attacks(&mut self) -> Vec<u8> {
        self.decision()
            .choices()
            .iter()
            .filter_map(|choice| {
                if let Choice::Attack { attack } = choice {
                    Some(attack.0)
                } else {
                    None
                }
            })
            .collect()
    }

    /// `player` のバトルポケモン。
    ///
    /// # Panics
    ///
    /// バトル場にポケモンがいないとき。
    #[must_use]
    pub fn active(&self, player: PlayerId) -> &FieldPokemon {
        self.state
            .zones(player)
            .active()
            .unwrap_or_else(|| panic!("{player:?} のバトル場が空"))
    }

    /// `player` のベンチの `index` 番目（左から）のポケモン。
    ///
    /// # Panics
    ///
    /// そこにポケモンがいないとき。
    #[must_use]
    pub fn bench(&self, player: PlayerId, index: usize) -> &FieldPokemon {
        self.state
            .zones(player)
            .bench()
            .get(index)
            .unwrap_or_else(|| panic!("{player:?} のベンチの {index} 番目が空"))
    }

    /// `player` のバトルポケモンにのっているダメカンの数。
    #[must_use]
    pub fn damage_counters(&self, player: PlayerId) -> DamageCounters {
        self.active(player).damage_counters()
    }

    /// `player` の `zone`（場のほか）のカード ID。山札は上から、ほかは領域の並びのとおり。場のポケモンは [`Game::active`] と [`Game::bench`] で見る。
    ///
    /// # Panics
    ///
    /// `zone` がバトル場かベンチのとき。
    #[must_use]
    pub fn ids(&self, player: PlayerId, zone: Zone) -> Vec<CardId> {
        let zones = self.state.zones(player);
        let cards = match zone {
            Zone::Deck => zones.deck().iter().rev().copied().collect(),
            Zone::Hand => zones.hand().to_vec(),
            Zone::Discard => zones.discard().to_vec(),
            Zone::Prizes => zones.prizes().to_vec(),
            Zone::Playing => zones.playing().to_vec(),
            Zone::LostZone => zones.lost_zone().to_vec(),
            Zone::Stadium => zones.cards(Zone::Stadium).collect(),
            Zone::Active | Zone::Bench => panic!("場のポケモンは active と bench で見る"),
        };
        cards.into_iter().map(|card| self.id_of(card)).collect()
    }

    /// `player` の手札にある、最初の `id` のカード。
    ///
    /// # Panics
    ///
    /// 手札に無いとき。
    #[must_use]
    pub fn in_hand(&self, player: PlayerId, id: CardId) -> CardIdx {
        self.state
            .zones(player)
            .hand()
            .iter()
            .copied()
            .find(|&card| self.id_of(card) == id)
            .unwrap_or_else(|| panic!("{player:?} の手札に {id:?} が無い"))
    }

    /// `card` のカード ID。
    ///
    /// # Panics
    ///
    /// アリーナに無いとき。
    #[must_use]
    pub fn id_of(&self, card: CardIdx) -> CardId {
        self.state.card(card).expect("アリーナにあるカード").id()
    }

    /// 場のポケモン `pokemon` に、ルールを通さずにダメカンをのせる。まだ効果で
    /// ダメカンをのせられない場面（ベンチや自分へのダメージ）を作るのに使う。
    ///
    /// # Panics
    ///
    /// `pokemon` が場にいないとき。
    pub fn place_damage_counters(&mut self, pokemon: CardIdx, count: u16) {
        self.state
            .place_damage_counters(pokemon, DamageCounters(count), None)
            .expect("場にいるポケモン");
    }

    /// [`YOU`] のバトルポケモンが使うワザの効果として、`effect` を解決し始める。
    /// 解決し終えるときぜつを確かめ、番の中の行動を待つところにもどる。ワザの手順は通さない。
    ///
    /// # Panics
    ///
    /// [`YOU`] のバトル場が空のとき。
    pub fn resolve(&mut self, effect: Effect) {
        let attacker = self.active(YOU).card();
        let frame = EffectFrame::new(&self.state, effect, Origin::Attack(attacker))
            .expect("バトルポケモンはアリーナにある");
        self.state.interrupt_with(
            [Frame::Effect(frame), Frame::KnockOut(KnockOutFrame::Check)].into_iter(),
        );
    }

    /// [`YOU`] のバトルポケモンの `index` 番目のワザの効果を、[`Game::resolve`] で解決し始める。
    ///
    /// # Panics
    ///
    /// そのワザに効果が無いとき。
    pub fn resolve_attack_effect(&mut self, index: u8) {
        let id = self.id_of(self.active(YOU).card());
        let effect = self
            .catalog
            .attack_def(id, AttackIndex(index))
            .and_then(|def| def.effects.clone())
            .unwrap_or_else(|| panic!("{id:?} の {index} 番目のワザに効果が無い"));
        self.resolve(effect);
    }

    /// 「のぞむなら」の部分を行う。
    pub fn yes(&mut self) {
        self.apply(Choice::Yes);
    }

    /// 「のぞむなら」の部分を行わない。
    pub fn no(&mut self) {
        self.apply(Choice::No);
    }

    /// 効果の中から `index` 番目を選ぶ。
    pub fn choose_option(&mut self, index: u8) {
        self.apply(Choice::Option(index));
    }

    /// 1 つずつ選ぶ判断を終える。
    pub fn done(&mut self) {
        self.apply(Choice::Done);
    }

    /// 与えたコインの結果のうち、まだ使っていない数。
    pub fn coins_left(&mut self) -> usize {
        self.state.rng_mut().forced_coins_left()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::EnergyType;
    use crate::testing::{TestCatalog, TestPokemon};

    const MON: CardId = CardId(1);
    const OTHER: CardId = CardId(2);
    const ENERGY: CardId = CardId(3);

    fn cards() -> Arc<dyn CardCatalog> {
        TestCatalog::new()
            .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 60))
            .add_pokemon(OTHER, TestPokemon::basic(EnergyType::Water, 60))
            .add_energy(ENERGY, EnergyType::Fire)
            .build()
    }

    #[test]
    fn the_board_is_placed_as_written() {
        let you = Side::new()
            .active(pokemon(MON).energies([ENERGY, ENERGY]).counters(2))
            .bench(OTHER)
            .bench(pokemon(MON).counters(1))
            .hand([ENERGY, OTHER])
            .deck([OTHER, MON, ENERGY])
            .prizes([MON, OTHER])
            .discard([ENERGY]);
        let mut game = Scenario::new(cards())
            .you(you)
            .opponent(Side::new().active(OTHER).prizes([MON]))
            .build();
        let active = game.active(YOU);
        assert_eq!(game.id_of(active.card()), MON);
        assert_eq!(active.energies().len(), 2);
        assert_eq!(active.damage_counters(), DamageCounters(2));
        assert_eq!(game.id_of(game.bench(YOU, 0).card()), OTHER);
        assert_eq!(game.bench(YOU, 1).damage_counters(), DamageCounters(1));
        assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY, OTHER]);
        assert_eq!(game.ids(YOU, Zone::Deck), [OTHER, MON, ENERGY]);
        assert_eq!(game.ids(YOU, Zone::Prizes), [MON, OTHER]);
        assert_eq!(game.ids(YOU, Zone::Discard), [ENERGY]);
        assert_eq!(game.id_of(game.active(OPPONENT).card()), OTHER);
        assert!(game.ids(OPPONENT, Zone::Deck).is_empty());

        // 手札は持ち主だけが、サイドはどちらも知らない。
        let state = game.state();
        let hand = state.zones(YOU).hand()[0];
        assert!(state.card(hand).unwrap().is_known_by(YOU));
        assert!(!state.card(hand).unwrap().is_known_by(OPPONENT));
        let prize = state.zones(YOU).prizes()[0];
        assert!(!state.card(prize).unwrap().is_known_by(YOU));

        let turn = state.turn().unwrap();
        assert_eq!((turn.number(), turn.player()), (2, YOU));
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        // 行動を待つところから始めるので、山札は引いていない。
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 3);
    }

    #[test]
    fn placing_the_board_leaves_no_events() {
        let you = Side::new()
            .active(pokemon(MON).energies([ENERGY]).counters(1))
            .hand([OTHER])
            .prizes([MON]);
        let mut game = Scenario::new(cards())
            .you(you)
            .opponent(Side::new().active(OTHER).prizes([MON]))
            .build();
        assert_eq!(game.state_mut().take_events().events().count(), 0);
    }

    #[test]
    fn the_turn_can_start_with_the_draw_from_the_top_of_the_deck() {
        let mut game = Scenario::new(cards())
            .you(Side::new().active(MON).prizes([MON]).deck([OTHER, MON]))
            .opponent(Side::new().active(MON).prizes([MON]))
            .turn(1)
            .from_turn_start()
            .build();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.state().turn().unwrap().is_first_players_first_turn());
        assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
        assert_eq!(game.ids(YOU, Zone::Deck), [MON]);
    }

    #[test]
    fn given_coins_are_flipped_in_order_before_the_rng() {
        use CoinFace::{Heads, Tails};
        let mut game = Scenario::new(cards())
            .you(Side::new().active(MON))
            .opponent(Side::new().active(MON))
            .coins([Tails, Tails, Heads])
            .build();
        assert_eq!(game.coins_left(), 3);
        let rng = game.state_mut().rng_mut();
        let flips: Vec<CoinFace> = (0..3).map(|_| rng.flip_coin()).collect();
        assert_eq!(flips, [Tails, Tails, Heads]);
        assert_eq!(game.coins_left(), 0);
    }

    #[test]
    #[should_panic(expected = "選択肢に無い")]
    fn a_choice_not_offered_fails_the_test() {
        let mut game = Scenario::new(cards())
            .you(Side::new().active(MON).prizes([MON]))
            .opponent(Side::new().active(MON).prizes([MON]))
            .build();
        game.use_attack(0);
    }
}
