//! 複製した状態の間で共有し、変えるときに初めて写す値。
//!
//! 探索では状態を何度も複製するが、1 手で変わるのは一部だけなので、大きな部分は共有する。
//! 変えるには [`Shared::deref_mut`] を通るしかないので、共有したまま変えることはない。

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// 共有している値。使う側からは `T` と同じに見える。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shared<T>(Arc<T>);

impl<T> Shared<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Arc::new(value))
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> DerefMut for Shared<T> {
    /// ほかの状態と共有していれば、写してから返す。
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_does_not_reach_the_other_owner() {
        let original = Shared::new(vec![1, 2]);
        let mut copy = original.clone();
        assert!(Arc::ptr_eq(&original.0, &copy.0));
        copy.push(3);
        assert_eq!(
            (original.as_slice(), copy.as_slice()),
            (&[1, 2][..], &[1, 2, 3][..])
        );
        // 共有していなければ、写さない。
        let before = Arc::as_ptr(&copy.0);
        copy.push(4);
        assert_eq!(Arc::as_ptr(&copy.0), before);
    }
}
