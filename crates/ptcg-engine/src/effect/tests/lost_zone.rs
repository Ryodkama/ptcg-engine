//! ロストゾーンのテスト。

use super::*;
use crate::catalog::{
    ContinuousEffect, FieldFilter, KnockOutCondition, Passive, PassiveCondition, Position,
    Provides, Recipients, SpecialEnergyDef, Trigger, TriggerPokemon, TriggerWhen, UseCost,
    UseEffect, Whose,
};
use crate::damage::DamageCounters;
use crate::decision::NewActiveReason;
use crate::ids::AttackIndex;
use crate::testing::{OPPONENT, pokemon};
use crate::trigger::TriggerTiming;

/// ワザ「10」と「自分のエネルギーをすべてロストゾーンに置く」を持つ。
const USER: CardId = CardId(101);
/// 山札からトラッシュされると、山札を 1 枚引く。
const BURR: CardId = CardId(102);
/// きぜつしたら、手札にもどす。
const RETURNER: CardId = CardId(103);
/// 相手がとるサイドを、ロストゾーンに置かせる。
const BLOCKER: CardId = CardId(104);
/// 自分のロストゾーンに 4 枚以上あれば、ワザのエネルギーがいらない。
const FREE: CardId = CardId(105);
/// きぜつしたら手札にもどすが、その前に自分で場を離れる。
const LEAVER: CardId = CardId(106);
const TOOL: CardId = CardId(110);
/// このカードをつけているポケモンのワザでトラッシュされたら、つけなおす。
const BOOMERANG: CardId = CardId(111);
/// 手札を 1 枚ロストゾーンに置いて使い、自分のロストゾーンの枚数ぶん引く。
const LOSER: CardId = CardId(112);
/// きぜつしたポケモンを、ロストゾーンに置く。
const CITY: CardId = CardId(113);
/// 手札を 1 枚トラッシュして使い、1 枚引く。
const DISCARDER: CardId = CardId(114);

const ATTACK: Choice = Choice::Attack {
    attack: AttackIndex(0),
};

fn lost_cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp);
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    let this = |effect| Passive::new(Recipients::This, effect);
    let boomerang = SpecialEnergyDef {
        triggers: vec![Trigger {
            when: TriggerWhen::DiscardedByHoldersAttack(None),
            effect: draw(1),
        }],
        ..SpecialEnergyDef::new(Provides::Type(EnergyType::Colorless), 1)
    };
    catalog()
        .add_pokemon(
            USER,
            basic(100)
                .attack(&[], 10)
                .attack_without_damage(&[])
                .effect(lose_all(CardSource::Attached(Target::This))),
        )
        .add_pokemon(
            BURR,
            basic(60).trigger(TriggerWhen::DiscardedFromDeckByOpponent, draw(1)),
        )
        .add_pokemon(
            RETURNER,
            basic(10).ability([this(ContinuousEffect::KnockedOutToHand(
                KnockOutCondition::Any,
            ))]),
        )
        .add_pokemon(
            LEAVER,
            basic(10)
                .ability([this(ContinuousEffect::KnockedOutToHand(
                    KnockOutCondition::Any,
                ))])
                .trigger(
                    TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::Any,
                    },
                    Effect::LosePokemon {
                        target: Target::This,
                        card_only: false,
                    },
                ),
        )
        .add_pokemon(
            BLOCKER,
            basic(10).ability([Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::PrizesToLostZone,
            )]),
        )
        .add_pokemon(
            FREE,
            basic(60)
                .attack(&[EnergyType::Fire; 3], 10)
                .ability([this(ContinuousEffect::NoAttackCost)
                    .only_while(PassiveCondition::OwnLostZoneAtLeast(4))]),
        )
        .add_tool(TOOL, [])
        .add_special_energy_def(BOOMERANG, boomerang)
        .add_item(
            LOSER,
            UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: lost(PlayerSpec::You),
            })
            .cost(UseCost::LoseFromHand { count: 1 }),
        )
        .add_item(
            DISCARDER,
            UseEffect::new(draw(1)).cost(UseCost::discard_from_hand(1)),
        )
        .add_stadium(
            CITY,
            [Passive::new(
                everyone,
                ContinuousEffect::KnockedOutToLostZone,
            )],
        )
        .build()
}

fn lost(player: PlayerSpec) -> Expr {
    Expr::CardsIn {
        player,
        zone: CardZone::LostZone,
    }
}

fn draw(count: u16) -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(count),
    }
}

fn lose_all(from: CardSource) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::LostZone,
        },
    ])
}

fn game(you: Side, opponent: Side) -> Game {
    let side = |side: Side| side.prizes([FIRE_ENERGY; 6]).deck([OTHER; 5]);
    Scenario::new(lost_cards())
        .turn(3)
        .you(side(you))
        .opponent(side(opponent))
        .build()
}

/// ロストゾーンは両者に見え、保存しても残る。使っていない対戦の保存データは、前の版と同じ形になる。
#[test]
fn the_lost_zone_is_public_and_saved() {
    let you = Side::new().active(MON).lost_zone([OTHER, TOOL]);
    let game = game(you, Side::new().active(MON));
    for viewer in PlayerId::ALL {
        let view = game.state().observe(viewer);
        let ids = view.player(YOU).lost_zone().iter().map(|card| card.id());
        assert_eq!(ids.collect::<Vec<_>>(), [OTHER, TOOL]);
        assert!(view.player(OPPONENT).lost_zone().is_empty());
    }
    let saved = serde_json::to_value(game.state()).unwrap();
    let players = saved["core"]["board"]["players"].as_array();
    let players = players.or_else(|| saved["players"].as_array()).unwrap();
    assert!(players[0].get("lost_zone").is_some());
    assert!(players[1].get("lost_zone").is_none());
    let deserializer = serde_json::to_string(&saved).unwrap();
    let mut deserializer = serde_json::Deserializer::from_str(&deserializer);
    let restored = crate::state::GameState::restore(&mut deserializer, lost_cards()).unwrap();
    assert_eq!(restored.zones(YOU), game.state().zones(YOU));
}

/// ロストゾーンに置くのは、トラッシュではない。「ワザの効果でトラッシュされたなら」は働かない（公式 Q&A の
/// ギラティナVSTAR「ロストインパクト」とブーメランエネルギー）。
#[test]
fn losing_an_energy_is_not_discarding_it() {
    let you = Side::new().active(pokemon(USER).energies([BOOMERANG, FIRE_ENERGY]));
    let mut game = game(you, Side::new().active(MON));
    game.use_attack(1);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::LostZone), [BOOMERANG, FIRE_ENERGY]);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
    assert!(game.ids(YOU, Zone::Discard).is_empty());
}

/// 山札のカードは、オモテにして置く（公式 Q&A のイシヘンジン「ロストシュート」）。「山札からトラッシュされた
/// とき」の特性は働かない。
#[test]
fn cards_lost_from_the_deck_are_face_up_and_not_discarded() {
    let side = |deck: Vec<CardId>| Side::new().active(MON).prizes([OTHER]).deck(deck);
    let mut game = Scenario::new(lost_cards())
        .you(side(vec![OTHER]))
        .opponent(side(vec![BURR, OTHER]))
        .build();
    game.resolve(Effect::LoseDeckTop {
        player: PlayerSpec::Opponent,
        count: Expr::Const(3),
        store: V0,
    });
    assert_resolved(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::LostZone), [BURR, OTHER]);
    assert!(game.ids(OPPONENT, Zone::Hand).is_empty());
    let view = game.state().observe(YOU);
    assert_eq!(view.player(OPPONENT).lost_zone().len(), 2);
    assert_eq!(view.player(OPPONENT).deck().count(), 0);
}

/// 「このポケモンをロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）」。進化前のカードも
/// ロストゾーンに置く（公式 Q&A のジュペッタ「にんぎょうくよう」）。
#[test]
fn losing_a_pokemon_keeps_only_its_pokemon_cards_out_of_the_discard() {
    let holder = pokemon(MON).energies([FIRE_ENERGY]).tools([TOOL]);
    let you = Side::new().active(MON).bench(holder).hand([EVOLVED]);
    let mut game = game(you, Side::new().active(MON));
    let card = game.in_hand(YOU, EVOLVED);
    let target = game.bench(YOU, 0).card();
    game.apply(Choice::Evolve { card, target });
    let lose = Effect::seq([
        Effect::CollectPokemon {
            target: Target::Bench(PlayerSpec::You),
            store: V0,
        },
        Effect::LosePokemon {
            target: Target::Chosen(V0),
            card_only: false,
        },
    ]);
    game.resolve(lose);
    assert_resolved(&mut game);
    assert!(game.state().zones(YOU).bench().is_empty());
    let mut ids = game.ids(YOU, Zone::LostZone);
    ids.sort_unstable();
    assert_eq!(ids, [MON, EVOLVED]);
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRE_ENERGY, TOOL]);
}

/// 「このポケモンと、ついているすべてのカードを、ロストゾーンに置く」。
#[test]
fn moving_a_pokemon_takes_its_attached_cards_to_the_lost_zone() {
    let holder = pokemon(MON).energies([FIRE_ENERGY]).tools([TOOL]);
    let you = Side::new().active(MON).bench(holder);
    let mut game = game(you, Side::new().active(MON));
    game.resolve(Effect::seq([
        Effect::CollectPokemon {
            target: Target::Bench(PlayerSpec::You),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::LostZone,
        },
    ]));
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::LostZone).len(), 3);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
}

/// コストの手札をロストゾーンに置く。手札がこのカードだけなら使えない（公式 Q&A のロストスイーパー）。
#[test]
fn a_cost_can_be_paid_into_the_lost_zone() {
    let mut alone = game(
        Side::new().active(MON).hand([LOSER]),
        Side::new().active(MON),
    );
    let card = alone.in_hand(YOU, LOSER);
    assert!(!alone.offers(Choice::Play { card }));

    // 払った 1 枚も、効果を行うときには数える。
    let mut paid = game(
        Side::new().active(MON).hand([LOSER, TOOL]),
        Side::new().active(MON),
    );
    let source = paid.in_hand(YOU, LOSER);
    let tool = paid.in_hand(YOU, TOOL);
    paid.play(LOSER);
    let cost = DecisionKind::UseCost { source, count: 1 };
    assert_eq!(paid.waiting(), (YOU, cost));
    assert_eq!(purposes(&mut paid), (vec![Purpose::ToLostZone], vec![]));
    paid.choose(tool);
    assert_resolved(&mut paid);
    assert_eq!(paid.ids(YOU, Zone::LostZone), [TOOL]);
    assert_eq!(paid.ids(YOU, Zone::Discard), [LOSER]);
    assert_eq!(paid.ids(YOU, Zone::Hand), [OTHER]);
}

/// 手札をトラッシュするコストでは、トラッシュすることが使いみちに出る。
#[test]
fn a_discarded_cost_says_so() {
    let mut game = game(
        Side::new().active(MON).hand([DISCARDER, TOOL]),
        Side::new().active(MON),
    );
    let tool = game.in_hand(YOU, TOOL);
    game.play(DISCARDER);
    assert_eq!(purposes(&mut game), (vec![Purpose::Discard], vec![]));
    game.choose(tool);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [TOOL, DISCARDER]);
}

/// 継続効果が、自分のロストゾーンの枚数で働いたりやんだりする（ウッウ「ロストプロバイド」）。相手のロストゾーンは
/// 数えない。
#[test]
fn a_passive_can_depend_on_the_own_lost_zone() {
    let usable = |own: usize, opponents: usize| {
        let you = Side::new().active(FREE).lost_zone(vec![OTHER; own]);
        let opponent = Side::new().active(MON).lost_zone(vec![OTHER; opponents]);
        game(you, opponent).offers(ATTACK)
    };
    assert!(!usable(3, 4));
    assert!(usable(4, 0));
    // 対戦の途中で枚数が変わっても、求めなおす。
    let you = Side::new().active(FREE).lost_zone([OTHER; 3]);
    let mut game = game(you, Side::new().active(MON));
    assert!(!game.offers(ATTACK));
    game.resolve(Effect::LoseDeckTop {
        player: PlayerSpec::You,
        count: Expr::Const(1),
        store: V0,
    });
    assert!(game.offers(ATTACK));
}

fn knock_out_opponent(game: &mut Game) {
    game.decision();
    game.resolve(Effect::KnockOut {
        target: Target::Active(PlayerSpec::Opponent),
    });
}

/// 待っている判断の使いみちと、選択肢ごとの使いみち。相手には見えないことも確かめる。
fn purposes(game: &mut Game) -> (Vec<Purpose>, Vec<Purpose>) {
    let player = game.decision().player();
    let seen = game.state().observe(player);
    let purpose = seen.purpose().unwrap();
    assert_eq!(purpose.remaining(), None);
    assert!(purpose.uses().iter().all(|used| used.amount().is_none()));
    assert_eq!(game.state().observe(player.opponent()).purpose(), None);
    let uses = purpose.uses().iter().map(|used| used.purpose());
    (uses.collect(), purpose.by_choice().to_vec())
}

fn take_one_prize(game: &mut Game) {
    let take = DecisionKind::TakePrize { count: 1 };
    assert_eq!(game.waiting(), (YOU, take));
    game.take_prize(0);
}

/// きぜつしたポケモンはロストゾーンに置き、ほかのカードはトラッシュする（ロストシティ）。サイドはとる。
#[test]
fn a_stadium_can_send_knocked_out_pokemon_to_the_lost_zone() {
    let holder = pokemon(OTHER).energies([FIRE_ENERGY]).tools([TOOL]);
    let mut game = game(
        Side::new().active(MON).stadium(CITY),
        Side::new().active(holder).bench(MON),
    );
    knock_out_opponent(&mut game);
    take_one_prize(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::LostZone), [OTHER]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIRE_ENERGY, TOOL]);
}

/// 手札にもどす効果とどちらを先に行うかは、きぜつしたポケモンの持ち主が選ぶ（公式 Q&A のランクルスと
/// ロストシティ）。
#[test]
fn the_owner_chooses_between_the_hand_and_the_lost_zone() {
    for lose in [false, true] {
        let mut game = game(
            Side::new().active(MON).stadium(CITY),
            Side::new()
                .active(pokemon(RETURNER).energies([FIRE_ENERGY]))
                .bench(MON),
        );
        let knocked_out = game.active(OPPONENT).card();
        let stadium = game.state().zones(YOU).stadium().unwrap();
        knock_out_opponent(&mut game);
        let order = DecisionKind::TriggerOrder {
            timing: TriggerTiming::OnKnockOut,
        };
        assert_eq!(game.waiting(), (OPPONENT, order));
        let choices = [Choice::Card(knocked_out), Choice::Card(stadium)];
        assert_eq!(game.decision().choices(), choices);
        let places = vec![Purpose::ToHand, Purpose::ToLostZone];
        assert_eq!(purposes(&mut game), (places.clone(), places));
        game.choose(if lose { stadium } else { knocked_out });
        take_one_prize(&mut game);
        let (lost, back) = if lose {
            (vec![RETURNER], Vec::new())
        } else {
            (Vec::new(), vec![RETURNER])
        };
        assert_eq!(game.ids(OPPONENT, Zone::LostZone), lost);
        assert_eq!(game.ids(OPPONENT, Zone::Hand), back);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIRE_ENERGY]);
    }
}

/// きぜつしたときの効果で先に場を離れていれば、どちらを先に行うかは選ばない（公式の記述なし）。
#[test]
fn a_pokemon_that_already_left_asks_no_order() {
    let mut game = game(
        Side::new().active(MON).stadium(CITY),
        Side::new().active(LEAVER).bench(MON),
    );
    knock_out_opponent(&mut game);
    let reason = NewActiveReason::KnockedOut;
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::NewActive { reason })
    );
    assert_eq!(game.ids(OPPONENT, Zone::LostZone), [LEAVER]);
    assert!(game.ids(OPPONENT, Zone::Hand).is_empty());
}

/// 相手がとるサイドを、オモテにしてロストゾーンに置く。持ち主がきぜつしていれば働かない（公式 Q&A の
/// ガメノデス「ロストブロック」）。
#[test]
fn prizes_can_go_to_the_lost_zone() {
    let mut blocked = game(
        Side::new().active(MON),
        Side::new().active(OTHER).bench(BLOCKER),
    );
    knock_out_opponent(&mut blocked);
    assert_eq!(purposes(&mut blocked), (vec![Purpose::ToLostZone], vec![]));
    take_one_prize(&mut blocked);
    assert_eq!(blocked.ids(YOU, Zone::LostZone), [FIRE_ENERGY]);
    assert!(blocked.ids(YOU, Zone::Hand).is_empty());
    let view = blocked.state().observe(OPPONENT);
    assert_eq!(view.player(YOU).lost_zone().len(), 1);
    assert_eq!(view.player(YOU).prizes().count(), 5);

    let mut gone = game(
        Side::new().active(MON),
        Side::new().active(BLOCKER).bench(MON),
    );
    knock_out_opponent(&mut gone);
    assert_eq!(purposes(&mut gone), (vec![Purpose::ToHand], vec![]));
    take_one_prize(&mut gone);
    assert!(gone.ids(YOU, Zone::LostZone).is_empty());
    assert_eq!(gone.ids(YOU, Zone::Hand), [FIRE_ENERGY]);
}

/// ワザのダメージできぜつしても、同じに働く。
#[test]
fn an_attack_knock_out_also_uses_the_lost_zone() {
    let mut game = game(
        Side::new().active(USER).stadium(CITY),
        Side::new().active(pokemon(OTHER).counters(5)).bench(MON),
    );
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    game.use_attack(0);
    take_one_prize(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::LostZone), [OTHER]);
}
