//! ハンドルの表。番号は種類によらず続きにして使い回さないので、種類の違うものや解放済みのものを見分けられる。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use ptcg_cards::CardDb;

use crate::error::{Code, Failure, catch, run};
use crate::game::Match;
use crate::info::Info;
use crate::memory::live_buffers;
use crate::state::State;

/// 0 は「無し」に使う。
static NEXT: AtomicU64 = AtomicU64::new(1);

/// ハンドルとバッファに付ける、使い回さない番号。
pub(crate) fn next_id() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(crate) static CARDS: Table<CardDb> = Table::new("カードの定義");
pub(crate) static GAMES: Table<Mutex<Match>> = Table::new("対戦");
pub(crate) static INFOS: Table<Info> = Table::new("見えるものだけの情報");
pub(crate) static STATES: Table<Mutex<State>> = Table::new("探索の状態");

/// 1 種類のハンドルの表。
pub(crate) struct Table<T> {
    name: &'static str,
    items: RwLock<BTreeMap<u64, Arc<T>>>,
}

impl<T> Table<T> {
    const fn new(name: &'static str) -> Self {
        Self {
            name,
            items: RwLock::new(BTreeMap::new()),
        }
    }

    pub(crate) fn insert(&self, item: T) -> u64 {
        let handle = next_id();
        let mut items = self.items.write().unwrap_or_else(PoisonError::into_inner);
        items.insert(handle, Arc::new(item));
        handle
    }

    /// 使っている間に別のスレッドが解放しても、返したものは使い終わるまで残る。
    pub(crate) fn get(&self, handle: u64) -> Result<Arc<T>, Failure> {
        let items = self.items.read().unwrap_or_else(PoisonError::into_inner);
        let item = items.get(&handle).map(Arc::clone);
        item.ok_or_else(|| self.missing(handle))
    }

    /// 解放する。0 には何もしない。
    pub(crate) fn free(&self, handle: u64) -> i32 {
        run(|| {
            if handle == 0 {
                return Ok(());
            }
            let mut items = self.items.write().unwrap_or_else(PoisonError::into_inner);
            let item = items.remove(&handle);
            // 中身を片付ける間、ほかのスレッドを待たせない。
            drop(items);
            item.map(drop).ok_or_else(|| self.missing(handle))
        })
    }

    fn missing(&self, handle: u64) -> Failure {
        let name = self.name;
        Failure::new(Code::Handle, format!("{name}のハンドル {handle} が無い"))
    }

    fn len(&self) -> usize {
        let items = self.items.read().unwrap_or_else(PoisonError::into_inner);
        items.len()
    }
}

impl<T> Table<Mutex<T>> {
    /// 変えずに使う。途中で panic しても、続けて使える。
    pub(crate) fn read<R>(
        &self,
        handle: u64,
        body: impl FnOnce(&T) -> Result<R, Failure>,
    ) -> Result<R, Failure> {
        let item = self.get(handle)?;
        let item = item.lock().map_err(|_| self.broken(handle))?;
        catch(|| body(&item))?
    }

    /// 変える。途中で panic したら、状態が半端になっているので、解放のほかは受け付けなくする。
    pub(crate) fn write<R>(
        &self,
        handle: u64,
        body: impl FnOnce(&mut T) -> Result<R, Failure>,
    ) -> Result<R, Failure> {
        let item = self.get(handle)?;
        let mut item = item.lock().map_err(|_| self.broken(handle))?;
        // ここで panic すると、ロックに壊れた印が付く。
        body(&mut item)
    }

    fn broken(&self, handle: u64) -> Failure {
        let name = self.name;
        Failure::internal(format!(
            "{name}のハンドル {handle} は、不具合で止まったので使えない"
        ))
    }
}

/// 解放していないハンドルとバッファの数。漏れを調べるのに使う。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_live_objects() -> usize {
    let counts = [CARDS.len(), GAMES.len(), INFOS.len(), STATES.len()];
    counts.iter().sum::<usize>() + live_buffers()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_breaks_only_what_it_was_changing() {
        static NUMBERS: Table<Mutex<u32>> = Table::new("数");
        let handle = NUMBERS.insert(Mutex::new(1));
        let read = NUMBERS.read(handle, |_| -> Result<(), _> { panic!("読む") });
        assert!(read.is_err());
        assert_eq!(NUMBERS.read(handle, |n| Ok(*n)).unwrap(), 1);
        let internal = Code::Internal as i32;
        assert_eq!(
            run(|| NUMBERS.write(handle, |_| panic!("変える"))),
            internal
        );
        assert_eq!(run(|| NUMBERS.read(handle, |_| Ok(()))), internal);
        assert_eq!(run(|| NUMBERS.write(handle, |_| Ok(()))), internal);
        assert_eq!(NUMBERS.free(handle), 0);
        assert_eq!(NUMBERS.free(handle), Code::Handle as i32);
        assert_eq!(NUMBERS.free(0), 0);
    }
}
