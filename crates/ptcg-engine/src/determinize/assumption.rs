//! 見えない所の中身の指定。
//!
//! 指定を、分かっていることと照らして、見えないカードだけの [`Needs`] に直す。置くのは親のモジュール。

use std::fmt;

use super::{DeterminizeError, HandRule, Hidden, InformationSet, of, redeal};
use crate::card::CardInstance;
use crate::effect::ToldCard;
use crate::ids::{CardId, CardIdx, CardName, PlayerId};
use crate::rng::GameRng;
use crate::setup::goes_second;
use crate::zones::PlayerZones;

/// 山札とサイドの中身の指定。分かっているカードも含めた、その領域のすべてのカードを書く。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Contents<'a> {
    /// 指定しない。残りのカードから無作為に決める。
    #[default]
    Sampled,
    /// 中身だけを決め、並びは無作為にする。
    AnyOrder(&'a [CardId]),
    /// 並びも決める。山札は上から順、サイドは [`Choice::PrizeSlot`](crate::Choice::PrizeSlot) の番号の順。
    InOrder(&'a [CardId]),
}

impl<'a> Contents<'a> {
    fn cards(self) -> Option<&'a [CardId]> {
        match self {
            Contents::Sampled => None,
            Contents::AnyOrder(cards) | Contents::InOrder(cards) => Some(cards),
        }
    }
}

/// 見えない所の中身の仮定。[`InformationSet::determinize_with`] に渡す。
///
/// 指定しない所は、残りのカードから無作為に決める。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Assumption<'a> {
    /// 相手のデッキのすべてのカード。相手の見えない所をすべて指定するなら、省ける。
    pub opponent_deck_list: Option<&'a [CardId]>,
    /// 自分の山札。
    pub own_deck: Contents<'a>,
    /// 自分のサイド。
    pub own_prizes: Contents<'a>,
    /// 相手の山札。
    pub opponent_deck: Contents<'a>,
    /// 相手のサイド。
    pub opponent_prizes: Contents<'a>,
    /// 相手の手札。分かっているカードも含める。順は問わない。
    pub opponent_hand: Option<&'a [CardId]>,
    /// 相手の裏向きのバトルポケモン。いれば 1 枚、いなければ 0 枚。
    pub opponent_active: Option<&'a [CardId]>,
    /// 相手の裏向きのベンチポケモン。並びの順。
    pub opponent_bench: Option<&'a [CardId]>,
}

/// [`Assumption`] で中身を指定する所。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssumedZone {
    /// 自分の山札。
    OwnDeck,
    /// 自分のサイド。
    OwnPrizes,
    /// 相手の山札。
    OpponentDeck,
    /// 相手のサイド。
    OpponentPrizes,
    /// 相手の手札。
    OpponentHand,
    /// 相手の裏向きのバトルポケモン。
    OpponentActive,
    /// 相手の裏向きのベンチポケモン。
    OpponentBench,
}

impl fmt::Display for AssumedZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            AssumedZone::OwnDeck => "自分の山札",
            AssumedZone::OwnPrizes => "自分のサイド",
            AssumedZone::OpponentDeck => "相手の山札",
            AssumedZone::OpponentPrizes => "相手のサイド",
            AssumedZone::OpponentHand => "相手の手札",
            AssumedZone::OpponentActive => "相手の裏向きのバトルポケモン",
            AssumedZone::OpponentBench => "相手の裏向きのベンチポケモン",
        })
    }
}

/// 指定した中身が、分かっていることと合わない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneProblem {
    /// 枚数が違う。
    Size {
        /// その場所の枚数。
        expected: usize,
        /// 指定した枚数。
        actual: usize,
    },
    /// カードの定義に無いカード ID がある。
    UndefinedCard(CardId),
    /// ここにあると分かっているカードが無いか、足りない。
    MissingCard(CardId),
    /// デッキから、見えているカードと、ほかに指定した所のカードを除くと、このカードが足りない。
    NoCopyLeft(CardId),
    /// 山札かサイドのこの位置（先頭を 0 と数える）にあると分かっているカードと違う。
    Position(usize),
    /// 準備で相手が伝えたことと、たねポケモンの有無が合わない。裏向きのポケモンは、たねポケモンにする。
    BasicPokemon,
    /// 相手が効果で名前を伝えたポケモンが無い。
    NamedCard(CardName),
    /// 相手が効果でウラにして置いたポケモンが無い。
    HiddenPokemon,
    /// 指定していないので、相手のデッキのカードが決まらない。
    DeckListNeeded,
}

impl fmt::Display for ZoneProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZoneProblem::Size { expected, actual } => {
                write!(f, "{actual} 枚を指定した（{expected} 枚ある）")
            }
            ZoneProblem::UndefinedCard(id) => write!(f, "カード ID {} は定義に無い", id.0),
            ZoneProblem::MissingCard(id) => {
                write!(f, "あると分かっているカード ID {} が足りない", id.0)
            }
            ZoneProblem::NoCopyLeft(id) => {
                write!(f, "カード ID {} は、残りのカードに足りない", id.0)
            }
            ZoneProblem::Position(position) => {
                write!(f, "先頭から {position} 番目が、分かっているカードと違う")
            }
            ZoneProblem::BasicPokemon => {
                f.write_str("たねポケモンの有無が、準備で分かったことと合わない")
            }
            ZoneProblem::NamedCard(CardName(id)) => write!(
                f,
                "相手が伝えた、カード ID {} と同じ名前のカードが無い",
                id.0
            ),
            ZoneProblem::HiddenPokemon => f.write_str("相手がウラにして置いたポケモンが無い"),
            ZoneProblem::DeckListNeeded => {
                f.write_str("指定しないなら、相手のデッキのカードを渡す")
            }
        }
    }
}

/// 1 人のプレイヤーの見えないカードのうち、どこに置くかが決まっているもの。知っているカードは含まない。
#[derive(Debug, Default)]
pub(super) struct Needs {
    /// 裏向きの場のポケモンごと。
    face_down: Vec<Option<CardId>>,
    hand: Option<Vec<CardId>>,
    prizes: Option<Vec<CardId>>,
    deck: Option<Vec<CardId>>,
}

/// [`Needs`] を満たすように分けた、見えないカード。
#[derive(Default)]
struct Dealt {
    face_down: Vec<Option<CardIdx>>,
    hand: Vec<CardIdx>,
    prizes: Vec<CardIdx>,
    deck: Vec<CardIdx>,
}

impl Needs {
    fn is_empty(&self) -> bool {
        let piles = [&self.hand, &self.prizes, &self.deck];
        self.face_down.iter().all(Option::is_none) && piles.into_iter().all(Option::is_none)
    }
}

impl InformationSet {
    /// 指定を確かめ、所ごとの見えないカードに直す。プレイヤー 0 と 1 の順。
    pub(super) fn needs(
        &self,
        assumption: &Assumption<'_>,
    ) -> Result<[Needs; 2], DeterminizeError> {
        let opponent = self.me.opponent();
        let mut both: [Needs; 2] = Default::default();
        for (owner, needs) in PlayerId::ALL.into_iter().zip(&mut both) {
            let theirs = owner == opponent;
            let (deck, deck_zone, prizes, prizes_zone) = if theirs {
                (
                    assumption.opponent_deck,
                    AssumedZone::OpponentDeck,
                    assumption.opponent_prizes,
                    AssumedZone::OpponentPrizes,
                )
            } else {
                (
                    assumption.own_deck,
                    AssumedZone::OwnDeck,
                    assumption.own_prizes,
                    AssumedZone::OwnPrizes,
                )
            };
            let zones = self.base.zones(owner);
            if theirs {
                needs.face_down = self.face_down_needs(assumption)?;
                if let Some(cards) = assumption.opponent_hand {
                    let zone = AssumedZone::OpponentHand;
                    needs.hand = Some(self.unknown_part(zone, zones.hand(), cards)?);
                    self.check_hand(cards)?;
                }
            }
            if let Some(cards) = prizes.cards() {
                needs.prizes = Some(self.unknown_part(prizes_zone, zones.prizes(), cards)?);
            }
            if let Contents::InOrder(cards) = prizes {
                self.check_prize_slots(owner, cards)
                    .map_err(|slot| prizes_zone.error(ZoneProblem::Position(slot)))?;
            }
            if let Some(cards) = deck.cards() {
                needs.deck = Some(self.unknown_part(deck_zone, zones.deck(), cards)?);
            }
            if let Contents::InOrder(cards) = deck {
                self.check_positions(owner, cards)
                    .map_err(|position| deck_zone.error(ZoneProblem::Position(position)))?;
            }
        }
        Ok(both)
    }

    /// `pile` の中身とした `given` から、`pile` にあると分かっているカードを除いた残り。
    fn unknown_part(
        &self,
        zone: AssumedZone,
        pile: &[CardIdx],
        given: &[CardId],
    ) -> Result<Vec<CardId>, DeterminizeError> {
        self.check_cards(zone, pile.len(), given)?;
        let known = pile.iter().copied();
        let known = known.filter(|&card| self.base.is_known(card, self.me));
        subtract(sorted(given.iter().copied()), sorted(self.ids(known)))
            .map_err(|id| zone.error(ZoneProblem::MissingCard(id)))
    }

    fn check_cards(
        &self,
        zone: AssumedZone,
        expected: usize,
        given: &[CardId],
    ) -> Result<(), DeterminizeError> {
        if given.len() != expected {
            let actual = given.len();
            return Err(zone.error(ZoneProblem::Size { expected, actual }));
        }
        let catalog = self.base.catalog();
        match given.iter().find(|&&id| catalog.kind(id).is_none()) {
            Some(&id) => Err(zone.error(ZoneProblem::UndefinedCard(id))),
            None => Ok(()),
        }
    }

    fn face_down_needs(
        &self,
        assumption: &Assumption<'_>,
    ) -> Result<Vec<Option<CardId>>, DeterminizeError> {
        let opponent = self.me.opponent();
        let slots = &of(&self.hidden, opponent).face_down;
        // 位置は、バトル場、ベンチの順に数えている。
        let has_active = self.base.zones(opponent).active().is_some();
        let active = usize::from(has_active && slots.contains(&0));
        let bench = slots.len().saturating_sub(active);
        let mut needs = Vec::with_capacity(slots.len());
        for (zone, len, given) in [
            (
                AssumedZone::OpponentActive,
                active,
                assumption.opponent_active,
            ),
            (AssumedZone::OpponentBench, bench, assumption.opponent_bench),
        ] {
            let Some(given) = given else {
                needs.extend((0..len).map(|_| None));
                continue;
            };
            self.check_cards(zone, len, given)?;
            let catalog = self.base.catalog();
            let starts = zone == AssumedZone::OpponentActive;
            let second = goes_second(&self.base, opponent);
            let may_place = |&id| {
                catalog.may_start_on_bench(id, second)
                    || starts && catalog.may_start_in_active(id, second)
            };
            if !given.iter().all(may_place) {
                return Err(zone.error(ZoneProblem::BasicPokemon));
            }
            needs.extend(given.iter().copied().map(Some));
        }
        Ok(needs)
    }

    fn check_hand(&self, hand: &[CardId]) -> Result<(), DeterminizeError> {
        let catalog = self.base.catalog();
        if let HandRule::Told(told) = self.hand_rule {
            let fits = hand.iter().any(|&id| told.fits(catalog, id));
            let problem = match told {
                ToldCard::Named(name) => ZoneProblem::NamedCard(name),
                ToldCard::Pokemon => ZoneProblem::HiddenPokemon,
            };
            let error = AssumedZone::OpponentHand.error(problem);
            return if fits { Ok(()) } else { Err(error) };
        }
        let has_basic = hand.iter().any(|&id| catalog.is_basic_pokemon(id));
        let second = goes_second(&self.base, self.me.opponent());
        // 引き直すと決めたときの手札には、たねポケモンでなくてもバトル場に出せるカードがあってもよい。
        let has_basic = has_basic
            || self.hand_rule == HandRule::HasBasic
                && hand
                    .iter()
                    .any(|&id| catalog.may_start_in_active(id, second));
        match (self.hand_rule, has_basic) {
            (HandRule::HasBasic, false) | (HandRule::NoBasic, true) => {
                Err(AssumedZone::OpponentHand.error(ZoneProblem::BasicPokemon))
            }
            (HandRule::Any | HandRule::Told(_), _)
            | (HandRule::HasBasic, true)
            | (HandRule::NoBasic, false) => Ok(()),
        }
    }

    /// `given` が、サイドの知っている位置と合うか。合わない位置を返す。
    fn check_prize_slots(&self, owner: PlayerId, given: &[CardId]) -> Result<(), usize> {
        let free = &of(&self.hidden, owner).prize_slots;
        let prizes = self.base.zones(owner).prizes().iter().copied();
        let mut slots = self.ids(prizes).zip(given).enumerate();
        let wrong = |(slot, (id, given)): &(usize, (CardId, &CardId))| {
            id != *given && free.binary_search(slot).is_err()
        };
        slots.find(wrong).map_or(Ok(()), |(slot, _)| Err(slot))
    }

    /// 上から順の `given` が、山札の知っている位置と合うか。合わない位置を返す。
    fn check_positions(&self, owner: PlayerId, given: &[CardId]) -> Result<(), usize> {
        let hidden = of(&self.hidden, owner);
        let mut groups: Vec<(&[usize], Vec<CardId>)> = hidden
            .groups
            .iter()
            .map(|(slots, cards)| (&**slots, self.ids(cards.iter().copied()).collect()))
            .collect();
        let deck = self.base.zones(owner).deck().iter().copied();
        let deck: Vec<CardId> = self.ids(deck).collect();
        // 山札は、末尾が上。
        for (position, (slot, id)) in deck.into_iter().enumerate().rev().enumerate() {
            let Some(&given) = given.get(position) else {
                return Err(position);
            };
            if hidden.deck_slots.binary_search(&slot).is_ok() {
                continue;
            }
            let group = groups.iter_mut().find(|(slots, _)| slots.contains(&slot));
            let fits = match group {
                Some((_, cards)) => match cards.iter().position(|&card| card == given) {
                    Some(found) => {
                        cards.swap_remove(found);
                        true
                    }
                    None => false,
                },
                None => id == given,
            };
            if !fits {
                return Err(position);
            }
        }
        Ok(())
    }

    /// 相手の見えない所がすべて指定してあるとして、何のカードか分からないカードの ID を決める。
    pub(super) fn cards_in_needs(&self, needs: &Needs) -> Result<Vec<CardId>, DeterminizeError> {
        let theirs = of(&self.hidden, self.me.opponent());
        let zones = self.base.zones(self.me.opponent());
        let has_active = zones.active().is_some() && theirs.face_down.contains(&0);
        if let Some(slot) = needs.face_down.iter().position(Option::is_none) {
            let zone = if has_active && slot == 0 {
                AssumedZone::OpponentActive
            } else {
                AssumedZone::OpponentBench
            };
            return Err(zone.error(ZoneProblem::DeckListNeeded));
        }
        let mut all: Vec<CardId> = needs.face_down.iter().flatten().copied().collect();
        for (zone, cards, unknown) in [
            (
                AssumedZone::OpponentHand,
                &needs.hand,
                theirs.unknown_hand(zones),
            ),
            (
                AssumedZone::OpponentPrizes,
                &needs.prizes,
                theirs.unknown_prizes(),
            ),
            (
                AssumedZone::OpponentDeck,
                &needs.deck,
                theirs.unknown_deck(),
            ),
        ] {
            match cards {
                Some(cards) => all.extend(cards),
                None if unknown == 0 => {}
                None => return Err(zone.error(ZoneProblem::DeckListNeeded)),
            }
        }
        let rest = subtract(sorted(all), self.identified_unseen())
            .map_err(DeterminizeError::MissingCard)?;
        let catalog = self.base.catalog();
        let mut list = self.seen.iter().chain(&rest);
        if self.base.in_setup() && !list.any(|&id| catalog.is_basic_pokemon(id)) {
            return Err(DeterminizeError::BasicPokemonMismatch);
        }
        Ok(rest)
    }

    /// 相手のカードのうち、何のカードかは分かるが、どこにあるか分からないもの。ID の順。
    fn identified_unseen(&self) -> Vec<CardId> {
        let theirs = of(&self.hidden, self.me.opponent());
        let cards = theirs.cards.iter().copied();
        let cards = cards.filter(|card| theirs.unidentified.binary_search(card).is_err());
        sorted(self.ids(cards))
    }

    /// 指定したカードが、残りのカードで足りるか。`assumed` は、相手の何のカードか分からないカードの ID。
    pub(super) fn check_supply(
        &self,
        needs: &[Needs; 2],
        assumed: &[CardId],
    ) -> Result<(), DeterminizeError> {
        for (owner, needs) in PlayerId::ALL.into_iter().zip(needs) {
            if needs.is_empty() {
                continue;
            }
            let theirs = owner != self.me;
            let mut left = if theirs {
                sorted(
                    self.identified_unseen()
                        .into_iter()
                        .chain(assumed.iter().copied()),
                )
            } else {
                sorted(self.ids(of(&self.hidden, owner).cards.iter().copied()))
            };
            let mut take = |zone: AssumedZone, cards: &[CardId]| {
                left = subtract(std::mem::take(&mut left), sorted(cards.iter().copied()))
                    .map_err(|id| zone.error(ZoneProblem::NoCopyLeft(id)))?;
                Ok(())
            };
            let zones = self.base.zones(owner);
            let slots = &of(&self.hidden, owner).face_down;
            for (&slot, id) in slots.iter().zip(&needs.face_down) {
                let zone = if slot == 0 && zones.active().is_some() {
                    AssumedZone::OpponentActive
                } else {
                    AssumedZone::OpponentBench
                };
                take(zone, id.as_slice())?;
            }
            let (prizes, deck) = if theirs {
                (AssumedZone::OpponentPrizes, AssumedZone::OpponentDeck)
            } else {
                (AssumedZone::OwnPrizes, AssumedZone::OwnDeck)
            };
            for (zone, cards) in [
                (AssumedZone::OpponentHand, &needs.hand),
                (prizes, &needs.prizes),
                (deck, &needs.deck),
            ] {
                take(zone, cards.as_deref().unwrap_or_default())?;
            }
        }
        Ok(())
    }

    /// 無作為に並べた、`owner` の見えないカード `order` を、指定に合わせて並べ直す。先頭から、裏向きの場の
    /// ポケモン、手札、サイド、山札の順に使う。
    pub(super) fn deal(
        &self,
        owner: PlayerId,
        needs: &Needs,
        mut order: Vec<CardIdx>,
        cards: &[CardInstance],
        rng: &mut GameRng,
    ) -> Result<Vec<CardIdx>, DeterminizeError> {
        let hidden = of(&self.hidden, owner);
        let zones = self.base.zones(owner);
        let id_of = |card: CardIdx| cards.get(card.as_usize()).map(CardInstance::id);
        let hand = hidden.unknown_hand(zones);
        let mut dealt = Dealt::default();
        if !needs.is_empty() {
            order = dealt.take(needs, order, &id_of);
            // 同じカードの前の 1 枚から取ったので、並びを切り直す。
            for pile in [&mut dealt.hand, &mut dealt.prizes, &mut dealt.deck] {
                rng.shuffle(pile);
            }
        }
        if owner != self.me {
            let given = needs.face_down.iter().flatten().count();
            let face_down = hidden.face_down.len().saturating_sub(given);
            // 位置は、バトル場、ベンチの順に数えている。
            let active_is_hidden = zones.active().is_some() && hidden.face_down.contains(&0);
            let active_is_given = matches!(needs.face_down.first(), Some(Some(_)));
            let active = usize::from(active_is_hidden && !active_is_given);
            let face_down = [active, face_down.saturating_sub(active)];
            let hand = needs.hand.is_none().then_some(hand);
            self.follow_setup(&mut order, face_down, hand, &id_of, rng)?;
            // 相手が効果で選ぶのは番の中なので、裏向きのポケモンはいない。
            if let (HandRule::Told(told), Some(hand)) = (self.hand_rule, hand) {
                let catalog = self.base.catalog();
                let fits = |card: CardIdx| id_of(card).is_some_and(|card| told.fits(catalog, card));
                redeal(&mut order, hand, &fits, rng)
                    .map_err(|_| DeterminizeError::no_told_card(told))?;
            }
        }
        if needs.is_empty() {
            return Ok(order);
        }
        let mut rest = order.into_iter();
        let mut order = Vec::with_capacity(hidden.cards.len());
        for card in dealt.face_down {
            order.extend(card.or_else(|| rest.next()));
        }
        for (given, cards, count) in [
            (&needs.hand, dealt.hand, hand),
            (&needs.prizes, dealt.prizes, hidden.unknown_prizes()),
            (&needs.deck, dealt.deck, hidden.unknown_deck()),
        ] {
            if given.is_some() {
                order.extend(cards);
            } else {
                order.extend(rest.by_ref().take(count));
            }
        }
        Ok(order)
    }
}

impl Dealt {
    /// `order` から [`Needs`] のカードを取り、残りを返す。
    fn take(
        &mut self,
        needs: &Needs,
        order: Vec<CardIdx>,
        id_of: &impl Fn(CardIdx) -> Option<CardId>,
    ) -> Vec<CardIdx> {
        self.face_down = vec![None; needs.face_down.len()];
        let mut face_down = needs.face_down.clone();
        let mut piles = [
            (needs.hand.clone().unwrap_or_default(), &mut self.hand),
            (needs.prizes.clone().unwrap_or_default(), &mut self.prizes),
            (needs.deck.clone().unwrap_or_default(), &mut self.deck),
        ];
        let mut rest = Vec::new();
        for card in order {
            let Some(id) = id_of(card) else { continue };
            let slot = face_down.iter_mut().zip(&mut self.face_down);
            if let Some((need, slot)) = slot.into_iter().find(|(need, _)| **need == Some(id)) {
                *need = None;
                *slot = Some(card);
                continue;
            }
            let pile = piles.iter_mut().find_map(|(need, pile)| {
                need.swap_remove(need.iter().position(|&need| need == id)?);
                Some(pile)
            });
            match pile {
                Some(pile) => pile.push(card),
                None => rest.push(card),
            }
        }
        rest
    }
}

impl Hidden {
    /// 並びの指定に合わせて、サイドと山札を入れ替える。中身と、知っている位置は、もう合っている。
    pub(super) fn arrange(
        &self,
        cards: &[CardInstance],
        zones: &mut PlayerZones,
        deck: Contents<'_>,
        prizes: Contents<'_>,
    ) {
        if let Contents::InOrder(prizes) = prizes {
            let slots = &self.prize_slots;
            put_in_order(cards, zones.prizes_mut(), slots, |slot| slot, prizes);
        }
        if let Contents::InOrder(deck) = deck {
            let from_top = |slot| deck.len().saturating_sub(1).saturating_sub(slot);
            let groups = self.groups.iter().map(|(slots, _)| slots);
            for slots in groups.chain([&self.deck_slots]) {
                put_in_order(cards, zones.deck_mut(), slots, from_top, deck);
            }
        }
    }

    pub(super) fn unknown_hand(&self, zones: &PlayerZones) -> usize {
        zones.hand().len().saturating_sub(self.known_in_hand)
    }

    pub(super) fn unknown_prizes(&self) -> usize {
        self.prize_slots
            .len()
            .saturating_sub(self.known_prizes.len())
    }

    fn unknown_deck(&self) -> usize {
        self.deck_slots.len().saturating_sub(self.unplaced.len())
    }
}

/// `pile` の `slots` のカードを、その中だけで入れ替え、`wanted` の `place(slot)` 番目の ID にする。
fn put_in_order(
    cards: &[CardInstance],
    pile: &mut [CardIdx],
    slots: &[usize],
    place: impl Fn(usize) -> usize,
    wanted: &[CardId],
) {
    for (done, &slot) in slots.iter().enumerate() {
        let is_wanted = |&&other: &&usize| {
            let card = pile.get(other).and_then(|card| cards.get(card.as_usize()));
            card.map(CardInstance::id).as_ref() == wanted.get(place(slot))
        };
        if let Some(&other) = slots.iter().skip(done).find(is_wanted) {
            pile.swap(slot, other);
        }
    }
}

impl AssumedZone {
    fn error(self, problem: ZoneProblem) -> DeterminizeError {
        DeterminizeError::Zone {
            zone: self,
            problem,
        }
    }
}

impl InformationSet {
    pub(super) fn ids(
        &self,
        cards: impl IntoIterator<Item = CardIdx>,
    ) -> impl Iterator<Item = CardId> {
        let id = |card| self.base.card(card).map(CardInstance::id);
        cards.into_iter().filter_map(id)
    }
}

pub(super) fn sorted(cards: impl IntoIterator<Item = CardId>) -> Vec<CardId> {
    let mut cards: Vec<CardId> = cards.into_iter().collect();
    cards.sort_unstable();
    cards
}

/// ID の順の `cards` から `minus` を 1 枚ずつ除いた残り。足りなければ、足りない ID。
pub(super) fn subtract(
    cards: Vec<CardId>,
    minus: impl IntoIterator<Item = CardId>,
) -> Result<Vec<CardId>, CardId> {
    let mut rest = Vec::with_capacity(cards.len());
    let mut minus = minus.into_iter().peekable();
    for id in cards {
        if minus.next_if_eq(&id).is_none() {
            rest.push(id);
        }
    }
    minus.next().map_or(Ok(rest), Err)
}
