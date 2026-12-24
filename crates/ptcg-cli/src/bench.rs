//! `ptcg-cli bench`：docs/design-runtime.md 4.1 の項目を測る。
//!
//! 対戦と状態はシードだけで決まるので、版を変えても同じものを測れる。1 回の時間が短い操作は、
//! 対戦の途中から集めた状態すべてに 1 回ずつ行った合計を、状態の数で割る。
//! メモリの確保の回数は、`unsafe` なアロケータが要るので測らない。

use std::hint::black_box;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use ptcg_cards::CardDb;
use ptcg_engine::{
    CardId, CardInstance, Choice, EventRecording, GameRng, GameState, PlayerId, StepResult,
};

use crate::deck::Decks;
use crate::pick::pick;
use crate::random::{self, Check, Settings, StartedGame};

/// 状態を集める判断の間隔。いろいろな場面が入るように、対戦の長さや番の周期と重なりにくい素数にする。
const SAMPLE_INTERVAL: u32 = 17;

/// 何をどれだけ測るか。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plan {
    /// 全体のシード。
    pub(crate) seed: u64,
    /// 1 回の計測で回す対戦の数。
    pub(crate) games: u64,
    /// 集める状態の数。
    pub(crate) states: u32,
    /// 計測を繰り返す回数。
    pub(crate) repeat: u32,
    /// 計測の前に、結果を捨てて回す回数。
    pub(crate) warmup: u32,
}

impl Plan {
    fn settings(self, events: EventRecording) -> Settings {
        Settings {
            seed: self.seed,
            start: 0,
            games: self.games,
            max_decisions: 10_000,
            check: Check::Engine,
            events,
        }
    }
}

/// 判断待ちの状態と、その判断への答え。
struct Sample {
    state: GameState,
    /// 判断するプレイヤー。観測はこのプレイヤーから見る。
    player: PlayerId,
    choice: Choice,
}

/// `plan` のとおりに測り、表を `out` に書く。
///
/// # Errors
///
/// 打ち切られた対戦があるとき、状態を集められないとき、書けないとき。
pub(crate) fn run(
    out: &mut impl Write,
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    plan: Plan,
) -> Result<()> {
    writeln!(
        out,
        "シード {}、{} 対戦、{} 状態、{} 回の中央値（最小〜最大）",
        plan.seed, plan.games, plan.states, plan.repeat
    )?;
    for (label, events) in [
        ("出来事あり", EventRecording::On),
        ("出来事なし", EventRecording::Off),
    ] {
        games(out, db, decks, plan, label, events)?;
    }
    let samples = collect(db, decks, plan)?;
    operations(out, plan, &samples)?;
    rebuilding(out, plan, &samples)?;
    sizes(out, &samples)
}

/// 対戦の速さ。
fn games(
    out: &mut impl Write,
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    plan: Plan,
    label: &str,
    events: EventRecording,
) -> Result<()> {
    let settings = plan.settings(events);
    let mut summary = random::Summary::default();
    let nanos = Spread::measure(plan, || summary = random::run(db, decks, settings));
    if let Some(record) = summary.failures.first() {
        bail!("{} 番の対戦が打ち切られた：{:?}", record.index, record.end);
    }
    writeln!(
        out,
        "ランダムな対戦（{label}）：{} 対戦/秒、{} 判断/秒、結果の要約 {:016x}",
        nanos.per_second(summary.games()),
        nanos.per_second(summary.decisions),
        summary.digest
    )?;
    Ok(())
}

/// 対戦を進めながら、[`SAMPLE_INTERVAL`] ごとの判断待ちの状態を集める。
fn collect(db: &Arc<CardDb>, decks: &Decks<'_>, plan: Plan) -> Result<Vec<Sample>> {
    let wanted = usize::try_from(plan.states)?;
    let mut samples = Vec::with_capacity(wanted);
    let settings = plan.settings(EventRecording::On);
    let mut answered: u32 = 0;
    for index in 0.. {
        let StartedGame {
            mut state, mut rng, ..
        } = random::start(db, decks, settings, index)?;
        while let StepResult::Decision(decision) = state.step() {
            let &choice = pick(&mut rng, decision.choices()).context("選択肢が空")?;
            answered = answered.wrapping_add(1);
            if answered.is_multiple_of(SAMPLE_INTERVAL) {
                samples.push(Sample {
                    state: state.clone(),
                    player: decision.player(),
                    choice,
                });
                if samples.len() == wanted {
                    return Ok(samples);
                }
            }
            state.apply(choice)?;
        }
    }
    Ok(samples)
}

/// 状態 1 つに 1 回行う操作の時間。
fn operations(out: &mut impl Write, plan: Plan, samples: &[Sample]) -> Result<()> {
    let count = u64::try_from(samples.len())?;
    let mut row = |label: &str,
                   prepare: fn(GameState) -> GameState,
                   operation: &mut dyn FnMut(&mut Sample)|
     -> io::Result<()> {
        // 前の計測が状態に残したものの影響を受けないよう、毎回、元の状態の複製から始める。
        let mut fresh = Vec::new();
        let nanos = Spread::measure_with_setup(
            plan,
            &mut fresh,
            |fresh| {
                fresh.clear();
                fresh.extend(samples.iter().map(|sample| Sample {
                    state: prepare(sample.state.clone()),
                    ..*sample
                }));
            },
            |fresh| fresh.iter_mut().for_each(&mut *operation),
        );
        writeln!(out, "{label}：{} ns", nanos.per_item(count))
    };
    row("状態の複製", as_is, &mut |sample| {
        black_box(sample.state.clone());
    })?;
    row("複製と 1 回の apply", as_is, &mut |sample| {
        let mut next = sample.state.clone();
        black_box(next.apply(sample.choice)).ok();
        black_box(next);
    })?;
    for (label, events) in [
        (
            "複製、apply、次の判断までの step（出来事あり）",
            EventRecording::On,
        ),
        (
            "複製、apply、次の判断までの step（出来事なし）",
            EventRecording::Off,
        ),
    ] {
        row(label, as_is, &mut |sample| {
            let mut next = sample.state.clone();
            next.set_event_recording(events);
            black_box(next.apply(sample.choice)).ok();
            black_box(next.step());
            black_box(next);
        })?;
    }
    // 判断待ちの状態の step は、状態を変えずに選択肢の一覧だけを作る。
    row("選べる行動の一覧", forget_decision, &mut |sample| {
        black_box(sample.state.step());
    })?;
    row("観測の作成", as_is, &mut |sample| {
        black_box(sample.state.observe(sample.player));
    })?;
    row(
        "観測の作成と JSON への変換",
        as_is,
        &mut |sample| {
            black_box(serde_json::to_vec(&sample.state.observe(sample.player))).ok();
        },
    )?;
    Ok(())
}

/// 探索用の状態の作り直しの時間。相手のデッキは、本当のデッキを仮定する。
fn rebuilding(out: &mut impl Write, plan: Plan, samples: &[Sample]) -> Result<()> {
    let count = u64::try_from(samples.len())?;
    let nanos = Spread::measure(plan, || {
        for sample in samples {
            black_box(sample.state.information_set(sample.player)).ok();
        }
    });
    writeln!(
        out,
        "見えるものだけを残す（information_set）：{} ns",
        nanos.per_item(count)
    )?;
    let mut rng = GameRng::from_seed([0; 32]);
    let mut seen = Vec::with_capacity(samples.len());
    for sample in samples {
        let theirs = sample.state.cards().iter();
        let deck: Vec<CardId> = theirs
            .filter(|card| card.owner() != sample.player)
            .map(CardInstance::id)
            .collect();
        let info = sample.state.information_set(sample.player)?;
        // 作れない状態を測らないよう、先に確かめる。
        info.determinize(&deck, &mut rng)?;
        seen.push((info, deck));
    }
    let nanos = Spread::measure(plan, || {
        for (info, deck) in &seen {
            black_box(info.determinize(deck, &mut rng)).ok();
        }
    });
    writeln!(
        out,
        "見えないカードを仮定で埋める（determinize）：{} ns",
        nanos.per_item(count)
    )?;
    Ok(())
}

/// 状態をそのまま測る。最後に出した判断と派生値は、対戦や探索の途中と同じく覚えている。
fn as_is(state: GameState) -> GameState {
    state
}

/// 覚えている判断を忘れさせる。設定は判断に関わるので、入れ直すと忘れる。派生値は残る。
fn forget_decision(state: GameState) -> GameState {
    let config = state.config();
    state.with_config(config)
}

/// 状態と観測の大きさ。
fn sizes(out: &mut impl Write, samples: &[Sample]) -> Result<()> {
    let mut saved = Vec::with_capacity(samples.len());
    let mut observed = Vec::with_capacity(samples.len());
    for sample in samples {
        saved.push(u128::try_from(serde_json::to_vec(&sample.state)?.len())?);
        observed.push(u128::try_from(
            serde_json::to_vec(&sample.state.observe(sample.player))?.len(),
        )?);
    }
    writeln!(
        out,
        "状態の大きさ：構造体 {} バイト（ヒープを除く）、保存した JSON {} バイト",
        size_of::<GameState>(),
        Spread::of(saved).per_item(1)
    )?;
    writeln!(
        out,
        "観測の JSON の大きさ：{} バイト",
        Spread::of(observed).per_item(1)
    )?;
    Ok(())
}

/// 繰り返して測った値の、中央値と散らばり。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spread {
    min: u128,
    median: u128,
    max: u128,
}

impl Spread {
    /// `values` が空なら 0 とする。
    fn of(mut values: Vec<u128>) -> Self {
        values.sort_unstable();
        Self {
            min: values.first().copied().unwrap_or_default(),
            median: values.get(values.len() / 2).copied().unwrap_or_default(),
            max: values.last().copied().unwrap_or_default(),
        }
    }

    /// `work` の時間（ナノ秒）。
    fn measure(plan: Plan, mut work: impl FnMut()) -> Self {
        Self::measure_with_setup(plan, &mut (), |()| {}, |()| work())
    }

    /// `prepare` のあとの `work` だけの時間（ナノ秒）。
    fn measure_with_setup<T>(
        plan: Plan,
        input: &mut T,
        mut prepare: impl FnMut(&mut T),
        mut work: impl FnMut(&mut T),
    ) -> Self {
        for _ in 0..plan.warmup {
            prepare(input);
            work(input);
        }
        let nanos = (0..plan.repeat)
            .map(|_| {
                prepare(input);
                let started = Instant::now();
                work(input);
                started.elapsed().as_nanos()
            })
            .collect();
        Self::of(nanos)
    }

    /// `count` 個にかかった時間から、1 秒あたりの数。時間が短いほど多い。
    fn per_second(self, count: u64) -> String {
        let rate = |nanos: u128| {
            u128::from(count)
                .saturating_mul(1_000_000_000)
                .checked_div(nanos)
                .unwrap_or_default()
        };
        format!(
            "{}（{}〜{}）",
            rate(self.median),
            rate(self.max),
            rate(self.min)
        )
    }

    /// `count` 個の合計から、1 個あたりの値。
    fn per_item(self, count: u64) -> String {
        let each = |total: u128| total.checked_div(u128::from(count)).unwrap_or_default();
        format!(
            "{}（{}〜{}）",
            each(self.median),
            each(self.min),
            each(self.max)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::DeckPool;
    use crate::sample;

    #[test]
    fn spread_reports_the_median_and_the_range() {
        let spread = Spread::of(vec![500, 100, 200]);
        assert_eq!(spread.per_item(10), "20（10〜50）");
        // 速さは、いちばん長い時間が最小になる。
        assert_eq!(spread.per_second(1), "5000000（2000000〜10000000）");
        assert_eq!(Spread::of(Vec::new()).per_second(1), "0（0〜0）");
    }

    #[test]
    fn bench_measures_every_item() {
        let db = Arc::new(sample::card_db().unwrap());
        let decks = Decks::Random(DeckPool::new(&db).unwrap());
        let plan = Plan {
            seed: 0,
            games: 2,
            states: 20,
            repeat: 1,
            warmup: 0,
        };
        let mut out = Vec::new();
        run(&mut out, &db, &decks, plan).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 14, "{text}");
    }

    #[test]
    fn samples_are_waiting_states_with_an_offered_choice() {
        let db = Arc::new(sample::card_db().unwrap());
        let decks = Decks::Random(DeckPool::new(&db).unwrap());
        let plan = Plan {
            seed: 3,
            games: 1,
            states: 30,
            repeat: 1,
            warmup: 0,
        };
        let samples = collect(&db, &decks, plan).unwrap();
        assert_eq!(samples.len(), 30);
        for mut sample in samples {
            sample.state.apply(sample.choice).unwrap();
        }
    }
}
