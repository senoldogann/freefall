//! Drives the iPhone's local `Phone` session (`crate::alone`) from the Mac over `crate::companion`, so that every screen read,
//! tap, swipe, typing, screenshot and ability runs on the phone itself. Pages that are read for the model lose their secrets there,
//! while the Mac's Claude brain, memory, habits, jobs and consent judge stay unchanged.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};
use tracing::warn;

use crate::ax::{self, Act, AxError, Element, ObjectRef, Param, Request, Response, Skeleton, Translator, Untold};
use crate::core::action::Direction;
use crate::core::command::{Command, HackOp, Place};
use crate::core::conceal::{self, Concealed};
use crate::core::layout::Installed;
use crate::core::screen::{Item, Screen, has_reached};
use crate::here::turns::{Front, Seat, Turn};
use crate::phone::{PhoneError, Spot};
use crate::ports::Device;
use crate::watch::{self, Looked, Pages, Until, Wait};

/// Serializable form of `ax::Request` (`params` uses `String` keys instead of `&'static str`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WireRequest {
    pub kind: i64,
    pub attribute: i64,
    pub action: i64,
    pub object: Option<ObjectRef>,
    pub params: Vec<(String, Param)>,
    pub client: i64,
}

impl From<Request> for WireRequest {
    fn from(r: Request) -> Self {
        Self {
            kind: r.kind,
            attribute: r.attribute,
            action: r.action,
            object: r.object,
            params: r.params.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
            client: r.client,
        }
    }
}

impl WireRequest {
    pub fn into_request(self) -> Option<Request> {
        let mut params = Vec::with_capacity(self.params.len());
        for (k, v) in self.params {
            let key: &'static str = match k.as_str() {
                "point" => "point",
                "displayId" => "displayId",
                "pid" => "pid",
                "value" => "value",
                "attributes" => "attributes",
                _ => return None,
            };
            params.push((key, v));
        }
        Some(Request { kind: self.kind, attribute: self.attribute, action: self.action, object: self.object, params, client: self.client })
    }
}

/// What a wheel shows and what it is to show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turning {
    pub from: String,
    pub wanted: String,
}

/// Something of the vault on its way into a field. It is never printed.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hidden(pub String);

impl std::fmt::Debug for Hidden {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("(hidden)")
    }
}

/// One operation the Mac asks the phone's local Rust engine to execute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum BridgeOp {
    ReadFront { skeleton: Skeleton, asks_for_code: bool, until: Until },
    /// Does something, and looks if it was done.
    Act { request: WireRequest, skeleton: Skeleton, asks_for_code: bool, until: Until },
    ReadPanel { panel: Place, asks_for_code: bool },
    /// With `turning` the request is the first step of a wheel, and the phone goes on until it is there. An app from before 2026-12-28 does
    /// that one step only.
    AxAsk { request: WireRequest, #[serde(default, skip_serializing_if = "Option::is_none")] turning: Option<Turning> },
    ReopenEyes,
    /// Reads on from the page in front, at most so many pages and letters.
    ReadOn { direction: Direction, pages: usize, most: usize, asks_for_code: bool, #[serde(default, skip_serializing_if = "Option::is_none")] end: Option<ObjectRef> },
    Open { bundle_id: String, link: Option<String> },
    /// The same, answered when it is in front.
    GoTo { bundle_id: String, link: Option<String> },
    /// The app the owner was in before he spoke, or the home screen if nobody knows it.
    BringBack,
    /// Our app is coming to the front and asks which one it covers, for `BringBack`. The app alone asks this, at once.
    LookBehind,
    Touch { spot: Spot, hold_ms: u64 },
    Drag { start: Spot, end: Spot, ms: u64, #[serde(default)] rests: bool },
    TypeText { field: ObjectRef, text: String },
    /// Fills a field from the vault of the app. The app alone does this: it puts `TypeHidden` in its place, and nobody else ever sees what that holds.
    Fill { field: ObjectRef, entry: String, part: String },
    /// Like `TypeText`, and from then on nobody who reads the page sees what was written.
    TypeHidden { field: ObjectRef, text: Hidden },
    /// Like `TypeText`, with the whole account number in the place of its mask. Only the phone has it, under the handle it has told with a
    /// screen; an app from before tells none, so it is never asked this.
    TypeNumbers { field: ObjectRef, text: String, ids: Vec<u64> },
    LetGo,
    PressReturn,
    Picture,
    Perform { command: Command },
    /// Only for a request beside another one on a Mac, which has its phone do it. The app is never asked this.
    Hack { deed: HackOp },
    HomeScreen,
    Arrange { layout_xml: String },
    IsLocked,
    Apps,
    /// The Mac has just had the screen reader started anew, and iOS starts none twice within ten seconds. Nobody waits for the answer.
    SpareReader,
}

/// How much of the screen an operation takes, which several requests share inside the app of the phone (`here::turns`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    Nothing,
    /// To look what is in front, or to clear away after oneself, takes it from nobody. While another request has it that is not done, and nobody waits for it.
    AGlance,
    TheScreen,
}

impl BridgeOp {
    pub fn takes(&self) -> Takes {
        match self {
            // the phone answers these whatever is in front
            Self::IsLocked | Self::Apps | Self::HomeScreen | Self::LookBehind | Self::SpareReader => Takes::Nothing,
            Self::Perform { command } if !command.takes_the_screen() => Takes::Nothing,
            Self::Hack { deed } if !deed.takes_the_screen() => Takes::Nothing,
            Self::ReadFront { .. } | Self::ReopenEyes | Self::LetGo => Takes::AGlance,
            Self::Act { .. } | Self::ReadPanel { .. } | Self::AxAsk { .. } | Self::ReadOn { .. } | Self::Open { .. } | Self::GoTo { .. } | Self::BringBack | Self::Touch { .. } | Self::Drag { .. }
            | Self::TypeText { .. } | Self::Fill { .. } | Self::TypeHidden { .. } | Self::TypeNumbers { .. } | Self::PressReturn | Self::Picture | Self::Perform { .. } | Self::Hack { .. } | Self::Arrange { .. } => Takes::TheScreen,
        }
    }

    /// For the diary, without what it is about.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ReadFront { until: Until::Now, .. } => "a look",
            Self::ReadFront { until: Until::Change { .. }, .. } => "waiting for a change",
            Self::ReadFront { until: Until::Rest { .. }, .. } => "waiting for rest",
            Self::Act { .. } => "a press",
            Self::ReadOn { .. } => "reading on",
            Self::Open { .. } => "opening",
            Self::GoTo { .. } => "going to an app",
            Self::TypeText { .. } | Self::Fill { .. } | Self::TypeHidden { .. } | Self::TypeNumbers { .. } => "typing",
            Self::Perform { .. } => "a command",
            Self::Picture => "a picture",
            Self::LookBehind => "looking behind",
            Self::AxAsk { turning: Some(_), .. } => "turning a wheel",
            _ => "something else",
        }
    }
}

/// Result returned from the phone's local Rust engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BridgeReply {
    Ok,
    Bool { value: bool },
    Pid { pid: i64 },
    Screen { screen: Screen, secrets: Vec<ObjectRef>, is_still: bool },
    /// Without a screen if nothing was done or nothing could be read after it.
    Acted { was_done: bool, screen: Option<Screen>, secrets: Vec<ObjectRef>, is_still: bool },
    Panel { screen: Option<Screen>, secrets: Vec<ObjectRef> },
    /// An app from before 2026-12-31 does not say what can be pressed on the pages that were left, nor whether the last one holds still.
    Read { found: Vec<String>, screen: Screen, secrets: Vec<ObjectRef>, is_all: bool, #[serde(default)] has_gap: bool, #[serde(default, skip_serializing_if = "Vec::is_empty")] left: Vec<Item>, #[serde(default, skip_serializing_if = "Option::is_none")] end: Option<ObjectRef>, #[serde(default)] is_still: bool, #[serde(default)] untold: Untold },
    Ax { response: Response },
    /// What a wheel shows after it was turned.
    Turned { value: String },
    Picture { image_b64: String },
    HomeScreen { layout_xml: String, installed: Vec<Installed> },
    Apps { apps: Vec<crate::core::catalog::App> },
    /// What came of a `BridgeOp::Hack`.
    Told { text: String },
    NotTyped,
    AxRefused { req_kind: i64, error: i64 },
    AxClosed,
    AxTimeout { req_kind: i64 },
    Error { text: String },
}

/// One pending call from `BridgeDevice`.
struct BridgeCall {
    id: u64,
    op: BridgeOp,
    reply: oneshot::Sender<BridgeReply>,
}

/// Every call ends after this long, whatever became of the phone, the app or the line. Nothing the phone does by itself takes longer.
const LONGEST_CALL: Duration = Duration::from_secs(20);

/// The Mac's end of the line to the engine on the phone, for as long as the app is on it: what is to be sent, and who waits for an answer.
pub struct Pump {
    calls: mpsc::UnboundedReceiver<BridgeCall>,
    open: HashMap<u64, oneshot::Sender<BridgeReply>>,
}

impl Pump {
    /// The next thing to be sent. Nothing is lost if somebody stops waiting for it.
    pub async fn next(&mut self) -> (u64, BridgeOp) {
        match self.calls.recv().await {
            Some(BridgeCall { id, op, reply }) => {
                // whoever has given up does not wait any more
                self.open.retain(|_, reply| !reply.is_closed());
                self.open.insert(id, reply);
                (id, op)
            }
            None => std::future::pending().await,
        }
    }

    pub fn answer(&mut self, id: u64, reply: BridgeReply) {
        if let Some(waiting) = self.open.remove(&id) {
            let _ = waiting.send(reply);
        }
    }

    /// The app has gone, so nobody answers what was sent.
    pub fn hang_up(&mut self) {
        self.open.clear();
    }
}

/// Sends `BridgeOp`s over an `mpsc` channel to the active `Companion` session.
#[derive(Clone)]
pub struct BridgeSender {
    next_id: Arc<AtomicU64>,
    tx: mpsc::UnboundedSender<BridgeCall>,
    /// The place of this request at the screen, where several are done at once.
    seat: Option<Seat>,
}

impl BridgeSender {
    /// No number is used twice, not after a new start either: the phone may still be busy for a line that broke, and its answer comes over
    /// the next one.
    pub fn new() -> (Self, Pump) {
        let (tx, calls) = mpsc::unbounded_channel();
        let first = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |since| u64::try_from(since.as_micros()).unwrap_or(1));
        (Self { next_id: Arc::new(AtomicU64::new(first)), tx, seat: None }, Pump { calls, open: HashMap::new() })
    }

    /// The same for one of several requests.
    pub fn seated(seat: Seat) -> (Self, Pump) {
        let (sender, pump) = Self::new();
        (Self { seat: Some(seat), ..sender }, pump)
    }

    /// Nothing of a request reaches the page of another one, whoever forgets to ask for the screen before.
    pub async fn call(&self, op: BridgeOp) -> Result<BridgeReply, PhoneError> {
        let Some(seat) = &self.seat else { return self.send(op).await };
        // the phone is gone with the app, whoever has its screen now
        if seat.is_over() {
            return Err(PhoneError::OutOfReach);
        }
        match op.takes() {
            Takes::Nothing => self.send(op).await,
            Takes::AGlance => {
                let round = seat.glances().ok_or(AxError::Taken)?;
                let reply = self.send(op).await;
                // another request may have opened something before this was read
                if seat.is_still(round) { reply } else { Err(AxError::Taken.into()) }
            }
            Takes::TheScreen if seat.has_screen() => self.send(op).await,
            Takes::TheScreen => {
                warn!(op = op.name(), "not sent, because this request does not have the screen");
                match op {
                    BridgeOp::Act { request, .. } | BridgeOp::AxAsk { request, .. } => Ok(BridgeReply::AxRefused { req_kind: request.kind, error: 0 }),
                    _ => Err(PhoneError::NotInFront),
                }
            }
        }
    }

    async fn send(&self, op: BridgeOp) -> Result<BridgeReply, PhoneError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx.send(BridgeCall { id, op, reply: reply_tx }).map_err(|_| PhoneError::OutOfReach)?;
        tokio::time::timeout(LONGEST_CALL, reply_rx).await.ok().and_then(Result::ok).ok_or(PhoneError::OutOfReach)
    }
}

/// `Translator` backed by `BridgeOp::AxAsk` for individual AX calls (presses, focus, abilities).
#[derive(Clone)]
pub struct BridgeEyes {
    sender: BridgeSender,
}

/// Reads an accessibility failure out of a bridge reply.
fn decode_ax<T>(reply: Result<BridgeReply, PhoneError>, on: impl FnOnce(BridgeReply) -> Option<T>) -> Result<T, AxError> {
    match reply {
        Ok(BridgeReply::AxRefused { req_kind, error }) => Err(AxError::Refused { kind: req_kind, error }),
        Ok(BridgeReply::AxTimeout { req_kind }) => Err(AxError::Timeout(req_kind)),
        Err(PhoneError::Ax(AxError::Taken)) => Err(AxError::Taken),
        Ok(BridgeReply::AxClosed) | Err(_) => Err(AxError::Closed),
        Ok(BridgeReply::Error { text }) => Err(AxError::Bridge(text)),
        Ok(other) => on(other).ok_or(AxError::Closed),
    }
}

/// Reads the answer of a device call, and turns an error text into the caller's kind of failure.
fn decode<T>(reply: Result<BridgeReply, PhoneError>, error: fn(String) -> PhoneError, on: impl FnOnce(BridgeReply) -> Option<T>) -> Result<T, PhoneError> {
    match reply? {
        BridgeReply::Error { text } => Err(error(text)),
        other => on(other).ok_or(PhoneError::OutOfReach),
    }
}

fn typed(reply: Result<BridgeReply, PhoneError>) -> Result<(), PhoneError> {
    decode(reply, PhoneError::Keyboard, |reply| match reply {
        BridgeReply::Ok => Some(Ok(())),
        BridgeReply::NotTyped => Some(Err(PhoneError::NotTyped)),
        _ => None,
    })?
}

fn done(reply: Result<BridgeReply, PhoneError>, error: fn(String) -> PhoneError) -> Result<(), PhoneError> {
    decode(reply, error, |reply| (reply == BridgeReply::Ok).then_some(()))
}

/// That something else is in front is told in words, because an older Mac would wait in vain for an answer of a kind it does not know.
fn not_opened(text: String) -> PhoneError {
    if text == PhoneError::NotInFront.to_string() { PhoneError::NotInFront } else { ax_bridge(text) }
}

fn ax_bridge(text: String) -> PhoneError {
    PhoneError::Ax(AxError::Bridge(text))
}

impl Translator for BridgeEyes {
    async fn ask(&self, request: Request) -> Result<Response, AxError> {
        decode_ax(self.sender.call(BridgeOp::AxAsk { request: request.into(), turning: None }).await, |reply| match reply {
            BridgeReply::Ax { response } => Some(response),
            _ => None,
        })
    }
}

/// All copies of it lead to the same phone.
/// A `Device` whose eyes, fingers, apps and abilities run locally on the phone through its own loopback tunnel.
#[derive(Clone)]
pub struct BridgeDevice {
    sender: BridgeSender,
    eyes: BridgeEyes,
    secrets: Arc<Mutex<HashSet<ObjectRef>>>,
    /// What is asked is done by the service of a Mac, which can do more than an app.
    is_of_a_mac: bool,
}

impl BridgeDevice {
    pub fn new(sender: BridgeSender) -> Self {
        let eyes = BridgeEyes { sender: sender.clone() };
        Self { sender, eyes, secrets: Arc::default(), is_of_a_mac: false }
    }

    /// For a request beside another one on a Mac (`serve::beside`).
    pub fn of_a_mac(sender: BridgeSender) -> Self {
        Self { is_of_a_mac: true, ..Self::new(sender) }
    }

    fn record_secrets(&self, secrets: Vec<ObjectRef>) {
        if secrets.is_empty() {
            return;
        }
        let mut set = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        set.extend(secrets);
    }

    /// Has the secrets of a page that was read before there was a request.
    pub fn saw(&self, reply: &BridgeReply) {
        if let BridgeReply::Screen { secrets, .. } = reply {
            self.record_secrets(secrets.clone());
        }
    }

    pub async fn bring_back(&self) -> Result<(), PhoneError> {
        self.sender.call(BridgeOp::BringBack).await.map(drop)
    }

    pub async fn is_locked(&self) -> Result<bool, PhoneError> {
        decode(self.sender.call(BridgeOp::IsLocked).await, PhoneError::Keyboard, |reply| match reply {
            BridgeReply::Bool { value } => Some(value),
            _ => None,
        })
    }
}

impl Device for BridgeDevice {
    type Eyes = BridgeEyes;
    type Typing = ();

    fn is_in_reach(&self) -> bool {
        true
    }

    fn eyes(&self) -> &BridgeEyes {
        &self.eyes
    }

    async fn have_screen(&mut self, turn: Turn, waits: &(dyn Fn() + Sync)) -> Result<Front, PhoneError> {
        match &self.sender.seat {
            Some(seat) => seat.take(turn, waits).await.ok_or(PhoneError::OutOfReach),
            None => Ok(Front::AsSeen),
        }
    }

    async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        match done(self.sender.call(BridgeOp::ReopenEyes).await, ax_bridge) {
            // whoever has the screen sees to that himself
            Err(PhoneError::Ax(AxError::Taken)) => Ok(()),
            reopened => reopened,
        }
    }

    async fn apps(&mut self) -> Result<Vec<crate::core::catalog::App>, PhoneError> {
        decode(self.sender.call(BridgeOp::Apps).await, PhoneError::Keyboard, |reply| match reply {
            BridgeReply::Apps { apps } => Some(apps),
            _ => None,
        })
    }

    fn conceal(&self, elements: Vec<Element>, _may_show_codes: bool) -> Concealed {
        // Secrets are concealed on the phone before any screen leaves it; what was cut out of a text still shows its mark.
        let secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        let has_secret = elements.iter().any(|element| secrets.contains(&element.object));
        let has_masked_number = elements.iter().any(|element| [&element.label, &element.value].iter().any(|text| conceal::shows_a_mask(text)));
        // the numbers come with the screens the phone has read, and it alone has them
        Concealed { elements, has_secret, has_masked_number, accounts: Vec::new() }
    }

    fn is_secret(&self, field: ObjectRef) -> bool {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner).contains(&field)
    }

    fn hide(&self, field: ObjectRef, _text: &str) {
        self.record_secrets(vec![field]);
    }

    async fn read_front(&self, owner: &str, last: &Screen) -> Result<Screen, AxError> {
        Ok(self.look(owner, last, Wait::Not).await?.screen)
    }

    async fn act(&self, object: ObjectRef, act: Act, owner: &str, last: &Screen, quiet: Duration) -> Result<(bool, Option<Looked>), AxError> {
        let until = Until::of(Wait::ForChange(quiet), last);
        let op = BridgeOp::Act { request: ax::acting(object, act).into(), skeleton: last.skeleton.clone(), asks_for_code: conceal::asks_for_code(owner), until };
        decode_ax(self.sender.call(op).await, |reply| {
            let BridgeReply::Acted { was_done, screen, secrets, is_still } = reply else { return None };
            self.record_secrets(secrets);
            Some((was_done, screen.map(|screen| Looked { screen, is_still })))
        })
    }

    async fn turn(&self, object: ObjectRef, from: &str, wanted: &str) -> Result<String, AxError> {
        let first = ax::acting(object, watch::toward(from, wanted));
        let turning = Turning { from: from.to_owned(), wanted: wanted.to_owned() };
        let turned = decode_ax(self.sender.call(BridgeOp::AxAsk { request: first.into(), turning: Some(turning) }).await, |reply| match reply {
            BridgeReply::Turned { value } => Some(Some(value)),
            BridgeReply::Ax { .. } => Some(None),
            _ => None,
        })?;
        if let Some(value) = turned {
            return Ok(value);
        }
        // an app from before has made the first step only
        let now = ax::look_at(&self.eyes, object).await?.value;
        if has_reached(&now, wanted) { Ok(now) } else { watch::turn(&self.eyes, object, &now, wanted).await }
    }

    async fn read_on(&mut self, owner: &str, _now: Screen, direction: Direction, pages: usize, most: usize, end: Option<ObjectRef>) -> Result<Pages, PhoneError> {
        decode(self.sender.call(BridgeOp::ReadOn { direction, pages, most, asks_for_code: conceal::asks_for_code(owner), end }).await, ax_bridge, |reply| {
            let BridgeReply::Read { found, screen, secrets, is_all, has_gap, left, end, is_still, untold } = reply else { return None };
            self.record_secrets(secrets);
            Some(Pages { found, now: screen, is_all, has_gap, left, end, is_still, untold })
        })
    }

    async fn go_to(&mut self, bundle_id: &str, link: Option<&str>) -> Result<(), PhoneError> {
        done(self.sender.call(BridgeOp::GoTo { bundle_id: bundle_id.to_owned(), link: link.map(str::to_owned) }).await, not_opened)
    }

    async fn look(&self, owner: &str, last: &Screen, wait: Wait) -> Result<Looked, AxError> {
        let op = BridgeOp::ReadFront { skeleton: last.skeleton.clone(), asks_for_code: conceal::asks_for_code(owner), until: Until::of(wait, last) };
        decode_ax(self.sender.call(op).await, |reply| {
            let BridgeReply::Screen { screen, secrets, is_still } = reply else { return None };
            self.record_secrets(secrets);
            Some(Looked { screen, is_still })
        })
    }

    async fn read_panel(&self, owner: &str, panel: Place) -> Result<Option<Screen>, AxError> {
        let op = BridgeOp::ReadPanel { panel, asks_for_code: conceal::asks_for_code(owner) };
        decode_ax(self.sender.call(op).await, |reply| {
            let BridgeReply::Panel { screen, secrets } = reply else { return None };
            self.record_secrets(secrets);
            Some(screen)
        })
    }

    async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        let op = BridgeOp::Open { bundle_id: bundle_id.to_owned(), link: link.map(str::to_owned) };
        decode(self.sender.call(op).await, ax_bridge, |reply| match reply {
            BridgeReply::Pid { pid } => Some(pid),
            _ => None,
        })
    }

    async fn touch(&mut self, spot: Spot, hold: Duration) -> Result<(), PhoneError> {
        let op = BridgeOp::Touch { spot, hold_ms: hold.as_millis() as u64 };
        done(self.sender.call(op).await, ax_bridge)
    }

    async fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> Result<(), PhoneError> {
        let op = BridgeOp::Drag { start, end, ms: time.as_millis() as u64, rests: false };
        done(self.sender.call(op).await, ax_bridge)
    }

    async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        // an app from before 2026-12-27 does not know the rest and drags for this long
        let op = BridgeOp::Drag { start, end, ms: 220, rests: true };
        done(self.sender.call(op).await, ax_bridge)
    }

    fn prepare_typing(&mut self, _text: &str) -> impl Future<Output = Result<(), PhoneError>> + use<> {
        std::future::ready(Ok(()))
    }

    async fn paste(&mut self, _typing: (), field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        let op = BridgeOp::TypeText { field, text: text.to_owned() };
        typed(self.sender.call(op).await)
    }

    async fn write_numbers(&mut self, field: ObjectRef, text: &str, ids: &[u64]) -> Result<(), PhoneError> {
        typed(self.sender.call(BridgeOp::TypeNumbers { field, text: text.to_owned(), ids: ids.to_vec() }).await)
    }

    async fn fill(&mut self, field: ObjectRef, entry: &str, part: &str) -> Result<(), PhoneError> {
        typed(self.sender.call(BridgeOp::Fill { field, entry: entry.to_owned(), part: part.to_owned() }).await)
    }

    async fn take_back(&mut self, _typing: ()) -> Result<(), PhoneError> {
        Ok(())
    }

    fn let_go(&mut self) {
        let sender = self.sender.clone();
        tokio::spawn(async move {
            let _ = sender.call(BridgeOp::LetGo).await;
        });
    }

    async fn press_return(&mut self) -> Result<(), PhoneError> {
        done(self.sender.call(BridgeOp::PressReturn).await, PhoneError::Keyboard)
    }

    async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        decode(self.sender.call(BridgeOp::Picture).await, PhoneError::Keyboard, |reply| match reply {
            BridgeReply::Picture { image_b64 } => Some(base64::engine::general_purpose::STANDARD.decode(image_b64).map_err(|error| PhoneError::Keyboard(error.to_string()))),
            _ => None,
        })?
    }

    async fn perform(&mut self, command: &Command) -> Result<bool, PhoneError> {
        decode(self.sender.call(BridgeOp::Perform { command: command.clone() }).await, PhoneError::Keyboard, |reply| match reply {
            BridgeReply::Bool { value } => Some(value),
            _ => None,
        })
    }

    async fn hack(&mut self, op: &HackOp) -> Result<String, PhoneError> {
        if !self.is_of_a_mac {
            return Err(PhoneError::OutOfReach);
        }
        decode(self.sender.call(BridgeOp::Hack { deed: op.clone() }).await, PhoneError::Keyboard, |reply| match reply {
            BridgeReply::Told { text } => Some(text),
            _ => None,
        })
    }

    async fn home_screen(&mut self) -> Result<(plist::Value, Vec<Installed>), PhoneError> {
        decode(self.sender.call(BridgeOp::HomeScreen).await, PhoneError::Keyboard, |reply| match reply {
            BridgeReply::HomeScreen { layout_xml, installed } => Some(plist::from_bytes(layout_xml.as_bytes()).map_err(|e| PhoneError::Keyboard(e.to_string())).map(|value| (value, installed))),
            _ => None,
        })?
    }

    async fn arrange(&mut self, layout: plist::Value) -> Result<(), PhoneError> {
        let mut xml = Vec::new();
        layout.to_writer_xml(&mut xml).map_err(|e| PhoneError::Keyboard(e.to_string()))?;
        let layout_xml = String::from_utf8_lossy(&xml).into_owned();
        done(self.sender.call(BridgeOp::Arrange { layout_xml }).await, PhoneError::Keyboard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Done" for a press on the line before must not count for a press on this one.
    #[tokio::test(start_paused = true)]
    async fn an_answer_to_the_line_before_counts_for_nothing() {
        let (before, mut old) = BridgeSender::new();
        let asked = tokio::spawn(async move { before.call(BridgeOp::IsLocked).await });
        let (late, _) = old.next().await;
        asked.abort();
        std::thread::sleep(Duration::from_millis(1));
        let (sender, mut pump) = BridgeSender::new();
        let asked = tokio::spawn(async move { sender.call(BridgeOp::IsLocked).await });
        let (id, _) = pump.next().await;
        assert!(id > late);
        pump.answer(late, BridgeReply::Bool { value: true });
        pump.answer(id, BridgeReply::Bool { value: false });
        assert!(matches!(asked.await, Ok(Ok(BridgeReply::Bool { value: false }))));
    }

    /// Whoever forgets to ask for the screen does nothing on the page of another request, and sees nothing of it.
    #[tokio::test(start_paused = true)]
    async fn nothing_reaches_the_phone_that_needs_a_screen_which_another_request_has() {
        use crate::here::turns::Turns;
        let turns = Turns::new(Box::new(|| Duration::ZERO));
        let ((other, leaves), (seat, _leaves)) = (Seat::new(&turns, "other"), Seat::new(&turns, "mine"));
        assert!(other.takes_if_free());
        let (sender, mut pump) = BridgeSender::seated(seat.clone());
        let press = || BridgeOp::Open { bundle_id: "com.apple.mobilenotes".into(), link: None };
        let look = || BridgeOp::ReadFront { skeleton: Skeleton::default(), asks_for_code: false, until: Until::Now };
        assert!(matches!(sender.call(press()).await, Err(PhoneError::NotInFront)) && matches!(sender.call(look()).await, Err(PhoneError::Ax(AxError::Taken))));
        // what needs no screen is asked all the same, and comes first
        let (asked, (number, op)) = tokio::join!(async { tokio::time::timeout(Duration::from_secs(1), sender.call(BridgeOp::IsLocked)).await.is_err() }, pump.next());
        assert!(asked && op == BridgeOp::IsLocked);
        pump.answer(number, BridgeReply::Ok);
        // free, it may look, but what it reads counts only if nobody has got the screen meanwhile
        drop(leaves);
        for is_taken in [false, true] {
            let (reply, ()) = tokio::join!(sender.call(look()), async {
                let (number, _) = pump.next().await;
                let (third, _leaves) = Seat::new(&turns, "third");
                assert!(!is_taken || third.takes_if_free());
                pump.answer(number, BridgeReply::Ok);
            });
            assert_eq!(matches!(reply, Err(PhoneError::Ax(AxError::Taken))), is_taken);
        }
        assert!(seat.takes_if_free());
        let (reply, ()) = tokio::join!(sender.call(press()), async {
            let (number, _) = pump.next().await;
            pump.answer(number, BridgeReply::Pid { pid: 42 });
        });
        assert!(matches!(reply, Ok(BridgeReply::Pid { pid: 42 })));
        // and with its app the phone is gone
        seat.gives_up();
        assert!(matches!(sender.call(BridgeOp::IsLocked).await, Err(PhoneError::OutOfReach)));
    }

    /// On a Mac a request beside reaches them like any other. Where the phone is only to be had through its app nobody is asked for them.
    #[tokio::test(start_paused = true)]
    async fn what_only_a_mac_can_do_is_asked_of_no_app() {
        let turns = crate::here::turns::Turns::new(Box::new(|| Duration::ZERO));
        let (seat, _leaves) = Seat::new(&turns, "mine");
        let (sender, mut pump) = BridgeSender::seated(seat);
        assert!(matches!(BridgeDevice::new(sender.clone()).hack(&HackOp::Battery).await, Err(PhoneError::OutOfReach)));
        let mut device = BridgeDevice::of_a_mac(sender);
        let (told, ()) = tokio::join!(device.hack(&HackOp::Battery), async {
            let (number, op) = pump.next().await;
            assert_eq!(op, BridgeOp::Hack { deed: HackOp::Battery });
            pump.answer(number, BridgeReply::Told { text: "80".into() });
        });
        assert_eq!(told.expect("told"), "80");
        // what brings up something else needs the screen
        assert!(BridgeOp::Hack { deed: HackOp::Launch("com.apple.Maps".into()) }.takes() == Takes::TheScreen && BridgeOp::Hack { deed: HackOp::Battery }.takes() == Takes::Nothing);
    }

    #[tokio::test]
    async fn what_was_asked_is_answered_and_secrets_are_known_again() {
        let (sender, mut pump) = BridgeSender::new();
        let mut device = BridgeDevice::new(sender);
        let secret_obj = ObjectRef { pid: 42, id: 7, is_app: false };

        let server = tokio::spawn(async move {
            let (id, op) = pump.next().await;
            assert!(matches!(op, BridgeOp::ReadFront { asks_for_code: false, .. }));
            let screen = Screen { app: "Snapchat".into(), bundle_id: "com.toyopagroup.picaboo".into(), has_secret: true, ..Screen::default() };
            pump.answer(id, BridgeReply::Screen { screen, secrets: vec![secret_obj], is_still: false });
            let (id, op) = pump.next().await;
            assert!(matches!(op, BridgeOp::Open { ref bundle_id, .. } if bundle_id == "com.toyopagroup.picaboo"));
            pump.answer(id, BridgeReply::Pid { pid: 42 });
            let (id, op) = pump.next().await;
            assert!(matches!(op, BridgeOp::TypeText { ref text, .. } if text == "selam"));
            pump.answer(id, BridgeReply::NotTyped);
            // the app hangs up in the middle of the last one
            let _ = pump.next().await;
            pump.hang_up();
            pump
        });

        let screen = device.read_front("snapchat aç", &Screen::default()).await.expect("screen");
        assert_eq!(screen.app, "Snapchat");
        assert!(device.is_secret(secret_obj));
        assert_eq!(device.open("com.toyopagroup.picaboo", None).await.expect("pid"), 42);
        assert!(matches!(device.paste((), secret_obj, "selam").await, Err(PhoneError::NotTyped)));
        assert!(matches!(device.press_return().await, Err(PhoneError::OutOfReach)));
        drop(server.await.expect("server"));
    }

    /// The whole way of an answer: written on the phone, read here as a line of the app.
    #[test]
    fn whatever_ios_answers_can_be_read_here() {
        use crate::ax::Data;
        use crate::companion::FromApp;
        let object = Data::Object { class: "AXAuditElement".into(), fields: [("id".to_owned(), Data::Int(i128::from(u64::MAX)))].into() };
        let result = Data::Map(vec![(Data::Int(-5), Data::List(vec![Data::Real(0.5), Data::Bytes(vec![1]), object]))]);
        let reply = BridgeReply::Ax { response: Response { kind: 1, notification: 0, error: 0, result } };
        let line = serde_json::to_string(&serde_json::json!({ "type": "bridge_result", "id": 7, "reply": reply })).expect("written");
        assert_eq!(serde_json::from_str::<FromApp>(&line).expect("read"), FromApp::BridgeResult { id: 7, reply: Box::new(reply) });
    }

    #[test]
    fn a_screen_of_an_app_from_before_tells_no_numbers() {
        let mut screen = serde_json::to_value(Screen::default()).expect("written");
        screen.as_object_mut().expect("an object").remove("numbers");
        assert_eq!(serde_json::from_value::<Screen>(screen).expect("read"), Screen::default());
    }

    #[tokio::test(start_paused = true)]
    async fn nobody_waits_for_ever_for_a_phone_that_says_nothing() {
        let (sender, mut pump) = BridgeSender::new();
        let mut device = BridgeDevice::new(sender);
        let (end, _) = tokio::join!(device.press_return(), pump.next());
        assert!(matches!(end, Err(PhoneError::OutOfReach)));
    }
}
