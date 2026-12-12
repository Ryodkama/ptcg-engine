//! ワザのダメージ計算（上級ガイド p.5〜6「ダメージ計算の手順」、docs/design-effects.md 3 章）と、
//! ダメカン。
//!
//! M1 は効果を持たないので、手順 2（ダメージを与えるポケモンが受けている効果）、
//! 手順 5（ダメージを受けるポケモンが受けている効果）、手順 6 の「ワザのダメージを受けない」は
//! M2（#24）で、それぞれの位置に足す。

use serde::{Deserialize, Serialize};

use crate::catalog::{EnergyType, Hp, Resistance, Weakness, WeaknessModifier};

/// ダメカン 1 個のダメージ（上級ガイド p.5）。
const DAMAGE_PER_COUNTER: u32 = 10;

/// のっているダメカンの数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DamageCounters(pub u16);

impl DamageCounters {
    /// ダメカンが表すダメージ。
    #[must_use]
    pub fn damage(self) -> u32 {
        u32::from(self.0) * DAMAGE_PER_COUNTER
    }

    /// 最大 HP が `hp` のポケモンの、残り HP がなくなっているか（上級ガイド p.5 の 7.）。
    #[must_use]
    pub fn knocks_out(self, hp: Hp) -> bool {
        self.damage() >= u32::from(hp.0)
    }

    /// `damage` のダメージぶんのダメカン。
    ///
    /// 基本データのダメージと弱点・抵抗力はみな 10 の倍数なので、端数は出ない。
    /// 出たときは、ガイドに記述が無いので切り捨てる。
    fn from_damage(damage: u32) -> Self {
        let count = damage / DAMAGE_PER_COUNTER;
        Self(u16::try_from(count).unwrap_or(u16::MAX))
    }

    /// `other` を足したダメカン。あふれるときは上限で止める。
    #[must_use]
    pub(crate) fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// ワザのダメージを受けるポケモンの、弱点と抵抗力。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Defender {
    pub(crate) weakness: Option<Weakness>,
    pub(crate) resistance: Option<Resistance>,
}

/// 素点 `base` のワザで、タイプが `attacker_types` のポケモンが `defender` にのせるダメカン。
///
/// `base` はダメージの表記の数で、`＋`、`－` の効果は M1 では反映しない（docs/design-decisions.md 2.10）。
/// ダメージを与えるポケモンが 2 つのタイプを持つときは、どちらかが一致すれば弱点・抵抗力を
/// 計算する（ガイドに記述なし。docs/design-effects.md 3.2）。
pub(crate) fn attack_damage(
    base: u16,
    attacker_types: &[EnergyType],
    defender: Defender,
) -> DamageCounters {
    let none = DamageCounters::default();
    // 1. ワザのダメージ。0 なら与えない。
    let mut damage = u32::from(base);
    if damage == 0 {
        return none;
    }
    // 3. 弱点。ガイドはこの手順に 0 以下での打ち切りを書いていない。
    if let Some(weakness) = defender.weakness
        && attacker_types.contains(&weakness.energy_type)
    {
        damage = match weakness.modifier {
            WeaknessModifier::Times(n) => damage.saturating_mul(u32::from(n)),
            WeaknessModifier::Plus(n) => damage.saturating_add(u32::from(n)),
        };
    }
    // 4. 抵抗力。0 以下になったら、ここで終える。
    if let Some(resistance) = defender.resistance
        && attacker_types.contains(&resistance.energy_type)
    {
        let minus = u32::from(resistance.minus);
        if damage <= minus {
            return none;
        }
        damage -= minus;
    }
    // 6. 最終的なダメージをダメカンにする。
    DamageCounters::from_damage(damage)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRE: EnergyType = EnergyType::Fire;
    const WATER: EnergyType = EnergyType::Water;
    const GRASS: EnergyType = EnergyType::Grass;

    fn weak(energy_type: EnergyType, modifier: WeaknessModifier) -> Option<Weakness> {
        Some(Weakness {
            energy_type,
            modifier,
        })
    }

    fn resist(energy_type: EnergyType, minus: u16) -> Option<Resistance> {
        Some(Resistance { energy_type, minus })
    }

    fn defender(weakness: Option<Weakness>, resistance: Option<Resistance>) -> Defender {
        Defender {
            weakness,
            resistance,
        }
    }

    const PLAIN: Defender = Defender {
        weakness: None,
        resistance: None,
    };

    #[test]
    fn printed_damage_becomes_counters_of_ten() {
        // 上級ガイド p.5〜6：素点がそのまま最終的なダメージになり、10 ダメージで 1 個のせる。
        assert_eq!(attack_damage(30, &[FIRE], PLAIN), DamageCounters(3));
        assert_eq!(attack_damage(10, &[FIRE], PLAIN), DamageCounters(1));
    }

    #[test]
    fn zero_damage_puts_no_counters() {
        // 上級ガイド p.5 の 1.：ダメージが 0 ならそこで終える。弱点があっても計算しない。
        let fire_weak = defender(weak(FIRE, WeaknessModifier::Plus(20)), None);
        assert_eq!(attack_damage(0, &[FIRE], fire_weak), DamageCounters(0));
    }

    #[test]
    fn weakness_uses_the_value_on_the_card() {
        // 上級ガイド p.6 の 3.：弱点の右の数字で計算する。
        let times2 = defender(weak(FIRE, WeaknessModifier::Times(2)), None);
        assert_eq!(attack_damage(30, &[FIRE], times2), DamageCounters(6));
        let plus20 = defender(weak(FIRE, WeaknessModifier::Plus(20)), None);
        assert_eq!(attack_damage(30, &[FIRE], plus20), DamageCounters(5));
        // タイプが違えば計算しない。
        assert_eq!(attack_damage(30, &[WATER], times2), DamageCounters(3));
    }

    #[test]
    fn resistance_uses_the_value_on_the_card() {
        // 上級ガイド p.6 の 4.：抵抗力の右の数字で計算する。C++ 版は −30 に固定（design.md 7 章）。
        let minus20 = defender(None, resist(FIRE, 20));
        assert_eq!(attack_damage(50, &[FIRE], minus20), DamageCounters(3));
        let minus30 = defender(None, resist(FIRE, 30));
        assert_eq!(attack_damage(50, &[FIRE], minus30), DamageCounters(2));
        assert_eq!(attack_damage(50, &[WATER], minus30), DamageCounters(5));
    }

    #[test]
    fn resistance_down_to_zero_or_below_ends_the_calculation() {
        // 上級ガイド p.6 の 4.：抵抗力で 0 またはマイナスになったら、そこで終える。
        let minus30 = defender(None, resist(FIRE, 30));
        assert_eq!(attack_damage(30, &[FIRE], minus30), DamageCounters(0));
        assert_eq!(attack_damage(20, &[FIRE], minus30), DamageCounters(0));
        assert_eq!(attack_damage(40, &[FIRE], minus30), DamageCounters(1));
    }

    #[test]
    fn weakness_is_applied_before_resistance() {
        // 上級ガイド p.6：3. 弱点、4. 抵抗力の順。20 × 2 − 30 = 10。
        // 逆の順なら 20 − 30 で打ち切りになる。
        let both = defender(weak(FIRE, WeaknessModifier::Times(2)), resist(WATER, 30));
        assert_eq!(attack_damage(20, &[FIRE, WATER], both), DamageCounters(1));
    }

    #[test]
    fn weakness_to_zero_is_not_cut_off_but_puts_no_counters() {
        // 上級ガイド p.6 の 3.：弱点には打ち切りの記述が無い。0 のまま 6. に進み、ダメカンは 0 個。
        let times0 = defender(weak(FIRE, WeaknessModifier::Times(0)), None);
        assert_eq!(attack_damage(30, &[FIRE], times0), DamageCounters(0));
    }

    #[test]
    fn either_of_two_types_matches_weakness_and_resistance() {
        // ガイドに記述なし（docs/design-effects.md 3.2）：2 つのタイプのどちらかが一致すれば計算する。
        let times2 = defender(weak(WATER, WeaknessModifier::Times(2)), None);
        assert_eq!(attack_damage(30, &[FIRE, WATER], times2), DamageCounters(6));
        let minus30 = defender(None, resist(WATER, 30));
        assert_eq!(
            attack_damage(50, &[FIRE, WATER], minus30),
            DamageCounters(2)
        );
        assert_eq!(
            attack_damage(50, &[FIRE, GRASS], minus30),
            DamageCounters(5)
        );
    }

    #[test]
    fn counters_knock_out_at_max_hp() {
        // 上級ガイド p.5 の 7.：残り HP がなくなったポケモンはきぜつする。
        assert!(!DamageCounters(5).knocks_out(Hp(60)));
        assert!(DamageCounters(6).knocks_out(Hp(60)));
        assert!(DamageCounters(7).knocks_out(Hp(60)));
    }

    #[test]
    fn huge_damage_saturates() {
        let times = defender(weak(FIRE, WeaknessModifier::Times(u16::MAX)), None);
        assert_eq!(
            attack_damage(u16::MAX, &[FIRE], times),
            DamageCounters(u16::MAX)
        );
        assert_eq!(
            DamageCounters(u16::MAX).saturating_add(DamageCounters(1)),
            DamageCounters(u16::MAX)
        );
    }
}
