//! 対戦の記録（docs/design-runtime.md 2 章）。デッキ、シード、選択の列から、同じ対戦をやり直せる。
//!
//! [`Replay`] は両者のデッキとシードを持つので、プレイヤーには見せない。見せてよいのは、記録から作る
//! [`PlayerTimeline`](super::PlayerTimeline) だけ。

use std::collections::BTreeMap;
use std::sync::Arc;
use std::{fmt, io};

use ptcg_engine::{
    CardCatalog, CardId, ChanceOutcome, Choice, GameConfig, GameState, NewGameError, PlayerId,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::{Answer, End, ForfeitReason, Game, GameSetup, Waiting};

/// 記録の形の版。前の版の記録を読めない変え方をしたら上げる。
pub const REPLAY_FORMAT: u32 = 1;

/// [`Checkpoint`] の間隔。
const CHECKPOINT_INTERVAL: usize = 50;

/// 1 つの対戦の記録。JSON にして残せる。
///
/// 相手の手札や山札の並びも分かるので、プレイヤーに見せない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    /// 形の版（[`REPLAY_FORMAT`]）。
    pub format_version: u32,
    /// 記録したこのクレートの版。
    pub engine_version: String,
    /// ルールの設定。
    pub config: GameConfig,
    /// プレイヤー 0 と 1 のデッキ。
    pub decks: [Vec<CardId>; 2],
    /// デッキのカードの定義の値（[`CardCatalog::card_fingerprint`]）。分からないカードは入れない。
    pub card_hashes: BTreeMap<CardId, Digest>,
    /// コインと山札の並びを決めた値。
    pub seed: Seed,
    /// 対戦を進めたこと。起きた順。
    pub steps: Vec<ReplayStep>,
    /// 途中と最後の状態の値。再生が元の対戦からずれた所を見つけるのに使う。
    pub checkpoints: Vec<Checkpoint>,
    /// 終わり方。途中までの記録なら `None`。
    pub end: Option<End>,
}

/// 対戦を 1 つ進めたこと。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplayStep {
    /// 判断への答え。答えたプレイヤーは、再生すると分かる。
    Choice(Choice),
    /// 外から与えたコインの結果。エンジンが投げたコインはシードで決まるので、書かない。
    Chance(ChanceOutcome),
    /// ルールの外の理由での負け。
    Forfeit {
        /// 負けたプレイヤー。
        loser: PlayerId,
        /// 理由。
        reason: ForfeitReason,
    },
}

/// 対戦の途中の状態の値。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint {
    /// [`Replay::steps`] をいくつ行ったあとか。
    pub steps: usize,
    /// 状態のすべてから求めた値。
    pub state: Digest,
}

/// 内容から求めた 64 ビットの値。JSON では、数の精度が落ちないように 16 進の文字列にする。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digest(pub u64);

impl Digest {
    /// 状態の JSON の FNV-1a。標準の `Hash` は版で結果が変わりうるので使わない。
    pub(super) fn of_state(state: &GameState) -> Result<Self, serde_json::Error> {
        let mut hash = Fnv1a(0xcbf2_9ce4_8422_2325);
        serde_json::to_writer(&mut hash, state)?;
        Ok(Self(hash.0))
    }
}

struct Fnv1a(u64);

impl io::Write for Fnv1a {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = bytes.iter().fold(self.0, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Serialize for Digest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{:016x}", self.0))
    }
}

impl<'de> Deserialize<'de> for Digest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        hex(deserializer).map(|bytes| Self(u64::from_be_bytes(bytes)))
    }
}

/// 対戦のシード。JSON では 16 進の文字列にする。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seed(pub [u8; 32]);

impl Serialize for Seed {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let digits: String = self.0.iter().map(|byte| format!("{byte:02x}")).collect();
        serializer.serialize_str(&digits)
    }
}

impl<'de> Deserialize<'de> for Seed {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        hex(deserializer).map(Self)
    }
}

/// `N` バイトの 16 進の文字列を読む。
fn hex<'de, const N: usize, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; N], D::Error> {
    let text = String::deserialize(deserializer)?;
    let digit = |digit: &u8| char::from(*digit).to_digit(16);
    let digits: Option<Vec<u32>> = text.as_bytes().iter().map(digit).collect();
    let bytes = digits
        .filter(|digits| digits.len().is_multiple_of(2))
        .and_then(|digits| {
            let byte = |pair: &[u32]| {
                let value = pair.iter().fold(0, |value, digit| value * 16 + digit);
                u8::try_from(value).ok()
            };
            digits.chunks(2).map(byte).collect::<Option<Vec<u8>>>()
        })
        .and_then(|bytes| bytes.try_into().ok());
    bytes.ok_or_else(|| de::Error::custom(format!("{N} バイトの 16 進の文字列でない")))
}

/// 記録を作れないか、使えない理由。
#[derive(Debug)]
pub enum ReplayError {
    /// 読めない形の版。
    Format(u32),
    /// JSON の誤り。
    Json(serde_json::Error),
    /// [`Replay::checkpoints`] が手数の小さい順でないか、手の列より後ろを指している。
    Checkpoints,
    /// 記録のデッキで対戦を始められない。
    NewGame(NewGameError),
    /// 始めからの選択が分からない対戦。
    NotRecorded,
    /// 記録した選択をやり直すと、違う対戦になる。
    Diverged(Mismatch),
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReplayError::Format(found) => {
                write!(
                    f,
                    "記録の形の版 {found} は読めない（{REPLAY_FORMAT} だけを読める）"
                )
            }
            ReplayError::Json(error) => write!(f, "記録を読めない: {error}"),
            ReplayError::Checkpoints => f.write_str("記録の途中の状態の値の並びが正しくない"),
            ReplayError::NewGame(error) => write!(f, "記録の対戦を始められない: {error}"),
            ReplayError::NotRecorded => f.write_str("始めからの記録が無い対戦"),
            ReplayError::Diverged(mismatch) => mismatch.fmt(f),
        }
    }
}

impl std::error::Error for ReplayError {}

impl From<serde_json::Error> for ReplayError {
    fn from(error: serde_json::Error) -> Self {
        ReplayError::Json(error)
    }
}

impl From<NewGameError> for ReplayError {
    fn from(error: NewGameError) -> Self {
        ReplayError::NewGame(error)
    }
}

/// 再生が記録と違った所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Mismatch {
    /// それまでに行った [`Replay::steps`] の数。
    pub steps: usize,
    /// 何が違ったか。
    pub kind: MismatchKind,
}

/// 再生の、記録との違い。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum MismatchKind {
    /// 状態が違う。前の [`Checkpoint`] からここまでのどこかでずれた。
    State,
    /// 次の [`ReplayStep`] を行えない。
    Refused,
    /// 終わり方が違う。
    End,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let steps = self.steps;
        match self.kind {
            MismatchKind::State => write!(f, "{steps} 手までのどこかで、記録と違う状態になった"),
            MismatchKind::Refused => write!(f, "{steps} 手のあと、記録の次の手を行えない"),
            MismatchKind::End => write!(f, "{steps} 手のあとの終わり方が、記録と違う"),
        }
    }
}

/// 記録を再生した結果。
#[derive(Debug, Clone, PartialEq)]
pub struct Played {
    /// 再生した対戦。違いがあれば、見つけた所まで。
    pub game: Game,
    /// 記録したときと定義が違うデッキのカード。
    pub changed_cards: Vec<CardId>,
    /// 記録との最初の違い。同じ対戦になれば `None`。
    pub mismatch: Option<Mismatch>,
}

/// [`Game`] が持つ、記録のもと。デッキとルールの設定は状態から分かる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ReplayLog {
    seed: Seed,
    steps: Vec<ReplayStep>,
}

impl ReplayLog {
    pub(super) fn new(seed: [u8; 32]) -> Self {
        Self {
            seed: Seed(seed),
            steps: Vec::new(),
        }
    }
}

impl Game {
    /// 始めから今までの記録。`catalog` には、対戦を始めたときと同じものを渡す。
    ///
    /// 相手の手札なども分かるので、プレイヤーに渡さない。一人回しは、[`Game::save`] で残す。
    ///
    /// # Errors
    ///
    /// 一人回しのとき。記録を持たない版で保存した対戦のとき。`catalog` が違うなど、選択をやり直しても今の状態にならないとき。
    pub fn replay(&self, catalog: Arc<dyn CardCatalog>) -> Result<Replay, ReplayError> {
        let log = self.session.replay.as_ref();
        let log = log.ok_or(ReplayError::NotRecorded)?;
        Replay::of_state(catalog, &self.state, log.seed.0, log.steps.clone())
    }

    /// 記録のために、進めたことを覚える。
    pub(super) fn log_steps(&mut self, steps: impl IntoIterator<Item = ReplayStep>) {
        if let Some(log) = &mut self.session.replay {
            log.steps.extend(steps);
        }
    }

    /// 記録の 1 つをやり直す。行えなければ、何も変えずに `false` を返す。
    fn redo(&mut self, step: ReplayStep) -> bool {
        match (step, self.waiting()) {
            (ReplayStep::Choice(choice), Waiting::Decision(me)) => {
                let answer = Answer::new(self.revision(me), vec![choice]);
                self.apply(me, &answer).is_ok()
            }
            (ReplayStep::Choice(_), Waiting::Chance(_) | Waiting::Finished(_)) => false,
            (ReplayStep::Chance(outcome), _) => self.apply_chance(outcome).is_ok(),
            (ReplayStep::Forfeit { loser, reason }, _) => self.forfeit(loser, reason),
        }
    }

    fn end(&self) -> Option<End> {
        match self.waiting() {
            Waiting::Finished(end) => Some(end),
            Waiting::Decision(_) | Waiting::Chance(_) => None,
        }
    }
}

impl Replay {
    /// 選択の列だけの記録。[`Replay::checkpoints`] と [`Replay::end`] は空にする。panic した対戦のように、
    /// 最後までやり直せないものを残すときに使う。一人回しの設定は記録に入れない。
    #[must_use]
    pub fn new(catalog: &dyn CardCatalog, setup: GameSetup, steps: Vec<ReplayStep>) -> Self {
        let GameSetup {
            decks,
            seed,
            config,
            solo: _,
        } = setup;
        Self {
            format_version: REPLAY_FORMAT,
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
            config,
            card_hashes: card_hashes(catalog, &decks),
            decks,
            seed: Seed(seed),
            steps,
            checkpoints: Vec::new(),
            end: None,
        }
    }

    /// [`Game`] を使わずに `seed` から `steps` で進めた、`state` までの記録。やり直して確かめる。
    ///
    /// # Errors
    ///
    /// 対戦を始められないとき、やり直しても `state` にならないとき。
    pub fn of_state(
        catalog: Arc<dyn CardCatalog>,
        state: &GameState,
        seed: [u8; 32],
        steps: Vec<ReplayStep>,
    ) -> Result<Self, ReplayError> {
        // カードの置き場は、デッキの順のまま変わらない。
        let deck = |player| {
            let cards = state.cards().iter().filter(|card| card.owner() == player);
            cards.map(|card| card.id()).collect()
        };
        let setup = GameSetup::new(PlayerId::ALL.map(deck), seed).with_config(state.config());
        let mut replay = Self::new(&*catalog, setup, steps);
        let mut checkpoints = Vec::new();
        let total = replay.steps.len();
        let (game, mismatch) = replay.run(catalog, |game, steps, _| {
            if steps == total || (steps > 0 && steps.is_multiple_of(CHECKPOINT_INTERVAL)) {
                checkpoints.push((steps, Digest::of_state(&game.state)));
            }
        })?;
        for (steps, state) in checkpoints {
            let state = state?;
            replay.checkpoints.push(Checkpoint { steps, state });
        }
        let last = replay.checkpoints.last().map(|checkpoint| checkpoint.state);
        let differs = (last != Some(Digest::of_state(state)?)).then_some(Mismatch {
            steps: total,
            kind: MismatchKind::State,
        });
        if let Some(mismatch) = mismatch.or(differs) {
            return Err(ReplayError::Diverged(mismatch));
        }
        replay.end = game.end();
        Ok(replay)
    }

    /// 1 行の JSON にする。
    ///
    /// # Errors
    ///
    /// JSON にできないとき。
    pub fn to_json(&self) -> Result<String, ReplayError> {
        Ok(serde_json::to_string(self)?)
    }

    /// [`Replay::to_json`] で作った JSON を読む。
    ///
    /// # Errors
    ///
    /// 記録の JSON でないとき、読めない版のとき。
    pub fn from_json(json: &str) -> Result<Self, ReplayError> {
        #[derive(Deserialize)]
        struct Header {
            format_version: u32,
        }
        let Header { format_version } = serde_json::from_str(json)?;
        if format_version != REPLAY_FORMAT {
            return Err(ReplayError::Format(format_version));
        }
        Ok(serde_json::from_str(json)?)
    }

    /// 記録したときと定義が違うデッキのカード。どれかの値が分からないカードは含めない。
    #[must_use]
    pub fn changed_cards(&self, catalog: &dyn CardCatalog) -> Vec<CardId> {
        let now = card_hashes(catalog, &self.decks);
        let recorded = self.card_hashes.iter();
        let changed = recorded.filter(|(id, hash)| now.get(id).is_some_and(|now| now != *hash));
        changed.map(|(id, _)| *id).collect()
    }

    /// 始めから再生し、記録と同じ対戦になるかを確かめる。違いがあれば、そこで止める。
    ///
    /// 定義が変わったカードがあっても、使われ方が同じなら、同じ対戦になる。
    ///
    /// # Errors
    ///
    /// 記録のデッキで対戦を始められないとき、[`Replay::checkpoints`] の並びが正しくないとき。
    pub fn play(&self, catalog: Arc<dyn CardCatalog>) -> Result<Played, ReplayError> {
        let changed_cards = self.changed_cards(&*catalog);
        let (game, mismatch) = self.run(catalog, |_, _, _| {})?;
        Ok(Played {
            game,
            changed_cards,
            mismatch,
        })
    }

    /// 再生しながら、始めと、1 つ行ったあとごとに `visit` を呼ぶ。渡すのは、対戦、行った数、次に行うもの。
    pub(super) fn run(
        &self,
        catalog: Arc<dyn CardCatalog>,
        mut visit: impl FnMut(&Game, usize, Option<ReplayStep>),
    ) -> Result<(Game, Option<Mismatch>), ReplayError> {
        // 飛ばした値があると、違う対戦でも同じだと答えてしまう。
        let ordered = self.checkpoints.is_sorted_by(|a, b| a.steps < b.steps);
        let last = self.checkpoints.last();
        if !ordered || last.is_some_and(|last| last.steps > self.steps.len()) {
            return Err(ReplayError::Checkpoints);
        }
        let setup = GameSetup::new(self.decks.clone(), self.seed.0).with_config(self.config);
        let mut game = Game::new(catalog, setup)?;
        let mut checkpoints = self.checkpoints.iter().peekable();
        for steps in 0..=self.steps.len() {
            let next = self.steps.get(steps).copied();
            visit(&game, steps, next);
            let mismatch = |kind| Some(Mismatch { steps, kind });
            if let Some(checkpoint) = checkpoints.next_if(|checkpoint| checkpoint.steps == steps)
                && checkpoint.state != Digest::of_state(&game.state)?
            {
                return Ok((game, mismatch(MismatchKind::State)));
            }
            match next {
                Some(step) if !game.redo(step) => {
                    return Ok((game, mismatch(MismatchKind::Refused)));
                }
                None if self.end.is_some() && self.end != game.end() => {
                    return Ok((game, mismatch(MismatchKind::End)));
                }
                Some(_) | None => {}
            }
        }
        Ok((game, None))
    }
}

fn card_hashes(catalog: &dyn CardCatalog, decks: &[Vec<CardId>; 2]) -> BTreeMap<CardId, Digest> {
    let cards = decks.iter().flatten();
    let hash = |&id: &CardId| Some((id, Digest(catalog.card_fingerprint(id)?)));
    cards.filter_map(hash).collect()
}

#[cfg(test)]
mod tests;
