//! ワザのダメージを受ける側の効果（受けないかを決めるコイン、残り HP 10 で残る効果）と、受けたダメージの記録、
//! 相手の効果を受けない特性のテスト。

use super::*;
use crate::applied::{AppliedKind, Duration};
use crate::catalog::{
    ContinuousEffect, DamageCondition, FieldFilter, Passive, PassiveCondition, Position,
    Recipients, TriggerWhen, UseEffect, Whose,
};
use crate::config::{ChanceMode, GameConfig};
use crate::damage::DamageSpec;
use crate::effect::{
    CardFilter, CardSource, Cond, Destination, Expr, PlayerSpec, PokemonFilter, PokemonGroup,
    Selection, Target, Var,
};
use crate::rng::CoinFace::{Heads, Tails};
use crate::testing::PokemonSpec;

/// 相手のバトルポケモンに 60 ダメージのワザを持つ。HP 200。
const USER: CardId = CardId(1);
/// ワザを受けるポケモン。HP 100。特性はテストごとに決める。
const TARGET: CardId = CardId(2);
/// HP 100。
const OTHER: CardId = CardId(3);
const TOOL: CardId = CardId(4);
const STADIUM: CardId = CardId(5);
const ENERGY: CardId = CardId(6);
const ITEM: CardId = CardId(7);

const TARGETS: Target = Target::Active(PlayerSpec::Opponent);

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn plain() -> TestPokemon {
    TestPokemon::basic(COLORLESS, 100)
}

fn place(target: Target, count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(count),
    }
}

/// 10 と、最後の相手の番に受けたダメージの合計を与える。
fn payback() -> DamageSpec {
    let taken = Box::new(Expr::AttackDamageTaken(Target::This));
    let taken = Expr::Mul(taken, Box::new(Expr::Const(10)));
    let damage = Expr::Add(Box::new(Expr::Const(10)), Box::new(taken));
    DamageSpec::new(TARGETS, damage)
}

/// 1 番目のワザを使い、次の判断まで進める。
fn attack(game: &mut Game) {
    game.use_attack(0);
    game.decision();
}

/// `target` の特性と、`tool` のどうぐ、`stadium` のスタジアムの場面。`user` のワザで `target` を攻撃する。
struct Setup {
    user: TestPokemon,
    target: Vec<Passive>,
    tool: Vec<Passive>,
    stadium: Vec<Passive>,
}

impl Setup {
    fn new(target: impl IntoIterator<Item = Passive>) -> Self {
        Self {
            user: TestPokemon::basic(FIRE, 200).attack(&[], 60),
            target: target.into_iter().collect(),
            tool: Vec::new(),
            stadium: Vec::new(),
        }
    }

    fn game(self, active: PokemonSpec, coins: &[CoinFace]) -> Game {
        let game = self.scenario(active).coins(coins.iter().copied());
        game.build()
    }

    fn scenario(self, active: PokemonSpec) -> Scenario {
        let target = if self.target.is_empty() {
            plain()
        } else {
            plain().ability(self.target)
        };
        let cards = TestCatalog::new()
            .add_pokemon(USER, self.user)
            .add_pokemon(TARGET, target.attack(&[], 0).damage([payback()]))
            .add_pokemon(OTHER, plain().attack(&[], 10))
            .add_tool(TOOL, self.tool)
            .add_stadium(STADIUM, self.stadium)
            .add_energy(ENERGY, FIRE)
            .add_item(
                ITEM,
                UseEffect::new(place(Target::Field(PlayerSpec::Opponent), 1)),
            )
            .build();
        let side = || Side::new().deck([OTHER; 5]).prizes([OTHER; 3]);
        let you = side()
            .active(USER)
            .bench(USER)
            .hand([ITEM])
            .stadium(STADIUM);
        Scenario::new(cards)
            .turn(3)
            .you(you)
            .opponent(side().active(active).bench(OTHER))
    }
}

/// なめらかコート：ダメージを受けるたび必ず投げ、オモテなら受けない。受けていなければ「受けたとき」も働かない。
#[test]
fn a_coin_decides_whether_the_damage_is_received() {
    for (coins, expected) in [([Heads], 0), ([Tails], 6)] {
        let mut game = Setup::new([this(ContinuousEffect::AvoidAttackDamageOnHeads)])
            .game(TARGET.into(), &coins);
        attack(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(expected));
        assert_eq!(game.coins_left(), 0);
        // 次の相手の番に、受けたダメージとして数える。
        let view = game.state().observe(OPPONENT);
        let active = view.player(OPPONENT).active().unwrap().this_turn();
        assert_eq!(active.attack_damage_taken(), DamageCounters(expected));
    }
    // 特性が 2 つなら、オモテが出るまで 1 回ずつ投げる。
    let twice = [ContinuousEffect::AvoidAttackDamageOnHeads; 2].map(this);
    let mut game = Setup::new(twice.clone()).game(TARGET.into(), &[Tails, Heads]);
    attack(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(game.coins_left(), 0);
    let mut game = Setup::new(twice).game(TARGET.into(), &[Heads, Heads]);
    attack(&mut game);
    assert_eq!(game.coins_left(), 1);
}

/// もう受けないと決まっているときと、「相手のバトルポケモンにかかっている効果を計算しない」ワザでは投げない。
#[test]
fn the_dodge_coin_is_not_flipped_when_it_cannot_matter() {
    let dodge = this(ContinuousEffect::AvoidAttackDamageOnHeads);
    let none = this(ContinuousEffect::NoAttackDamage(
        crate::catalog::DamageCondition::Always,
    ));
    let mut game = Setup::new([dodge.clone(), none]).game(TARGET.into(), &[Heads]);
    attack(&mut game);
    assert_eq!(
        (game.coins_left(), game.damage_counters(OPPONENT).0),
        (1, 0)
    );

    let ignoring = Setup {
        user: TestPokemon::basic(FIRE, 200)
            .attack(&[], 60)
            .damage([DamageSpec::new(TARGETS, Expr::Const(60)).ignoring_effects()]),
        ..Setup::new([dodge])
    };
    let mut game = ignoring.game(TARGET.into(), &[Heads]);
    attack(&mut game);
    assert_eq!(
        (game.coins_left(), game.damage_counters(OPPONENT).0),
        (1, 6)
    );
}

/// こんじょう：きぜつするダメージのときだけ投げ、オモテなら残り HP 10 で残る。
#[test]
fn a_coin_decides_whether_a_lethal_attack_is_survived() {
    let survive = || Setup::new([this(ContinuousEffect::SurviveAttackOnHeads)]);
    let mut game = survive().game(TARGET.into(), &[Heads]);
    attack(&mut game);
    assert_eq!(
        (game.coins_left(), game.damage_counters(OPPONENT).0),
        (1, 6)
    );

    let hurt = || pokemon(TARGET).counters(5);
    let mut game = survive().game(hurt(), &[Heads]);
    attack(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(9));
    // 受けたダメージは、のったダメカンではなく計算した 60。
    let view = game.state().observe(YOU);
    let taken = view.player(OPPONENT).active().unwrap().this_turn();
    assert_eq!(taken.attack_damage_taken(), DamageCounters(6));

    let mut game = survive().game(hurt(), &[Tails]);
    attack(&mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
}

/// コインの結果を外から与えるときも、同じところで待つ。
#[test]
fn the_receivers_coins_can_be_given_from_outside() {
    for heads in [true, false] {
        let dodge = this(ContinuousEffect::AvoidAttackDamageOnHeads);
        let mut game = Setup::new([dodge])
            .scenario(TARGET.into())
            .config(GameConfig {
                chance: ChanceMode::External,
                ..GameConfig::default()
            })
            .build();
        game.use_attack(0);
        let StepResult::Chance(_) = game.step() else {
            panic!("コインを待っていない");
        };
        let saved = serde_json::to_value(game.state()).unwrap();
        assert_eq!(
            &GameState::restore(saved, game.catalog()).unwrap(),
            game.state()
        );
        let outcome = if heads {
            crate::decision::ChanceOutcome::Heads
        } else {
            crate::decision::ChanceOutcome::Tails
        };
        game.state_mut().apply_chance(outcome).unwrap();
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT).0, if heads { 0 } else { 6 });
    }
}

/// サバイブギプス：まんたんのときだけ残り、そのあとトラッシュする。特性で残るなら働かない。
#[test]
fn a_survival_tool_is_discarded_after_saving_its_holder() {
    let setup = |target: Vec<Passive>| Setup {
        user: TestPokemon::basic(FIRE, 200).attack(&[], 120),
        tool: vec![this(ContinuousEffect::SurviveAttackThenDiscard)],
        ..Setup::new(target)
    };
    let holder = || pokemon(TARGET).tools([TOOL]);
    let mut game = setup(vec![]).game(holder(), &[]);
    attack(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(9));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [TOOL]);

    let mut game = setup(vec![]).game(holder().counters(1), &[]);
    attack(&mut game);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));

    // 特性のコインがオモテなら、どうぐは残る。ウラなら、どうぐが働く。
    for (coin, left) in [(Heads, 1), (Tails, 0)] {
        let coins = this(ContinuousEffect::SurviveAttackOnHeads);
        let mut game = setup(vec![coins]).game(holder(), &[coin]);
        attack(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(9));
        assert_eq!(game.active(OPPONENT).tools().len(), left);
    }
}

/// HP がまんたんなら、残り HP 10 で残る特性。
fn sturdy() -> Passive {
    this(ContinuousEffect::SurviveAttack {
        full_hp: true,
        when: DamageCondition::OpponentsPokemon,
    })
}

/// 残ったことは、ワザの途中で保存しても残る。そのあと最大 HP が下がっても、残り HP 10 で残る（公式 Q&A の
/// トドロクツキex「カラミティストーム」）。
#[test]
fn a_survivor_is_kept_after_saving_in_the_middle_of_the_attack() {
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    let (chosen, stadium) = (Var(0), Var(1));
    let discard_stadium = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: chosen,
        },
        Effect::CollectCards {
            from: CardSource::Stadium,
            filter: CardFilter::Any,
            store: stadium,
        },
        Effect::MoveCards {
            cards: stadium,
            to: Destination::Discard,
        },
    ]);
    let setup = Setup {
        user: TestPokemon::basic(FIRE, 200)
            .attack(&[], 130)
            .effect(discard_stadium),
        stadium: vec![Passive::new(everyone, ContinuousEffect::MaxHp(30))],
        ..Setup::new([sturdy()])
    };
    let mut game = setup.game(TARGET.into(), &[]);
    attack(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(12));
    let saved = serde_json::to_value(game.state()).unwrap();
    assert!(saved.to_string().contains("survivors"));
    let restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    *game.state_mut() = restored;
    let first = game.decision().choices()[0];
    game.apply(first);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(9));
}

/// 残ったポケモンの最大 HP が、きぜつの処理の中で下がれば、続けてきぜつする（公式の記述なし）。
#[test]
fn a_survivor_is_knocked_out_when_its_max_hp_drops_in_the_knock_out_process() {
    const BOOSTER: CardId = CardId(8);
    let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    let boost = Passive::new(own, ContinuousEffect::MaxHp(40));
    let everyone = Target::Field(PlayerSpec::Opponent);
    let user = TestPokemon::basic(FIRE, 200)
        .attack(&[], 140)
        .damage([DamageSpec::new(everyone, Expr::Const(140))]);
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain().ability([sturdy()]))
        .add_pokemon(BOOSTER, plain().ability([boost]))
        .add_pokemon(OTHER, TestPokemon::basic(COLORLESS, 300))
        .build();
    let side = || Side::new().deck([OTHER; 5]).prizes([OTHER; 3]);
    let game = |bench: CardId| {
        let mut game = Scenario::new(cards.clone())
            .turn(3)
            .you(side().active(USER))
            .opponent(side().active(TARGET).bench(OTHER).bench(bench))
            .build();
        attack(&mut game);
        game
    };
    let mut boosted = game(BOOSTER);
    assert_eq!(
        boosted.waiting(),
        (YOU, DecisionKind::TakePrize { count: 2 })
    );
    let discard = boosted.ids(OPPONENT, Zone::Discard);
    assert!(discard.contains(&TARGET) && discard.contains(&BOOSTER));
    // 最大 HP が変わらなければ、残る。
    assert_eq!(game(OTHER).damage_counters(OPPONENT), DamageCounters(9));
}

/// パンツァーホーン：前の相手の番に受けたダメージは、回復しても、ベンチにもどっても変わらず、次の番には残らない。
#[test]
fn damage_taken_in_the_opponents_last_turn_is_remembered() {
    let taken = |game: &Game, zone| {
        let view = game.state().observe(YOU);
        let side = view.player(OPPONENT);
        let pokemon = match zone {
            Zone::Bench => &side.bench()[0],
            Zone::Active
            | Zone::Deck
            | Zone::Hand
            | Zone::Discard
            | Zone::Prizes
            | Zone::Stadium
            | Zone::Playing
            | Zone::LostZone => side.active().unwrap(),
        };
        let turn = pokemon.this_turn();
        // バトル場で受けたことは、ベンチにもどっても変わらない。
        assert_eq!(turn.damaged_in_active(), turn.attack_damage_taken().0 > 0);
        turn.attack_damage_taken().0
    };
    let mut game = Setup::new([]).game(TARGET.into(), &[]);
    let target = game.active(OPPONENT).card();
    attack(&mut game);
    game.state_mut().heal(target, DamageCounters(6)).unwrap();
    let other = game.bench(OPPONENT, 0).card();
    for card in [other, target] {
        game.state_mut().switch_active(OPPONENT, card).unwrap();
        assert_eq!(
            taken(&game, Zone::Active),
            if card == target { 6 } else { 0 }
        );
        assert_eq!(
            taken(&game, Zone::Bench),
            if card == target { 0 } else { 6 }
        );
    }
    // 10 と、受けた 60。
    attack(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(7));
    game.end_turn();
    attack(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(8));
}

/// バトルコロシアム：相手のワザと特性のダメカンだけがのらない。
#[test]
fn counters_from_the_opponents_effects_can_be_prevented() {
    let bench = Recipients::Field(FieldFilter::new(Whose::Both, Position::Bench));
    let setup = || Setup {
        stadium: vec![Passive::new(
            bench,
            ContinuousEffect::NoCountersFromOpponents,
        )],
        ..Setup::new([])
    };
    let mut game = setup().game(TARGET.into(), &[]);
    game.resolve(Effect::seq([
        place(Target::Field(PlayerSpec::Opponent), 2),
        place(Target::Field(PlayerSpec::You), 3),
    ]));
    game.decision();
    let counters = |game: &Game, player| {
        (
            game.damage_counters(player).0,
            game.bench(player, 0).damage_counters().0,
        )
    };
    assert_eq!(counters(&game, OPPONENT), (2, 0));
    // 自分の効果のダメカンはのる。
    assert_eq!(counters(&game, YOU), (3, 3));
    // トレーナーズのダメカンはのる。
    game.play(ITEM);
    game.decision();
    assert_eq!(counters(&game, OPPONENT), (3, 1));
}

/// ばけがくれ：相手のワザと特性の効果を受けない。ダメージ、トレーナーズ、自分の効果は受ける。
#[test]
fn a_pokemon_can_be_immune_to_the_opponents_attacks_and_abilities() {
    let hidden = this(ContinuousEffect::NoOpponentsEffects);
    let mut game = Setup::new([hidden]).game(TARGET.into(), &[]);
    let target = game.active(OPPONENT).card();
    let from = |game: &mut Game, origin: Origin| {
        let effect = place(TARGETS, 1);
        let frame = crate::effect::EffectFrame::new(game.state(), effect, origin).unwrap();
        let frames = [Frame::Effect(frame)].into_iter();
        game.state_mut().interrupt_with(frames);
        game.decision();
        game.damage_counters(OPPONENT).0
    };
    let user = game.active(YOU).card();
    assert_eq!(from(&mut game, Origin::Attack(user)), 0);
    assert_eq!(from(&mut game, Origin::Ability(user)), 0);
    game.play(ITEM);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT).0, 1);
    // 自分のワザで自分にのせるダメカンは防がない。
    let own = crate::effect::EffectFrame::new(
        game.state(),
        place(Target::This, 1),
        Origin::Attack(target),
    );
    let frames = [Frame::Effect(own.unwrap())].into_iter();
    game.state_mut().interrupt_with(frames);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT).0, 2);
    attack(&mut game);
    assert_eq!(game.damage_counters(OPPONENT).0, 8);
}

/// 相手の特性による継続効果も受けない。自分がなくなっていれば受ける。
#[test]
fn immunity_covers_the_opponents_passive_abilities() {
    let everyone = Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any));
    let shrinks = Passive::new(everyone, ContinuousEffect::MaxHp(-30));
    let game = |stadium: Vec<Passive>, immunity| {
        let setup = Setup {
            user: TestPokemon::basic(FIRE, 200).ability([shrinks.clone()]),
            stadium,
            ..Setup::new([this(immunity)])
        };
        setup.game(TARGET.into(), &[])
    };
    let max_hp = |game: &Game, card| game.state().max_hp(card).unwrap().0;
    for immunity in [
        ContinuousEffect::NoOpponentsEffects,
        ContinuousEffect::NoOpponentsAbilityEffects,
    ] {
        let shown = game(vec![], immunity);
        assert_eq!(max_hp(&shown, shown.active(OPPONENT).card()), 100);
        // ベンチの USER も同じ特性を持つので、2 匹ぶん。
        assert_eq!(max_hp(&shown, shown.bench(OPPONENT, 0).card()), 40);

        let only_target = FieldFilter::new(Whose::Opponent, Position::Active);
        let negates = Passive::new(
            Recipients::Field(only_target),
            ContinuousEffect::NegateAbilities,
        );
        let shown = game(vec![negates], immunity);
        assert_eq!(max_hp(&shown, shown.active(OPPONENT).card()), 40);
    }
}

/// 「おたがいのダメカンは、別のポケモンにのせ替えられない」。
#[test]
fn counters_that_cannot_move_stay() {
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    let stay = Passive::new(everyone, ContinuousEffect::CountersCannotMove);
    let mut game = Setup::new([stay]).game(pokemon(TARGET).counters(3), &[]);
    let removed = crate::effect::Var(0);
    game.resolve(Effect::seq([
        Effect::RemoveDamageCounters {
            target: TARGETS,
            count: Expr::Const(2),
            store: removed,
        },
        Effect::PlaceDamageCounters {
            target: Target::This,
            count: Expr::Count(removed),
        },
    ]));
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT).0, 3);
    assert_eq!(game.damage_counters(YOU).0, 0);
}

/// 宣言したワザに必要なエネルギーと比べる。増減する効果も反映する。
#[test]
fn energies_beyond_the_attacks_cost_are_counted() {
    let bonus = Expr::Mul(
        Box::new(Expr::Holds(Box::new(Cond::EnergiesOverCost(2)))),
        Box::new(Expr::Const(40)),
    );
    let user = || {
        let damage = Expr::Add(Box::new(Expr::Const(10)), Box::new(bonus.clone()));
        TestPokemon::basic(FIRE, 200)
            .attack(&[FIRE], 10)
            .damage([DamageSpec::new(TARGETS, damage)])
    };
    for (energies, more, expected) in [(2, 0, 1), (3, 0, 5), (3, 1, 1), (4, 1, 5)] {
        let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
        let setup = Setup {
            user: user(),
            stadium: vec![Passive::new(own, ContinuousEffect::AttackCost(more))],
            ..Setup::new([])
        };
        let mut game = setup.game(TARGET.into(), &[]);
        let user = game.active(YOU).card();
        for _ in 0..energies {
            let energy = game.state_mut().add_card_to_deck(ENERGY, YOU);
            let deck = Location::new(YOU, Zone::Deck);
            game.state_mut().attach_energy(energy, deck, user).unwrap();
        }
        attack(&mut game);
        assert_eq!(
            game.damage_counters(OPPONENT).0,
            expected,
            "{energies} {more}"
        );
    }
}

/// 出来事のポケモンと、受けたダメージのぶん（ほうふく）。残り HP より多くても、受けたぶんを数える。
#[test]
fn a_trigger_can_read_the_damage_received() {
    let revenge = Effect::PlaceDamageCounters {
        target: Target::AttackUser,
        count: Expr::CountersReceived,
    };
    let user = TestPokemon::basic(FIRE, 200).attack(&[], 130);
    let target = plain().trigger(TriggerWhen::DamagedByOpponent, revenge);
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, target)
        .add_pokemon(OTHER, plain())
        .build();
    let side = |active| Side::new().active(active).bench(OTHER).prizes([OTHER; 3]);
    let mut game = Scenario::new(cards)
        .you(side(USER))
        .opponent(side(TARGET))
        .build();
    attack(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(13));
}

/// かけた効果で、トラッシュの名前の条件が変わる。
#[test]
fn a_passive_can_depend_on_a_name_in_the_discard_pile() {
    let part = crate::ids::NamePartId(0);
    let cheap = this(ContinuousEffect::AttackCostBecomes {
        attack: AttackIndex(0),
        energy_type: COLORLESS,
        count: 1,
    });
    let cheap = cheap.only_while(PassiveCondition::Discarded(Whose::Opponent, part));
    let user = TestPokemon::basic(FIRE, 200)
        .attack(&[FIRE, WATER, COLORLESS], 60)
        .ability([cheap]);
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain())
        .add_pokemon(OTHER, plain())
        .name_part(OTHER, part)
        .add_energy(ENERGY, FIRE)
        .build();
    for (mine, theirs, usable) in [(OTHER, TARGET, false), (TARGET, OTHER, true)] {
        let active = pokemon(USER).energies([ENERGY]);
        let mut game = Scenario::new(Arc::clone(&cards))
            .you(Side::new().active(active).discard([mine]))
            .opponent(Side::new().active(TARGET).discard([theirs]))
            .build();
        assert_eq!(game.offered_attacks() == [0], usable);
        // 決まった個数は、増えない。
        let card = game.active(YOU).card();
        let more = AppliedKind::Continuous(ContinuousEffect::AttackCost(1));
        let origin = Origin::Attack(card);
        let state = game.state_mut();
        let duration = Duration::WhileInPlay;
        state
            .apply_effect(card, more, duration, origin, YOU)
            .unwrap();
        assert_eq!(game.offered_attacks() == [0], usable);
    }
}
