//! Rust 版で無作為な対戦を回し、C++ 版に与える記録と、両者が書くはずの観測の行を作る。
//!
//! 山札の並びは、切った直後の並びを記録して C++ 版に与える。Rust 版の engine は、切ってから
//! 7 枚引くまでを 1 つの `step` で行うので、最初の判断で `山札 + 手札を引いた逆順` から
//! 切った直後の並びを組み立てる。引き直しがあると途中の並びが見えないので、引き直しの
//! 起きた対戦は比べない（#66 で決めたこと）。

use std::sync::Arc;

use ptcg_cards::CardDb;
use ptcg_engine::{
    CardId, CardIdx, Choice, DecisionKind, GameConfig, GameState, NewActiveReason, Outcome,
    PendingDecision, PlayerId, StepResult,
};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::deck::DeckPool;
use crate::protocol::{Action, Event, Pos, option_set, p};
use crate::snapshot::{ids, snapshot};

/// 1 対戦の記録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameRecord {
    /// 対戦の番号。
    pub(crate) index: u64,
    /// C++ 版に与える記録。
    pub(crate) events: Vec<Event>,
    /// C++ 版のドライバーが書くはずの観測の行。最初は `game <番号>`。
    pub(crate) expected: Vec<String>,
}

/// 比べなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Skip {
    /// どちらかが引き直した。
    Mulligan,
    /// Rust 版の対戦が正しく終わらなかったか、記録にできなかった。`ptcg-cli random` で調べる。
    Failed(String),
}

/// 1 対戦を回した結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Recorded {
    /// 比べる対戦。
    Game(GameRecord),
    /// 比べない対戦。
    Skipped(u64, Skip),
}

/// 乱数の使い道。`ptcg-cli random` と同じ分け方。
#[derive(Debug, Clone, Copy)]
enum Purpose {
    Game = 0,
    Decks = 1,
    Choices = 2,
}

/// 全体のシードと対戦の番号から、使い道ごとのシードを決める。
fn derive_seed(seed: u64, index: u64, purpose: Purpose) -> [u8; 32] {
    let mut bytes = [0; 32];
    let parts = seed
        .to_le_bytes()
        .into_iter()
        .chain(index.to_le_bytes())
        .chain([purpose as u8]);
    for (byte, part) in bytes.iter_mut().zip(parts) {
        *byte = part;
    }
    bytes
}

/// `index` 番の対戦を回して記録する。同じ引数なら同じ結果になる。
pub(crate) fn record(
    db: &Arc<CardDb>,
    pool: &DeckPool<'_>,
    seed: u64,
    index: u64,
    max_decisions: u32,
) -> Recorded {
    match play(db, pool, seed, index, max_decisions) {
        Ok(game) => Recorded::Game(game),
        Err(skip) => Recorded::Skipped(index, skip),
    }
}

fn play(
    db: &Arc<CardDb>,
    pool: &DeckPool<'_>,
    seed: u64,
    index: u64,
    max_decisions: u32,
) -> Result<GameRecord, Skip> {
    let mut deck_rng = ChaCha8Rng::from_seed(derive_seed(seed, index, Purpose::Decks));
    let decks = [pool.build(&mut deck_rng), pool.build(&mut deck_rng)];
    let catalog: Arc<CardDb> = Arc::clone(db);
    // 判断の数の上限はエンジンが数え、達したら `AbortReason::DecisionLimit` で打ち切る。
    let config = GameConfig {
        max_decisions: Some(max_decisions),
        ..GameConfig::default()
    };
    let mut state = GameState::new(
        catalog,
        decks.clone(),
        derive_seed(seed, index, Purpose::Game),
    )
    .map_err(|e| Skip::Failed(format!("対戦を始められない {e}")))?
    .with_config(config);
    let mut rng = ChaCha8Rng::from_seed(derive_seed(seed, index, Purpose::Choices));
    let mut recorder = Recorder::new(index, decks);
    loop {
        let decision = match state.step() {
            StepResult::Decision(decision) => decision,
            StepResult::Finished(Outcome::Win(winner)) => {
                return Ok(recorder.finish(&state, &format!("p{}", p(winner))));
            }
            StepResult::Finished(Outcome::Draw) => return Ok(recorder.finish(&state, "draw")),
            StepResult::Finished(Outcome::Aborted(reason)) => {
                return Err(Skip::Failed(format!("打ち切り {reason:?}")));
            }
            StepResult::Chance(node) => {
                return Err(Skip::Failed(format!("偶然の分岐が来た {node:?}")));
            }
        };
        if mulliganed(&state) {
            return Err(Skip::Mulligan);
        }
        let choices = decision.choices();
        let len = u64::try_from(choices.len()).unwrap_or(u64::MAX);
        let picked = usize::try_from(rng.next_u64() % len).unwrap_or(0);
        let Some(&choice) = choices.get(picked) else {
            return Err(Skip::Failed("選択肢が空".to_owned()));
        };
        recorder
            .decide(&state, &decision, choice)
            .map_err(Skip::Failed)?;
        state
            .apply(choice)
            .map_err(|e| Skip::Failed(format!("選択肢を拒まれた {e}")))?;
    }
}

/// どちらかが引き直したか、引き直すことが決まったか。
fn mulliganed(state: &GameState) -> bool {
    PlayerId::ALL.into_iter().any(|player| {
        let report = state.setup_report(player);
        report.mulligans() > 0 || report.has_basic() == Some(false)
    })
}

/// まとめて 1 つにする、1 枚ずつの判断の途中。
enum Group {
    /// 準備でベンチに出すたねポケモン。
    Bench {
        player: PlayerId,
        cards: Vec<CardId>,
    },
    /// とるサイド。`remaining` は、判断の始めの並びでの位置のうち、まだとっていないもの。
    Prizes {
        player: PlayerId,
        remaining: Vec<usize>,
        taken: Vec<usize>,
    },
}

struct Recorder {
    index: u64,
    events: Vec<Event>,
    expected: Vec<String>,
    /// これまでの判断の数（まとめた判断は 1 つ）。観測の行の番号。
    decisions: u32,
    group: Option<Group>,
    dealt: bool,
}

impl Recorder {
    fn new(index: u64, decks: [Vec<CardId>; 2]) -> Self {
        let mut events = vec![Event::Game(index)];
        for (player, deck) in PlayerId::ALL.into_iter().zip(decks) {
            events.push(Event::Deck(player, deck));
        }
        Self {
            index,
            events,
            expected: vec![format!("game {index}")],
            decisions: 0,
            group: None,
            dealt: false,
        }
    }

    fn finish(mut self, state: &GameState, result: &str) -> GameRecord {
        self.close_group();
        self.events.push(Event::End);
        let turn = state.turn().map_or(0, |t| t.number());
        self.expected.push(format!("result {result} {turn}"));
        GameRecord {
            index: self.index,
            events: self.events,
            expected: self.expected,
        }
    }

    /// 新しい判断の観測の行を書く。盤面は準備が終わってからだけ比べる（準備の途中は、
    /// サイドを置く時点などが両者で違うため）。
    fn observe(&mut self, line: String, state: Option<&GameState>) {
        self.decisions = self.decisions.saturating_add(1);
        let n = self.decisions;
        self.expected.push(format!("{n} {line}"));
        if let Some(state) = state {
            self.expected.push(format!("{n} state {}", snapshot(state)));
        }
    }

    fn close_group(&mut self) {
        match self.group.take() {
            Some(Group::Bench { player, cards }) => self.events.push(Event::Bench(player, cards)),
            Some(Group::Prizes { player, taken, .. }) => {
                self.events.push(Event::Prizes(player, taken));
            }
            None => {}
        }
    }

    /// `decision` に `choice` で答えることを記録する。訳せないときは理由を返す。
    fn decide(
        &mut self,
        state: &GameState,
        decision: &PendingDecision,
        choice: Choice,
    ) -> Result<(), String> {
        let player = decision.player();
        let continues = decision.picks().picked() > 0;
        if !continues {
            self.close_group();
        }
        let unexpected = || format!("{:?} に {choice:?} は訳せない", decision.kind());
        match decision.kind() {
            DecisionKind::ChooseTurnOrder => {
                let first = if choice == Choice::GoFirst {
                    player
                } else if choice == Choice::GoSecond {
                    player.opponent()
                } else {
                    return Err(unexpected());
                };
                self.observe("first".to_owned(), None);
                self.events.push(Event::First(first));
            }
            DecisionKind::SetupActive => {
                if !self.dealt {
                    self.record_shuffles(state);
                }
                self.observe(card_options(state, "active", decision), None);
                let card = card_of(state, choice).ok_or_else(unexpected)?;
                self.events.push(Event::Active(player, card));
            }
            DecisionKind::SetupBench => {
                if !continues {
                    self.observe(card_options(state, "bench", decision), None);
                    self.group = Some(Group::Bench {
                        player,
                        cards: Vec::new(),
                    });
                }
                if choice == Choice::Done {
                    self.close_group();
                } else {
                    let card = card_of(state, choice).ok_or_else(unexpected)?;
                    if let Some(Group::Bench { cards, .. }) = &mut self.group {
                        cards.push(card);
                    }
                }
            }
            DecisionKind::MainAction => {
                let options = decision
                    .choices()
                    .iter()
                    .map(|&c| action(state, player, c).map(|a| a.to_string()))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(unexpected)?;
                self.observe(
                    format!("main {} {}", p(player), option_set(options)),
                    Some(state),
                );
                let action = action(state, player, choice).ok_or_else(unexpected)?;
                self.events.push(Event::Main(player, action));
            }
            DecisionKind::RetreatEnergy { .. } => {
                self.observe(card_options(state, "discard_energy", decision), Some(state));
                let card = card_of(state, choice).ok_or_else(unexpected)?;
                self.events.push(Event::DiscardEnergy(player, card));
            }
            DecisionKind::NewActive { reason } => {
                let options = decision
                    .choices()
                    .iter()
                    .map(|&c| bench_pos(state, player, c).map(|pos| pos.to_string()))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(unexpected)?;
                let (name, event): (&str, fn(PlayerId, Pos) -> Event) = match reason {
                    NewActiveReason::Retreat => ("switch", Event::Switch),
                    NewActiveReason::KnockedOut => ("promote", Event::Promote),
                };
                self.observe(
                    format!("{name} {} {}", p(player), option_set(options)),
                    Some(state),
                );
                let pos = bench_pos(state, player, choice).ok_or_else(unexpected)?;
                self.events.push(event(player, pos));
            }
            DecisionKind::TakePrize { count } => {
                if !continues {
                    let total = state.zones(player).prizes().len();
                    self.observe(format!("prizes {} {count}/{total}", p(player)), Some(state));
                    self.group = Some(Group::Prizes {
                        player,
                        remaining: (0..total).collect(),
                        taken: Vec::new(),
                    });
                }
                let Choice::PrizeSlot(slot) = choice else {
                    return Err(unexpected());
                };
                let Some(Group::Prizes {
                    remaining, taken, ..
                }) = &mut self.group
                else {
                    return Err(unexpected());
                };
                let slot = usize::from(slot);
                if slot >= remaining.len() {
                    return Err(unexpected());
                }
                taken.push(remaining.remove(slot));
            }
            // M1 のカードには効果もトレーナーズも無いので、効果の中の判断、トリガーの順番、
            // 使うためのコストは来ない。
            DecisionKind::MulliganExtraDraw { .. }
            | DecisionKind::EffectChoice { .. }
            | DecisionKind::TriggerOrder { .. }
            | DecisionKind::CheckupBefore
            | DecisionKind::UseCost { .. } => {
                return Err(unexpected());
            }
        }
        Ok(())
    }

    /// 両者の、切った直後の山札の並び。7 枚を引いた直後に呼ぶ。
    fn record_shuffles(&mut self, state: &GameState) {
        for player in PlayerId::ALL {
            let zones = state.zones(player);
            let mut order = ids(state, zones.deck());
            // 山札の上（末尾）から引いた順に手札の末尾に入るので、逆順にすると山札にもどる。
            order.extend(ids(state, zones.hand()).into_iter().rev());
            self.events.push(Event::Shuffle(player, order));
        }
        self.dealt = true;
    }
}

/// 1 枚のカードを選ぶ判断の選択肢。`Done` は比べない（C++ 版は選ぶ数で表す）。
fn card_options(state: &GameState, name: &str, decision: &PendingDecision) -> String {
    let options = decision
        .choices()
        .iter()
        .filter_map(|&c| card_of(state, c))
        .map(|id| id.0.to_string());
    format!("{name} {} {}", p(decision.player()), option_set(options))
}

fn card_of(state: &GameState, choice: Choice) -> Option<CardId> {
    let Choice::Card(card) = choice else {
        return None;
    };
    ids(state, &[card]).first().copied()
}

fn bench_pos(state: &GameState, player: PlayerId, choice: Choice) -> Option<Pos> {
    let Choice::Card(card) = choice else {
        return None;
    };
    match pos_of(state, player, card)? {
        Pos::Active => None,
        pos @ Pos::Bench(_) => Some(pos),
    }
}

fn pos_of(state: &GameState, player: PlayerId, card: CardIdx) -> Option<Pos> {
    let zones = state.zones(player);
    if zones.active().is_some_and(|a| a.card() == card) {
        return Some(Pos::Active);
    }
    zones
        .bench()
        .iter()
        .position(|b| b.card() == card)
        .map(Pos::Bench)
}

/// 番の中の行動を、両者で同じ形にする。
fn action(state: &GameState, player: PlayerId, choice: Choice) -> Option<Action> {
    let id = |card| ids(state, &[card]).first().copied();
    Some(match choice {
        Choice::PlayBasic { card } => Action::Play(id(card)?),
        Choice::Evolve { card, target } => {
            Action::Evolve(id(card)?, pos_of(state, player, target)?)
        }
        Choice::Attach { energy, to } => Action::Attach(id(energy)?, pos_of(state, player, to)?),
        Choice::Attack { attack } => Action::Attack(attack),
        Choice::Retreat => Action::Retreat,
        Choice::EndTurn => Action::End,
        // トレーナーズと特性は、差分テストの対象のデッキ（M1 の範囲）に無い。
        Choice::Play { .. }
        | Choice::AttachTool { .. }
        | Choice::UseAbility { .. }
        | Choice::UseStadium
        | Choice::GoFirst
        | Choice::GoSecond
        | Choice::Count(_)
        | Choice::Card(_)
        | Choice::PrizeSlot(_)
        | Choice::Done
        | Choice::Yes
        | Choice::No
        | Choice::Option(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::testing::{all_ids, sample_db};

    fn record_sample(seed: u64, games: u64) -> Vec<Recorded> {
        let db = Arc::new(sample_db());
        let allowed: BTreeSet<CardId> = all_ids(&db);
        let pool = DeckPool::new(&db, &allowed).unwrap();
        (0..games)
            .map(|i| record(&db, &pool, seed, i, 10_000))
            .collect()
    }

    fn games(recorded: &[Recorded]) -> Vec<&GameRecord> {
        recorded
            .iter()
            .filter_map(|r| match r {
                Recorded::Game(game) => Some(game),
                Recorded::Skipped(..) => None,
            })
            .collect()
    }

    #[test]
    fn games_are_recorded_or_skipped_for_mulligans_only() {
        let recorded = record_sample(1, 100);
        assert!(
            recorded
                .iter()
                .all(|r| !matches!(r, Recorded::Skipped(_, Skip::Failed(_)))),
            "{recorded:?}"
        );
        assert!(games(&recorded).len() > 30);
        assert!(
            recorded
                .iter()
                .any(|r| matches!(r, Recorded::Skipped(_, Skip::Mulligan)))
        );
    }

    #[test]
    fn same_seed_gives_same_record() {
        assert_eq!(record_sample(5, 10), record_sample(5, 10));
    }

    /// 判断の数の上限は、エンジンの設定で打ち切る。
    #[test]
    fn the_decision_limit_is_the_engines() {
        let db = Arc::new(sample_db());
        let allowed: BTreeSet<CardId> = all_ids(&db);
        let pool = DeckPool::new(&db, &allowed).unwrap();
        let limited: Vec<Recorded> = (0..10).map(|i| record(&db, &pool, 1, i, 3)).collect();
        assert!(limited.iter().any(|r| matches!(
            r,
            Recorded::Skipped(_, Skip::Failed(reason)) if reason.contains("DecisionLimit")
        )));
        assert!(limited.iter().all(|r| !matches!(r, Recorded::Game(_))));
    }

    /// 記録は決まった順の行で始まり、切った直後の並びはデッキの並べ替えで、判断の数と
    /// 観測の番号が合う。
    #[test]
    fn records_are_well_formed() {
        let recorded = record_sample(2, 60);
        for game in games(&recorded) {
            let [
                Event::Game(index),
                Event::Deck(PlayerId::P0, deck0),
                Event::Deck(PlayerId::P1, deck1),
                Event::First(_),
                Event::Shuffle(PlayerId::P0, order0),
                Event::Shuffle(PlayerId::P1, order1),
                ..,
            ] = game.events.as_slice()
            else {
                panic!("{:?}", game.events);
            };
            assert_eq!(*index, game.index);
            for (deck, order) in [(deck0, order0), (deck1, order1)] {
                let (mut deck, mut order) = (deck.clone(), order.clone());
                deck.sort_unstable();
                order.sort_unstable();
                assert_eq!(deck, order);
            }
            assert_eq!(game.events.last(), Some(&Event::End));
            let decisions = game.events.len() - 6;
            let last_observed = game
                .expected
                .iter()
                .rev()
                .find_map(|line| line.split(' ').next()?.parse::<usize>().ok());
            assert_eq!(last_observed, Some(decisions));
            assert!(game.expected.last().unwrap().starts_with("result "));
        }
    }

    /// 番の中の判断では、盤面の行が続き、場のポケモンの位置で行動を表す。
    #[test]
    fn main_decisions_carry_state_and_positions() {
        let recorded = record_sample(3, 40);
        let mut attached = 0;
        for game in games(&recorded) {
            for pair in game.expected.windows(2) {
                if pair[0].split(' ').nth(1) == Some("main") {
                    assert!(pair[1].contains(" state t="), "{pair:?}");
                }
            }
            attached += game
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        Event::Main(_, Action::Attach(_, Pos::Active | Pos::Bench(_)))
                    )
                })
                .count();
        }
        assert!(attached > 0);
    }
}
