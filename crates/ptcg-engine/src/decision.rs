//! 判断の受け渡しに使う型。`step` が返す判断待ちと、`apply` が受け取る選択。
//!
//! 形は docs/design-decisions.md の 2〜4 章、6 章に従う。外へは `ptcg-api` が公開する。
//! 判断を作る処理と選択を受けたあとの処理は、処理のスタック（`stack`）が持つ。

use std::fmt;

use std::sync::Arc;

use serde::{Deserialize, Serialize, Serializer};

use crate::effect::CustomId;
use crate::ids::{AbilityIndex, AttackIndex, CardId, CardIdx, CardName, PlayerId};
use crate::state::ZoneError;
use crate::trigger::TriggerTiming;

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
///
/// 復元のときも [`PendingDecision::new`] と同じ条件で確かめ、選択肢が空なら拒む。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedPendingDecision")]
pub struct PendingDecision {
    player: PlayerId,
    kind: DecisionKind,
    /// 状態が覚えておき、返すたびと状態の複製のたびに写すので、共有する。
    #[serde(serialize_with = "serialize_choices")]
    choices: Arc<[Choice]>,
    picks: Picks,
}

/// serde の `rc` の機能を使わずに、共有した列を中身のまま保存する。
fn serialize_choices<S: Serializer>(
    choices: &Arc<[Choice]>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    choices.as_ref().serialize(serializer)
}

/// 復元の途中の形。名前を `PendingDecision` にそろえ、保存と復元で同じ形にする。
#[derive(Deserialize)]
#[serde(rename = "PendingDecision")]
struct UncheckedPendingDecision {
    player: PlayerId,
    kind: DecisionKind,
    choices: Vec<Choice>,
    picks: Picks,
}

impl TryFrom<UncheckedPendingDecision> for PendingDecision {
    type Error = &'static str;

    fn try_from(raw: UncheckedPendingDecision) -> Result<Self, Self::Error> {
        Self::new(raw.player, raw.kind, raw.choices, raw.picks).ok_or("判断の選択肢が空")
    }
}

impl PendingDecision {
    /// `choices` が空なら `None`。空の判断は答えようがないので作らない。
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
            choices: choices.into(),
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
///
/// 復元のときは `min <= max` と `picked <= max` を確かめ、破れていれば拒む。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedPicks")]
pub struct Picks {
    picked: u8,
    min: u8,
    max: u8,
}

/// 復元の途中の形。
#[derive(Deserialize)]
#[serde(rename = "Picks")]
struct UncheckedPicks {
    picked: u8,
    min: u8,
    max: u8,
}

impl TryFrom<UncheckedPicks> for Picks {
    type Error = &'static str;

    fn try_from(raw: UncheckedPicks) -> Result<Self, Self::Error> {
        let picks = Self::new(raw.min, raw.max).ok_or("選ぶ数の最小が最大より大きい")?;
        if raw.picked > raw.max {
            return Err("選んだ数が最大より大きい");
        }
        Ok(Self {
            picked: raw.picked,
            ..picks
        })
    }
}

impl Picks {
    /// 1 つだけ選ぶ判断。
    pub const ONE: Picks = Picks {
        picked: 0,
        min: 1,
        max: 1,
    };

    /// まだ何も選んでいない、`min` 以上 `max` 以下を選ぶ判断。`min > max` なら `None`。
    pub(crate) fn new(min: u8, max: u8) -> Option<Self> {
        (min <= max).then_some(Self {
            picked: 0,
            min,
            max,
        })
    }

    /// まだ何も選んでいない、ちょうど `count` 個を選ぶ判断。
    pub(crate) const fn exactly(count: u8) -> Self {
        Self {
            picked: 0,
            min: count,
            max: count,
        }
    }

    /// もう `picked` 個を選んだ進み具合。`max` を超えるなら `None`。
    pub(crate) fn with_picked(self, picked: u8) -> Option<Self> {
        (picked <= self.max).then_some(Self { picked, ..self })
    }

    /// まだ何も選んでいない、0 以上 `max` 以下を選ぶ判断。
    pub(crate) const fn up_to(max: u8) -> Self {
        Self {
            picked: 0,
            min: 0,
            max,
        }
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
    pub(crate) fn choices(self, mut remaining: Vec<Choice>) -> Option<Vec<Choice>> {
        if self.picked >= self.max || remaining.is_empty() {
            return None;
        }
        if self.picked >= self.min {
            remaining.push(Choice::Done);
        }
        Some(remaining)
    }

    /// これから選べる数を、多くても `remaining` にした進み具合。
    #[must_use]
    pub(crate) fn capped(self, remaining: u8) -> Self {
        let max = self.max.min(self.picked.saturating_add(remaining));
        Self {
            max,
            min: self.min.min(max),
            ..self
        }
    }

    /// 1 つ選んだあとの進み具合。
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
    /// 先攻と後攻を決める前に、使えば先攻になるカードを、デッキから使うか。[`Choice::Yes`] で使う。
    FirstTurnCard,
    /// 相手の引き直しの回数まで、追加で引く枚数を選ぶ。
    MulliganExtraDraw {
        /// 引ける枚数の最大。
        max: u8,
    },
    /// 準備で、手札にたねポケモンが無く、バトル場にだけ出せるカードがあるとき、引き直すかを選ぶ（公式 Q&A の
    /// エースバーン「しゅんぱつりょく」）。
    Mulligan,
    /// 準備で、バトル場に出すポケモンを選ぶ。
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
    /// ベンチの数が減ったので、トラッシュする自分のベンチポケモンを 1 匹ずつ選ぶ。
    TrimBench {
        /// トラッシュする数。
        count: u8,
    },
    /// つけられる「ポケモンのどうぐ」の枚数が減ったので、トラッシュする、ポケモン 1 匹についているどうぐを
    /// 1 枚ずつ選ぶ。
    TrimTools {
        /// トラッシュする枚数。
        count: u8,
    },
    /// とるサイドを 1 枚ずつ位置で選ぶ。
    TakePrize {
        /// とる枚数。
        count: u8,
    },
    /// トレーナーズか特性を使うためか、エネルギーを手札からつけるためにトラッシュするカードを、1 枚ずつ選ぶ。
    UseCost {
        /// 使うトレーナーズか、特性を持つポケモンか、つけるエネルギーのカード。
        source: CardIdx,
        /// トラッシュする枚数。
        count: u8,
    },
    /// 同じ時期に働く効果の残りから、次に行うものを出どころのカードの [`Choice::Card`] で選ぶ
    /// （docs/design-effects.md 6.1）。エネルギーをつけたあとは、それで使える特性の [`Choice::UseAbility`] も並ぶ。
    TriggerOrder {
        /// 効果が働く時期。
        timing: TriggerTiming,
    },
    /// ポケモンチェックで働く効果のうち、特殊状態を確かめる前に行うものを、出どころのカードの
    /// [`Choice::Card`] で 1 つずつ選ぶ。[`Choice::Done`] で特殊状態の確認に進み、残りはそのあとに
    /// 行う（上級ガイド p.14、docs/design-effects.md 7.1）。
    CheckupBefore,
    /// 番の中の行動のほかで得た機会の、宣言して使う特性を使うか。ワザの効果か、きぜつのあとに、
    /// ポケモンがベンチからバトル場に出たときなど。[`Choice::UseAbility`] で使い、[`Choice::Done`] で使わずに進む。
    /// 番の中で進化させたかベンチに出したときも、同じときに働く効果より先に使うかを聞く。このときは、使わなくても、
    /// その効果のあとで使える。手札の中身のせいで使えないときも、相手に分からないように [`Choice::Done`] だけで聞く。
    DeclaredAbility,
    /// 番のはじめに山札から引いたカードを、手札に加える前に使うか。[`Choice::UseAbility`] か [`Choice::Play`] で使い、
    /// [`Choice::Done`] で使わずに手札に加える。相手には、この判断を待っていることは分からない。
    DrawnCard {
        /// 引いたカード。
        card: CardIdx,
    },
    /// とったサイドのうち、手札に加える前に使えるカードを使うか。[`Choice::UseAbility`]、[`Choice::Play`]、
    /// [`Choice::Attach`] で 1 枚ずつ使い、[`Choice::Done`] で残りを手札に加える。相手には、この判断を待っていることは
    /// 分からない。
    TakenPrizes,
    /// ワザを 2 回連続で使えるポケモンが、2 回目のワザを使うか。[`Choice::Attack`] か
    /// [`Choice::AttackOf`] で使い、[`Choice::Done`] で番を終える。
    SecondAttack,
    /// 効果の中の判断。
    EffectChoice {
        /// 効果の出どころのカード（ワザを使うポケモン、使ったトレーナーズなど）。
        source: CardIdx,
        /// 何を選ぶか。
        prompt: EffectPrompt,
    },
}

/// 効果の中で何を選ぶか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectPrompt {
    /// カードを 1 枚ずつ選ぶ。[`Choice::Card`] で答える。
    Cards,
    /// 場のポケモンを 1 匹ずつ選ぶ。いちばん上のカードの [`Choice::Card`] で答える。
    Pokemon,
    /// 順番を、すべてを 1 つずつ選んで決める。先に選んだものから行う（カードなら置き、ポケモンなら
    /// コインを投げる）。[`Choice::Card`] で答え、ポケモンはいちばん上のカードで答える。
    Order,
    /// このワザとして使うワザを 1 つ選ぶ。[`Choice::AttackOf`] で答え、選ばなくてもよければ
    /// [`Choice::Done`] でも答える。
    Attack,
    /// 「のぞむなら」の部分を行うか。[`Choice::Yes`] か [`Choice::No`] で答える。
    YesNo,
    /// ワザの効果で投げたコインの結果をなくし、はじめから投げなおすか。[`Choice::Yes`] か [`Choice::No`] で答える。
    Reflip {
        /// オモテの数。
        heads: u32,
        /// ウラの数。
        tails: u32,
    },
    /// サイドを 1 枚ずつ選ぶ。オモテのサイドが選べないこともある。[`Choice::PrizeSlot`] で答える。
    Prize {
        /// サイドの持ち主。
        player: PlayerId,
    },
    /// 効果の中から 1 つを選ぶ。[`Choice::Option`] で答える。
    Option {
        /// 選べる効果の数。
        count: u8,
    },
    /// 名前を伝えられたポケモンの HP を答える。[`Choice::Number`] か [`Choice::OtherNumber`] で答える。
    ///
    /// 選択肢の数は、`name` の名前のカードにある HP で、名前だけから決まる。
    Hp {
        /// 伝えられた名前。
        name: CardName,
    },
    /// 相手がウラにして置いたポケモンのタイプを答える。[`Choice::Option`] で、
    /// [`EnergyType::ALL`](crate::catalog::EnergyType::ALL) の何番目かを答える。
    PokemonType,
    /// これから効果で投げるコインの結果を選ぶ。[`Choice::Option`] で、オモテなら 0、ウラなら 1 を答える。
    CoinFace,
    /// ジャンケンの手を選ぶ。[`Choice::HandSign`] で答える。
    ///
    /// 両者が同時に出すのと同じになるように、先に選んだ手は、両方が選び終えるまで相手に見せない。
    RockPaperScissors {
        /// 何回目か（1 から）。あいこのたびに増える。
        round: u32,
    },
}

/// ジャンケンの手。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HandSign {
    /// グー。
    Rock,
    /// チョキ。
    Scissors,
    /// パー。
    Paper,
}

impl HandSign {
    /// すべての手。
    pub const ALL: [HandSign; 3] = [HandSign::Rock, HandSign::Scissors, HandSign::Paper];

    /// `other` に勝つか。
    #[must_use]
    pub fn beats(self, other: HandSign) -> bool {
        matches!(
            (self, other),
            (HandSign::Rock, HandSign::Scissors)
                | (HandSign::Scissors, HandSign::Paper)
                | (HandSign::Paper, HandSign::Rock)
        )
    }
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
    /// たねポケモンか、手札から使う特性でベンチに出せるポケモンを、ベンチに出す。
    PlayBasic {
        /// 出すポケモン。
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
    /// 手札か、番のはじめに引いたグッズかサポートを使うか、手札のスタジアムを出す。
    Play {
        /// 使うカード。
        card: CardIdx,
    },
    /// 1 枚でも何枚か同時にでも使える手札のグッズを、何枚か同時に使う。同時に使えることは、相手には分からない。
    PlayTogether {
        /// 使うカードのうち、はじめの 1 枚。
        card: CardIdx,
    },
    /// 上下の向きを選んで出す手札のスタジアムを、上側に書かれた効果を相手に向けて出す。自分に向けるなら
    /// [`Choice::Play`]。
    PlayTurned {
        /// 出すスタジアム。
        card: CardIdx,
    },
    /// トラッシュにあるグッズかサポートの、トラッシュで使う効果を使うか、トラッシュのポケモン V-UNION を組み合わせて
    /// ベンチに出す。
    UseInDiscard {
        /// 使うカード。ポケモン V-UNION なら、いちばん上になるカード。
        card: CardIdx,
    },
    /// 手札のポケモンのどうぐをつける。
    AttachTool {
        /// つけるどうぐ。
        tool: CardIdx,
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
    /// `card` に書かれているワザを使う。バトルポケモンが、効果でほかのカードのワザも使えるときと、効果の中で
    /// 「〜が持つワザを1つ選び、このワザとして使う」とき。
    AttackOf {
        /// ワザが書かれているカード。
        card: CardIdx,
        /// そのカードの中の並び順。
        attack: AttackIndex,
    },
    /// ベンチのポケモンが、ベンチにいても使えるワザを使う。
    BenchAttack {
        /// ワザを使うベンチポケモン。
        pokemon: CardIdx,
        /// ほかのカードに書かれているワザなら、そのカード。
        of: Option<CardIdx>,
        /// ワザが書かれているカードの中の並び順。
        attack: AttackIndex,
    },
    /// 場か手札のポケモンの特性を使う。番の中の行動として使う起動の特性（docs/design-effects.md 2.4）と、
    /// 宣言して使う「〜したとき、1 回使える」特性（docs/design-effects.md 6.3）、手札にあるときに使う特性
    /// （[`Ability::activated_in_hand`](crate::Ability::activated_in_hand)）、サイドをとったときに使う特性
    /// （[`Ability::activated_as_prize`](crate::Ability::activated_as_prize)）、トラッシュにあるときと番のはじめに
    /// 引いたときに使う特性（[`UseFrom`](crate::UseFrom)）がある。
    UseAbility {
        /// 特性を持つ、場か手札かサイドかトラッシュのポケモン。どうぐに書かれている特性なら、そのどうぐ。BREAK進化ポケモンが
        /// 引きついだ特性なら、下に重なっている、引きつぐカード。
        pokemon: CardIdx,
        /// 特性の並び順。
        ability: AbilityIndex,
    },
    /// 場のスタジアムの、番ごとに 1 回使える効果を使う（「おたがいのプレイヤーは、自分の番ごとに
    /// 1回、〜してよい」）。場のスタジアムは 1 枚だけなので、カードを持たない。
    UseStadium,
    /// 自分の場の化石をトラッシュする（「自分の番の中でなら、場に出ているこのカードをトラッシュできる」）。
    DiscardFossil {
        /// トラッシュする化石。
        pokemon: CardIdx,
    },
    /// 番を終える。
    EndTurn,
    /// 1 つずつ選ぶ判断を終える。
    Done,
    /// 「のぞむなら」の部分を行う。
    Yes,
    /// 「のぞむなら」の部分を行わない。
    No,
    /// 効果の中から選ぶ 1 つ。並び順（0 から）。
    Option(u8),
    /// 数を答える。
    Number(u16),
    /// 選択肢の [`Choice::Number`] のどれでもない数を答える。必ず不正解になる。
    OtherNumber,
    /// ジャンケンで、この手を出す。
    HandSign(HandSign),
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
///
/// 復元のときは、`outcomes` が `kind` と合わなければ拒む（コインなら表と裏がちょうど 1 つずつ）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "UncheckedChanceNode")]
pub struct ChanceNode {
    kind: ChanceKind,
    outcomes: Vec<ChanceOutcome>,
}

/// 復元の途中の形。
#[derive(Deserialize)]
#[serde(rename = "ChanceNode")]
struct UncheckedChanceNode {
    kind: ChanceKind,
    outcomes: Vec<ChanceOutcome>,
}

impl TryFrom<UncheckedChanceNode> for ChanceNode {
    type Error = &'static str;

    fn try_from(raw: UncheckedChanceNode) -> Result<Self, Self::Error> {
        let count = |face| raw.outcomes.iter().filter(|&&o| o == face).count();
        let valid = match raw.kind {
            ChanceKind::Coin => {
                raw.outcomes.len() == 2
                    && count(ChanceOutcome::Heads) == 1
                    && count(ChanceOutcome::Tails) == 1
            }
        };
        if !valid {
            return Err("偶然の種類と結果が合わない");
        }
        Ok(Self {
            kind: raw.kind,
            outcomes: raw.outcomes,
        })
    }
}

impl ChanceNode {
    /// コインを 1 回投げる分岐。
    pub(crate) fn coin() -> Self {
        Self {
            kind: ChanceKind::Coin,
            outcomes: vec![ChanceOutcome::Heads, ChanceOutcome::Tails],
        }
    }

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

    /// `outcome` が起きる確率。探索の重みに使う値で、エンジンの計算には使わない。
    #[must_use]
    pub fn probability(&self, outcome: ChanceOutcome) -> f64 {
        match (self.kind, outcome) {
            (ChanceKind::Coin, ChanceOutcome::Heads | ChanceOutcome::Tails) => 0.5,
        }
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
    /// 判断待ちのフレームが、今の盤面で選択肢を作れない。ルールの処理の不具合。
    NoChoices,
    /// ルールの処理の中で、状態が食い違っていた。ルールの処理の不具合。
    Internal(InternalError),
    /// 答えた判断の数が、設定の上限（[`GameConfig::max_decisions`](crate::GameConfig::max_decisions)）に達した。
    /// ルールの処理の不具合とは限らない。引き分けと分けて数える（docs/design-runtime.md 3.2）。
    DecisionLimit,
    /// 1 回の `step` で、判断を挟まずに決まった回数を超えて処理が続いた。判断の無いトリガーの
    /// 連鎖のように、終わらない処理を止める。ルールの処理の不具合とは限らない（docs/design-runtime.md 3.2）。
    SpinLimit,
}

/// ルールの処理の中で見つけた、状態の食い違い。正しい処理では起きない。
///
/// panic せずに対戦を打ち切り、理由として [`AbortReason::Internal`] に入れる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InternalError {
    /// カードを動かせなかった。あるはずのカードが無い、置くはずの場所に空きが無い、など。
    Zone(ZoneError),
    /// フレームが、出していない選択を受け取った。
    UnexpectedChoice(Choice),
    /// 準備で、手札と山札にたねポケモンが 1 枚も無いのに引き直そうとした。
    NoBasicPokemon(PlayerId),
    /// 番の進行のフレームを処理するときに、番の情報が無かった。
    NotInTurn,
    /// 番の数があふれた。保存データを書き換えないと起きない。
    TurnOverflow,
    /// ワザを処理するときに、このプレイヤーのバトルポケモンがいなかった。
    NoActive(PlayerId),
    /// カードの定義に、このポケモンのワザとダメージ計算の定義が無かった。
    NoPokemonStats(CardId),
    /// ワザを使うポケモンに、この並び順のワザが無かった。
    NoAttack(AttackIndex),
    /// カードの定義に、効果の木が指すカード固有の処理が無かった。
    NoCustomEffect(CustomId),
    /// カードの定義に、使うトレーナーズの効果が無かった。
    NoTrainerEffect(CardId),
    /// 特性を使うポケモンに、この並び順の起動の特性が無かった。
    NoAbility(AbilityIndex),
}

impl From<ZoneError> for InternalError {
    fn from(error: ZoneError) -> Self {
        InternalError::Zone(error)
    }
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
    fn restoring_broken_picks_fails() {
        let restore = |value| serde_json::from_value::<Picks>(value);
        assert!(restore(serde_json::json!({ "picked": 0, "min": 3, "max": 2 })).is_err());
        assert!(restore(serde_json::json!({ "picked": 3, "min": 0, "max": 2 })).is_err());
        assert_eq!(
            restore(serde_json::json!({ "picked": 2, "min": 0, "max": 2 })).unwrap(),
            Picks::new(0, 2).unwrap().after_pick().after_pick()
        );
    }

    #[test]
    fn restoring_a_decision_without_choices_fails() {
        let decision = PendingDecision::new(
            PlayerId::P0,
            DecisionKind::SetupActive,
            vec![Choice::Card(CardIdx(0))],
            Picks::ONE,
        )
        .unwrap();
        let mut value = serde_json::to_value(&decision).unwrap();
        assert_eq!(
            serde_json::from_value::<PendingDecision>(value.clone()).unwrap(),
            decision
        );
        value["choices"] = serde_json::json!([]);
        assert!(serde_json::from_value::<PendingDecision>(value).is_err());
    }

    #[test]
    fn restoring_a_coin_without_exactly_heads_and_tails_fails() {
        for outcomes in [
            serde_json::json!([]),
            serde_json::json!(["Heads"]),
            serde_json::json!(["Heads", "Heads"]),
            serde_json::json!(["Heads", "Tails", "Tails"]),
        ] {
            let value = serde_json::json!({ "kind": "Coin", "outcomes": outcomes });
            assert!(serde_json::from_value::<ChanceNode>(value).is_err());
        }
        let value = serde_json::json!({ "kind": "Coin", "outcomes": ["Heads", "Tails"] });
        assert_eq!(
            serde_json::from_value::<ChanceNode>(value)
                .unwrap()
                .outcomes(),
            [ChanceOutcome::Heads, ChanceOutcome::Tails]
        );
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
