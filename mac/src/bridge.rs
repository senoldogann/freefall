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

use crate::abilities::{self, Chosen, Swept, SwitchPlace, Trouble};
use crate::ax::{self, Act, AxError, Element, ObjectRef, Param, Request, Response, Skeleton, Translator};
use crate::core::action::Direction;
use crate::core::command::{Command, Place};
use crate::core::conceal::{self, Concealed};
use crate::core::layout::Installed;
use crate::core::screen::Screen;
use crate::phone::{PhoneError, Spot};
use crate::ports::Device;
use crate::watch::{Looked, Pages, Until, Wait};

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

/// One operation the Mac asks the phone's local Rust engine to execute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum BridgeOp {
    ReadFront { skeleton: Skeleton, asks_for_code: bool, until: Until },
    /// Does something, and looks if it was done.
    Act { request: WireRequest, skeleton: Skeleton, asks_for_code: bool, until: Until },
    ReadPanel { panel: Place, asks_for_code: bool },
    AxAsk { request: WireRequest },
    ReopenEyes,
    /// Reads on from the page in front, at most so many pages and letters.
    ReadOn { direction: Direction, pages: usize, most: usize, asks_for_code: bool },
    Open { bundle_id: String, link: Option<String> },
    /// The same, answered when it is in front.
    GoTo { bundle_id: String, link: Option<String> },
    /// The app the owner was in before he spoke, or the home screen if nobody knows it.
    BringBack,
    Touch { spot: Spot, hold_ms: u64 },
    Drag { start: Spot, end: Spot, ms: u64, #[serde(default)] rests: bool },
    TypeText { field: ObjectRef, text: String },
    LetGo,
    PressReturn,
    Picture,
    Perform { command: Command },
    /// Closes apps, from the first look at the app switcher to the way back. Only an app that `does_deeds` knows this and the next one.
    CloseApps { chosen: Chosen },
    /// Turns a switch and looks if it did, and goes back.
    Turn { place: SwitchPlace, is_on: bool },
    HomeScreen,
    Arrange { layout_xml: String },
    IsLocked,
    Apps,
}

impl BridgeOp {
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
            Self::TypeText { .. } => "typing",
            Self::Perform { .. } => "a command",
            Self::CloseApps { .. } => "closing apps",
            Self::Turn { .. } => "turning a switch",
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
    Read { found: Vec<String>, screen: Screen, secrets: Vec<ObjectRef>, is_all: bool, #[serde(default)] has_gap: bool },
    Ax { response: Response },
    Swept { swept: Swept },
    /// Nothing came of it, and why, for whoever thinks.
    Refused { why: String },
    Picture { image_b64: String },
    HomeScreen { layout_xml: String, installed: Vec<Installed> },
    Apps { apps: Vec<crate::core::catalog::App> },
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
/// Something has to be left for the way there and back, for services that have to be opened first and for an app that comes back slowly.
const _: () = assert!(abilities::LONGEST_IN_ONE.as_secs() + 5 < LONGEST_CALL.as_secs());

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
}

impl BridgeSender {
    /// No number is used twice, not after a new start either: the phone may still be busy for a line that broke, and its answer comes over
    /// the next one.
    pub fn new() -> (Self, Pump) {
        let (tx, calls) = mpsc::unbounded_channel();
        let first = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |since| u64::try_from(since.as_micros()).unwrap_or(1));
        (Self { next_id: Arc::new(AtomicU64::new(first)), tx }, Pump { calls, open: HashMap::new() })
    }

    pub async fn call(&self, op: BridgeOp) -> Result<BridgeReply, PhoneError> {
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

impl Translator for BridgeEyes {
    async fn ask(&self, request: Request) -> Result<Response, AxError> {
        match self.sender.call(BridgeOp::AxAsk { request: request.into() }).await {
            Ok(BridgeReply::Ax { response }) => Ok(response),
            Ok(BridgeReply::AxRefused { req_kind, error }) => Err(AxError::Refused { kind: req_kind, error }),
            Ok(BridgeReply::AxTimeout { req_kind }) => Err(AxError::Timeout(req_kind)),
            Ok(BridgeReply::AxClosed) | Err(_) => Err(AxError::Closed),
            Ok(BridgeReply::Error { text }) => Err(AxError::Bridge(text)),
            Ok(_) => Err(AxError::Closed),
        }
    }
}

/// All copies of it lead to the same phone.
/// A `Device` whose eyes, fingers, apps and abilities run locally on the phone through its own loopback tunnel.
#[derive(Clone)]
pub struct BridgeDevice {
    sender: BridgeSender,
    eyes: BridgeEyes,
    secrets: Arc<Mutex<HashSet<ObjectRef>>>,
    /// Whether the app on the phone knows `BridgeOp::CloseApps` and `BridgeOp::Turn`. One that has not said so is asked step by step.
    pub does_deeds: bool,
}

impl BridgeDevice {
    pub fn new(sender: BridgeSender) -> Self {
        let eyes = BridgeEyes { sender: sender.clone() };
        Self { sender, eyes, secrets: Arc::default(), does_deeds: false }
    }

    fn record_secrets(&self, secrets: Vec<ObjectRef>) {
        if secrets.is_empty() {
            return;
        }
        let mut set = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        set.extend(secrets);
    }

    /// Has the phone do something that takes many looks. If no answer comes, nobody knows how far it got.
    async fn deed(&self, op: BridgeOp) -> Result<BridgeReply, Trouble> {
        match self.sender.call(op).await? {
            BridgeReply::Refused { why } => Err(Trouble::Refused(why)),
            BridgeReply::AxRefused { req_kind, error } => Err(AxError::Refused { kind: req_kind, error }.into()),
            BridgeReply::AxTimeout { req_kind } => Err(AxError::Timeout(req_kind).into()),
            BridgeReply::AxClosed => Err(AxError::Closed.into()),
            BridgeReply::Error { text } => Err(AxError::Bridge(text).into()),
            reply => Ok(reply),
        }
    }

    pub async fn bring_back(&self) -> Result<(), PhoneError> {
        self.sender.call(BridgeOp::BringBack).await.map(drop)
    }

    pub async fn is_locked(&self) -> Result<bool, PhoneError> {
        match self.sender.call(BridgeOp::IsLocked).await? {
            BridgeReply::Bool { value } => Ok(value),
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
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

    async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        match self.sender.call(BridgeOp::ReopenEyes).await? {
            BridgeReply::Ok => Ok(()),
            BridgeReply::Error { text } => Err(PhoneError::Ax(AxError::Bridge(text))),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn apps(&mut self) -> Result<Vec<crate::core::catalog::App>, PhoneError> {
        match self.sender.call(BridgeOp::Apps).await? {
            BridgeReply::Apps { apps } => Ok(apps),
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    fn conceal(&self, elements: Vec<Element>, _may_show_codes: bool) -> Concealed {
        // Secrets are concealed on the phone before any screen leaves it; what was cut out of a text still shows its mark.
        let secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        let has_secret = elements.iter().any(|element| secrets.contains(&element.object));
        let has_masked_number = elements.iter().any(|element| [&element.label, &element.value].iter().any(|text| conceal::shows_a_mask(text)));
        Concealed { elements, has_secret, has_masked_number }
    }

    fn is_secret(&self, field: ObjectRef) -> bool {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner).contains(&field)
    }

    async fn read_front(&self, owner: &str, last: &Screen) -> Result<Screen, AxError> {
        Ok(self.look(owner, last, Wait::Not).await?.screen)
    }

    async fn act(&self, object: ObjectRef, act: Act, owner: &str, last: &Screen, quiet: Duration) -> Result<(bool, Option<Looked>), AxError> {
        let until = Until::of(Wait::ForChange(quiet), last);
        let op = BridgeOp::Act { request: ax::acting(object, act).into(), skeleton: last.skeleton.clone(), asks_for_code: conceal::asks_for_code(owner), until };
        match self.sender.call(op).await {
            Ok(BridgeReply::Acted { was_done, screen, secrets, is_still }) => {
                self.record_secrets(secrets);
                Ok((was_done, screen.map(|screen| Looked { screen, is_still })))
            }
            Ok(BridgeReply::AxRefused { req_kind, error }) => Err(AxError::Refused { kind: req_kind, error }),
            Ok(BridgeReply::AxTimeout { req_kind }) => Err(AxError::Timeout(req_kind)),
            Ok(BridgeReply::AxClosed) | Err(_) => Err(AxError::Closed),
            Ok(BridgeReply::Error { text }) => Err(AxError::Bridge(text)),
            Ok(_) => Err(AxError::Closed),
        }
    }

    async fn read_on(&mut self, owner: &str, _now: Screen, direction: Direction, pages: usize, most: usize) -> Result<Pages, PhoneError> {
        match self.sender.call(BridgeOp::ReadOn { direction, pages, most, asks_for_code: conceal::asks_for_code(owner) }).await? {
            BridgeReply::Read { found, screen, secrets, is_all, has_gap } => {
                self.record_secrets(secrets);
                Ok(Pages { found, now: screen, is_all, has_gap })
            }
            BridgeReply::Error { text } => Err(PhoneError::Ax(AxError::Bridge(text))),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn go_to(&mut self, bundle_id: &str, link: Option<&str>) -> Result<(), PhoneError> {
        match self.sender.call(BridgeOp::GoTo { bundle_id: bundle_id.to_owned(), link: link.map(str::to_owned) }).await? {
            BridgeReply::Ok => Ok(()),
            // told in words, because an older Mac would wait in vain for an answer of a kind it does not know
            BridgeReply::Error { text } if text == PhoneError::NotInFront.to_string() => Err(PhoneError::NotInFront),
            BridgeReply::Error { text } => Err(PhoneError::Ax(AxError::Bridge(text))),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn look(&self, owner: &str, last: &Screen, wait: Wait) -> Result<Looked, AxError> {
        let op = BridgeOp::ReadFront { skeleton: last.skeleton.clone(), asks_for_code: conceal::asks_for_code(owner), until: Until::of(wait, last) };
        match self.sender.call(op).await {
            Ok(BridgeReply::Screen { screen, secrets, is_still }) => {
                self.record_secrets(secrets);
                Ok(Looked { screen, is_still })
            }
            Ok(BridgeReply::AxRefused { req_kind, error }) => Err(AxError::Refused { kind: req_kind, error }),
            Ok(BridgeReply::AxTimeout { req_kind }) => Err(AxError::Timeout(req_kind)),
            Ok(BridgeReply::AxClosed) | Err(_) => Err(AxError::Closed),
            Ok(BridgeReply::Error { text }) => Err(AxError::Bridge(text)),
            Ok(_) => Err(AxError::Closed),
        }
    }

    async fn read_panel(&self, owner: &str, panel: Place) -> Result<Option<Screen>, AxError> {
        let op = BridgeOp::ReadPanel { panel, asks_for_code: conceal::asks_for_code(owner) };
        match self.sender.call(op).await {
            Ok(BridgeReply::Panel { screen, secrets }) => {
                self.record_secrets(secrets);
                Ok(screen)
            }
            Ok(BridgeReply::AxRefused { req_kind, error }) => Err(AxError::Refused { kind: req_kind, error }),
            Ok(BridgeReply::AxTimeout { req_kind }) => Err(AxError::Timeout(req_kind)),
            Ok(BridgeReply::AxClosed) | Err(_) => Err(AxError::Closed),
            Ok(BridgeReply::Error { text }) => Err(AxError::Bridge(text)),
            Ok(_) => Err(AxError::Closed),
        }
    }

    async fn close_apps(&mut self, chosen: &Chosen) -> Result<Swept, Trouble> {
        if !self.does_deeds {
            return abilities::sweep(chosen, self, abilities::LONGEST).await;
        }
        match self.deed(BridgeOp::CloseApps { chosen: chosen.clone() }).await? {
            BridgeReply::Swept { swept } => Ok(swept),
            _ => Err(PhoneError::OutOfReach.into()),
        }
    }

    async fn turn(&mut self, place: &SwitchPlace, is_on: bool) -> Result<(), Trouble> {
        if !self.does_deeds {
            return abilities::turn_at(place, is_on, self).await;
        }
        match self.deed(BridgeOp::Turn { place: place.clone(), is_on }).await? {
            BridgeReply::Ok => Ok(()),
            _ => Err(PhoneError::OutOfReach.into()),
        }
    }

    async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        let op = BridgeOp::Open { bundle_id: bundle_id.to_owned(), link: link.map(str::to_owned) };
        match self.sender.call(op).await? {
            BridgeReply::Pid { pid } => Ok(pid),
            BridgeReply::Error { text } => Err(PhoneError::Ax(AxError::Bridge(text))),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn touch(&mut self, spot: Spot, hold: Duration) -> Result<(), PhoneError> {
        let op = BridgeOp::Touch { spot, hold_ms: hold.as_millis() as u64 };
        match self.sender.call(op).await? {
            BridgeReply::Ok => Ok(()),
            BridgeReply::Error { text } => Err(PhoneError::Ax(AxError::Bridge(text))),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> Result<(), PhoneError> {
        let op = BridgeOp::Drag { start, end, ms: time.as_millis() as u64, rests: false };
        match self.sender.call(op).await? {
            BridgeReply::Ok => Ok(()),
            BridgeReply::Error { text } => Err(PhoneError::Ax(AxError::Bridge(text))),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        // an app from before 2026-12-27 does not know the rest and drags for this long
        let op = BridgeOp::Drag { start, end, ms: 220, rests: true };
        match self.sender.call(op).await? {
            BridgeReply::Ok => Ok(()),
            BridgeReply::Error { text } => Err(PhoneError::Ax(AxError::Bridge(text))),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    fn prepare_typing(&mut self, _text: &str) -> impl Future<Output = Result<(), PhoneError>> + use<> {
        std::future::ready(Ok(()))
    }

    async fn paste(&mut self, _typing: (), field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        let op = BridgeOp::TypeText { field, text: text.to_owned() };
        match self.sender.call(op).await? {
            BridgeReply::Ok => Ok(()),
            BridgeReply::NotTyped => Err(PhoneError::NotTyped),
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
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
        match self.sender.call(BridgeOp::PressReturn).await? {
            BridgeReply::Ok => Ok(()),
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        match self.sender.call(BridgeOp::Picture).await? {
            BridgeReply::Picture { image_b64 } => base64::engine::general_purpose::STANDARD
                .decode(image_b64)
                .map_err(|error| PhoneError::Keyboard(error.to_string())),
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn perform(&mut self, command: &Command) -> Result<bool, PhoneError> {
        match self.sender.call(BridgeOp::Perform { command: command.clone() }).await? {
            BridgeReply::Bool { value } => Ok(value),
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn home_screen(&mut self) -> Result<(plist::Value, Vec<Installed>), PhoneError> {
        match self.sender.call(BridgeOp::HomeScreen).await? {
            BridgeReply::HomeScreen { layout_xml, installed } => {
                let value = plist::from_bytes(layout_xml.as_bytes()).map_err(|e| PhoneError::Keyboard(e.to_string()))?;
                Ok((value, installed))
            }
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
    }

    async fn arrange(&mut self, layout: plist::Value) -> Result<(), PhoneError> {
        let mut xml = Vec::new();
        layout.to_writer_xml(&mut xml).map_err(|e| PhoneError::Keyboard(e.to_string()))?;
        let layout_xml = String::from_utf8_lossy(&xml).into_owned();
        match self.sender.call(BridgeOp::Arrange { layout_xml }).await? {
            BridgeReply::Ok => Ok(()),
            BridgeReply::Error { text } => Err(PhoneError::Keyboard(text)),
            _ => Err(PhoneError::OutOfReach),
        }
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
        let reply = BridgeReply::Ax { response: Response { kind: 1, notification: 0, error: 0, object: None, result } };
        let line = serde_json::to_string(&serde_json::json!({ "type": "bridge_result", "id": 7, "reply": reply })).expect("written");
        assert_eq!(serde_json::from_str::<FromApp>(&line).expect("read"), FromApp::BridgeResult { id: 7, reply: Box::new(reply) });
    }

    #[tokio::test(start_paused = true)]
    async fn nobody_waits_for_ever_for_a_phone_that_says_nothing() {
        let (sender, mut pump) = BridgeSender::new();
        let mut device = BridgeDevice::new(sender);
        let (end, _) = tokio::join!(device.press_return(), pump.next());
        assert!(matches!(end, Err(PhoneError::OutOfReach)));
    }
}
