//! `ptcg-cli random`：選べる行動から無作為に選ぶ対戦を、指定した回数とシードで回す。
//!
//! テストでは思いつかない場面の panic と不変条件の違反を見つけるため（docs/design.md 9 章）。
//! 各対戦のシードは全体のシードと対戦の番号から決まるので、同じ引数なら同じ結果になり、
//! 失敗した対戦は `--start 番号 --games 1` で 1 つだけ再現できる。

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use ptcg_api::{GameSetup, Replay, ReplayStep};
use ptcg_cards::CardDb;
use ptcg_engine::{
    AbortReason, EventRecording, GameConfig, GameState, InvariantViolation, NewGameError, Outcome,
    PlayerId, StepResult,
};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;

use crate::deck::Decks;
use crate::pick::pick;

/// リリースビルドでも不変条件を確かめるか。デバッグビルドでは engine が毎回確かめる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    /// engine に任せる（デバッグビルドだけ）。
    Engine,
    /// `step` のたびに `check_invariants` を呼ぶ。`apply` で打ち切ったかは続く `step` で
    /// 分かるので、`apply` の結果もそのあとに確かめる。
    EveryStep,
}

/// 回し方。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settings {
    /// 全体のシード。
    pub(crate) seed: u64,
    /// 最初の対戦の番号。
    pub(crate) start: u64,
    /// 対戦の数。
    pub(crate) games: u64,
    /// 1 対戦の判断の数の上限。engine の設定に渡し、超えたら止まらない不具合として扱う。
    pub(crate) max_decisions: u32,
    /// 不変条件の確かめ方。
    pub(crate) check: Check,
    /// 出来事の列を作るか。
    pub(crate) events: EventRecording,
}

impl Settings {
    fn indexes(self) -> Range<u64> {
        self.start..self.start.saturating_add(self.games)
    }
}

/// 1 対戦の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameRecord {
    /// 対戦の番号。
    pub(crate) index: u64,
    /// どう終わったか。
    pub(crate) end: GameEnd,
    /// 終わったときの番の数。準備の途中なら 0。
    pub(crate) turns: u32,
    /// 答えた判断の数。
    pub(crate) decisions: u32,
    /// デッキのファイルから選んだときの、P0 と P1 のデッキの番号。
    pub(crate) decks: Option<[usize; 2]>,
}

/// 対戦の終わり方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GameEnd {
    /// 勝った。
    Win(PlayerId),
    /// 引き分け。
    Draw,
    /// ルールの不具合を示す終わり方。
    Failed(Failure),
}

/// ルールの不具合を示す終わり方。どれも `random` を失敗で終える。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// engine が打ち切った。判断の数が上限に達したときも、ここに来る。
    Aborted(AbortReason),
    /// `--check` で見つけた不変条件の違反。
    Invariant(Vec<InvariantViolation>),
    /// panic した。デバッグビルドの不変条件の違反もここに来る。
    Panic(String),
    /// 組んだデッキで対戦を始められなかった。
    NewGame(NewGameError),
    /// engine が出した選択肢を拒んだ。
    Rejected(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Aborted(reason) => write!(f, "打ち切り {reason:?}"),
            Failure::Invariant(violations) => write!(f, "不変条件の違反 {violations:?}"),
            Failure::Panic(message) => write!(f, "panic {message}"),
            Failure::NewGame(error) => write!(f, "対戦を始められない {error}"),
            Failure::Rejected(error) => write!(f, "選択肢を拒まれた {error}"),
        }
    }
}

/// 全体の結果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Summary {
    /// プレイヤーごとの勝ちの数。
    pub(crate) wins: [u64; 2],
    /// 引き分けの数。
    pub(crate) draws: u64,
    /// 失敗した対戦。
    pub(crate) failures: Vec<GameRecord>,
    /// 番の数の合計。
    pub(crate) turns: u64,
    /// 判断の数の合計。
    pub(crate) decisions: u64,
    /// 全対戦の結果から求めた値。OS や版をまたいで結果が同じかを、一目で比べるため。
    pub(crate) digest: u64,
    /// デッキの組み合わせごとの結果。鍵は番号の小さいデッキが先。
    pub(crate) pairings: BTreeMap<(usize, usize), Pairing>,
}

/// デッキの組み合わせ 1 つの結果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Pairing {
    /// 対戦の数。
    pub(crate) games: u64,
    /// 鍵の先のデッキと後のデッキの勝ちの数。同じデッキどうしでは先にだけ数える。
    pub(crate) wins: [u64; 2],
    /// 引き分けの数。
    pub(crate) draws: u64,
    /// 失敗した対戦の数。
    pub(crate) failures: u64,
}

impl Pairing {
    fn add(&mut self, key: (usize, usize), [p0, p1]: [usize; 2], end: &GameEnd) {
        self.games = self.games.saturating_add(1);
        let counter = match end {
            GameEnd::Win(player) => {
                let deck = match player {
                    PlayerId::P0 => p0,
                    PlayerId::P1 => p1,
                };
                let [first, second] = &mut self.wins;
                if deck == key.0 { first } else { second }
            }
            GameEnd::Draw => &mut self.draws,
            GameEnd::Failed(_) => &mut self.failures,
        };
        *counter = counter.saturating_add(1);
    }
}

impl Summary {
    /// 対戦の数。
    pub(crate) fn games(&self) -> u64 {
        let failures = u64::try_from(self.failures.len()).unwrap_or(u64::MAX);
        self.wins[0]
            .saturating_add(self.wins[1])
            .saturating_add(self.draws)
            .saturating_add(failures)
    }

    fn add(&mut self, record: GameRecord) {
        self.turns = self.turns.saturating_add(u64::from(record.turns));
        self.decisions = self.decisions.saturating_add(u64::from(record.decisions));
        self.digest = fnv1a(self.digest, &record.digest_bytes());
        if let Some(decks) = record.decks {
            let key = (decks[0].min(decks[1]), decks[0].max(decks[1]));
            self.pairings
                .entry(key)
                .or_default()
                .add(key, decks, &record.end);
        }
        match record.end {
            GameEnd::Win(PlayerId::P0) => self.wins[0] = self.wins[0].saturating_add(1),
            GameEnd::Win(PlayerId::P1) => self.wins[1] = self.wins[1].saturating_add(1),
            GameEnd::Draw => self.draws = self.draws.saturating_add(1),
            GameEnd::Failed(_) => self.failures.push(record),
        }
    }
}

impl GameRecord {
    fn digest_bytes(&self) -> [u8; 17] {
        let end = match self.end {
            GameEnd::Win(PlayerId::P0) => 0,
            GameEnd::Win(PlayerId::P1) => 1,
            GameEnd::Draw => 2,
            GameEnd::Failed(_) => 3,
        };
        let mut bytes = [0; 17];
        let parts = self
            .index
            .to_le_bytes()
            .into_iter()
            .chain([end])
            .chain(self.turns.to_le_bytes())
            .chain(self.decisions.to_le_bytes());
        for (byte, part) in bytes.iter_mut().zip(parts) {
            *byte = part;
        }
        bytes
    }
}

/// FNV-1a。標準の `Hash` は版で結果が変わりうるので、要約には使わない。
fn fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    if hash == 0 {
        hash = 0xcbf2_9ce4_8422_2325;
    }
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// 乱数の使い道。同じ対戦の番号でも、使い道ごとに別の列にする。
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

/// `settings` のとおりに対戦を回す。
pub(crate) fn run(db: &Arc<CardDb>, decks: &Decks<'_>, settings: Settings) -> Summary {
    let mut summary = Summary::default();
    for index in settings.indexes() {
        summary.add(play(db, decks, settings, index, &mut Progress::default()));
    }
    summary
}

/// [`run`] と同じで、対戦ごとの記録を `save` に渡す。失敗した対戦も、進めた所までを残す。
pub(crate) fn run_with_replays(
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    settings: Settings,
    mut save: impl FnMut(&Replay) -> anyhow::Result<()>,
) -> anyhow::Result<Summary> {
    let mut summary = Summary::default();
    for index in settings.indexes() {
        let mut progress = Progress::default();
        let record = play(db, decks, settings, index, &mut progress);
        save(&replay(db, decks, settings, &record, progress)?)?;
        summary.add(record);
    }
    Ok(summary)
}

fn replay(
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    settings: Settings,
    record: &GameRecord,
    progress: Progress,
) -> anyhow::Result<Replay> {
    let (setup, _) = setup(decks, settings, record.index);
    match (&record.end, &progress.state) {
        (GameEnd::Win(_) | GameEnd::Draw, Some(state)) => {
            let catalog: Arc<CardDb> = Arc::clone(db);
            Ok(Replay::of_state(
                catalog,
                state,
                setup.seed,
                progress.steps,
            )?)
        }
        // 途中で壊れた状態は、確かめながら記録できない。
        (GameEnd::Win(_) | GameEnd::Draw, None) | (GameEnd::Failed(_), _) => {
            Ok(Replay::new(&**db, setup, progress.steps))
        }
    }
}

/// 1 対戦を回す。panic も結果として返し、どの対戦で起きたかを報告できるようにする。
fn play(
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    settings: Settings,
    index: u64,
    progress: &mut Progress,
) -> GameRecord {
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        play_to_end(db, decks, settings, index, progress)
    }));
    let end = result.unwrap_or_else(|payload| {
        let message = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(ToString::to_string))
            .unwrap_or_default();
        GameEnd::Failed(Failure::Panic(message))
    });
    GameRecord {
        index,
        end,
        turns: progress.turns,
        decisions: progress.decisions,
        decks: progress.decks,
    }
}

/// panic しても、そこまでの進み具合を報告に残す。
#[derive(Default)]
struct Progress {
    turns: u32,
    decisions: u32,
    decks: Option<[usize; 2]>,
    /// 行ったこと。
    steps: Vec<ReplayStep>,
    /// 最後の状態。
    state: Option<GameState>,
}

/// 始めたばかりの対戦。
pub(crate) struct StartedGame {
    pub(crate) state: GameState,
    /// 行動を選ぶための乱数。
    pub(crate) rng: ChaCha8Rng,
    /// デッキのファイルから選んだときの、P0 と P1 のデッキの番号。
    decks: Option<[usize; 2]>,
}

/// `index` 番の対戦の始め方と、デッキの番号。全体のシードと番号だけで決まる。
fn setup(decks: &Decks<'_>, settings: Settings, index: u64) -> (GameSetup, Option<[usize; 2]>) {
    let mut deck_rng = ChaCha8Rng::from_seed(derive_seed(settings.seed, index, Purpose::Decks));
    let (p0, p0_cards) = decks.build(&mut deck_rng);
    let (p1, p1_cards) = decks.build(&mut deck_rng);
    let config = GameConfig {
        max_decisions: Some(settings.max_decisions),
        ..GameConfig::default()
    };
    let seed = derive_seed(settings.seed, index, Purpose::Game);
    let setup = GameSetup::new([p0_cards, p1_cards], seed).with_config(config);
    (setup, p0.zip(p1).map(|(p0, p1)| [p0, p1]))
}

/// `index` 番の対戦を始める。
///
/// # Errors
///
/// 組んだデッキで対戦を始められないとき。
pub(crate) fn start(
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    settings: Settings,
    index: u64,
) -> Result<StartedGame, NewGameError> {
    let (setup, decks) = setup(decks, settings, index);
    let catalog: Arc<CardDb> = Arc::clone(db);
    let mut state = GameState::new(catalog, setup.decks, setup.seed)?.with_config(setup.config);
    state.set_event_recording(settings.events);
    Ok(StartedGame {
        state,
        rng: ChaCha8Rng::from_seed(derive_seed(settings.seed, index, Purpose::Choices)),
        decks,
    })
}

fn play_to_end(
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    settings: Settings,
    index: u64,
    progress: &mut Progress,
) -> GameEnd {
    let StartedGame {
        state,
        mut rng,
        decks,
    } = match start(db, decks, settings, index) {
        Ok(started) => started,
        Err(error) => return GameEnd::Failed(Failure::NewGame(error)),
    };
    progress.decks = decks;
    let state = progress.state.insert(state);
    loop {
        let result = state.step();
        progress.turns = state.turn().map_or(0, |turn| turn.number());
        // 打ち切ったあとは状態が途中で止まっていることがあるので確かめない（engine と同じ）。
        if !matches!(result, StepResult::Finished(Outcome::Aborted(_)))
            && let Some(failure) = check(state, settings.check)
        {
            return GameEnd::Failed(failure);
        }
        let decision = match result {
            StepResult::Decision(decision) => decision,
            StepResult::Finished(Outcome::Win(player)) => return GameEnd::Win(player),
            StepResult::Finished(Outcome::Draw) => return GameEnd::Draw,
            StepResult::Finished(Outcome::Aborted(reason)) => {
                return GameEnd::Failed(Failure::Aborted(reason));
            }
            // 偶然を外から与えるモードは使っていないので、来たら不具合。
            StepResult::Chance(node) => {
                return GameEnd::Failed(Failure::Rejected(format!("偶然の分岐が来た {node:?}")));
            }
        };
        let Some(&choice) = pick(&mut rng, decision.choices()) else {
            return GameEnd::Failed(Failure::Rejected("選択肢が空".to_owned()));
        };
        // 不具合を起こした手も記録に残るよう、行う前に足す。
        progress.steps.push(ReplayStep::Choice(choice));
        if let Err(error) = state.apply(choice) {
            return GameEnd::Failed(Failure::Rejected(error.to_string()));
        }
        progress.decisions = progress.decisions.saturating_add(1);
    }
}

fn check(state: &GameState, check: Check) -> Option<Failure> {
    match check {
        Check::Engine => None,
        Check::EveryStep => state.check_invariants().err().map(Failure::Invariant),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::DeckPool;
    use crate::deck::tests::sample_deck;
    use crate::sample;

    fn settings(seed: u64, games: u64) -> Settings {
        Settings {
            seed,
            start: 0,
            games,
            max_decisions: 10_000,
            check: Check::EveryStep,
            events: EventRecording::On,
        }
    }

    fn run_sample(settings: Settings) -> Summary {
        let db = Arc::new(sample::card_db().unwrap());
        let decks = Decks::Random(DeckPool::new(&db).unwrap());
        run(&db, &decks, settings)
    }

    /// デバッグビルドでは engine が step と apply のたびに不変条件を確かめ、破れば panic する。
    #[test]
    fn hundreds_of_random_games_finish_without_failure() {
        let summary = run_sample(settings(1, 300));
        assert_eq!(summary.games(), 300);
        assert!(summary.failures.is_empty(), "{:?}", summary.failures);
        assert!(summary.wins[0] > 0 && summary.wins[1] > 0);
        assert!(summary.turns > 0);
    }

    #[test]
    fn games_with_deck_files_finish_without_failure() {
        let db = Arc::new(sample::card_db().unwrap());
        let files = vec![
            sample_deck("fire.txt", &[(1, 4), (3, 3), (4, 2), (101, 51)]),
            sample_deck("water.txt", &[(5, 4), (6, 4), (7, 4), (102, 48)]),
        ];
        for file in &files {
            assert_eq!(db.check_deck(&file.cards), Ok(()));
        }
        let summary = run(&db, &Decks::Files(files), settings(5, 100));
        assert_eq!(summary.games(), 100);
        assert!(summary.failures.is_empty(), "{:?}", summary.failures);
        // 2 つのファイルから、同じデッキどうしを含む 3 つの組み合わせができる。
        let keys: Vec<_> = summary.pairings.keys().copied().collect();
        assert_eq!(keys, [(0, 0), (0, 1), (1, 1)]);
        let games: u64 = summary.pairings.values().map(|pairing| pairing.games).sum();
        assert_eq!(games, 100);
        for pairing in summary.pairings.values() {
            let wins = pairing.wins[0] + pairing.wins[1];
            assert_eq!(wins + pairing.draws + pairing.failures, pairing.games);
        }
    }

    #[test]
    fn pairings_count_wins_by_deck_not_by_player() {
        let mut summary = Summary::default();
        let games = [
            ([1, 0], GameEnd::Win(PlayerId::P0)),
            ([0, 1], GameEnd::Win(PlayerId::P0)),
            ([0, 1], GameEnd::Draw),
            ([2, 2], GameEnd::Win(PlayerId::P1)),
            ([2, 2], GameEnd::Failed(Failure::Panic(String::new()))),
        ];
        for (index, (decks, end)) in (0..).zip(games) {
            summary.add(GameRecord {
                index,
                end,
                turns: 1,
                decisions: 1,
                decks: Some(decks),
            });
        }
        let one_against_zero = Pairing {
            games: 3,
            wins: [1, 1],
            draws: 1,
            failures: 0,
        };
        let mirror = Pairing {
            games: 2,
            wins: [1, 0],
            draws: 0,
            failures: 1,
        };
        assert_eq!(
            summary.pairings,
            BTreeMap::from([((0, 1), one_against_zero), ((2, 2), mirror)])
        );
    }

    #[test]
    fn same_seed_gives_same_result() {
        let a = run_sample(settings(42, 30));
        let b = run_sample(settings(42, 30));
        assert_eq!(a, b);
        let c = run_sample(settings(43, 30));
        assert_ne!(a.digest, c.digest);
    }

    #[test]
    fn event_recording_does_not_change_the_result() {
        let on = run_sample(settings(42, 30));
        let off = run_sample(Settings {
            events: EventRecording::Off,
            ..settings(42, 30)
        });
        assert_eq!(on, off);
    }

    /// 記録しても結果は変わらず、記録から同じ対戦になる。打ち切った対戦は、確かめる値の無い記録が残る。
    #[test]
    fn every_game_leaves_a_replay() {
        let db = Arc::new(sample::card_db().unwrap());
        let decks = Decks::Random(DeckPool::new(&db).unwrap());
        for max_decisions in [10_000, 60] {
            let settings = Settings {
                max_decisions,
                ..settings(4, 20)
            };
            let mut replays = Vec::new();
            let save = |replay: &Replay| {
                replays.push(replay.clone());
                Ok(())
            };
            let summary = run_with_replays(&db, &decks, settings, save).unwrap();
            assert_eq!(summary, run(&db, &decks, settings));
            assert_eq!(replays.len(), 20);
            let steps: usize = replays.iter().map(|replay| replay.steps.len()).sum();
            assert_eq!(steps as u64, summary.decisions);
            let checked = replays.iter().filter(|replay| replay.end.is_some());
            assert_eq!(checked.count(), 20 - summary.failures.len());
            for replay in &replays {
                let catalog: Arc<CardDb> = Arc::clone(&db);
                assert_eq!(replay.play(catalog).unwrap().mismatch, None);
            }
        }
    }

    #[test]
    fn a_game_can_be_rerun_alone_by_its_index() {
        let db = Arc::new(sample::card_db().unwrap());
        let decks = Decks::Random(DeckPool::new(&db).unwrap());
        let all: Vec<GameRecord> = (0..5)
            .map(|i| play(&db, &decks, settings(9, 5), i, &mut Progress::default()))
            .collect();
        let alone = run(
            &db,
            &decks,
            Settings {
                start: 3,
                games: 1,
                ..settings(9, 1)
            },
        );
        let mut expected = Summary::default();
        expected.add(all[3].clone());
        assert_eq!(alone, expected);
    }

    #[test]
    fn decision_limit_is_a_failure() {
        let summary = run_sample(Settings {
            max_decisions: 3,
            ..settings(1, 2)
        });
        assert_eq!(summary.failures.len(), 2);
        for record in &summary.failures {
            assert_eq!(
                record.end,
                GameEnd::Failed(Failure::Aborted(AbortReason::DecisionLimit))
            );
            assert_eq!(record.decisions, 3);
        }
    }

    #[test]
    fn games_counts_every_end() {
        let mut summary = Summary::default();
        for (index, end) in [
            GameEnd::Win(PlayerId::P0),
            GameEnd::Win(PlayerId::P1),
            GameEnd::Draw,
            GameEnd::Failed(Failure::Aborted(AbortReason::DecisionLimit)),
        ]
        .into_iter()
        .enumerate()
        {
            summary.add(GameRecord {
                index: index as u64,
                end,
                turns: 10,
                decisions: 20,
                decks: None,
            });
        }
        assert_eq!(summary.games(), 4);
        assert_eq!((summary.wins, summary.draws), ([1, 1], 1));
        assert_eq!((summary.turns, summary.decisions), (40, 80));
    }
}
