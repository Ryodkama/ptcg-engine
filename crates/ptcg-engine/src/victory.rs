//! 勝敗の判定（上級ガイド p.13）。
//!
//! 判定する時点（きぜつの処理でサイドをとった後と、番の最初に山札を引くとき）は、呼ぶ側が決める
//! （docs/design-effects.md 7.3）。設定でタイブレークを有効にしていれば、引き分けのときに
//! タイブレークを始める。

use crate::decision::{InternalError, Outcome};
use crate::ids::PlayerId;
use crate::setup::start_tiebreak;
use crate::stack::Progress;
use crate::state::GameState;

/// 勝敗を判定し、決まっていれば対戦を終える。引き分けで、設定でタイブレークを有効にしていれば、
/// 終えずにタイブレークを始める（上級ガイド p.13）。勝敗が決まっていなければ `None`。
///
/// `cannot_draw` は [`judge`] と同じ。
pub(crate) fn conclude(
    state: &mut GameState,
    cannot_draw: Option<PlayerId>,
) -> Result<Option<Progress>, InternalError> {
    match judge(state, cannot_draw) {
        None => Ok(None),
        Some(Outcome::Draw) if state.config().tiebreak => {
            start_tiebreak(state)?;
            Ok(Some(Progress::Running))
        }
        Some(outcome) => Ok(Some(Progress::Finished(outcome))),
    }
}

impl GameState {
    /// これまでに始めたタイブレークの数。0 なら最初の対戦。
    #[must_use]
    pub fn tiebreaks(&self) -> u16 {
        self.stack().tiebreaks()
    }
}

/// 今の盤面で勝敗が決まっていれば、その結果。
///
/// `cannot_draw` は、番の最初に山札が無くて引けなかったプレイヤー。この条件は盤面に残らないので、
/// 引く時点で呼ぶ側が渡す。
fn judge(state: &GameState, cannot_draw: Option<PlayerId>) -> Option<Outcome> {
    let [p0, p1] = PlayerId::ALL.map(|player| loss_count(state, player, cannot_draw));
    // 相手の負けの条件は自分の勝ちの条件なので、表（p.13）の「勝ちの条件と負けの条件の数を比べる」は
    // 両者の負けの条件の数を比べるのと同じ。
    match p0.cmp(&p1) {
        std::cmp::Ordering::Less => Some(Outcome::Win(PlayerId::P0)),
        std::cmp::Ordering::Greater => Some(Outcome::Win(PlayerId::P1)),
        std::cmp::Ordering::Equal => (p0 > 0).then_some(Outcome::Draw),
    }
}

/// `player` が満たしている負けの条件の数（上級ガイド p.13）。
fn loss_count(state: &GameState, player: PlayerId, cannot_draw: Option<PlayerId>) -> u8 {
    let zones = state.zones(player);
    let opponent_prizes = state.zones(player.opponent()).prizes().len();
    // タイブレークでは、相手よりサイドが多く残っていれば負け（p.13）。サイドをすべてとられたことと
    // 合わせて 1 つの条件に数え、サイドの差だけで 2 つぶんにならないようにする
    // （docs/design-effects.md 7.3）。
    let behind = state.stack().tiebreaks() > 0 && zones.prizes().len() > opponent_prizes;
    let prizes_lost = opponent_prizes == 0 || behind;
    let no_pokemon = zones.active().is_none() && zones.bench().is_empty();
    let deck_out = cannot_draw == Some(player);
    [prizes_lost, no_pokemon, deck_out]
        .into_iter()
        .map(u8::from)
        .sum()
}

#[cfg(test)]
mod tests {
    //! 根拠は上級ガイド p.13 の勝ち負けの表。カードは架空のもの。

    use super::*;
    use crate::catalog::testing::all_basic;
    use crate::ids::CardId;
    use crate::zones::{Location, Zone};

    const P0: PlayerId = PlayerId::P0;
    const P1: PlayerId = PlayerId::P1;

    /// 1 人のプレイヤーが満たす負けの条件。
    #[derive(Debug, Clone, Copy, Default)]
    struct Losses {
        /// 相手がサイドをすべてとった。
        prizes_taken: bool,
        /// 自分の場にポケモンがいない。
        no_pokemon: bool,
        /// 番の最初に山札が引けなかった。
        deck_out: bool,
    }

    const NONE: Losses = Losses {
        prizes_taken: false,
        no_pokemon: false,
        deck_out: false,
    };
    const PRIZES: Losses = Losses {
        prizes_taken: true,
        ..NONE
    };
    const NO_POKEMON: Losses = Losses {
        no_pokemon: true,
        ..NONE
    };
    const DECK_OUT: Losses = Losses {
        deck_out: true,
        ..NONE
    };

    impl Losses {
        fn and(self, other: Losses) -> Losses {
            Losses {
                prizes_taken: self.prizes_taken || other.prizes_taken,
                no_pokemon: self.no_pokemon || other.no_pokemon,
                deck_out: self.deck_out || other.deck_out,
            }
        }

        fn count(self) -> u8 {
            [self.prizes_taken, self.no_pokemon, self.deck_out]
                .into_iter()
                .map(u8::from)
                .sum()
        }
    }

    /// 両者が `losses` の条件を満たす盤面と、引けなかったプレイヤーを作って判定する。
    fn judge_board(losses: [Losses; 2]) -> Option<Outcome> {
        let deck = vec![CardId(1); 3];
        let mut state = GameState::with_decks(all_basic(), [deck.clone(), deck], [0; 32]).unwrap();
        let mut cannot_draw = None;
        for (player, loss) in PlayerId::ALL.into_iter().zip(losses) {
            if !loss.no_pokemon {
                state
                    .move_deck_top(player, Location::new(player, Zone::Active))
                    .unwrap();
            }
            // 相手がサイドをすべてとっていなければ、相手のサイドが 1 枚残っている。
            if !loss.prizes_taken {
                let opponent = player.opponent();
                state
                    .move_deck_top(opponent, Location::new(opponent, Zone::Prizes))
                    .unwrap();
            }
            if loss.deck_out {
                assert_eq!(cannot_draw, None, "番の最初に引くのは 1 人だけ");
                cannot_draw = Some(player);
            }
        }
        judge(&state, cannot_draw)
    }

    #[test]
    fn no_condition_means_the_game_goes_on() {
        assert_eq!(judge_board([NONE, NONE]), None);
    }

    #[test]
    fn each_single_condition_loses() {
        for loss in [PRIZES, NO_POKEMON, DECK_OUT] {
            assert_eq!(
                judge_board([loss, NONE]),
                Some(Outcome::Win(P1)),
                "{loss:?}"
            );
            assert_eq!(
                judge_board([NONE, loss]),
                Some(Outcome::Win(P0)),
                "{loss:?}"
            );
        }
    }

    #[test]
    fn simultaneous_conditions_follow_the_table() {
        let cases = [
            // 両者がサイドをすべてとった。
            ([PRIZES, PRIZES], Some(Outcome::Draw)),
            // 最後のサイドをとったが、同時に自分の場のポケモンもいなくなった。
            ([NO_POKEMON, PRIZES], Some(Outcome::Draw)),
            // 最後のサイドをとり、同時に相手の場のポケモンもいなくなった。勝ち 2 つ、負け 0。
            ([NONE, PRIZES.and(NO_POKEMON)], Some(Outcome::Win(P0))),
            // 勝ち 2 つ、負け 1 つ。
            ([NO_POKEMON, PRIZES.and(NO_POKEMON)], Some(Outcome::Win(P0))),
            // 勝ち 2 つ、負け 2 つ。
            (
                [PRIZES.and(NO_POKEMON), PRIZES.and(NO_POKEMON)],
                Some(Outcome::Draw),
            ),
            // 引けなかったが、相手の場のポケモンもいない。
            ([DECK_OUT, NO_POKEMON], Some(Outcome::Draw)),
            // 勝ち 1 つ、負け 3 つ。
            (
                [PRIZES.and(NO_POKEMON).and(DECK_OUT), PRIZES],
                Some(Outcome::Win(P1)),
            ),
            // 勝ち 2 つ、負け 3 つ。
            (
                [PRIZES.and(NO_POKEMON).and(DECK_OUT), PRIZES.and(NO_POKEMON)],
                Some(Outcome::Win(P1)),
            ),
        ];
        for (losses, expected) in cases {
            assert_eq!(judge_board(losses), expected, "{losses:?}");
        }
    }

    #[test]
    fn every_combination_compares_the_number_of_conditions() {
        let all: Vec<Losses> = (0..8_u8)
            .map(|bits| Losses {
                prizes_taken: bits & 1 != 0,
                no_pokemon: bits & 2 != 0,
                deck_out: bits & 4 != 0,
            })
            .collect();
        for &a in &all {
            for &b in &all {
                if a.deck_out && b.deck_out {
                    continue;
                }
                let expected = match a.count().cmp(&b.count()) {
                    std::cmp::Ordering::Less => Some(Outcome::Win(P0)),
                    std::cmp::Ordering::Greater => Some(Outcome::Win(P1)),
                    std::cmp::Ordering::Equal if a.count() == 0 => None,
                    std::cmp::Ordering::Equal => Some(Outcome::Draw),
                };
                assert_eq!(judge_board([a, b]), expected, "{a:?} {b:?}");
                // プレイヤーを入れ替えると、結果も入れ替わる。
                let swapped = expected.map(|outcome| match outcome {
                    Outcome::Win(player) => Outcome::Win(player.opponent()),
                    other @ (Outcome::Draw | Outcome::Aborted(_)) => other,
                });
                assert_eq!(judge_board([b, a]), swapped, "{b:?} {a:?}");
            }
        }
    }

    #[test]
    fn bench_pokemon_count_as_pokemon_in_play() {
        let deck = vec![CardId(1); 3];
        let mut state = GameState::with_decks(all_basic(), [deck.clone(), deck], [0; 32]).unwrap();
        for player in PlayerId::ALL {
            state
                .move_deck_top(player, Location::new(player, Zone::Prizes))
                .unwrap();
        }
        state
            .move_deck_top(P0, Location::new(P0, Zone::Bench))
            .unwrap();
        state
            .move_deck_top(P1, Location::new(P1, Zone::Active))
            .unwrap();
        // バトル場が空でも、ベンチにいれば「場のポケモンがいない」にはならない。
        assert_eq!(judge(&state, None), None);
    }

    /// タイブレークの対戦で、両者のサイドの残りが `prizes` 枚、`empty` のプレイヤーの場にポケモンが
    /// いない盤面を作って判定する。
    fn judge_tiebreak(
        prizes: [usize; 2],
        empty: &[PlayerId],
        cannot_draw: Option<PlayerId>,
    ) -> Option<Outcome> {
        let deck = vec![CardId(1); 8];
        let mut state = GameState::with_decks(all_basic(), [deck.clone(), deck], [0; 32]).unwrap();
        state.stack_mut().count_tiebreak();
        for (player, count) in PlayerId::ALL.into_iter().zip(prizes) {
            if !empty.contains(&player) {
                state
                    .move_deck_top(player, Location::new(player, Zone::Active))
                    .unwrap();
            }
            for _ in 0..count {
                state
                    .move_deck_top(player, Location::new(player, Zone::Prizes))
                    .unwrap();
            }
        }
        judge(&state, cannot_draw)
    }

    #[test]
    fn in_a_tiebreak_fewer_prizes_left_than_the_opponent_wins() {
        // p.13：タイブレークでは、先に相手よりサイドが少なくなったプレイヤーの勝ち。
        assert_eq!(judge_tiebreak([5, 6], &[], None), Some(Outcome::Win(P0)));
        assert_eq!(judge_tiebreak([6, 4], &[], None), Some(Outcome::Win(P1)));
        // 同じ枚数なら続ける。おたがいにとって同じになっても、少なくなってはいない。
        assert_eq!(judge_tiebreak([6, 6], &[], None), None);
        assert_eq!(judge_tiebreak([5, 5], &[], None), None);
    }

    #[test]
    fn in_a_tiebreak_the_other_conditions_still_count() {
        // サイドが同じなら、ほかの条件だけで決まる。
        assert_eq!(
            judge_tiebreak([6, 6], &[], Some(P0)),
            Some(Outcome::Win(P1))
        );
        assert_eq!(judge_tiebreak([5, 5], &[P1], None), Some(Outcome::Win(P0)));
        assert_eq!(judge_tiebreak([5, 5], &[P0, P1], None), Some(Outcome::Draw));
        // サイドで負けていても、相手の場のポケモンもいなければ、条件が 1 つずつで引き分け
        // （docs/design-effects.md 7.3）。
        assert_eq!(judge_tiebreak([5, 4], &[P1], None), Some(Outcome::Draw));
    }

    #[test]
    fn in_a_tiebreak_losing_all_prizes_counts_once_with_being_behind() {
        // 相手がサイドをすべてとったことと、相手よりサイドが多いことは、1 つの条件に数える
        // （docs/design-effects.md 7.3）。2 つに数えると、プレイヤー 1 の勝ちになる。
        assert_eq!(judge_tiebreak([3, 0], &[P1], None), Some(Outcome::Draw));
        // 両者が同時にとり終えたら、サイドは同じでも両者がとり終えた条件を満たす。
        assert_eq!(judge_tiebreak([0, 0], &[], None), Some(Outcome::Draw));
    }
}
