//! 値と、その値から求めた結果を一緒に持つ。値を変えられる形で借りると、覚えた結果は必ず消える。
//!
//! 変える処理がそれぞれ消すのでは、消し忘れて古い結果を使うおそれがある。`&mut` を渡すところを
//! [`Cached::deref_mut`] だけにして、消し忘れを書けないようにする。

use std::ops::{Deref, DerefMut};

/// 覚えた結果を、使えないものにする。
pub(crate) trait Forget: Default {
    fn forget(&mut self);

    /// 値のうち、結果にほとんど影響しないものだけを変える前に呼ぶ。影響しないと分かっていれば、覚えたままでよい。
    fn forget_if_minor_matters(&mut self) {
        self.forget();
    }
}

impl<T> Forget for Option<T> {
    fn forget(&mut self) {
        *self = None;
    }
}

/// 値 `T` と、それから求めた結果 `C`。`C` の既定値は「覚えていない」を表す。
///
/// 覚えた結果は値の一部ではないので、比べるときは見ない。
#[derive(Debug, Clone, Default)]
pub(crate) struct Cached<T, C> {
    value: T,
    cache: C,
}

impl<T, C: Default> Cached<T, C> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            value,
            cache: C::default(),
        }
    }

    /// 覚えた結果。
    pub(crate) fn cache(&self) -> &C {
        &self.cache
    }

    /// 値を、結果にほとんど影響しないものだけを変えるために借りる
    /// （[`Forget::forget_if_minor_matters`]）。
    pub(crate) fn minor_mut(&mut self) -> &mut T
    where
        C: Forget,
    {
        self.cache.forget_if_minor_matters();
        &mut self.value
    }

    /// 今の値から求めた `result` を覚える。
    pub(crate) fn remember(&mut self, result: C) {
        self.cache = result;
    }
}

impl<T, C> Deref for Cached<T, C> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T, C: Forget> DerefMut for Cached<T, C> {
    fn deref_mut(&mut self) -> &mut T {
        self.cache.forget();
        &mut self.value
    }
}

impl<T: PartialEq, C> PartialEq for Cached<T, C> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T: Eq, C> Eq for Cached<T, C> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutable_access_forgets_the_result_and_equality_ignores_it() {
        let mut list: Cached<Vec<u8>, Option<usize>> = Cached::new(vec![1, 2]);
        list.remember(Some(list.len()));
        assert_eq!(list.cache(), &Some(2));
        assert_eq!(list.clone().cache(), &Some(2));
        assert_eq!(list, Cached::new(vec![1, 2]));
        list.push(3);
        assert_eq!(list.cache(), &None);
    }
}
