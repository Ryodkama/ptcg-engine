//! Rust 版で無作為な対戦を回し、C++ 版に与える記録と、両者が書くはずの観測の行を作る。
//!
//! 山札の並びとコインは、Rust 版で起きたものを記録して C++ 版に与える。Rust 版の engine は、
//! 山札を切ってから引くまでを 1 つの `step` で行うので、切った直後の並びは出来事の列から
//! 組み立てる（[`shuffled_orders`]）。公式ルールの引き直しの手順は C++ 版と違うので、引き直しの
//! 起きた対戦は、手順を C++ 版に合わせる互換モードでだけ比べる。

use std::collections::BTreeSet;
use std::sync::Arc;

use ptcg_cards::CardDb;
use ptcg_engine::{
    CardId, CardIdx, Choice, DecisionKind, EffectPrompt, Event as EngineEvent, EventLog,
    GameConfig, GameState, Location, NewActiveReason, Outcome, PendingDecision, PlayerId,
    ResolvingView, RuleSet, StepResult, Zone,
};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::deck::Decks;
use crate::protocol::{Action, Event, Pos, option_set, p};
use crate::snapshot::{ids, snapshot};
use crate::usage::{self, Use};

/// 1 対戦の記録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameRecord {
    /// 対戦の番号。
    pub(crate) index: u64,
    /// C++ 版に与える記録。
    pub(crate) events: Vec<Event>,
    /// C++ 版のドライバーが書くはずの観測の行。最初は `game <番号>`。
    pub(crate) expected: Vec<String>,
    /// この対戦で使われたもの。
    pub(crate) uses: BTreeSet<Use>,
}

/// 比べなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Skip {
    /// 公式ルールで、どちらかが引き直した。
    Mulligan,
    /// C++ 版の選択に読み替えない判断が来た（README の既知の違い）。判断の種類。
    Unmapped(String),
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

/// 対戦の回し方。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settings {
    /// 全体のシード。
    pub(crate) seed: u64,
    /// 1 対戦の判断の数の上限。
    pub(crate) max_decisions: u32,
    /// 従うルール。
    pub(crate) rules: RuleSet,
}

/// `index` 番の対戦を回して記録する。同じ引数なら同じ結果になる。
pub(crate) fn record(
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    settings: Settings,
    index: u64,
) -> Recorded {
    match play(db, decks, settings, index) {
        Ok(game) => Recorded::Game(game),
        Err(skip) => Recorded::Skipped(index, skip),
    }
}

fn play(
    db: &Arc<CardDb>,
    decks: &Decks<'_>,
    settings: Settings,
    index: u64,
) -> Result<GameRecord, Skip> {
    let seed = settings.seed;
    let mut deck_rng = ChaCha8Rng::from_seed(derive_seed(seed, index, Purpose::Decks));
    let decks = [decks.build(&mut deck_rng), decks.build(&mut deck_rng)];
    let catalog: Arc<CardDb> = Arc::clone(db);
    // 判断の数の上限はエンジンが数え、達したら `AbortReason::DecisionLimit` で打ち切る。
    let config = GameConfig {
        max_decisions: Some(settings.max_decisions),
        rules: settings.rules,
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
    let mut recorder = Recorder::new(index, decks, &state);
    loop {
        let result = state.step();
        match settings.rules {
            RuleSet::Official if mulliganed(&state) => return Err(Skip::Mulligan),
            RuleSet::Official | RuleSet::CabtCompatible => {}
        }
        let log = state.take_events();
        recorder.chance(&state, &log).map_err(Skip::Failed)?;
        let decision = match result {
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
        let choices = decision.choices();
        let len = u64::try_from(choices.len()).unwrap_or(u64::MAX);
        let picked = usize::try_from(rng.next_u64() % len).unwrap_or(0);
        let Some(&choice) = choices.get(picked) else {
            return Err(Skip::Failed("選択肢が空".to_owned()));
        };
        recorder.decide(&state, &decision, choice)?;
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

/// まとめて 1 つにする、1 つずつの判断の途中。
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
    /// 効果の中か、使うためのコストで選ぶカード。
    Pick {
        player: PlayerId,
        tokens: Vec<String>,
    },
}

struct Recorder {
    index: u64,
    events: Vec<Event>,
    expected: Vec<String>,
    /// これまでの判断の数（まとめた判断は 1 つ）。観測の行の番号。
    decisions: u32,
    group: Option<Group>,
    /// まとめている判断のあとに書く、手札と山札の手がかり。
    hints: Vec<Event>,
    uses: BTreeSet<Use>,
    /// 順番を決めている途中の効果の順番：記録の行の位置と、まだ選んでいない出どころのカード。
    pending_order: Option<(usize, Vec<Choice>)>,
    /// 前に出来事を見たときの、両者の山札。
    decks: [Vec<CardIdx>; 2],
}

impl Recorder {
    fn new(index: u64, decks: [Vec<CardId>; 2], state: &GameState) -> Self {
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
            hints: Vec::new(),
            uses: BTreeSet::new(),
            pending_order: None,
            decks: PlayerId::ALL.map(|player| state.zones(player).deck().to_vec()),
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
            uses: self.uses,
        }
    }

    /// 新しい判断の観測の行を書く。盤面は準備が終わってからだけ比べる（準備の途中は、
    /// サイドを置く時点などが両者で違うため）。効果の中の判断でも比べない（選んだカードを
    /// 動かす時点や、見ているカードの置き場所が両者で違うため）。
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
            Some(Group::Pick { player, tokens }) => self.events.push(Event::Pick(player, tokens)),
            None => {}
        }
        self.events.append(&mut self.hints);
    }

    /// 前に見たときからの出来事のうち、C++ 版に与える偶然（切った直後の山札の並びとコイン）を
    /// 記録する。準備のコインは C++ 版が投げない（先攻はプレイヤー 0 が選ぶ）ので記録しない。
    fn chance(&mut self, state: &GameState, log: &EventLog) -> Result<(), String> {
        let events: Vec<EngineEvent> = log.events().collect();
        let mut orders = Vec::new();
        for (player, deck) in PlayerId::ALL.into_iter().zip(&mut self.decks) {
            let after = state.zones(player).deck();
            orders.push(shuffled_orders(player, deck, after, &events)?.into_iter());
            *deck = after.to_vec();
        }
        for player in PlayerId::ALL {
            let left = left_hand(player, &events);
            if !left.is_empty() {
                self.hints.push(Event::LeftHand(player, ids(state, &left)));
            }
            let after = state.zones(player).deck();
            if let Some(order) = put_back_order(player, after, &events) {
                self.hints.push(Event::PutBack(player, ids(state, &order)));
            }
        }
        if self.group.is_none() {
            self.events.append(&mut self.hints);
        }
        for event in &events {
            if let EngineEvent::DeckShuffled { player } = *event {
                let order = orders
                    .get_mut(usize::from(p(player)))
                    .and_then(Iterator::next)
                    .ok_or("切った並びが足りない")?;
                // C++ 版は空の山札を切らない。
                if !order.is_empty() {
                    self.events.push(Event::Shuffle(player, ids(state, &order)));
                }
            } else if let EngineEvent::EffectCoinFlipped { face, .. }
            | EngineEvent::ConditionCoinFlipped { face, .. } = *event
            {
                self.events.push(Event::Coin(face));
            }
        }
        Ok(())
    }

    /// `decision` に `choice` で答えることを記録する。
    fn decide(
        &mut self,
        state: &GameState,
        decision: &PendingDecision,
        choice: Choice,
    ) -> Result<(), Skip> {
        let player = decision.player();
        let continues = decision.picks().picked() > 0;
        if !continues {
            self.close_group();
        }
        let unexpected = || Skip::Failed(format!("{:?} に {choice:?} は訳せない", decision.kind()));
        match decision.kind() {
            // C++ 版に、対戦準備で使うトレーナーズは無い。
            DecisionKind::FirstTurnCard => {
                return Err(Skip::Unmapped(format!("{:?}", decision.kind())));
            }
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
            DecisionKind::Mulligan => {
                self.observe(format!("yesno {}", p(player)), None);
                self.events
                    .push(Event::YesNo(player, choice == Choice::Yes));
            }
            DecisionKind::SetupActive => {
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
                usage::collect(state, player, choice, &mut self.uses);
            }
            DecisionKind::RetreatEnergy { .. } => {
                // 公式ルールでは、必要な個数に届いたあとも選べる。C++ 版は、そこで終える。
                if decision.choices().contains(&Choice::Done) {
                    return Err(Skip::Unmapped(
                        "必要な個数に届いたあとの、にげるエネルギー".to_owned(),
                    ));
                }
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
            // 1 つずつ選ぶカードとポケモンは、選び終えたところでまとめる。並べる判断は選んだ順に並べる。
            DecisionKind::UseCost { .. }
            | DecisionKind::TrimBench { .. }
            | DecisionKind::TrimTools { .. }
            | DecisionKind::EffectChoice {
                prompt: EffectPrompt::Cards | EffectPrompt::Pokemon | EffectPrompt::Order,
                ..
            } => {
                if !continues {
                    let options = decision
                        .choices()
                        .iter()
                        .filter(|&&c| c != Choice::Done)
                        .map(|&c| pick_token(state, player, c))
                        .collect::<Option<Vec<_>>>()
                        .ok_or_else(unexpected)?;
                    let picks = decision.picks();
                    self.observe(
                        format!(
                            "pick {} {}/{} {}",
                            p(player),
                            picks.min(),
                            picks.max(),
                            option_set(options)
                        ),
                        None,
                    );
                    self.group = Some(Group::Pick {
                        player,
                        tokens: Vec::new(),
                    });
                }
                if choice == Choice::Done {
                    self.close_group();
                } else {
                    let token = pick_token(state, player, choice).ok_or_else(unexpected)?;
                    let Some(Group::Pick { tokens, .. }) = &mut self.group else {
                        return Err(unexpected());
                    };
                    tokens.push(token);
                }
            }
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::YesNo | EffectPrompt::Reflip { .. },
                ..
            } => {
                // オモテを見ないで選んで見たカードを、C++ 版でも同じにする。
                let seen = held_in_opponents_hand(state, player);
                if !seen.is_empty() {
                    self.events
                        .push(Event::LeftHand(player.opponent(), ids(state, &seen)));
                }
                self.observe(format!("yesno {}", p(player)), None);
                let yes = if choice == Choice::Yes {
                    true
                } else if choice == Choice::No {
                    false
                } else {
                    return Err(unexpected());
                };
                self.events.push(Event::YesNo(player, yes));
            }
            // 使える特性が無いのに聞くのは、手札が相手に分からないようにするためで、C++ 版は聞かない。
            DecisionKind::DeclaredAbility if decision.choices() == [Choice::Done] => {}
            DecisionKind::DeclaredAbility => {
                self.optional(state, "declare", decision, choice, Event::Declare)?;
            }
            DecisionKind::SecondAttack => {
                self.optional(state, "second", decision, choice, Event::Second)?;
            }
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::Attack,
                ..
            } => self.optional(state, "pick_attack", decision, choice, Event::PickAttack)?,
            DecisionKind::TriggerOrder { .. } => self.order(state, decision, choice)?,
            // 選ぶときはウラなので、位置で書く。
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::Prize { player: owner },
                ..
            } => {
                let o = if owner == player { "" } else { "o" };
                let token = |choice| match prize_slot(choice) {
                    Some(slot) => Ok(format!("{o}prize{slot}")),
                    None => Err(unexpected()),
                };
                let options = decision.choices().iter().map(|&c| token(c));
                let options = option_set(options.collect::<Result<Vec<_>, _>>()?);
                self.observe(format!("pick {} 1/1 {options}", p(player)), None);
                self.events.push(Event::Pick(player, vec![token(choice)?]));
            }
            // 選択肢の並びが C++ 版と同じ効果だけを比べている（README の既知の違い）。
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::Option { count },
                ..
            } => {
                let Choice::Option(index) = choice else {
                    return Err(unexpected());
                };
                self.observe(format!("option {} {count}", p(player)), None);
                self.events.push(Event::Option(player, index));
            }
            DecisionKind::MulliganExtraDraw { max } => {
                let Choice::Count(count) = choice else {
                    return Err(unexpected());
                };
                self.observe(format!("draw_count {} {max}", p(player)), None);
                self.events.push(Event::DrawCount(player, count));
            }
            // C++ 版の選択に読み替えていない（README の既知の違い）。
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::Hp { .. },
                ..
            } => {
                return Err(Skip::Unmapped("名前を伝えられたポケモンの HP".to_owned()));
            }
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::PokemonType,
                ..
            } => {
                return Err(Skip::Unmapped("ウラのポケモンのタイプ".to_owned()));
            }
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::CoinFace,
                ..
            } => {
                return Err(Skip::Unmapped("選んだコインの結果".to_owned()));
            }
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::RockPaperScissors { .. },
                ..
            } => {
                return Err(Skip::Unmapped("ジャンケン".to_owned()));
            }
            DecisionKind::TakenPrizes => {
                return Err(Skip::Unmapped("とったサイドを使う判断".to_owned()));
            }
            DecisionKind::DrawnCard { .. } => {
                return Err(Skip::Unmapped("引いたときに使うカード".to_owned()));
            }
            DecisionKind::CheckupBefore => {
                return Err(Skip::Unmapped(
                    "ポケモンチェックで特殊状態の前に行う効果".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

impl Recorder {
    /// 1 つを選ぶか、選ばずに進む判断。
    fn optional(
        &mut self,
        state: &GameState,
        name: &str,
        decision: &PendingDecision,
        choice: Choice,
        event: impl Fn(PlayerId, Option<Action>) -> Event,
    ) -> Result<(), Skip> {
        let unexpected = || Skip::Failed(format!("{:?} に {choice:?} は訳せない", decision.kind()));
        let player = decision.player();
        let options = decision
            .choices()
            .iter()
            .map(|&c| {
                if c == Choice::Done {
                    Some("done".to_owned())
                } else {
                    action(state, player, c).map(|a| a.to_string())
                }
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(unexpected)?;
        // 使うワザは、C++ 版では宣言と合わせて選ぶことがあるので、盤面を比べない。
        let shown = (name != "pick_attack").then_some(state);
        self.observe(
            format!("{name} {} {}", p(player), option_set(options)),
            shown,
        );
        let taken = if choice == Choice::Done {
            None
        } else {
            Some(action(state, player, choice).ok_or_else(unexpected)?)
        };
        self.events.push(event(player, taken));
        usage::collect(state, player, choice, &mut self.uses);
        Ok(())
    }

    /// 同じ時期に働く効果の順番。Rust 版は 1 つ行うたびに次を選び、C++ 版は始めにすべての順番を
    /// 選ぶので、最初の判断の位置に、選んだ順の出どころを 1 行にまとめる。最後の 1 つは選ばない。
    /// 選択肢が残りに含まれる間は、同じ順番の続きとみなす（途中で出どころが場を離れることがある）。
    fn order(
        &mut self,
        state: &GameState,
        decision: &PendingDecision,
        choice: Choice,
    ) -> Result<(), Skip> {
        let unexpected = || Skip::Failed(format!("{:?} に {choice:?} は訳せない", decision.kind()));
        let use_ability = |c: &Choice| matches!(c, Choice::UseAbility { .. });
        if decision.choices().iter().any(use_ability) {
            return Err(Skip::Unmapped(format!("{:?}", decision.kind())));
        }
        let player = decision.player();
        let continues = self
            .pending_order
            .as_ref()
            .is_some_and(|(_, rest)| decision.choices().iter().all(|c| rest.contains(c)));
        if !continues {
            let options = decision
                .choices()
                .iter()
                .map(|&c| card_of(state, c).map(|id| id.0.to_string()))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(unexpected)?;
            self.observe(
                format!("order {} {}", p(player), option_set(options)),
                Some(state),
            );
            self.pending_order = Some((self.events.len(), decision.choices().to_vec()));
            self.events.push(Event::Order(player, Vec::new()));
        }
        let card = card_of(state, choice).ok_or_else(unexpected)?;
        let Some((at, rest)) = &mut self.pending_order else {
            return Err(unexpected());
        };
        rest.retain(|&c| c != choice);
        let Some(Event::Order(_, cards)) = self.events.get_mut(*at) else {
            return Err(unexpected());
        };
        cards.push(card);
        if rest.len() < 2 {
            self.pending_order = None;
        }
        Ok(())
    }
}

/// 山札を切った出来事ごとの、切った直後の並び（下から上）。
///
/// `before` は前に見たときの山札、`after` は今の山札、`events` はその間の出来事。山札から出たカードと
/// 山札に入ったカードを追い、切った直後の並びを、次に切るまで（最後なら今）の並びから逆にたどって
/// 組み立てる。山札から出たカードは上から出たとみなす。引いたカードの並びは正しく、選んで出した
/// カードは C++ 版もカードで選ぶので、置いた位置は結果に影響しない。山札の中から選んで出すのは選ぶ
/// 判断のあとなので、切ってから次の判断までに山札から出るのは、引くなど上から出すものだけ。
fn shuffled_orders(
    player: PlayerId,
    before: &[CardIdx],
    after: &[CardIdx],
    events: &[EngineEvent],
) -> Result<Vec<Vec<CardIdx>>, String> {
    let deck = Location::new(player, Zone::Deck);
    // 前から追い、切る直前の山札（並びは問わない）を集める。最後に今の山札を足す。
    let mut current = before.to_vec();
    let mut ends: Vec<(usize, Vec<CardIdx>)> = Vec::new();
    for (i, event) in events.iter().enumerate() {
        if matches!(event, EngineEvent::DeckShuffled { player: p } if *p == player) {
            ends.push((i, current.clone()));
            continue;
        }
        for (card, from, to) in deck_moves(event) {
            if from == deck {
                remove(&mut current, card)?;
            }
            if to == Some(deck) {
                current.push(card);
            }
        }
    }
    if !same_cards(&current, after) {
        return Err("出来事から追った山札が今の山札と合わない".to_owned());
    }
    let mut orders = Vec::with_capacity(ends.len());
    for (k, &(start, ref shuffled)) in ends.iter().enumerate() {
        let (stop, mut order, cut_again) = match ends.get(k + 1) {
            Some((stop, next)) => (*stop, next.clone(), true),
            None => (events.len(), after.to_vec(), false),
        };
        for event in events.get(start + 1..stop).unwrap_or_default().iter().rev() {
            // もう一度切ると並びが分からなくなるので、上から見たカードを上に置く。
            if let EngineEvent::CardRevealed { card, owner, .. } = event
                && cut_again
                && *owner == player
                && remove(&mut order, card.idx()).is_ok()
            {
                order.push(card.idx());
            }
            for (card, from, to) in deck_moves(event).into_iter().rev() {
                if to == Some(deck) {
                    remove(&mut order, card)?;
                }
                if from == deck {
                    order.push(card);
                }
            }
        }
        if !same_cards(&order, shuffled) {
            return Err("切った直後の山札を組み立てられない".to_owned());
        }
        orders.push(order);
    }
    Ok(orders)
}

/// `player` の手札から山札、トラッシュ、ロストゾーンへ動いたカード。動いた順。
fn left_hand(player: PlayerId, events: &[EngineEvent]) -> Vec<CardIdx> {
    let hand = Location::new(player, Zone::Hand);
    let away = [Zone::Deck, Zone::Discard, Zone::LostZone];
    let away = away.map(|zone| Location::new(player, zone));
    events
        .iter()
        .flat_map(deck_moves)
        .filter(|(_, from, to)| *from == hand && to.is_some_and(|to| away.contains(&to)))
        .map(|(card, _, _)| card)
        .collect()
}

/// `player` が使っている効果が見ている、相手の手札のカード。
fn held_in_opponents_hand(state: &GameState, player: PlayerId) -> Vec<CardIdx> {
    let hand = state.zones(player.opponent()).hand();
    state
        .observe(player)
        .resolving()
        .iter()
        .flat_map(ResolvingView::held)
        .map(|card| card.idx())
        .filter(|card| hand.contains(card))
        .collect()
}

/// 山札にもどしたあと切らなかったときの、最後にもどした直後の並び（下から上）。もどしていないか、
/// あとで切ったなら `None`。もどしたあとに山札から出たカードは、[`shuffled_orders`] と同じく上から
/// 出たとみなす。
fn put_back_order(
    player: PlayerId,
    after: &[CardIdx],
    events: &[EngineEvent],
) -> Option<Vec<CardIdx>> {
    let deck = Location::new(player, Zone::Deck);
    let mut order = after.to_vec();
    for event in events.iter().rev() {
        if matches!(event, EngineEvent::DeckShuffled { player: p } if *p == player) {
            return None;
        }
        for (card, from, to) in deck_moves(event).into_iter().rev() {
            if to == Some(deck) {
                return Some(order);
            }
            if from == deck {
                order.push(card);
            }
        }
    }
    None
}

/// カードを領域の間で動かす出来事の、カードと移動元と、分かれば移動先（場のポケモンに付けたものは
/// `None`）。出来事が増えたときに見落とさないよう、すべてを並べる。
fn deck_moves(event: &EngineEvent) -> Vec<(CardIdx, Location, Option<Location>)> {
    match *event {
        EngineEvent::CardMoved { card, from, to } => vec![(card.idx(), from, Some(to))],
        // 別の領域のカードを場に出し、もとのカードをその領域に置く。場のどこかは、山札を追うのに要らない。
        EngineEvent::CardReplaced { pokemon, old, with } => vec![
            (pokemon.card().idx(), with, None),
            (
                old.idx(),
                Location::new(with.player, Zone::Active),
                Some(with),
            ),
        ],
        EngineEvent::Devolved { card, to, .. } => {
            vec![(card.idx(), Location::new(to.player, Zone::Active), Some(to))]
        }
        EngineEvent::EnergyAttached {
            energy: card, from, ..
        }
        | EngineEvent::ToolAttached {
            tool: card, from, ..
        }
        | EngineEvent::Evolved { card, from, .. } => vec![(card.idx(), from, None)],
        // 見えないカードの移動はプレイヤーごとの列にだけ出て、`events()` には出ない。
        EngineEvent::HiddenCardMoved { .. }
        | EngineEvent::CoinFlipped { .. }
        | EngineEvent::TurnOrderChosen { .. }
        | EngineEvent::BasicPokemonAnnounced { .. }
        | EngineEvent::Mulligan { .. }
        | EngineEvent::DeckShuffled { .. }
        | EngineEvent::PrizesShuffled { .. }
        | EngineEvent::CardRevealed { .. }
        | EngineEvent::HiddenCardRevealed { .. }
        | EngineEvent::NameTold { .. }
        | EngineEvent::HpAnswered { .. }
        | EngineEvent::TypeAnswered { .. }
        | EngineEvent::HandSignsShown { .. }
        | EngineEvent::TurnedFaceUp { .. }
        | EngineEvent::TurnStarted { .. }
        | EngineEvent::EnergyMoved { .. }
        | EngineEvent::AbilityUsed { .. }
        | EngineEvent::HandAbilityUsed { .. }
        | EngineEvent::UsedOutsidePlay { .. }
        | EngineEvent::AbilitiesNegatedEachOther { .. }
        | EngineEvent::EnergyDiscarded { .. }
        | EngineEvent::Switched { .. }
        | EngineEvent::StadiumUsed { .. }
        | EngineEvent::Retreat { .. }
        | EngineEvent::AttackUsed { .. }
        | EngineEvent::AttackCopied { .. }
        | EngineEvent::Damaged { .. }
        | EngineEvent::DamageCountersPlaced { .. }
        | EngineEvent::Healed { .. }
        | EngineEvent::DamageCountersRemoved { .. }
        | EngineEvent::DamageCountersMoved { .. }
        | EngineEvent::EffectsCleared { .. }
        | EngineEvent::EffectCoinFlipped { .. }
        | EngineEvent::ConditionApplied { .. }
        | EngineEvent::ConditionRecovered { .. }
        | EngineEvent::ConditionCoinFlipped { .. }
        | EngineEvent::KnockedOut { .. }
        | EngineEvent::TurnEnded { .. }
        | EngineEvent::TiebreakStarted { .. }
        | EngineEvent::GameEnded { .. } => Vec::new(),
    }
}

fn remove(cards: &mut Vec<CardIdx>, card: CardIdx) -> Result<(), String> {
    let at = cards
        .iter()
        .position(|&c| c == card)
        .ok_or("山札に無いカードが山札から動いた")?;
    cards.remove(at);
    Ok(())
}

fn same_cards(a: &[CardIdx], b: &[CardIdx]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort_unstable();
    b.sort_unstable();
    a == b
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

fn pick_token(state: &GameState, chooser: PlayerId, choice: Choice) -> Option<String> {
    let Choice::Card(card) = choice else {
        return None;
    };
    card_token(state, chooser, card)
}

fn prize_slot(choice: Choice) -> Option<u8> {
    if let Choice::PrizeSlot(slot) = choice {
        Some(slot)
    } else {
        None
    }
}

/// 効果の中とコストで選ぶカードを、選ぶプレイヤーから見た場所で書く（README の「選ぶカードの
/// 書き方」）。相手のものには `o` を前に付ける。場のポケモンは位置、付いているカードは
/// `<種類>:<位置>:<ID>`、ほかは `<領域>:<ID>`。
fn card_token(state: &GameState, chooser: PlayerId, card: CardIdx) -> Option<String> {
    let id = ids(state, &[card]).first()?.0;
    for owner in PlayerId::ALL {
        let o = if owner == chooser { "" } else { "o" };
        let zones = state.zones(owner);
        let piles = [
            ("deck", zones.deck()),
            ("hand", zones.hand()),
            ("discard", zones.discard()),
            ("lost_zone", zones.lost_zone()),
            ("prize", zones.prizes()),
            ("playing", zones.playing()),
        ];
        if let Some((name, _)) = piles.iter().find(|(_, cards)| cards.contains(&card)) {
            return Some(format!("{o}{name}:{id}"));
        }
        if zones.stadium() == Some(card) {
            return Some(format!("stadium:{id}"));
        }
        let field = zones.active().map(|a| (Pos::Active, a)).into_iter().chain(
            zones
                .bench()
                .iter()
                .enumerate()
                .map(|(i, b)| (Pos::Bench(i), b)),
        );
        for (pos, pokemon) in field {
            if pokemon.card() == card {
                return Some(format!("{o}{pos}"));
            }
            let attached = [
                ("energy", pokemon.energies()),
                ("tool", pokemon.tools()),
                ("evolved", pokemon.evolved_from()),
                ("united", pokemon.united_with()),
            ];
            if let Some((name, _)) = attached.iter().find(|(_, cards)| cards.contains(&card)) {
                return Some(format!("{o}{name}:{pos}:{id}"));
            }
        }
    }
    None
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
        // たねポケモンもトレーナーズも、C++ 版は手札のカードを出す同じ選択肢にする。
        Choice::PlayBasic { card } | Choice::Play { card } => Action::Play(id(card)?),
        Choice::Evolve { card, target } => {
            Action::Evolve(id(card)?, pos_of(state, player, target)?)
        }
        Choice::Attach { energy, to } => Action::Attach(id(energy)?, pos_of(state, player, to)?),
        Choice::AttachTool { tool, to } => Action::Tool(id(tool)?, pos_of(state, player, to)?),
        Choice::UseAbility { pokemon, .. } => Action::Ability(pos_of(state, player, pokemon)?),
        Choice::DiscardFossil { pokemon } => Action::DiscardFossil(pos_of(state, player, pokemon)?),
        Choice::UseStadium => Action::Stadium,
        Choice::Attack { attack } => Action::Attack(attack),
        Choice::AttackOf { card, attack } => Action::AttackOf(id(card)?, attack),
        Choice::BenchAttack {
            pokemon,
            of,
            attack,
        } => {
            let pos = pos_of(state, player, pokemon)?;
            Action::BenchAttack(pos, id(of.unwrap_or(pokemon))?, attack)
        }
        Choice::Retreat => Action::Retreat,
        Choice::EndTurn => Action::End,
        Choice::GoFirst
        | Choice::GoSecond
        | Choice::Count(_)
        | Choice::Card(_)
        | Choice::PrizeSlot(_)
        | Choice::Done
        | Choice::Yes
        | Choice::No
        | Choice::Option(_)
        | Choice::Number(_)
        | Choice::UseInDiscard { .. }
        | Choice::PlayTogether { .. }
        | Choice::PlayTurned { .. }
        | Choice::OtherNumber
        | Choice::HandSign(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::DeckPool;
    use crate::testing::{all_ids, sample_db, trainer_deck};

    fn settings(seed: u64, max_decisions: u32) -> Settings {
        Settings {
            seed,
            max_decisions,
            rules: RuleSet::Official,
        }
    }

    fn record_with(decks: &Decks<'_>, db: &Arc<CardDb>, seed: u64, games: u64) -> Vec<Recorded> {
        (0..games)
            .map(|i| record(db, decks, settings(seed, 10_000), i))
            .collect()
    }

    fn record_sample(seed: u64, games: u64) -> Vec<Recorded> {
        let db = Arc::new(sample_db());
        let allowed: BTreeSet<CardId> = all_ids(&db);
        let decks = Decks::Random(DeckPool::new(&db, &allowed).unwrap());
        record_with(&decks, &db, seed, games)
    }

    fn record_trainers(seed: u64, games: u64) -> Vec<Recorded> {
        let db = Arc::new(sample_db());
        record_with(&Decks::Files(vec![trainer_deck()]), &db, seed, games)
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

    fn no_failures(recorded: &[Recorded]) {
        assert!(
            recorded
                .iter()
                .all(|r| !matches!(r, Recorded::Skipped(_, Skip::Failed(_)))),
            "{recorded:?}"
        );
    }

    #[test]
    fn games_are_recorded_or_skipped_for_mulligans_only() {
        let recorded = record_sample(1, 100);
        no_failures(&recorded);
        assert!(games(&recorded).len() > 30);
        assert!(
            recorded
                .iter()
                .any(|r| matches!(r, Recorded::Skipped(_, Skip::Mulligan)))
        );
    }

    /// 互換モードでは、引き直しの起きた対戦も除かず、追加で引く枚数を記録する。
    #[test]
    fn compat_mode_records_mulligans() {
        let db = Arc::new(sample_db());
        let decks = Decks::Files(vec![trainer_deck()]);
        let settings = Settings {
            rules: RuleSet::CabtCompatible,
            ..settings(1, 10_000)
        };
        let recorded: Vec<Recorded> = (0..60).map(|i| record(&db, &decks, settings, i)).collect();
        let games = games(&recorded);
        assert_eq!(games.len(), recorded.len(), "{recorded:?}");
        assert!(games.iter().any(|game| {
            game.events
                .iter()
                .any(|e| matches!(e, Event::DrawCount(..)))
                && game.expected.iter().any(|l| l.contains(" draw_count "))
        }));
    }

    #[test]
    fn same_seed_gives_same_record() {
        assert_eq!(record_sample(5, 10), record_sample(5, 10));
        assert_eq!(record_trainers(5, 10), record_trainers(5, 10));
    }

    /// 判断の数の上限は、エンジンの設定で打ち切る。
    #[test]
    fn the_decision_limit_is_the_engines() {
        let db = Arc::new(sample_db());
        let allowed: BTreeSet<CardId> = all_ids(&db);
        let decks = Decks::Random(DeckPool::new(&db, &allowed).unwrap());
        let limited: Vec<Recorded> = (0..10)
            .map(|i| record(&db, &decks, settings(1, 3), i))
            .collect();
        assert!(limited.iter().any(|r| matches!(
            r,
            Recorded::Skipped(_, Skip::Failed(reason)) if reason.contains("DecisionLimit")
        )));
        assert!(limited.iter().all(|r| !matches!(r, Recorded::Game(_))));
    }

    /// 記録は決まった順の行で始まり、切った直後の並びはそのときの山札の並べ替えで、判断の数と
    /// 観測の番号が合う。
    #[test]
    fn records_are_well_formed() {
        let mut recorded = record_sample(2, 60);
        recorded.extend(record_trainers(2, 60));
        for game in games(&recorded) {
            let [
                Event::Game(index),
                Event::Deck(PlayerId::P0, deck0),
                Event::Deck(PlayerId::P1, deck1),
                ..,
            ] = game.events.as_slice()
            else {
                panic!("{:?}", game.events);
            };
            assert_eq!(*index, game.index);
            // 準備で両者が 1 回ずつ切る。先攻・後攻を決めたあと、バトル場に出す前。
            let mut shuffles: Vec<(PlayerId, &Vec<CardId>)> = game
                .events
                .iter()
                .take_while(|e| !matches!(e, Event::Active(..)))
                .filter_map(|e| {
                    if let Event::Shuffle(player, order) = e {
                        Some((*player, order))
                    } else {
                        None
                    }
                })
                .collect();
            shuffles.sort_by_key(|&(player, _)| p(player));
            let [(PlayerId::P0, order0), (PlayerId::P1, order1)] = shuffles.as_slice() else {
                panic!("{:?}", game.events);
            };
            for (deck, order) in [(deck0, order0), (deck1, order1)] {
                let (mut deck, mut order) = (deck.clone(), (*order).clone());
                deck.sort_unstable();
                order.sort_unstable();
                assert_eq!(deck, order);
            }
            assert_eq!(game.events.last(), Some(&Event::End));
            let decisions = game
                .events
                .iter()
                .filter(|e| crate::compare::is_decision(e))
                .count();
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

    /// トレーナーズのあるデッキでは、効果の中とコストで選ぶカード、効果のコイン、番の中で
    /// 山札を切った並びを記録する。
    #[test]
    fn trainer_games_record_picks_coins_and_shuffles() {
        let recorded = record_trainers(4, 60);
        no_failures(&recorded);
        let games = games(&recorded);
        assert!(games.len() > 20);
        let events = || games.iter().flat_map(|g| &g.events);
        let lines = || games.iter().flat_map(|g| &g.expected);
        assert!(events().any(|e| matches!(e, Event::Coin(_))));
        assert!(events().any(|e| matches!(e, Event::Main(_, Action::Play(CardId(202))))));
        // ハイパーボールのコストは手札、探すのは山札のカード。
        assert!(events().any(
            |e| matches!(e, Event::Pick(_, tokens) if tokens.iter().any(|t| t.starts_with("hand:")))
        ));
        assert!(events().any(
            |e| matches!(e, Event::Pick(_, tokens) if tokens.iter().any(|t| t.starts_with("deck:")))
        ));
        assert!(lines().any(|l| l.contains(" pick ")));
        // 準備の 2 回のほかにも切る。
        let shuffles = events().filter(|e| matches!(e, Event::Shuffle(..))).count();
        assert!(shuffles > 2 * games.len(), "{shuffles}");
    }

    /// テスト用の、本物のカードの見え方。準備で引いたカードの出来事から取る。
    fn views() -> Vec<ptcg_engine::CardView> {
        let db: Arc<CardDb> = Arc::new(sample_db());
        let mut state = GameState::new(db, [trainer_deck(), trainer_deck()], [7; 32]).unwrap();
        let StepResult::Decision(decision) = state.step() else {
            panic!("先攻・後攻を選ばない");
        };
        state.apply(decision.choices()[0]).unwrap();
        let _ = state.step();
        state
            .take_events()
            .events()
            .filter_map(|e| {
                if let EngineEvent::CardMoved { card, .. } = e {
                    Some(card)
                } else {
                    None
                }
            })
            .take(5)
            .collect()
    }

    fn moved(card: ptcg_engine::CardView, from: Zone, to: Zone) -> EngineEvent {
        EngineEvent::CardMoved {
            card,
            from: Location::new(PlayerId::P0, from),
            to: Location::new(PlayerId::P0, to),
        }
    }

    /// 手札を山札にもどして切り、上から引いた並びを、今の山札から逆にたどって組み立てる。
    #[test]
    fn shuffled_order_puts_drawn_cards_back_on_top() {
        let [a, b, c, d, e] = views()[..] else {
            panic!("カードが足りない");
        };
        let idx =
            |cards: &[ptcg_engine::CardView]| cards.iter().map(|c| c.idx()).collect::<Vec<_>>();
        let shuffle = EngineEvent::DeckShuffled {
            player: PlayerId::P0,
        };
        let events = [
            moved(d, Zone::Hand, Zone::Deck),
            moved(e, Zone::Hand, Zone::Deck),
            shuffle,
            moved(e, Zone::Deck, Zone::Hand),
            moved(a, Zone::Deck, Zone::Hand),
            // 相手の山札の出来事は見ない。
            EngineEvent::DeckShuffled {
                player: PlayerId::P1,
            },
        ];
        let orders =
            shuffled_orders(PlayerId::P0, &idx(&[a, b, c]), &idx(&[d, b, c]), &events).unwrap();
        assert_eq!(orders, [idx(&[d, b, c, a, e])]);
        // 1 つの step で 2 回切ると、前のほうは次に切るまでに引いたカードだけを上に置く。
        let events = [
            shuffle,
            moved(c, Zone::Deck, Zone::Hand),
            shuffle,
            moved(b, Zone::Deck, Zone::Discard),
        ];
        let orders = shuffled_orders(PlayerId::P0, &idx(&[a, b, c]), &idx(&[a]), &events).unwrap();
        assert_eq!(orders, [idx(&[a, b, c]), idx(&[a, b])]);
        // 2 回切る間に上から見たカードも、上に置く。
        let seen = |card: ptcg_engine::CardView| EngineEvent::CardRevealed {
            card,
            owner: PlayerId::P0,
            to: PlayerId::P1,
        };
        let events = [shuffle, seen(b), seen(a), shuffle];
        let deck = idx(&[a, b, c]);
        let orders = shuffled_orders(PlayerId::P0, &deck, &deck, &events).unwrap();
        assert_eq!(orders, [idx(&[c, a, b]), deck]);
        // 切らずにもどしたあとの並びも、引いたカードを上に置いて組み立てる。
        let events = [
            moved(d, Zone::Hand, Zone::Deck),
            moved(c, Zone::Deck, Zone::Hand),
        ];
        let order = put_back_order(PlayerId::P0, &idx(&[d, a, b]), &events);
        assert_eq!(order, Some(idx(&[d, a, b, c])));
        assert_eq!(left_hand(PlayerId::P0, &events), idx(&[d]));
        assert_eq!(put_back_order(PlayerId::P0, &idx(&[a]), &events[1..]), None);
        // 出来事で追えない山札は記録にしない。
        assert!(shuffled_orders(PlayerId::P0, &idx(&[a, b, c]), &idx(&[a]), &events[..2]).is_err());
    }
}
