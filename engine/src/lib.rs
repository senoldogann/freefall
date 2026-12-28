//! The agent inside the app of the phone (`freefall::here`), one request at a time, and the voice (`../voice`) beside it. Swift reaches it through
//! the two C calls at the end; `include/freefall_here.h` describes them.

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use freefall::brain::{Brain, Endpoint, Thinker};
use freefall::companion::{FromApp, ToApp};
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::prompt;
use freefall::here::{self, Line, Shelf, Wish};
use freefall::jobs::Lasting;
use freefall::store::Passing;
use jiff::civil::DateTime;
use tokio::sync::mpsc::{self, UnboundedSender};

pub use freefall_voice::*;

type Tell = extern "C" fn(*const c_char, *mut c_void);

const BROKE: &str = "Bir aksilik oldu, iş yarım kalmış olabilir.";
/// Swift and Rust look at the same clock, but may believe in different time zones. Then every alarm would be wrong.
const SAME_TIME: Duration = Duration::from_secs(90);

/// One request, as the app has it.
#[derive(serde::Deserialize)]
struct Request {
    id: String,
    words: String,
    is_called: bool,
    by_phrase: bool,
    mode: Mode,
    /// All apps of the phone, as the tunnel tells them (`BridgeReply::Apps`).
    apps: Vec<App>,
    /// What the clock of the phone shows its owner.
    local_time: DateTime,
    /// Where a made-up model of a test answers. Nobody else is asked yet, so everything but this very device is refused.
    rehearsed_model: Option<String>,
}

/// Where the lines go. Swift promises that the context may be used from any thread until the last line.
#[derive(Clone, Copy)]
struct Listener(Tell, *mut c_void);

// SAFETY: see above; `include/freefall_here.h` says so, too.
unsafe impl Send for Listener {}

impl Listener {
    /// On the way. The last line comes from `end` alone: with it Swift gives up the context, and anything after it would use what is gone.
    fn tell(self, message: &ToApp) {
        if !is_last(message)
            && let Ok(line) = serde_json::to_string(message)
        {
            self.say(&line);
        }
    }

    /// Once, whatever came of it. A line that could not be written would leave the owner waiting for ever.
    fn end(self, message: Option<&ToApp>) {
        let line = message.filter(|message| is_last(message)).and_then(|message| serde_json::to_string(message).ok());
        self.say(&line.unwrap_or_else(|| format!(r#"{{"type":"failed","text":"{BROKE}"}}"#)));
    }

    fn say(self, line: &str) {
        let line = CString::new(line.replace('\0', " ")).unwrap_or_default();
        (self.0)(line.as_ptr(), self.1);
    }
}

fn is_last(message: &ToApp) -> bool {
    matches!(message, ToApp::Done { .. } | ToApp::Answer { .. } | ToApp::Failed { .. })
}

/// To the request that is being done.
static OPEN: Mutex<Option<UnboundedSender<FromApp>>> = Mutex::new(None);

fn open() -> std::sync::MutexGuard<'static, Option<UnboundedSender<FromApp>>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Since the phone was started, also while it slept.
fn clock() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `time` lives until it returns, and this clock is always there.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &raw mut time) };
    Duration::new(u64::try_from(time.tv_sec).unwrap_or(0), u32::try_from(time.tv_nsec).unwrap_or(0))
}

fn is_same_time(told: DateTime, own: DateTime) -> bool {
    told.duration_until(own).unsigned_abs() < SAME_TIME
}

/// Only a model on this very device, with nothing but a port behind it.
fn is_here(address: &str) -> bool {
    address.strip_prefix("http://127.0.0.1:").is_some_and(|rest| rest.split_once('/').map_or(rest, |(port, _)| port).parse::<u16>().is_ok())
}

/// Whoever thinks for this request. `None` if it cannot be begun.
fn mind(request: &Request, catalog: &Catalog) -> Option<Brain> {
    match &request.rehearsed_model {
        Some(address) if is_here(address) => {
            let endpoint = Endpoint { base: address.clone(), key: None, model: "rehearsed".into(), takes_effort: false };
            Some(Brain::start(&Thinker::Other(endpoint), &prompt::SYSTEM))
        }
        Some(_) => None,
        None => (request.is_called && here::known(&request.words, request.mode, catalog).is_some()).then(|| Brain::Nobody { why: "nobody thinks on the phone yet".into() }),
    }
}

fn begin(request: Request, listener: Listener) -> bool {
    if !is_same_time(request.local_time, jiff::Zoned::now().datetime()) {
        return false;
    }
    let catalog = Catalog::new(request.apps.clone());
    let Some(mut brain) = mind(&request, &catalog) else { return false };
    let (say, mut incoming) = mpsc::unbounded_channel();
    {
        let mut open = open();
        // its receiver is gone as soon as the last request is over
        if open.as_ref().is_some_and(|open| !open.is_closed()) {
            return false;
        }
        *open = Some(say);
    }
    let done = std::thread::Builder::new().name("agent".into()).spawn(move || {
        let last = catch_unwind(AssertUnwindSafe(|| {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
            Some(runtime.block_on(async {
                let (outgoing, mut lines) = mpsc::unbounded_channel();
                let wish = Wish { id: &request.id, words: &request.words, is_called: request.is_called, by_phrase: request.by_phrase };
                let mut jobs = Passing::default();
                let shelf = Shelf { jobs: &mut jobs, lasting: Lasting::Lost };
                let work = here::carry_out(&wish, request.mode, &catalog, &mut brain, shelf, Line { incoming: &mut incoming, outgoing: &outgoing }, &clock);
                tokio::pin!(work);
                let last = loop {
                    tokio::select! {
                        biased;
                        Some(message) = lines.recv() => listener.tell(&message),
                        last = &mut work => break last,
                    }
                };
                while let Ok(message) = lines.try_recv() {
                    listener.tell(&message);
                }
                last
            }))
        }));
        // whoever hears the last line may begin the next request at once
        incoming.close();
        listener.end(last.ok().flatten().as_ref());
    });
    done.is_ok()
}

/// # Safety
/// `request` ends with a zero; `tell` can be called with `context` from any thread until the last line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_begin(request: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let request = unsafe { CStr::from_ptr(request) };
    // a panic must not run into Swift: it would end the app
    catch_unwind(AssertUnwindSafe(|| serde_json::from_slice(request.to_bytes()).is_ok_and(|request| begin(request, Listener(tell, context))))).unwrap_or(false)
}

/// # Safety
/// `line` ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_hear(line: *const c_char) -> bool {
    // SAFETY: see above.
    let line = unsafe { CStr::from_ptr(line) };
    let Ok(message) = serde_json::from_slice::<FromApp>(line.to_bytes()) else { return false };
    open().as_ref().is_some_and(|open| open.send(message).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn keep(line: *const c_char, context: *mut c_void) {
        // SAFETY: the sender lives as long as the test, and lines come one after the other.
        let (told, line) = unsafe { (&*context.cast::<std::sync::mpsc::Sender<String>>(), CStr::from_ptr(line)) };
        told.send(line.to_string_lossy().into_owned()).expect("the test listens");
    }

    fn request(words: &str, local_time: DateTime, model: Option<&str>) -> String {
        serde_json::json!({ "id": "a1", "words": words, "is_called": true, "by_phrase": false, "mode": "smart", "local_time": local_time, "rehearsed_model": model,
            "apps": [{ "bundle_id": "com.apple.Preferences", "name": "Settings", "schemes": [] }] }).to_string()
    }

    fn ask(request: &str, told: &std::sync::mpsc::Sender<String>) -> bool {
        let request = CString::new(request).expect("no zero");
        // SAFETY: the tests wait for the last line.
        unsafe { freefall_here_begin(request.as_ptr(), keep, std::ptr::from_ref(told).cast_mut().cast()) }
    }

    fn hear(line: &str) -> bool {
        let line = CString::new(line).expect("no zero");
        // SAFETY: it lives until this returns.
        unsafe { freefall_here_hear(line.as_ptr()) }
    }

    /// All in one, because there is one agent for the whole app.
    #[test]
    fn one_request_after_the_other_is_done_over_two_calls() {
        let (told, lines) = std::sync::mpsc::channel::<String>();
        let now = jiff::Zoned::now().datetime();
        let next = || serde_json::from_str::<serde_json::Value>(&lines.recv_timeout(Duration::from_secs(10)).expect("a line")).expect("json");
        assert!(!hear(r#"{"type":"stop","id":"a1"}"#), "nothing is being done");
        for (why, nothing) in [
            ("needs a thought", request("Yarın yağmur yağarsa Ali'ye haber ver", now, None)),
            ("another time zone", request("Telefonu kilitle", now + jiff::Span::new().hours(1), None)),
            ("a model somewhere else", request("Telefonu kilitle", now, Some("https://example.com/v1"))),
            ("one that only looks near", request("Telefonu kilitle", now, Some("http://127.0.0.1:80@example.com/v1"))),
            ("no request", "{}".to_owned()),
        ] {
            assert!(!ask(&nothing, &told), "{why}");
        }
        for round in 0..2 {
            assert!(ask(&request("Telefonu kilitle", now, None), &told), "round {round}");
            assert!(!ask(&request("Telefonu kilitle", now, None), &told), "one at a time");
            let last = loop {
                let line = next();
                match line["type"].as_str() {
                    Some("bridge") => {
                        // the way is closed, and that is the answer to everything
                        let reply = serde_json::json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "error", "text": "closed" } });
                        // nobody waits for the last one, which takes our keyboard away
                        assert!(hear(&reply.to_string()) || line["op"]["op"] == "let_go", "{line}");
                    }
                    Some("failed" | "done" | "answer") => break line,
                    _ => {}
                }
            };
            assert_eq!(last["type"], "failed", "{last}");
        }
        assert!(lines.recv_timeout(Duration::from_millis(300)).is_err(), "the last line is the last one");
        assert!(!hear(r#"{"type":"stop","id":"a1"}"#), "it is over");
    }
}
