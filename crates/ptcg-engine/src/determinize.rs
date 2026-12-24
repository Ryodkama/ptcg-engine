//! 探索用の状態の作り直し（docs/design-decisions.md 7.3）。
//!
//! 1 人のプレイヤーに見えるものだけを残した [`InformationSet`] を作り、そこから、見えないカードを仮定で
//! 埋めた状態を何度でも作る。情報を落とすのは [`GameState::information_set`] だけで、状態を作る側は
//! 元の状態を見ない。見えるものが同じ 2 つの状態からは、同じ [`InformationSet`] ができる。

use std::fmt;

use crate::card::CardInstance;
use crate::decision::{Choice, PendingDecision};
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::rng::GameRng;
use crate::setup::SetupFrame;
use crate::stack::Frame;
use crate::state::GameState;
use crate::zones::{FieldPokemon, Location, PlayerZones, Zone};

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
    shown: Option<ShownOrder>,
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
    /// サイドにあると分かっているカード。添字の順。
    known_prizes: Vec<CardIdx>,
    /// 山札にあると分かっているが、何枚目かは分からないカード。
    unplaced: Vec<CardIdx>,
    /// 位置の組だけが分かっている山札のカード。位置と、添字の順のカード。
    groups: Vec<(Vec<usize>, Vec<CardIdx>)>,
    /// 山札の、何のカードか分からない位置。組の位置は含まない。
    deck_slots: Vec<usize>,
}

/// 準備で相手が伝えたことから分かる、相手の手札の条件（上級ガイド p.14）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandRule {
    Any,
    HasBasic,
    NoBasic,
}

/// 選択肢の並びに表れている、山札か相手の手札の中のカードの順。
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShownOrder {
    owner: PlayerId,
    zone: Zone,
    /// 領域の並びの順。
    cards: Vec<CardIdx>,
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
    /// 解決中の効果が、このプレイヤーに分からないカードを選んで持っている。カードを知っていても、選ばれた
    /// ことを知らないときを含む。作り直すと効果の対象が変わるか、選んだカードが漏れるので扱わない。
    HiddenCardInEffect,
    /// 相手が、このプレイヤーに見えないカードから選んでいる途中。選べる数と、選べること自体から、
    /// 見えないカードが分かるので扱わない。
    HiddenChoice,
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
    /// （[`Observation`](crate::Observation) に出るもの）、`me` の判断の選択肢の並び、処理の途中の様子。
    /// 自分のデッキの中身は分かっているとする。
    ///
    /// 落とすもの：相手の手札と両者の山札・サイドの知らないカード、山札の並び、乱数（これから出る
    /// コインと切り方）、`me` の知らないカードについての相手の知識、取り出していない出来事。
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
        let opponent = me.opponent();
        let identified = self.identified_cards();
        let hidden = PlayerId::ALL.map(|owner| {
            let mut hidden = Hidden::find(self, me, owner);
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
        let shown = self
            .pending_decision()
            .filter(|decision| decision.player() == me)
            .and_then(|decision| ShownOrder::find(self, &decision));

        *base.rng_mut() = GameRng::from_seed([0; 32]);
        base.stack_mut().set_rebuilt(false);
        let (cards, zones) = base.cards_and_zones_mut();
        for card in &mut *cards {
            // 相手が位置を知っていることは、自分も位置を知っているカードについてだけ分かる。
            if !card.is_placed_by(me) {
                card.forget_position(opponent);
            }
        }
        // サイドは伏せてあるので、自分が中身を推理できても、相手が知っているかは分からない。
        for &card in hidden.iter().flat_map(|hidden| &hidden.known_prizes) {
            if let Some(card) = cards.get_mut(card.as_usize()) {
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
        if let Some(shown) = &shown {
            shown.restore(zones, &shown.free_slots(&hidden), &mut |_| {});
        }
        Ok(InformationSet {
            me,
            base,
            hidden,
            seen,
            hand_rule: self.hand_rule(opponent),
            shown,
        })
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
                Frame::Setup(_)
                | Frame::Turn(_)
                | Frame::KnockOut(_)
                | Frame::Trigger(_)
                | Frame::Checkup(_) => (None, false),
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
        // 準備のベンチは、手札にたねポケモンが残っているときだけ聞かれる。
        let benching = self.is_waiting()
            && matches!(self.frames().next(), Some(Frame::Setup(SetupFrame::Bench { player, .. })) if *player != me);
        if benching {
            return Err(DeterminizeError::HiddenChoice);
        }
        Ok(())
    }

    /// 準備でバトル場に出す前の相手の手札について、相手が伝えたこと。
    fn hand_rule(&self, opponent: PlayerId) -> HandRule {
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
        let opponent = self.me.opponent();
        let assumed = self.assumed_cards(opponent_deck)?;
        let mut state = self.base.clone();
        *state.rng_mut() = rng.fork();
        state.stack_mut().set_rebuilt(true);
        let catalog = self.base.catalog();
        let (cards, zones) = state.cards_and_zones_mut();
        for (&card, id) in of(&self.hidden, opponent).unidentified.iter().zip(assumed) {
            if let Some(card) = cards.get_mut(card.as_usize()) {
                card.assume(id);
            }
        }
        for (owner, hidden) in PlayerId::ALL.into_iter().zip(&self.hidden) {
            let mut order = hidden.cards.clone();
            rng.shuffle(&mut order);
            if owner == opponent {
                let is_basic = |card: CardIdx| {
                    cards
                        .get(card.as_usize())
                        .is_some_and(|card| catalog.is_basic_pokemon(card.id()))
                };
                self.follow_setup(&mut order, &is_basic, rng)?;
            }
            let zones = of_mut(zones, owner);
            hidden.place(cards, zones, owner, &order, &mut |cards| rng.shuffle(cards));
        }
        if let Some(shown) = &self.shown {
            let free = shown.free_slots(&self.hidden);
            shown.restore(zones, &free, &mut |slots| rng.shuffle(slots));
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
        let mut rest = Vec::with_capacity(theirs.unidentified.len());
        let mut seen = self.seen.iter().copied().peekable();
        for id in deck {
            if seen.next_if_eq(&id).is_none() {
                rest.push(id);
            }
        }
        match seen.next() {
            Some(missing) => Err(DeterminizeError::MissingCard(missing)),
            None => Ok(rest),
        }
    }

    /// 無作為に並べた相手のカード `order` を、準備で分かっていることに合わせる。先頭から、裏向きの場の
    /// ポケモン、手札の順に使う。
    fn follow_setup(
        &self,
        order: &mut [CardIdx],
        is_basic: &impl Fn(CardIdx) -> bool,
        rng: &mut GameRng,
    ) -> Result<(), DeterminizeError> {
        let theirs = of(&self.hidden, self.me.opponent());
        bring_forward(order, theirs.face_down.len(), is_basic, rng)?;
        // 裏向きのポケモンがいるのはバトル場に出したあとなので、手札の条件とは重ならない。
        let hand = self.base.zones(self.me.opponent()).hand().len();
        let hand = hand.saturating_sub(theirs.known_in_hand);
        match self.hand_rule {
            HandRule::Any => Ok(()),
            HandRule::NoBasic => bring_forward(order, hand, &|card| !is_basic(card), rng),
            HandRule::HasBasic => {
                for _ in 0..MAX_REDEALS {
                    if order.iter().take(hand).any(|&card| is_basic(card)) {
                        return Ok(());
                    }
                    rng.shuffle(order);
                }
                bring_forward(order, 1, is_basic, rng)
            }
        }
    }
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
        let mut known_prizes: Vec<CardIdx> = zones.prizes().to_vec();
        known_prizes.retain(|card| !unknown(card));
        known_prizes.sort_unstable();
        let is_anchored =
            |card: CardIdx| state.card(card).is_some_and(|card| card.is_anchored_by(me));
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
        let pile = zones.prizes_mut();
        let unknown = pile.len().saturating_sub(self.known_prizes.len());
        let mut prizes: Vec<CardIdx> = order.by_ref().take(unknown).collect();
        for &card in &prizes {
            set_owner_knows(card, false);
        }
        if !self.known_prizes.is_empty() {
            prizes.extend(&self.known_prizes);
            mix(&mut prizes);
        }
        for (slot, card) in pile.iter_mut().zip(prizes) {
            *slot = card;
        }
        let mut deck: Vec<CardIdx> = order.collect();
        for &card in &deck {
            set_owner_knows(card, false);
        }
        if !self.unplaced.is_empty() {
            deck.extend(&self.unplaced);
            mix(&mut deck);
        }
        let pile = zones.deck_mut();
        let mut put = |slots: &[usize], cards: Vec<CardIdx>| {
            for (&slot, card) in slots.iter().zip(cards) {
                if let Some(slot) = pile.get_mut(slot) {
                    *slot = card;
                }
            }
        };
        put(&self.deck_slots, deck);
        for (slots, cards) in &self.groups {
            let mut cards = cards.clone();
            mix(&mut cards);
            put(slots, cards);
        }
    }
}

impl ShownOrder {
    /// `me` が山札か相手の手札から選んでいる途中なら、`decision` の選択肢の順。選択肢は、山札なら上から、
    /// 手札なら加えた順に並ぶ。
    fn find(state: &GameState, decision: &PendingDecision) -> Option<Self> {
        let effect = match state.frames().next()? {
            Frame::Effect(effect) => effect,
            Frame::Attack(attack) => attack.resolver(),
            Frame::Setup(_)
            | Frame::Turn(_)
            | Frame::KnockOut(_)
            | Frame::Play(_)
            | Frame::Trigger(_)
            | Frame::Checkup(_) => return None,
            #[cfg(test)]
            Frame::Test(_) => return None,
        };
        // 自分の手札は、並びも見えているので動かさない。
        let own_hand = Location::new(decision.player(), Zone::Hand);
        let from = effect.asked_zone().filter(|&from| from != own_hand)?;
        let mut cards: Vec<CardIdx> = decision
            .choices()
            .iter()
            .filter_map(|&choice| {
                let Choice::Card(card) = choice else {
                    return None;
                };
                Some(card)
            })
            .collect();
        if from.zone == Zone::Deck {
            cards.reverse();
        }
        Some(Self {
            owner: from.player,
            zone: from.zone,
            cards,
        })
    }

    /// 領域の、何のカードがあるか分からない位置。先頭からの順。
    fn free_slots(&self, hidden: &[Hidden; 2]) -> Vec<usize> {
        if self.zone == Zone::Deck {
            of(hidden, self.owner).deck_slots.clone()
        } else {
            // 選ぶ前に手札をすべて見ているので、知っているカードだけになっている。
            (0..of(hidden, self.owner).known_in_hand).collect()
        }
    }

    /// 領域のカードを、`cards` がこの順に並ぶように置き直す。ほかのカードの並びは変えず、`cards` を
    /// 入れる位置は `mix` で選ぶ。
    ///
    /// `free` は、何のカードがあるか分からない位置。`cards` のうち位置が分かっているカードは動かさず、
    /// その前後のカードがその前後に来るようにする。
    fn restore(
        &self,
        zones: &mut [PlayerZones; 2],
        free: &[usize],
        mix: &mut dyn FnMut(&mut [usize]),
    ) {
        let zones = of_mut(zones, self.owner);
        let pile = if self.zone == Zone::Deck {
            zones.deck_mut()
        } else {
            zones.hand_mut()
        };
        let fixed = |card: CardIdx, pile: &[CardIdx]| {
            let position = pile.iter().position(|&other| other == card);
            position.filter(|position| free.binary_search(position).is_err())
        };
        let mut rest: Vec<CardIdx> = free
            .iter()
            .filter_map(|&slot| pile.get(slot).copied())
            .filter(|card| !self.cards.contains(card))
            .collect();
        rest.reverse();
        // 位置が分かっているカードで区切り、区切りの間ごとに置く。
        let mut start = 0;
        let mut waiting: Vec<CardIdx> = Vec::new();
        let ends = self
            .cards
            .iter()
            .map(|&card| (Some(card), fixed(card, pile)));
        let ends: Vec<_> = ends.chain([(None, Some(pile.len()))]).collect();
        for (card, end) in ends {
            let Some(end) = end else {
                waiting.extend(card);
                continue;
            };
            let slots = || {
                free.iter()
                    .copied()
                    .filter(|slot| (start..end).contains(slot))
            };
            let mut chosen: Vec<usize> = slots().collect();
            mix(&mut chosen);
            chosen.truncate(waiting.len());
            chosen.sort_unstable();
            let mut shown = waiting.drain(..);
            for slot in slots() {
                let next = if chosen.binary_search(&slot).is_ok() {
                    shown.next()
                } else {
                    rest.pop()
                };
                if let (Some(slot), Some(card)) = (pile.get_mut(slot), next) {
                    *slot = card;
                }
            }
            drop(shown);
            start = end;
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
