//! [`InformationSet`] から [`Situation`] を書き出す。

use super::super::{InformationSet, of};
use super::{
    DeckCard, DeckCardGroup, DeckPlace, DeckSituation, DeclarableAbility, HandCard, HandSituation,
    KnockOutAttack, KnockOutSituation, LastAttackSituation, OpponentKnowledge, OpponentSide,
    OwnSide, PlayerEffectSituation, PlayerListenerSituation, PokemonEffectSituation,
    PokemonSituation, PrizeKnowledge, PrizePlace, PrizeSituation, PrizesTakenSituation, PublicSide,
    Scene, SeenCard, Situation, SituationError, SourceCard, TurnSituation, UsedAbilitySituation,
};
use crate::applied::{AppliedKind, Origin};
use crate::card::CardInstance;
use crate::history::UsedAttack;
use crate::ids::{CardId, CardIdx, PlayerId, PokemonId};
use crate::observe::PokemonEffect;
use crate::state::GameState;
use crate::turn::OncePerTurn;
use crate::zones::FieldPokemon;

/// 1 人のプレイヤーの、分かっている山札のカード。
#[derive(Default)]
pub(super) struct DeckLayout {
    /// ID の順。
    pub(super) unplaced: Vec<CardIdx>,
    /// 上から何枚目かと、カード。上から順。
    pub(super) places: Vec<(u32, CardIdx)>,
    pub(super) groups: Vec<(Vec<u32>, Vec<CardIdx>)>,
}

impl InformationSet {
    /// 対戦の外からも組み立てられる形にする。状態の中の番号は含まない。
    ///
    /// [`Situation::information_set`] で組み立てたものからは、番号のほかは同じ状態ができる。
    ///
    /// # Errors
    ///
    /// 番の中の行動を選ぶ場面でないとき：[`SituationError::Scene`]
    pub fn situation(&self) -> Result<Situation, SituationError> {
        let base = &self.base;
        if !base.stack().is_waiting_for_main_action() {
            return Err(SituationError::Scene(scene(base)));
        }
        let incomplete = SituationError::Scene(Scene::Resolving);
        let turn = base.turn().ok_or_else(|| incomplete.clone())?;
        let public = |player| self.public_side(player).ok_or_else(|| incomplete.clone());
        let (me, them) = (self.me, self.me.opponent());
        let cards = base.cards().iter();
        let mut deck_list: Vec<CardId> = cards
            .filter(|card| card.owner() == me)
            .map(CardInstance::id)
            .collect();
        deck_list.sort_unstable();
        let hand = base.zones(me).hand().iter();
        let hand = hand.filter_map(|&card| {
            let card = base.card(card)?;
            Some(HandCard {
                id: card.id(),
                known_to_opponent: card.is_known_by(them),
            })
        });
        Ok(Situation {
            me,
            scene: Scene::MainAction,
            turn: TurnSituation {
                number: turn.number(),
                first: turn.first_player(),
                used: OncePerTurn::ALL
                    .into_iter()
                    .filter(|&action| turn.has_used(action))
                    .collect(),
                stadium_effect: turn
                    .stadium_effect_used()
                    .and_then(|card| self.seen_card(card)),
                declarable_abilities: self.declarable_abilities(turn.player()),
            },
            own: OwnSide {
                deck_list,
                hand: hand.collect(),
                deck: self.deck_situation(me),
                prizes: self.prize_situation(me),
                public: public(me)?,
            },
            opponent: OpponentSide {
                hand: HandSituation {
                    count: count(base.zones(them).hand().len()),
                    known: self.ids_of(&self.known_hand(them)),
                },
                deck: self.deck_situation(them),
                prizes: self.prize_situation(them),
                unlocated: self.ids_of(&self.unlocated()),
                public: public(them)?,
            },
            ability_order: base
                .ability_order()
                .iter()
                .filter_map(|&card| self.seen_card(card))
                .collect(),
            tiebreaks: base.stack().tiebreaks(),
            config: base.config(),
        })
    }

    fn declarable_abilities(&self, player: PlayerId) -> Vec<DeclarableAbility> {
        let opportunities = self.base.triggers().opportunities();
        let still_open = opportunities.filter_map(|(pokemon, card, ability, energy)| {
            let number = self.field_number(player, pokemon)?;
            let now = self.base.zones(player).field().nth(usize::from(number))?;
            let card = card.unwrap_or(now.card());
            // 進化したあとのカードは、特性も別のもの。
            let mut texts = self.base.text_cards(now);
            if !texts.any(|text| text == card) {
                return None;
            }
            let energy = energy.and_then(|energy| {
                let slot = now.energies().iter().position(|&card| card == energy)?;
                u8::try_from(slot).ok()
            });
            Some(DeclarableAbility {
                pokemon: number,
                ability,
                energy,
                inherited: card != now.card(),
            })
        });
        still_open.collect()
    }

    fn ids_of(&self, cards: &[CardIdx]) -> Vec<CardId> {
        self.ids(cards.iter().copied()).collect()
    }

    /// 並びに意味の無いカードを、状態の中の番号の順が出ないように並べる。
    pub(super) fn by_id(&self, mut cards: Vec<CardIdx>) -> Vec<CardIdx> {
        let known_to_opponent = |card: CardIdx| self.base.is_known(card, self.me.opponent());
        cards.sort_by_key(|&card| {
            let id = self.base.card(card).map(CardInstance::id);
            (id, known_to_opponent(card), card)
        });
        cards
    }

    /// 相手の手札のうち、分かっているもの。
    pub(super) fn known_hand(&self, player: PlayerId) -> Vec<CardIdx> {
        let mut hand = self.base.zones(player).hand().to_vec();
        hand.retain(|&card| self.base.is_known(card, self.me));
        self.by_id(hand)
    }

    /// 見えない領域のどこかにある、何のカードか分かっている相手のカード。
    pub(super) fn unlocated(&self) -> Vec<CardIdx> {
        let theirs = of(&self.hidden, self.me.opponent());
        let mut cards = theirs.cards.clone();
        cards.retain(|card| theirs.unidentified.binary_search(card).is_err());
        self.by_id(cards)
    }

    pub(super) fn known_prizes(&self, player: PlayerId) -> Vec<CardIdx> {
        self.by_id(of(&self.hidden, player).known_prizes.clone())
    }

    /// 位置も分かっているサイド。位置と、カード。
    pub(super) fn placed_prizes(&self, player: PlayerId) -> Vec<(u32, CardIdx)> {
        let free = &of(&self.hidden, player).prize_slots;
        let prizes = self.base.zones(player).prizes().iter().enumerate();
        prizes
            .filter(|(slot, _)| free.binary_search(slot).is_err())
            .map(|(slot, &card)| (count(slot), card))
            .collect()
    }

    pub(super) fn deck_layout(&self, player: PlayerId) -> DeckLayout {
        let hidden = of(&self.hidden, player);
        let deck = self.base.zones(player).deck();
        let from_top = |slot: usize| count(deck.len().saturating_sub(slot).saturating_sub(1));
        let places = (0..).zip(deck.iter().rev());
        let is_placed = |card: CardIdx| {
            let card = self.base.card(card);
            card.is_some_and(|card| card.is_placed_by(self.me))
        };
        DeckLayout {
            unplaced: self.by_id(hidden.unplaced.clone()),
            places: places
                .filter(|&(_, &card)| is_placed(card))
                .map(|(from_top, &card)| (from_top, card))
                .collect(),
            groups: hidden
                .groups
                .iter()
                .map(|(slots, cards)| {
                    let slots = slots.iter().rev().map(|&slot| from_top(slot));
                    (slots.collect(), self.by_id(cards.clone()))
                })
                .collect(),
        }
    }

    fn deck_situation(&self, player: PlayerId) -> DeckSituation {
        let opponent = self.me.opponent();
        let cards = |cards: Vec<CardIdx>| {
            let cards = cards.into_iter().filter_map(|card| self.base.card(card));
            cards
                .map(|card| DeckCard {
                    id: card.id(),
                    known_to_opponent: card.is_known_by(opponent),
                })
                .collect()
        };
        let layout = self.deck_layout(player);
        let places = layout.places.into_iter().filter_map(|(from_top, card)| {
            let card = self.base.card(card)?;
            let knowledge = if card.is_placed_by(opponent) {
                OpponentKnowledge::Place
            } else if let Some(group) = card.group_of(opponent) {
                OpponentKnowledge::Group(group)
            } else if card.is_known_by(opponent) {
                OpponentKnowledge::Card
            } else {
                OpponentKnowledge::Nothing
            };
            Some(DeckPlace {
                from_top,
                id: card.id(),
                opponent: knowledge,
            })
        });
        DeckSituation {
            count: count(self.base.zones(player).deck().len()),
            unplaced: cards(layout.unplaced),
            places: places.collect(),
            groups: layout
                .groups
                .into_iter()
                .map(|(from_top, group)| DeckCardGroup {
                    from_top,
                    cards: cards(group),
                })
                .collect(),
        }
    }

    fn prize_situation(&self, player: PlayerId) -> PrizeSituation {
        let places = self.placed_prizes(player);
        let places = places.into_iter().filter_map(|(slot, card)| {
            let card = self.base.card(card)?;
            let known_to = if card.is_face_up() {
                PrizeKnowledge::FaceUp
            } else if card.is_placed_by(self.me.opponent()) {
                PrizeKnowledge::Both
            } else {
                PrizeKnowledge::OnlyMe
            };
            Some(PrizePlace {
                slot,
                id: card.id(),
                known_to,
            })
        });
        PrizeSituation {
            count: count(self.base.zones(player).prizes().len()),
            known: self.ids_of(&self.known_prizes(player)),
            places: places.collect(),
        }
    }

    /// バトルポケモンがいなければ `None`。番の中の行動を選ぶ場面では、必ずいる。
    fn public_side(&self, player: PlayerId) -> Option<PublicSide> {
        let base = &self.base;
        let zones = base.zones(player);
        let id = |card: CardIdx| base.card(card).map(CardInstance::id);
        let field = |pokemon| self.pokemon_situation(player, pokemon);
        let history = base.history();
        let used_attack = |used: UsedAttack| {
            Some(LastAttackSituation {
                turn: used.turn.get(),
                card: id(used.card?)?,
                attack: used.attack,
                of: used.of,
                by_gx_effect: used.by_gx_effect,
                pokemon: self.field_number(player, used.pokemon),
            })
        };
        let effects = base.recorded_player_effects(player);
        let effects = effects.filter_map(|recorded| {
            Some(PlayerEffectSituation {
                effect: recorded.effect.clone(),
                period: recorded.period,
                source: self.source_card(recorded.origin)?,
                while_user_active: recorded.while_user_active,
                by_gx_attack: recorded.by_gx_attack,
                except: recorded
                    .except
                    .iter()
                    .filter_map(|&id| self.field_number(player, id))
                    .collect(),
                sheltered: recorded
                    .sheltered
                    .iter()
                    .filter_map(|&id| self.field_number(player, id))
                    .collect(),
            })
        });
        let listeners = base.recorded_listeners(player);
        let listeners = listeners.filter_map(|(trigger, period, origin)| {
            Some(PlayerListenerSituation {
                trigger: trigger.clone(),
                period,
                source: self.source_card(origin)?,
            })
        });
        let knock_outs = history.recent_knock_outs(base.turn(), player);
        let knock_outs = knock_outs.filter_map(|record| {
            Some(KnockOutSituation {
                turn: record.turn.get(),
                card: id(record.card)?,
                types: record.types.clone(),
                attack: record.attack.map(|attack| KnockOutAttack {
                    user: attack.user,
                    in_active: attack.in_active,
                    more_prizes: attack.more_prizes,
                    user_card: attack.user_card,
                    at_full_hp: attack.at_full_hp,
                }),
            })
        });
        let used_abilities = base.used_abilities().by_player(player);
        let used_abilities = used_abilities.filter_map(|(pokemon, card, ability)| {
            Some(UsedAbilitySituation {
                card: id(card)?,
                ability,
                pokemon: pokemon.and_then(|pokemon| self.field_number(player, pokemon)),
            })
        });
        Some(PublicSide {
            active: field(zones.active()?)?,
            bench: zones.bench().iter().filter_map(field).collect(),
            bench_capacity: Some(zones.bench_capacity()),
            trims_first: Some(zones.trims_first()),
            discard: self.ids_of(zones.discard()),
            lost_zone: self.ids_of(zones.lost_zone()),
            stadium: zones.stadium().and_then(id),
            stadium_turned: zones.stadium_turned(),
            effects: effects.collect(),
            listeners: listeners.collect(),
            knock_outs: knock_outs.collect(),
            prizes_taken: history
                .recent_prizes_taken(base.turn(), player)
                .map(|(turn, count)| PrizesTakenSituation {
                    turn: turn.get(),
                    count,
                })
                .collect(),
            played: history
                .played_this_turn(base.turn(), player)
                .filter_map(id)
                .collect(),
            once_per_game: history.once_per_game(player).to_vec(),
            vstar_power_used: history.vstar_power_used(player),
            gx_attack_used: history.gx_attack_used(player),
            last_attack: history.last_attack(player).and_then(used_attack),
            earlier_attacks: (history.earlier_attacks(player).filter_map(used_attack)).collect(),
            used_abilities: used_abilities.collect(),
            setup: base.setup_report(player),
        })
    }

    fn pokemon_situation(
        &self,
        owner: PlayerId,
        pokemon: &FieldPokemon,
    ) -> Option<PokemonSituation> {
        let this_turn = self.base.this_turn_view(owner, pokemon.id());
        let effects = self.base.recorded_effects(pokemon.id());
        let effects = effects.filter_map(|recorded| {
            Some(PokemonEffectSituation {
                effect: match recorded.kind {
                    AppliedKind::Continuous(effect) => PokemonEffect::Continuous(*effect),
                    AppliedKind::Listener(trigger) => PokemonEffect::Listener(trigger.clone()),
                    AppliedKind::Ability(ability) => PokemonEffect::Ability(ability.clone()),
                    #[cfg(test)]
                    AppliedKind::Test(_) => return None,
                },
                period: recorded.period,
                source: self.source_card(recorded.origin)?,
                user: recorded.user?,
                while_user_active: recorded.while_active.is_some(),
            })
        });
        Some(PokemonSituation {
            card: self.base.card(pokemon.card())?.id(),
            evolved_from: self.ids_of(pokemon.evolved_from()),
            united_with: self.ids_of(pokemon.united_with()),
            energies: self.ids_of(pokemon.energies()),
            tools: self.ids_of(pokemon.tools()),
            damage_counters: pokemon.damage_counters(),
            entered_turn: pokemon.entered_turn(),
            devolved: pokemon.devolved(),
            conditions: *pokemon.conditions(),
            effects: effects.collect(),
            moved_from_bench: this_turn.moved_from_bench(),
            moved_from_bench_last_turn: this_turn.moved_from_bench_last_turn(),
            retreated: this_turn.retreated(),
            healed: this_turn.healed(),
            tool_attached_from_hand: this_turn.tool_attached_from_hand(),
            attack_damage_taken: this_turn.attack_damage_taken(),
            damaged_in_active: this_turn.damaged_in_active(),
        })
    }

    fn source_card(&self, origin: Origin) -> Option<SourceCard> {
        let card = self.seen_card(origin.card())?;
        Some(match origin {
            Origin::Attack(_) => SourceCard::Attack(card),
            Origin::Ability(_) => SourceCard::Ability(card),
            Origin::Trainer(_) => SourceCard::Trainer(card),
            Origin::Tool(_) => SourceCard::Tool(card),
            Origin::Energy(_) => SourceCard::Energy(card),
        })
    }

    fn seen_card(&self, card: CardIdx) -> Option<SeenCard> {
        let instance = self.base.card(card)?;
        let owner = instance.owner();
        let mut field = (0..=u8::MAX).zip(self.base.zones(owner).field());
        let pokemon = field.find(|(_, pokemon)| pokemon.cards().any(|other| other == card));
        Some(SeenCard {
            owner,
            id: instance.id(),
            pokemon: pokemon.map(|(number, _)| number),
        })
    }

    fn field_number(&self, player: PlayerId, pokemon: PokemonId) -> Option<u8> {
        let mut field = (0..=u8::MAX).zip(self.base.zones(player).field());
        let found = field.find(|(_, other)| other.id() == pokemon);
        found.map(|(number, _)| number)
    }
}

/// 領域の枚数は、アリーナの上限以下なので `u32` に収まる。
fn count(cards: usize) -> u32 {
    u32::try_from(cards).unwrap_or(u32::MAX)
}

/// 番の中の行動を選ぶ場面でない状態が、どの場面か。
fn scene(state: &GameState) -> Scene {
    if state.stack().is_finished() {
        Scene::Finished
    } else if state.in_setup() {
        Scene::Setup
    } else {
        Scene::Resolving
    }
}
