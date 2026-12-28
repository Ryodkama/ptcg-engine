//! 1 つの対戦。engine の状態に、今の判断と結果を合わせて持つ。
//!
//! 状態そのものは外に見せない。外に出すのは、プレイヤーごとの観測、答えるプレイヤーに見せてよい
//! 判断、両者に公開の数だけにする。

use std::fmt;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use ptcg_api::{GameSetup, ReplayError, ReplayStep};
use ptcg_cards::{CardDb, CardDbError};
use ptcg_engine::{
    AbortReason, CardId, ChanceMode, ChanceNode, ChoiceError, Event, EventRecording, GameConfig,
    GameState, Observation, Outcome, PendingDecision, PlayerId, StepResult,
};

use crate::deck::deck_problems;
use crate::encode::Encoding;
use crate::error::{GameError, deck_owner};
use crate::hash::Fnv1a;
use crate::replay::{Replay, replaying};
use crate::saved::{self, Saved, save_error};
use crate::search::InformationSet;
use crate::view::DecisionView;

/// 読み込んだカードの定義。複製は軽い（共有する）。
#[derive(Clone)]
pub struct Cards {
    db: Arc<CardDb>,
    /// 定義の JSON から求めた値。保存した対戦を、違う定義で読まないようにする。
    fingerprint: u64,
}

impl fmt::Debug for Cards {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cards({} 枚)", self.db.cards().len())
    }
}

/// 定義の JSON が同じなら等しい。
impl PartialEq for Cards {
    fn eq(&self, other: &Self) -> bool {
        self.fingerprint == other.fingerprint
    }
}

impl Cards {
    /// carddata が書いた JSON から作る。
    ///
    /// # Errors
    ///
    /// [`CardDb::from_json`] と同じとき。
    pub fn from_json(json: &str) -> Result<Self, CardDbError> {
        Ok(Self {
            db: Arc::new(CardDb::from_json(json)?),
            fingerprint: Fnv1a::of(json.as_bytes()).finish(),
        })
    }

    /// カードの定義。
    #[must_use]
    pub fn db(&self) -> &CardDb {
        &self.db
    }

    pub(crate) fn shared_db(&self) -> Arc<CardDb> {
        Arc::clone(&self.db)
    }

    pub(crate) fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    /// `deck` を対戦に使えるかを確かめる。`name` はエラーに書くデッキの呼び方。
    pub(crate) fn check_deck(&self, name: &str, deck: &[CardId]) -> Result<(), GameError> {
        let problems = deck_problems(&self.db, deck);
        if problems.is_empty() {
            return Ok(());
        }
        Err(GameError::Deck {
            deck: name.to_owned(),
            problems,
        })
    }
}

/// 確かめ終えた対戦の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameSettings {
    config: GameConfig,
    events: EventRecording,
}

impl GameSettings {
    /// `config` を確かめる。
    ///
    /// # Errors
    ///
    /// 判断の数の上限が 0 のとき。1 つも答えられず、対戦が始まらない。
    pub fn new(config: GameConfig) -> Result<Self, GameError> {
        if config.max_decisions == Some(0) {
            return Err(GameError::Settings("max_decisions は 1 以上にする"));
        }
        Ok(Self {
            config,
            events: EventRecording::Off,
        })
    }

    /// 出来事を記録するかを変える。始めは記録しない。
    #[must_use]
    pub fn with_events(self, events: EventRecording) -> Self {
        Self { events, ..self }
    }
}

/// 対戦の終わり方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// 勝った。
    Win(PlayerId),
    /// 引き分け。
    Draw,
    /// 判断か処理の数の上限で打ち切った。理由を持つ。
    Aborted(String),
    /// engine の不具合で続けられない。理由を持つ。
    Error(String),
}

impl End {
    /// プレイヤー 0 と 1 の報酬。勝ちは 1、負けは -1、ほかは 0。
    #[must_use]
    pub fn rewards(&self) -> [f32; 2] {
        match self {
            End::Win(PlayerId::P0) => [1.0, -1.0],
            End::Win(PlayerId::P1) => [-1.0, 1.0],
            End::Draw | End::Aborted(_) | End::Error(_) => [0.0, 0.0],
        }
    }
}

impl From<Outcome> for End {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Win(player) => End::Win(player),
            Outcome::Draw => End::Draw,
            Outcome::Aborted(reason) => match reason {
                AbortReason::DecisionLimit | AbortReason::SpinLimit => {
                    End::Aborted(format!("{reason:?}"))
                }
                AbortReason::NoFrame | AbortReason::NoChoices | AbortReason::Internal(_) => {
                    End::Error(format!("{reason:?}"))
                }
            },
        }
    }
}

/// 対戦の進み具合。
#[derive(Debug, Clone, PartialEq)]
enum Status {
    Waiting(PendingDecision),
    /// コインの結果が外から与えられるのを待っている。
    Chance(ChanceNode),
    Finished(End),
    /// panic した。状態が途中で止まっているので、もう読まない。
    Broken(String),
}

/// 始めのシードと、進めたこと。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Log {
    seed: [u8; 32],
    steps: Vec<ReplayStep>,
}

/// 1 つの対戦。
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    cards: Cards,
    state: GameState,
    status: Status,
    /// プレイヤー 0 と 1 がまだ受け取っていない出来事。記録するときだけ持つ。
    unread: Option<Box<[Vec<Event>; 2]>>,
    /// 記録のもと。始めから 1 つずつ進める対戦だけが持つ。
    log: Option<Log>,
    /// 次の `step` で panic させる。engine の不具合の扱いを確かめるため。
    #[cfg(test)]
    pub(crate) panics: bool,
}

impl Game {
    /// デッキを確かめて対戦を始め、最初の判断まで進める。
    ///
    /// # Errors
    ///
    /// デッキが検証を通らないとき、engine が対戦を始められないとき。
    pub fn new(
        cards: &Cards,
        decks: [Vec<CardId>; 2],
        seed: [u8; 32],
        settings: GameSettings,
    ) -> Result<Self, GameError> {
        for (player, deck) in PlayerId::ALL.into_iter().zip(&decks) {
            cards.check_deck(deck_owner(player), deck)?;
        }
        let mut game = Self::start(cards, decks, seed, settings)?;
        let steps = Vec::new();
        game.log = Some(Log { seed, steps });
        Ok(game)
    }

    /// 検証を済ませたデッキで対戦を始める。たくさんの対戦を速く回すときのもので、記録を残さない。
    pub(crate) fn start(
        cards: &Cards,
        decks: [Vec<CardId>; 2],
        seed: [u8; 32],
        settings: GameSettings,
    ) -> Result<Self, GameError> {
        catch(|| {
            let catalog: Arc<CardDb> = Arc::clone(&cards.db);
            let state = GameState::new(catalog, decks, seed)
                .map_err(GameError::NewGame)?
                .with_config(settings.config);
            Ok(Self::advance(cards.clone(), state, settings.events))
        })
        .unwrap_or_else(|message| Err(GameError::Engine(message)))
    }

    /// 同じカードの定義と設定で、新しい対戦を始める。`decks` を省くと、今のデッキを使う。
    ///
    /// # Errors
    ///
    /// [`Game::new`] と同じとき。
    pub fn restart(
        &self,
        decks: Option<[Vec<CardId>; 2]>,
        seed: [u8; 32],
    ) -> Result<Self, GameError> {
        let settings = GameSettings {
            config: self.state.config(),
            events: match self.unread {
                Some(_) => EventRecording::On,
                None => EventRecording::Off,
            },
        };
        let decks = decks.unwrap_or_else(|| PlayerId::ALL.map(|player| self.deck(player)));
        Self::new(&self.cards, decks, seed, settings)
    }

    /// `player` が対戦を始めたときのデッキ。カードの置き場は、デッキの順のまま変わらない。
    fn deck(&self, player: PlayerId) -> Vec<CardId> {
        let cards = self.state.cards().iter();
        cards
            .filter(|card| card.owner() == player)
            .map(|card| card.id())
            .collect()
    }

    /// 始めたか読み込んだ状態を、最初の判断まで進める。
    fn advance(cards: Cards, mut state: GameState, events: EventRecording) -> Self {
        // 記録しないときは取り出さないので、ためるとメモリが増え続ける。
        state.set_event_recording(events);
        let status = status(state.step());
        let mut game = Self {
            cards,
            state,
            status,
            unread: None,
            log: None,
            #[cfg(test)]
            panics: false,
        };
        if events == EventRecording::On {
            game.unread = Some(Box::default());
            game.collect_events();
        }
        game
    }

    /// 出来事を、これから記録するか、やめる。やめると、まだ受け取っていないものは捨てる。
    pub fn set_event_recording(&mut self, events: EventRecording) {
        self.state.set_event_recording(events);
        match events {
            EventRecording::On => {
                self.unread.get_or_insert_default();
            }
            EventRecording::Off => self.unread = None,
        }
    }

    /// `player` に見える出来事のうち、前に受け取ったあとのもの。起きた順。見えないカードは伏せる。
    ///
    /// # Errors
    ///
    /// 記録していないとき。
    pub fn take_events(&mut self, player: PlayerId) -> Result<Vec<Event>, GameError> {
        let [p0, p1] = self.unread.as_deref_mut().ok_or(GameError::Settings(
            "出来事を記録していない（record_events）",
        ))?;
        Ok(mem::take(match player {
            PlayerId::P0 => p0,
            PlayerId::P1 => p1,
        }))
    }

    /// 状態にたまった出来事を、プレイヤーごとの見え方にして移す。
    fn collect_events(&mut self) {
        let Some(unread) = self.unread.as_deref_mut() else {
            return;
        };
        let events = self.state.take_events();
        for (player, unread) in PlayerId::ALL.into_iter().zip(unread) {
            unread.extend(events.view(player));
        }
    }

    /// 今の判断に、選べる行動の番号で答え、次の判断か対戦の終わりまで進める。
    ///
    /// # Errors
    ///
    /// 対戦が終わっているとき、番号が選べる行動に無いとき（どちらも状態は変わらない）。
    /// engine の不具合で続けられなくなったときは、対戦を終わりにしてからエラーを返す。
    pub fn step(&mut self, action: i64) -> Result<(), GameError> {
        let choice = pick(self.waiting()?.choices(), action)?;
        self.answer(ReplayStep::Choice(choice), |state| state.apply(choice))
    }

    /// コインの結果を [`Game::chance`] の番号で与え、次の判断か、次のコインか、対戦の終わりまで進める。
    ///
    /// # Errors
    ///
    /// コインの結果を待っていないとき、番号が無いとき（どちらも状態は変わらない）。
    /// engine の不具合については [`Game::step`] と同じ。
    pub fn apply_chance(&mut self, outcome: i64) -> Result<(), GameError> {
        let node = match &self.status {
            Status::Chance(node) => node,
            Status::Waiting(_) => return Err(GameError::NoChance),
            Status::Finished(_) | Status::Broken(_) => return Err(GameError::Finished),
        };
        let outcome = pick(node.outcomes(), outcome)?;
        let step = ReplayStep::Chance(outcome);
        self.answer(step, |state| state.apply_chance(outcome))
    }

    /// 確かめ終えた答え `apply` を行い、次に止まる所まで進める。`step` は、それを記録する形。
    fn answer(
        &mut self,
        step: ReplayStep,
        apply: impl FnOnce(&mut GameState) -> Result<(), ChoiceError>,
    ) -> Result<(), GameError> {
        if let Some(log) = &mut self.log {
            log.steps.push(step);
        }
        #[cfg(test)]
        let panics = self.panics;
        let state = &mut self.state;
        let next = catch(|| {
            #[cfg(test)]
            assert!(!panics, "テストの panic");
            match apply(state) {
                Ok(()) => status(state.step()),
                Err(error) => Status::Finished(End::Error(error.to_string())),
            }
        });
        self.status = next.unwrap_or_else(Status::Broken);
        self.collect_events();
        match self.end() {
            Some(End::Error(message)) => Err(GameError::Engine(message)),
            Some(End::Win(_) | End::Draw | End::Aborted(_)) | None => Ok(()),
        }
    }

    fn waiting(&self) -> Result<&PendingDecision, GameError> {
        match &self.status {
            Status::Waiting(decision) => Ok(decision),
            Status::Chance(_) => Err(GameError::WaitingForChance),
            Status::Finished(_) | Status::Broken(_) => Err(GameError::Finished),
        }
    }

    /// 待っているコインの、起こりうる結果。待っていなければ `None`。
    #[must_use]
    pub fn chance(&self) -> Option<&ChanceNode> {
        match &self.status {
            Status::Chance(node) => Some(node),
            Status::Waiting(_) | Status::Finished(_) | Status::Broken(_) => None,
        }
    }

    /// 今答えるプレイヤー。終わっているか、コインの結果を待っていれば `None`。
    #[must_use]
    pub fn player(&self) -> Option<PlayerId> {
        self.waiting().ok().map(PendingDecision::player)
    }

    /// 選べる行動の数。終わっているか、コインの結果を待っていれば 0。
    #[must_use]
    pub fn num_actions(&self) -> usize {
        self.waiting()
            .map_or(0, |decision| decision.choices().len())
    }

    /// 終わり方。続いていれば `None`。
    #[must_use]
    pub fn end(&self) -> Option<End> {
        match &self.status {
            Status::Waiting(_) | Status::Chance(_) => None,
            Status::Finished(end) => Some(end.clone()),
            Status::Broken(message) => Some(End::Error(message.clone())),
        }
    }

    /// 今の番の数。準備の間は 0。
    #[must_use]
    pub fn turn(&self) -> u32 {
        self.state.turn().map_or(0, |turn| turn.number())
    }

    /// 答えた判断の数。
    #[must_use]
    pub fn decisions(&self) -> u32 {
        self.state.decisions()
    }

    /// `player` から見える対戦の様子。見えない情報は含まない。
    ///
    /// # Errors
    ///
    /// engine が panic した対戦のとき。
    pub fn observe(&self, player: PlayerId) -> Result<Observation, GameError> {
        let state = self.readable()?;
        catch(|| state.observe(player)).map_err(GameError::Engine)
    }

    /// 今の判断と、選べる行動の説明。カードは、答えるプレイヤーに見えるものだけを出す。
    ///
    /// # Errors
    ///
    /// 対戦が終わっているとき、[`Game::observe`] と同じとき。
    pub fn decision(&self) -> Result<DecisionView, GameError> {
        let decision = self.waiting()?;
        let observation = self.observe(decision.player())?;
        Ok(DecisionView::new(&self.cards.db, decision, &observation))
    }

    /// `player` の観測と、`player` が答える判断を、数の配列にして `encoding` に書く。前の中身は消す。
    ///
    /// # Errors
    ///
    /// [`Game::observe`] と同じとき。
    pub fn encode(&self, player: PlayerId, encoding: &mut Encoding) -> Result<(), GameError> {
        let observation = self.observe(player)?;
        encoding.fill(&self.cards.db, &observation, observation.decision());
        Ok(())
    }

    /// 選べる行動ごとの、内容から決まる値。[`Encoding::action_keys`] を参照。
    ///
    /// # Errors
    ///
    /// [`Game::decision`] と同じとき。
    pub fn action_keys(&self) -> Result<Vec<i64>, GameError> {
        let mut encoding = Encoding::default();
        self.encode(self.waiting()?.player(), &mut encoding)?;
        Ok(encoding.action_keys().collect())
    }

    fn readable(&self) -> Result<&GameState, GameError> {
        match &self.status {
            Status::Waiting(_) | Status::Chance(_) | Status::Finished(_) => Ok(&self.state),
            Status::Broken(message) => Err(GameError::Engine(message.clone())),
        }
    }

    /// `player` に見えるものだけを残した対戦の様子。
    ///
    /// # Errors
    ///
    /// 相手が見えないカードから選んでいるときなど、見えるものだけでは表せないとき、
    /// [`Game::observe`] と同じとき。
    pub fn information_set(&self, player: PlayerId) -> Result<InformationSet, GameError> {
        let state = self.readable()?;
        let hidden = catch(|| state.information_set(player)).map_err(GameError::Engine)?;
        let hidden = hidden.map_err(GameError::Determinize)?;
        InformationSet::new(self.cards.clone(), hidden)
    }

    /// 仮定で埋めた状態から、探索用の対戦を作る。コインは `chance` で決める。
    pub(crate) fn from_state(cards: &Cards, state: GameState, chance: ChanceMode) -> Self {
        let config = GameConfig {
            chance,
            ..state.config()
        };
        Self::advance(
            cards.clone(),
            state.with_config(config),
            EventRecording::Off,
        )
    }

    /// 探索用の対戦の、これから出るコインと山札の切り方を、`seed` で決め直す。終わっていれば何もしない。
    /// 探索用でなければ、使い方の誤りとして対戦を終わりにする。
    pub(crate) fn reseed(&mut self, seed: [u8; 32]) {
        if self.end().is_some() {
            return;
        }
        if let Err(error) = self.state.reseed(seed) {
            self.status = Status::Finished(End::Error(error.to_string()));
        }
    }

    /// 始めから今までの記録。やり直して、今の状態になるかを確かめる。
    ///
    /// # Errors
    ///
    /// 始めからの選択が分からない対戦のとき。やり直しても、今の状態にならないとき。
    pub fn replay(&self) -> Result<Replay, GameError> {
        let log = self.log.clone().ok_or(ReplayError::NotRecorded)?;
        let replay = match self.readable() {
            Ok(state) => {
                let db: Arc<CardDb> = self.cards.shared_db();
                replaying(|| ptcg_api::Replay::of_state(db, state, log.seed, log.steps))?
            }
            // panic した対戦は、確かめずにそのまま残す。
            Err(_) => {
                let decks = PlayerId::ALL.map(|player| self.deck(player));
                let setup = GameSetup::new(decks, log.seed).with_config(self.state.config());
                ptcg_api::Replay::new(self.cards.db(), setup, log.steps)
            }
        };
        Ok(Replay::new(replay))
    }

    #[cfg(test)]
    pub(crate) fn state(&self) -> &GameState {
        &self.state
    }

    /// 対戦を保存する。相手の手札や山札の並び、乱数の状態も含む。
    ///
    /// # Errors
    ///
    /// [`Game::observe`] と同じとき、JSON にできないとき。
    pub fn save(&self) -> Result<Vec<u8>, GameError> {
        let state = self.readable()?;
        saved::write(Saved::Game, &self.cards, state)
    }

    /// 保存した対戦を読む。
    ///
    /// # Errors
    ///
    /// 形か版が違うとき、保存したときとカードの定義が違うとき、状態が壊れているとき。
    pub fn load(cards: &Cards, bytes: &[u8]) -> Result<Self, GameError> {
        let state = saved::read(Saved::Game, cards, bytes)?;
        // 壊れた状態を進めて panic することもありうる。
        catch(|| {
            let catalog: Arc<CardDb> = Arc::clone(&cards.db);
            let mut json = serde_json::Deserializer::from_slice(state);
            let state = GameState::restore(&mut json, catalog).map_err(save_error)?;
            json.end().map_err(save_error)?;
            Ok(Self::advance(cards.clone(), state, EventRecording::Off))
        })
        .unwrap_or_else(|message| Err(GameError::Save(message)))
    }
}

fn status(result: StepResult) -> Status {
    match result {
        StepResult::Decision(decision) => Status::Waiting(decision),
        StepResult::Finished(outcome) => Status::Finished(outcome.into()),
        StepResult::Chance(node) => Status::Chance(node),
    }
}

/// `options` の `index` 番目。
fn pick<T: Copy>(options: &[T], index: i64) -> Result<T, GameError> {
    let option = usize::try_from(index).ok().and_then(|i| options.get(i));
    option.copied().ok_or(GameError::InvalidAction {
        slot: None,
        action: index,
        len: options.len(),
    })
}

/// panic を、その内容にして返す。呼ぶ側は、panic した状態をもう使わない。
pub(crate) fn catch<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    panic::catch_unwind(AssertUnwindSafe(f)).map_err(|payload| {
        let message = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or("内容の分からない panic");
        format!("panic: {message}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::RandomChooser;
    use crate::testing;

    fn new_game(seed: u8, config: GameConfig) -> Game {
        let settings = GameSettings::new(config).unwrap();
        Game::new(&testing::cards(), testing::decks(), [seed; 32], settings).unwrap()
    }

    fn play(game: &mut Game, chooser: &mut RandomChooser, limit: usize) {
        for _ in 0..limit {
            let Some(action) = chooser.choose(game.num_actions()) else {
                return;
            };
            game.step(i64::try_from(action).unwrap()).unwrap();
        }
    }

    #[test]
    fn a_random_game_reaches_an_end() {
        let mut game = new_game(1, GameConfig::default());
        assert_eq!((game.turn(), game.decisions()), (0, 0));
        play(&mut game, &mut RandomChooser::new(0, 0), usize::MAX);
        assert!(matches!(game.end(), Some(End::Win(_) | End::Draw)));
        assert_eq!((game.player(), game.num_actions()), (None, 0));
        assert!(matches!(game.step(0), Err(GameError::Finished)));
        assert!(matches!(game.decision(), Err(GameError::Finished)));
        assert!(game.observe(PlayerId::P0).is_ok());
    }

    #[test]
    fn an_action_out_of_range_changes_nothing() {
        let mut game = new_game(1, GameConfig::default());
        let before = game.save().unwrap();
        let len = i64::try_from(game.num_actions()).unwrap();
        for action in [-1, len, i64::MAX, i64::MIN] {
            let error = game.step(action).unwrap_err();
            assert!(matches!(error, GameError::InvalidAction { .. }), "{error}");
        }
        assert_eq!(game.save().unwrap(), before);
    }

    #[test]
    fn a_bad_deck_is_rejected_with_its_owner() {
        let [fire, mut water] = testing::decks();
        water.pop();
        let settings = GameSettings::new(GameConfig::default()).unwrap();
        let error = Game::new(&testing::cards(), [fire, water], [0; 32], settings).unwrap_err();
        assert_eq!(
            error.to_string(),
            "プレイヤー 1 のデッキを受け付けない: デッキが 59 枚（60 枚にする）"
        );
    }

    #[test]
    fn the_decision_limit_is_an_abort_not_a_draw() {
        let config = GameConfig {
            max_decisions: Some(3),
            ..GameConfig::default()
        };
        let mut game = new_game(1, config);
        play(&mut game, &mut RandomChooser::new(0, 0), usize::MAX);
        assert_eq!(game.end(), Some(End::Aborted("DecisionLimit".to_owned())));
        assert_eq!(game.decisions(), 3);
        let zero = GameConfig {
            max_decisions: Some(0),
            ..GameConfig::default()
        };
        assert!(GameSettings::new(zero).is_err());
    }

    #[test]
    fn copies_and_loaded_games_continue_the_same_way() {
        let mut game = new_game(3, GameConfig::default());
        let mut chooser = RandomChooser::new(3, 0);
        play(&mut game, &mut chooser, 40);
        assert!(game.end().is_none());
        let mut copy = game.clone();
        let mut loaded = Game::load(&testing::cards(), &game.save().unwrap()).unwrap();
        for other in [&mut copy, &mut loaded] {
            play(other, &mut chooser.clone(), usize::MAX);
        }
        play(&mut game, &mut chooser, usize::MAX);
        for other in [&copy, &loaded] {
            assert_eq!(other.save().unwrap(), game.save().unwrap());
            assert_eq!(other.end(), game.end());
        }
    }

    #[test]
    fn restart_uses_the_same_decks_and_settings() {
        let config = GameConfig {
            max_decisions: Some(30),
            ..GameConfig::default()
        };
        let mut game = new_game(1, config);
        let first = game.save().unwrap();
        play(&mut game, &mut RandomChooser::new(0, 0), usize::MAX);
        let restarted = game.restart(None, [1; 32]).unwrap();
        assert_eq!(restarted.save().unwrap(), first);
        let [fire, _] = testing::decks();
        let mirror = game.restart(Some([fire.clone(), fire]), [1; 32]).unwrap();
        assert_ne!(mirror.save().unwrap(), first);
    }

    #[test]
    fn limits_are_aborts_and_faults_are_errors() {
        let end = |reason| End::from(Outcome::Aborted(reason));
        for reason in [AbortReason::DecisionLimit, AbortReason::SpinLimit] {
            assert!(matches!(end(reason), End::Aborted(_)), "{reason:?}");
        }
        for reason in [AbortReason::NoFrame, AbortReason::NoChoices] {
            assert!(matches!(end(reason), End::Error(_)), "{reason:?}");
        }
    }

    #[test]
    fn rewards_are_zero_sum() {
        assert_eq!(End::Win(PlayerId::P0).rewards(), [1.0, -1.0]);
        assert_eq!(End::Win(PlayerId::P1).rewards(), [-1.0, 1.0]);
        assert_eq!(End::Draw.rewards(), [0.0, 0.0]);
    }

    #[test]
    fn broken_saves_are_errors() {
        let cards = testing::cards();
        let saved = new_game(1, GameConfig::default()).save().unwrap();
        let other_cards = Cards {
            fingerprint: 0,
            ..cards.clone()
        };
        assert!(matches!(
            Game::load(&other_cards, &saved),
            Err(GameError::Save(_))
        ));
        let text = String::from_utf8(saved.clone()).unwrap();
        let version = format!(r#""version":"{}""#, env!("CARGO_PKG_VERSION"));
        for (from, to) in [
            (version.as_str(), r#""version":"0.0.0""#),
            (r#""format":1"#, r#""format":0"#),
        ] {
            assert!(text.contains(from));
            let error = Game::load(&cards, text.replacen(from, to, 1).as_bytes()).unwrap_err();
            assert!(error.to_string().contains("読めない"), "{error}");
        }
        let mut trailing = saved.clone();
        trailing.extend(b"{}");
        for bytes in [&b""[..], b"{}\n{}", &saved[..saved.len() / 2], &trailing] {
            assert!(matches!(Game::load(&cards, bytes), Err(GameError::Save(_))));
        }
    }

    #[test]
    fn a_panic_becomes_an_error_and_closes_the_game() {
        assert_eq!(
            catch(|| -> () { panic!("壊れた") }),
            Err("panic: 壊れた".to_owned())
        );
        let mut game = new_game(1, GameConfig::default());
        game.panics = true;
        assert!(matches!(game.step(0), Err(GameError::Engine(_))));
        assert!(matches!(game.step(0), Err(GameError::Finished)));
        assert!(matches!(
            game.observe(PlayerId::P0),
            Err(GameError::Engine(_))
        ));
        assert!(matches!(game.save(), Err(GameError::Engine(_))));
        let message = "panic: テストの panic".to_owned();
        assert_eq!(game.end(), Some(End::Error(message)));
    }
}
