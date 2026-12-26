//! たくさんの対戦を並列に進める。
//!
//! `n` 個の対戦の `i` 番目は、対戦の番号 `i`、`i + n`、`i + 2n`、… を順に行う。番号からシードと
//! デッキが決まり、対戦どうしは何も共有しないので、結果はスレッドの数によらない。

use std::mem;

use ptcg_engine::{CardId, Event, PlayerId};
use rayon::prelude::*;
use rayon::{ThreadPool, ThreadPoolBuilder};

use crate::encode::Encoding;
use crate::error::GameError;
use crate::game::{Cards, End, Game, GameSettings};
use crate::seed::{Matchup, RandomChooser};

/// 並列の環境の作り方。
#[derive(Debug, Clone)]
pub struct VecEnvSettings {
    /// 同時に進める対戦の数。
    pub num_envs: usize,
    /// 全体のシード。
    pub seed: u64,
    /// スレッドの数。`None` なら CPU の数。
    pub num_threads: Option<usize>,
    /// 対戦の設定。
    pub game: GameSettings,
    /// 終わった対戦の最後の状態を、[`FinishedGame::final_game`] に残すか。
    pub final_games: FinalGames,
    /// 判断のたびに、答えるプレイヤーの観測を数の配列にするか。
    pub encodings: Encodings,
}

/// 観測と選べる行動の配列を作るか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encodings {
    /// 作る。
    On,
    /// 作らない。
    Off,
}

/// 終わった対戦の最後の状態の扱い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalGames {
    /// 残す。
    Keep,
    /// 捨てる。
    Drop,
}

/// 並列の環境。
pub struct VecEnv {
    starter: Starter,
    slots: Vec<Slot>,
    final_games: FinalGames,
    /// 1 スレッドのときは作らず、呼んだスレッドで進める。
    pool: Option<ThreadPool>,
}

/// 進めている対戦 1 つ。
#[derive(Debug)]
pub struct Slot {
    game: Game,
    game_index: u64,
    decks: [usize; 2],
    chooser: RandomChooser,
    /// 今の判断の配列。[`Encodings::On`] のときだけ持つ。
    encoding: Option<Encoding>,
}

impl Slot {
    /// 今の対戦。
    #[must_use]
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// 対戦の番号。
    #[must_use]
    pub fn game_index(&self) -> u64 {
        self.game_index
    }

    /// プレイヤー 0 と 1 のデッキの番号。
    #[must_use]
    pub fn decks(&self) -> [usize; 2] {
        self.decks
    }

    /// 今の判断と、答えるプレイヤーの観測の配列。[`Encodings::Off`] なら `None`。
    #[must_use]
    pub fn encoding(&self) -> Option<&Encoding> {
        self.encoding.as_ref()
    }
}

/// 終わった対戦。
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedGame {
    /// 何番目の対戦の枠か。
    pub env: usize,
    /// 対戦の番号。
    pub game_index: u64,
    /// プレイヤー 0 と 1 のデッキの番号。
    pub decks: [usize; 2],
    /// 終わり方。
    pub end: End,
    /// 終わったときの番の数。
    pub turns: u32,
    /// 答えた判断の数。
    pub decisions: u32,
    /// 最後の状態。[`FinalGames::Keep`] のときだけ持つ。
    pub final_game: Option<Box<Game>>,
}

impl VecEnv {
    /// デッキを確かめ、すべての対戦を最初の判断まで進める。
    ///
    /// # Errors
    ///
    /// 対戦かデッキかスレッドの数が 0 のとき、デッキが検証を通らないとき、スレッドを作れないとき、
    /// 対戦を始められないとき。
    pub fn new(
        cards: Cards,
        decks: Vec<Vec<CardId>>,
        settings: &VecEnvSettings,
    ) -> Result<Self, GameError> {
        if settings.num_envs == 0 {
            return Err(GameError::Settings("num_envs は 1 以上にする"));
        }
        if settings.num_threads == Some(0) {
            return Err(GameError::Settings("num_threads は 1 以上にする"));
        }
        if decks.is_empty() {
            return Err(GameError::Settings("デッキを 1 つ以上渡す"));
        }
        for (index, deck) in decks.iter().enumerate() {
            cards.check_deck(&format!("{index} 番目のデッキ"), deck)?;
        }
        let pool = match settings.num_threads {
            Some(1) => None,
            threads => Some(
                ThreadPoolBuilder::new()
                    .num_threads(threads.unwrap_or(0))
                    .thread_name(|index| format!("ptcg-{index}"))
                    .build()
                    .map_err(|error| GameError::Threads(error.to_string()))?,
            ),
        };
        let starter = Starter {
            cards,
            decks,
            seed: settings.seed,
            game: settings.game,
            encodings: settings.encodings,
        };
        let slots = starter.start_all(settings.num_envs, pool.as_ref())?;
        Ok(Self {
            starter,
            slots,
            final_games: settings.final_games,
            pool,
        })
    }

    /// すべての対戦を、`seed` の最初の番号から始め直す。
    ///
    /// # Errors
    ///
    /// 対戦を始められないとき。前の対戦が残る。
    pub fn reset(&mut self, seed: u64) -> Result<(), GameError> {
        let before = mem::replace(&mut self.starter.seed, seed);
        match self.starter.start_all(self.slots.len(), self.pool.as_ref()) {
            Ok(slots) => {
                self.slots = slots;
                Ok(())
            }
            Err(error) => {
                self.starter.seed = before;
                Err(error)
            }
        }
    }

    /// 対戦ごとに 1 つの行動を行い、次の判断まで進める。終わった対戦は、次の番号で始め直す。
    ///
    /// 終わった対戦を、枠の順に返す。
    ///
    /// # Errors
    ///
    /// 行動の数が違うとき、選べない番号があるとき（どちらも、どの対戦も進めない）。
    /// 次の対戦を始められないとき。このときほかの対戦は進んでいるので、`reset` で始め直す。
    pub fn step(&mut self, actions: &[i64]) -> Result<Vec<FinishedGame>, GameError> {
        self.check_actions(actions)?;
        let starter = &self.starter;
        let final_games = self.final_games;
        let stride = as_index(self.slots.len());
        let step = |(env, (slot, &action)): (usize, (&mut Slot, &i64))| {
            let done = slot.step(action, starter, stride)?;
            slot.encode()?;
            Ok(done.and_then(|done| done.finish(env, final_games)))
        };
        let finished: Result<Vec<Option<FinishedGame>>, GameError> = match &self.pool {
            None => self
                .slots
                .iter_mut()
                .zip(actions)
                .enumerate()
                .map(step)
                .collect(),
            Some(pool) => {
                let slots = &mut self.slots;
                pool.install(|| {
                    slots
                        .par_iter_mut()
                        .zip(actions)
                        .enumerate()
                        .map(step)
                        .collect()
                })
            }
        };
        Ok(finished?.into_iter().flatten().collect())
    }

    fn check_actions(&self, actions: &[i64]) -> Result<(), GameError> {
        if actions.len() != self.slots.len() {
            return Err(GameError::WrongActionCount {
                actions: actions.len(),
                games: self.slots.len(),
            });
        }
        for (index, (slot, &action)) in self.slots.iter().zip(actions).enumerate() {
            let len = slot.game.num_actions();
            if usize::try_from(action).is_ok_and(|action| action < len) {
                continue;
            }
            return Err(GameError::InvalidAction {
                slot: Some(index),
                action,
                len,
            });
        }
        Ok(())
    }

    /// 対戦ごとに、選べる行動から無作為に 1 つを選ぶ。呼ぶたびに対戦ごとの乱数が進む。
    pub fn random_actions(&mut self) -> Vec<i64> {
        self.slots
            .iter_mut()
            .map(|slot| {
                let action = slot.chooser.choose(slot.game.num_actions());
                action.and_then(|a| i64::try_from(a).ok()).unwrap_or(0)
            })
            .collect()
    }

    /// 進めている対戦。
    #[must_use]
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// `env` 番目の対戦の [`Game::take_events`]。
    ///
    /// # Errors
    ///
    /// 記録していないとき、対戦の無い番号のとき。
    pub fn take_events(&mut self, env: usize, player: PlayerId) -> Result<Vec<Event>, GameError> {
        let slot = self.slots.get_mut(env);
        slot.ok_or(GameError::Settings("対戦の番号が範囲の外"))?
            .game
            .take_events(player)
    }
}

/// 新しい対戦を作るのに要るもの。
struct Starter {
    cards: Cards,
    decks: Vec<Vec<CardId>>,
    seed: u64,
    game: GameSettings,
    encodings: Encodings,
}

impl Starter {
    fn start_all(&self, count: usize, pool: Option<&ThreadPool>) -> Result<Vec<Slot>, GameError> {
        let start = |env| {
            let mut slot = self.start(as_index(env))?;
            slot.encode()?;
            Ok(slot)
        };
        match pool {
            None => (0..count).map(start).collect(),
            Some(pool) => pool.install(|| (0..count).into_par_iter().map(start).collect()),
        }
    }

    fn start(&self, game_index: u64) -> Result<Slot, GameError> {
        let no_deck = || GameError::Settings("デッキを 1 つ以上渡す");
        let matchup = Matchup::new(self.seed, game_index, self.decks.len()).ok_or_else(no_deck)?;
        let deck = |index: usize| self.decks.get(index).cloned().ok_or_else(no_deck);
        let [p0, p1] = matchup.decks;
        let game = Game::start(&self.cards, [deck(p0)?, deck(p1)?], matchup.seed, self.game)?;
        // 判断が 1 つも無いまま終わる対戦は、始め直しても終わらない。
        if let Some(end) = game.end() {
            return Err(GameError::Engine(format!(
                "{game_index} 番の対戦が判断の前に終わった: {end:?}"
            )));
        }
        Ok(Slot {
            game,
            game_index,
            decks: matchup.decks,
            chooser: RandomChooser::new(self.seed, game_index),
            encoding: match self.encodings {
                Encodings::On => Some(Encoding::default()),
                Encodings::Off => None,
            },
        })
    }
}

impl Slot {
    /// 確かめ終えた `action` を行う。終わったら、`stride` 先の番号の対戦に入れ替え、終わった方を返す。
    fn step(
        &mut self,
        action: i64,
        starter: &Starter,
        stride: u64,
    ) -> Result<Option<Slot>, GameError> {
        match self.game.step(action) {
            // engine の不具合も、終わり方の 1 つとして返す。
            Ok(()) | Err(GameError::Engine(_)) => {}
            Err(error) => return Err(error),
        }
        if self.game.end().is_none() {
            return Ok(None);
        }
        let mut next = starter.start(self.game_index.wrapping_add(stride))?;
        // 確保したメモリを、次の対戦で使い回す。
        mem::swap(&mut next.encoding, &mut self.encoding);
        Ok(Some(mem::replace(self, next)))
    }

    /// 今の判断の配列を作り直す。
    fn encode(&mut self) -> Result<(), GameError> {
        match (&mut self.encoding, self.game.player()) {
            (Some(encoding), Some(player)) => self.game.encode(player, encoding),
            (None, _) | (_, None) => Ok(()),
        }
    }

    /// 終わった対戦の記録。続いていれば `None`。
    fn finish(self, env: usize, final_games: FinalGames) -> Option<FinishedGame> {
        Some(FinishedGame {
            env,
            game_index: self.game_index,
            decks: self.decks,
            end: self.game.end()?,
            turns: self.game.turn(),
            decisions: self.game.decisions(),
            final_game: match final_games {
                FinalGames::Keep => Some(Box::new(self.game)),
                FinalGames::Drop => None,
            },
        })
    }
}

fn as_index(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use ptcg_engine::GameConfig;

    use super::*;
    use crate::testing;

    fn new_env(num_envs: usize, threads: usize, max_decisions: u32) -> VecEnv {
        let settings = VecEnvSettings {
            num_envs,
            seed: 7,
            num_threads: Some(threads),
            game: GameSettings::new(GameConfig {
                max_decisions: Some(max_decisions),
                ..GameConfig::default()
            })
            .unwrap(),
            final_games: FinalGames::Drop,
            encodings: Encodings::On,
        };
        VecEnv::new(testing::cards(), testing::decks().into(), &settings).unwrap()
    }

    fn run(env: &mut VecEnv, steps: usize) -> Vec<FinishedGame> {
        let mut finished = Vec::new();
        for _ in 0..steps {
            let actions = env.random_actions();
            finished.extend(env.step(&actions).unwrap());
        }
        finished
    }

    #[test]
    fn results_do_not_depend_on_the_thread_count() {
        let expected = run(&mut new_env(6, 1, 10_000), 400);
        assert!(expected.len() > 6, "始め直した対戦が終わっていない");
        for threads in [2, 5] {
            assert_eq!(run(&mut new_env(6, threads, 10_000), 400), expected);
        }
    }

    /// 対戦の結果は番号だけで決まり、同時に進める数にもよらない。
    #[test]
    fn a_game_depends_only_on_its_index() {
        let sorted = |mut games: Vec<FinishedGame>| {
            games.iter_mut().for_each(|game| game.env = 0);
            games.sort_by_key(|game| game.game_index);
            games.truncate(4);
            games
        };
        let one_by_one = sorted(run(&mut new_env(1, 1, 60), 240));
        let together = sorted(run(&mut new_env(2, 1, 60), 120));
        let indices: Vec<u64> = one_by_one.iter().map(|game| game.game_index).collect();
        assert_eq!(indices, [0, 1, 2, 3]);
        assert_eq!(one_by_one, together);
    }

    #[test]
    fn a_bad_action_steps_no_game() {
        let mut env = new_env(3, 2, 10_000);
        let saves = |env: &VecEnv| -> Vec<_> {
            env.slots()
                .iter()
                .map(|s| s.game().save().unwrap())
                .collect()
        };
        let before = saves(&env);
        assert!(matches!(
            env.step(&[0, 0, 99]),
            Err(GameError::InvalidAction { slot: Some(2), .. })
        ));
        assert!(matches!(
            env.step(&[0, 0]),
            Err(GameError::WrongActionCount { .. })
        ));
        assert_eq!(saves(&env), before);
    }

    /// 1 つの対戦で engine が panic しても、ほかの対戦は進み、その枠は次の対戦を始める。
    #[test]
    fn an_engine_fault_ends_only_its_own_game() {
        for threads in [1, 3] {
            let mut env = new_env(3, threads, 10_000);
            env.slots[1].game.panics = true;
            let finished = env.step(&[0, 0, 0]).unwrap();
            assert_eq!(finished.len(), 1);
            assert_eq!((finished[0].env, finished[0].game_index), (1, 1));
            assert!(matches!(&finished[0].end, End::Error(_)));
            let decisions: Vec<u32> = env.slots.iter().map(|s| s.game.decisions()).collect();
            assert_eq!(decisions, [1, 0, 1]);
            assert_eq!(env.slots[1].game_index, 4);
            env.step(&[0, 0, 0]).unwrap();
        }
    }

    #[test]
    fn final_games_are_kept_only_on_request() {
        let mut env = new_env(2, 1, 3);
        assert!(
            run(&mut env, 3)
                .iter()
                .all(|game| game.final_game.is_none())
        );
        env.reset(7).unwrap();
        env.final_games = FinalGames::Keep;
        let finished = run(&mut env, 3);
        assert_eq!(finished.len(), 2);
        for game in finished {
            let last = game.final_game.unwrap();
            assert_eq!((last.end(), last.decisions()), (Some(game.end), 3));
        }
    }

    #[test]
    fn reset_repeats_the_same_games() {
        let mut env = new_env(3, 1, 50);
        let first = run(&mut env, 120);
        env.reset(7).unwrap();
        assert_eq!(run(&mut env, 120), first);
        env.reset(8).unwrap();
        assert_ne!(run(&mut env, 120), first);
    }
}
