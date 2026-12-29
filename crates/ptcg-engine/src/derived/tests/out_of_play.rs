//! 手札とトラッシュにあるポケモンの特性をなくす継続効果のテスト（#273）。

use super::*;
use crate::catalog::{AbilityHolder, UseEffect, UseFrom};
use crate::effect::{CardFilter, CardSource, CardZone, Cond, Destination, Effect, Selection, Var};

/// 手札にあるなら、自身をトラッシュして山札を 1 枚引く。たねポケモン。
const DRAWER: CardId = CardId(30);
/// 手札にあるなら、特性でベンチに出せる 1 進化ポケモン。
const LEAPER: CardId = CardId(31);
/// 入れ替える効果でしか場に出せない、たねポケモンと [`PLAIN`] の 1 進化ポケモン。
const HIDDEN: CardId = CardId(32);
const HIDDEN_STAGE1: CardId = CardId(33);
/// 自分のトラッシュから、特性を持つポケモンを 1 枚選び、手札に加えるグッズ。
const FETCH: CardId = CardId(34);
/// 特性を持つポケモンを、手札から出せなくする特性を持つ。
const GUARD: CardId = CardId(35);
/// トラッシュにあるなら、山札を 1 枚引く特性と、同じ効果のトレーナーズ。
const BURIED: CardId = CardId(36);
const BURIED_ITEM: CardId = CardId(37);
const V0: Var = Var(0);

fn cards(holder: AbilityHolder) -> Arc<dyn CardCatalog> {
    let draw = Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(1),
    };
    let fetch = Effect::take_cards(
        CardZone::Discard,
        CardFilter::PokemonWithAbility,
        Selection::Exactly(Expr::Const(1)),
        Destination::Hand,
        V0,
    );
    let gifted_in_discard = Expr::CardsMatching {
        from: CardSource::Zone {
            player: PlayerSpec::You,
            zone: CardZone::Discard,
        },
        filter: CardFilter::PokemonWithAbility,
    };
    let any = Cond::Compare(gifted_in_discard, crate::effect::Cmp::Ge, Expr::Const(1));
    let negate = Passive::new(
        Recipients::Players(Whose::Both),
        ContinuousEffect::NegateAbilitiesOutOfPlay(holder),
    );
    let forbid = Passive::new(
        Recipients::Players(Whose::Both),
        ContinuousEffect::CannotPlayPokemonWithAbility { except: None },
    );
    catalog_with(|c| {
        let basic = || TestPokemon::basic(FIRE, 60);
        let stage1 = || basic().evolves_from(Stage::Stage1, PLAIN);
        c.add_pokemon(ABILITY_A, with_ability([negate]))
            .add_pokemon(GUARD, with_ability([forbid]))
            .add_pokemon(
                DRAWER,
                basic().activated_in_hand("ひく", UseEffect::new(draw.clone())),
            )
            .add_pokemon(
                BURIED,
                basic().activated_from("ほる", UseFrom::Discard, UseEffect::new(draw.clone())),
            )
            .add_item(BURIED_ITEM, UseEffect::new(draw.clone()))
            .used_from(BURIED_ITEM, UseFrom::Discard, UseEffect::new(draw))
            .add_pokemon(LEAPER, stage1().benched_from_hand(Cond::And(Vec::new())))
            .add_pokemon(HIDDEN, basic().enters_only_by_replacing())
            .add_pokemon(HIDDEN_STAGE1, stage1().enters_only_by_replacing())
            .add_item(FETCH, UseEffect::new(fetch).when(any))
    })
}

fn game(holder: AbilityHolder, negated: bool, you: Side, opponent: Side) -> Game {
    let active = if negated { ABILITY_A } else { PLAIN };
    let you = you.active(PLAIN).prizes([PLAIN; 3]).deck([PLAIN; 3]);
    let opponent = opponent.active(active).prizes([PLAIN; 3]).deck([PLAIN; 3]);
    let scenario = Scenario::new(cards(holder)).turn(3);
    scenario.you(you).opponent(opponent).build()
}

fn uses_from_hand(game: &mut Game) -> bool {
    let pokemon = game.in_hand(YOU, DRAWER);
    let ability = crate::ids::AbilityIndex(0);
    game.offers(Choice::UseAbility { pokemon, ability })
}

/// 手札で使う特性と、手札からベンチに出す特性が使えない。どのポケモンかは、カードに書かれたことで決める。
#[test]
fn abilities_in_the_hand_disappear() {
    let basics = AbilityHolder::OfStage(Stage::Basic);
    let stage1s = AbilityHolder::OfStage(Stage::Stage1);
    for (holder, negated, draws, leaps) in [
        (basics, false, true, true),
        (basics, true, false, true),
        (stage1s, true, true, false),
        (AbilityHolder::ExceptType(FIRE), true, true, true),
        (AbilityHolder::ExceptType(WATER), true, false, false),
    ] {
        let you = Side::new().hand([DRAWER, LEAPER]);
        let mut game = game(holder, negated, you, Side::new());
        assert_eq!(uses_from_hand(&mut game), draws, "{holder:?}");
        let card = game.in_hand(YOU, LEAPER);
        assert_eq!(game.offers(Choice::PlayBasic { card }), leaps, "{holder:?}");
    }
}

/// トラッシュで使う特性が使えない。トラッシュで使うトレーナーズの効果は、特性ではないので使える。
#[test]
fn abilities_in_the_discard_disappear() {
    for negated in [false, true] {
        let you = Side::new().discard([BURIED, BURIED_ITEM]);
        let holder = AbilityHolder::OfStage(Stage::Basic);
        let mut game = game(holder, negated, you, Side::new());
        let [pokemon, card] = *game.state().zones(YOU).discard() else {
            panic!("トラッシュは 2 枚");
        };
        let ability = crate::ids::AbilityIndex(0);
        assert_eq!(
            game.offers(Choice::UseAbility { pokemon, ability }),
            !negated
        );
        assert!(game.offers(Choice::UseInDiscard { card }));
    }
}

/// 場への出し方を限る特性がなくなれば、ふつうに出せる（公式 Q&A のイルカマンexとダストオキシン）。
#[test]
fn a_card_without_its_ability_enters_as_usual() {
    for negated in [false, true] {
        let you = Side::new().hand([HIDDEN, HIDDEN_STAGE1]);
        let holder = AbilityHolder::ExceptType(WATER);
        let mut game = game(holder, negated, you, Side::new());
        let card = game.in_hand(YOU, HIDDEN);
        assert_eq!(game.offers(Choice::PlayBasic { card }), negated);
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, HIDDEN_STAGE1),
            target: game.active(YOU).card(),
        };
        assert_eq!(game.offers(evolve), negated);
        if negated {
            game.apply(evolve);
            game.decision();
            assert_eq!(game.id_of(game.active(YOU).card()), HIDDEN_STAGE1);
        }
    }
}

/// 特性がなくなっている手札とトラッシュのポケモンは、「特性を持つポケモン」ではない（上級ガイド p.47）。
#[test]
fn a_card_without_its_ability_does_not_count_as_having_one() {
    let basics = AbilityHolder::OfStage(Stage::Basic);
    for negated in [false, true] {
        let you = Side::new().hand([FETCH, DRAWER]).discard([DRAWER]);
        let mut game = game(basics, negated, you, Side::new().bench(GUARD));
        let card = game.in_hand(YOU, DRAWER);
        assert_eq!(game.offers(Choice::PlayBasic { card }), negated);
        let card = game.in_hand(YOU, FETCH);
        assert_eq!(game.offers(Choice::Play { card }), !negated);
    }
}
