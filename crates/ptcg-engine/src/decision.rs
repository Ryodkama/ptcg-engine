//! 判断の受け渡しに使う型。`step` が返す判断待ちと、`apply` が受け取る選択。
//!
//! 形は docs/design-decisions.md の 2〜4 章、6 章に従う。外へは `ptcg-api` が公開する。
//! 判断を作る処理と選択を受けたあとの処理は、処理のスタック（`stack`）が持つ。

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{AttackIndex, CardIdx, PlayerId};

/// `step` の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepResult {
    /// プレイヤーの判断を待っている。`apply` で答える。
    Decision(PendingDecision),
    /// 偶然の結果を外から与えるのを待っている。偶然を外から与えるモードのときだけ返す。
    Chance(ChanceNode),
    /// 対戦が終わった。
    Finished(Outcome),
}

/// 判断待ち。答えるプレイヤーと、選べるもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingDecision {
    player: PlayerId,
    kind: DecisionKind,
    choices: Vec<Choice>,
    picks: Picks,
}

impl PendingDecision {
    /// `choices` が空なら `None`。空の判断は答えようがないので作らない。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "判断を出すルールのフレーム（#15 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn new(
        player: PlayerId,
        kind: DecisionKind,
        choices: Vec<Choice>,
        picks: Picks,
    ) -> Option<Self> {
        if choices.is_empty() {
            return None;
        }
        Some(Self {
            player,
            kind,
            choices,
            picks,
        })
    }

    /// 答えるプレイヤー。
    #[must_use]
    pub fn player(&self) -> PlayerId {
        self.player
    }

    /// 何を決めるのか。
    #[must_use]
    pub fn kind(&self) -> DecisionKind {
        self.kind
    }

    /// 選べるもの。空にはならない。1 つだけでも判断として返す（飛ばすかは呼び出す側が決める）。
    #[must_use]
    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// 1 つずつ選ぶ判断の進み具合。
    #[must_use]
    pub fn picks(&self) -> Picks {
        self.picks
    }

    /// `choice` が選べるものに含まれるか。`apply` の検証はこれだけで行う。
    pub(crate) fn offers(&self, choice: Choice) -> bool {
        self.choices.contains(&choice)
    }
}

/// 1 つずつ選ぶ判断の進み具合。
///
/// 1 つ選ぶたびに同じ種類の判断がもう一度来て、`picked` が 1 つ増える。
/// `picked >= min` なら選択肢に [`Choice::Done`] が入る。
/// `picked == max` になるか、選べるものが無くなると、判断は自動で終わる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picks {
    picked: u8,
    min: u8,
    max: u8,
}

impl Picks {
    /// 1 つだけ選ぶ判断。
    pub const ONE: Picks = Picks {
        picked: 0,
        min: 1,
        max: 1,
    };

    /// まだ何も選んでいない、`min` 以上 `max` 以下を選ぶ判断。`min > max` なら `None`。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "1 つずつ選ぶ判断を作るルール（#15 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn new(min: u8, max: u8) -> Option<Self> {
        (min <= max).then_some(Self {
            picked: 0,
            min,
            max,
        })
    }

    /// これまでに選んだ数。
    #[must_use]
    pub fn picked(self) -> u8 {
        self.picked
    }

    /// 選ぶ数の最小。
    #[must_use]
    pub fn min(self) -> u8 {
        self.min
    }

    /// 選ぶ数の最大。
    #[must_use]
    pub fn max(self) -> u8 {
        self.max
    }

    /// 選べるもの（選んだものを除いた残り）から、判断の選択肢を作る。
    /// 判断が自動で終わるときは `None`。
    ///
    /// 選択肢の一覧と `apply` の検証を同じものから作るため、1 つずつ選ぶ判断はみなこれを通す。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "1 つずつ選ぶ判断を作るルール（#15 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn choices(self, mut remaining: Vec<Choice>) -> Option<Vec<Choice>> {
        if self.picked >= self.max || remaining.is_empty() {
            return None;
        }
        if self.picked >= self.min {
            remaining.push(Choice::Done);
        }
        Some(remaining)
    }

    /// 1 つ選んだあとの進み具合。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "1 つずつ選ぶ判断を作るルール（#15 以降）ができるまでは、テストからだけ使う"
        )
    )]
    #[must_use]
    pub(crate) fn after_pick(self) -> Self {
        Self {
            // choices が max に達したら None を返すので、max を超えて選ぶことはない。
            picked: self.picked.saturating_add(1).min(self.max),
            ..self
        }
    }
}

/// 何を決める判断か。文脈も持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionKind {
    /// コインに勝った側が、先攻か後攻かを選ぶ。
    ChooseTurnOrder,
    /// 相手の引き直しの回数まで、追加で引く枚数を選ぶ。
    MulliganExtraDraw {
        /// 引ける枚数の最大。
        max: u8,
    },
    /// 準備で、バトル場に出すたねポケモンを選ぶ。
    SetupActive,
    /// 準備で、ベンチに出すたねポケモンを 1 つずつ選ぶ。
    SetupBench,
    /// 番の中の行動を選ぶ。
    MainAction,
    /// にげるためにトラッシュするエネルギーを 1 つずつ選ぶ。
    RetreatEnergy {
        /// にげるためのエネルギーの数。
        cost: u8,
    },
    /// ベンチからバトル場に出すポケモンを選ぶ。
    NewActive {
        /// 出す理由。
        reason: NewActiveReason,
    },
    /// とるサイドを 1 枚ずつ位置で選ぶ。
    TakePrize {
        /// とる枚数。
        count: u8,
    },
}

/// 新しいバトルポケモンを出す理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewActiveReason {
    /// にげた。
    Retreat,
    /// バトルポケモンがきぜつした。
    KnockedOut,
}

/// 判断への答え。判断の選択肢のどれか 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Choice {
    /// 先攻を選ぶ。
    GoFirst,
    /// 後攻を選ぶ。
    GoSecond,
    /// 数（追加で引く枚数など）。
    Count(u8),
    /// 1 枚のカード（バトル場・ベンチに出す、トラッシュするエネルギー、など）。
    Card(CardIdx),
    /// サイドの何番目か。サイドは裏向きなので、カードではなく位置で選ぶ。
    PrizeSlot(u8),
    /// たねポケモンをベンチに出す。
    PlayBasic {
        /// 出すたねポケモン。
        card: CardIdx,
    },
    /// 進化させる。
    Evolve {
        /// 進化先のカード。
        card: CardIdx,
        /// 進化させる場のポケモン。
        target: CardIdx,
    },
    /// エネルギーをつける。
    Attach {
        /// つけるエネルギー。
        energy: CardIdx,
        /// つける先のポケモン。
        to: CardIdx,
    },
    /// にげる。このあとトラッシュするエネルギーと、新しいバトルポケモンの判断が続く。
    Retreat,
    /// ワザを使う。
    Attack {
        /// バトルポケモンのワザの並び順。
        attack: AttackIndex,
    },
    /// 番を終える。
    EndTurn,
    /// 1 つずつ選ぶ判断を終える。
    Done,
}

/// 不正な選択。どちらのときも、状態は変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChoiceError {
    /// 判断待ちではない。先に `step` を呼ぶ。
    NotWaiting,
    /// 今の選択肢に無い。
    NotOffered(Choice),
}

impl fmt::Display for ChoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChoiceError::NotWaiting => write!(f, "判断待ちではない"),
            ChoiceError::NotOffered(choice) => write!(f, "{choice:?} は今の選択肢に無い"),
        }
    }
}

impl std::error::Error for ChoiceError {}

/// 偶然の分岐。呼び出す側が `outcomes` のどれかを与える。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChanceNode {
    kind: ChanceKind,
    outcomes: Vec<ChanceOutcome>,
}

impl ChanceNode {
    /// 何の偶然か。
    #[must_use]
    pub fn kind(&self) -> ChanceKind {
        self.kind
    }

    /// 起こりうる結果。
    #[must_use]
    pub fn outcomes(&self) -> &[ChanceOutcome] {
        &self.outcomes
    }
}

/// 偶然の種類。山札を切る、無作為に選ぶ、は分岐にしないので、コインだけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChanceKind {
    /// コインを投げる。
    Coin,
}

/// 偶然の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChanceOutcome {
    /// オモテ。
    Heads,
    /// ウラ。
    Tails,
}

/// 対戦の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    /// 勝った。
    Win(PlayerId),
    /// 引き分け。
    Draw,
    /// 勝敗が決まらないまま打ち切った。引き分けと分けて数える。
    Aborted(AbortReason),
}

/// 対戦を打ち切った理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbortReason {
    /// 処理のスタックが空になったのに、勝敗が決まっていない。ルールの処理の不具合。
    NoFrame,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(raw: &[u16]) -> Vec<Choice> {
        raw.iter().map(|&i| Choice::Card(CardIdx(i))).collect()
    }

    #[test]
    fn done_is_offered_only_after_min_picks() {
        let picks = Picks::new(1, 3).unwrap();
        assert_eq!(picks.choices(cards(&[0, 1])), Some(cards(&[0, 1])));
        let picks = picks.after_pick();
        assert_eq!(
            picks.choices(cards(&[1])),
            Some(vec![Choice::Card(CardIdx(1)), Choice::Done])
        );
    }

    #[test]
    fn zero_min_offers_done_from_the_start() {
        let picks = Picks::new(0, 5).unwrap();
        assert_eq!(
            picks.choices(cards(&[0])),
            Some(vec![Choice::Card(CardIdx(0)), Choice::Done])
        );
    }

    #[test]
    fn picking_ends_at_max() {
        // にげるのコストが 2 なら、2 つ選ぶと終わり、Done は出ない。
        let picks = Picks::new(2, 2).unwrap();
        assert_eq!(picks.choices(cards(&[0, 1, 2])), Some(cards(&[0, 1, 2])));
        let picks = picks.after_pick();
        assert_eq!(picks.choices(cards(&[1, 2])), Some(cards(&[1, 2])));
        let picks = picks.after_pick();
        assert_eq!(picks.picked(), 2);
        assert_eq!(picks.choices(cards(&[2])), None);
    }

    #[test]
    fn picking_ends_when_nothing_is_left() {
        let picks = Picks::new(0, 5).unwrap();
        assert_eq!(picks.choices(Vec::new()), None);
    }

    #[test]
    fn min_greater_than_max_is_rejected() {
        assert_eq!(Picks::new(3, 2), None);
    }

    #[test]
    fn empty_choices_do_not_make_a_decision() {
        assert_eq!(
            PendingDecision::new(
                PlayerId::P0,
                DecisionKind::SetupActive,
                Vec::new(),
                Picks::ONE
            ),
            None
        );
    }
}
