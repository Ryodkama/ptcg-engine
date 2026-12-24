//! 見えない情報を使わない探索（docs/design-decisions.md 7.3、9 章）。
//!
//! [`InformationSet`] は 1 人のプレイヤーに見えるものだけを持ち、見えないカードを仮定で埋めた対戦を作る。
//! [`GameBatch`] は、作ったたくさんの対戦をまとめて進める。どの対戦も、結果は自分の状態と番号だけで
//! 決まるので、スレッドの数によらない。

use std::sync::{Mutex, PoisonError};

use ptcg_engine::{CardId, ChanceMode, GameRng, Observation, PlayerId};
use rayon::prelude::*;

use crate::encode::Encoding;
use crate::error::GameError;
use crate::game::{Cards, Game, catch};
use crate::seed::{RandomChooser, determinize_seed, rollout_seed, select_seed};
use crate::view::DecisionView;

/// 1 人のプレイヤーに見えるものだけを残した対戦の様子。
#[derive(Debug, Clone)]
pub struct InformationSet {
    cards: Cards,
    hidden: ptcg_engine::InformationSet,
    observation: Observation,
}

impl InformationSet {
    pub(crate) fn new(
        cards: Cards,
        hidden: ptcg_engine::InformationSet,
        observation: Observation,
    ) -> Self {
        Self {
            cards,
            hidden,
            observation,
        }
    }

    /// 見ているプレイヤーの観測。元の対戦の観測と同じ。
    #[must_use]
    pub fn observation(&self) -> &Observation {
        &self.observation
    }

    /// 見ているプレイヤーが答える判断の説明。そのプレイヤーの判断でなければ `None`。
    #[must_use]
    pub fn decision(&self) -> Option<DecisionView> {
        let decision = self.observation.decision()?;
        Some(DecisionView::new(
            self.cards.db(),
            decision,
            &self.observation,
        ))
    }

    /// 観測と選べる行動を、数の配列にする。
    pub fn encode(&self, encoding: &mut Encoding) {
        let decision = self.observation.decision();
        encoding.fill(self.cards.db(), &self.observation, decision);
    }

    /// 見えないカードを仮定で埋めた対戦を 1 つ作る。[`InformationSet::determinize_many`] の 0 番と同じ。
    ///
    /// # Errors
    ///
    /// 仮定したデッキが検証を通らないか、見えているカードと合わないとき。
    pub fn determinize(
        &self,
        opponent_deck: &[CardId],
        seed: u64,
        chance: ChanceMode,
    ) -> Result<Game, GameError> {
        self.cards.check_deck("仮定したデッキ", opponent_deck)?;
        self.build(opponent_deck, seed, 0, chance)
    }

    /// 対戦を `count` 個作る。`i` 番目の相手のデッキは、`opponent_decks` の `i` 番目（足りなければ先頭に
    /// もどる）とする。
    ///
    /// # Errors
    ///
    /// デッキかスレッドの数が 0 のとき、使うデッキのどれかで [`InformationSet::determinize`] と同じとき。
    pub fn determinize_many(
        &self,
        opponent_decks: &[Vec<CardId>],
        count: usize,
        seed: u64,
        chance: ChanceMode,
        num_threads: Option<usize>,
    ) -> Result<GameBatch, GameError> {
        if opponent_decks.is_empty() {
            return Err(GameError::Settings("デッキを 1 つ以上渡す"));
        }
        let threads = Threads::new(num_threads)?;
        for (index, deck) in opponent_decks.iter().enumerate() {
            self.cards
                .check_deck(&format!("{index} 番目の仮定したデッキ"), deck)?;
        }
        let games = threads.collect(count, |index| {
            let deck = index
                .checked_rem(opponent_decks.len())
                .and_then(|deck| opponent_decks.get(deck))
                .ok_or(GameError::Settings("デッキを 1 つ以上渡す"))?;
            self.build(deck, seed, index, chance)
        })?;
        Ok(GameBatch {
            games,
            viewer: self.hidden.me(),
            threads,
        })
    }

    fn build(
        &self,
        deck: &[CardId],
        seed: u64,
        index: usize,
        chance: ChanceMode,
    ) -> Result<Game, GameError> {
        let mut rng = GameRng::from_seed(determinize_seed(seed, as_u64(index)));
        catch(|| {
            let state = self.hidden.determinize(deck, &mut rng);
            let state = state.map_err(GameError::Determinize)?;
            Ok(Game::from_state(&self.cards, state, chance))
        })
        .unwrap_or_else(|message| Err(GameError::Engine(message)))
    }
}

/// まとめて進める、探索用の対戦。
#[derive(Debug, Clone)]
pub struct GameBatch {
    games: Vec<Game>,
    viewer: PlayerId,
    threads: Threads,
}

impl GameBatch {
    /// 対戦。
    #[must_use]
    pub fn games(&self) -> &[Game] {
        &self.games
    }

    /// 対戦ごとに、判断なら行動の番号、コインなら結果の番号で答え、次に止まる所まで進める。
    ///
    /// -1 の対戦と、終わっている対戦は進めない。engine の不具合は、その対戦の終わりにする。
    ///
    /// # Errors
    ///
    /// 数が違うとき、選べない番号があるとき。どちらも、どの対戦も進めない。
    pub fn step(&mut self, actions: &[i64]) -> Result<(), GameError> {
        if actions.len() != self.games.len() {
            return Err(GameError::WrongActionCount {
                actions: actions.len(),
                games: self.games.len(),
            });
        }
        for (index, (game, &action)) in self.games.iter().zip(actions).enumerate() {
            let len = num_options(game);
            let fits = usize::try_from(action).is_ok_and(|action| action < len);
            if action != STAY && len > 0 && !fits {
                return Err(GameError::InvalidAction {
                    slot: Some(index),
                    action,
                    len,
                });
            }
        }
        self.threads.update(&mut self.games, |index, game| {
            if let Some(&action) = actions.get(index).filter(|&&action| action != STAY) {
                advance(game, action);
            }
        });
        Ok(())
    }

    /// 対戦ごとに、無作為に選んで、終わるか、判断に `max_decisions` 回答えるまで進める。
    ///
    /// 行動も、これから出るコインと山札の切り方も、`seed` と対戦の番号だけで決める。同じ対戦の複製も
    /// 別々に進む。
    pub fn rollout(&mut self, seed: u64, max_decisions: Option<u32>) {
        self.threads.update(&mut self.games, |index, game| {
            let limit = max_decisions.map(|max| game.decisions().saturating_add(max));
            let goes_on = |game: &Game| {
                let at_limit = limit.is_some_and(|limit| game.decisions() >= limit);
                game.chance().is_some() || (game.player().is_some() && !at_limit)
            };
            if !goes_on(game) {
                return;
            }
            game.reseed(rollout_seed(seed, as_u64(index)));
            let mut chooser = RandomChooser::for_rollout(seed, as_u64(index));
            while goes_on(game) {
                // コインの結果は、どれも同じ確率で起きる。
                let Some(option) = chooser.choose(num_options(game)) else {
                    return;
                };
                advance(game, i64::try_from(option).unwrap_or(i64::MAX));
            }
        });
    }

    /// `indices` の対戦を、この順に複製した新しい一組。同じ番号を何度書いてもよい。
    ///
    /// `seed` が `None` なら、これから出るコインと山札の切り方まで同じ複製にする。あれば、`seed` と
    /// 新しい番号で決め直す。
    ///
    /// # Errors
    ///
    /// 対戦の無い番号があるとき。
    pub fn select(&self, indices: &[i64], seed: Option<u64>) -> Result<Self, GameError> {
        let games = self.threads.collect(indices.len(), |at| {
            let index = indices
                .get(at)
                .and_then(|&index| usize::try_from(index).ok());
            let game = index.and_then(|index| self.games.get(index));
            let game = game.ok_or(GameError::Settings("対戦の番号が範囲の外"))?;
            let mut game = game.clone();
            if let Some(seed) = seed {
                game.reseed(select_seed(seed, as_u64(at)));
            }
            Ok(game)
        })?;
        Ok(Self {
            games,
            viewer: self.viewer,
            threads: self.threads,
        })
    }

    /// 対戦ごとの観測と選べる行動の配列。`player` を省くと答えるプレイヤーで、いなければ、作ったときに
    /// 見ていたプレイヤー。
    ///
    /// # Errors
    ///
    /// engine の不具合で止まった対戦があるとき。
    pub fn encode(&self, player: Option<PlayerId>) -> Result<Vec<Encoding>, GameError> {
        self.threads.collect(self.games.len(), |index| {
            let mut encoding = Encoding::default();
            if let Some(game) = self.games.get(index) {
                let player = player.or_else(|| game.player()).unwrap_or(self.viewer);
                game.encode(player, &mut encoding)?;
            }
            Ok(encoding)
        })
    }

    /// 対戦ごとの、[`Game::action_keys`]。コインを待っている対戦では、結果の番号。
    ///
    /// # Errors
    ///
    /// [`Game::action_keys`] と同じとき。
    pub fn action_keys(&self) -> Result<Vec<Vec<i64>>, GameError> {
        self.threads.collect(self.games.len(), |index| {
            let Some(game) = self.games.get(index) else {
                return Ok(Vec::new());
            };
            if game.player().is_some() {
                return game.action_keys();
            }
            Ok((0..).take(num_options(game)).collect())
        })
    }
}

/// 進めない対戦に渡す番号。
const STAY: i64 = -1;

/// 選べる行動か、コインの結果の数。終わっていれば 0。
pub(crate) fn num_options(game: &Game) -> usize {
    game.chance()
        .map_or_else(|| game.num_actions(), |node| node.outcomes().len())
}

/// 確かめ終えた番号で進める。不具合は対戦の終わり方に残るので、ここでは返さない。
fn advance(game: &mut Game, option: i64) {
    let _ = if game.chance().is_some() {
        game.apply_chance(option)
    } else {
        game.step(option)
    };
}

/// 同時に使うスレッドの数の上限。`None` なら制限しない。
///
/// 探索では判断ごとに一組を作るので、一組ごとにスレッドを作らず、プロセスで 1 つの rayon のスレッドを
/// 使う。
#[derive(Debug, Clone, Copy)]
struct Threads(Option<usize>);

impl Threads {
    fn new(threads: Option<usize>) -> Result<Self, GameError> {
        if threads == Some(0) {
            return Err(GameError::Settings("num_threads は 1 以上にする"));
        }
        Ok(Self(threads))
    }

    /// `0..count` から作る。失敗したものがあれば、先頭のエラーを返す。
    fn collect<T: Send>(
        self,
        count: usize,
        make: impl Fn(usize) -> Result<T, GameError> + Sync,
    ) -> Result<Vec<T>, GameError> {
        let mut made: Vec<Option<Result<T, GameError>>> = (0..count).map(|_| None).collect();
        self.update(&mut made, |index, slot| *slot = Some(make(index)));
        made.into_iter().flatten().collect()
    }

    /// `items` を番号と一緒に `change` へ渡す。どのスレッドも、手が空くたびに次のまとまりを取る。対戦の
    /// 長さはまちまちなので、先に等分すると、短いものを受け持ったスレッドが遊ぶ。
    fn update<T: Send>(self, items: &mut [T], change: impl Fn(usize, &mut T) + Sync) {
        let workers = self.0.unwrap_or_else(rayon::current_num_threads);
        let workers = workers.min(items.len());
        if workers <= 1 {
            for (index, item) in items.iter_mut().enumerate() {
                change(index, item);
            }
            return;
        }
        // 小さいほど偏らず、大きいほど取り合いが減る。
        let size = items
            .len()
            .div_ceil(workers.saturating_mul(CHUNKS_PER_WORKER));
        let queue = Mutex::new((0..).step_by(size).zip(items.chunks_mut(size)));
        let work = |_| {
            loop {
                let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some((start, chunk)) = next else { return };
                for (index, item) in (start..).zip(chunk) {
                    change(index, item);
                }
            }
        };
        (0..workers).into_par_iter().with_max_len(1).for_each(work);
    }
}

/// スレッド 1 つが取るまとまりの数の目安。
const CHUNKS_PER_WORKER: usize = 16;

fn as_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::*;

    /// 割り切れない数でも、頼んだ数のスレッドがみな働き、それより多くは使わない。
    #[test]
    fn every_requested_thread_works_and_no_more() {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(8).build();
        pool.unwrap().install(|| {
            for (threads, count) in [(8, 8), (8, 9), (8, 100), (7, 72), (3, 10), (4, 3), (1, 5)] {
                let expected = threads.min(count);
                let [active, most] = [AtomicUsize::new(0), AtomicUsize::new(0)];
                let mut calls = vec![0; count];
                Threads(Some(threads)).update(&mut calls, |index, calls| {
                    *calls += index + 1;
                    let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(now, Ordering::SeqCst);
                    // 全員がそろうまで待つ。そろわなければ、待ち続けずに失敗させる。
                    let start = Instant::now();
                    while most.load(Ordering::SeqCst) < expected
                        && start.elapsed() < Duration::from_secs(10)
                    {
                        std::thread::yield_now();
                    }
                    active.fetch_sub(1, Ordering::SeqCst);
                });
                assert_eq!(
                    most.into_inner(),
                    expected,
                    "{threads} スレッド、{count} 個"
                );
                assert_eq!(calls, (1..=count).collect::<Vec<_>>());
            }
        });
    }
}
