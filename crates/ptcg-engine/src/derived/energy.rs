//! 付いているエネルギーの数え方と、ワザに必要なエネルギー（docs/design-effects.md 8.2 の層 3）。

use crate::catalog::EnergyType;
use crate::ids::CardIdx;

/// エネルギー 1 枚が働くタイプ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Provides {
    /// 1 つのタイプ。
    Type(EnergyType),
    /// すべてのタイプ。一部のタイプだけを働かせることはできない（上級ガイド p.43）。
    AllTypes,
}

impl Provides {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "エネルギーを数える効果（#78 以降）ができるまでは、テストからだけ使う"
        )
    )]
    fn includes(self, energy_type: EnergyType) -> bool {
        match self {
            Provides::Type(own) => own == energy_type,
            Provides::AllTypes => true,
        }
    }
}

/// 付いているエネルギー 1 枚。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EnergyUnit {
    pub(crate) card: CardIdx,
    pub(crate) provides: Provides,
    /// 何個ぶんとして働くか。1 枚で複数個ぶんのエネルギーは、個数で数える（p.24、30）。
    pub(crate) count: u8,
}

/// ポケモンに付いているエネルギー。並びはつけた順。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EnergyUnits(Vec<EnergyUnit>);

impl FromIterator<EnergyUnit> for EnergyUnits {
    fn from_iter<I: IntoIterator<Item = EnergyUnit>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl EnergyUnits {
    /// エネルギーの個数。
    pub(crate) fn total(&self) -> u32 {
        self.0.iter().map(|unit| u32::from(unit.count)).sum()
    }

    /// `energy_type` として働くエネルギーの個数。すべてのタイプとして働くものも数える（p.43）。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "エネルギーを数える効果（#78 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn count_of(&self, energy_type: EnergyType) -> u32 {
        self.0
            .iter()
            .filter(|unit| unit.provides.includes(energy_type))
            .map(|unit| u32::from(unit.count))
            .sum()
    }

    /// `energy_type` として働くエネルギーのカード。「●●エネルギーをすべてトラッシュする」では、
    /// すべてのタイプとして働くものも一緒にトラッシュする（p.43）。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "エネルギーをトラッシュする効果（#78 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn cards_of(&self, energy_type: EnergyType) -> impl Iterator<Item = CardIdx> + '_ {
        self.0
            .iter()
            .filter(move |unit| unit.provides.includes(energy_type))
            .map(|unit| unit.card)
    }

    /// エネルギーを `count` 個トラッシュするかつけ替えるときに、`cards` を選んでよいか（p.24、30）。
    /// 選んだカードが合わせて `count` 個以上で、どの 1 枚を除いても足りなくなる。
    /// 2 個ぶんのカード 1 枚で 1 個ぶんを払ってもよい。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "エネルギーをトラッシュする効果（#78 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn is_minimal_cover(&self, cards: &[CardIdx], count: u32) -> bool {
        let mut counts = Vec::with_capacity(cards.len());
        for (i, &card) in cards.iter().enumerate() {
            // 同じカードを 2 度選べない。
            if cards.iter().take(i).any(|&c| c == card) {
                return false;
            }
            let Some(unit) = self.0.iter().find(|unit| unit.card == card) else {
                return false;
            };
            counts.push(u32::from(unit.count));
        }
        let sum: u32 = counts.iter().sum();
        sum >= count && counts.iter().all(|&c| sum - c < count)
    }

    /// `cost` を払えるか（上級ガイド p.4）。タイプの指定はそのタイプとして働くエネルギーで、
    /// 【無】は残りのどのエネルギーでも満たす。
    pub(crate) fn pays(&self, cost: &Cost) -> bool {
        // 1 つのタイプのエネルギーは、そのタイプの指定に先に当てるのがいちばんよい。
        // すべてのタイプとして働くものは、足りない指定に回す。
        let mut shortfall: u32 = 0;
        for energy_type in distinct(&cost.typed) {
            let need = count(&cost.typed, energy_type);
            let exact: u32 = self
                .0
                .iter()
                .filter(|unit| unit.provides == Provides::Type(energy_type))
                .map(|unit| u32::from(unit.count))
                .sum();
            shortfall += need.saturating_sub(exact);
        }
        let any: u32 = self
            .0
            .iter()
            .filter(|unit| unit.provides == Provides::AllTypes)
            .map(|unit| u32::from(unit.count))
            .sum();
        let typed = u32::try_from(cost.typed.len()).unwrap_or(u32::MAX);
        shortfall <= any && self.total() >= typed.saturating_add(u32::from(cost.colorless))
    }
}

/// ワザに必要なエネルギー。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Cost {
    /// 【無】以外の指定。
    pub(crate) typed: Vec<EnergyType>,
    /// 【無】の数。
    pub(crate) colorless: u8,
}

impl Cost {
    /// カードの表記どおりの必要なエネルギー。
    pub(crate) fn printed(cost: &[EnergyType]) -> Self {
        let typed: Vec<EnergyType> = cost
            .iter()
            .copied()
            .filter(|&t| t != EnergyType::Colorless)
            .collect();
        let colorless = cost.len() - typed.len();
        Self {
            typed,
            colorless: u8::try_from(colorless).unwrap_or(u8::MAX),
        }
    }
}

fn distinct(types: &[EnergyType]) -> impl Iterator<Item = EnergyType> + '_ {
    types
        .iter()
        .enumerate()
        .filter(|&(i, t)| !types.iter().take(i).any(|other| other == t))
        .map(|(_, &t)| t)
}

fn count(types: &[EnergyType], energy_type: EnergyType) -> u32 {
    let n = types.iter().filter(|&&t| t == energy_type).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}
