//! 受けている効果の期間と解除のテスト。根拠は上級ガイド p.8〜9、24〜26、33、50〜51、56、60、62〜63
//! と docs/design-effects.md 9 章。カードは架空のもの。

use super::*;
use crate::catalog::testing::{BASIC, ENERGY, OTHER_BASIC, STAGE1, sample};
use crate::catalog::{FieldFilter, PokemonAction, Position, Recipients, TriggerWhen, Whose};
use crate::damage::DamageCounters;
use crate::decision::{Choice, DecisionKind, StepResult};
use crate::effect::Effect;
use crate::ids::CardId;
use crate::zones::{Location, Zone};

const P0: PlayerId = PlayerId::P0;
const P1: PlayerId = PlayerId::P1;

/// テストの盤面のカード。
struct Board {
    state: GameState,
    /// プレイヤー 0 のバトルポケモン（にげるためのエネルギーは 0 個）。
    active: CardIdx,
    /// プレイヤー 0 のベンチポケモン。[`Board::stage1`] の進化元。
    bench: CardIdx,
    /// プレイヤー 0 の手札の 1 進化ポケモン。
    stage1: CardIdx,
    /// プレイヤー 0 の手札のエネルギー。
    energy: CardIdx,
    /// プレイヤー 1 のバトルポケモン。
    opponent: CardIdx,
}

fn loc(player: PlayerId, zone: Zone) -> Location {
    Location::new(player, zone)
}

/// プレイヤー 0 が先攻で、最初の番の行動を選ぶところ。
fn board() -> Board {
    // 末尾が山札の上。
    let mut deck0 = vec![BASIC; 6];
    deck0.extend([ENERGY, STAGE1, BASIC, OTHER_BASIC]);
    let deck1: Vec<CardId> = vec![BASIC; 8];
    let mut state = GameState::with_decks(sample(), [deck0, deck1], [0; 32]).unwrap();
    let active = state.move_deck_top(P0, loc(P0, Zone::Active)).unwrap();
    let bench = state.move_deck_top(P0, loc(P0, Zone::Bench)).unwrap();
    let stage1 = state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
    let energy = state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
    let opponent = state.move_deck_top(P1, loc(P1, Zone::Active)).unwrap();
    for player in PlayerId::ALL {
        state
            .move_deck_top(player, loc(player, Zone::Prizes))
            .unwrap();
    }
    state.start_first_turn(P0);
    wait_main(&mut state);
    Board {
        state,
        active,
        bench,
        stage1,
        energy,
        opponent,
    }
}

/// 番の中の行動を選ぶ判断まで進める。
fn wait_main(state: &mut GameState) {
    match state.step() {
        StepResult::Decision(pending) => assert_eq!(pending.kind(), DecisionKind::MainAction),
        other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
            panic!("判断待ちではない：{other:?}")
        }
    }
}

/// 番を終え、次の番の行動を選ぶところまで進める。
fn end_turn(state: &mut GameState) {
    state.apply(Choice::EndTurn).unwrap();
    wait_main(state);
}

/// `pokemon` が受けている試験用の効果の番号。今の番の `phase` に働くものだけ。
fn working(state: &GameState, pokemon: CardIdx, phase: Phase) -> Vec<u8> {
    // 場を離れたポケモンは、番号が無い。
    let pokemon = state.pokemon_id(pokemon).into_iter();
    pokemon
        .flat_map(|pokemon| state.effects_on(pokemon, phase))
        .filter_map(|(kind, _)| match kind {
            AppliedKind::Test(n) => Some(*n),
            AppliedKind::Continuous(_) | AppliedKind::Listener(_) | AppliedKind::Ability(_) => None,
        })
        .collect()
}

/// 記録に残っている効果の数。
fn recorded(state: &GameState) -> usize {
    state.effects().holders().count()
}

/// 番の中とポケモンチェックで働くかを、番ごとに並べたもの。
type Pattern = [(bool, bool); 4];

/// `duration` の効果を、プレイヤー 0 の最初の番（1 番目）に相手のバトルポケモンにかけ、
/// 4 番目の番まで、働くかと、記録に残っているかを確かめる。
fn check_duration(duration: Duration, pattern: Pattern, last_turn: Option<u32>) {
    let Board {
        mut state,
        active,
        opponent,
        ..
    } = board();
    state
        .apply_owners_effect(
            opponent,
            AppliedKind::Test(1),
            duration,
            Origin::Attack(active),
        )
        .unwrap();
    for (turn, &(in_turn, in_checkup)) in (1..).zip(&pattern) {
        assert_eq!(state.turn().unwrap().number(), turn);
        let expected = |works: bool| if works { vec![1] } else { vec![] };
        assert_eq!(
            working(&state, opponent, Phase::Turn),
            expected(in_turn),
            "{duration:?} の {turn} 番目の番の中"
        );
        assert_eq!(
            working(&state, opponent, Phase::Checkup),
            expected(in_checkup),
            "{duration:?} の {turn} 番目の番の後のポケモンチェック"
        );
        end_turn(&mut state);
        let kept = last_turn.is_none_or(|last| turn < last);
        assert_eq!(
            recorded(&state),
            usize::from(kept),
            "{duration:?} の {turn} 番目の番の終わり"
        );
        assert_eq!(state.check_invariants(), Ok(()));
    }
}

const NO: (bool, bool) = (false, false);
const TURN_ONLY: (bool, bool) = (true, false);
const BOTH: (bool, bool) = (true, true);

#[test]
fn this_turn_ends_with_the_turn_before_the_checkup() {
    // 番の終わりはポケモンチェックに含まれない（p.62）。
    check_duration(Duration::ThisTurn, [TURN_ONLY, NO, NO, NO], Some(1));
}

#[test]
fn opponents_next_turn_works_only_in_that_turn() {
    // 「次の相手の番」はポケモンチェックを含まない（p.51）。
    check_duration(
        Duration::OpponentsNextTurn,
        [NO, TURN_ONLY, NO, NO],
        Some(2),
    );
}

#[test]
fn own_next_turn_works_only_in_that_turn() {
    // 「次の自分の番」もポケモンチェックを含まない（p.51）。
    check_duration(Duration::OwnNextTurn, [NO, NO, TURN_ONLY, NO], Some(3));
}

#[test]
fn until_end_of_opponents_next_turn_includes_the_checkup_before_it() {
    // 「次の相手の番の終わりまで」は、その前のポケモンチェックでも働く（p.63）。
    check_duration(
        Duration::UntilEndOfOpponentsNextTurn,
        [BOTH, TURN_ONLY, NO, NO],
        Some(2),
    );
}

#[test]
fn until_end_of_own_next_turn_includes_the_checkups_before_it() {
    // 「次の自分の番の終わりまで」は、それまでのポケモンチェックでも働く（p.62）。
    check_duration(
        Duration::UntilEndOfOwnNextTurn,
        [BOTH, BOTH, TURN_ONLY, NO],
        Some(3),
    );
}

#[test]
fn while_in_play_does_not_end_with_turns() {
    check_duration(Duration::WhileInPlay, [BOTH; 4], None);
}

#[test]
fn own_and_opponent_are_seen_from_the_user_of_the_effect() {
    // 相手の番（2 番目）に、プレイヤー 0 の特性が効果を使う。自分の次の番は 3 番目、
    // 相手の次の番は 4 番目。
    let Board {
        mut state, active, ..
    } = board();
    end_turn(&mut state);
    for (n, duration) in [(1, Duration::OwnNextTurn), (2, Duration::OpponentsNextTurn)] {
        state
            .apply_owners_effect(
                active,
                AppliedKind::Test(n),
                duration,
                Origin::Ability(active),
            )
            .unwrap();
    }
    assert_eq!(working(&state, active, Phase::Turn), Vec::<u8>::new());
    end_turn(&mut state);
    assert_eq!(working(&state, active, Phase::Turn), [1]);
    end_turn(&mut state);
    assert_eq!(working(&state, active, Phase::Turn), [2]);
    end_turn(&mut state);
    assert_eq!(recorded(&state), 0);
}

/// 4 つの場のポケモンすべてに、試験用のワザの効果を 1 つずつかける。番号は
/// プレイヤー 0 のバトルポケモン 1、ベンチ 2、プレイヤー 1 のバトルポケモン 3。
fn affect_all(board: &mut Board) {
    let origin = Origin::Attack(board.active);
    for (n, pokemon) in [(1, board.active), (2, board.bench), (3, board.opponent)] {
        board
            .state
            .apply_owners_effect(pokemon, AppliedKind::Test(n), Duration::WhileInPlay, origin)
            .unwrap();
    }
}

fn id_of(state: &GameState, pokemon: CardIdx) -> PokemonId {
    state.pokemon_id(pokemon).unwrap()
}

#[test]
fn retreating_clears_the_attack_effects_of_the_pokemon_going_to_the_bench() {
    // にげてベンチにもどったポケモンは、受けていたワザの効果がなくなる。付いているカードと
    // ダメカンは残る（p.7〜8、遊びかた）。
    let mut board = board();
    affect_all(&mut board);
    let Board {
        mut state,
        active,
        bench,
        energy,
        opponent,
        ..
    } = board;
    state
        .attach_energy(energy, loc(P0, Zone::Hand), active)
        .unwrap();
    state
        .place_damage_counters(active, DamageCounters(2), None)
        .unwrap();
    let id = id_of(&state, active);

    state.apply(Choice::Retreat).unwrap();
    let StepResult::Decision(pending) = state.step() else {
        panic!("新しいバトルポケモンを選ぶ判断になる");
    };
    assert_eq!(pending.choices(), [Choice::Card(bench)]);
    state.apply(Choice::Card(bench)).unwrap();

    let retreated = state.zones(P0).bench()[0].clone();
    assert_eq!(retreated.card(), active);
    assert_eq!(retreated.id(), id);
    assert_eq!(retreated.energies(), [energy]);
    assert_eq!(retreated.damage_counters(), DamageCounters(2));
    assert_eq!(working(&state, active, Phase::Turn), Vec::<u8>::new());
    // ベンチから出たポケモンと、相手のポケモンの効果は残る。
    assert_eq!(working(&state, bench, Phase::Turn), [2]);
    assert_eq!(working(&state, opponent, Phase::Turn), [3]);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn switching_clears_the_attack_effects_of_the_pokemon_going_to_the_bench() {
    // 効果による入れ替えでも、ベンチにもどったポケモンのワザの効果はなくなる（p.25〜26）。
    let mut board = board();
    affect_all(&mut board);
    let Board {
        mut state,
        active,
        bench,
        opponent,
        ..
    } = board;
    let ids = (id_of(&state, active), id_of(&state, bench));
    state.switch_active(P0, bench).unwrap();
    assert_eq!((id_of(&state, active), id_of(&state, bench)), ids);
    assert_eq!(working(&state, active, Phase::Turn), Vec::<u8>::new());
    assert_eq!(working(&state, bench, Phase::Turn), [2]);
    assert_eq!(working(&state, opponent, Phase::Turn), [3]);

    // バトル場からベンチへ動かしても同じ。ベンチからバトル場に出たポケモンの効果は残る。
    state
        .move_card(bench, loc(P0, Zone::Active), loc(P0, Zone::Bench))
        .unwrap();
    state
        .move_card(active, loc(P0, Zone::Bench), loc(P0, Zone::Active))
        .unwrap();
    assert_eq!(working(&state, bench, Phase::Turn), Vec::<u8>::new());
    assert_eq!(recorded(&state), 1);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn evolving_keeps_the_pokemon_but_clears_its_effects() {
    // 進化しても同じポケモンとして扱うが、受けていた効果はなくなる。付いているカードと
    // ダメカンは残る（p.9、33、50）。ベンチのポケモンも同じ（遊びかた）。
    let mut board = board();
    affect_all(&mut board);
    let Board {
        mut state,
        active,
        bench,
        stage1,
        energy,
        opponent,
    } = board;
    state
        .attach_energy(energy, loc(P0, Zone::Hand), bench)
        .unwrap();
    state
        .place_damage_counters(bench, DamageCounters(1), None)
        .unwrap();
    let id = id_of(&state, bench);

    state.evolve(stage1, loc(P0, Zone::Hand), bench).unwrap();

    let evolved = &state.zones(P0).bench()[0];
    assert_eq!(evolved.card(), stage1);
    assert_eq!(evolved.id(), id);
    assert_eq!(evolved.energies(), [energy]);
    assert_eq!(evolved.damage_counters(), DamageCounters(1));
    assert_eq!(working(&state, stage1, Phase::Turn), Vec::<u8>::new());
    assert_eq!(working(&state, active, Phase::Turn), [1]);
    assert_eq!(working(&state, opponent, Phase::Turn), [3]);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn leaving_play_clears_effects_and_coming_back_is_another_pokemon() {
    // 場を離れたポケモンは、受けていた効果がすべてなくなる（p.24）。場にもどると、
    // 別のポケモンとして扱う（p.56、60）。
    let mut board = board();
    affect_all(&mut board);
    let Board {
        mut state,
        active,
        bench,
        opponent,
        ..
    } = board;
    let old = id_of(&state, bench);
    state
        .move_card(bench, loc(P0, Zone::Bench), loc(P0, Zone::Hand))
        .unwrap();
    assert_eq!(recorded(&state), 2);
    state
        .move_card(bench, loc(P0, Zone::Hand), loc(P0, Zone::Bench))
        .unwrap();
    let new = id_of(&state, bench);
    assert_ne!(new, old);
    assert_eq!(working(&state, bench, Phase::Turn), Vec::<u8>::new());

    // きぜつなどでトラッシュしても同じ。
    state
        .move_card(opponent, loc(P1, Zone::Active), loc(P1, Zone::Discard))
        .unwrap();
    assert_eq!(working(&state, active, Phase::Turn), [1]);
    assert_eq!(recorded(&state), 1);
    // 山札から直接場に出したポケモンにも、新しい番号を振る。
    let drawn = state.move_deck_top(P1, loc(P1, Zone::Active)).unwrap();
    assert!(id_of(&state, drawn) > new);
}

#[test]
fn applying_needs_a_turn_a_known_origin_and_a_pokemon_in_play() {
    let Board {
        mut state,
        active,
        stage1,
        ..
    } = board();
    let before = state.clone();
    let apply = |state: &mut GameState, pokemon, origin| {
        state.apply_owners_effect(pokemon, AppliedKind::Test(1), Duration::ThisTurn, origin)
    };
    assert_eq!(
        apply(&mut state, stage1, Origin::Attack(active)),
        Err(ZoneError::NotInPlay(stage1))
    );
    assert_eq!(
        apply(&mut state, active, Origin::Tool(CardIdx(999))),
        Err(ZoneError::UnknownCard(CardIdx(999)))
    );
    assert_eq!(state, before);

    let mut setup = GameState::with_decks(sample(), [vec![BASIC], vec![BASIC]], [0; 32]).unwrap();
    let pokemon = setup.move_deck_top(P0, loc(P0, Zone::Active)).unwrap();
    assert_eq!(
        apply(&mut setup, pokemon, Origin::Ability(pokemon)),
        Err(ZoneError::NoTurn)
    );
}

#[test]
fn effects_are_saved_and_restored() {
    let mut board = board();
    affect_all(&mut board);
    let state = board.state;
    let json = serde_json::to_string(&state).unwrap();
    let restored =
        GameState::restore(&mut serde_json::Deserializer::from_str(&json), sample()).unwrap();
    assert_eq!(restored, state);
}

/// 使った人を記録する前の保存データでは、出どころのカードの持ち主を使った人とする。
#[test]
fn effects_saved_without_a_user_belong_to_the_card_owner() {
    let Board {
        mut state, active, ..
    } = board();
    let trigger = Trigger {
        when: TriggerWhen::Damaged,
        effect: Effect::seq([]),
    };
    let listener = AppliedKind::Listener(Box::new(trigger));
    let origin = Origin::Ability(active);
    state
        .apply_owners_effect(active, listener, Duration::ThisTurn, origin)
        .unwrap();
    let user = |state: &GameState| {
        let mut listeners = state.listeners_on(state.pokemon_id(active).unwrap(), Phase::Turn);
        listeners.next().map(|(_, _, user)| user)
    };
    assert_eq!(user(&state), Some(PlayerId::P0));
    let mut value = serde_json::to_value(&state).unwrap();
    value["effects"][0]
        .as_object_mut()
        .unwrap()
        .remove("user")
        .unwrap();
    let restored = GameState::restore(value, sample()).unwrap();
    assert_eq!(user(&restored), Some(PlayerId::P0));
}

/// 保存した値を書き換えて復元したときの、不変条件の違反。
fn violations_after(edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut board = board();
    affect_all(&mut board);
    let mut value = serde_json::to_value(&board.state).unwrap();
    edit(&mut value);
    GameState::restore(value, sample()).unwrap_err().to_string()
}

#[test]
fn broken_pokemon_ids_and_effects_are_detected() {
    // 2 匹が同じ番号を持つ。
    let error = violations_after(|value| {
        value["players"][0]["bench"][0]["id"] = value["players"][0]["active"]["id"].clone();
    });
    assert!(error.contains("DuplicatedPokemonId"), "{error}");

    // まだ振っていない番号を持つ。振り直すと重なる。
    let error = violations_after(|value| {
        value["next_pokemon_id"] = serde_json::json!(0);
    });
    assert!(error.contains("UnissuedPokemonId"), "{error}");

    // 場にいないポケモンの効果が残っている。
    let error = violations_after(|value| {
        value["effects"][0]["pokemon"] = serde_json::json!(999);
    });
    assert!(error.contains("EffectNotInPlay"), "{error}");

    // 期限の切れた効果が残っている。
    let error = violations_after(|value| {
        value["effects"][0]["span"] = serde_json::json!({ "During": 1 });
        value["turn"]["number"] = serde_json::json!(2);
    });
    assert!(error.contains("ExpiredEffect"), "{error}");
}

/// プレイヤーが受けている効果の、受けなかったポケモンの番号も確かめる。場を離れたポケモンの番号は残る。
#[test]
fn pokemon_not_reached_by_a_player_effect_must_have_an_issued_id() {
    let Board { state, active, .. } = board();
    let mut value = serde_json::to_value(&state).unwrap();
    let gone = value["next_pokemon_id"].as_u64().unwrap();
    value["next_pokemon_id"] = serde_json::json!(gone + 1);
    let mut state = GameState::restore(value, sample()).unwrap();
    let field = FieldFilter::new(Whose::Own, Position::Any);
    let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
    let effect = Passive::new(Recipients::Field(field), cannot);
    let (duration, origin) = (Duration::OpponentsNextTurn, Origin::Attack(active));
    let except = Exempt {
        all: vec![PokemonId(u32::try_from(gone).unwrap())],
        sheltered: Vec::new(),
        by_gx_attack: false,
    };
    state
        .apply_player_effect(P1, effect, duration, origin, P0, except)
        .unwrap();
    let mut value = serde_json::to_value(&state).unwrap();
    assert_eq!(GameState::restore(value.clone(), sample()).unwrap(), state);
    value["next_pokemon_id"] = serde_json::json!(gone);
    let error = GameState::restore(value, sample()).unwrap_err().to_string();
    assert!(error.contains("UnissuedPokemonId"), "{error}");
}

#[test]
fn running_out_of_pokemon_ids_is_an_error_that_changes_nothing() {
    let Board { state, stage1, .. } = board();
    let mut value = serde_json::to_value(&state).unwrap();
    value["next_pokemon_id"] = serde_json::json!(u32::MAX);
    let mut state = GameState::restore(value, sample()).unwrap();
    let before = state.clone();
    // 手札の 1 進化ポケモンを場に出す操作は、ルールでは無いが、番号を振る経路を確かめるために使う。
    assert_eq!(
        state.move_card(stage1, loc(P0, Zone::Hand), loc(P0, Zone::Bench)),
        Err(ZoneError::TooManyPokemon)
    );
    assert_eq!(
        state.move_deck_top(P0, loc(P0, Zone::Bench)),
        Err(ZoneError::TooManyPokemon)
    );
    assert_eq!(state, before);
}

#[test]
fn a_next_turn_beyond_the_last_turn_never_comes() {
    // 番の数の上限の 1 つ前の番で使った「次の自分の番」は、上限を超えるので来ない。
    // 直後の相手の番（上限の番）に働かせてはいけない。
    let Board {
        state,
        active,
        opponent,
        ..
    } = board();
    let mut value = serde_json::to_value(&state).unwrap();
    value["turn"]["number"] = serde_json::json!(u32::MAX - 1);
    let mut state = GameState::restore(value, sample()).unwrap();
    let user = state.turn().unwrap().player();
    let (own, other) = if user == P0 {
        (active, opponent)
    } else {
        (opponent, active)
    };
    let durations = [
        (1, Duration::OwnNextTurn),
        (2, Duration::UntilEndOfOwnNextTurn),
        (3, Duration::OpponentsNextTurn),
    ];
    for (n, duration) in durations {
        state
            .apply_owners_effect(other, AppliedKind::Test(n), duration, Origin::Attack(own))
            .unwrap();
    }
    assert_eq!(recorded(&state), 2);
    // 「次の自分の番の終わりまで」は、来ない番の終わりまでなので、対戦の終わりまで働く。
    assert_eq!(working(&state, other, Phase::Checkup), [2]);
    end_turn(&mut state);
    assert_eq!(state.turn().unwrap().number(), u32::MAX);
    assert_eq!(working(&state, other, Phase::Turn), [2, 3]);
}

#[test]
fn clearing_effects_is_reported_only_for_pokemon_that_had_effects() {
    // 解除したときは出来事を出す。期限が切れて消えたときと、受けていた効果が無いときは出さない。
    let mut board = board();
    affect_all(&mut board);
    let Board {
        mut state,
        active,
        bench,
        stage1,
        ..
    } = board;
    let cleared = |state: &mut GameState| -> Vec<(PokemonId, CardIdx)> {
        state
            .take_events()
            .events()
            .filter_map(|event| {
                if let crate::event::Event::EffectsCleared { pokemon } = event {
                    Some((pokemon.id(), pokemon.card().idx()))
                } else {
                    None
                }
            })
            .collect()
    };
    state.take_events();
    let (active_id, bench_id) = (id_of(&state, active), id_of(&state, bench));
    state.switch_active(P0, bench).unwrap();
    assert_eq!(cleared(&mut state), [(active_id, active)]);
    // もう効果が無いので、もう一度ベンチにもどっても出さない。
    state.switch_active(P0, active).unwrap();
    assert_eq!(cleared(&mut state), [(bench_id, bench)]);
    state.switch_active(P0, bench).unwrap();
    assert_eq!(cleared(&mut state), []);
    // 進化しても、受けていた効果が無ければ出さない。
    state.evolve(stage1, loc(P0, Zone::Hand), bench).unwrap();
    assert_eq!(cleared(&mut state), []);
}

/// ベンチにもどっても、トレーナーズや特性などの効果は残り、ワザの効果だけがなくなる（公式 Q&A のアセロラの
/// いたずら、クエスパトラ「みきわめ」、ゾロアークex「スラッシュダウン」）。進化すると、どれもなくなる（公式 Q&A の
/// ルカリオ「みきわめ」）。
#[test]
fn only_effects_of_attacks_end_on_the_bench() {
    let start = || {
        let Board {
            mut state,
            active,
            bench,
            stage1,
            energy,
            ..
        } = board();
        for pokemon in [active, bench] {
            for (n, origin) in [
                Origin::Attack(active),
                Origin::Ability(active),
                Origin::Trainer(energy),
                Origin::Tool(energy),
                Origin::Energy(energy),
            ]
            .into_iter()
            .enumerate()
            {
                let kind = AppliedKind::Test(u8::try_from(n).unwrap());
                state
                    .apply_owners_effect(pokemon, kind, Duration::WhileInPlay, origin)
                    .unwrap();
            }
        }
        (state, active, bench, stage1)
    };
    let (mut retreat, active, bench, _) = start();
    retreat.apply(Choice::Retreat).unwrap();
    retreat.step();
    retreat.apply(Choice::Card(bench)).unwrap();
    let (mut switch, ..) = start();
    switch.switch_active(P0, bench).unwrap();
    let (mut moved, ..) = start();
    moved
        .move_card(active, loc(P0, Zone::Active), loc(P0, Zone::Bench))
        .unwrap();
    for state in [retreat, switch, moved] {
        assert_eq!(working(&state, active, Phase::Turn), [1, 2, 3, 4]);
        assert_eq!(working(&state, bench, Phase::Turn), [0, 1, 2, 3, 4]);
    }

    let (mut evolved, _, bench, stage1) = start();
    evolved.evolve(stage1, loc(P0, Zone::Hand), bench).unwrap();
    assert!(working(&evolved, stage1, Phase::Turn).is_empty());
    let (mut left, active, ..) = start();
    left.move_card(active, loc(P0, Zone::Active), loc(P0, Zone::Hand))
        .unwrap();
    assert_eq!(recorded(&left), 5);
}
