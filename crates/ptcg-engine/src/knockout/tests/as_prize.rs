//! とったサイドを、手札に加える前に使うテスト（上級ガイド G51、公式 Q&A のラッキー「ラッキーボーナス」、ドリーム
//! ボール、トレジャーエネルギー）。

use std::sync::Arc;

use crate::catalog::{
    CardCatalog, CardTag, ContinuousEffect, EnergyType, FieldFilter, KnockOutCondition, Passive,
    Position, Provides, Recipients, SpecialEnergyDef, TriggerPokemon, TriggerWhen, UseEffect,
    UseFrom, Whose,
};
use crate::decision::{Choice, DecisionKind, Outcome};
use crate::effect::{
    CardFilter, CardSource, Cmp, Cond, Destination, Effect, Expr, Flips, PlayerSpec, PokemonFilter,
    PokemonGroup, Selection, Target, Var,
};
use crate::event::Event;
use crate::ids::{AbilityIndex, CardId, CardIdx, PlayerId};
use crate::rng::CoinFace::{self, Heads, Tails};
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::{
    Checked, Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, check_information_set,
    pokemon,
};
use crate::zones::Zone;

/// HP 200。ワザは 100 ダメージ。
const ATTACKER: CardId = CardId(1);
/// HP 100 で、とられるサイドは 1 枚。2 つ目のワザで自分をきぜつさせる。
const PLAIN: CardId = CardId(2);
/// HP 100 で、とられるサイドは 2 枚。
const EX: CardId = CardId(3);
/// サイドをとったとき、ベンチに出し、コインがオモテなら、さらに 1 枚とる。
const LUCKY: CardId = CardId(4);
/// 場にいるかぎり、おたがいの場の特性をなくす。
const SILENCER: CardId = CardId(5);
/// 相手がとるサイドを、ロストゾーンに置かせる。
const BLOCKER: CardId = CardId(7);
/// サイドを 1 枚とるグッズ。
const TAKE_ITEM: CardId = CardId(6);
/// サイドをとったとき、山札のポケモンを 1 枚ベンチに出すグッズ。
const BALL: CardId = CardId(8);
/// サイドをとったとき、自分のポケモンにつけられるエネルギー。
const TREASURE: CardId = CardId(9);
/// 相手の場のポケモンに、手札からエネルギーをつけられなくする。
const SEAL: CardId = CardId(10);

/// 相手のポケモン全員の最大 HP を 50 小さくする。
const WEAKENER: CardId = CardId(11);
/// 相手のバトルポケモンをきぜつさせるグッズ。
const KNOCK_ITEM: CardId = CardId(12);
/// おたがいのベンチを 3 匹までにする。
const NARROW: CardId = CardId(13);
/// 手札からたねポケモンをベンチに出すたび、ダメカンを 2 個のせるスタジアム。
const SWAMP: CardId = CardId(14);
/// 手札からポケモンにエネルギーをつけるたび、ダメカンを 2 個のせるスタジアム。
const GRAVEYARD: CardId = CardId(15);
/// 相手が手札からエネルギーをつける前に、コインを投げさせる。
const FLIPPER: CardId = CardId(16);
/// いちばん上のサイドと、このカードを入れ替えて手札に加えるグッズ。
const SWAP_ITEM: CardId = CardId(17);
/// いちばん上のサイドを、山札のいちばん上のカードと入れ替えるグッズ。
const SWAP_TOP_ITEM: CardId = CardId(18);
/// おたがいのバトルポケモンをきぜつさせるグッズ。
const KNOCK_BOTH_ITEM: CardId = CardId(19);

/// きぜつしてとられるサイドを、トラッシュする。
const SMOKER: CardId = CardId(20);
/// 相手の場のポケモンを 2 匹選び、きぜつさせるグッズ。
const KNOCK_TWO_ITEM: CardId = CardId(21);

/// プリズムスターのポケモン。
const STAR: CardId = CardId(22);

const V0: Var = Var(0);
const V1: Var = Var(1);
const V2: Var = Var(2);

fn take_one() -> Effect {
    Effect::TakePrizes {
        player: PlayerSpec::You,
        count: 1,
    }
}

fn lucky_bonus() -> UseEffect {
    let bench = Effect::seq([
        Effect::CollectCards {
            from: CardSource::ThisCard,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Bench,
        },
    ]);
    let more = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V1,
        },
        Effect::when(Cond::heads(V1), take_one()),
    ]);
    let room = Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, Expr::Const(1));
    UseEffect::new(bench.and_then(more)).when(room)
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp).attack(&[], 100);
    let silence = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
        ContinuousEffect::NegateAbilities,
    );
    let block = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::PrizesToLostZone,
    );
    let seal = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
        ContinuousEffect::NoEnergyFromHand,
    );
    let weaken = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
        ContinuousEffect::MaxHp(-50),
    );
    let narrow = Passive::new(
        Recipients::Players(Whose::Both),
        ContinuousEffect::BenchCapacity(3),
    );
    let flip = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::EnergyFromHandNeedsHeads,
    );
    let hurt = Effect::PlaceDamageCounters {
        target: Target::EventPokemon,
        count: Expr::Const(2),
    };
    let knock = |player| Effect::KnockOut {
        target: Target::Active(player),
    };
    let knock_both = Effect::seq([knock(PlayerSpec::Opponent), knock(PlayerSpec::You)]);
    let one = Selection::Exactly(Expr::Const(1));
    let choose_prize = Effect::seq([
        Effect::LookAtPrizes {
            player: PlayerSpec::You,
            store: V0,
        },
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Chosen(V0),
            filter: CardFilter::Any,
            selection: one.clone(),
            store: V1,
        },
    ]);
    let swap = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Playing,
            filter: CardFilter::Any,
            store: V2,
        },
        Effect::SwapPrize {
            prize: V1,
            card: V2,
        },
    ]);
    let swap = choose_prize.clone().and_then(swap);
    let swap_top = choose_prize.and_then(Effect::SwapPrizeWithDeckTop { prize: V1 });
    let find = Effect::search_deck(CardFilter::Pokemon, one, Destination::Bench, V0);
    let treasure = SpecialEnergyDef {
        attachable_as_prize: true,
        ..SpecialEnergyDef::new(Provides::Type(EnergyType::Colorless), 1)
    };
    let faint = Effect::KnockOut {
        target: Target::This,
    };
    let smoke = Passive::new(
        Recipients::This,
        ContinuousEffect::PrizesTakenDiscarded(KnockOutCondition::Any),
    );
    let knock_two = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(2)),
            store: V0,
        },
        Effect::KnockOut {
            target: Target::Chosen(V0),
        },
    ]);
    TestCatalog::new()
        .add_pokemon(STAR, basic(100).tags([CardTag::PrismStar]))
        .add_pokemon(SMOKER, basic(100).ability([smoke]))
        .add_item(KNOCK_TWO_ITEM, UseEffect::new(knock_two))
        .add_pokemon(ATTACKER, basic(200))
        .add_pokemon(PLAIN, basic(100).attack_without_damage(&[]).effect(faint))
        .add_pokemon(EX, basic(100).prizes(2))
        .add_pokemon(
            LUCKY,
            basic(60).activated_from("ラッキー", UseFrom::Prize, lucky_bonus()),
        )
        .add_pokemon(SILENCER, basic(100).ability([silence]))
        .add_pokemon(BLOCKER, basic(100).ability([block]))
        .add_pokemon(SEAL, basic(100).ability([seal]))
        .add_prize_item(BALL, UseEffect::new(find))
        .add_special_energy_def(TREASURE, treasure)
        .add_item(TAKE_ITEM, UseEffect::new(take_one()))
        .add_pokemon(WEAKENER, basic(100).ability([weaken]))
        .add_pokemon(NARROW, basic(100).ability([narrow]))
        .add_pokemon(FLIPPER, basic(100).ability([flip]))
        .add_stadium_trigger(SWAMP, TriggerWhen::BasicPlayedToBench, hurt.clone())
        .add_stadium_trigger(
            GRAVEYARD,
            TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Both)),
            hurt,
        )
        .add_item(KNOCK_BOTH_ITEM, UseEffect::new(knock_both))
        .add_item(SWAP_ITEM, UseEffect::new(swap))
        .add_item(SWAP_TOP_ITEM, UseEffect::new(swap_top))
        .add_item(
            KNOCK_ITEM,
            UseEffect::new(Effect::KnockOut {
                target: Target::Active(PlayerSpec::Opponent),
            }),
        )
        .build()
}

fn game(you: Side, opponent: Side, coins: &[CoinFace]) -> Game {
    Scenario::new(cards())
        .turn(3)
        .you(you.deck([PLAIN; 4]))
        .opponent(opponent.prizes([PLAIN; 3]).deck([PLAIN; 4]))
        .coins(coins.iter().copied())
        .build()
}

/// [`ATTACKER`] で、`knocked_out` をきぜつさせた場面。サイドは [`LUCKY`] と [`PLAIN`] 3 枚。
fn after_knock_out(knocked_out: CardId, coins: &[CoinFace]) -> Game {
    let you = Side::new().active(ATTACKER);
    let you = you.prizes([LUCKY, PLAIN, PLAIN, PLAIN]);
    let opponent = Side::new().active(knocked_out).bench(PLAIN);
    let mut game = game(you, opponent, coins);
    game.use_attack(0);
    game
}

fn next(game: &mut Game) -> (PlayerId, DecisionKind) {
    let waiting = game.waiting();
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    let restored = GameState::restore(saved.clone(), game.catalog()).unwrap();
    // 与えたコインの結果は保存しない。
    assert_eq!(serde_json::to_value(&restored).unwrap(), saved);
    waiting
}

/// [`EX`] をきぜつさせ、サイド `taken` を 2 枚とって、使うかを聞かれている場面。
fn after_two(taken: [CardId; 2], opponent: CardId) -> Game {
    let you = Side::new().active(ATTACKER).prizes(taken).prizes([PLAIN]);
    let opponent = Side::new().active(EX).bench(opponent);
    let mut game = game(you, opponent, &[Tails]);
    game.use_attack(0);
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(0);
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(0);
    game
}

fn in_hand(game: &Game, id: CardId) -> CardIdx {
    game.in_hand(YOU, id)
}

fn lucky_prize(game: &Game) -> CardIdx {
    game.state().zones(YOU).prizes()[0]
}

fn bonus(card: CardIdx) -> Choice {
    Choice::UseAbility {
        pokemon: card,
        ability: AbilityIndex(0),
    }
}

fn taking(count: u8) -> (PlayerId, DecisionKind) {
    (YOU, DecisionKind::TakePrize { count })
}

const ASKED: (PlayerId, DecisionKind) = (YOU, DecisionKind::TakenPrizes);

fn bench(game: &Game) -> Vec<CardId> {
    let bench = game.state().zones(YOU).bench().iter();
    bench.map(|pokemon| game.id_of(pokemon.card())).collect()
}

/// ベンチに出し、オモテなら、さらに 1 枚とる。2 枚とるときは、2 枚ともとってから使う。
#[test]
fn the_prize_enters_the_bench_and_may_take_another() {
    for (knocked_out, coin, prizes, more) in [
        (PLAIN, Heads, 1, 1),
        (PLAIN, Tails, 1, 0),
        (EX, Heads, 2, 1),
        (EX, Tails, 2, 0),
    ] {
        let mut game = after_knock_out(knocked_out, &[coin]);
        let card = lucky_prize(&game);
        game.decision();
        for _ in 0..prizes {
            game.take_prize(0);
        }
        assert_eq!(next(&mut game), ASKED);
        assert!(game.offers(bonus(card)));
        game.apply(bonus(card));
        for left in 0..more {
            let (player, kind) = next(&mut game);
            assert_eq!(player, YOU, "残り {left}");
            assert!(matches!(kind, DecisionKind::TakePrize { .. }));
            game.take_prize(0);
        }
        assert_eq!(next(&mut game).0, OPPONENT);
        assert_eq!(bench(&game), [LUCKY]);
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), 4 - prizes - more);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), prizes + more - 1);
    }
}

/// 使わなければ、手札に加える。
#[test]
fn a_declined_prize_goes_to_the_hand() {
    let mut game = after_knock_out(EX, &[]);
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(0);
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(0);
    assert_eq!(next(&mut game), ASKED);
    game.done();
    assert_eq!(next(&mut game).0, OPPONENT);
    assert!(bench(&game).is_empty());
    assert_eq!(game.ids(YOU, Zone::Hand), [LUCKY, PLAIN]);
    assert_eq!(game.ids(YOU, Zone::Prizes).len(), 2);
}

/// 相手の効果でロストゾーンに置くサイドでは、使えない（公式 Q&A のガメノデス「ロストブロック」とトレジャー
/// エネルギー）。
#[test]
fn a_prize_sent_to_the_lost_zone_cannot_be_used() {
    let you = Side::new().active(ATTACKER).prizes([LUCKY, PLAIN]);
    let mut game = game(you, Side::new().active(PLAIN).bench(BLOCKER), &[]);
    game.use_attack(0);
    assert_eq!(next(&mut game), taking(1));
    game.take_prize(0);
    assert_eq!(next(&mut game).0, OPPONENT);
    assert_eq!(game.ids(YOU, Zone::LostZone), [LUCKY]);
    assert!(bench(&game).is_empty());
    assert!(game.ids(YOU, Zone::Hand).is_empty());
}

/// 使えるカードをとったことも、使わなかったことも、相手には分からない。相手の観測と出来事は、使えないカードを
/// とったときと同じで、探索用の状態は、そのまま先へ進む。
#[test]
fn the_opponent_cannot_tell_that_a_usable_prize_was_taken() {
    let taken = |prize| {
        let you = Side::new().active(ATTACKER).prizes([prize, PLAIN]);
        let opponent = Side::new().active(PLAIN).bench(PLAIN);
        let mut game = game(you, opponent, &[]);
        game.state_mut()
            .set_event_recording(crate::EventRecording::On);
        game.use_attack(0);
        game.decision();
        game.take_prize(0);
        let waiting = game.waiting();
        (game, waiting)
    };
    let (mut usual, waiting) = taken(PLAIN);
    assert_eq!(waiting.0, OPPONENT);
    let usual_events = usual.state_mut().take_events().view(OPPONENT);
    for prize in [LUCKY, BALL, TREASURE] {
        let (mut game, waiting) = taken(prize);
        assert_eq!(waiting, ASKED);
        assert_eq!(game.state().observe(OPPONENT).decision(), None);
        let hand = game.state().observe(OPPONENT);
        assert!(hand.player(YOU).hand().known().is_empty());

        let deck = |viewer: PlayerId| {
            let cards = game.state().cards().iter();
            let theirs = cards.filter(|card| card.owner() != viewer);
            theirs.map(|card| card.id()).collect::<Vec<_>>()
        };
        let mut rng = GameRng::from_seed([5; 32]);
        for viewer in PlayerId::ALL {
            let checked = check_information_set(game.state(), viewer, &deck(viewer), &mut rng);
            assert_eq!(checked, Checked::Ok);
        }
        let info = game.state().information_set(OPPONENT).unwrap();
        let mut world = info.determinize(&deck(OPPONENT), &mut rng).unwrap();
        let crate::StepResult::Decision(decision) = world.step() else {
            panic!("判断を待っている");
        };
        assert_eq!(decision.player(), OPPONENT);

        game.done();
        game.decision();
        let events = game.state_mut().take_events().view(OPPONENT);
        assert_eq!(events, usual_events);
        assert_eq!(
            game.state().observe(OPPONENT),
            usual.state().observe(OPPONENT)
        );
    }
}

/// 使ったカードは、両者に見える。
#[test]
fn a_used_prize_is_seen_by_both() {
    let mut game = after_two([BALL, PLAIN], PLAIN);
    let card = in_hand(&game, BALL);
    game.state_mut()
        .set_event_recording(crate::EventRecording::On);
    game.apply(Choice::Play { card });
    game.decision();
    let events = game.state_mut().take_events();
    for viewer in PlayerId::ALL {
        let used = |event: &Event| {
            matches!(event, Event::UsedOutsidePlay { from: UseFrom::Prize, card, .. }
                if card.id() == BALL)
        };
        assert!(events.view(viewer).iter().any(used));
    }
}

/// 2 枚とも使えるなら、使う順を選び、1 枚目の効果を終えてから、2 枚目を使うかを選ぶ（公式 Q&A のドリームボールと
/// ラッキー）。
#[test]
fn two_usable_prizes_are_used_one_after_the_other() {
    for ball_first in [true, false] {
        let mut game = after_two([LUCKY, BALL], PLAIN);
        assert_eq!(next(&mut game), ASKED);
        let play = Choice::Play {
            card: in_hand(&game, BALL),
        };
        let bonus = bonus(in_hand(&game, LUCKY));
        assert!(game.offers(play) && game.offers(bonus));
        let find = |game: &mut Game| {
            game.apply(play);
            assert!(matches!(next(game).1, DecisionKind::EffectChoice { .. }));
            let choice = game.decision().choices()[0];
            game.apply(choice);
        };
        if ball_first {
            find(&mut game);
            assert_eq!(next(&mut game), ASKED);
            assert!(!game.offers(play));
            game.apply(bonus);
            assert_eq!(next(&mut game).0, OPPONENT);
            assert_eq!(bench(&game), [PLAIN, LUCKY]);
        } else {
            game.apply(bonus);
            assert_eq!(next(&mut game), ASKED);
            assert!(!game.offers(bonus));
            find(&mut game);
            assert_eq!(next(&mut game).0, OPPONENT);
            assert_eq!(bench(&game), [LUCKY, PLAIN]);
        }
        assert_eq!(game.ids(YOU, Zone::Discard), [BALL]);
        assert!(game.ids(YOU, Zone::Hand).is_empty());
    }
}

/// ドリームボール 2 枚は、2 枚とも使える。1 枚目でベンチが埋まれば、2 枚目は使えない（公式 Q&A）。
#[test]
fn two_copies_can_both_be_used_while_the_bench_has_room() {
    for benched in [3, 4] {
        let you = Side::new().active(ATTACKER).prizes([BALL, BALL, PLAIN]);
        let you = (0..benched).fold(you, |side, _| side.bench(PLAIN));
        let mut game = game(you, Side::new().active(EX).bench(PLAIN), &[]);
        game.use_attack(0);
        game.decision();
        game.take_prize(0);
        game.decision();
        game.take_prize(0);
        let mut used = 0;
        while next(&mut game) == ASKED {
            let choice = game.decision().choices()[0];
            game.apply(choice);
            let choice = game.decision().choices()[0];
            game.apply(choice);
            used += 1;
        }
        assert_eq!(used, 5 - benched);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 2 - used);
        assert_eq!(bench(&game).len(), 5);
    }
}

/// エネルギーは、バトルポケモンにもベンチポケモンにもつけられる。手札からつけるのではないので、手札からつけられなく
/// する効果では止まらない（公式 Q&A のパッチルドン「かじかむうず」）。
#[test]
fn an_energy_taken_as_a_prize_can_be_attached() {
    for to_bench in [false, true] {
        let you = Side::new().active(ATTACKER).bench(PLAIN);
        let you = you.prizes([TREASURE, PLAIN]);
        let mut game = game(you, Side::new().active(PLAIN).bench(SEAL), &[]);
        game.use_attack(0);
        game.decision();
        game.take_prize(0);
        assert_eq!(next(&mut game), ASKED);
        let energy = in_hand(&game, TREASURE);
        let pokemon = |game: &Game| {
            if to_bench {
                game.bench(YOU, 0).clone()
            } else {
                game.active(YOU).clone()
            }
        };
        let to = pokemon(&game).card();
        game.apply(Choice::Attach { energy, to });
        assert_eq!(next(&mut game).0, OPPONENT);
        assert_eq!(pokemon(&game).energies(), [energy]);
        assert!(game.ids(YOU, Zone::Hand).is_empty());
    }
}

/// サイドをとるときのほかは、手札のドリームボールは使えない。
#[test]
fn the_item_cannot_be_played_from_the_hand() {
    let you = Side::new().active(ATTACKER).hand([BALL]).prizes([PLAIN]);
    let mut game = game(you, Side::new().active(PLAIN), &[]);
    let card = in_hand(&game, BALL);
    assert!(!game.offers(Choice::Play { card }));
}

/// 聞かれている途中で保存して読み込んでも、続きは同じになる。
#[test]
fn a_game_saved_while_asking_about_the_prizes_goes_on() {
    let mut game = after_two([BALL, TREASURE], PLAIN);
    let decision = game.decision();
    let saved = serde_json::to_value(game.state()).unwrap();
    for choice in decision.choices() {
        let mut kept = game.state().clone();
        let mut restored = GameState::restore(saved.clone(), game.catalog()).unwrap();
        for state in [&mut kept, &mut restored] {
            state.step();
            state.apply(*choice).unwrap();
            state.step();
            assert_eq!(state.check_invariants(), Ok(()));
        }
        let [kept, restored] = [kept, restored].map(|s| serde_json::to_value(s).unwrap());
        assert_eq!(kept, restored);
    }
}

/// 前の版で、サイドに置いたまま使うかを聞かれていた保存データも、続けられる。
#[test]
fn a_game_saved_by_an_older_version_goes_on() {
    use crate::knockout::KnockOutFrame;
    use crate::stack::Frame;
    for used in [true, false] {
        let you = Side::new().active(ATTACKER).prizes([LUCKY, PLAIN]);
        let mut game = game(you, Side::new().active(PLAIN), &[Tails]);
        game.decision();
        let card = lucky_prize(&game);
        let state = game.state_mut();
        let asking = Frame::KnockOut(KnockOutFrame::PrizeAbility {
            player: YOU,
            card,
            used: false,
        });
        state.interrupt_with(std::iter::once(asking));
        assert_eq!(next(&mut game), ASKED);
        game.apply(if used { bonus(card) } else { Choice::Done });
        game.decision();
        assert_eq!(bench(&game).len(), usize::from(used));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), usize::from(!used));
        assert_eq!(game.ids(YOU, Zone::Prizes), [PLAIN]);
    }
}

/// ベンチに空きが無いとき、オモテのサイドをとるとき、相手の番には使えない。
#[test]
fn the_ability_needs_room_a_face_down_prize_and_the_own_turn() {
    let you = || Side::new().active(ATTACKER).prizes([LUCKY, PLAIN]);
    let target = || Side::new().active(PLAIN).bench(PLAIN);
    let full = (0..5).fold(you(), |side, _| side.bench(PLAIN));
    let mut full = game(full, target(), &[]);
    full.use_attack(0);
    let mut face_up = game(you(), target(), &[]);
    let card = lucky_prize(&face_up);
    face_up.state_mut().turn_prize_face_up(card);
    face_up.use_attack(0);
    // 相手が、自分の番に、ワザで自分のポケモンをきぜつさせる。
    let mut theirs = game(you(), target(), &[]);
    theirs.end_turn();
    theirs.use_attack(1);
    for mut game in [full, face_up, theirs] {
        assert_eq!(next(&mut game), taking(1));
        game.take_prize(0);
        assert_ne!(next(&mut game), ASKED);
        assert!(game.ids(YOU, Zone::Hand).contains(&LUCKY));
        assert!(!bench(&game).contains(&LUCKY));
    }
}

/// 効果でとるときも使える。場の特性をなくす効果は、サイドの特性には働かない。
#[test]
fn a_prize_taken_by_an_effect_can_be_used() {
    let you = Side::new().active(PLAIN).hand([TAKE_ITEM]);
    let you = you.prizes([LUCKY, PLAIN, PLAIN]);
    let mut game = game(you, Side::new().active(SILENCER), &[Heads]);
    let card = lucky_prize(&game);
    game.play(TAKE_ITEM);
    game.decision();
    game.take_prize(0);
    assert_eq!(next(&mut game), ASKED);
    game.apply(bonus(card));
    // とる枚数は、もうとった 1 枚もふくむ。
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(0);
    assert_eq!(next(&mut game), (YOU, DecisionKind::MainAction));
    assert_eq!(bench(&game), [LUCKY]);
    assert_eq!(game.ids(YOU, Zone::Prizes), [PLAIN]);
}

/// 自分の番に、グッズでサイドの `prize` をとり、聞かれた場面。
fn asked_in_turn(prize: CardId, stadium: CardId, opponent: CardId, coins: &[CoinFace]) -> Game {
    let you = Side::new()
        .active(ATTACKER)
        .hand([TAKE_ITEM])
        .stadium(stadium);
    let you = you.prizes([prize, PLAIN, PLAIN]);
    let mut game = game(you, Side::new().active(opponent), coins);
    game.play(TAKE_ITEM);
    game.decision();
    game.take_prize(0);
    assert_eq!(next(&mut game), ASKED);
    game
}

const MAIN: (PlayerId, DecisionKind) = (YOU, DecisionKind::MainAction);

/// サイドから出したポケモンは、手札から出したことにならない。手札に加えてから出せば、手札から出したことになる。
#[test]
fn a_pokemon_entering_from_a_prize_does_not_come_from_the_hand() {
    for (prize, used, counters) in [(LUCKY, true, 0), (BALL, true, 0), (LUCKY, false, 2)] {
        let mut game = asked_in_turn(prize, SWAMP, PLAIN, &[Tails]);
        let card = in_hand(&game, prize);
        if !used {
            game.done();
            assert_eq!(next(&mut game), MAIN);
            game.apply(Choice::PlayBasic { card });
        } else if prize == LUCKY {
            game.apply(bonus(card));
        } else {
            game.apply(Choice::Play { card });
            let found = game.decision().choices()[0];
            game.apply(found);
        }
        assert_eq!(next(&mut game), MAIN);
        assert_eq!(
            game.bench(YOU, 0).damage_counters().0,
            counters,
            "{prize:?}"
        );
    }
}

/// サイドからつけるエネルギーは、手札からつけることにならず、つける前のコインも投げない。
#[test]
fn an_energy_taken_as_a_prize_is_not_attached_from_the_hand() {
    for used in [true, false] {
        let mut game = asked_in_turn(TREASURE, GRAVEYARD, FLIPPER, &[Heads]);
        let energy = in_hand(&game, TREASURE);
        let to = game.active(YOU).card();
        if !used {
            game.done();
            assert_eq!(next(&mut game), MAIN);
        }
        game.apply(Choice::Attach { energy, to });
        assert_eq!(next(&mut game), MAIN);
        let active = game.active(YOU);
        assert_eq!(active.energies(), [energy]);
        assert_eq!(active.damage_counters().0, if used { 0 } else { 2 });
        assert_eq!(game.coins_left(), usize::from(used));
    }
}

/// 入れ替えたサイドは、とったことにならないので使えない。
#[test]
fn a_swapped_prize_cannot_be_used() {
    for (item, to) in [(SWAP_ITEM, Zone::Hand), (SWAP_TOP_ITEM, Zone::Deck)] {
        for prize in [LUCKY, BALL, TREASURE] {
            let you = Side::new().active(PLAIN).bench(PLAIN).hand([item]);
            let mut game = game(you.prizes([prize]), Side::new().active(PLAIN), &[]);
            let card = lucky_prize(&game);
            game.play(item);
            while next(&mut game) != MAIN {
                assert_ne!(game.waiting(), ASKED);
                let first = game.decision().choices()[0];
                game.apply(first);
            }
            assert!(game.state().zones(YOU).contains(to, card), "{prize:?}");
            assert_eq!(game.ids(YOU, Zone::Prizes).len(), 1);
        }
    }
}

/// 最後のサイドなら、使っても使わなくても勝つ。
#[test]
fn the_last_prize_still_wins() {
    for used in [true, false] {
        let you = Side::new().active(ATTACKER).prizes([LUCKY]);
        let opponent = Side::new().active(PLAIN).bench(PLAIN);
        let mut game = game(you, opponent, &[Heads]);
        let card = lucky_prize(&game);
        game.use_attack(0);
        game.decision();
        game.take_prize(0);
        assert_eq!(next(&mut game), ASKED);
        game.apply(if used { bonus(card) } else { Choice::Done });
        assert_eq!(game.outcome(), Outcome::Win(YOU));
    }
}

/// ボールをとって使い、山札の `found` を出す。
fn find_with_ball(game: &mut Game, found: CardId) {
    assert_eq!(next(game), taking(1));
    game.take_prize(0);
    assert_eq!(next(game), ASKED);
    let card = in_hand(game, BALL);
    game.apply(Choice::Play { card });
    let choices = game.decision().choices().to_vec();
    let found = choices
        .into_iter()
        .find(|&choice| matches!(choice, Choice::Card(card) if game.id_of(card) == found));
    game.apply(found.unwrap());
}

/// 出したポケモンの特性で残り HP がなくなったポケモンもきぜつし、そのサイドもとってから、次のバトルポケモンを出す。
#[test]
fn a_pokemon_entering_from_a_prize_can_knock_out_others() {
    for item in [None, Some(KNOCK_ITEM), Some(TAKE_ITEM)] {
        let you = Side::new().active(ATTACKER).hand(item);
        let you = you.prizes([BALL, PLAIN, PLAIN]).deck([WEAKENER]);
        let opponent = Side::new()
            .active(PLAIN)
            .bench(pokemon(PLAIN).counters(6))
            .bench(ATTACKER)
            .bench(ATTACKER);
        let mut game = game(you, opponent, &[]);
        if let Some(item) = item {
            game.play(item);
        } else {
            game.use_attack(0);
        }
        find_with_ball(&mut game, WEAKENER);
        assert_eq!(next(&mut game), taking(1), "{item:?}");
        game.take_prize(0);
        assert_eq!(game.ids(YOU, Zone::Prizes), [PLAIN]);
        let mut chosen = 0;
        while next(&mut game).0 == OPPONENT && game.waiting().1 != DecisionKind::MainAction {
            let choice = game.decision().choices()[0];
            game.apply(choice);
            chosen += 1;
        }
        // 次のバトルポケモンを選ぶのは 1 回だけ。
        assert_eq!(chosen, usize::from(item != Some(TAKE_ITEM)), "{item:?}");
    }
}

/// とったボールを 2 枚続けて使い、そのたびに続けてきぜつしても、空いた側が次のバトルポケモンを 1 回ずつ選ぶ。
#[test]
fn two_balls_in_a_row_ask_for_each_new_active_once() {
    for (item, expected) in [
        (None, vec![OPPONENT]),
        (Some(KNOCK_ITEM), vec![OPPONENT]),
        (Some(KNOCK_BOTH_ITEM), vec![YOU, OPPONENT]),
    ] {
        let you = Side::new().active(ATTACKER).bench(ATTACKER).hand(item);
        let you = you.prizes([BALL, BALL, PLAIN, PLAIN]);
        // 1 匹目の特性で前者が、2 匹目で後者がきぜつする。
        let opponent = Side::new()
            .active(PLAIN)
            .bench(pokemon(PLAIN).counters(6))
            .bench(pokemon(ATTACKER).counters(11))
            .bench(ATTACKER)
            .bench(ATTACKER);
        let mut game = game(you.deck([WEAKENER; 2]), opponent, &[]);
        if let Some(item) = item {
            game.play(item);
        } else {
            game.use_attack(0);
        }
        let mut chosen = Vec::new();
        loop {
            let (player, kind) = next(&mut game);
            if kind == DecisionKind::MainAction {
                break;
            }
            if matches!(kind, DecisionKind::TakePrize { .. }) {
                game.take_prize(0);
            } else if kind == DecisionKind::TakenPrizes {
                let card = in_hand(&game, BALL);
                game.apply(Choice::Play { card });
                let choices = game.decision().choices().to_vec();
                let found = choices.into_iter().find(
                    |&choice| matches!(choice, Choice::Card(card) if game.id_of(card) == WEAKENER),
                );
                game.apply(found.unwrap());
            } else {
                assert!(matches!(kind, DecisionKind::NewActive { .. }), "{kind:?}");
                chosen.push(player);
                let first = game.decision().choices()[0];
                game.apply(first);
            }
        }
        chosen.sort_unstable();
        assert_eq!(chosen, expected, "{item:?}");
        assert_eq!(game.ids(YOU, Zone::Prizes), [PLAIN]);
        assert_eq!(game.state().zones(OPPONENT).field().count(), 2);
    }
}

/// 続けてきぜつして、とったサイドが最後なら勝つ。
#[test]
fn the_winner_is_judged_after_the_following_knock_outs() {
    let you = Side::new().active(ATTACKER).prizes([BALL, PLAIN]);
    let opponent = Side::new().active(PLAIN).bench(ATTACKER);
    let opponent = opponent.bench(pokemon(PLAIN).counters(6));
    let mut game = game(you.deck([WEAKENER]), opponent, &[]);
    game.use_attack(0);
    find_with_ball(&mut game, WEAKENER);
    assert_eq!(next(&mut game), taking(1));
    game.take_prize(0);
    assert_eq!(game.outcome(), Outcome::Win(YOU));
}

/// ベンチの上限を減らすポケモンが出たら、次のバトルポケモンを出す前に、ベンチを減らす。
#[test]
fn a_pokemon_entering_from_a_prize_can_shrink_the_bench() {
    let you = Side::new().active(ATTACKER).prizes([BALL, PLAIN]);
    let opponent = (0..5).fold(Side::new().active(PLAIN), |side, _| side.bench(ATTACKER));
    let mut game = game(you.deck([NARROW]), opponent, &[]);
    game.use_attack(0);
    find_with_ball(&mut game, NARROW);
    assert_eq!(
        next(&mut game),
        (OPPONENT, DecisionKind::TrimBench { count: 2 })
    );
    for _ in 0..2 {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert!(matches!(
        next(&mut game),
        (OPPONENT, DecisionKind::NewActive { .. })
    ));
    assert_eq!(game.state().zones(OPPONENT).bench().len(), 3);
}

/// サイドから出たポケモンの特性は、先に働いていた相手の特性より後になる（公式 Q&A のソーナンス）。
#[test]
fn an_ability_entering_from_a_prize_works_after_the_others() {
    let you = Side::new().active(ATTACKER).prizes([BALL, PLAIN]);
    let opponent = Side::new().active(PLAIN).bench(SILENCER);
    let mut game = game(you.deck([SILENCER]), opponent, &[]);
    game.use_attack(0);
    find_with_ball(&mut game, SILENCER);
    game.decision();
    let theirs = game
        .state()
        .zones(OPPONENT)
        .field()
        .next()
        .map(|p| p.card());
    assert_eq!(game.state().ability_order(), theirs.as_slice());
}

/// トラッシュするサイドもとり終えてから使う。使ってさらにとるサイドは、きぜつでとるものではないので、手札に加える。
#[test]
fn a_prize_is_used_after_the_discarded_ones_are_taken() {
    let you = Side::new().active(PLAIN).hand([KNOCK_TWO_ITEM]);
    let you = you.prizes([LUCKY, EX, LUCKY, BALL, PLAIN]);
    let opponent = Side::new().active(SMOKER).bench(PLAIN).bench(PLAIN);
    let mut game = game(you, opponent, &[Heads]);
    let card = lucky_prize(&game);
    let targets = [game.active(OPPONENT).card(), game.bench(OPPONENT, 0).card()];
    game.play(KNOCK_TWO_ITEM);
    for target in targets {
        game.choose(target);
    }
    for _ in 0..2 {
        assert_eq!(next(&mut game), taking(2));
        game.take_prize(0);
    }
    // トラッシュした EX と、手札に加える前のラッキー。
    assert_eq!(next(&mut game), ASKED);
    assert!(game.ids(YOU, Zone::Discard).contains(&EX));
    game.apply(bonus(card));
    assert_eq!(next(&mut game), taking(3));
    game.take_prize(1);
    assert_eq!(game.ids(YOU, Zone::Prizes), [LUCKY, PLAIN]);
    assert_eq!(bench(&game), [LUCKY]);
    // さらにとったカードも、使うかを聞かれる。
    assert_eq!(next(&mut game), ASKED);
    game.done();
    assert_eq!(game.ids(YOU, Zone::Hand), [BALL]);
}

/// ロストゾーンに置く効果も働いていれば、使えるカードでも、置き場所を選ぶだけ。同じ位置は 2 度選べない。
#[test]
fn a_usable_prize_waits_for_its_place_without_moving_the_others() {
    let you = Side::new().active(PLAIN).hand([KNOCK_TWO_ITEM]);
    let you = you.prizes([EX, LUCKY, TREASURE, PLAIN]);
    let opponent = Side::new().active(SMOKER).bench(SMOKER).bench(BLOCKER);
    let mut game = game(you, opponent, &[]);
    let prizes = game.state().zones(YOU).prizes().to_vec();
    let targets = [game.active(OPPONENT).card(), game.bench(OPPONENT, 0).card()];
    game.play(KNOCK_TWO_ITEM);
    for target in targets {
        game.choose(target);
    }
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(1);
    assert_eq!(next(&mut game), taking(2));
    let left = [0, 2, 3].map(Choice::PrizeSlot);
    assert_eq!(game.decision().choices(), left);
    assert_eq!(game.state().zones(YOU).prizes(), prizes);
    game.take_prize(2);
    for option in [1, 0] {
        assert!(matches!(
            next(&mut game).1,
            DecisionKind::EffectChoice { .. }
        ));
        game.choose_option(option);
    }
    assert_eq!(next(&mut game).0, OPPONENT);
    assert_eq!(game.ids(YOU, Zone::LostZone), [LUCKY]);
    assert!(game.ids(YOU, Zone::Discard).contains(&TREASURE));
    assert_eq!(game.ids(YOU, Zone::Prizes), [EX, PLAIN]);
}

/// ◇のカードはどちらを選んでもロストゾーンに置くので、置き場所を聞かない。
#[test]
fn the_place_of_a_prism_star_prize_is_not_asked() {
    for (first, asked) in [(PLAIN, true), (STAR, false)] {
        let you = Side::new().active(PLAIN).hand([KNOCK_TWO_ITEM]);
        let you = you.prizes([first, STAR, EX]);
        let opponent = Side::new().active(SMOKER).bench(SMOKER).bench(BLOCKER);
        let mut game = game(you, opponent, &[]);
        let targets = [game.active(OPPONENT).card(), game.bench(OPPONENT, 0).card()];
        game.play(KNOCK_TWO_ITEM);
        for target in targets {
            game.choose(target);
        }
        for slot in [1, 0] {
            assert_eq!(next(&mut game), taking(2));
            game.take_prize(slot);
        }
        let mut lost = vec![STAR];
        if asked {
            let source = game.state().zones(YOU).prizes()[0];
            assert!(matches!(next(&mut game).1,
                DecisionKind::EffectChoice { source: card, .. } if card == source));
            assert_eq!(game.id_of(source), PLAIN);
            game.choose_option(0);
            assert!(game.ids(YOU, Zone::Discard).contains(&PLAIN));
        } else {
            lost.push(STAR);
        }
        assert_eq!(next(&mut game).0, OPPONENT);
        assert_eq!(game.ids(YOU, Zone::LostZone), lost);
        assert_eq!(game.ids(YOU, Zone::Prizes), [EX]);
    }
}
