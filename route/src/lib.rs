//! Holds the way into the phone inside the packet tunnel of the app. iOS puts an app to sleep half a minute after it has left the
//! screen and takes its connections, but not its tunnel, and outside no new way is to be had.
//!
//! Swift asks through one C call (`include/freefall_route.h`). One thread does everything, one thing after the other.

use std::ffi::{CStr, CString, c_char, c_void};
use std::num::NonZeroU32;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use freefall::alone::{LocalPhone, Look};
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::image::{Image, ImageError};
use freefall::invitation::Invitation;
use freefall::remote::{PortSource, RouteFailure};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

type Tell = extern "C" fn(*const c_char, *mut c_void);

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Wish {
    /// Goes in at `port`, 0 for the usual one, out by the interface with the number `through`. A way that is open stays as it is.
    Open { port: u16, through: u32, port_source: Option<PortSource> },
    /// Whether the way is open and somebody answers at its other end.
    Ask,
    /// Reads the page in front and tells how much is on it.
    Look,
    /// Lets go of everything but the way.
    Rest,
    /// Answered when the way that is open now has ended.
    Gone,
    /// Gives the way up, because nobody answers at its other end.
    Drop,
    /// What the Mac wants done.
    Work { op: Box<BridgeOp> },
    /// Offers the phone to pair with itself, and is answered once the owner has agreed. A new one ends the one before.
    Invite,
    /// Whether one is let in with a record: goes in as `Open` does and out again. What is open stays as it is.
    Try { port: u16, through: u32, port_source: PortSource },
    /// Whether Apple's developer image is there.
    Image,
    /// Mounts the image that lies at `path`. Its ticket comes in the place of the record.
    Mount { path: PathBuf },
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Answer {
    /// `was_open`: nothing had to be done for it.
    Open { was_open: bool, ms: f64 },
    State { is_open: bool, answers: bool, ms: f64 },
    Looked { things: usize, is_locked: bool, was_anew: bool, ms: f64 },
    Resting,
    Gone { why: String },
    Dropped,
    /// `record`: what lets one in, in Base64.
    Accepted { record: String },
    LetIn,
    /// `question`: what Apple is to be asked for a ticket with, in Base64, if the image is missing.
    Image { is_listed: bool, #[serde(skip_serializing_if = "Option::is_none")] question: Option<String> },
    Mounted,
    /// What lies there is not Apple's image.
    Foreign,
    /// Swift takes these out as they stand here, so their order counts (`ios/Route/Holder.swift`).
    Worked { slow: String, failure: Option<RouteFailure>, reply: Box<BridgeReply> },
    Failed {
        why: String,
        is_open: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        failure: Option<RouteFailure>,
    },
}

/// Who is told, and with what. Swift promises that it may be used from any thread until it was called.
struct Caller(Tell, *mut c_void);

// SAFETY: see `include/freefall_route.h`.
unsafe impl Send for Caller {}

impl Caller {
    fn tell(self, answer: &Answer) {
        let line = serde_json::to_string(answer).unwrap_or_else(|_| r#"{"kind":"failed","why":"unwritable","is_open":false}"#.to_owned());
        let line = CString::new(line.replace('\0', " ")).unwrap_or_default();
        (self.0)(line.as_ptr(), self.1);
    }
}

struct Asked {
    wish: Wish,
    record: Vec<u8>,
    caller: Caller,
}

fn worker() -> &'static mpsc::UnboundedSender<Asked> {
    static WORKER: OnceLock<mpsc::UnboundedSender<Asked>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (ask, asked) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            // without a runtime nobody can be answered, and whoever asks hears that the channel is closed
            if let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                runtime.block_on(work(asked));
            }
        });
        ask
    })
}

async fn work(mut asked: mpsc::UnboundedReceiver<Asked>) {
    let mut held: Option<LocalPhone> = None;
    let mut waiting: Vec<Caller> = Vec::new();
    // whoever is invited is told as soon as this is dropped
    let mut _invited: Option<oneshot::Sender<()>> = None;
    loop {
        let next = tokio::select! {
            next = asked.recv() => next,
            why = gone(held.as_ref()), if !waiting.is_empty() => {
                waiting.drain(..).for_each(|caller| caller.tell(&Answer::Gone { why: why.clone() }));
                continue;
            }
        };
        let Some(Asked { wish, record, caller }) = next else { return };
        if matches!(wish, Wish::Gone) {
            waiting.push(caller);
            continue;
        }
        if matches!(wish, Wish::Invite) {
            let (end, ended) = oneshot::channel();
            _invited = Some(end);
            // he takes minutes for it, and nobody else has to wait meanwhile
            tokio::spawn(async move {
                let answer = tokio::select! {
                    answer = futures_util::FutureExt::catch_unwind(AssertUnwindSafe(invite())) => answer.unwrap_or_else(|_| failed("it broke", None)),
                    _ = ended => failed("begun anew", None),
                };
                caller.tell(&answer);
            });
            continue;
        }
        // a panic must neither run into Swift nor leave somebody waiting for ever
        let answer = futures_util::FutureExt::catch_unwind(AssertUnwindSafe(fulfil(wish, &record, &mut held))).await;
        caller.tell(&answer.unwrap_or_else(|_| failed("it broke", held.as_ref())));
    }
}

/// At once if there is no way.
async fn gone(held: Option<&LocalPhone>) -> String {
    match held {
        Some(phone) => phone.gone().await,
        None => "given up".to_owned(),
    }
}

async fn invite() -> Answer {
    let accepted = match Invitation::open().await {
        Ok(invitation) => invitation.accepted().await,
        Err(error) => Err(error),
    };
    match accepted {
        Ok(record) => Answer::Accepted { record: base64::engine::general_purpose::STANDARD.encode(record) },
        Err(error) => failed(error, None),
    }
}

/// iOS ends a tunnel that takes more than 50 MB, and what is mapped does not count.
fn mapped(path: &Path) -> std::io::Result<memmap2::Mmap> {
    let file = std::fs::File::open(path)?;
    // SAFETY: the file is our own, in the folder of the tunnel, and nobody writes to it once it has been fetched (`ios/Route/DeveloperImage.swift`).
    unsafe { memmap2::Mmap::map(&file) }
}

fn failed(why: impl ToString, held: Option<&LocalPhone>) -> Answer {
    Answer::Failed { why: why.to_string(), is_open: held.is_some_and(LocalPhone::is_open), failure: None }
}

async fn fulfil(wish: Wish, record: &[u8], held: &mut Option<LocalPhone>) -> Answer {
    let start = Instant::now();
    let ms = || start.elapsed().as_secs_f64() * 1000.0;
    if let Wish::Open { port, through, port_source } = wish {
        if held.as_ref().is_some_and(LocalPhone::is_open) {
            return Answer::Open { was_open: true, ms: ms() };
        }
        return match LocalPhone::enter(record, port, port_source.unwrap_or(PortSource::Explicit), NonZeroU32::new(through)).await {
            Ok(phone) => {
                *held = Some(phone);
                Answer::Open { was_open: false, ms: ms() }
            }
            Err(failure) => Answer::Failed {
                why: failure.to_string(),
                is_open: held.as_ref().is_some_and(LocalPhone::is_open),
                failure: Some(failure),
            },
        };
    }
    if let Wish::Try { port, through, port_source } = wish {
        return match LocalPhone::enter(record, port, port_source, NonZeroU32::new(through)).await {
            Ok(_) => Answer::LetIn,
            Err(failure) => Answer::Failed { why: failure.to_string(), is_open: held.as_ref().is_some_and(LocalPhone::is_open), failure: Some(failure) },
        };
    }
    if matches!(wish, Wish::Drop) {
        *held = None;
        return Answer::Dropped;
    }
    let Some(phone) = held.as_mut() else { return failed("nobody has gone in yet", None) };
    match wish {
        Wish::Open { .. } | Wish::Drop | Wish::Gone | Wish::Invite | Wish::Try { .. } => failed("answered above", Some(phone)),
        Wish::Ask => {
            let answers = phone.answers().await;
            Answer::State { is_open: phone.is_open(), answers, ms: ms() }
        }
        Wish::Look => match phone.look().await {
            Ok(Look { things, took, was_anew, is_locked }) => Answer::Looked { things, is_locked, was_anew, ms: took.as_secs_f64() * 1000.0 },
            Err(error) => failed(error, Some(phone)),
        },
        Wish::Image => match phone.image().await {
            Ok(Image::Listed) => Answer::Image { is_listed: true, question: None },
            Ok(Image::Unlisted) => Answer::Image { is_listed: false, question: None },
            Ok(Image::Missing { question }) => Answer::Image { is_listed: false, question: Some(base64::engine::general_purpose::STANDARD.encode(question)) },
            Err(error) => failed(error, Some(phone)),
        },
        Wish::Mount { path } => match mapped(&path) {
            Ok(disk) => match phone.mount(&disk, record).await {
                Ok(()) => Answer::Mounted,
                Err(ImageError::Foreign) => Answer::Foreign,
                Err(error) => failed(error, Some(phone)),
            },
            Err(error) => failed(format!("the image cannot be read: {}", error.kind()), Some(phone)),
        },
        Wish::Rest => match phone.rest() {
            Ok(()) => Answer::Resting,
            Err(error) => failed(error, Some(phone)),
        },
        Wish::Work { op } => {
            let reply = Box::new(phone.execute(*op).await);
            Answer::Worked { slow: phone.take_slow().unwrap_or_default(), failure: phone.take_service_failure(), reply }
        }
    }
}

/// See `include/freefall_route.h`.
///
/// # Safety
/// `wish` ends with a nought, `record` points to `length` bytes or is null, and `context` may be used from any thread until `tell` was
/// called.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_route_ask(wish: *const c_char, record: *const u8, length: usize, tell: Tell, context: *mut c_void) {
    let caller = Caller(tell, context);
    if wish.is_null() {
        return caller.tell(&failed("no wish", None));
    }
    // SAFETY: promised by the caller.
    let wish = match serde_json::from_slice(unsafe { CStr::from_ptr(wish) }.to_bytes()) {
        Ok(wish) => wish,
        Err(error) => return caller.tell(&failed(error, None)),
    };
    // SAFETY: promised by the caller.
    let record = if record.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(record, length) }.to_vec() };
    if let Err(mpsc::error::SendError(Asked { caller, .. })) = worker().send(Asked { wish, record, caller }) {
        caller.tell(&failed("nobody works here", None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn keep(line: *const c_char, context: *mut c_void) {
        // SAFETY: `ask` passes a sender that lives until it was used.
        let tell = unsafe { Box::from_raw(context.cast::<std::sync::mpsc::Sender<String>>()) };
        // SAFETY: the line ends with a nought.
        let _ = tell.send(unsafe { CStr::from_ptr(line) }.to_string_lossy().into_owned());
    }

    fn begin(wish: &str) -> std::sync::mpsc::Receiver<String> {
        let (tell, told) = std::sync::mpsc::channel::<String>();
        let wish = CString::new(wish).expect("a wish");
        // SAFETY: both live long enough.
        unsafe { freefall_route_ask(wish.as_ptr(), std::ptr::null(), 0, keep, Box::into_raw(Box::new(tell)).cast()) };
        told
    }

    fn ask(wish: &str) -> serde_json::Value {
        serde_json::from_str(&begin(wish).recv_timeout(std::time::Duration::from_secs(10)).expect("an answer")).expect("json")
    }

    #[test]
    fn an_invitation_ends_when_another_begins_and_keeps_nobody_waiting() {
        let first = begin(r#"{"do":"invite"}"#);
        let _second = begin(r#"{"do":"invite"}"#);
        assert!(first.recv_timeout(std::time::Duration::from_secs(10)).expect("an answer").contains("begun anew"));
        assert_eq!(ask(r#"{"do":"ask"}"#)["kind"], "failed");
    }

    #[test]
    fn everybody_is_answered_also_without_a_way() {
        for wish in ["nonsense", r#"{"do":"fly"}"#, r#"{"do":"ask"}"#, r#"{"do":"look"}"#, r#"{"do":"rest"}"#, r#"{"do":"image"}"#, r#"{"do":"mount","path":"/nowhere"}"#, r#"{"do":"work","op":{"op":"press_return"}}"#] {
            let answer = ask(wish);
            assert_eq!((answer["kind"].as_str(), answer["is_open"].as_bool()), (Some("failed"), Some(false)), "{wish}: {answer}");
        }
        assert_eq!(ask(r#"{"do":"gone"}"#)["kind"], "gone");
        // there is no tunnel on this Mac, and a record that is none is not even looked at
        let answer = ask(r#"{"do":"open","port":0,"through":0}"#);
        assert_eq!((answer["kind"].as_str(), answer["is_open"].as_bool()), (Some("failed"), Some(false)));
        assert_eq!(answer["failure"]["stage"], "tunnel_interface");
        assert_eq!(answer["failure"]["port"], 49152);
        assert_eq!(answer["failure"]["port_source"], "usual");
        assert_eq!(answer["failure"]["error"], "interface_unavailable");
        assert!(answer["failure"]["ms"].is_u64());
    }
}
