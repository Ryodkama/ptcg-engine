//! エラーコードと、スレッドごとに覚える最後のエラー。

use std::any::Any;
use std::cell::RefCell;
use std::fmt::Display;
use std::panic::{self, AssertUnwindSafe};

use ptcg_api::ApplyError;

use crate::memory::{Buffer, Out};

/// 関数の戻り値。0 は成功。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Code {
    /// 引数が誤っている（NULL、範囲の外の番号、UTF-8 でない文字列など）。
    Argument = 1,
    /// ハンドルかバッファが無い。解放したか、違う種類か、返したものでない。
    Handle = 2,
    /// JSON か保存したものを読めない。
    Data = 3,
    /// デッキを対戦に使えない。
    Deck = 4,
    /// 今はその答えを受け付けない。対戦は変わらない。
    Refused = 5,
    /// 探索の状態を作れない場面か、仮定が見えているものと合わない。
    Assumption = 6,
    /// エンジンの不具合。
    Internal = 7,
}

/// 失敗した理由。
#[derive(Debug, Clone)]
pub(crate) struct Failure {
    code: Code,
    message: String,
    /// [`ApplyError`] の JSON。答えを受け付けなかったときだけ。
    refusal: String,
}

impl Failure {
    pub(crate) fn new(code: Code, message: impl Display) -> Self {
        Self {
            code,
            message: message.to_string(),
            refusal: String::new(),
        }
    }

    pub(crate) fn argument(message: impl Display) -> Self {
        Self::new(Code::Argument, message)
    }

    pub(crate) fn data(error: impl Display) -> Self {
        Self::new(Code::Data, error)
    }

    pub(crate) fn internal(error: impl Display) -> Self {
        Self::new(Code::Internal, error)
    }
}

impl From<ApplyError> for Failure {
    fn from(error: ApplyError) -> Self {
        Self {
            refusal: serde_json::to_string(&error).unwrap_or_default(),
            ..Self::new(Code::Refused, error)
        }
    }
}

thread_local! {
    static LAST: RefCell<Option<Failure>> = const { RefCell::new(None) };
}

/// 外に出す関数の中身を行う。失敗は覚えて、コードを返す。
pub(crate) fn run(body: impl FnOnce() -> Result<(), Failure>) -> i32 {
    let Err(failure) = catch(body).and_then(|result| result) else {
        return 0;
    };
    let code = failure.code as i32;
    // スレッドの終わりに呼ばれると、覚える場所がもう無い。
    let _ = LAST.try_with(|last| last.replace(Some(failure)));
    code
}

/// panic をエラーにする。
pub(crate) fn catch<T>(body: impl FnOnce() -> T) -> Result<T, Failure> {
    panic::catch_unwind(AssertUnwindSafe(body))
        .map_err(|payload| Failure::internal(panic_message(payload.as_ref())))
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    let text = payload.downcast_ref::<&str>().copied();
    text.or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("panic")
}

/// 覚えているエラーの一部を渡す。無ければ空。
fn last(out: *mut Buffer, read: impl FnOnce(&Failure) -> &str) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let text = LAST.try_with(|last| last.borrow().as_ref().map(|f| read(f).to_owned()));
        out.set(Buffer::new(
            text.ok().flatten().unwrap_or_default().into_bytes(),
        ));
        Ok(())
    })
}

/// このスレッドで最後に失敗した理由の文。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_last_error(out: *mut Buffer) -> i32 {
    last(out, |failure| &failure.message)
}

/// このスレッドで最後に失敗したのが、実際の対戦で答えを受け付けなかったためなら、その位置と理由の JSON。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_last_refusal(out: *mut Buffer) -> i32 {
    last(out, |failure| &failure.refusal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_becomes_an_internal_error() {
        let code = run(|| panic!("テストの {}", "panic"));
        assert_eq!(code, Code::Internal as i32);
        let message = LAST.with_borrow(|last| last.as_ref().map(|f| f.message.clone()));
        assert_eq!(message.as_deref(), Some("テストの panic"));
    }
}
