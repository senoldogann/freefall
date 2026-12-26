//! The part of Freefall that works on the phone itself, without a Mac. Swift reaches it through the C calls at the end;
//! `include/freefall_engine.h` describes them. The voice comes along with its own (`../voice/include`).

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use freefall::alone::LocalPhone;
use freefall::bridge::{BridgeOp, BridgeReply};
use tokio::runtime::Runtime;
use tokio::sync::Mutex as AsyncMutex;

pub use freefall_voice::*;

type Tell = extern "C" fn(*const c_char, *mut c_void);

/// Callback wrapper. The caller promises that its context may be used from any thread until the call completes.
#[derive(Clone, Copy)]
struct Callback(Tell, *mut c_void);

// SAFETY: see `include/freefall_engine.h`.
unsafe impl Send for Callback {}
// SAFETY: see `include/freefall_engine.h`.
unsafe impl Sync for Callback {}

impl Callback {
    fn call(&self, text: &str) {
        let cstr = CString::new(text.replace('\0', " ")).unwrap_or_default();
        (self.0)(cstr.as_ptr(), self.1);
    }
}

fn runtime() -> Result<&'static Runtime, String> {
    static RT: OnceLock<Result<Runtime, String>> = OnceLock::new();
    match RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
    }) {
        Ok(rt) => Ok(rt),
        Err(e) => Err(e.clone()),
    }
}

fn session_slot() -> &'static Mutex<Option<Arc<AsyncMutex<LocalPhone>>>> {
    static SLOT: OnceLock<Mutex<Option<Arc<AsyncMutex<LocalPhone>>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Connects to this phone's own RemotePairing daemon over the loopback packet tunnel (`10.7.0.1:<port>`).
/// Holds the live `LocalPhone` session for subsequent `freefall_engine_exec` calls.
///
/// # Safety
/// `record` points to `length` bytes; `tell` may be called with `context` from any thread until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_engine_connect(record: *const u8, length: usize, port: u16, tell: Tell, context: *mut c_void) -> bool {
    if record.is_null() || length == 0 {
        Callback(tell, context).call("missing pairing record");
        return false;
    }
    // SAFETY: caller guarantees `record` is valid for `length` bytes.
    let record = unsafe { std::slice::from_raw_parts(record, length) }.to_vec();
    let cb = Callback(tell, context);
    let result = catch_unwind(AssertUnwindSafe(|| {
        let rt = runtime()?;
        // Drop any stale session first so iOS releases the old accessibility client cleanly.
        {
            let mut slot = session_slot().lock().unwrap_or_else(PoisonError::into_inner);
            *slot = None;
        }
        let local = rt.block_on(LocalPhone::connect(&record, port)).map_err(|e| e.to_string())?;
        let mut slot = session_slot().lock().unwrap_or_else(PoisonError::into_inner);
        *slot = Some(Arc::new(AsyncMutex::new(local)));
        Ok::<(), String>(())
    }));
    match result {
        Ok(Ok(())) => true,
        Ok(Err(why)) => {
            cb.call(&why);
            false
        }
        Err(_) => {
            cb.call("engine panicked during connect");
            false
        }
    }
}

/// Returns whether a local `Phone` session is currently open and alive.
#[unsafe(no_mangle)]
pub extern "C" fn freefall_engine_is_alive() -> bool {
    let Ok(rt) = runtime() else { return false };
    let session = session_slot().lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(session) = session else { return false };
    rt.block_on(async move {
        let guard = session.lock().await;
        guard.is_alive()
    })
}

/// Drops the local `Phone` session cleanly (releasing `remoteAXService` for the Mac).
#[unsafe(no_mangle)]
pub extern "C" fn freefall_engine_disconnect() {
    let mut slot = session_slot().lock().unwrap_or_else(PoisonError::into_inner);
    *slot = None;
}

/// Executes one `BridgeOp` (JSON) asynchronously on the Tokio runtime and invokes `on_reply` with the `BridgeReply` JSON.
///
/// # Safety
/// `op_json` is a valid NUL-terminated UTF-8 string; `on_reply` and `context` remain valid until `on_reply` is invoked once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_engine_exec(op_json: *const c_char, on_reply: Tell, context: *mut c_void) {
    let cb = Callback(on_reply, context);
    let send_err = |msg: &str| {
        let json = serde_json::to_string(&BridgeReply::Error { text: msg.to_owned() }).unwrap_or_else(|_| r#"{"kind":"error","text":"encode"}"#.into());
        cb.call(&json);
    };
    if op_json.is_null() {
        return send_err("null op_json");
    }
    // SAFETY: caller guarantees `op_json` is a valid NUL-terminated C string.
    let Ok(op_str) = unsafe { CStr::from_ptr(op_json) }.to_str() else {
        return send_err("invalid utf-8");
    };
    let op: BridgeOp = match serde_json::from_str(op_str) {
        Ok(op) => op,
        Err(e) => return send_err(&format!("invalid op: {e}")),
    };
    let Ok(rt) = runtime() else {
        return send_err("runtime unavailable");
    };
    let session = session_slot().lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(session) = session else {
        let json = serde_json::to_string(&BridgeReply::AxClosed).unwrap_or_else(|_| r#"{"kind":"ax_closed"}"#.into());
        cb.call(&json);
        return;
    };
    rt.spawn(async move {
        let reply = {
            let mut guard = session.lock().await;
            guard.execute(op).await
        };
        // If the accessibility connection dropped, clear the dead session so the app notices.
        if matches!(reply, BridgeReply::AxClosed) {
            let alive = {
                let guard = session.lock().await;
                guard.is_alive()
            };
            if !alive {
                let mut slot = session_slot().lock().unwrap_or_else(PoisonError::into_inner);
                *slot = None;
            }
        }
        let json = serde_json::to_string(&reply).unwrap_or_else(|_| r#"{"kind":"error","text":"encode"}"#.into());
        cb.call(&json);
    });
}

/// Reaches this phone's own developer services through the tunnel of the app and tells how far it got and how long each step
/// took. Returns when it is done.
///
/// # Safety
/// `record` points to `length` bytes; `tell` can be called with `context` from any thread until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_engine_try(record: *const u8, length: usize, port: u16, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let record = unsafe { std::slice::from_raw_parts(record, length) }.to_vec();
    let listener = Callback(tell, context);
    // a panic must not run into Swift: it would end the app
    let done = catch_unwind(AssertUnwindSafe(|| {
        let rt = runtime()?;
        rt.block_on(freefall::alone::try_out(&record, port, &|line| listener.call(line))).map_err(|error| error.to_string())
    }));
    match done {
        Ok(Ok(())) => true,
        Ok(Err(why)) => {
            listener.call(&format!("it did not work: {why}"));
            false
        }
        Err(_) => {
            listener.call("it broke");
            false
        }
    }
}
