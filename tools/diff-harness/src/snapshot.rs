//! 判断のときの盤面を、C++ 版のドライバーと同じ文字列にする（README の「観測の行」）。
//!
//! 比べるのは、番の数と手番、各プレイヤーの山札の並び、手札、トラッシュ、サイドの並び、
//! 場のポケモン（カード、進化前のカード、エネルギー、どうぐ、ダメカン）、バトルポケモンの
//! 特殊状態、場のスタジアム。
//! 並びに意味の無い領域は並べ替える。

use ptcg_engine::{CardId, CardIdx, FieldPokemon, GameState, PlayerId, SpecialCondition};

use crate::protocol::{id_list, joined, p, sorted_id_list};

/// 盤面の 1 行。
pub(crate) fn snapshot(state: &GameState) -> String {
    let (turn, player) = state.turn().map_or((0, "-".to_owned()), |t| {
        (t.number(), p(t.player()).to_string())
    });
    let players: Vec<String> = PlayerId::ALL
        .into_iter()
        .map(|player| player_block(state, player))
        .collect();
    let stadium = PlayerId::ALL
        .into_iter()
        .find_map(|player| state.zones(player).stadium())
        .map_or_else(|| "-".to_owned(), |card| id_list(&ids(state, &[card])));
    format!(
        "t={turn} p={player} stadium={stadium} {}",
        players.join(" ")
    )
}

fn player_block(state: &GameState, player: PlayerId) -> String {
    let zones = state.zones(player);
    let active = zones
        .active()
        .map_or_else(|| "-".to_owned(), |pokemon| pokemon_text(state, pokemon));
    let bench: Vec<String> = zones
        .bench()
        .iter()
        .map(|pokemon| pokemon_text(state, pokemon))
        .collect();
    format!(
        "P{} deck={} hand={} discard={} prizes={} active={active} conditions={} bench={}",
        p(player),
        id_list(&ids(state, zones.deck())),
        sorted_id_list(&ids(state, zones.hand())),
        sorted_id_list(&ids(state, zones.discard())),
        id_list(&ids(state, zones.prizes())),
        zones
            .active()
            .map_or_else(|| "-".to_owned(), conditions_text),
        joined(&bench, ";"),
    )
}

/// 特殊状態を、どく、やけど、ねむり・マヒ・こんらんの順に並べる。
fn conditions_text(pokemon: &FieldPokemon) -> String {
    let names: Vec<String> = pokemon
        .conditions()
        .iter()
        .map(|condition| {
            match condition {
                SpecialCondition::Poisoned => "poisoned",
                SpecialCondition::Burned => "burned",
                SpecialCondition::Asleep => "asleep",
                SpecialCondition::Paralyzed => "paralyzed",
                SpecialCondition::Confused => "confused",
            }
            .to_owned()
        })
        .collect();
    joined(&names, ",")
}

/// `<カード>/<進化前>/<エネルギー>/<どうぐ>/<ダメカン>`。進化前、エネルギー、どうぐは並べ替える。
/// ダメカンは、多くても最大 HP のぶんとする。
fn pokemon_text(state: &GameState, pokemon: &FieldPokemon) -> String {
    let card = ids(state, &[pokemon.card()]);
    let placed = pokemon.damage_counters().0;
    let below = [pokemon.evolved_from(), pokemon.united_with()].concat();
    // C++ 版は、ダメージを受けて残り HP がなくなると、ダメカンを最大 HP のぶんで止める。きぜつの処理の
    // 前に次のバトルポケモンを出すときにだけ見える。
    let counters = match state.max_hp(pokemon.card()) {
        Some(hp) if placed > 0 => placed.min(hp.0 / 10),
        Some(_) | None => placed,
    };
    format!(
        "{}/{}/{}/{}/{}",
        id_list(&card),
        sorted_id_list(&ids(state, &below)),
        sorted_id_list(&ids(state, pokemon.energies())),
        sorted_id_list(&ids(state, pokemon.tools())),
        counters,
    )
}

/// 状態の中のカードの、カード ID。
pub(crate) fn ids(state: &GameState, cards: &[CardIdx]) -> Vec<CardId> {
    // 領域にあるカードは必ず状態にある（engine の不変条件）。
    cards
        .iter()
        .filter_map(|&card| state.card(card).map(|c| c.id()))
        .collect()
}
