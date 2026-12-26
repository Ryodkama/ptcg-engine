//! 変数ごとの小さな表。使えるかの判定（`change`）は番の中の行動の一覧を作るたびに行い、1 つの効果の
//! 変数は数個なので、木ではなくビットと並びで持つ。

use smallvec::SmallVec;

use super::tree::Var;

/// 変数の集合。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct VarSet {
    /// 番号が 0〜127 の変数。
    low: u128,
    /// 番号が 128〜255 の変数。
    high: u128,
}

impl VarSet {
    fn only(var: Var) -> Self {
        let bit = 1 << (var.0 % 128);
        if var.0 < 128 {
            Self { low: bit, high: 0 }
        } else {
            Self { low: 0, high: bit }
        }
    }

    pub(super) fn contains(self, var: Var) -> bool {
        self.intersection(Self::only(var)) != Self::default()
    }

    pub(super) fn insert(&mut self, var: Var) {
        *self = self.union(Self::only(var));
    }

    pub(super) fn remove(&mut self, var: Var) {
        let var = Self::only(var);
        self.low &= !var.low;
        self.high &= !var.high;
    }

    #[must_use]
    pub(super) fn union(self, other: Self) -> Self {
        Self {
            low: self.low | other.low,
            high: self.high | other.high,
        }
    }

    #[must_use]
    pub(super) fn intersection(self, other: Self) -> Self {
        Self {
            low: self.low & other.low,
            high: self.high & other.high,
        }
    }
}

/// 変数から値を引く表。並びに意味は無い。
#[derive(Debug, Clone)]
pub(super) struct VarMap<T>(SmallVec<[(Var, T); 2]>);

impl<T> Default for VarMap<T> {
    fn default() -> Self {
        Self(SmallVec::new())
    }
}

impl<T> VarMap<T> {
    pub(super) fn get(&self, var: Var) -> Option<&T> {
        let found = self.0.iter().find(|(key, _)| *key == var);
        found.map(|(_, value)| value)
    }

    pub(super) fn insert(&mut self, var: Var, value: T) {
        self.remove(var);
        self.0.push((var, value));
    }

    pub(super) fn remove(&mut self, var: Var) {
        self.0.retain(|(key, _)| *key != var);
    }

    /// `other` でも同じ値のものだけを残す。
    pub(super) fn keep_same(&mut self, other: &Self)
    where
        T: PartialEq,
    {
        self.0.retain(|(var, value)| other.get(*var) == Some(value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_holds_every_variable_number() {
        for number in 0..=u8::MAX {
            let mut set = VarSet::default();
            set.insert(Var(number));
            assert!((0..=u8::MAX).all(|other| set.contains(Var(other)) == (other == number)));
            set.remove(Var(number));
            assert_eq!(set, VarSet::default());
        }
    }

    #[test]
    fn keep_same_drops_missing_and_different_values() {
        let mut map = VarMap::default();
        let mut other = VarMap::default();
        for (var, value) in [(0, 'a'), (1, 'b'), (2, 'c'), (1, 'd')] {
            map.insert(Var(var), value);
        }
        for (var, value) in [(1, 'd'), (2, 'x')] {
            other.insert(Var(var), value);
        }
        map.keep_same(&other);
        let values = [0, 1, 2].map(|var| map.get(Var(var)).copied());
        assert_eq!(values, [None, Some('d'), None]);
    }
}
