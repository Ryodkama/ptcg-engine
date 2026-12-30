//! 付いているエネルギーの数え方と、ワザに必要なエネルギー（docs/design-effects.md 8.2 の層 3）。

use smallvec::SmallVec;

use crate::catalog::{EnergyType, Provides};
use crate::config::RuleSet;
use crate::ids::CardIdx;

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
pub(crate) struct EnergyUnits(SmallVec<[EnergyUnit; 4]>);

impl FromIterator<EnergyUnit> for EnergyUnits {
    fn from_iter<I: IntoIterator<Item = EnergyUnit>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl EnergyUnits {
    /// カード `card` のエネルギー。付いていなければ `None`。
    pub(crate) fn unit(&self, card: CardIdx) -> Option<EnergyUnit> {
        self.0.iter().find(|unit| unit.card == card).copied()
    }

    /// エネルギーの個数。
    pub(crate) fn total(&self) -> u32 {
        self.0.iter().map(|unit| u32::from(unit.count)).sum()
    }

    /// `energy_type` として働くエネルギーの個数。すべてのタイプとして働くものも数える（p.43）。
    pub(crate) fn count_of(&self, energy_type: EnergyType) -> u32 {
        self.0
            .iter()
            .filter(|unit| unit.provides.includes(energy_type))
            .map(|unit| u32::from(unit.count))
            .sum()
    }

    /// `cards` のうち、`energy_type` として働くエネルギーの個数。
    pub(crate) fn count_among(&self, cards: &[CardIdx], energy_type: EnergyType) -> u32 {
        self.0
            .iter()
            .filter(|unit| cards.contains(&unit.card) && unit.provides.includes(energy_type))
            .map(|unit| u32::from(unit.count))
            .sum()
    }

    /// `first` か `second` として働くエネルギーの個数。両方として働くものは 1 度だけ数える。
    pub(crate) fn count_of_either(&self, first: EnergyType, second: EnergyType) -> u32 {
        self.0
            .iter()
            .filter(|unit| unit.provides.includes(first) || unit.provides.includes(second))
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

    /// `types` のうち、カード `cards` のエネルギーで 1 個ずつ満たせるタイプの数の最大。1 枚で複数個ぶんのエネルギーは、
    /// その個数のタイプまで満たせる。
    pub(crate) fn types_covered(&self, cards: &[CardIdx], types: &[EnergyType]) -> usize {
        self.cover(cards, types, |unit| unit.count)
    }

    /// [`Self::types_covered`] と同じで、どの 1 枚も 1 個ぶんとしてだけ使う。
    pub(crate) fn types_covered_by_one_each(
        &self,
        cards: &[CardIdx],
        types: &[EnergyType],
    ) -> usize {
        self.cover(cards, types, |_| 1)
    }

    fn cover(
        &self,
        cards: &[CardIdx],
        types: &[EnergyType],
        count: impl Fn(&EnergyUnit) -> u8,
    ) -> usize {
        let slots: Vec<Provides> = (self.0.iter())
            .filter(|unit| cards.contains(&unit.card))
            .flat_map(|unit| std::iter::repeat_n(unit.provides, usize::from(count(unit))))
            .take(MOST_SLOTS)
            .collect();
        cover_types(types, &slots, 0)
    }

    /// 合わせて `need` 個以上になる、最も少ない枚数。足りなければ、すべての枚数。
    pub(crate) fn fewest_cards(&self, need: u32) -> usize {
        // ほとんどの場面では、どれも 1 個ぶん。
        if self.0.iter().all(|unit| unit.count == 1) {
            return usize::try_from(need).map_or(self.0.len(), |need| need.min(self.0.len()));
        }
        let mut counts: Vec<u32> = self.0.iter().map(|unit| u32::from(unit.count)).collect();
        counts.sort_unstable_by(|a, b| b.cmp(a));
        let mut sum = 0_u32;
        counts
            .into_iter()
            .take_while(|&count| {
                let short = sum < need;
                sum = sum.saturating_add(count);
                short
            })
            .count()
    }

    /// `cost` を払ったあとに残せる、`energy_type` として働くエネルギーの個数の最大。
    pub(crate) fn spare_of(&self, energy_type: EnergyType, cost: &Cost) -> u32 {
        let mut left = self.clone();
        let mut spare = 0;
        // 払えるまま取り除ける組は、どの順に取り除いても同じ大きさになる。
        for at in 0..left.0.len() {
            while let Some(unit) = left.0.get_mut(at)
                && unit.count > 0
                && unit.provides.includes(energy_type)
            {
                unit.count -= 1;
                if !left.pays(cost) {
                    if let Some(unit) = left.0.get_mut(at) {
                        unit.count += 1;
                    }
                    break;
                }
                spare += 1;
            }
        }
        spare
    }

    /// `types` のエネルギーを 1 個ずつ取り除いても、残りで `cost` を払えるか。すべてのタイプとして働くエネルギーも、
    /// 1 個で 1 つのタイプだけを満たす。
    pub(crate) fn pays_besides(&self, cost: &Cost, types: &[EnergyType]) -> bool {
        let Some((&first, rest)) = types.split_first() else {
            return self.pays(cost);
        };
        (0..self.0.len()).any(|at| {
            let mut left = self.clone();
            let unit = left.0.get_mut(at);
            let Some(unit) = unit.filter(|unit| unit.count > 0 && unit.provides.includes(first))
            else {
                return false;
            };
            unit.count -= 1;
            left.pays_besides(cost, rest)
        })
    }

    /// `cost` を払えるか（上級ガイド p.4）。タイプの指定はそのタイプとして働くエネルギーで、【無】は残りの
    /// どのエネルギーでも満たす。複数のタイプとして働くエネルギーは、1 個ごとに 1 つの指定だけを満たす。
    pub(crate) fn pays(&self, cost: &Cost) -> bool {
        // 個数が足りないことが多いので、先に見る。
        let typed = u32::try_from(cost.typed.len()).unwrap_or(u32::MAX);
        let less = u32::from(cost.less);
        let count_needed = typed.saturating_add(u32::from(cost.colorless));
        if self.total().saturating_add(less) < count_needed {
            return false;
        }
        let types: SmallVec<[(EnergyType, u32); 4]> = distinct(&cost.typed)
            .map(|energy_type| (energy_type, count(&cost.typed, energy_type)))
            .collect();
        // 指定のどの組み合わせにも、そのどれかを満たす個数が足りれば、すべての指定に当てられる（ホールの定理）。
        // 足りない個数がどれも `less` までなら、その個数を除いて当てられる。
        (1_u32..1 << types.len()).all(|set| {
            let chosen = || (0..).zip(&types).filter(move |(i, _)| set & (1 << i) != 0);
            let need: u32 = chosen().map(|(_, (_, count))| count).sum();
            let fits = |unit: &&EnergyUnit| chosen().any(|(_, &(t, _))| unit.provides.includes(t));
            let supply: u32 = (self.0.iter().filter(fits))
                .map(|unit| u32::from(unit.count))
                .sum();
            supply.saturating_add(less) >= need
        })
    }
}

/// ついているエネルギーを合わせて `count` 個選ぶとき、`cards` 枚で `units` 個ぶんを選んだあとに、あと何枚まで
/// 選べるか。
///
/// 1 枚で複数個ぶんのエネルギーは、その個数までのどの数ぶんとして選んでもよいので、`count` 枚まで選べる（公式
/// Q&A のフライゴン「デザートウインド」とメガニウム、シザリガー「ダブルニッパー」、ダッシュポーチ）。C++ 版は、
/// 合わせて `count` 個に届いたところで終える。
pub(crate) fn most_more_cards(rules: RuleSet, count: u32, cards: u32, units: u32) -> u32 {
    count.saturating_sub(match rules {
        RuleSet::Official => cards,
        RuleSet::CabtCompatible => units,
    })
}

/// ワザに必要なエネルギー。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Cost {
    /// 【無】以外の指定。ほとんどのワザで、ヒープを確保せずに済む数。
    pub(crate) typed: SmallVec<[EnergyType; 4]>,
    /// 【無】の数。
    pub(crate) colorless: u8,
    /// 少なくなる個数。どの指定から減らしてもよい。
    pub(crate) less: u8,
}

impl Cost {
    /// 要るエネルギーの数。
    pub(crate) fn total(&self) -> u32 {
        let typed = u32::try_from(self.typed.len()).unwrap_or(u32::MAX);
        typed
            .saturating_add(u32::from(self.colorless))
            .saturating_sub(u32::from(self.less))
    }

    /// カードの表記どおりの必要なエネルギー。
    pub(crate) fn printed(cost: &[EnergyType]) -> Self {
        let typed: SmallVec<[EnergyType; 4]> = cost
            .iter()
            .copied()
            .filter(|&t| t != EnergyType::Colorless)
            .collect();
        let colorless = cost.len() - typed.len();
        Self {
            typed,
            colorless: u8::try_from(colorless).unwrap_or(u8::MAX),
            less: 0,
        }
    }
}

/// [`cover_types`] で使ったエネルギーを 1 ビットずつ持つ数。これより多くはつかない。
const MOST_SLOTS: usize = 128;

/// まだ使っていない `slots` で、`types` を先頭から順に 1 個ずつ満たすときの、満たせる数の最大。`used` は使った
/// ものの印。
fn cover_types(types: &[EnergyType], slots: &[Provides], used: u128) -> usize {
    let Some((&first, rest)) = types.split_first() else {
        return 0;
    };
    let skipped = cover_types(rest, slots, used);
    let mut tried: Vec<Provides> = Vec::new();
    let taken = (0_u32..).zip(slots).filter_map(|(at, &provides)| {
        let bit = 1_u128 << at;
        // 同じ働きのエネルギーは、どれを使っても同じ。
        if used & bit != 0 || !provides.includes(first) || tried.contains(&provides) {
            return None;
        }
        tried.push(provides);
        Some(1 + cover_types(rest, slots, used | bit))
    });
    taken.max().unwrap_or(0).max(skipped)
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
