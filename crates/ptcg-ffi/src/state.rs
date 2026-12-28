//! 探索と学習で進める状態。数値だけで進められる。

use std::ffi::c_char;
use std::sync::{Arc, Mutex};

use ptcg_api::{End, Waiting};
use ptcg_cards::CardDb;
use ptcg_engine::{AbortReason, ChoiceError, EventRecording, GameState, Outcome, StepResult};

use crate::error::{Code, Failure, run};
use crate::game::Start;
use crate::handle::STATES;
use crate::memory::{self, Buffer, Out};
use crate::status::{Status, pick, player};

/// 次に待つ所まで進めてある状態。
#[derive(Clone)]
pub(crate) struct State {
    pub(crate) cards: Arc<CardDb>,
    pub(crate) state: GameState,
    result: StepResult,
}

impl State {
    pub(crate) fn new(cards: Arc<CardDb>, mut state: GameState) -> Self {
        // 出来事は返さないので、ためない。
        state.set_event_recording(EventRecording::Off);
        let result = state.step();
        Self {
            cards,
            state,
            result,
        }
    }

    fn status(&self) -> Status {
        let waiting = match &self.result {
            StepResult::Decision(decision) => {
                let choices = Some(decision.choices().len());
                return Status::new(&Waiting::Decision(decision.player()), choices);
            }
            StepResult::Chance(node) => Waiting::Chance(node.clone()),
            StepResult::Finished(outcome) => Waiting::Finished(match outcome {
                Outcome::Win(player) => End::Win(*player),
                Outcome::Draw => End::Draw,
                Outcome::Aborted(AbortReason::DecisionLimit | AbortReason::SpinLimit) => {
                    End::LimitReached
                }
                Outcome::Aborted(
                    AbortReason::NoFrame | AbortReason::NoChoices | AbortReason::Internal(_),
                ) => End::Fault,
            }),
        };
        Status::new(&waiting, None)
    }

    fn choose(&mut self, index: i32) -> Result<Status, Failure> {
        let StepResult::Decision(decision) = &self.result else {
            return Err(Failure::new(Code::Refused, "判断を待っていない"));
        };
        let choice = pick(decision.choices(), index)?;
        self.answer(|state| state.apply(choice))
    }

    fn apply_chance(&mut self, index: i32) -> Result<Status, Failure> {
        let StepResult::Chance(node) = &self.result else {
            return Err(Failure::new(Code::Refused, "コインの結果を待っていない"));
        };
        let outcome = pick(node.outcomes(), index)?;
        self.answer(|state| state.apply_chance(outcome))
    }

    fn answer(
        &mut self,
        apply: impl FnOnce(&mut GameState) -> Result<(), ChoiceError>,
    ) -> Result<Status, Failure> {
        // 待っているものから選んだ答えなので、断られるなら不具合。
        apply(&mut self.state).map_err(Failure::internal)?;
        self.result = self.state.step();
        Ok(self.status())
    }
}

/// 新しい対戦を、探索の状態として始める。引数は `ptcg_game_new` と同じ。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_state_new(
    cards: u64,
    deck0: *const u32,
    count0: usize,
    deck1: *const u32,
    count1: usize,
    seed: *const u8,
    options: *const c_char,
    options_len: usize,
    out: *mut u64,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, decks, seed, options) = unsafe {
            (
                Out::new(out)?,
                [memory::deck(deck0, count0)?, memory::deck(deck1, count1)?],
                memory::seed(seed)?,
                memory::text(options, options_len)?,
            )
        };
        let start = Start::new(cards, decks, seed, options)?;
        let state = GameState::new(start.cards.clone(), start.decks, start.seed);
        let state = state.map_err(|error| Failure::new(Code::Deck, error))?;
        let state = State::new(start.cards, state.with_config(start.config));
        out.set(STATES.insert(Mutex::new(state)));
        Ok(())
    })
}

/// 解放する。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_state_free(state: u64) -> i32 {
    STATES.free(state)
}

/// 複製する。これから出るコインと山札の切り方も同じになる。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_state_clone(state: u64, out: *mut u64) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let copy = STATES.read(state, |state| Ok(state.clone()))?;
        out.set(STATES.insert(Mutex::new(copy)));
        Ok(())
    })
}

/// 何を待っているか。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_state_status(state: u64, out: *mut Status) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        out.set(STATES.read(state, |state| Ok(state.status()))?);
        Ok(())
    })
}

/// 進めて、進めたあとの様子を `out` に書く。
unsafe fn advance(
    state: u64,
    out: *mut Status,
    step: impl FnOnce(&mut State) -> Result<Status, Failure>,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::optional(out)? };
        let status = STATES.write(state, step)?;
        if let Some(out) = out {
            out.set(status);
        }
        Ok(())
    })
}

/// 選択肢の番号で答える。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_state_choose(state: u64, index: i32, out: *mut Status) -> i32 {
    // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
    unsafe { advance(state, out, |state| state.choose(index)) }
}

/// コインの結果を、番号で与える。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_state_apply_chance(
    state: u64,
    outcome: i32,
    out: *mut Status,
) -> i32 {
    // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
    unsafe { advance(state, out, |state| state.apply_chance(outcome)) }
}

/// これから出るコインと山札の切り方を決め直す。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_state_reseed(state: u64, seed: *const u8) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let seed = unsafe { memory::seed(seed)? };
        STATES.write(state, |state| {
            let reseeded = state.state.reseed(seed);
            reseeded.map_err(|error| Failure::new(Code::Refused, error))
        })
    })
}

/// `me` の観測の JSON。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_state_observe(state: u64, me: i32, out: *mut Buffer) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let me = player(me)?;
        let observation = STATES.read(state, |state| Ok(state.state.observe(me)))?;
        out.set(Buffer::json(&observation)?);
        Ok(())
    })
}
