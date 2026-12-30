use std::collections::BTreeSet;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde_json::{Value, json};

use super::*;
use crate::config::{ChanceMode, GameConfig, RuleSet};
use crate::decision::{ChanceOutcome, DecisionKind, PendingDecision, StepResult};
use crate::determinize::DeterminizeError;
use crate::ids::CardId;
use crate::rng::GameRng;
use crate::setup::SetupFrame;
use crate::stack::Frame;
use crate::testing::random_battle::{catalog, deck};

pub(in crate::determinize) fn below(rng: &mut ChaCha8Rng, n: usize) -> usize {
    usize::try_from(rng.next_u64() % u64::try_from(n).unwrap()).unwrap()
}

pub(in crate::determinize) fn deck_of(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let cards = state.cards().iter().filter(|card| card.owner() == player);
    cards.map(CardInstance::id).collect()
}

/// `state` を無作為に 1 歩進める。終わっていれば `false`。
pub(in crate::determinize) fn advance(state: &mut GameState, rng: &mut ChaCha8Rng) -> bool {
    match state.step() {
        StepResult::Decision(decision) => {
            let choice = decision.choices()[below(rng, decision.choices().len())];
            state.apply(choice).unwrap();
        }
        StepResult::Chance(_) => {
            let outcomes = [ChanceOutcome::Heads, ChanceOutcome::Tails];
            state.apply_chance(outcomes[below(rng, 2)]).unwrap();
        }
        StepResult::Finished(_) => return false,
    }
    true
}

/// 無作為な対戦の、判断かコインで止まるたびに `visit` を呼ぶ。
pub(in crate::determinize) fn random_scenes(
    seeds: std::ops::Range<u64>,
    mut visit: impl FnMut(&GameState, &mut ChaCha8Rng),
) {
    let catalog = catalog();
    for seed in seeds {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let decks = [deck(&mut rng), deck(&mut rng)];
        let mut bytes = [0; 32];
        rng.fill_bytes(&mut bytes);
        let config = GameConfig {
            rules: [RuleSet::Official, RuleSet::CabtCompatible][below(&mut rng, 2)],
            chance: [ChanceMode::Internal, ChanceMode::External][below(&mut rng, 2)],
            ..GameConfig::default()
        };
        let state = GameState::new(Arc::clone(&catalog), decks, bytes).unwrap();
        let mut state = state.with_config(config);
        loop {
            let _ = state.step();
            visit(&state, &mut rng);
            if !advance(&mut state, &mut rng) {
                break;
            }
        }
    }
}

fn save(info: &InformationSet) -> Value {
    serde_json::to_value(info).unwrap()
}

fn load(saved: Value) -> Result<InformationSet, serde_json::Error> {
    InformationSet::restore(saved, catalog())
}

/// 効果の途中や準備の間も含めて、保存して読んだものは元と同じで、同じ乱数から同じ状態ができる。
#[test]
fn a_loaded_set_makes_the_same_states_as_the_original() {
    let mut compared = 0;
    let (mut trims, mut mulligans) = (0, 0);
    random_scenes(400..430, |state, rng| {
        let kind = state.offered().map(PendingDecision::kind);
        let is_trim = matches!(kind, Some(DecisionKind::TrimBench { .. }));
        let is_mulligan = kind == Some(DecisionKind::Mulligan);
        if !is_trim && !is_mulligan && below(rng, 6) > 0 {
            return;
        }
        trims += usize::from(is_trim);
        mulligans += usize::from(is_mulligan);
        for me in PlayerId::ALL {
            let Ok(info) = state.information_set(me) else {
                continue;
            };
            let loaded = load(save(&info)).unwrap();
            assert_eq!(loaded, info);
            assert_eq!(loaded.observe(), state.observe(me));
            let theirs = deck_of(state, me.opponent());
            let sampler = GameRng::from_seed([7; 32]);
            let [one, other] =
                [&loaded, &info].map(|info| info.determinize(&theirs, &mut sampler.clone()));
            assert_eq!(one, other);
            compared += 1;
        }
    });
    assert!(compared > 300, "{compared}");
    assert!(trims > 0 && mulligans > 0, "{trims} {mulligans}");
}

/// 保存したものにある相手のカード ID は、見えているか、前に見えたカードのものだけ。自分のカードは、
/// 知らないものの場所が番号の順なので、本当の並びは分からない。乱数と、答えた判断の数も残らない。
#[test]
fn saved_data_names_only_the_cards_that_were_seen() {
    let mut hidden_cards = 0;
    random_scenes(100..108, |state, rng| {
        if below(rng, 6) > 0 {
            return;
        }
        for me in PlayerId::ALL {
            let Ok(info) = state.information_set(me) else {
                continue;
            };
            let saved = save(&info);
            assert_eq!(saved["state"]["stack"]["answered"], 0);
            let blank = serde_json::to_value(GameRng::from_seed([0; 32])).unwrap();
            assert_eq!(saved["state"]["rng"], blank);
            let public = state.identified_cards();
            for (index, card) in state.cards().iter().enumerate() {
                let idx = CardIdx(u16::try_from(index).unwrap());
                let hidden = card.owner() != me && !card.is_known_by(me);
                if hidden && !public.contains(&idx) {
                    assert_eq!(saved["state"]["cards"][index]["id"], 0);
                    hidden_cards += 1;
                }
            }
            for owner in 0..2 {
                let zones = &saved["state"]["players"][owner];
                let unknown = |zone: &str| -> Vec<u64> {
                    let cards = zones[zone].as_array().unwrap().iter();
                    let cards = cards.map(|card| card.as_u64().unwrap());
                    cards
                        .filter(|&card| {
                            let card = CardIdx(u16::try_from(card).unwrap());
                            !state.is_known(card, me)
                        })
                        .collect()
                };
                let cards: Vec<u64> = ["hand", "prizes", "deck"]
                    .into_iter()
                    .flat_map(unknown)
                    .collect();
                assert!(cards.is_sorted(), "{cards:?}");
            }
        }
    });
    assert!(hidden_cards > 1000, "{hidden_cards}");
}

/// 準備で、手札にたねポケモンが残っている相手だけがベンチに出すかを聞かれる。聞かれたことは残らない。
#[test]
fn being_asked_about_the_bench_does_not_show_in_the_saved_data() {
    let mut answered = BTreeSet::new();
    let mut asked = 0;
    random_scenes(200..230, |state, _| {
        let benching = state
            .frames()
            .any(|frame| matches!(frame, Frame::Setup(SetupFrame::Bench { .. })));
        if benching && state.is_waiting() {
            asked += 1;
        }
        if state.turn().is_some_and(|turn| turn.number() == 1) && state.is_waiting() {
            let info = state.information_set(PlayerId::P0);
            answered.insert(state.decisions());
            let Ok(info) = info else { return };
            assert_eq!(info.base.decisions(), 0);
        }
    });
    assert!(asked > 0);
    // 対戦の側では、数が違っている。
    assert!(answered.len() > 1);
}

fn some_set() -> InformationSet {
    let mut found = None;
    random_scenes(3..4, |state, _| {
        let later = state.turn().is_some_and(|turn| turn.number() == 6);
        if found.is_none() && later {
            found = state.information_set(PlayerId::P0).ok();
        }
    });
    found.unwrap()
}

#[test]
fn another_format_or_version_is_refused() {
    let saved = save(&some_set());
    for (key, value) in [("format", json!(2)), ("version", json!("0.0.0"))] {
        let mut other = saved.clone();
        other[key] = value;
        let error = load(other).unwrap_err().to_string();
        assert!(error.contains("読めない"), "{error}");
    }
}

/// 本物の対戦を保存したものは、相手の手札などを含むので読まない。
#[test]
fn a_saved_game_is_not_a_saved_set() {
    let mut saved = None;
    random_scenes(3..4, |state, _| {
        saved.get_or_insert_with(|| serde_json::to_value(state).unwrap());
    });
    assert!(load(saved.unwrap()).is_err());
}

/// 壊れたものは、エラーになるか、対戦を続けられるものになる。
#[test]
fn broken_data_does_not_panic() {
    let saved = save(&some_set());
    let mut without_basics = saved.clone();
    for card in without_basics["state"]["cards"].as_array_mut().unwrap() {
        card["id"] = json!(20);
    }
    let error = load(without_basics).unwrap_err().to_string();
    assert!(
        error.contains(&BrokenBase::NoBasicPokemon.to_string()),
        "{error}"
    );
    let mut rng = ChaCha8Rng::seed_from_u64(9);
    let (mut read, mut refused) = (0, 0);
    for _ in 0..600 {
        let mut broken = saved.clone();
        for _ in 0..=below(&mut rng, 2) {
            crate::determinize::situation::tests::mutate(&mut broken, &mut rng);
        }
        let Ok(info) = load(broken) else {
            refused += 1;
            continue;
        };
        read += 1;
        let _ = info.observe();
        let _ = info.situation();
        let deck = vec![CardId(1); 60];
        let built: Result<GameState, DeterminizeError> =
            info.determinize(&deck, &mut GameRng::from_seed([1; 32]));
        drop(built);
    }
    assert!(read > 0 && refused > 100, "{read} {refused}");
}
