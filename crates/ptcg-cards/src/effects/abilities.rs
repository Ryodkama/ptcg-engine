//! 特性の効果文の登録。

use ptcg_engine::{Ability, ContinuousEffect, DamageCondition, Passive, Recipients};

use crate::registry::{Entry, ability, passive};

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
];

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{OPPONENT, Scenario, Side};
    use ptcg_engine::{CardId, DamageCounters, DecisionKind};

    use crate::data::CardData;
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
}
