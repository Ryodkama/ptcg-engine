//! 出来事の列のテスト。M1 の各行動で出る列、見えない移動の伏せ方、引き直しで見せた手札。
//! カードは架空のもの。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::*;
use crate::catalog::testing::all_basic;
use crate::catalog::{
    Attack, CardCatalog, CardKind, CardTags, Damage, EnergyType, Evolutions, Hp, PokemonStats,
    PrizeCount, RetreatCost, Stage,
};
use crate::decision::{Choice, DecisionKind, PendingDecision, StepResult};
use crate::ids::{CardId, CardIdx, DefId, NameId};
use crate::setup::SetupFrame;
use crate::stack::Frame;
use crate::zones::{FieldPokemon, Zone};

const P0: PlayerId = PlayerId::P0;
const P1: PlayerId = PlayerId::P1;

/// たねポケモン。HP 30、ワザは【炎】30。
const BASIC: CardId = CardId(1);
/// たねポケモン。HP 200、ワザは【炎】30。
const TOUGH: CardId = CardId(2);
/// [`BASIC`] から進化する 1 進化ポケモン。HP 90。山札を埋めるのにも使う。
const STAGE1: CardId = CardId(3);
/// 炎の基本エネルギー。
const ENERGY: CardId = CardId(4);

/// 上のカードの定義。ポケモンはどれも、にげるためのエネルギーが 1 個で、同じワザを持つ。
struct TestCards {
    attacks: Vec<Attack>,
}

impl CardCatalog for TestCards {
    fn kind(&self, id: CardId) -> Option<CardKind> {
        let stage = match id {
            BASIC | TOUGH => Stage::Basic,
            STAGE1 => Stage::Stage1,
            ENERGY => {
                return Some(CardKind::BasicEnergy {
                    energy_type: EnergyType::Fire,
                });
            }
            _ => return None,
        };
        Some(CardKind::Pokemon {
            stage,
            retreat: RetreatCost(1),
        })
    }

    fn name_id(&self, id: CardId) -> Option<NameId> {
        self.kind(id).map(|_| NameId(id.0))
    }

    fn def_id(&self, id: CardId) -> Option<DefId> {
        self.kind(id).map(|_| DefId(id.0))
    }

    fn pokemon(&self, id: CardId) -> Option<PokemonStats<'_>> {
        let hp = match id {
            BASIC => 30,
            TOUGH => 200,
            STAGE1 => 90,
            _ => return None,
        };
        Some(PokemonStats {
            hp: Hp(hp),
            types: EnergyType::Fire.into(),
            weakness: None,
            resistance: None,
            attacks: &self.attacks,
            prizes: PrizeCount(1),
            tags: CardTags::default(),
        })
    }

    fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
        (evolution, base) == (STAGE1, BASIC)
    }

    fn evolutions(&self, base: CardId) -> Option<Evolutions> {
        (base == BASIC).then(Evolutions::default)
    }
}

fn cards() -> Arc<dyn CardCatalog> {
    Arc::new(TestCards {
        attacks: vec![Attack {
            name: "ひのこ".to_owned(),
            cost: vec![EnergyType::Fire],
            damage: Some(Damage {
                base: 30,
                mark: None,
            }),
        }],
    })
}

fn loc(player: PlayerId, zone: Zone) -> Location {
    Location::new(player, zone)
}

fn view(state: &GameState, card: CardIdx) -> CardView {
    state.card_view(card).unwrap()
}

fn decision(state: &mut GameState) -> PendingDecision {
    match state.step() {
        StepResult::Decision(decision) => decision,
        other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
            panic!("判断待ちではない：{other:?}")
        }
    }
}

/// `choice` で答えて次の判断か対戦の終わりまで進め、そのあいだの出来事を返す。
fn act(state: &mut GameState, choice: Choice) -> Vec<Event> {
    state.apply(choice).unwrap();
    state.step();
    state.take_events().events().collect()
}

/// 準備の判断に、先攻を選び、最初の選択肢を出し、ベンチには出さずに答える。
fn setup_choice(pending: &PendingDecision) -> Choice {
    match pending.kind() {
        DecisionKind::SetupBench => Choice::Done,
        DecisionKind::ChooseTurnOrder
        | DecisionKind::SetupActive
        | DecisionKind::MulliganExtraDraw { .. }
        | DecisionKind::Mulligan
        | DecisionKind::FirstTurnCard
        | DecisionKind::MainAction
        | DecisionKind::RetreatEnergy { .. }
        | DecisionKind::UseCost { .. }
        | DecisionKind::NewActive { .. }
        | DecisionKind::TakePrize { .. }
        | DecisionKind::TrimBench { .. }
        | DecisionKind::TrimTools { .. }
        | DecisionKind::TriggerOrder { .. }
        | DecisionKind::CheckupBefore
        | DecisionKind::DeclaredAbility
        | DecisionKind::DrawnCard { .. }
        | DecisionKind::TakenPrizes
        | DecisionKind::SecondAttack
        | DecisionKind::EffectChoice { .. } => pending.choices()[0],
    }
}

fn take(state: &mut GameState, player: PlayerId, id: CardId, to: Location) -> CardIdx {
    let card = *state
        .zones(player)
        .deck()
        .iter()
        .rev()
        .find(|&&card| state.card(card).unwrap().id() == id)
        .unwrap();
    state.move_card(card, loc(player, Zone::Deck), to).unwrap();
    card
}

/// 盤面のカード。
struct Board {
    state: GameState,
    /// プレイヤー 0 のバトルポケモン（[`TOUGH`]）と、付いているエネルギー。
    active0: CardIdx,
    energy0: CardIdx,
    /// プレイヤー 0 のベンチの [`BASIC`]。
    bench0: CardIdx,
    /// プレイヤー 0 の手札。
    hand_basic: CardIdx,
    hand_energy: CardIdx,
    /// プレイヤー 1 のバトルポケモン（[`BASIC`]）と、付いているエネルギー。
    active1: CardIdx,
    energy1: CardIdx,
    /// プレイヤー 1 のベンチの [`BASIC`]。
    bench1: CardIdx,
    /// 場のポケモン。いちばん上のカードから引く。
    pokemon: BTreeMap<CardIdx, PokemonRef>,
}

/// 先攻のプレイヤー 1 が番を終え、プレイヤー 0 の最初の番（番の数 2）の行動を待つ盤面。
/// サイドは両者 `prizes` 枚。それまでの出来事は取り出してある。
fn board(prizes: usize) -> Board {
    let mut decks = [vec![STAGE1; 6 + prizes], vec![STAGE1; 6 + prizes]];
    decks[0].extend([TOUGH, ENERGY, BASIC, BASIC, STAGE1, ENERGY]);
    decks[1].extend([BASIC, ENERGY, BASIC]);
    let mut state = GameState::with_decks(cards(), decks, [0; 32]).unwrap();
    let field = |state: &mut GameState, player, id| {
        let active = take(state, player, id, loc(player, Zone::Active));
        let energy = take(state, player, ENERGY, loc(player, Zone::Hand));
        state
            .attach_energy(energy, loc(player, Zone::Hand), active)
            .unwrap();
        let bench = take(state, player, BASIC, loc(player, Zone::Bench));
        (active, energy, bench)
    };
    let (active0, energy0, bench0) = field(&mut state, P0, TOUGH);
    let (active1, energy1, bench1) = field(&mut state, P1, BASIC);
    let hand_basic = take(&mut state, P0, BASIC, loc(P0, Zone::Hand));
    take(&mut state, P0, STAGE1, loc(P0, Zone::Hand));
    let hand_energy = take(&mut state, P0, ENERGY, loc(P0, Zone::Hand));
    for player in PlayerId::ALL {
        for _ in 0..prizes {
            state
                .move_deck_top(player, loc(player, Zone::Prizes))
                .unwrap();
        }
    }
    state.start_first_turn(P1);
    decision(&mut state);
    state.apply(Choice::EndTurn).unwrap();
    assert_eq!(decision(&mut state).player(), P0);
    assert_eq!(state.check_invariants(), Ok(()));
    state.take_events();
    let pokemon = [active0, bench0, active1, bench1]
        .into_iter()
        .map(|card| (card, state.pokemon_ref(card).unwrap()))
        .collect();
    Board {
        pokemon,
        state,
        active0,
        energy0,
        bench0,
        hand_basic,
        hand_energy,
        active1,
        energy1,
        bench1,
    }
}

/// `ended` が番を終え、相手の `next` 番目の番の最初に `drawn` を引くまでの出来事。
fn turn_change(state: &GameState, ended: PlayerId, next: u32, drawn: CardIdx) -> Vec<Event> {
    let player = ended.opponent();
    vec![
        Event::TurnEnded { player: ended },
        Event::TurnStarted {
            number: next,
            player,
        },
        Event::CardMoved {
            card: view(state, drawn),
            from: loc(player, Zone::Deck),
            to: loc(player, Zone::Hand),
        },
    ]
}

#[test]
fn playing_a_basic_pokemon_moves_it_from_hand_to_bench() {
    let Board {
        mut state,
        hand_basic,
        ..
    } = board(2);
    let events = act(&mut state, Choice::PlayBasic { card: hand_basic });
    assert_eq!(
        events,
        [Event::CardMoved {
            card: view(&state, hand_basic),
            from: loc(P0, Zone::Hand),
            to: loc(P0, Zone::Bench),
        }]
    );
}

#[test]
fn attaching_energy_names_the_energy_and_the_pokemon() {
    let Board {
        pokemon,
        mut state,
        hand_energy,
        bench0,
        ..
    } = board(2);
    let events = act(
        &mut state,
        Choice::Attach {
            energy: hand_energy,
            to: bench0,
        },
    );
    assert_eq!(
        events,
        [Event::EnergyAttached {
            energy: view(&state, hand_energy),
            from: loc(P0, Zone::Hand),
            pokemon: pokemon[&bench0],
        }]
    );
}

#[test]
fn evolving_names_the_card_and_the_pokemon() {
    let Board {
        pokemon,
        mut state,
        bench0,
        ..
    } = board(2);
    // おたがいの最初の番は進化できないので、次のプレイヤー 0 の番まで進める。
    let mut pending = decision(&mut state);
    for _ in 0..2 {
        state.apply(Choice::EndTurn).unwrap();
        pending = decision(&mut state);
    }
    state.take_events();
    // 手札の同じカードはまとめて選択肢になるので、選択肢のカードを使う。
    let card = pending
        .choices()
        .iter()
        .find_map(|&choice| {
            if let Choice::Evolve { card, target } = choice
                && target == bench0
            {
                Some(card)
            } else {
                None
            }
        })
        .unwrap();
    let events = act(
        &mut state,
        Choice::Evolve {
            card,
            target: bench0,
        },
    );
    assert_eq!(
        events,
        [Event::Evolved {
            card: view(&state, card),
            from: loc(P0, Zone::Hand),
            pokemon: pokemon[&bench0],
        }]
    );
}

#[test]
fn retreating_discards_energy_then_switches() {
    // 上級ガイド p.7〜8：エネルギーをトラッシュしてから、ベンチのポケモンと入れ替える。
    let Board {
        pokemon,
        mut state,
        active0,
        energy0,
        bench0,
        ..
    } = board(2);
    assert_eq!(
        act(&mut state, Choice::Retreat),
        [Event::Retreat { player: P0 }]
    );
    assert_eq!(
        act(&mut state, Choice::Card(energy0)),
        [Event::EnergyDiscarded {
            energy: view(&state, energy0),
            pokemon: pokemon[&active0],
        }]
    );
    assert_eq!(
        act(&mut state, Choice::Card(bench0)),
        [Event::Switched {
            player: P0,
            active: pokemon[&bench0],
            benched: pokemon[&active0],
        }]
    );
}

#[test]
fn ending_the_turn_starts_the_next_with_a_draw() {
    let Board { mut state, .. } = board(2);
    let drawn = *state.zones(P1).deck().last().unwrap();
    let events = act(&mut state, Choice::EndTurn);
    assert_eq!(events, turn_change(&state, P0, 3, drawn));
}

#[test]
fn an_attack_that_knocks_out_is_followed_by_prizes_and_a_new_active() {
    // 上級ガイド p.4〜5、p.12：ダメージ、きぜつ、トラッシュ、サイド、次のバトルポケモン、番の終わり。
    let Board {
        pokemon,
        mut state,
        active0,
        active1,
        energy1,
        bench1,
        ..
    } = board(2);
    let events = act(
        &mut state,
        Choice::Attack {
            attack: AttackIndex(0),
        },
    );
    let discard = loc(P1, Zone::Discard);
    assert_eq!(
        events,
        [
            Event::AttackUsed {
                pokemon: pokemon[&active0],
                attack: AttackIndex(0),
                of: None,
            },
            Event::Damaged {
                pokemon: pokemon[&active1],
                counters: DamageCounters(3),
                attacker: Some(pokemon[&active0]),
            },
            Event::KnockedOut {
                pokemon: pokemon[&active1],
                location: loc(P1, Zone::Active),
            },
            Event::CardMoved {
                card: view(&state, active1),
                from: loc(P1, Zone::Active),
                to: discard,
            },
            Event::CardMoved {
                card: view(&state, energy1),
                from: loc(P1, Zone::Active),
                to: discard,
            },
        ]
    );

    let prize = state.zones(P0).prizes()[0];
    assert_eq!(
        act(&mut state, Choice::PrizeSlot(0)),
        [Event::CardMoved {
            card: view(&state, prize),
            from: loc(P0, Zone::Prizes),
            to: loc(P0, Zone::Hand),
        }]
    );

    let drawn = *state.zones(P1).deck().last().unwrap();
    let mut expected = vec![Event::CardMoved {
        card: view(&state, bench1),
        from: loc(P1, Zone::Bench),
        to: loc(P1, Zone::Active),
    }];
    expected.extend(turn_change(&state, P0, 3, drawn));
    assert_eq!(act(&mut state, Choice::Card(bench1)), expected);
}

#[test]
fn taking_the_last_prize_ends_the_game() {
    // 上級ガイド p.13：サイドをすべてとったら勝ち。
    let Board { mut state, .. } = board(1);
    act(
        &mut state,
        Choice::Attack {
            attack: AttackIndex(0),
        },
    );
    let prize = state.zones(P0).prizes()[0];
    assert_eq!(
        act(&mut state, Choice::PrizeSlot(0)),
        [
            Event::CardMoved {
                card: view(&state, prize),
                from: loc(P0, Zone::Prizes),
                to: loc(P0, Zone::Hand),
            },
            Event::GameEnded {
                outcome: Outcome::Win(P0),
            },
        ]
    );
}

#[test]
fn failing_to_draw_ends_the_game_after_the_turn_starts() {
    // 上級ガイド p.13：番の最初に山札を引けなければ負け。
    let Board { mut state, .. } = board(2);
    while let Some(&card) = state.zones(P1).deck().last() {
        state
            .move_card(card, loc(P1, Zone::Deck), loc(P1, Zone::Discard))
            .unwrap();
    }
    state.take_events();
    assert_eq!(
        act(&mut state, Choice::EndTurn),
        [
            Event::TurnEnded { player: P0 },
            Event::TurnStarted {
                number: 3,
                player: P1,
            },
            Event::GameEnded {
                outcome: Outcome::Win(P0),
            },
        ]
    );
}

/// 出来事を短い文字列にする。カードの移動は、伏せたかどうかと場所だけを見る。
fn shape(event: Event) -> String {
    let name = |location: Location| format!("{:?}{:?}", location.player, location.zone);
    match event {
        Event::CardMoved { from, to, .. } => format!("move {} {}", name(from), name(to)),
        Event::HiddenCardMoved { from, to } => format!("hidden {} {}", name(from), name(to)),
        Event::CardRevealed { .. } => "reveal".to_owned(),
        Event::TurnedFaceUp { .. } => "face up".to_owned(),
        Event::CoinFlipped { .. } => "coin".to_owned(),
        other @ (Event::TurnOrderChosen { .. }
        | Event::BasicPokemonAnnounced { .. }
        | Event::Mulligan { .. }
        | Event::DeckShuffled { .. }
        | Event::PrizesShuffled { .. }
        | Event::HiddenCardRevealed { .. }
        | Event::NameTold { .. }
        | Event::HpAnswered { .. }
        | Event::TypeAnswered { .. }
        | Event::HandSignsShown { .. }
        | Event::TurnStarted { .. }
        | Event::EnergyAttached { .. }
        | Event::EnergyMoved { .. }
        | Event::ToolAttached { .. }
        | Event::AbilityUsed { .. }
        | Event::HandAbilityUsed { .. }
        | Event::UsedOutsidePlay { .. }
        | Event::AbilitiesNegatedEachOther { .. }
        | Event::EnergyDiscarded { .. }
        | Event::Evolved { .. }
        | Event::Switched { .. }
        | Event::StadiumUsed { .. }
        | Event::Retreat { .. }
        | Event::AttackUsed { .. }
        | Event::AttackCopied { .. }
        | Event::CardReplaced { .. }
        | Event::Devolved { .. }
        | Event::Damaged { .. }
        | Event::DamageCountersPlaced { .. }
        | Event::Healed { .. }
        | Event::DamageCountersRemoved { .. }
        | Event::DamageCountersMoved { .. }
        | Event::EffectsCleared { .. }
        | Event::EffectCoinFlipped { .. }
        | Event::ConditionApplied { .. }
        | Event::ConditionRecovered { .. }
        | Event::ConditionCoinFlipped { .. }
        | Event::KnockedOut { .. }
        | Event::TurnEnded { .. }
        | Event::TiebreakStarted { .. }
        | Event::GameEnded { .. }) => format!("{other:?}"),
    }
}

fn shapes(events: impl IntoIterator<Item = Event>) -> Vec<String> {
    events.into_iter().map(shape).collect()
}

/// `count` 回の同じ文字列。
fn times(text: &str, count: usize) -> Vec<String> {
    vec![text.to_owned(); count]
}

#[test]
fn setup_events_follow_the_official_order() {
    // 上級ガイド p.14〜15：先攻・後攻を決め、切って 7 枚引き、たねポケモンがあるかを伝え、
    // 裏向きで出し、サイドを置き、表にして、先攻の番を始める。
    let deck = vec![CardId(1); 20];
    let mut state = GameState::new(all_basic(), [deck.clone(), deck], [3; 32]).unwrap();
    let chooser = decision(&mut state).player();
    let second = chooser.opponent();
    state.apply(Choice::GoFirst).unwrap();
    loop {
        let pending = decision(&mut state);
        if pending.kind() == DecisionKind::MainAction {
            break;
        }
        state.apply(setup_choice(&pending)).unwrap();
    }
    let log = state.take_events();
    let mut expected = vec![
        "coin".to_owned(),
        format!(
            "{:?}",
            Event::TurnOrderChosen {
                chooser,
                first: chooser,
            }
        ),
    ];
    for player in [chooser, second] {
        expected.push(format!("{:?}", Event::DeckShuffled { player }));
        expected.extend(times(&format!("move {player:?}Deck {player:?}Hand"), 7));
    }
    for player in [chooser, second] {
        expected.push(format!(
            "{:?}",
            Event::BasicPokemonAnnounced {
                player,
                has_basic: true,
            }
        ));
    }
    for player in [chooser, second] {
        expected.push(format!("move {player:?}Hand {player:?}Active"));
    }
    for player in [chooser, second] {
        expected.extend(times(&format!("move {player:?}Deck {player:?}Prizes"), 6));
    }
    expected.extend(times("face up", 2));
    expected.push(format!(
        "{:?}",
        Event::TurnStarted {
            number: 1,
            player: chooser,
        }
    ));
    expected.push(format!("move {chooser:?}Deck {chooser:?}Hand"));
    assert_eq!(shapes(log.events()), expected);

    // 相手には、引いたカードと裏向きで出したカードを伏せる。自分のものは見える。
    let theirs = shapes(log.view(second));
    assert_eq!(theirs[3], format!("hidden {chooser:?}Deck {chooser:?}Hand"));
    assert_eq!(theirs[11], format!("move {second:?}Deck {second:?}Hand"));
    assert_eq!(
        theirs[20],
        format!("hidden {chooser:?}Hand {chooser:?}Active")
    );
    assert_eq!(theirs[21], format!("move {second:?}Hand {second:?}Active"));
    // サイドは持ち主にも伏せる。
    for viewer in PlayerId::ALL {
        let mine = shapes(log.view(viewer));
        for player in PlayerId::ALL {
            let prize = format!("hidden {player:?}Deck {player:?}Prizes");
            assert_eq!(mine.iter().filter(|s| **s == prize).count(), 6);
        }
    }
}

#[test]
fn hidden_moves_do_not_leak_cards_to_the_player_who_did_not_see_them() {
    // docs/design-decisions.md 10.2：相手が山札から引いたカードは「1 枚引いた」とだけ出す。
    // どのカードにも 6 桁の別々の ID を付け、JSON の中で ID を探せるようにする。
    let deck = |base: u32| (1..=20).map(|i| CardId(base + i)).collect();
    let mut state = GameState::new(all_basic(), [deck(100_000), deck(200_000)], [5; 32]).unwrap();
    let mut entries = Vec::new();
    // 準備のあと、両者が 3 回ずつ、出せるだけたねポケモンを出して番を終える。
    let mut ended = 0;
    while ended < 6 {
        let pending = decision(&mut state);
        let choice = if pending.kind() == DecisionKind::MainAction {
            let play = pending
                .choices()
                .iter()
                .copied()
                .find(|choice| matches!(choice, Choice::PlayBasic { .. }));
            play.unwrap_or_else(|| {
                ended += 1;
                Choice::EndTurn
            })
        } else {
            setup_choice(&pending)
        };
        state.apply(choice).unwrap();
        entries.extend(state.take_events().entries);
    }
    let log = EventLog { entries };
    for me in PlayerId::ALL {
        let opponent = me.opponent();
        let json = serde_json::to_string(&log.view(me)).unwrap();
        // 最後まで相手の手札、山札、サイドにあったカードは、一度も見えていない。
        let theirs = state.zones(opponent);
        let unseen: Vec<CardIdx> = theirs
            .hand()
            .iter()
            .chain(theirs.deck())
            .chain(theirs.prizes())
            .chain(state.zones(me).prizes())
            .copied()
            .collect();
        assert_eq!(unseen.len(), 20 - theirs.field().count() + 6);
        for card in unseen {
            let id = state.card(card).unwrap().id().0;
            assert!(!json.contains(&id.to_string()), "{me:?} の列に {id}");
        }
        // 見えたカードは、自分の手札と、両者の場のカードだけ。
        let mut seen = BTreeSet::new();
        for event in log.view(me) {
            if let Event::CardMoved { card, .. }
            | Event::CardRevealed { card, .. }
            | Event::TurnedFaceUp { card } = event
            {
                seen.insert(card.idx());
            }
        }
        let mut allowed: BTreeSet<CardIdx> = state.zones(me).hand().iter().copied().collect();
        for player in PlayerId::ALL {
            allowed.extend(state.zones(player).field().map(FieldPokemon::card));
        }
        assert_eq!(seen, allowed, "{me:?}");
    }
}

#[test]
fn which_card_was_drawn_is_not_told_to_the_opponent() {
    // 相手が山札にあると知っているカードを引いても、知らないカードを引いても、同じ列になる。
    // 何枚目かを知っていれば引いたと分かるので、知らない場面にする。
    let mut views = Vec::new();
    for draw_known in [true, false] {
        let mut state =
            GameState::with_decks(all_basic(), [vec![CardId(1); 3], Vec::new()], [0; 32]).unwrap();
        let known = state.move_deck_top(P0, loc(P0, Zone::Discard)).unwrap();
        let other = state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
        let mut back = [(known, Zone::Discard), (other, Zone::Hand)];
        if draw_known {
            back.reverse();
        }
        for (card, from) in back {
            state
                .move_card(card, loc(P0, from), loc(P0, Zone::Deck))
                .unwrap();
        }
        for card in state.cards_and_zones_mut().0 {
            card.set_placed(P1, false);
        }
        state.take_events();
        state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
        views.push(state.take_events().view(P1));
    }
    assert_eq!(views[0], views[1]);
    assert_eq!(
        views[0],
        [Event::HiddenCardMoved {
            from: loc(P0, Zone::Deck),
            to: loc(P0, Zone::Hand),
        }]
    );
}

#[test]
fn the_opponent_receives_the_hand_revealed_for_a_mulligan() {
    // 上級ガイド p.15：たねポケモンが無いときは、手札を相手に見せてから山札にもどす。
    // プレイヤー 0 の手札にたねポケモンが無く、山札は引き直せばたねポケモンが来るようにする。
    let deck0: Vec<CardId> = [vec![BASIC; 14], vec![STAGE1; 7]].concat();
    let mut state = GameState::with_decks(cards(), [deck0, vec![BASIC; 20]], [0; 32]).unwrap();
    for player in PlayerId::ALL {
        for _ in 0..7 {
            state
                .move_deck_top(player, loc(player, Zone::Hand))
                .unwrap();
        }
    }
    let hand: Vec<CardIdx> = state.zones(P0).hand().to_vec();
    state.push_frame(Frame::Setup(SetupFrame::CheckBasics { first: P0 }));
    state.take_events();
    // プレイヤー 1 がサイドを置くまで進めると、プレイヤー 0 が引き直す。
    while state.setup_report(P0).mulligans() == 0 {
        let pending = decision(&mut state);
        state.apply(setup_choice(&pending)).unwrap();
    }
    assert_eq!(state.setup_report(P0).mulligans(), 1);
    let log = state.take_events();
    let revealed = |viewer| -> BTreeMap<CardIdx, CardId> {
        log.view(viewer)
            .into_iter()
            .filter_map(|event| {
                if let Event::CardRevealed {
                    card,
                    owner: P0,
                    to: P1,
                } = event
                {
                    Some((card.idx(), card.id()))
                } else {
                    None
                }
            })
            .collect()
    };
    let expected: BTreeMap<CardIdx, CardId> = hand.iter().map(|&card| (card, STAGE1)).collect();
    assert_eq!(revealed(P1), expected);
    assert_eq!(revealed(P0), expected);

    // 見せたあと、山札にもどして切り、引き直す。相手には、もどしたカードも引いたカードも伏せる。
    let theirs = shapes(log.view(P1));
    let start = theirs
        .iter()
        .position(|s| *s == format!("{:?}", Event::Mulligan { player: P0 }))
        .unwrap();
    let mut expected = times("reveal", 7);
    expected.extend(times("hidden P0Hand P0Deck", 7));
    expected.push(format!("{:?}", Event::DeckShuffled { player: P0 }));
    expected.extend(times("hidden P0Deck P0Hand", 7));
    expected.push(format!(
        "{:?}",
        Event::BasicPokemonAnnounced {
            player: P0,
            has_basic: true,
        }
    ));
    assert_eq!(theirs[start + 1..start + 24], expected);
}

#[test]
fn revealing_hides_the_card_from_a_player_who_neither_looks_nor_knows_it() {
    // 山札を見る効果のように持ち主だけが見るときは、相手にはカードを伏せる。
    let mut state =
        GameState::with_decks(all_basic(), [vec![CardId(1)], Vec::new()], [0; 32]).unwrap();
    let card = state.zones(P0).deck()[0];
    state.reveal(card, P0).unwrap();
    let log = state.take_events();
    let shown = Event::CardRevealed {
        card: view(&state, card),
        owner: P0,
        to: P0,
    };
    assert_eq!(log.view(P0), [shown]);
    assert_eq!(
        log.view(P1),
        [Event::HiddenCardRevealed { owner: P0, to: P0 }]
    );
    assert_eq!(log.events().collect::<Vec<_>>(), [shown]);
}

#[test]
fn recording_off_makes_no_events_and_the_same_game() {
    // docs/design-decisions.md 10.4：出さないときも、状態の変化と結果は同じ。
    let play = |recording| {
        let mut board = board(2);
        board.state.set_event_recording(recording);
        let choices = [
            Choice::PlayBasic {
                card: board.hand_basic,
            },
            Choice::Attack {
                attack: AttackIndex(0),
            },
            Choice::PrizeSlot(0),
            Choice::Card(board.bench1),
        ];
        for choice in choices {
            board.state.apply(choice).unwrap();
            board.state.step();
        }
        let events = board.state.take_events();
        (serde_json::to_string(&board.state).unwrap(), events.len())
    };
    let (on, on_events) = play(EventRecording::On);
    let (off, off_events) = play(EventRecording::Off);
    assert_eq!(on, off);
    assert!(on_events > 0);
    assert_eq!(off_events, 0);
}

#[test]
fn events_are_not_copied_compared_or_saved_with_the_state() {
    // docs/design-runtime.md 4.2：出来事の列は状態の外に出すもので、複製しない。
    let Board {
        mut state,
        hand_basic,
        ..
    } = board(2);
    state.apply(Choice::PlayBasic { card: hand_basic }).unwrap();
    let mut copy = state.clone();
    assert_eq!(copy, state);
    assert!(copy.take_events().is_empty());
    let json = serde_json::to_value(&state).unwrap();
    let mut restored = GameState::restore(json, cards()).unwrap();
    assert!(restored.take_events().is_empty());
    assert_eq!(state.take_events().len(), 1);
}

#[test]
fn apply_many_keeps_earlier_events_and_adds_its_own() {
    let Board {
        pokemon,
        mut state,
        hand_basic,
        hand_energy,
        active0,
        ..
    } = board(2);
    state.apply(Choice::PlayBasic { card: hand_basic }).unwrap();
    state
        .apply_many(&[Choice::Attach {
            energy: hand_energy,
            to: active0,
        }])
        .unwrap();
    assert_eq!(
        state.take_events().events().collect::<Vec<_>>(),
        [
            Event::CardMoved {
                card: view(&state, hand_basic),
                from: loc(P0, Zone::Hand),
                to: loc(P0, Zone::Bench),
            },
            Event::EnergyAttached {
                energy: view(&state, hand_energy),
                from: loc(P0, Zone::Hand),
                pokemon: pokemon[&active0],
            },
        ]
    );
    // 途中で失敗したときは、出来事も残さない。
    decision(&mut state);
    state.apply(Choice::EndTurn).unwrap();
    assert!(state.apply_many(&[Choice::Done]).is_err());
    assert!(state.take_events().is_empty());
}

#[test]
fn damage_up_to_the_limit_reports_the_counters_actually_placed() {
    let Board {
        pokemon,
        mut state,
        active1,
        ..
    } = board(2);
    state
        .place_damage_counters(active1, DamageCounters(1), None)
        .unwrap();
    state
        .place_damage_counters(active1, DamageCounters(u16::MAX), None)
        .unwrap();
    assert_eq!(
        state.take_events().events().collect::<Vec<_>>(),
        [
            Event::Damaged {
                pokemon: pokemon[&active1],
                counters: DamageCounters(1),
                attacker: None,
            },
            Event::Damaged {
                pokemon: pokemon[&active1],
                counters: DamageCounters(u16::MAX - 1),
                attacker: None,
            },
        ]
    );
}
