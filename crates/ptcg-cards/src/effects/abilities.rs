//! 特性の効果文の登録。

use ptcg_engine::{
    Ability, AbilityLimit, CardFilter, CardSource, CardZone, ContinuousEffect, DamageCondition,
    Effect, Expr, Passive, PlayerSpec, Recipients, Selection, Target, Var,
};

use crate::registry::{Entry, ability, activated, passive};

/// 選んだカードを入れる変数。
const CARDS: Var = Var(0);
/// 選んだポケモンを入れる変数。
const POKEMON: Var = Var(1);

pub(crate) const ABILITIES: &[Entry<Ability>] = &[
    // 「相手のポケモンから」の条件が無いので、自分のワザで受けるダメージにも働く（上級ガイド p.23）。
    ability! {
        "このポケモンが受けるワザのダメージは「-{n}」される。"
        => |p| passive(Passive::new(
            Recipients::This,
            ContinuousEffect::DamageTaken {
                amount: -p.signed(0)?,
                when: DamageCondition::Always,
            },
        ))
    },
    // メガフシギバナex「ソーラートランス」
    ability! {
        "自分の番に何回でも使える。自分の場のポケモンについている「基本{type}エネルギー」を{n}個選び、自分の別のポケモンにつけ替える。"
        => |p| activated(
            AbilityLimit::Unlimited,
            Effect::move_energy(
                CardFilter::BasicEnergyOf(p.energy_type(0)?),
                Expr::Const(p.n(0)?),
                CARDS,
                POKEMON,
            ),
        )
    },
    // オーガポン みどりのめんex「みどりのまい」。「その後」は、つけられたときだけ引く（上級ガイド p.55、61）。
    ability! {
        "自分の番に1回使える。自分の手札から「基本{type}エネルギー」を{n}枚選び、このポケモンにつける。その後、自分の山札を{n}枚引く。"
        => |p| activated(
            AbilityLimit::OncePerTurn,
            Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(p.energy_type(0)?),
                    selection: Selection::Exactly(Expr::Const(p.n(0)?)),
                    store: CARDS,
                },
                Effect::AttachEnergy {
                    cards: CARDS,
                    to: Target::This,
                },
            ])
            .and_then(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(p.n(1)?),
            }),
        )
    },
];

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        AbilityIndex, CardId, CardIdx, Choice, DamageCounters, DecisionKind, EnergyType, Zone,
    };

    use crate::data::{BasicEnergy, CardData, Regulation};
    use crate::testing::{ability, attack, basic, db, energy};

    const USER: CardId = CardId(1);
    const TARGET: CardId = CardId(2);
    const FILL: CardId = CardId(3);

    #[effect_test("このポケモンが受けるワザのダメージは「-30」される。")]
    fn reduces_attack_damage_taken() {
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(attack(Some((50, None)), ""));
        let mut target = basic(TARGET.0, "うけるポケモン", 100);
        target.abilities.push(ability(
            "このポケモンが受けるワザのダメージは「-30」される。",
        ));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(target),
            energy(FILL.0),
        ]);
        let side = |active| Side::new().active(active).deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(USER))
            .opponent(side(TARGET))
            .build();
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    }

    const GRASS: CardId = CardId(4);

    fn grass_energy() -> CardData {
        CardData::BasicEnergy(BasicEnergy {
            id: GRASS,
            name: "基本草エネルギー".to_owned(),
            expansion: "M1L".to_owned(),
            regulations: vec![Regulation::Standard],
            energy_type: EnergyType::Grass,
        })
    }

    fn use_ability(pokemon: CardIdx) -> Choice {
        Choice::UseAbility {
            pokemon,
            ability: AbilityIndex(0),
        }
    }

    #[effect_test(
        "自分の番に何回でも使える。自分の場のポケモンについている「基本草エネルギー」を1個選び、自分の別のポケモンにつけ替える。"
    )]
    fn moves_basic_grass_energy_to_another_pokemon_any_number_of_times() {
        const TEXT: &str = "自分の番に何回でも使える。自分の場のポケモンについている「基本草エネルギー」を1個選び、自分の別のポケモンにつけ替える。";
        let mut holder = basic(USER.0, "メガフシギバナex", 380);
        holder.abilities.push(ability(TEXT));
        let cards = db(vec![
            CardData::Pokemon(holder),
            CardData::Pokemon(basic(TARGET.0, "ほかのポケモン", 100)),
            energy(FILL.0),
            grass_energy(),
        ]);
        let build = |you: Side| {
            Scenario::new(cards.clone())
                .you(you.deck([FILL; 3]).prizes([FILL; 2]))
                .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
                .build()
        };

        let mut game = build(
            Side::new()
                .active(pokemon(USER).energies([GRASS, FILL]))
                .bench(TARGET)
                .bench(TARGET),
        );
        let (active, first, second) = (
            game.active(YOU).card(),
            game.bench(YOU, 0).card(),
            game.bench(YOU, 1).card(),
        );
        let grass = game.active(YOU).energies()[0];
        game.apply(use_ability(active));
        // 選べるのは基本草エネルギーだけで、つけ替える先はついているポケモンの別のポケモン。
        assert_eq!(game.decision().choices(), [Choice::Card(grass)]);
        game.choose(grass);
        assert_eq!(
            game.decision().choices(),
            [Choice::Card(first), Choice::Card(second)]
        );
        game.choose(first);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).energies(), [grass]);
        assert_eq!(game.ids(YOU, Zone::Discard), []);
        // 何回でも使え、ベンチポケモンについたエネルギーもつけ替えられる。
        game.apply(use_ability(active));
        game.choose(grass);
        assert_eq!(
            game.decision().choices(),
            [Choice::Card(active), Choice::Card(second)]
        );
        game.choose(active);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).energies().len(), 2);
        assert_eq!(game.bench(YOU, 0).energies(), []);

        // 場のポケモンが 1 匹だけなら、つけ替える先が無いので使えない。
        let mut game = build(Side::new().active(pokemon(USER).energies([GRASS])));
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
        // 基本草エネルギーがついていなければ使えない。
        let mut game = build(
            Side::new()
                .active(pokemon(USER).energies([FILL]))
                .bench(TARGET),
        );
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
    }

    #[effect_test(
        "自分の番に1回使える。自分の手札から「基本草エネルギー」を1枚選び、このポケモンにつける。その後、自分の山札を1枚引く。"
    )]
    fn attaches_basic_grass_energy_from_hand_then_draws_once_per_turn() {
        const TEXT: &str = "自分の番に1回使える。自分の手札から「基本草エネルギー」を1枚選び、このポケモンにつける。その後、自分の山札を1枚引く。";
        let mut holder = basic(USER.0, "オーガポン みどりのめんex", 210);
        holder.abilities.push(ability(TEXT));
        let cards = db(vec![
            CardData::Pokemon(holder),
            CardData::Pokemon(basic(TARGET.0, "ほかのポケモン", 100)),
            energy(FILL.0),
            grass_energy(),
        ]);
        let build = |you: Side| {
            Scenario::new(cards.clone())
                .you(you.deck([FILL; 3]).prizes([FILL; 2]))
                .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
                .build()
        };

        // ベンチにいても使え、このポケモンにつける。
        let mut game = build(
            Side::new()
                .active(TARGET)
                .bench(USER)
                .hand([GRASS, FILL, GRASS]),
        );
        let benched = game.bench(YOU, 0).card();
        game.apply(use_ability(benched));
        let grass = game.in_hand(YOU, GRASS);
        let fire = game.in_hand(YOU, FILL);
        assert!(!game.decision().choices().contains(&Choice::Card(fire)));
        game.choose(grass);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).energies(), [grass]);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL, GRASS, FILL]);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 2);
        // 1 匹ごとに、番に 1 回。
        assert!(!game.offers(use_ability(benched)));

        // 手札から条件つきで選ぶので、選ばなくてもよい。つけなければ引かない。
        let mut game = build(Side::new().active(USER).hand([GRASS]));
        let active = game.active(YOU).card();
        game.apply(use_ability(active));
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [GRASS]);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 3);

        // 手札に基本草エネルギーが無ければ使えない。
        let mut game = build(Side::new().active(USER).hand([FILL]));
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
    }
}
