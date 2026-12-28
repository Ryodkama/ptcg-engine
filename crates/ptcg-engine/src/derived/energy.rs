//! 付いているエネルギーの数え方と、ワザに必要なエネルギー（docs/design-effects.md 8.2 の層 3）。

use smallvec::SmallVec;

use crate::catalog::{EnergyType, Provides};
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

    /// すでに `paid` 個（そのうち最も少ない 1 枚が `smallest` 個）を払ったあと、合わせて `count` 個を
    /// 払い切るのに選べるカード。選び終えたときに、どの 1 枚を除いても足りなくなる選び方に
    /// 入るものだけを返す（p.24、30）。払い切れないときは、すべてを返す。並びはつけた順。
    pub(crate) fn cover_candidates(
        &self,
        paid: u32,
        smallest: Option<u32>,
        count: u32,
    ) -> Vec<CardIdx> {
        if paid >= count {
            return Vec::new();
        }
        // どれも 1 個ぶんなら、どの選び方でも余らない。特殊エネルギーが無ければ、いつもこうなる。
        let all_single = self.0.iter().all(|unit| unit.count == 1);
        if all_single && smallest.is_none_or(|smallest| smallest == 1) {
            return self.0.iter().map(|unit| unit.card).collect();
        }
        let need = count - paid;
        let units: Vec<u32> = self.0.iter().map(|unit| u32::from(unit.count)).collect();
        let usable: Vec<bool> = (0..units.len())
            .map(|i| covers_with(&units, i, need, smallest))
            .collect();
        if !usable.contains(&true) {
            return self.0.iter().map(|unit| unit.card).collect();
        }
        self.0
            .iter()
            .zip(usable)
            .filter_map(|(unit, usable)| usable.then_some(unit.card))
            .collect()
    }

    /// すでに `paid` 個（そのうち最も少ない 1 枚が `smallest` 個）を選んだあと、合わせて `count` 個まで
    /// 選ぶのに、続けて選べるカード。選び終えるのはいつでもよいので、選んだところまでが、どの 1 枚を除いても
    /// 足りなくなる選び方なら選べる。並びはつけた順。
    pub(crate) fn up_to_candidates(
        &self,
        paid: u32,
        smallest: Option<u32>,
        count: u32,
    ) -> Vec<CardIdx> {
        let fits = |unit: &&EnergyUnit| {
            let own = u32::from(unit.count);
            let least = smallest.map_or(own, |smallest| smallest.min(own));
            paid < count && paid.saturating_add(own).saturating_sub(least) < count
        };
        self.0.iter().filter(fits).map(|unit| unit.card).collect()
    }

    /// `types` のうち、カード `cards` のエネルギーで 1 個ずつ満たせるタイプの数の最大。1 枚で複数個ぶんのエネルギーは、
    /// その個数のタイプまで満たせる。
    pub(crate) fn types_covered(&self, cards: &[CardIdx], types: &[EnergyType]) -> usize {
        let slots: Vec<Provides> = (self.0.iter())
            .filter(|unit| cards.contains(&unit.card))
            .flat_map(|unit| std::iter::repeat_n(unit.provides, usize::from(unit.count)))
            .take(MOST_SLOTS)
            .collect();
        cover_types(types, &slots, 0)
    }

    /// 合わせて `need` 個以上になる、最も少ない枚数。足りなければ、すべての枚数。
    pub(crate) fn fewest_cards(&self, need: u32) -> usize {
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

/// `units[i]` を含み、合計が `need` 以上で、最も少ない 1 枚（すでに払った `smallest` も含める）を
/// 除くと `need` に届かない選び方があるか。最も少ない個数ごとに、届く合計を数え上げる。
fn covers_with(units: &[u32], i: usize, need: u32, smallest: Option<u32>) -> bool {
    let Some(&own) = units.get(i) else {
        return false;
    };
    let mut mins: Vec<u32> = units.iter().copied().chain(smallest).collect();
    mins.sort_unstable();
    mins.dedup();
    mins.into_iter().any(|min| {
        // 選んだカードとすでに払ったものが、どれも `min` 個以上で、`min` 個のものを含む。
        if min == 0 || own < min || smallest.is_some_and(|s| s < min) {
            return false;
        }
        // 合計は need 以上 need + min 未満。
        let cap = need.saturating_add(min);
        let Ok(size) = usize::try_from(cap) else {
            return false;
        };
        // 合計ごとに、（`min` 個のものを含まずに届くか、含んで届くか）。
        let mut reach = vec![(false, false); size];
        let start = usize::try_from(own).unwrap_or(usize::MAX);
        let has = own == min || smallest == Some(min);
        match reach.get_mut(start) {
            Some(slot) if has => slot.1 = true,
            Some(slot) => slot.0 = true,
            None => return false,
        }
        for (j, &unit) in units.iter().enumerate() {
            if j == i || unit < min {
                continue;
            }
            let Ok(step) = usize::try_from(unit) else {
                continue;
            };
            for sum in (0..size.saturating_sub(step)).rev() {
                let (without, with) = reach.get(sum).copied().unwrap_or_default();
                if let Some(slot) = reach.get_mut(sum + step) {
                    if unit == min {
                        slot.1 |= without || with;
                    } else {
                        slot.0 |= without;
                        slot.1 |= with;
                    }
                }
            }
        }
        let low = usize::try_from(need).unwrap_or(usize::MAX);
        reach.iter().skip(low).any(|slot| slot.1)
    })
}
