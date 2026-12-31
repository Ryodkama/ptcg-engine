use std::num::{NonZeroU8, NonZeroU32};
use std::sync::Arc;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use serde_json::{Value, json};

use super::*;
use crate::applied::EffectPeriod;
use crate::catalog::{
    CardCatalog, ContinuousEffect, EnergyType, FieldFilter, Passive, PassiveCondition,
    PokemonAction, Position, Recipients, Trigger, TriggerWhen, Whose,
};
use crate::condition::SpecialCondition;
use crate::decision::{Choice, DecisionKind, Outcome, StepResult};
use crate::determinize::saved::tests::{advance, below, deck_of, random_scenes};
use crate::determinize::{
    AssumedZone, Assumption, Contents, DeterminizeError, InformationSet, ZoneProblem, of,
};
use crate::effect::{Cond, Effect, Expr, Flips, PlayerSpec, Target, Var, holds_now};
use crate::ids::CardIdx;
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::random_battle::{HALVES, HIDER, STADIUM, WIDE, catalog};
use crate::testing::{OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::turn::TurnInfo;

/// JSON の値のどこか 1 か所を、無作為に書き換える。
pub(in crate::determinize) fn mutate(value: &mut Value, rng: &mut ChaCha8Rng) {
    let last = below(rng, 6) == 0;
    match value {
        Value::Array(items) if !items.is_empty() => {
            let at = below(rng, items.len());
            if !last {
                return mutate(&mut items[at], rng);
            }
            match below(rng, 3) {
                0 => drop(items.remove(at)),
                1 => items.push(items[at].clone()),
                _ => items.swap(0, at),
            }
        }
        Value::Object(fields) if !fields.is_empty() => {
            let at = below(rng, fields.len());
            let (_, field) = fields.iter_mut().nth(at).unwrap();
            if last {
                *field = Value::Null;
            } else {
                mutate(field, rng);
            }
        }
        Value::Bool(value) => *value = !*value,
        Value::Null | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
            let numbers = [
                0,
                1,
                2,
                3,
                5,
                12,
                20,
                21,
                41,
                60,
                255,
                256,
                70_000,
                u32::MAX,
            ];
            *value = match below(rng, 8) {
                0 => json!("P0"),
                1 => json!("P1"),
                at => json!(numbers[(at * 7 + below(rng, 14)) % numbers.len()]),
            };
        }
    }
}

/// [`Situation::build`] がカードを置く順の、`info` の番号。組み立てたものが、番号まで同じになる。
fn numbers(info: &InformationSet) -> Vec<CardIdx> {
    let mut numbers = Vec::new();
    for player in [info.me, info.me.opponent()] {
        let zones = info.base.zones(player);
        for pokemon in zones.field() {
            numbers.push(pokemon.card());
            numbers.extend(pokemon.evolved_from());
            numbers.extend(pokemon.united_with());
            numbers.extend(pokemon.energies());
            numbers.extend(pokemon.tools());
        }
        numbers.extend(zones.discard());
        numbers.extend(zones.lost_zone());
        numbers.extend(zones.cards(Zone::Stadium));
        if player == info.me {
            numbers.extend(zones.hand());
        } else {
            numbers.extend(info.known_hand(player));
        }
        numbers.extend(info.placed_prizes(player).iter().map(|&(_, card)| card));
        numbers.extend(info.known_prizes(player));
        let deck = info.deck_layout(player);
        numbers.extend(deck.places.iter().map(|&(_, card)| card));
        numbers.extend(deck.groups.iter().flat_map(|(_, cards)| cards));
        numbers.extend(deck.unplaced);
        let hidden = of(&info.hidden, player);
        if player == info.me {
            numbers.extend(info.by_id(hidden.cards.clone()));
        } else {
            numbers.extend(info.unlocated());
            numbers.extend(&hidden.unidentified);
        }
    }
    numbers
}

fn rebuild(info: &InformationSet, situation: &Situation) -> InformationSet {
    situation
        .build(catalog(), &mut numbers(info).into_iter())
        .unwrap()
}

/// 無作為な対戦の、番の中の行動を選ぶ場面。
fn main_scenes(
    seeds: std::ops::Range<u64>,
    every: usize,
    mut visit: impl FnMut(&GameState, InformationSet, &mut ChaCha8Rng),
) {
    random_scenes(seeds, |state, rng| {
        for me in PlayerId::ALL {
            let is_main = state.stack().is_waiting_for_main_action();
            if is_main && below(rng, every) == 0 {
                visit(state, state.information_set(me).unwrap(), rng);
            }
        }
    });
}

/// 書き出して JSON にし、外から組み立てたものは、対戦から作ったものと、見えるもの、選べる行動、見えない
/// カードの範囲が同じ。
#[test]
fn a_set_built_from_outside_equals_the_one_made_in_the_game() {
    let mut compared = 0;
    let mut seen = [false; 11];
    main_scenes(0..24, 3, |state, info, _| {
        let situation = info.situation().unwrap();
        for side in [&situation.own.public, &situation.opponent.public] {
            seen[0] |= side.trims_first == Some(true);
            seen[4] |= !side.prizes_taken.is_empty();
            seen[5] |= side.stadium == Some(HALVES[0]);
            for pokemon in side.field() {
                seen[1] |= pokemon.devolved;
                seen[2] |= pokemon.attack_damage_taken.0 > 0;
                seen[10] |= pokemon.damaged_in_active;
                seen[6] |= pokemon.moved_from_bench_last_turn;
                seen[7] |= pokemon.retreated;
                seen[8] |= pokemon
                    .effects
                    .iter()
                    .any(|effect| effect.while_user_active);
            }
            seen[9] |= side.used_abilities.iter().any(|used| used.card == HIDER);
            for attack in side.knock_outs.iter().filter_map(|record| record.attack) {
                seen[3] |= attack.user_card.is_some();
            }
        }
        let written = serde_json::to_string(&situation).unwrap();
        let read: Situation = serde_json::from_str(&written).unwrap();
        assert_eq!(read, situation);
        let built = rebuild(&info, &read);
        assert_eq!(built.observe(), state.observe(info.me));
        assert_eq!(built.hidden, info.hidden);
        assert_eq!(built.seen, info.seen);
        assert_eq!(built.hand_rule, info.hand_rule);
        assert_eq!(built.situation().unwrap(), situation);
        // 番号を渡さずに組み立てても、番号のほかは同じ。
        let plain = read.information_set(catalog()).unwrap();
        assert_eq!(plain.situation().unwrap(), situation);
        compared += 1;
    });
    assert!(compared > 100, "{compared}");
    assert_eq!(seen, [true; 11]);
}

/// 受けたワザのダメージは、自分の番なら前の番、相手の番なら今の番のものとして組み立てる。
#[test]
fn attack_damage_belongs_to_the_last_opponents_turn() {
    let taken = DamageCounters(7);
    let mut situation = small_situation();
    situation.own.public.active.attack_damage_taken = taken;
    situation.opponent.public.active.attack_damage_taken = taken;
    situation.own.public.active.damaged_in_active = true;
    let info = situation.information_set(catalog()).unwrap();
    let history = info.base.history();
    let turn = info.base.turn().unwrap();
    for player in PlayerId::ALL {
        let pokemon = info.base.zones(player).active().unwrap().id();
        let found = history.attack_damage_taken(Some(turn), player, pokemon);
        assert_eq!(found, taken);
        let in_active = history.damaged_in_active(Some(turn), player, pokemon);
        assert_eq!(in_active, player == ME);
        // 次の番には、相手の番に受けたものだけが残る。
        let next = TurnInfo::in_progress(NonZeroU32::new(4).unwrap(), ME, &[], None);
        let kept = history.attack_damage_taken(Some(next), player, pokemon);
        let expected = if player == ME {
            DamageCounters::default()
        } else {
            taken
        };
        assert_eq!(kept, expected);
    }
}

/// とったサイドは、とった番のものとして組み立てる。今の番より後の番は断る。
#[test]
fn prizes_belong_to_the_turn_they_were_taken_in() {
    let mut situation = small_situation();
    let taken = |turn, count| PrizesTakenSituation { turn, count };
    situation.opponent.public.prizes_taken = vec![taken(2, 2)];
    situation.own.public.prizes_taken = vec![taken(3, 1)];
    let info = situation.information_set(catalog()).unwrap();
    let history = info.base.history();
    let turn = info.base.turn();
    assert_eq!(history.prizes_taken_last_turn(turn, THEM), 2);
    assert_eq!(history.prizes_taken_last_turn(turn, ME), 0);
    let next = TurnInfo::in_progress(NonZeroU32::new(4).unwrap(), ME, &[], None);
    assert_eq!(history.prizes_taken_last_turn(Some(next), ME), 1);
    let written = info.situation().unwrap();
    assert_eq!(written.own.public.prizes_taken, [taken(3, 1)]);
    assert_eq!(written.opponent.public.prizes_taken, [taken(2, 2)]);
    situation.own.public.prizes_taken = vec![taken(4, 1)];
    assert_eq!(
        situation.information_set(catalog()).unwrap_err(),
        SituationError::Turn(4)
    );
}

/// プレイヤーが受けている効果を受けないポケモンを、番号で組み立てる。
#[test]
fn a_pokemon_not_reached_by_an_effect_on_the_player_is_kept() {
    let field = FieldFilter::new(Whose::Own, Position::Any);
    let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
    let effect = |except| PlayerEffectSituation {
        effect: Passive::new(Recipients::Field(field), cannot),
        period: EffectPeriod::DuringTurn(3),
        source: SourceCard::Attack(SeenCard {
            owner: THEM,
            id: BASIC,
            pokemon: Some(0),
        }),
        except,
        sheltered: Vec::new(),
        by_gx_attack: false,
        while_user_active: false,
    };
    let mut situation = small_situation();
    let public = &mut situation.own.public;
    public.bench = vec![PokemonSituation::new(BASIC)];
    situation.own.deck.count = 49;
    for (except, may) in [(vec![1], [false, true]), (vec![], [false; 2])] {
        situation.own.public.effects = vec![effect(except.clone())];
        let info = situation.information_set(catalog()).unwrap();
        let derived = info.base.derived();
        let field = info.base.zones(ME).field();
        let attacks = field.map(|pokemon| {
            let values = derived.pokemon(pokemon.card()).unwrap();
            values.may(PokemonAction::Attack, true)
        });
        assert_eq!(attacks.collect::<Vec<_>>(), may);
        let written = info.situation().unwrap();
        assert_eq!(written.own.public.effects, [effect(except)]);
        let seen = info.observe();
        let seen = seen.player(ME).effects()[0].except().len();
        assert_eq!(seen, usize::from(may[1]));
    }
    // 守られているだけのポケモンも、番号のまま残る。
    let sheltered = PlayerEffectSituation {
        sheltered: vec![1],
        by_gx_attack: false,
        ..effect(vec![0, 1])
    };
    situation.own.public.effects = vec![sheltered.clone()];
    let info = situation.information_set(catalog()).unwrap();
    assert_eq!(info.situation().unwrap().own.public.effects, [sheltered]);
    let seen = info.observe();
    let seen = &seen.player(ME).effects()[0];
    assert_eq!((seen.except().len(), seen.sheltered().len()), (2, 1));
    // 同じポケモンを何度書いても、1 匹として扱う。
    situation.own.public.effects = vec![effect(vec![1, 0, 1, 1])];
    let info = situation.information_set(catalog()).unwrap();
    let written = info.situation().unwrap();
    assert_eq!(written.own.public.effects, [effect(vec![1, 0])]);
    situation.own.public.effects = vec![effect(vec![2])];
    assert_eq!(
        situation.information_set(catalog()).unwrap_err(),
        SituationError::NoSuchPokemon {
            player: ME,
            pokemon: 2
        }
    );
}

/// 使ったポケモンがバトル場にいるかぎり働く効果は、そのポケモンとつながったまま組み立てられる。
#[test]
fn an_effect_on_the_player_can_depend_on_the_active_user() {
    let effect = |pokemon| PlayerEffectSituation {
        effect: Passive::new(
            Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
            ContinuousEffect::Cannot(PokemonAction::Attack),
        ),
        period: EffectPeriod::DuringTurn(3),
        source: SourceCard::Attack(SeenCard {
            owner: THEM,
            id: BASIC,
            pokemon,
        }),
        except: Vec::new(),
        sheltered: Vec::new(),
        by_gx_attack: false,
        while_user_active: true,
    };
    let mut situation = small_situation();
    situation.own.public.effects = vec![effect(Some(0))];
    let mut info = situation.information_set(catalog()).unwrap();
    let written = info.situation().unwrap();
    assert_eq!(written.own.public.effects, [effect(Some(0))]);
    let user = info.base.zones(THEM).active().unwrap().id();
    info.base.player_effects_mut().left_active(user);
    assert!(info.observe().player(ME).effects().is_empty());
    // 退化して出どころのカードが場をはなれても、使ったポケモンはバトル場にいる。
    situation.own.public.effects = vec![effect(None)];
    let mut info = situation.information_set(catalog()).unwrap();
    let written = info.situation().unwrap();
    let written = &written.own.public.effects[0];
    assert!(written.while_user_active);
    let user = info.base.zones(THEM).active().unwrap().id();
    info.base.player_effects_mut().left_active(user);
    assert!(info.observe().player(ME).effects().is_empty());
    // トレーナーズの効果に、使ったポケモンはいない。
    let mut by_trainer = effect(None);
    by_trainer.source = SourceCard::Trainer(SeenCard {
        owner: THEM,
        id: ITEM,
        pokemon: None,
    });
    situation.own.public.effects = vec![by_trainer];
    let error = situation.information_set(catalog()).unwrap_err();
    assert!(matches!(error, SituationError::NoSuchPokemon { .. }));
}

/// 番の終わりに働くことにした効果は、書いたとおりに組み立てられ、公開の情報として見える。
#[test]
fn an_effect_waiting_for_the_end_of_the_turn_is_kept() {
    let listener = PlayerListenerSituation {
        trigger: Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect: Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(1),
            },
        },
        period: EffectPeriod::DuringTurn(3),
        source: SourceCard::Trainer(SeenCard {
            owner: THEM,
            id: ITEM,
            pokemon: None,
        }),
    };
    let mut situation = small_situation();
    situation.opponent.public.listeners = vec![listener.clone()];
    let info = situation.information_set(catalog()).unwrap();
    let written = info.situation().unwrap();
    assert_eq!(written.opponent.public.listeners, [listener]);
    let seen = info.observe();
    assert_eq!(seen.player(THEM).listeners().len(), 1);
    assert!(seen.player(ME).listeners().is_empty());
}

/// おたがいのベンチが 6 匹で、`WIDE` を相手が出している。自分の手札に、別のスタジアムがある。
fn wide_benches() -> Situation {
    let mut situation = small_situation();
    let bench = vec![PokemonSituation::new(BASIC); 6];
    let own = &mut situation.own;
    own.deck_list = vec![BASIC; 8];
    own.deck_list.push(STADIUM);
    own.deck_list.resize(60, ENERGY);
    own.hand[0].id = STADIUM;
    own.deck.count = 44;
    own.public.bench = bench.clone();
    let theirs = &mut situation.opponent;
    theirs.deck.count = 41;
    theirs.public.bench = bench;
    theirs.public.stadium = Some(WIDE);
    situation
}

/// 2 枚を組み合わせたスタジアムは、どちらか 1 枚を書けば 2 枚とも場にあり、デッキの枚数にも 2 枚と数える。
#[test]
fn a_paired_stadium_is_written_as_one_card() {
    for half in HALVES {
        let mut situation = wide_benches();
        let field = vec![PokemonSituation::new(BASIC); 4];
        situation.own.public.bench = field.clone();
        situation.own.deck.count = 46;
        situation.opponent.public.bench = field;
        situation.opponent.public.stadium = Some(half);
        // `WIDE` のときより、ベンチの 2 匹が減って、スタジアムのカードが 1 枚増える。
        situation.opponent.deck.count = 42;
        let info = situation.information_set(catalog()).unwrap();
        let seen = info.observe();
        let theirs = seen.player(THEM);
        assert_eq!(theirs.stadium().unwrap().id(), HALVES[0]);
        assert_eq!(theirs.stadium_partner().unwrap().id(), HALVES[1]);
        let written = info.situation().unwrap();
        assert_eq!(written.opponent.public.stadium, Some(HALVES[0]));

        let mut deck = vec![BASIC; 5];
        deck.extend(HALVES);
        deck.extend([EVOLVED, ITEM]);
        deck.resize(60, ENERGY);
        let state = info
            .determinize(&deck, &mut GameRng::from_seed([1; 32]))
            .unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
    }
}

/// `trims_first` を省いても、ベンチの枠を変えているスタジアムの持ち主から、ベンチを減らす。
#[test]
fn the_owner_of_the_bench_stadium_trims_first_even_if_omitted() {
    let info = wide_benches().information_set(catalog()).unwrap();
    let written = info.situation().unwrap();
    assert_eq!(written.own.public.trims_first, Some(false));
    assert_eq!(written.opponent.public.trims_first, Some(true));
    let mut deck = vec![BASIC; 7];
    deck.extend([WIDE, EVOLVED, ITEM]);
    deck.resize(60, ENERGY);
    let mut state = info
        .determinize(&deck, &mut GameRng::from_seed([1; 32]))
        .unwrap();
    let StepResult::Decision(decision) = state.step() else {
        panic!("行動を選べない");
    };
    let mut choices = decision.choices().iter().copied();
    let play = choices.find(|choice| matches!(choice, Choice::Play { .. }));
    state.apply(play.unwrap()).unwrap();
    for player in [THEM, ME] {
        let StepResult::Decision(decision) = state.step() else {
            panic!("ベンチを減らさない");
        };
        assert_eq!(decision.player(), player);
        assert_eq!(decision.kind(), DecisionKind::TrimBench { count: 1 });
        state.apply(decision.choices()[0]).unwrap();
    }
}

/// ベンチの枠の数は、省けば場のスタジアムから決まり、書くならそれと同じでなければならない。
#[test]
fn bench_capacity_comes_from_the_field() {
    let build = |stadium, size, own, theirs| {
        let mut situation = wide_benches();
        situation.opponent.public.stadium = stadium;
        situation.opponent.deck.count += u32::from(stadium.is_none());
        for side in [&mut situation.own.public, &mut situation.opponent.public] {
            side.bench.truncate(size);
        }
        situation.own.deck.count += u32::try_from(6 - size).unwrap();
        situation.own.public.bench_capacity = own;
        situation.opponent.public.bench_capacity = theirs;
        let info = situation.information_set(catalog())?;
        Ok(PlayerId::ALL.map(|player| info.base.zones(player).bench_capacity()))
    };
    let wrong = |player, written, actual| {
        Err(SituationError::BenchCapacity {
            player,
            written,
            actual,
        })
    };
    // ベンチが 5 匹以下でも、枠は広がっている。
    assert_eq!(build(Some(WIDE), 5, None, None), Ok([8, 8]));
    assert_eq!(build(Some(WIDE), 6, Some(8), Some(8)), Ok([8, 8]));
    assert_eq!(build(None, 5, None, None), Ok([5, 5]));
    assert_eq!(build(Some(WIDE), 5, Some(5), None), wrong(ME, 5, 8));
    assert_eq!(build(None, 5, None, Some(8)), wrong(THEM, 8, 5));
    assert_eq!(
        build(None, 6, None, None),
        Err(SituationError::BenchOverCapacity(ME))
    );
}

/// 書いた `trims_first` は、場のスタジアムと、もう 1 人のものに合わなければならない。もう場に無いスタジアムの
/// ことは、書いたとおりにする。
#[test]
fn trims_first_must_agree_with_the_stadium() {
    let build = |stadium, own, theirs| {
        let mut situation = wide_benches();
        situation.opponent.public.stadium = stadium;
        if stadium.is_none() {
            // スタジアムが無ければ、枠は 5 匹分。
            situation.own.public.bench.truncate(5);
            situation.own.deck.count += 1;
            situation.opponent.public.bench.truncate(5);
            situation.opponent.deck.count += 2;
        }
        situation.own.public.trims_first = own;
        situation.opponent.public.trims_first = theirs;
        let info = situation.information_set(catalog())?;
        Ok(PlayerId::ALL.map(|player| info.base.zones(player).trims_first()))
    };
    let wrong = |player| Err(SituationError::TrimsFirst(player));
    assert_eq!(
        build(Some(WIDE), Some(false), Some(true)),
        Ok([false, true])
    );
    assert_eq!(build(Some(WIDE), Some(true), None), wrong(ME));
    assert_eq!(build(Some(WIDE), None, Some(false)), wrong(THEM));
    assert_eq!(build(None, None, None), Ok([false, false]));
    assert_eq!(build(None, Some(true), None), Ok([true, false]));
    assert_eq!(build(None, Some(true), Some(true)), wrong(THEM));
}

/// 今の番に退化したポケモンは、下にカードが重なっていても、今の番に進化したことにならない。
#[test]
fn a_devolved_pokemon_does_not_count_as_evolved() {
    let evolved = Cond::Evolved(Target::This);
    for devolved in [false, true] {
        let mut situation = small_situation();
        let active = &mut situation.opponent.public.active;
        active.card = EVOLVED;
        active.evolved_from = vec![BASIC];
        active.entered_turn = Some(3);
        active.devolved = devolved;
        let info = situation.information_set(catalog()).unwrap();
        let pokemon = info.base.zones(THEM).active().unwrap().id();
        let holds = holds_now(&info.base, &evolved, THEM, Some(pokemon));
        assert_eq!(holds, !devolved);
    }
}

/// 選択肢の違いが、同じ持ち主のトラッシュにある、同じ ID のカードの番号だけか。`pair` は、状態とその判断。
fn differ_only_in_discarded_copies(pair: [(&GameState, &StepResult); 2]) -> bool {
    let [
        (one, StepResult::Decision(first)),
        (other, StepResult::Decision(second)),
    ] = pair
    else {
        return false;
    };
    let copy = |state: &GameState, choice| {
        let Choice::Card(idx) = choice else {
            return None;
        };
        let card = state.card(idx)?;
        let discard = state.zones(card.owner()).discard();
        (discard.contains(&idx)).then(|| (card.id(), card.owner()))
    };
    let mut choices = first.choices().iter().zip(second.choices());
    (first.kind(), first.player(), first.choices().len())
        == (second.kind(), second.player(), second.choices().len())
        && choices.all(|(&x, &y)| x == y || copy(one, x).is_some_and(|x| copy(other, y) == Some(x)))
}

/// 見えるものに出ない違いも無いことを確かめる。同じ仮定と乱数で最後まで進め、どの時点でも、両者の観測と
/// 判断が同じ。効果の出どころがトラッシュの同じカードのどれかは書き出さないので、選択肢のその番号だけは違ってよい。
#[test]
fn games_from_a_built_set_play_out_the_same_way() {
    let (mut games, mut steps) = (0, 0);
    main_scenes(50..58, 12, |state, info, rng| {
        let built = rebuild(&info, &info.situation().unwrap());
        let theirs = deck_of(state, info.me.opponent());
        let sampler = GameRng::from_seed([3; 32]);
        let mut pair =
            [info, built].map(|info| info.determinize(&theirs, &mut sampler.clone()).unwrap());
        loop {
            let [one, other] = pair.each_mut().map(GameState::step);
            let same = one == other;
            assert!(
                same || differ_only_in_discarded_copies([(&pair[0], &one), (&pair[1], &other)]),
                "{one:?} {other:?}"
            );
            let decider = pair[0].pending_decision().map(|decision| decision.player());
            for player in PlayerId::ALL {
                let [one, other] = pair.each_ref().map(|state| state.observe(player));
                for side in PlayerId::ALL {
                    assert_eq!(one.player(side), other.player(side));
                }
                // 選ぶプレイヤーの観測には、違ってよい選択肢が入る。
                assert!(one == other || !same && Some(player) == decider);
            }
            let mut copy = rng.clone();
            advance(&mut pair[0], &mut copy);
            if !advance(&mut pair[1], rng) {
                break;
            }
            steps += 1;
        }
        games += 1;
    });
    assert!(games > 20 && steps > 1000, "{games} {steps}");
}

/// 書き出したものにあるカード ID は、見えているか前に見えたカードと、自分のデッキのものだけ。見えない
/// ものだけが違う 2 つの対戦からは、同じものが書き出される。
#[test]
fn what_is_written_does_not_depend_on_hidden_cards() {
    let mut compared = 0;
    main_scenes(300..310, 8, |state, info, rng| {
        let theirs = deck_of(state, info.me.opponent());
        let situation = info.situation().unwrap();
        for seed in 0..3 {
            let seed = [u8::try_from(below(rng, 200)).unwrap() + seed; 32];
            let other = info.determinize(&theirs, &mut GameRng::from_seed(seed));
            let other = other.unwrap().information_set(info.me).unwrap();
            assert_eq!(other.situation().unwrap(), situation);
        }
        compared += 1;
    });
    assert!(compared > 50, "{compared}");
}

#[test]
fn other_scenes_are_refused_with_the_reason() {
    let mut seen = Vec::new();
    random_scenes(0..4, |state, _| {
        let Ok(info) = state.information_set(PlayerId::P0) else {
            return;
        };
        match info.situation() {
            Ok(situation) => assert_eq!(situation.scene, Scene::MainAction),
            Err(SituationError::Scene(scene)) => {
                assert!(!state.stack().is_waiting_for_main_action());
                if !seen.contains(&scene) {
                    seen.push(scene);
                }
            }
            Err(error) => panic!("{error}"),
        }
    });
    for scene in [Scene::Setup, Scene::Resolving, Scene::Finished] {
        assert!(seen.contains(&scene), "{scene:?}");
        let situation = Situation {
            scene,
            ..small_situation()
        };
        let error = situation.information_set(catalog()).unwrap_err();
        assert_eq!(error, SituationError::Scene(scene));
        assert!(!error.to_string().is_empty());
    }
}

const BASIC: CardId = CardId(1);
/// 番に 1 回の特性を持つ。
const SCOUT: CardId = CardId(3);
const EVOLVED: CardId = CardId(2);
const ENERGY: CardId = CardId(20);
const ITEM: CardId = CardId(30);
const ME: PlayerId = PlayerId::P0;
const THEM: PlayerId = PlayerId::P1;

/// 手で書いた、3 番目の番の場面。
fn small_situation() -> Situation {
    let mut deck_list = vec![BASIC; 4];
    deck_list.extend([ENERGY; 56]);
    let mut own = PublicSide::new(PokemonSituation::new(BASIC));
    own.discard = vec![ENERGY];
    own.lost_zone = vec![ENERGY];
    Situation {
        me: ME,
        scene: Scene::MainAction,
        turn: TurnSituation {
            number: 3,
            first: ME,
            used: vec![OncePerTurn::AttachEnergy],
            stadium_effect: None,
            declarable_abilities: Vec::new(),
        },
        own: OwnSide {
            deck_list,
            hand: vec![HandCard {
                id: BASIC,
                known_to_opponent: false,
            }],
            deck: DeckSituation {
                count: 50,
                unplaced: Vec::new(),
                places: Vec::new(),
                groups: Vec::new(),
            },
            prizes: PrizeSituation {
                count: 6,
                known: vec![BASIC],
                places: Vec::new(),
            },
            public: own,
        },
        ability_order: Vec::new(),
        opponent: OpponentSide {
            hand: HandSituation {
                count: 5,
                known: vec![ITEM],
            },
            deck: DeckSituation {
                count: 48,
                unplaced: Vec::new(),
                places: vec![DeckPlace {
                    from_top: 0,
                    id: ENERGY,
                    opponent: OpponentKnowledge::Place,
                }],
                groups: Vec::new(),
            },
            prizes: PrizeSituation {
                count: 6,
                known: Vec::new(),
                places: Vec::new(),
            },
            unlocated: vec![EVOLVED],
            public: PublicSide::new(PokemonSituation::new(BASIC)),
        },
        tiebreaks: 0,
        config: GameConfig::default(),
    }
}

/// `card` のポケモンが `turn` 番目の番に、最初のワザを使った。もう場にいない。
fn attack_by(card: CardId, turn: u32) -> LastAttackSituation {
    LastAttackSituation {
        turn,
        card,
        attack: AttackIndex(0),
        of: None,
        by_gx_effect: false,
        pokemon: None,
    }
}

/// 自分のバトルポケモンが使った特性。
fn used_ability(card: CardId, ability: u8) -> UsedAbilitySituation {
    UsedAbilitySituation {
        card,
        ability: AbilityIndex(ability),
        pokemon: Some(0),
    }
}

/// 相手のデッキとして、見えているカードに合うもの。
fn their_deck() -> Vec<CardId> {
    let mut deck = vec![BASIC, EVOLVED, ITEM];
    deck.extend([ENERGY; 57]);
    deck
}

#[test]
fn a_hand_written_situation_starts_a_search() {
    let info = small_situation().information_set(catalog()).unwrap();
    let decision = info.observe().decision().cloned().unwrap();
    assert_eq!(decision.kind(), DecisionKind::MainAction);
    let rng = &mut GameRng::from_seed([1; 32]);
    let mut state = info.determinize(&their_deck(), rng).unwrap();
    assert_eq!(state.check_invariants(), Ok(()));
    let top = *state.zones(THEM).deck().last().unwrap();
    assert_eq!(state.card(top).unwrap().id(), ENERGY);
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    while advance(&mut state, &mut rng) {}
    let end = state.step();
    assert!(!matches!(end, StepResult::Finished(Outcome::Aborted(_))));
}

/// 前に見えた相手のカードを指すのに、どこにも書いていなければ、見えない領域のどこかにあるとする。
#[test]
fn a_card_seen_in_the_past_is_known_to_be_somewhere() {
    let mut situation = small_situation();
    situation.turn.number = 4;
    situation.opponent.public.played = vec![CardId(35)];
    let info = situation.information_set(catalog()).unwrap();
    let seen = info.situation().unwrap();
    assert_eq!(seen.opponent.unlocated, [EVOLVED, CardId(35)]);
    assert_eq!(seen.opponent.public.played, [CardId(35)]);
}

#[test]
fn contradictions_are_told_apart() {
    type Change = fn(&mut Situation);
    let known = DeckCard {
        id: ENERGY,
        known_to_opponent: false,
    };
    let unknown_card = CardId(999);
    let cases: Vec<(Change, SituationError)> = vec![
        (|s| s.turn.number = 0, SituationError::Turn(0)),
        (
            |s| s.own.public.active.entered_turn = Some(4),
            SituationError::Turn(4),
        ),
        (
            |s| s.opponent.hand.known.push(CardId(999)),
            SituationError::UndefinedCard(unknown_card),
        ),
        (
            |s| s.opponent.public.discard.push(CardId(0)),
            SituationError::UndefinedCard(CardId(0)),
        ),
        (
            |s| s.own.public.discard.push(ITEM),
            SituationError::MissingCard {
                owner: ME,
                id: ITEM,
            },
        ),
        (
            |s| s.opponent.unlocated = vec![ITEM; 60],
            SituationError::MissingCard {
                owner: THEM,
                id: ITEM,
            },
        ),
        (
            |s| s.own.deck.count = 49,
            SituationError::DeckSize {
                placed: 59,
                listed: 60,
            },
        ),
        (
            |s| s.opponent.deck.count = u32::MAX,
            SituationError::TooManyCards,
        ),
        (
            |s| s.opponent.hand.count = 0,
            SituationError::TooManyKnown {
                player: THEM,
                zone: Zone::Hand,
            },
        ),
        (
            |s| {
                s.own.prizes.count = 1;
                s.own.prizes.known = vec![BASIC; 2];
            },
            SituationError::TooManyKnown {
                player: ME,
                zone: Zone::Prizes,
            },
        ),
        (
            |s| s.own.prizes.places = vec![prize(6, PrizeKnowledge::Both)],
            SituationError::PrizeSlot {
                player: ME,
                slot: 6,
            },
        ),
        (
            |s| s.own.prizes.places = vec![prize(1, PrizeKnowledge::Both); 2],
            SituationError::PrizeSlot {
                player: ME,
                slot: 1,
            },
        ),
        (
            |s| s.opponent.deck.places[0].from_top = 48,
            SituationError::DeckPosition {
                player: THEM,
                from_top: 48,
            },
        ),
        (
            |s| {
                let again = s.opponent.deck.places[0];
                s.opponent.deck.places.push(again);
            },
            SituationError::DeckPosition {
                player: THEM,
                from_top: 0,
            },
        ),
        (
            |s| {
                s.own.deck.groups.push(DeckCardGroup {
                    from_top: vec![1],
                    cards: Vec::new(),
                });
            },
            SituationError::DeckGroups(ME),
        ),
        (
            // どんな場でも置けない数。
            |s| s.own.public.bench = vec![PokemonSituation::new(BASIC); 9],
            SituationError::BenchOverCapacity(ME),
        ),
        (
            // 最初の番のプレイヤーのポケモンは、まだワザを受けていない。
            |s| {
                s.turn.number = 1;
                s.own.public.active.attack_damage_taken = DamageCounters(1);
            },
            SituationError::Turn(0),
        ),
        (
            |s| {
                let attack = KnockOutAttack {
                    user: ME,
                    in_active: true,
                    more_prizes: 0,
                    user_card: Some(CardId(999)),
                    at_full_hp: false,
                };
                s.opponent.public.knock_outs.push(KnockOutSituation {
                    turn: 3,
                    card: BASIC,
                    types: Vec::new(),
                    attack: Some(attack),
                });
            },
            SituationError::UndefinedCard(unknown_card),
        ),
        (
            |s| s.opponent.prizes.count = 0,
            SituationError::NoPrizes(THEM),
        ),
        (
            |s| s.config.max_decisions = Some(0),
            SituationError::NoDecisions,
        ),
        (
            // 1 つ前の番は、相手の番。
            |s| s.own.public.last_attack = Some(attack_by(BASIC, 2)),
            SituationError::AttackTurn {
                player: ME,
                turn: 2,
            },
        ),
        (
            |s| {
                let attack = AttackIndex(2);
                let used = attack_by(BASIC, 2);
                s.opponent.public.last_attack = Some(LastAttackSituation { attack, ..used });
            },
            SituationError::NoSuchAttack {
                id: BASIC,
                attack: AttackIndex(2),
            },
        ),
        (
            // 特性の無いポケモン。
            |s| s.own.public.used_abilities.push(used_ability(BASIC, 0)),
            SituationError::NoSuchAbility {
                id: BASIC,
                ability: AbilityIndex(0),
            },
        ),
        (
            |s| s.own.public.used_abilities.push(used_ability(SCOUT, 1)),
            SituationError::NoSuchAbility {
                id: SCOUT,
                ability: AbilityIndex(1),
            },
        ),
        (
            |s| {
                let pokemon = 0;
                let ability = AbilityIndex(0);
                let open = DeclarableAbility {
                    pokemon,
                    ability,
                    energy: None,
                    inherited: false,
                };
                s.turn.declarable_abilities.push(open);
            },
            SituationError::NoSuchAbility {
                id: BASIC,
                ability: AbilityIndex(0),
            },
        ),
        (
            |s| {
                s.opponent.public.used_abilities.push(UsedAbilitySituation {
                    card: SCOUT,
                    ability: AbilityIndex(0),
                    pokemon: Some(3),
                });
            },
            SituationError::NoSuchPokemon {
                player: THEM,
                pokemon: 3,
            },
        ),
    ];
    for (change, expected) in cases {
        let mut situation = small_situation();
        change(&mut situation);
        let error = situation.information_set(catalog()).unwrap_err();
        assert_eq!(error, expected);
        assert!(!error.to_string().is_empty());
    }
    let mut situation = small_situation();
    situation.own.deck.count = 0;
    situation.own.deck.unplaced = vec![known];
    let error = situation.information_set(catalog()).unwrap_err();
    let (player, zone) = (ME, Zone::Deck);
    assert_eq!(error, SituationError::TooManyKnown { player, zone });
    // 盤面として成り立たないことは、状態と同じ不変条件で見つける。
    let impossible: [Change; 3] = [
        |s| s.own.public.active.damage_counters = DamageCounters(500),
        |s| s.opponent.public.active.energies.push(BASIC),
        |s| s.opponent.public.active.card = ENERGY,
    ];
    for change in impossible {
        let mut situation = small_situation();
        change(&mut situation);
        let error = situation.information_set(catalog()).unwrap_err();
        assert!(matches!(error, SituationError::Contradiction(_)), "{error}");
    }
}

/// 見える情報を無作為に書き換えても panic せず、組み立てられたものからは対戦を続けられる。
#[test]
fn contradictory_input_does_not_panic() {
    let catalog: std::sync::Arc<dyn CardCatalog> = catalog();
    let (mut built, mut refused, mut played) = (0, 0, 0);
    main_scenes(400..415, 20, |state, info, rng| {
        let written = serde_json::to_value(info.situation().unwrap()).unwrap();
        let theirs = deck_of(state, info.me.opponent());
        for _ in 0..30 {
            let mut changed = written.clone();
            for _ in 0..=below(rng, 3) {
                mutate(&mut changed, rng);
            }
            let Ok(situation) = serde_json::from_value::<Situation>(changed) else {
                continue;
            };
            let Ok(info) = situation.information_set(catalog.clone()) else {
                refused += 1;
                continue;
            };
            built += 1;
            let _ = info.situation().unwrap();
            let sampler = &mut GameRng::from_seed([5; 32]);
            if let Ok(mut state) = info.determinize(&theirs, sampler) {
                played += 1;
                for _ in 0..40 {
                    if !advance(&mut state, rng) {
                        break;
                    }
                }
            }
        }
    });
    assert!(
        built > 100 && refused > 100 && played > 50,
        "{built} {refused} {played}"
    );
}

/// `effect` の入れ子を `depth` 段重ねた、期限付きのリスナー。
fn listener(effect: Effect, depth: usize) -> PokemonEffectSituation {
    let nested = (0..depth).fold(effect, |inner, _| Effect::Seq(vec![inner]));
    PokemonEffectSituation {
        effect: PokemonEffect::Listener(Box::new(Trigger {
            when: TriggerWhen::Damaged,
            effect: nested,
        })),
        period: EffectPeriod::DuringTurn(4),
        source: SourceCard::Attack(SeenCard {
            owner: ME,
            id: BASIC,
            pokemon: Some(0),
        }),
        user: ME,
        while_user_active: false,
    }
}

fn repeat(times: Expr, body: Effect) -> Effect {
    Effect::Repeat {
        times,
        body: Box::new(body),
    }
}

/// 深すぎる木、多すぎるくり返しと記録は、組み立てでも読み込みでもエラーになる。
#[test]
fn oversized_input_is_refused() {
    let built = |change: &dyn Fn(&mut Situation)| {
        let mut situation = small_situation();
        change(&mut situation);
        let built = situation.information_set(catalog());
        // 深い木は、捨てるときにもスタックがあふれるので、捨てない。
        std::mem::forget(situation);
        built
    };
    let with = |effect: PokemonEffectSituation| {
        built(&|s| s.own.public.active.effects.push(effect.clone()))
    };
    let most = || Expr::Const(u16::MAX);
    let product = Expr::Mul(Box::new(most()), Box::new(most()));
    let coins = Effect::FlipCoins {
        player: PlayerSpec::You,
        flips: Flips::Times(product.clone()),
        store: Var(0),
    };
    let nested = repeat(
        Expr::Const(1000),
        repeat(Expr::Const(1000), Effect::EndTurn),
    );
    let too_large = |excess| Err(SituationError::TooLarge(excess));
    for effect in [repeat(product, Effect::EndTurn), coins, nested] {
        assert_eq!(with(listener(effect, 0)), too_large(Excess::EffectTree));
    }
    assert_eq!(
        with(listener(Effect::EndTurn, 100)),
        too_large(Excess::EffectTree)
    );
    let used = used_ability(SCOUT, 0);
    let many = built(&|s| s.own.public.used_abilities = vec![used; 100_000]);
    assert_eq!(many, too_large(Excess::Records));
    let many = built(&|s| {
        s.own.public.active.effects = vec![listener(Effect::EndTurn, 0); 1_001];
    });
    assert_eq!(many, too_large(Excess::Effects));

    // 上限までのものは、保存しても読める。
    let deepest = (0..100).rev().find_map(|depth| {
        let info = with(listener(Effect::EndTurn, depth)).ok()?;
        Some((depth, info))
    });
    let (depth, info) = deepest.unwrap();
    assert!(depth > 15, "{depth}");
    let saved = serde_json::to_string(&info).unwrap();
    let load = |saved: &str| {
        let mut json = serde_json::Deserializer::from_str(saved);
        InformationSet::restore(&mut json, catalog())
    };
    assert_eq!(load(&saved).unwrap(), info);

    // 保存データに書かれていても、同じように断る。
    let end_turn = "\"EndTurn\"";
    assert_eq!(saved.matches(end_turn).count(), 1);
    let deeper = saved.replace(end_turn, &format!("{{\"Seq\":[{end_turn}]}}"));
    let many = r#"{"Repeat":{"times":{"Const":65535},"body":{"Seq":["EndTurn","EndTurn"]}}}"#;
    for (from, to) in [(saved.as_str(), deeper.as_str()), (end_turn, many)] {
        let error = load(&saved.replace(from, to)).unwrap_err().to_string();
        assert!(error.contains(&Excess::EffectTree.to_string()), "{error}");
    }
    let used = r#"{"player":"P0","pokemon":0,"card":0,"ability":0}"#;
    let mut broken: Value = serde_json::from_str(&saved).unwrap();
    let used: Value = serde_json::from_str(used).unwrap();
    broken["state"]["used_abilities"] = Value::Array(vec![used; 100_000]);
    let error = load(&broken.to_string()).unwrap_err().to_string();
    assert!(error.contains(&Excess::Records.to_string()), "{error}");
}

/// 書き間違えたキーと、省けない項目を省いたものは読まない。
#[test]
fn misspelled_or_missing_fields_are_refused() {
    let mut situation = small_situation();
    situation.own.public.active.conditions = SpecialConditions::default()
        .with(SpecialCondition::Poisoned, Some(2), NonZeroU32::MIN)
        .with(SpecialCondition::Paralyzed, None, NonZeroU32::MIN);
    situation.own.public.setup = SetupReport::new(Some(true), 1);
    situation.opponent.public.last_attack = Some(attack_by(BASIC, 2));
    situation.own.public.used_abilities = vec![used_ability(SCOUT, 0)];
    let written = serde_json::to_value(&situation).unwrap();
    let read = serde_json::from_value::<Situation>;
    assert_eq!(read(written.clone()).unwrap(), situation);
    for place in [
        "/config",
        "/own/public/setup",
        "/own/public/active/conditions",
        "/own/public/active/conditions/poisoned",
        "/own/public/active/conditions/exclusive/Paralyzed",
    ] {
        let mut misspelled = written.clone();
        misspelled.pointer_mut(place).unwrap()["typo"] = json!(1);
        let error = read(misspelled).unwrap_err().to_string();
        assert!(error.contains("typo"), "{place} {error}");
    }
    for (place, key) in [
        ("/own/public/active", "entered_turn"),
        ("/own/public/used_abilities/0", "pokemon"),
        ("/opponent/public/last_attack", "pokemon"),
    ] {
        let mut missing = written.clone();
        let object = missing.pointer_mut(place).unwrap().as_object_mut().unwrap();
        object.remove(key).unwrap();
        let error = read(missing).unwrap_err().to_string();
        assert!(error.contains(key), "{place} {error}");
    }
}

/// 自分が知っているカードを相手も知っているかだけが違う場面でも、見えるもの、選べる行動の並び、保存と
/// 組み立てが、その場面の対戦と同じになる。
#[test]
fn what_the_opponent_knows_of_my_cards_is_kept() {
    let (mut hand, mut prizes) = (0, 0);
    main_scenes(500..508, 2, |state, info, rng| {
        let (me, them) = (info.me, info.me.opponent());
        let zones = state.zones(me);
        let of_zone = |cards: &[CardIdx]| -> Vec<CardIdx> {
            let known = cards.iter().copied();
            let known = known.filter(|&card| state.is_known(card, me));
            known
                .filter(|&card| !state.is_face_up_prize(card))
                .collect()
        };
        let places = [zones.hand(), zones.prizes()].map(of_zone);
        for (cards, count) in places.iter().zip([&mut hand, &mut prizes]) {
            if cards.is_empty() {
                continue;
            }
            let card = cards[below(rng, cards.len())];
            let mut state = state.clone();
            let (instances, _) = state.cards_and_zones_mut();
            let instance = &mut instances[card.as_usize()];
            let known = instance.is_known_by(them);
            // 自分が位置を知らないカードは、相手が位置を知っているかも、自分には分からない。
            let placed = [me, them]
                .iter()
                .all(|&player| instance.is_placed_by(player));
            instance.forget_position(them);
            instance.set_known(them, !known);
            assert_eq!(state.check_invariants(), Ok(()));
            let other = state.information_set(me).unwrap();
            // 並びも同じ。
            assert_eq!(other.observe(), state.observe(me));
            let saved = serde_json::to_value(&other).unwrap();
            assert_eq!(InformationSet::restore(saved, catalog()).unwrap(), other);
            let situation = other.situation().unwrap();
            let built = rebuild(&other, &situation);
            assert_eq!(built.observe(), state.observe(me));
            assert_eq!(built.situation().unwrap(), situation);
            // 使えるカードは、相手が知っているかで変わらない。
            let choices = |info: &InformationSet| {
                let decision = info.observe().decision().cloned();
                decision.map(|decision| decision.choices().len())
            };
            assert_eq!(choices(&other), choices(&info));
            *count += 1;
            let was = info.situation().unwrap();
            if zones.prizes().contains(&card) && !placed {
                // 相手の見ている前で置いたのでなければ、相手が知っているかは、自分には分からない。
                assert_eq!(situation, was);
            } else {
                assert_ne!(situation, was);
            }
        }
    });
    assert!(hand > 50 && prizes > 50, "{hand} {prizes}");
}

fn prize(slot: u32, known_to: PrizeKnowledge) -> PrizePlace {
    PrizePlace {
        slot,
        id: ENERGY,
        known_to,
    }
}

/// サイドの分かっている位置と、オモテになっていることを、組み立て、保存、作り直しで保つ。
#[test]
fn the_places_of_prizes_are_kept() {
    for (known_to, face_up) in [
        (PrizeKnowledge::OnlyMe, false),
        (PrizeKnowledge::Both, false),
        (PrizeKnowledge::FaceUp, true),
    ] {
        let mut situation = small_situation();
        situation.own.prizes.places = vec![prize(2, known_to)];
        situation.opponent.prizes.places = vec![prize(0, known_to), prize(5, known_to)];
        let info = situation.information_set(catalog()).unwrap();
        let written = info.situation().unwrap();
        assert_eq!(written.own.prizes, situation.own.prizes);
        assert_eq!(written.opponent.prizes, situation.opponent.prizes);
        let saved = serde_json::to_value(&info).unwrap();
        assert_eq!(InformationSet::restore(saved, catalog()).unwrap(), info);

        let rng = &mut GameRng::from_seed([2; 32]);
        for _ in 0..20 {
            let state = info.determinize(&their_deck(), rng).unwrap();
            assert_eq!(state.check_invariants(), Ok(()));
            let again = state.information_set(ME).unwrap().situation().unwrap();
            assert_eq!(again.own.prizes, situation.own.prizes);
            assert_eq!(again.opponent.prizes, situation.opponent.prizes);
            for viewer in PlayerId::ALL {
                let seen = state.observe(viewer);
                let prizes = seen.player(THEM).prizes();
                let slots: Vec<u32> = prizes.positions().iter().map(|p| p.from_top()).collect();
                let knows = viewer == ME || known_to != PrizeKnowledge::OnlyMe;
                assert_eq!(slots, if knows { vec![0, 5] } else { Vec::new() });
                assert_eq!(prizes.face_up(), if face_up { &[0, 5][..] } else { &[] });
            }
        }
        // 指定も、分かっている位置と合わせる。
        let mut given = [ENERGY; 6];
        given[0] = ITEM;
        let assumption = Assumption {
            opponent_deck_list: Some(&their_deck()),
            opponent_prizes: Contents::InOrder(&given),
            ..Assumption::default()
        };
        let error = info.determinize_with(&assumption, rng).unwrap_err();
        let expected = DeterminizeError::Zone {
            zone: AssumedZone::OpponentPrizes,
            problem: ZoneProblem::Position(0),
        };
        assert_eq!(error, expected);
    }
}

/// 山札の分かっているカードも、相手がどこまで知っているかを、組み立てと保存で保つ。
#[test]
fn what_the_opponent_knows_of_my_deck_is_kept() {
    let group = |number| OpponentKnowledge::Group(NonZeroU8::new(number).unwrap());
    let mut seen = Vec::new();
    for known_to_opponent in [false, true] {
        for opponent in [
            OpponentKnowledge::Nothing,
            OpponentKnowledge::Card,
            OpponentKnowledge::Place,
            group(1),
        ] {
            let card = DeckCard {
                id: ENERGY,
                known_to_opponent,
            };
            let place = |from_top| DeckPlace {
                from_top,
                id: ENERGY,
                opponent,
            };
            let mut situation = small_situation();
            // 書き出すときは、省かない。
            situation.own.public.trims_first = Some(false);
            situation.own.public.bench_capacity = Some(5);
            situation.opponent.public.trims_first = Some(false);
            situation.opponent.public.bench_capacity = Some(5);
            situation.own.deck.unplaced = vec![card];
            situation.own.deck.places = vec![place(0), place(1)];
            situation.own.deck.groups = vec![DeckCardGroup {
                from_top: vec![4, 5],
                cards: vec![card, card],
            }];
            let info = situation.information_set(catalog()).unwrap();
            assert_eq!(info.situation().unwrap(), situation);
            let saved = serde_json::to_value(&info).unwrap();
            assert_eq!(InformationSet::restore(saved, catalog()).unwrap(), info);
            let rng = &mut GameRng::from_seed([2; 32]);
            let state = info.determinize(&their_deck(), rng).unwrap();
            let again = state.information_set(ME).unwrap();
            assert_eq!(again.situation().unwrap().own, situation.own);
            assert!(!seen.contains(&info));
            seen.push(info);
        }
    }
}

/// 特性をなくす効果が働き始めた順は、保存、割り当て、外からの組み立てで残る。
#[test]
fn the_order_in_which_abilities_started_is_kept() {
    let active = Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active));
    let in_front = FieldFilter::new(Whose::Own, Position::Active);
    let negates = Passive::new(active, ContinuousEffect::NegateAbilities)
        .only_while(PassiveCondition::Holder(in_front));
    let catalog = TestCatalog::new()
        .add_pokemon(BASIC, TestPokemon::basic(EnergyType::Fire, 100))
        .add_pokemon(
            SCOUT,
            TestPokemon::basic(EnergyType::Fire, 100).ability([negates]),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .build();
    let side = |active: CardId| {
        let side = Side::new().active(pokemon(active).energies([ENERGY]));
        side.deck([ENERGY; 6]).prizes([ENERGY; 6])
    };
    let mut game = Scenario::new(Arc::clone(&catalog))
        .turn(3)
        .you(side(BASIC).bench(SCOUT).hand([BASIC]))
        .opponent(side(SCOUT))
        .build();
    let card = game.in_hand(YOU, BASIC);
    game.apply(Choice::PlayBasic { card });
    game.decision();
    game.apply(Choice::Retreat);
    while !game.state().stack().is_waiting_for_main_action() {
        let scout = game.bench(YOU, 0).card();
        let choices = game.decision().choices().to_vec();
        let scout = choices
            .iter()
            .find(|choice| **choice == Choice::Card(scout));
        game.apply(*scout.unwrap_or(&choices[0]));
        game.waiting();
    }
    let working = |state: &GameState| {
        [YOU, OPPONENT].map(|player| {
            let active = state.zones(player).active().unwrap().card();
            assert_eq!(state.card(active).unwrap().id(), SCOUT);
            state.derived().pokemon(active).unwrap().abilities_active()
        })
    };
    // 先攻の特性のほうが、あとから出た。
    assert_eq!(working(game.state()), [false, true]);
    let json = serde_json::to_string(game.state()).unwrap();
    let mut json = serde_json::Deserializer::from_str(&json);
    let restored = GameState::restore(&mut json, Arc::clone(&catalog)).unwrap();
    assert_eq!(&restored, game.state());
    assert_eq!(working(&restored), [false, true]);
    for me in [YOU, OPPONENT] {
        let info = game.state().information_set(me).unwrap();
        let situation = info.situation().unwrap();
        assert_eq!(situation.ability_order.len(), 1);
        let built = situation.information_set(Arc::clone(&catalog)).unwrap();
        assert_eq!(built.situation().unwrap(), situation);
        let of_opponent = deck_of(game.state(), me.opponent());
        for info in [info, built] {
            let mut rng = GameRng::from_seed([1; 32]);
            let sampled = info.determinize(&of_opponent, &mut rng).unwrap();
            assert_eq!(working(&sampled), [false, true]);
        }
        let mut without = situation;
        without.ability_order.clear();
        let without = without.information_set(Arc::clone(&catalog)).unwrap();
        assert_eq!(working(&without.base), [true, false]);
    }
}
