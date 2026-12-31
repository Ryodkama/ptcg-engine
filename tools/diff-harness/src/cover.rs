//! 使えるカードを 1 枚ずつ、使われるまで無作為な対戦で動かす（#194）。
//!
//! 期待する結果は無いので、打ち切り、エラー、panic、不変条件の違反が無いことと、ワザ、特性、
//! トレーナーズ、特殊エネルギーが 1 回は使われることだけを確かめる。

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result, bail};
use ptcg_cards::{CardData, CardDb};
use ptcg_engine::{
    CardCatalog as _, CardId, CardIdx, CardInstance, Choice, DecisionKind, GameConfig, GameState,
    Outcome, PlayerId, StepResult,
};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::deck::pick;
use crate::pool::CardPool;
use crate::usage::{Use, collect, used_by, wanted};

/// この番を過ぎたら、番を終えるだけにする。
const LAST_TURN: u32 = 80;

#[derive(clap::Args)]
pub(crate) struct Args {
    /// carddata が書いた基本データ（例：data/cards.json）。
    #[arg(long)]
    cards: PathBuf,
    /// 動かすカードの ID。無ければ、使えるカードすべて。
    #[arg(long, num_args = 1..)]
    id: Vec<u32>,
    /// 1 枚のカードのための対戦の数の上限。
    #[arg(long, default_value_t = 30)]
    games: u64,
    /// 全体のシード。
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// 1 対戦の判断の数の上限。
    #[arg(long, default_value_t = 10_000)]
    max_decisions: u32,
    /// 同時に動かす数。
    #[arg(long, default_value_t = NonZeroUsize::MIN)]
    threads: NonZeroUsize,
    /// 一度も使われなかったものと、失敗した対戦を書き出すファイル。
    #[arg(long)]
    out: Option<PathBuf>,
}

/// カード 1 枚を動かした結果。
struct Covered {
    card: CardId,
    games: u64,
    unused: BTreeSet<Use>,
    failures: Vec<String>,
}

/// 失敗した対戦があれば `true`。
pub(crate) fn run(args: &Args) -> Result<bool> {
    let json = fs::read_to_string(&args.cards)
        .with_context(|| format!("{} を読めない", args.cards.display()))?;
    let db = Arc::new(
        CardDb::from_json(&json).with_context(|| format!("{} を読めない", args.cards.display()))?,
    );
    let allowed = db.cards().iter().map(CardData::id).collect();
    let pool = CardPool::new(&db, &allowed)?;
    let mut cards: Vec<CardId> = pool.cards().collect();
    if !args.id.is_empty() {
        cards.retain(|id| args.id.contains(&id.0));
    }
    cards.retain(|&id| !uses_of(&db, id).is_empty());
    if cards.is_empty() {
        bail!("動かすカードが 1 枚も無い（使えないか、使うものの無いカードだけ）");
    }
    let next = AtomicUsize::new(0);
    let worker = || {
        let mut done = Vec::new();
        while let Some(&card) = cards.get(next.fetch_add(1, Ordering::Relaxed)) {
            done.push(cover(&db, &pool, args, card));
        }
        done
    };
    let mut covered: Vec<Covered> = Vec::new();
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..args.threads.get())
            .map(|_| scope.spawn(worker))
            .collect();
        for thread in threads {
            let Ok(done) = thread.join() else {
                bail!("対戦を回すスレッドが止まった");
            };
            covered.extend(done);
        }
        Ok(())
    })?;
    covered.sort_by_key(|c| c.card);
    let text = report(&db, &covered);
    if let Some(out) = &args.out {
        fs::write(out, &text).with_context(|| format!("{} に書けない", out.display()))?;
    }
    let games: u64 = covered.iter().map(|c| c.games).sum();
    let unused: usize = covered.iter().map(|c| c.unused.len()).sum();
    let failures: usize = covered.iter().map(|c| c.failures.len()).sum();
    let mut stdout = io::stdout().lock();
    writeln!(
        stdout,
        "{} 枚、{games} 対戦（シード {}）：失敗 {failures}、一度も使われなかったもの {unused}、進化の系統がそろわないので動かさないカード {}",
        covered.len(),
        args.seed,
        pool.without_line().len(),
    )?;
    if args.out.is_none() {
        write!(stdout, "{text}")?;
    }
    Ok(failures > 0)
}

fn report(db: &CardDb, covered: &[Covered]) -> String {
    let mut text = String::new();
    for card in covered {
        let name = db.get(card.card).map_or("", CardData::name);
        for failure in &card.failures {
            let _ = writeln!(text, "失敗 {} {name}：{failure}", card.card.0);
        }
        for unused in &card.unused {
            let _ = writeln!(text, "未使用 {unused} {name}");
        }
    }
    text
}

/// 使われるのを待つもの。特殊エネルギーは、手札からつけたことで数える。
fn uses_of(db: &CardDb, id: CardId) -> BTreeSet<Use> {
    if matches!(db.get(id), Some(CardData::SpecialEnergy(_))) {
        return BTreeSet::from([Use::Played(id)]);
    }
    wanted(db, id).into_iter().collect()
}

fn cover(db: &Arc<CardDb>, pool: &CardPool<'_>, args: &Args, card: CardId) -> Covered {
    let mut covered = Covered {
        card,
        games: 0,
        unused: uses_of(db, card),
        failures: Vec::new(),
    };
    while covered.games < args.games && !covered.unused.is_empty() {
        let mut seed = [0; 32];
        let parts = [args.seed, u64::from(card.0), covered.games];
        for (bytes, part) in seed.as_chunks_mut().0.iter_mut().zip(parts) {
            *bytes = part.to_le_bytes();
        }
        let mut uses = BTreeSet::new();
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            play(db, pool, args, &covered.unused, card, seed, &mut uses)
        }));
        let failure = match result {
            Ok(Ok(())) => None,
            Ok(Err(error)) => Some(format!("{error:#}")),
            Err(_) => Some("panic".to_owned()),
        };
        let failure = failure.map(|failure| format!("{} 番目の対戦：{failure}", covered.games));
        covered.failures.extend(failure);
        covered.unused.retain(|unused| !uses.contains(unused));
        covered.games += 1;
    }
    covered
}

/// `card` のデッキと無作為なデッキで、最後まで対戦する。使ったものを `uses` に足す。
fn play(
    db: &Arc<CardDb>,
    pool: &CardPool<'_>,
    args: &Args,
    missing: &BTreeSet<Use>,
    card: CardId,
    seed: [u8; 32],
    uses: &mut BTreeSet<Use>,
) -> Result<()> {
    let mut rng = ChaCha8Rng::from_seed(seed);
    let decks = [pool.build_for(&mut rng, card), pool.build(&mut rng)];
    let catalog: Arc<CardDb> = Arc::clone(db);
    let mut state = GameState::new(catalog, decks, seed)?.with_config(GameConfig {
        max_decisions: Some(args.max_decisions),
        ..GameConfig::default()
    });
    loop {
        let result = state.step();
        if let StepResult::Finished(Outcome::Aborted(reason)) = result {
            bail!("打ち切り {reason:?}");
        }
        if let Err(violations) = state.check_invariants() {
            bail!("不変条件の違反 {violations:?}");
        }
        let decision = match result {
            StepResult::Decision(decision) => decision,
            StepResult::Finished(_) => return Ok(()),
            StepResult::Chance(node) => bail!("偶然の分岐が来た {node:?}"),
        };
        let agent = Agent {
            state: &state,
            player: decision.player(),
            card,
            missing,
        };
        let Some(choice) = agent.choose(&mut rng, decision.kind(), decision.choices()) else {
            bail!("選択肢が空");
        };
        if let Choice::Attach { energy, .. } = choice {
            uses.extend(id_of(&state, energy).map(Use::Played));
        }
        // 準備で使うカードは、選択肢に出てこない。
        if decision.kind() == DecisionKind::FirstTurnCard && choice == Choice::Yes {
            let mut deck = state.zones(decision.player()).deck().iter();
            let mut ids = deck.by_ref().filter_map(|&card| id_of(&state, card));
            uses.extend(ids.find(|&id| db.takes_first_turn(id)).map(Use::Played));
        }
        collect(&state, decision.player(), choice, uses);
        state.apply(choice)?;
    }
}

fn id_of(state: &GameState, card: CardIdx) -> Option<CardId> {
    state.card(card).map(CardInstance::id)
}

/// まだ使っていないものがあれば使い、無ければ場をととのえてから番を終える、無作為なプレイヤー。
///
/// 手札を山札にもどして番を終えるスタジアムを使いつづけると、対戦が終わらない。[`LAST_TURN`] を過ぎたら、番を
/// 終えるだけにする。
struct Agent<'a> {
    state: &'a GameState,
    player: PlayerId,
    card: CardId,
    missing: &'a BTreeSet<Use>,
}

impl Agent<'_> {
    fn choose(
        &self,
        rng: &mut ChaCha8Rng,
        kind: DecisionKind,
        choices: &[Choice],
    ) -> Option<Choice> {
        let late = self
            .state
            .turn()
            .is_some_and(|turn| turn.number() > LAST_TURN);
        if late && choices.contains(&Choice::EndTurn) {
            return Some(Choice::EndTurn);
        }
        // 偏らせるだけで、ほかの選択肢も残す。
        let mut often = |wanted: &dyn Fn(&Choice) -> bool| {
            let found: Vec<Choice> = choices.iter().copied().filter(|c| wanted(c)).collect();
            if rng.next_u64().is_multiple_of(5) {
                return None;
            }
            pick(rng, &found).copied()
        };
        let found = if kind == DecisionKind::MainAction {
            often(&|&c| self.is_missing(c))
                .or_else(|| often(&|&c| self.builds_card(c)))
                .or_else(|| often(&|&c| matches!(c, Choice::Evolve { .. })))
                .or_else(|| {
                    often(&|c| {
                        !matches!(
                            c,
                            Choice::EndTurn
                                | Choice::Attack { .. }
                                | Choice::AttackOf { .. }
                                | Choice::BenchAttack { .. }
                        )
                    })
                })
        } else {
            often(&|&c| self.is_missing(c) || self.is_card(c))
                .or_else(|| often(&|c| !matches!(c, Choice::Done | Choice::No)))
        };
        found.or_else(|| pick(rng, choices).copied())
    }

    fn is_missing(&self, choice: Choice) -> bool {
        used_by(self.state, self.player, choice).is_some_and(|used| self.missing.contains(&used))
            || matches!(choice, Choice::Attach { energy, .. } if self.is(energy))
    }

    /// 使いたいポケモンを出すか、それにエネルギーをつける。
    fn builds_card(&self, choice: Choice) -> bool {
        let built = match choice {
            Choice::Attach { to: built, .. }
            | Choice::PlayBasic { card: built }
            | Choice::Evolve { card: built, .. } => Some(built),
            Choice::GoFirst
            | Choice::GoSecond
            | Choice::Count(_)
            | Choice::Card(_)
            | Choice::PrizeSlot(_)
            | Choice::Play { .. }
            | Choice::PlayTogether { .. }
            | Choice::PlayTurned { .. }
            | Choice::AttachTool { .. }
            | Choice::Retreat
            | Choice::Attack { .. }
            | Choice::AttackOf { .. }
            | Choice::BenchAttack { .. }
            | Choice::UseAbility { .. }
            | Choice::UseStadium
            | Choice::UseInDiscard { .. }
            | Choice::DiscardFossil { .. }
            | Choice::EndTurn
            | Choice::Done
            | Choice::Yes
            | Choice::No
            | Choice::Option(_)
            | Choice::Number(_)
            | Choice::OtherNumber
            | Choice::HandSign(_) => None,
        };
        built.is_some_and(|built| self.is(built))
    }

    fn is_card(&self, choice: Choice) -> bool {
        matches!(choice, Choice::Card(card) if self.is(card))
    }

    fn is(&self, card: CardIdx) -> bool {
        id_of(self.state, card) == Some(self.card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{all_ids, sample_db};

    fn args() -> Args {
        Args {
            cards: PathBuf::new(),
            id: Vec::new(),
            games: 30,
            seed: 0,
            max_decisions: 10_000,
            threads: NonZeroUsize::MIN,
            out: None,
        }
    }

    /// どのカードも、失敗せずに使われる。
    #[test]
    fn every_card_is_used() {
        let db = Arc::new(sample_db());
        let pool = CardPool::new(&db, &all_ids(&db)).unwrap();
        for card in pool.cards() {
            let covered = cover(&db, &pool, &args(), card);
            assert!(covered.failures.is_empty(), "{:?}", covered.failures);
            assert!(covered.unused.is_empty(), "{:?}", covered.unused);
        }
    }

    /// 指定した ID が使えないカードだけなら、何も確かめずに成功にしない。
    #[test]
    fn covering_no_card_is_an_error() {
        let cards = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ptcg-api/examples/json_table/cards.json"
        ));
        let id = vec![u32::MAX];
        assert!(
            run(&Args {
                cards,
                id,
                ..args()
            })
            .is_err()
        );
    }

    /// 使われたら、上限より前に終える。
    #[test]
    fn a_card_is_played_until_it_is_used() {
        let db = Arc::new(sample_db());
        let pool = CardPool::new(&db, &all_ids(&db)).unwrap();
        let covered = cover(&db, &pool, &args(), CardId(1));
        assert!((1..30).contains(&covered.games));
    }
}
