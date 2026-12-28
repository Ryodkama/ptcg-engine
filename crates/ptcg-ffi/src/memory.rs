//! 呼び出し側とやり取りするメモリ。生のポインターに触れるのは、このファイルだけにする。

use std::collections::BTreeMap;
use std::ffi::c_char;
use std::mem;
use std::ptr;
use std::slice;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ptcg_engine::CardId;

use crate::error::{Code, Failure, run};
use crate::handle::next_id;

/// 渡している間のバッファ。鍵は [`Buffer::id`]。アドレスは使い直されるので、古い写しを見分けられない。
static BUFFERS: Mutex<BTreeMap<u64, Vec<u8>>> = Mutex::new(BTreeMap::new());

fn buffers() -> MutexGuard<'static, BTreeMap<u64, Vec<u8>>> {
    BUFFERS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 渡している間のバッファの数。
pub(crate) fn live_buffers() -> usize {
    buffers().len()
}

/// 呼び出し側に渡す文字列。`len` に含まない 0 を最後に付ける。
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct Buffer {
    /// 中身。無ければ NULL。
    pub data: *const c_char,
    /// 長さ（バイト）。
    pub len: usize,
    /// 解放するときに照らし合わせる番号。空なら 0。
    pub id: u64,
}

impl Default for Buffer {
    fn default() -> Self {
        Self {
            data: ptr::null(),
            len: 0,
            id: 0,
        }
    }
}

impl Buffer {
    pub(crate) fn new(mut bytes: Vec<u8>) -> Self {
        let len = bytes.len();
        bytes.push(0);
        let data = bytes.as_ptr();
        let id = next_id();
        buffers().insert(id, bytes);
        Self {
            data: data.cast(),
            len,
            id,
        }
    }

    pub(crate) fn json(value: &impl serde::Serialize) -> Result<Self, Failure> {
        serde_json::to_vec(value)
            .map(Self::new)
            .map_err(Failure::internal)
    }
}

/// 結果を書く先。失敗したときに前の値が残らないよう、始めに空にする。
pub(crate) struct Out<'a, T>(&'a mut T);

impl<T: Default> Out<'_, T> {
    /// # Safety
    ///
    /// `to` は、NULL か、呼び出しの間ほかから触られない、`T` を書ける場所。
    pub(crate) unsafe fn new(to: *mut T) -> Result<Self, Failure> {
        check(to)?;
        // SAFETY: NULL でなく、並びも合い、書けることは呼び出し側が守る。初めは値が無いこともあるので、
        // 参照を作る前に書く。
        unsafe {
            to.write(T::default());
            Ok(Self(&mut *to))
        }
    }

    /// NULL なら `None`。
    ///
    /// # Safety
    ///
    /// [`Out::new`] と同じ。
    pub(crate) unsafe fn optional(to: *mut T) -> Result<Option<Self>, Failure> {
        if to.is_null() {
            return Ok(None);
        }
        // SAFETY: 呼び出し側が同じ決まりを守る。
        unsafe { Self::new(to) }.map(Some)
    }

    pub(crate) fn set(self, value: T) {
        *self.0 = value;
    }
}

fn check<T>(pointer: *const T) -> Result<(), Failure> {
    if pointer.is_null() {
        return Err(Failure::argument("ポインターが NULL"));
    }
    if !pointer.is_aligned() {
        return Err(Failure::argument("ポインターの並びが型と合わない"));
    }
    Ok(())
}

/// `len` 個の並び。0 個なら NULL でもよい。
///
/// # Safety
///
/// `data` は、NULL か、呼び出しの間変わらない、`len` 個の `T` を読める場所。
unsafe fn items<'a, T>(data: *const T, len: usize) -> Result<&'a [T], Failure> {
    if len == 0 {
        return Ok(&[]);
    }
    check(data)?;
    if len > isize::MAX.unsigned_abs() / mem::size_of::<T>().max(1) {
        return Err(Failure::argument("長さが大きすぎる"));
    }
    // SAFETY: NULL でなく、並びと大きさも合い、読めることは呼び出し側が守る。
    Ok(unsafe { slice::from_raw_parts(data, len) })
}

/// バイト列。
///
/// # Safety
///
/// `data` は、NULL か、呼び出しの間変わらない、`len` バイトを読める場所。
pub(crate) unsafe fn bytes<'a>(data: *const c_char, len: usize) -> Result<&'a [u8], Failure> {
    // SAFETY: 呼び出し側が同じ決まりを守る。
    unsafe { items(data.cast(), len) }
}

/// UTF-8 の文字列。
///
/// # Safety
///
/// [`bytes`] と同じ。
pub(crate) unsafe fn text<'a>(data: *const c_char, len: usize) -> Result<&'a str, Failure> {
    // SAFETY: 呼び出し側が同じ決まりを守る。
    let bytes = unsafe { bytes(data, len)? };
    str::from_utf8(bytes).map_err(|_| Failure::argument("文字列が UTF-8 でない"))
}

/// デッキ。
///
/// # Safety
///
/// `cards` は、NULL か、呼び出しの間変わらない、`count` 個のカード ID を読める場所。
pub(crate) unsafe fn deck(cards: *const u32, count: usize) -> Result<Vec<CardId>, Failure> {
    // SAFETY: 呼び出し側が同じ決まりを守る。
    let ids = unsafe { items(cards, count)? };
    Ok(ids.iter().copied().map(CardId).collect())
}

/// 乱数の種。
///
/// # Safety
///
/// `seed` は、NULL か、32 バイトを読める場所。
pub(crate) unsafe fn seed(seed: *const u8) -> Result<[u8; 32], Failure> {
    // SAFETY: 呼び出し側が同じ決まりを守る。
    let bytes = unsafe { items(seed, 32)? };
    <[u8; 32]>::try_from(bytes).map_err(Failure::internal)
}

/// バッファを解放し、`buffer` を空にする。NULL と空のバッファには何もしない。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_buffer_free(buffer: *mut Buffer) -> i32 {
    run(|| {
        if buffer.is_null() {
            return Ok(());
        }
        check(buffer)?;
        // SAFETY: NULL でなく、並びも合う。値が入っていて書けることは、呼び出し側が守る。
        let Buffer { data, id, .. } = unsafe { buffer.replace(Buffer::default()) };
        if data.is_null() && id == 0 {
            return Ok(());
        }
        let freed = buffers().remove(&id);
        freed.map(drop).ok_or_else(|| {
            Failure::new(Code::Handle, "解放したバッファか、返したものでないバッファ")
        })
    })
}
