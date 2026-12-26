//! 「ベンチからバトル場に出たとき」「バトル場からベンチにもどったとき、1回使える」特性のテスト。根拠は公式
//! Q&A のテツノブジンex「タキオンビット」、ラティオス「ラスターアシスト」など。

use super::*;
use crate::catalog::{AbilityLimit, MovedPokemon, Whose};
use crate::decision::PendingDecision;
use crate::effect::SwitchReceiver;
use crate::state::GameState;

/// HP 100、にげるエネルギーは無い。バトル場に出たとき、相手のバトルポケモンにダメカンを 1 個のせる。
const ENTERS: CardId = CardId(1);
/// ベンチにもどったとき、相手のバトルポケモンにダメカンを 2 個のせる。
const RETURNS: CardId = CardId(2);
/// 自分の [`ENTERS`] がバトル場に出たとき、相手のバトルポケモンにダメカンを 4 個のせる。
const WATCHES: CardId = CardId(3);
/// HP 200。ワザは [`attacker`] の順。
const ATTACKER: CardId = CardId(4);
const PLAIN: CardId = CardId(5);
/// 相手のバトルポケモンをベンチポケモンと入れ替えるグッズ。
const PULL: CardId = CardId(6);
/// 自分の番の終わりに、このポケモンはきぜつする。
const FAINTS: CardId = CardId(7);
/// ポケモンチェックのたび、このポケモンはきぜつする。
const FAINTS_IN_CHECKUP: CardId = CardId(8);
/// バトル場で相手のワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを 3 個のせる。
const RETALIATES: CardId = CardId(9);

const HIT_AND_SWITCH: u8 = 0;
const FAINT: u8 = 1;

fn choose_and_switch(player: PlayerSpec) -> Effect {
    Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(player),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: Var(0),
        },
        Effect::Switch {
            player,
            with: Var(0),
            receiver: SwitchReceiver::Active,
        },
    ])
}

fn attacker(pokemon: TestPokemon) -> TestPokemon {
    pokemon
        .attack(&[], 90)
        .effect(choose_and_switch(PlayerSpec::You))
        .attack_without_damage(&[])
        .effect(knock_out_this())
}

fn knock_out_this() -> Effect {
    Effect::KnockOut {
        target: Target::This,
    }
}

fn hurt(count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(count),
    }
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp);
    let entered = |pokemon| DeclaredWhen::MovedToActive(pokemon);
    TestCatalog::new()
        .add_pokemon(
            ENTERS,
            basic(100).declared(entered(MovedPokemon::This), hurt(1)),
        )
        .add_pokemon(
            RETURNS,
            basic(100).declared(DeclaredWhen::MovedToBench, hurt(2)),
        )
        .add_pokemon(
            WATCHES,
            basic(100).declared(entered(MovedPokemon::OwnNamed(ENTERS)), hurt(4)),
        )
        .add_pokemon(ATTACKER, attacker(basic(200)))
        .add_pokemon(PLAIN, basic(100))
        .add_item(
            PULL,
            UseEffect::new(choose_and_switch(PlayerSpec::Opponent)),
        )
        .add_pokemon(
            RETALIATES,
            basic(200).trigger(
                TriggerWhen::DamagedInActiveByOpponent,
                Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: Expr::Const(3),
                },
            ),
        )
        .add_pokemon(
            FAINTS,
            basic(100).trigger(TriggerWhen::EndOfTurn(Whose::Own), knock_out_this()),
        )
        .add_pokemon(
            FAINTS_IN_CHECKUP,
            basic(100).trigger(TriggerWhen::Checkup, knock_out_this()),
        )
        .build()
}

fn game(you: Side, opponent: Side) -> Game {
    Scenario::new(cards())
        .turn(3)
        .you(you.prizes([PLAIN; 3]).deck([PLAIN; 6]))
        .opponent(opponent.prizes([PLAIN; 3]).deck([PLAIN; 6]))
        .build()
}

/// 使える特性を持つポケモン。
fn usable(game: &mut Game) -> Vec<CardId> {
    let decision = check_saved(game);
    let mut ids = Vec::new();
    for &choice in decision.choices() {
        if let Choice::UseAbility { pokemon, .. } = choice {
            ids.push(game.id_of(pokemon));
        }
    }
    ids
}

fn check_saved(game: &mut Game) -> PendingDecision {
    let decision = game.decision();
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, game.catalog()).unwrap(), state);
    decision
}

fn use_ability(game: &mut Game, id: CardId) {
    let choices = game.decision().choices().to_vec();
    let choice = choices.into_iter().find(
        |&choice| matches!(choice, Choice::UseAbility { pokemon, .. } if game.id_of(pokemon) == id),
    );
    game.apply(choice.unwrap());
}

fn switch(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    game.resolve(choose_and_switch(PlayerSpec::You));
    let benched = game.decision().choices()[0];
    game.apply(benched);
    game.decision();
}

/// 同じ入れ替えで使えるようになった特性は、好きな順にすべて使える。同じ番にもう一度出ても使えない。
#[test]
fn a_switch_opens_every_ability_once_a_turn() {
    for order in [[ENTERS, RETURNS, WATCHES], [WATCHES, ENTERS, RETURNS]] {
        let you = Side::new().active(RETURNS).bench(ENTERS).bench(WATCHES);
        let mut game = game(you, Side::new().active(ATTACKER));
        assert!(usable(&mut game).is_empty());
        switch(&mut game);
        for (used, &id) in order.iter().enumerate() {
            assert_eq!(usable(&mut game).len(), 3 - used);
            use_ability(&mut game, id);
        }
        assert!(usable(&mut game).is_empty());
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(7));
        // ENTERS がベンチにもどり、もう一度出る。RETURNS は、この番にもう使っている。
        switch(&mut game);
        switch(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), ENTERS);
        assert!(usable(&mut game).is_empty());
        // 次の自分の番なら、また使える。
        game.end_turn();
        game.end_turn();
        switch(&mut game);
        switch(&mut game);
        assert_eq!(usable(&mut game).len(), 3);
    }
}

/// ほかの行動を選ぶと、使わなかった機会は消える（上級ガイド p.53〜54）。
#[test]
fn another_action_closes_the_opportunity() {
    let you = Side::new().active(PLAIN).bench(ENTERS).hand([PLAIN]);
    let mut game = game(you, Side::new().active(ATTACKER));
    switch(&mut game);
    assert_eq!(usable(&mut game), [ENTERS]);
    let card = game.in_hand(YOU, PLAIN);
    game.apply(Choice::PlayBasic { card });
    assert!(usable(&mut game).is_empty());
}

/// 相手の番に入れ替えられても使えない（公式 Q&A のテツノブジンexとボスの指令）。
#[test]
fn a_move_in_the_opponents_turn_opens_nothing() {
    let you = Side::new().active(PLAIN).hand([PULL]);
    let mut game = game(you, Side::new().active(PLAIN).bench(ENTERS));
    game.play(PULL);
    let benched = game.bench(OPPONENT, 0).card();
    game.choose(benched);
    assert!(usable(&mut game).is_empty());
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(usable(&mut game).is_empty());
}

/// ワザの効果で入れ替わったときは、きぜつの処理の前に使う。相手がすでにきぜつするダメージでも同じ。
#[test]
fn an_attack_that_switches_lets_the_ability_be_used() {
    let you = || Side::new().active(ATTACKER).bench(ENTERS);
    let mut game = game(you(), Side::new().active(PLAIN).bench(PLAIN));
    game.use_attack(HIT_AND_SWITCH);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
    assert_eq!(usable(&mut game), [ENTERS]);
    let mut declined = Game::clone(&game);
    use_ability(&mut game, ENTERS);
    // 90 ダメージと合わせてきぜつする。
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));

    declined.done();
    assert_eq!(declined.waiting(), (OPPONENT, DecisionKind::MainAction));

    let hurt = pokemon(PLAIN).counters(1);
    let mut fatal = self::game(you(), Side::new().active(hurt).bench(PLAIN));
    fatal.use_attack(HIT_AND_SWITCH);
    let benched = fatal.bench(YOU, 0).card();
    fatal.choose(benched);
    assert_eq!(fatal.waiting(), (YOU, DecisionKind::DeclaredAbility));
    let mut used = Game::clone(&fatal);
    use_ability(&mut used, ENTERS);
    for mut game in [fatal, used] {
        if game.waiting().1 == DecisionKind::DeclaredAbility {
            game.done();
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
        // 特性を使っても、きぜつは、ワザのダメージによるものとしてまとめて確かめる。
        let view = game.state().observe(YOU);
        let [record] = view.player(OPPONENT).knock_outs() else {
            panic!("きぜつの記録が 1 つでない");
        };
        assert!(record.by_attack_damage());
    }
}

/// 相手の「ワザのダメージを受けたとき」の効果より先に使う（ガイドと Q&A に記述なし。C++ 版と同じ）。
#[test]
fn the_ability_is_used_before_effects_of_receiving_damage() {
    let you = Side::new().active(ATTACKER).bench(ENTERS);
    let mut game = game(you, Side::new().active(RETALIATES));
    game.use_attack(HIT_AND_SWITCH);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(0));
    use_ability(&mut game, ENTERS);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(3));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(10));
}

/// ワザできぜつしたあとに出したときも、番を終える前に使える（公式 Q&A のテツノブジンexとバケッチャ
/// 「とつげき」）。
#[test]
fn a_pokemon_sent_out_after_its_own_attack_can_use_it() {
    let you = Side::new().active(ATTACKER).bench(ENTERS);
    let mut game = game(you, Side::new().active(PLAIN));
    game.use_attack(FAINT);
    game.take_prize(0);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
    use_ability(&mut game, ENTERS);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 番の終わりの効果できぜつしたあとは使え、ポケモンチェックのあとは使えない（公式 Q&A のテツノブジンexと
/// ヒスイ ゾロアーク「はめつののろい」）。
#[test]
fn the_end_of_the_turn_counts_but_the_checkup_does_not() {
    for (active, usable) in [(FAINTS, true), (FAINTS_IN_CHECKUP, false)] {
        let you = Side::new().active(active).bench(ENTERS);
        let mut game = game(you, Side::new().active(PLAIN));
        game.end_turn();
        if active == FAINTS_IN_CHECKUP {
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::CheckupBefore));
            game.done();
        }
        game.take_prize(0);
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        let expected = if usable {
            (YOU, DecisionKind::DeclaredAbility)
        } else {
            (OPPONENT, DecisionKind::MainAction)
        };
        assert_eq!(game.waiting(), expected, "{active:?}");
    }
}

/// 自分の番が始まる前のポケモンチェックで出したポケモンの特性は、始まった番でも使えない。
#[test]
fn a_move_in_the_checkup_before_the_own_turn_opens_nothing() {
    let you = Side::new().active(PLAIN);
    let mut game = game(you, Side::new().active(FAINTS_IN_CHECKUP).bench(ENTERS));
    game.end_turn();
    while game.waiting().1 != DecisionKind::MainAction {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_eq!(game.waiting().0, OPPONENT);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), ENTERS);
    assert!(usable(&mut game).is_empty());
}

/// 番の中の行動として使う特性は、これまでどおり番に 1 回。
#[test]
fn the_limit_of_activated_abilities_is_unchanged() {
    const ACTIVE: CardId = CardId(20);
    let limit = AbilityLimit::OncePerTurn;
    let pokemon = TestPokemon::basic(EnergyType::Colorless, 100);
    let catalog = TestCatalog::new()
        .add_pokemon(
            ACTIVE,
            pokemon.activated_ability("のせる", limit, UseEffect::new(hurt(1))),
        )
        .build();
    let side = || {
        Side::new()
            .active(ACTIVE)
            .prizes([ACTIVE])
            .deck([ACTIVE; 3])
    };
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(side())
        .opponent(side())
        .build();
    assert_eq!(usable(&mut game), [ACTIVE]);
    use_ability(&mut game, ACTIVE);
    assert!(usable(&mut game).is_empty());
}

/// いちばん上のカードが替わったら、前のカードで得た機会は使えない。新しいカードの同じ番号の特性は、別のもの。
#[test]
fn an_opportunity_belongs_to_the_card_that_got_it() {
    const REPLACED: CardId = CardId(20);
    const REPLACING: CardId = CardId(21);
    let basic = || TestPokemon::basic(EnergyType::Colorless, 100);
    let replace = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Deck,
            },
            filter: CardFilter::SameName(REPLACING),
            store: Var(0),
        },
        Effect::ReplaceCard {
            card: Var(0),
            pokemon: Target::This,
        },
    ]);
    let to_bench = DeclaredWhen::MovedToBench;
    let catalog = TestCatalog::new()
        .add_pokemon(
            REPLACED,
            basic()
                .declared(to_bench, replace)
                .declared(to_bench, hurt(1)),
        )
        .add_pokemon(
            REPLACING,
            basic()
                .declared(to_bench, hurt(2))
                .declared(to_bench, hurt(3)),
        )
        .add_pokemon(PLAIN, basic())
        .build();
    let side = |side: Side| side.prizes([PLAIN]).deck([PLAIN, REPLACING, PLAIN]);
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(side(Side::new().active(REPLACED).bench(PLAIN)))
        .opponent(side(Side::new().active(PLAIN)))
        .build();
    switch(&mut game);
    assert_eq!(usable(&mut game), [REPLACED; 2]);
    use_ability(&mut game, REPLACED);
    assert!(usable(&mut game).is_empty());
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), REPLACING);
}
