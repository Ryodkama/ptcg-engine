//! 探索用の状態の作り直し（docs/design-decisions.md 7.3）。
//!
//! 1 人のプレイヤーに見えるものだけを残した [`InformationSet`] を作り、そこから、見えないカードを仮定で
//! 埋めた状態を何度でも作る。情報を落とすのは [`GameState::information_set`] だけで、状態を作る側は
//! 元の状態を見ない。見えるものが同じ 2 つの状態からは、同じ [`InformationSet`] ができる。

mod assumption;
mod limits;
mod saved;
mod situation;

use std::fmt;

pub use assumption::{AssumedZone, Assumption, Contents, ZoneProblem};
use assumption::{sorted, subtract};
pub use limits::Excess;
pub use situation::{
    DeckCard, DeckCardGroup, DeckPlace, DeckSituation, DeclarableAbility, HandCard, HandSituation,
    KnockOutAttack, KnockOutSituation, LastAttackSituation, OpponentKnowledge, OpponentSide,
    OwnSide, PlayerEffectSituation, PlayerListenerSituation, PokemonEffectSituation,
    PokemonSituation, PrizeKnowledge, PrizePlace, PrizeSituation, PrizesTakenSituation, PublicSide,
    Scene, SeenCard, Situation, SituationError, SourceCard, TurnSituation, UsedAbilitySituation,
};

use crate::card::CardInstance;
use crate::decision::{DecisionKind, HandSign};
use crate::effect::{EffectFrame, ToldCard};
use crate::ids::{CardId, CardIdx, CardName, PlayerId};
use crate::observe::Observation;
use crate::rng::GameRng;
use crate::setup::{SetupFrame, goes_second};
use crate::stack::Frame;
use crate::state::GameState;
use crate::turn::TurnFrame;
use crate::zones::{FieldPokemon, PlayerZones};

/// 見えない相手のカードに、仮定で埋めるまで入れておくカード ID。
const UNKNOWN: CardId = CardId(0);

/// 引き直しが済んだ手札を無作為に作り直す回数の上限。たねポケモンが 60 枚に 1 枚でも、1 回で
/// 1 割は当たる。
const MAX_REDEALS: u32 = 200;

/// 1 人のプレイヤーに見えるものだけを残した対戦の様子。[`GameState::information_set`] で作る。
///
/// 見えないカードを仮定で埋めた状態を、[`InformationSet::determinize`] で何度でも作れる。1 つの判断で
/// 多くの状態を試すときは、これを 1 回だけ作って使い回す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InformationSet {
    me: PlayerId,
    /// 見えないカードを決まった順に並べ、相手の見えないカードの ID と乱数を消した状態。
    base: GameState,
    /// プレイヤー 0 と 1 の、見えないカードと、それを置く場所。
    hidden: [Hidden; 2],
    /// 相手のデッキにあると分かっているカード。ID の順。
    seen: Vec<CardId>,
    hand_rule: HandRule,
}

/// 1 人のプレイヤーのカードのうち見えないものと、それがあるかもしれない場所。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Hidden {
    /// どこにあるか分からないカード。添字の順。
    cards: Vec<CardIdx>,
    /// `cards` のうち、どのカードかも分からないもの。
    unidentified: Vec<CardIdx>,
    /// 裏向きの場のポケモンの、バトル場、ベンチの順での位置。
    face_down: Vec<usize>,
    /// 手札の、先頭に並べた分かっているカードの数。
    known_in_hand: usize,
    /// サイドにあると分かっているが、どの位置かは分からないカード。添字の順。
    known_prizes: Vec<CardIdx>,
    /// サイドの、何のカードか分からない位置。
    prize_slots: Vec<usize>,
    /// 山札にあると分かっているが、何枚目かは分からないカード。
    unplaced: Vec<CardIdx>,
    /// 位置の組だけが分かっている山札のカード。位置と、添字の順のカード。
    groups: Vec<(Vec<usize>, Vec<CardIdx>)>,
    /// 山札の、何のカードか分からない位置。組の位置は含まない。
    deck_slots: Vec<usize>,
}

/// 準備（上級ガイド p.14）か効果で相手が伝えたことから分かる、相手の手札の条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandRule {
    Any,
    HasBasic,
    NoBasic,
    /// 効果で相手が選び、中身を見せていないカードが、見えない手札のどれか。
    Told(ToldCard),
}

/// 探索用の状態を作れない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeterminizeError {
    /// 仮定したデッキに、カードの定義に無いカード ID がある。
    UndefinedCard(CardId),
    /// 仮定したデッキの枚数が、相手のデッキと違う。
    DeckSize {
        /// 相手のデッキの枚数。
        expected: usize,
        /// 仮定したデッキの枚数。
        actual: usize,
    },
    /// 相手が使っているのを見たカードが、仮定したデッキに無いか、足りない。
    MissingCard(CardId),
    /// 準備で相手が出したか、手札にあると伝えたたねポケモンを、仮定したデッキからは用意できない。
    /// 手札に無いと伝えたのに、たねポケモンでないカードが足りないときも含む。
    BasicPokemonMismatch,
    /// 相手が効果で名前を伝えた、手札のポケモンを、仮定したデッキからは用意できない。
    NamedCard(CardName),
    /// 相手が効果でウラにして置いた、手札のポケモンを、仮定したデッキからは用意できない。
    HiddenPokemon,
    /// 指定した所の中身が、分かっていることと合わない。
    Zone {
        /// 指定した所。
        zone: AssumedZone,
        /// 合わない理由。
        problem: ZoneProblem,
    },
    /// 解決中の効果が、このプレイヤーに分からないカードを選んで持っている。カードを知っていても、選ばれた
    /// ことを知らないときを含む。作り直すと効果の対象が変わるか、選んだカードが漏れるので扱わない。
    HiddenCardInEffect,
    /// 相手が、このプレイヤーに見えないカードから選んでいる途中。選べる数と、選べること自体から、
    /// 見えないカードが分かるので扱わない。
    HiddenChoice,
}

impl DeterminizeError {
    /// 相手が効果で選び、中身を見せていないカードを、仮定したデッキからは用意できない。
    fn no_told_card(told: ToldCard) -> Self {
        match told {
            ToldCard::Named(name) => DeterminizeError::NamedCard(name),
            ToldCard::Pokemon => DeterminizeError::HiddenPokemon,
        }
    }
}

impl fmt::Display for DeterminizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeterminizeError::UndefinedCard(id) => {
                write!(f, "仮定したデッキのカード ID {} は定義に無い", id.0)
            }
            DeterminizeError::DeckSize { expected, actual } => {
                write!(
                    f,
                    "仮定したデッキは {actual} 枚で、相手のデッキの {expected} 枚と違う"
                )
            }
            DeterminizeError::MissingCard(id) => {
                write!(
                    f,
                    "見えているカード ID {} が、仮定したデッキに足りない",
                    id.0
                )
            }
            DeterminizeError::BasicPokemonMismatch => {
                write!(
                    f,
                    "準備で相手が伝えたことと、仮定したデッキのたねポケモンが合わない"
                )
            }
            DeterminizeError::NamedCard(CardName(id)) => {
                write!(
                    f,
                    "相手が伝えた、カード ID {} と同じ名前のカードが、仮定したデッキに足りない",
                    id.0
                )
            }
            DeterminizeError::HiddenPokemon => {
                f.write_str("相手がウラにして置いたポケモンが、仮定したデッキに足りない")
            }
            DeterminizeError::Zone { zone, problem } => write!(f, "{zone}：{problem}"),
            DeterminizeError::HiddenCardInEffect => {
                write!(f, "解決中の効果が、見えないカードを持っている")
            }
            DeterminizeError::HiddenChoice => {
                write!(f, "相手が、見えないカードから選んでいる途中")
            }
        }
    }
}

impl std::error::Error for DeterminizeError {}

/// 探索用に作り直した状態でないので、乱数を決め直せない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotRebuilt;

impl fmt::Display for NotRebuilt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("探索用に作った状態ではない")
    }
}

impl std::error::Error for NotRebuilt {}

impl GameState {
    /// `me` に見えるものだけを残した対戦の様子を作る。
    ///
    /// 残すもの：公開の情報、`me` の手札、`me` が知っているカードとその山札の中の位置
    /// （[`Observation`](crate::Observation) に出るもの）、処理の途中の様子。
    /// 自分のデッキの中身は分かっているとする。
    ///
    /// 落とすもの：相手の手札と両者の山札・サイドの知らないカード、山札の並び、乱数（これから出る
    /// コインと切り方）、`me` の知らないカードについての相手の知識、取り出していない出来事、答えた判断の数
    /// （相手だけが聞かれた判断の有無から、見えないカードが分かるため）。
    ///
    /// # Errors
    ///
    /// 効果の途中で、見えないカードが関わっているとき：[`DeterminizeError::HiddenCardInEffect`]、
    /// [`DeterminizeError::HiddenChoice`]
    pub fn information_set(&self, me: PlayerId) -> Result<InformationSet, DeterminizeError> {
        let mut base = self.clone();
        // ふつうは変数に見えないカードは無いので、あるときだけ書き換える。
        if self.check_hidden_frames(me) == Err(DeterminizeError::HiddenCardInEffect) {
            for frame in base.frames_mut() {
                match frame {
                    Frame::Effect(effect) => effect.drop_unread_cards(self, me, &[]),
                    Frame::Attack(attack) => attack.drop_unread_cards(self, me),
                    Frame::Setup(_)
                    | Frame::Turn(_)
                    | Frame::KnockOut(_)
                    | Frame::Play(_)
                    | Frame::Trigger(_)
                    | Frame::Checkup(_) => {}
                    #[cfg(test)]
                    Frame::Test(_) => {}
                }
            }
        }
        base.check_hidden_frames(me)?;
        Ok(base.hide_from(me, &self.identified_cards()))
    }

    /// `me` に見えないものを落とす。処理の途中には、見えないカードが関わっていないとする。`identified` は、
    /// 見えない領域にあっても、何のカードか分かる相手のカード。
    fn hide_from(mut self, me: PlayerId, identified: &[CardIdx]) -> InformationSet {
        let opponent = me.opponent();
        let hidden = PlayerId::ALL.map(|owner| {
            let mut hidden = Hidden::find(&self, me, owner);
            if owner == opponent {
                hidden.unidentified = hidden.cards.clone();
                hidden
                    .unidentified
                    .retain(|card| !identified.contains(card));
            }
            hidden
        });
        let theirs = of(&hidden, opponent);
        let mut seen: Vec<CardId> = (0..=u16::MAX)
            .map(CardIdx)
            .zip(self.cards())
            .filter(|(idx, card)| {
                card.owner() == opponent && theirs.unidentified.binary_search(idx).is_err()
            })
            .map(|(_, card)| card.id())
            .collect();
        seen.sort_unstable();
        *self.rng_mut() = GameRng::from_seed([0; 32]);
        let hand_rule = self.hand_rule(me);
        let is_opponents_turn = self.turn().is_some_and(|turn| turn.player() == opponent);
        let mut forgot = false;
        for frame in self.frames_mut() {
            if let Frame::Setup(SetupFrame::OpeningHands { hands }) = frame {
                of_mut(hands, opponent).clear();
            }
            // 相手が引いたカードを使うかを聞かれていることは、見えない。番の中の行動を選んでいるのと同じに見える。
            if is_opponents_turn && matches!(frame, Frame::Turn(TurnFrame::Drawn { .. })) {
                *frame = Frame::Turn(TurnFrame::Main);
            }
            // 相手がとったサイドを使うかを聞かれていることも、見えない。
            if let Frame::KnockOut(knock_out) = frame {
                forgot |= knock_out.forget_usable_prizes(opponent);
            }
        }
        if forgot {
            self.stack_mut().resume_taken_prizes();
        }
        self.assume_first_sign(me, None);
        let stack = self.stack_mut();
        stack.set_rebuilt(false);
        // 相手が答えた数には、見えないカードがあるときだけ聞かれる判断が含まれる。
        stack.forget_answered();
        let (cards, zones) = self.cards_and_zones_mut();
        for card in &mut *cards {
            // 相手が位置を知っていることは、自分も位置を知っているカードについてだけ分かる。
            if !card.is_placed_by(me) {
                card.forget_position(opponent);
            }
        }
        // サイドは伏せてあるので、自分が中身を知っていても、相手が知っているかは、オモテのもののほかは
        // 分からない。
        for &card in zones.iter().flat_map(|zones| zones.prizes()) {
            if let Some(card) = cards.get_mut(card.as_usize())
                && !card.is_placed_by(opponent)
            {
                card.set_known(opponent, false);
            }
        }
        for &card in &theirs.unidentified {
            if let Some(card) = cards.get_mut(card.as_usize()) {
                card.assume(UNKNOWN);
            }
        }
        for (owner, hidden) in PlayerId::ALL.into_iter().zip(&hidden) {
            let zones = of_mut(zones, owner);
            // 自分の手札は、並びも見えているので変えない。
            if owner == opponent {
                Hidden::gather_known(cards, zones.hand_mut(), me);
            }
            hidden.place(cards, zones, owner, &hidden.cards, &mut |_| {});
        }
        InformationSet {
            me,
            base: self,
            hidden,
            seen,
            hand_rule,
        }
    }

    /// これから出るコインと、山札の切り方を、`seed` で決め直す。同じ状態の複製から、別々の続きを試すのに
    /// 使う。盤面と判断は変えない。
    ///
    /// # Errors
    ///
    /// [`InformationSet::determinize`] で作った状態か、その続きでないとき。本物の対戦の偶然は、始めたときの
    /// シードだけで決まるようにする。
    pub fn reseed(&mut self, seed: [u8; 32]) -> Result<(), NotRebuilt> {
        if !self.stack().is_rebuilt() {
            return Err(NotRebuilt);
        }
        *self.rng_mut() = GameRng::from_seed(seed);
        Ok(())
    }

    /// それぞれの山札とサイドのうち、持ち主に見えないカードだけを、`seed` で無作為に置き直す。1 人で動きを
    /// 確かめるとき、同じ場面から別の引きを試すのに使う。
    ///
    /// 手札、場、これから出るコイン、持ち主が知っているカードの領域と位置は変えない。相手だけが知っていた
    /// 山札とサイドのカードは、相手も知らないことにする。次に [`GameState::step`] を呼ぶと、同じ判断が出る。
    ///
    /// 番の中の行動を待っているときだけ行い、ほかでは何も変えずに `false` を返す。効果の途中では、山札の
    /// カードを選んでいることがあるため。
    pub fn shuffle_unseen(&mut self, seed: [u8; 32]) -> bool {
        let kind = self.pending_decision().map(|decision| decision.kind());
        if kind != Some(DecisionKind::MainAction) {
            return false;
        }
        let mut rng = GameRng::from_seed(seed);
        for owner in PlayerId::ALL {
            let mut hidden = Hidden::find(self, owner, owner);
            rng.shuffle(&mut hidden.cards);
            let (cards, zones) = self.cards_and_zones_mut();
            let zones = of_mut(zones, owner);
            for &card in zones.deck().iter().chain(zones.prizes()) {
                if let Some(card) = cards.get_mut(card.as_usize())
                    && !card.is_placed_by(owner)
                {
                    card.forget_position(owner.opponent());
                }
            }
            let mut mix = |cards: &mut [CardIdx]| rng.shuffle(cards);
            hidden.place(cards, zones, owner, &hidden.cards, &mut mix);
        }
        true
    }

    /// 今は見えない領域にあっても、記録か処理の途中から指されているので、何のカードか分かるカード。
    pub(crate) fn identified_cards(&self) -> Vec<CardIdx> {
        let mut cards = self.recorded_cards();
        cards.extend(self.frames().flat_map(public_cards));
        cards
    }

    /// 処理の途中に、`me` に見えないカードが関わっていないか。
    fn check_hidden_frames(&self, me: PlayerId) -> Result<(), DeterminizeError> {
        for frame in self.frames() {
            let (effect, hides_choice) = match frame {
                Frame::Effect(effect) => (Some(effect), false),
                Frame::Attack(attack) => (Some(attack.resolver()), false),
                Frame::Play(play) => (None, play.hides_choice_from(self, me)),
                Frame::KnockOut(knock_out) => (None, knock_out.hides_choice_from(me)),
                Frame::Setup(_) | Frame::Turn(_) | Frame::Trigger(_) | Frame::Checkup(_) => {
                    (None, false)
                }
                #[cfg(test)]
                Frame::Test(_) => (None, false),
            };
            if hides_choice || effect.is_some_and(|effect| effect.hides_choice_from(self, me)) {
                return Err(DeterminizeError::HiddenChoice);
            }
            if effect.is_some_and(|effect| effect.holds_card_hidden_from(self, me)) {
                return Err(DeterminizeError::HiddenCardInEffect);
            }
        }
        // 準備のベンチは、手札にたねポケモンが残っているときだけ聞かれる。引き直すかは、バトル場にだけ出せる
        // カードがあって、たねポケモンが無いときだけ聞かれる。先攻にするカードも、デッキにあるときだけ聞かれる。
        let asked = self.is_waiting()
            && matches!(
                self.frames().next(),
                Some(Frame::Setup(
                    SetupFrame::Bench { player, .. }
                        | SetupFrame::Announce { player }
                        | SetupFrame::FirstTurnCard { player, .. }
                )) if *player != me
            );
        if asked {
            return Err(DeterminizeError::HiddenChoice);
        }
        Ok(())
    }

    /// いちばん内側で解決している効果。
    fn resolving_effect(&self) -> Option<&EffectFrame> {
        match self.frames_inside_out().next()? {
            Frame::Effect(effect) => Some(effect),
            Frame::Attack(attack) => Some(attack.resolver()),
            Frame::Setup(_)
            | Frame::Turn(_)
            | Frame::KnockOut(_)
            | Frame::Play(_)
            | Frame::Trigger(_)
            | Frame::Checkup(_) => None,
            #[cfg(test)]
            Frame::Test(_) => None,
        }
    }

    /// 相手が効果で選び、中身を見せていないカードについて、分かっていること。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn told_kind(&self) -> Option<ToldCard> {
        self.resolving_effect()?.told_kind()
    }

    /// 相手が効果で選び、中身を見せていないカード。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn told_card(&self) -> Option<CardIdx> {
        self.resolving_effect()?.told_card()
    }

    /// 相手が答えるカードがどれかを、`viewer` が知っているか。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn told_card_is_seen_by(&self, viewer: PlayerId) -> bool {
        self.resolving_effect()
            .is_some_and(|effect| effect.told_card_is_seen_by(viewer))
    }

    /// 相手が効果で選び、中身を見せていないカードを `card` にする。
    pub(crate) fn set_told_card(&mut self, card: CardIdx) {
        match self.innermost_frame_mut() {
            Some(Frame::Effect(effect)) => effect.set_told_card(card),
            Some(Frame::Attack(attack)) => attack.resolver_mut().set_told_card(card),
            Some(
                Frame::Setup(_)
                | Frame::Turn(_)
                | Frame::KnockOut(_)
                | Frame::Play(_)
                | Frame::Trigger(_)
                | Frame::Checkup(_),
            )
            | None => {}
            #[cfg(test)]
            Some(Frame::Test(_)) => {}
        }
    }

    /// 相手がジャンケンで先に選んだ手を、`sign` にする。`me` が後に選ぶのを待っていなければ `false`。
    pub(crate) fn assume_first_sign(&mut self, me: PlayerId, sign: Option<HandSign>) -> bool {
        match self.innermost_frame_mut() {
            Some(Frame::Effect(effect)) => effect.assume_first_sign(me, sign),
            Some(Frame::Attack(attack)) => attack.resolver_mut().assume_first_sign(me, sign),
            Some(
                Frame::Setup(_)
                | Frame::Turn(_)
                | Frame::KnockOut(_)
                | Frame::Play(_)
                | Frame::Trigger(_)
                | Frame::Checkup(_),
            )
            | None => false,
            #[cfg(test)]
            Some(Frame::Test(_)) => false,
        }
    }

    /// 相手が効果で選んだカードを見せず、どのカードかを消してあれば、分かっていること。
    fn unidentified_card(&self) -> Option<ToldCard> {
        let effect = self.resolving_effect()?;
        effect.told_kind().filter(|_| effect.told_card().is_none())
    }

    /// `player` の手札の、`told` に合うカード。
    pub(crate) fn told_in_hand(&self, player: PlayerId, told: ToldCard) -> Vec<CardIdx> {
        let fits = |&card: &CardIdx| {
            self.card(card)
                .is_some_and(|card| told.fits(self.catalog(), card.id()))
        };
        let hand = self.zones(player).hand().iter().copied();
        hand.filter(fits).collect()
    }

    /// 相手の手札について、相手が `me` に伝えたこと。
    fn hand_rule(&self, me: PlayerId) -> HandRule {
        let opponent = me.opponent();
        if let Some(told) = self.unidentified_card() {
            let fitting = self.told_in_hand(opponent, told);
            // 知っている手札にも合うカードがあれば、残りの手札のことは分からない。
            return if fitting.into_iter().any(|card| self.is_known(card, me)) {
                HandRule::Any
            } else {
                HandRule::Told(told)
            };
        }
        let zones = self.zones(opponent);
        if !self.in_setup() || zones.active().is_some() || zones.hand().is_empty() {
            return HandRule::Any;
        }
        match self.setup_report(opponent).has_basic() {
            None => HandRule::Any,
            Some(true) => HandRule::HasBasic,
            Some(false) => HandRule::NoBasic,
        }
    }
}

impl InformationSet {
    /// この様子を見ているプレイヤー。
    #[must_use]
    pub fn me(&self) -> PlayerId {
        self.me
    }

    /// 見ているプレイヤーの観測。元の状態の [`GameState::observe`] と同じ。
    #[must_use]
    pub fn observe(&self) -> Observation {
        self.base.observe(self.me)
    }

    /// 見えないカードを仮定で埋めた状態を作る。
    ///
    /// 相手のデッキは `opponent_deck`（順は問わない）とし、見えているカードを除いた残りを、相手の手札、
    /// 山札、サイドに無作為に分ける。自分の山札とサイドも、知らないカードを無作為に分け直す。知っている
    /// カードは、知っている領域と位置に残す。作った状態の乱数も `rng` から作るので、同じ `rng` からは
    /// 同じ状態ができ、元の対戦の乱数とは関係が無い。
    ///
    /// 作った状態を [`GameState::observe`] で見ると、見ているプレイヤーの観測は元の観測と同じになる。
    /// 相手は、自分の手札と、両者が知っているカードだけを知っている。
    ///
    /// # Errors
    ///
    /// 仮定したデッキが、カードの定義か、見えているものと合わないとき。
    pub fn determinize(
        &self,
        opponent_deck: &[CardId],
        rng: &mut GameRng,
    ) -> Result<GameState, DeterminizeError> {
        self.determinize_with(
            &Assumption {
                opponent_deck_list: Some(opponent_deck),
                ..Assumption::default()
            },
            rng,
        )
    }

    /// 見えない所の中身を `assumption` のとおりにした状態を作る。指定しない所は、残りのカードから
    /// [`InformationSet::determinize`] と同じように無作為に決める。
    ///
    /// 指定した中身を、作った状態の `me` が知っていることにはならない。観測は元と同じになる。
    ///
    /// # Errors
    ///
    /// 指定が、カードの定義か、分かっていることか、ほかの指定と合わないとき。
    pub fn determinize_with(
        &self,
        assumption: &Assumption<'_>,
        rng: &mut GameRng,
    ) -> Result<GameState, DeterminizeError> {
        let opponent = self.me.opponent();
        let needs = self.needs(assumption)?;
        let mut assumed = match assumption.opponent_deck_list {
            Some(deck) => self.assumed_cards(deck)?,
            None => self.cards_in_needs(of(&needs, opponent))?,
        };
        self.check_supply(&needs, &assumed)?;
        // 番号の順が、カードの順にならないようにする（[`GameState::renumber_cards`] と同じ理由）。
        rng.shuffle(&mut assumed);
        let mut state = self.base.clone();
        *state.rng_mut() = rng.fork();
        state.stack_mut().set_rebuilt(true);
        state.expect_cards(&assumed);
        let (cards, zones) = state.cards_and_zones_mut();
        for (&card, id) in of(&self.hidden, opponent).unidentified.iter().zip(assumed) {
            if let Some(card) = cards.get_mut(card.as_usize()) {
                card.assume(id);
            }
        }
        for (owner, hidden) in PlayerId::ALL.into_iter().zip(&self.hidden) {
            let mut order = hidden.cards.clone();
            rng.shuffle(&mut order);
            let order = self.deal(owner, of(&needs, owner), order, cards, rng)?;
            let zones = of_mut(zones, owner);
            hidden.place(cards, zones, owner, &order, &mut |cards| rng.shuffle(cards));
            let (deck, prizes) = if owner == opponent {
                (assumption.opponent_deck, assumption.opponent_prizes)
            } else {
                (assumption.own_deck, assumption.own_prizes)
            };
            hidden.arrange(cards, zones, deck, prizes);
        }
        if let Some(told) = state.unidentified_card() {
            let mut fitting = state.told_in_hand(opponent, told);
            rng.shuffle(&mut fitting);
            let card = fitting
                .first()
                .ok_or(DeterminizeError::no_told_card(told))?;
            state.set_told_card(*card);
        }
        // 相手の手の選び方は分からないので、どれも同じ確率にする。手が無いときに乱数を進めないように、待っているかを
        // 先に見る。
        if state.assume_first_sign(self.me, None) {
            let mut signs = HandSign::ALL;
            rng.shuffle(&mut signs);
            state.assume_first_sign(self.me, signs.first().copied());
        }
        Ok(state)
    }

    /// 仮定したデッキから見えているカードを除いた残り。ID の順。
    fn assumed_cards(&self, deck: &[CardId]) -> Result<Vec<CardId>, DeterminizeError> {
        let theirs = of(&self.hidden, self.me.opponent());
        let expected = self.seen.len().saturating_add(theirs.unidentified.len());
        if deck.len() != expected {
            let actual = deck.len();
            return Err(DeterminizeError::DeckSize { expected, actual });
        }
        let catalog = self.base.catalog();
        if let Some(&id) = deck.iter().find(|&&id| catalog.kind(id).is_none()) {
            return Err(DeterminizeError::UndefinedCard(id));
        }
        // 準備の間は、たねポケモンが無いと引き直しが終わらない。
        if self.base.in_setup() && !deck.iter().any(|&id| catalog.is_basic_pokemon(id)) {
            return Err(DeterminizeError::BasicPokemonMismatch);
        }
        let mut deck = deck.to_vec();
        deck.sort_unstable();
        subtract(deck, self.seen.iter().copied()).map_err(DeterminizeError::MissingCard)
    }

    /// 無作為に並べた相手のカード `order` を、準備で分かっていることに合わせる。先頭から、裏向きの場の
    /// ポケモン、手札の順に使う。`face_down`（バトル場とベンチ）と `hand` は、
    /// `order` から使う枚数。手札が指定してあれば `None`。
    fn follow_setup(
        &self,
        order: &mut [CardIdx],
        face_down: [usize; 2],
        hand: Option<usize>,
        id_of: &impl Fn(CardIdx) -> Option<CardId>,
        rng: &mut GameRng,
    ) -> Result<(), DeterminizeError> {
        let catalog = self.base.catalog();
        let second = goes_second(&self.base, self.me.opponent());
        let is_basic = |card| id_of(card).is_some_and(|id| catalog.is_basic_pokemon(id));
        let may_bench = |card| id_of(card).is_some_and(|id| catalog.may_start_on_bench(id, second));
        let starts = |id| catalog.may_start_in_active(id, second);
        let may_start = |card| is_basic(card) || id_of(card).is_some_and(starts);
        let [active, bench] = face_down;
        // ベンチに出せるカードは、どれもバトル場に出せるので、先に取っておく。
        bring_forward(order, bench, &may_bench, rng)?;
        if let Some(rest) = order.get_mut(bench..) {
            bring_forward(rest, active, &may_start, rng)?;
        }
        if let Some(face_down) = order.get_mut(..bench.saturating_add(active)) {
            face_down.rotate_left(bench);
        }
        // 裏向きのポケモンがいるのはバトル場に出したあとなので、手札の条件とは重ならない。
        let Some(hand) = hand else { return Ok(()) };
        match self.hand_rule {
            // 相手が効果で選んだカードは、[`InformationSet::deal`] で入れる。
            HandRule::Any | HandRule::Told(_) => Ok(()),
            HandRule::NoBasic => bring_forward(order, hand, &|card| !is_basic(card), rng),
            HandRule::HasBasic => redeal(order, hand, &may_start, rng),
        }
    }
}

/// `order` の先頭の `hand` 枚に `wanted` を満たすカードが入るまで、並べ直す。
fn redeal(
    order: &mut [CardIdx],
    hand: usize,
    wanted: &impl Fn(CardIdx) -> bool,
    rng: &mut GameRng,
) -> Result<(), DeterminizeError> {
    for _ in 0..MAX_REDEALS {
        if order.iter().take(hand).any(|&card| wanted(card)) {
            return Ok(());
        }
        rng.shuffle(order);
    }
    bring_forward(order, 1, wanted, rng)
}

/// `order` の先頭の `count` 枚を、`wanted` を満たすカードにする。残りは、並びが偏らないように切り直す。
fn bring_forward(
    order: &mut [CardIdx],
    count: usize,
    wanted: &impl Fn(CardIdx) -> bool,
    rng: &mut GameRng,
) -> Result<(), DeterminizeError> {
    if count == 0 {
        return Ok(());
    }
    for slot in 0..count {
        let found = order.iter().skip(slot).position(|&card| wanted(card));
        let found = found.ok_or(DeterminizeError::BasicPokemonMismatch)?;
        // `found` は `slot` から数えた位置なので、どちらも範囲の中にある。
        order.swap(slot, slot.saturating_add(found));
    }
    if let Some(rest) = order.get_mut(count..) {
        rng.shuffle(rest);
    }
    Ok(())
}

impl Hidden {
    /// `owner` のカードのうち、`me` に見えないものを探す。
    fn find(state: &GameState, me: PlayerId, owner: PlayerId) -> Self {
        let zones = state.zones(owner);
        let unknown = |card: &CardIdx| !state.is_known(*card, me);
        let field = || zones.field().map(FieldPokemon::card);
        let mut cards: Vec<CardIdx> = field()
            .chain(zones.hand().iter().copied())
            .chain(zones.prizes().iter().copied())
            .chain(zones.deck().iter().copied())
            .filter(unknown)
            .collect();
        cards.sort_unstable();
        let is_anchored =
            |card: CardIdx| state.card(card).is_some_and(|card| card.is_anchored_by(me));
        let mut known_prizes: Vec<CardIdx> = zones.prizes().to_vec();
        known_prizes.retain(|card| !unknown(card) && !is_anchored(*card));
        known_prizes.sort_unstable();
        let mut unplaced: Vec<CardIdx> = zones
            .deck()
            .iter()
            .copied()
            .filter(|&card| !unknown(&card) && !is_anchored(card))
            .collect();
        unplaced.sort_unstable();
        Self {
            cards,
            unidentified: Vec::new(),
            face_down: positions(field(), |card| unknown(&card)),
            known_in_hand: zones.hand().iter().filter(|card| !unknown(card)).count(),
            known_prizes,
            prize_slots: positions(zones.prizes().iter().copied(), |card| !is_anchored(card)),
            unplaced,
            groups: state.deck_group_slots(owner, me),
            deck_slots: positions(zones.deck().iter().copied(), |card| !is_anchored(card)),
        }
    }

    /// 相手の手札の知っているカードを、先頭に添字の順で並べる。手札の中の位置は知識ではないため。
    fn gather_known(cards: &[CardInstance], hand: &mut [CardIdx], me: PlayerId) {
        hand.sort_unstable_by_key(|&card| {
            let known = cards
                .get(card.as_usize())
                .is_some_and(|card| card.is_known_by(me));
            (!known, card)
        });
    }

    /// 見えないカードを `order` の順に、裏向きの場のポケモン、手札、サイド、山札に置く。領域か
    /// 位置の組だけが分かっているカードは、`mix` で混ぜる。
    fn place(
        &self,
        cards: &mut [CardInstance],
        zones: &mut PlayerZones,
        owner: PlayerId,
        order: &[CardIdx],
        mix: &mut dyn FnMut(&mut [CardIdx]),
    ) {
        let mut order = order.iter().copied();
        // 見えないカードについては、手札と裏向きのポケモンを持ち主が知っていることだけが分かる。
        let mut set_owner_knows = |card: CardIdx, knows: bool| {
            if let Some(card) = cards.get_mut(card.as_usize()) {
                card.set_known(owner, knows);
                card.set_known(owner.opponent(), false);
            }
        };
        for (position, slot) in zones.field_cards_mut().enumerate() {
            if self.face_down.contains(&position)
                && let Some(card) = order.next()
            {
                *slot = card;
                set_owner_knows(card, true);
            }
        }
        for (slot, card) in zones
            .hand_mut()
            .iter_mut()
            .skip(self.known_in_hand)
            .zip(&mut order)
        {
            *slot = card;
            set_owner_knows(card, true);
        }
        let mut prizes: Vec<CardIdx> = order.by_ref().take(self.unknown_prizes()).collect();
        for &card in &prizes {
            set_owner_knows(card, false);
        }
        if !self.known_prizes.is_empty() {
            prizes.extend(&self.known_prizes);
            mix(&mut prizes);
        }
        put(zones.prizes_mut(), &self.prize_slots, prizes);
        let mut deck: Vec<CardIdx> = order.collect();
        for &card in &deck {
            set_owner_knows(card, false);
        }
        if !self.unplaced.is_empty() {
            deck.extend(&self.unplaced);
            mix(&mut deck);
        }
        let pile = zones.deck_mut();
        put(pile, &self.deck_slots, deck);
        for (slots, cards) in &self.groups {
            let mut cards = cards.clone();
            mix(&mut cards);
            put(pile, slots, cards);
        }
    }
}

/// `pile` の `slots` に、`cards` を順に置く。
fn put(pile: &mut [CardIdx], slots: &[usize], cards: Vec<CardIdx>) {
    for (&slot, card) in slots.iter().zip(cards) {
        if let Some(slot) = pile.get_mut(slot) {
            *slot = card;
        }
    }
}

/// `frame` が指す、両者が見たことのあるカード。効果の変数は含まない
/// （[`GameState::check_hidden_frames`] で確かめる）。
fn public_cards(frame: &Frame) -> Vec<CardIdx> {
    match frame {
        Frame::Attack(attack) => vec![attack.card(), attack.resolver().origin().card()],
        Frame::Effect(effect) => vec![effect.origin().card()],
        Frame::Play(play) => vec![play.card()],
        Frame::Trigger(trigger) => trigger.sources(),
        Frame::Checkup(checkup) => checkup.sources(),
        // 場のポケモンの番号とプレイヤーだけを持つ。
        Frame::Setup(_) | Frame::Turn(_) | Frame::KnockOut(_) => Vec::new(),
        #[cfg(test)]
        Frame::Test(_) => Vec::new(),
    }
}

/// `cards` のうち `wanted` を満たすカードの、先頭から数えた位置。
fn positions(cards: impl Iterator<Item = CardIdx>, wanted: impl Fn(CardIdx) -> bool) -> Vec<usize> {
    let wanted = |(position, card)| wanted(card).then_some(position);
    cards.enumerate().filter_map(wanted).collect()
}

fn of<T>(both: &[T; 2], player: PlayerId) -> &T {
    match player {
        PlayerId::P0 => &both[0],
        PlayerId::P1 => &both[1],
    }
}

fn of_mut<T>(both: &mut [T; 2], player: PlayerId) -> &mut T {
    match player {
        PlayerId::P0 => &mut both[0],
        PlayerId::P1 => &mut both[1],
    }
}

#[cfg(test)]
mod tests;
