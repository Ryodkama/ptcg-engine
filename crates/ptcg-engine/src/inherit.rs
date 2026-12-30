//! BREAK進化ポケモンが、進化する前のカードから引きつぐもの。
//!
//! カードのルール：「BREAK進化する前の●●の「ワザ・特性・弱点・抵抗力・にげる」を引きつぐ。」引きついだワザと特性は、
//! 書かれているカード（下に重なっているカード）と、そのカードの中の並び順で表す。どうぐに書かれているワザと特性と
//! 同じ表し方で、選択肢も記録も同じ形になる。
//!
//! 最大 HP、タイプ、名前、ルールは引きつがない。古代能力はルールに無いので、引きつがない。

use crate::catalog::Stage;
use crate::ids::{CardIdx, PlayerId};
use crate::state::GameState;
use crate::zones::FieldPokemon;

impl GameState {
    /// 場の `pokemon` がBREAK進化ポケモンなら、ワザや特性などを引きつぐカード。対戦のどのカードもBREAK進化ポケモンで
    /// なければ、カードの定義を引かない。
    #[inline]
    pub(crate) fn inherited_card(&self, pokemon: &FieldPokemon) -> Option<CardIdx> {
        if !self.catalog().has_break_evolution() {
            return None;
        }
        self.card_below_break(pokemon)
    }

    /// [`GameState::inherited_card`] と同じ。`pokemon` は、場のポケモンのいちばん上のカード。
    #[inline]
    pub(crate) fn inherited_by(&self, pokemon: CardIdx) -> Option<CardIdx> {
        if !self.catalog().has_break_evolution() {
            return None;
        }
        let mut players = PlayerId::ALL.into_iter();
        let (_, pokemon) = players.find_map(|player| self.zones(player).find_pokemon(pokemon))?;
        self.card_below_break(pokemon)
    }

    #[cold]
    fn card_below_break(&self, pokemon: &FieldPokemon) -> Option<CardIdx> {
        let &below = pokemon.evolved_from().last()?;
        let id = self.card(pokemon.card())?.id();
        (self.catalog().stage(id) == Some(Stage::Break)).then_some(below)
    }

    /// 場の `pokemon` が持つワザと特性が書かれているカード。いちばん上のカードと、引きつぐカードの順。
    #[inline]
    pub(crate) fn text_cards(
        &self,
        pokemon: &FieldPokemon,
    ) -> impl Iterator<Item = CardIdx> + use<> {
        std::iter::once(pokemon.card()).chain(self.inherited_card(pokemon))
    }

    /// `player` の場のポケモンのうち、`card` に書かれているワザと特性を、自分のものとして持つポケモン。
    pub(crate) fn holder_of_text(&self, player: PlayerId, card: CardIdx) -> Option<&FieldPokemon> {
        let mut field = self.zones(player).field();
        field.find(|pokemon| self.text_cards(pokemon).any(|of| of == card))
    }
}

#[cfg(test)]
mod tests;
