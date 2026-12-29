//! 相手のグッズとサポートについての継続効果のテスト（#294）。根拠は公式 Q&A のホーホー「みはりばん」、ヨクバリス
//! 「ふてぶてしっぽ」、ダーテング「てんぐのかえだま」。

use super::*;
use crate::catalog::UseEffect;
use crate::effect::{
    CardFilter, CardSource, CardZone, Cmp, Cond, Destination, Effect, Selection, Var,
};
use crate::turn::OncePerTurn;

const SPECIAL_ENERGY: CardId = CardId(12);
/// 相手の場のポケモンのエネルギーをすべて選び、トラッシュ、手札、ロストゾーンに動かすグッズ。
const DISCARD_ITEM: CardId = CardId(30);
const RETURN_ITEM: CardId = CardId(31);
const LOSE_ITEM: CardId = CardId(32);
/// 使うのに手札を 1 枚トラッシュし、山札が 1 枚も無いときにだけ使え、相手が山札を 1 枚引いて番が終わるサポート。
const SUPPORTER: CardId = CardId(33);
/// 相手の手札のサポートを 1 枚選び、その効果を使うサポート。
const BORROWER: CardId = CardId(34);
/// 自分の手札のサポートをトラッシュし、その効果を使うグッズ。
const IMITATOR: CardId = CardId(35);
const V0: Var = Var(0);

fn move_energies(target: Target, to: Destination) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from: CardSource::Attached(target),
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards { cards: V0, to },
    ])
}

/// `player` の手札のサポートを 1 枚選び、`then` のあと、その効果を使う。
fn use_from_hand(player: PlayerSpec, then: Option<Effect>) -> UseEffect {
    let zone = CardZone::Hand;
    let pick = Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: CardSource::Zone { player, zone },
        filter: CardFilter::Trainer(TrainerKind::Supporter),
        selection: Selection::Exactly(Expr::Const(1)),
        store: V0,
    };
    let steps = [Some(pick), then, Some(Effect::UseTrainerEffect(V0))];
    UseEffect::new(Effect::seq(steps.into_iter().flatten()))
}

fn cards(ability: Passive) -> Arc<dyn CardCatalog> {
    let from_opponent = |to| {
        let active = Target::Active(PlayerSpec::Opponent);
        let bench = Target::Bench(PlayerSpec::Opponent);
        UseEffect::new(Effect::seq([
            move_energies(active, to),
            move_energies(bench, to),
        ]))
    };
    let deck = Expr::CardsIn {
        player: PlayerSpec::You,
        zone: CardZone::Deck,
    };
    let only_without_deck = Cond::Compare(deck, Cmp::Eq, Expr::Const(0));
    let opponent_draws = Effect::Draw {
        player: PlayerSpec::Opponent,
        count: Expr::Const(1),
    };
    let supporter = UseEffect::new(Effect::seq([opponent_draws, Effect::EndTurn]))
        .when(only_without_deck)
        .cost(UseCost::DiscardFromHand {
            filter: CardFilter::Any,
            count: 1,
        });
    let discard = Effect::MoveCards {
        cards: V0,
        to: Destination::Discard,
    };
    catalog_with(|c| {
        c.add_pokemon(ABILITY_A, with_ability([ability]))
            .add_special_energy(SPECIAL_ENERGY, Provides::AllTypes, 1)
            .add_item(DISCARD_ITEM, from_opponent(Destination::Discard))
            .add_item(RETURN_ITEM, from_opponent(Destination::Hand))
            .add_item(LOSE_ITEM, from_opponent(Destination::LostZone))
            .add_supporter(SUPPORTER, supporter)
            .add_supporter(BORROWER, use_from_hand(PlayerSpec::Opponent, None))
            .add_item(IMITATOR, use_from_hand(PlayerSpec::You, Some(discard)))
    })
}

/// 相手のバトルポケモンとベンチポケモンに、残っているエネルギー。
fn left(game: &Game) -> [Vec<CardId>; 2] {
    let ids = |pokemon: &crate::zones::FieldPokemon| {
        let energies = pokemon.energies().iter();
        energies.map(|&card| game.id_of(card)).collect()
    };
    [ids(game.active(OPPONENT)), ids(game.bench(OPPONENT, 0))]
}

/// 守るのは、相手のグッズとサポートの、決まった行き先の効果だけ。ワザの効果は受ける。
#[test]
fn energies_can_be_kept_from_the_opponents_trainers() {
    let both = vec![FIRE_ENERGY, SPECIAL_ENERGY];
    let basic_on_bench = Passive::new(
        own(Position::Bench),
        ContinuousEffect::KeepsEnergies {
            basic_only: true,
            returning: false,
        },
    );
    let all = Passive::new(
        own(Position::Any),
        ContinuousEffect::KeepsEnergies {
            basic_only: false,
            returning: true,
        },
    );
    let none = Vec::new();
    for (ability, item, expected) in [
        (
            &basic_on_bench,
            DISCARD_ITEM,
            [none.clone(), vec![FIRE_ENERGY]],
        ),
        (&basic_on_bench, RETURN_ITEM, [none.clone(), none.clone()]),
        (&all, DISCARD_ITEM, [both.clone(), both.clone()]),
        (&all, RETURN_ITEM, [both.clone(), both.clone()]),
        (&all, LOSE_ITEM, [none.clone(), none.clone()]),
    ] {
        let you = Side::new().active(PLAIN).hand([item]);
        let opponent = Side::new()
            .active(pokemon(PLAIN).energies(both.clone()))
            .bench(pokemon(ABILITY_A).energies(both.clone()));
        let scenario = Scenario::new(cards(ability.clone())).you(you);
        let mut game = scenario.opponent(opponent).build();
        game.play(item);
        game.decision();
        assert_eq!(left(&game), expected, "{item:?}");
        assert_eq!(game.ids(YOU, Zone::Discard), [item]);
    }

    // 自分の効果は防がない。
    let you = Side::new()
        .active(pokemon(ABILITY_A).energies(both))
        .hand([FIRE_ENERGY]);
    let opponent = Side::new().active(PLAIN);
    let scenario = Scenario::new(cards(all)).you(you).opponent(opponent);
    let mut game = scenario.build();
    game.resolve(move_energies(
        Target::Active(PlayerSpec::You),
        Destination::Discard,
    ));
    game.decision();
    assert_eq!(game.active(YOU).energies(), []);
}

/// 条件もコストもなくなり、番も終わらない。使ったサポートとして数える。山札が無ければ使えない（公式 Q&A の
/// 「ブルーの探索」「グズマ&ハラ」「ダイゴの決断」「シバ」「ダンデ」）。
#[test]
fn supporters_in_hand_can_only_draw() {
    let only_draw = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::SupportersOnlyDraw(3),
    );
    let table = |hand: &[CardId], deck: usize, active: CardId| {
        let you = Side::new()
            .active(PLAIN)
            .hand(hand.iter().copied())
            .deck(vec![FIRE_ENERGY; deck])
            .prizes([PLAIN]);
        let opponent = Side::new().active(active).deck([PLAIN; 3]).prizes([PLAIN]);
        Scenario::new(cards(only_draw.clone()))
            .turn(3)
            .you(you)
            .opponent(opponent)
            .build()
    };
    let playable = |game: &mut Game, id| {
        let card = game.in_hand(YOU, id);
        game.offers(Choice::Play { card })
    };
    let mut drawing = table(&[SUPPORTER], 4, ABILITY_A);
    drawing.play(SUPPORTER);
    assert_eq!(drawing.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(drawing.ids(YOU, Zone::Hand), [FIRE_ENERGY; 3]);
    assert_eq!(drawing.ids(YOU, Zone::Discard), [SUPPORTER]);
    let turn = drawing.state().turn().unwrap();
    assert!(turn.has_used(OncePerTurn::PlaySupporter));

    let mut empty = table(&[SUPPORTER, PLAIN], 0, ABILITY_A);
    assert!(!playable(&mut empty, SUPPORTER));
    // 特性が無ければ、書かれているとおりに使う。
    let mut usual = table(&[SUPPORTER, PLAIN], 0, PLAIN);
    assert!(playable(&mut usual, SUPPORTER));
    assert!(!playable(&mut table(&[SUPPORTER], 4, PLAIN), SUPPORTER));

    // 先にトラッシュしたサポートは、手札に無いので変わらない（公式 Q&A のミミッキュ「なりすます」）。
    let mut imitated = table(&[IMITATOR, SUPPORTER, PLAIN], 0, ABILITY_A);
    imitated.play(IMITATOR);
    let supporter = imitated.in_hand(YOU, SUPPORTER);
    imitated.choose(supporter);
    let plain = imitated.in_hand(YOU, PLAIN);
    imitated.choose(plain);
    assert_eq!(
        imitated.waiting(),
        (OPPONENT, DecisionKind::MainAction),
        "番が終わる"
    );
}

/// 相手の手札のサポートの効果を使うときも変わり、引くのは使ったプレイヤー（公式 Q&A の「ナツメの暗示」）。
#[test]
fn a_borrowed_supporter_in_the_opponents_hand_only_draws() {
    let only_draw = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::SupportersOnlyDraw(3),
    );
    let you = Side::new()
        .active(ABILITY_A)
        .hand([BORROWER])
        .deck([FIRE_ENERGY; 4]);
    let opponent = Side::new().active(PLAIN).hand([SUPPORTER]);
    let scenario = Scenario::new(cards(only_draw)).turn(3);
    let mut game = scenario.you(you).opponent(opponent).build();
    game.play(BORROWER);
    let supporter = game.in_hand(OPPONENT, SUPPORTER);
    game.choose(supporter);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE_ENERGY; 3]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [SUPPORTER]);
}
