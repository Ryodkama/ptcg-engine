//! 対戦の記録。[`ptcg_api::Replay`] を、読み込んだカードの定義で使う。

use std::sync::Arc;

use ptcg_api::{CardLabel, FullTimeline, PlayerTimeline, ReplayError};
use ptcg_cards::CardDb;
use ptcg_engine::{CardCatalog, CardId, PlayerId};

use crate::error::GameError;
use crate::game::{Cards, catch};

/// 1 つの対戦の記録。両者のデッキとシードを持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replay(ptcg_api::Replay);

/// [`Replay::check`] の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayCheck {
    /// 記録との最初の違い。同じ対戦になれば `None`。
    pub mismatch: Option<ptcg_api::Mismatch>,
    /// 記録したときと定義が違うデッキのカード。
    pub changed_cards: Vec<CardId>,
}

impl Replay {
    pub(crate) fn new(replay: ptcg_api::Replay) -> Self {
        Self(replay)
    }

    /// 1 行の JSON にする。
    ///
    /// # Errors
    ///
    /// JSON にできないとき。
    pub fn to_json(&self) -> Result<String, GameError> {
        Ok(self.0.to_json()?)
    }

    /// [`Replay::to_json`] で作った JSON を読む。
    ///
    /// # Errors
    ///
    /// 記録の JSON でないとき、読めない版のとき。
    pub fn from_json(json: &str) -> Result<Self, GameError> {
        Ok(Self(ptcg_api::Replay::from_json(json)?))
    }

    /// 記録した、対戦を進めたことの数。
    #[must_use]
    pub fn steps(&self) -> usize {
        self.0.steps.len()
    }

    /// 再生し、記録と同じ対戦になるかを確かめる。
    ///
    /// # Errors
    ///
    /// 記録の対戦を始められないとき、engine が panic したとき。
    pub fn check(&self, cards: &Cards) -> Result<ReplayCheck, GameError> {
        let played = replaying(|| self.0.play(catalog(cards)))?;
        Ok(ReplayCheck {
            mismatch: played.mismatch,
            changed_cards: played.changed_cards,
        })
    }

    /// 両者のすべてが見える、場面の並び。
    ///
    /// # Errors
    ///
    /// [`Replay::check`] と同じとき。
    pub fn full_timeline(&self, cards: &Cards) -> Result<FullTimeline, GameError> {
        replaying(|| {
            self.0
                .full_timeline(catalog(cards), |id| label(cards.db(), id))
        })
    }

    /// `player` に見えるものだけの、場面の並び。
    ///
    /// # Errors
    ///
    /// [`Replay::check`] と同じとき、途中で違う対戦になったとき。
    pub fn player_timeline(
        &self,
        cards: &Cards,
        player: PlayerId,
    ) -> Result<PlayerTimeline, GameError> {
        let label = |id| label(cards.db(), id);
        replaying(|| self.0.player_timeline(catalog(cards), player, label))
    }
}

/// 記録には panic した対戦のものもある。
pub(crate) fn replaying<T>(f: impl FnOnce() -> Result<T, ReplayError>) -> Result<T, GameError> {
    Ok(catch(f).map_err(GameError::Engine)??)
}

fn catalog(cards: &Cards) -> Arc<dyn CardCatalog> {
    cards.shared_db()
}

fn label(db: &CardDb, id: CardId) -> Option<CardLabel> {
    let card = db.get(id)?;
    let attacks = card.attacks().iter();
    let abilities = card.abilities().iter();
    Some(CardLabel {
        name: card.name().to_owned(),
        attacks: attacks.map(|attack| attack.name.clone()).collect(),
        abilities: abilities.map(|ability| ability.name.clone()).collect(),
    })
}

#[cfg(test)]
mod tests {
    use ptcg_engine::{ChanceMode, GameConfig};

    use super::*;
    use crate::game::{Game, GameSettings};
    use crate::seed::RandomChooser;
    use crate::testing;

    fn new_game() -> Game {
        let settings = GameSettings::new(GameConfig::default()).unwrap();
        Game::new(&testing::cards(), testing::decks(), [5; 32], settings).unwrap()
    }

    fn play(game: &mut Game, limit: usize) {
        let mut chooser = RandomChooser::new(5, 0);
        for _ in 0..limit {
            let Some(action) = chooser.choose(game.num_actions()) else {
                return;
            };
            game.step(i64::try_from(action).unwrap()).unwrap();
        }
    }

    #[test]
    fn a_game_can_be_replayed_at_any_time() {
        let cards = testing::cards();
        let same = ReplayCheck {
            mismatch: None,
            changed_cards: vec![],
        };
        for limit in [0, 70, usize::MAX] {
            let mut game = new_game();
            play(&mut game, limit);
            for game in [&game, &game.clone()] {
                let replay = game.replay().unwrap();
                assert_eq!(replay.steps(), game.decisions() as usize);
                let replay = Replay::from_json(&replay.to_json().unwrap()).unwrap();
                assert_eq!(replay.check(&cards).unwrap(), same);
                let timeline = replay.full_timeline(&cards).unwrap();
                assert_eq!(timeline.frames.len(), replay.steps() + 1);
            }
            let restarted = game.restart(None, [6; 32]).unwrap();
            assert_eq!(restarted.replay().unwrap().steps(), 0);
        }
    }

    /// 途中から始まる対戦は、始めからの選択が分からない。
    #[test]
    fn games_that_start_in_the_middle_have_no_replay() {
        let mut game = new_game();
        play(&mut game, 30);
        let cards = testing::cards();
        let loaded = Game::load(&cards, &game.save().unwrap()).unwrap();
        let searched = Game::from_state(&cards, game.state().clone(), ChanceMode::Internal);
        for other in [loaded, searched] {
            assert!(matches!(other.replay(), Err(GameError::Replay(_))));
        }
    }

    /// 不具合の報告に使えるよう、panic した対戦も、そこまでの選択を残す。
    #[test]
    fn a_broken_game_keeps_its_choices() {
        let mut game = new_game();
        play(&mut game, 30);
        game.panics = true;
        assert!(game.step(0).is_err());
        let replay = game.replay().unwrap();
        assert_eq!(replay.steps(), 31);
        assert!(replay.0.checkpoints.is_empty());
        assert_eq!(replay.0.end, None);
    }
}
