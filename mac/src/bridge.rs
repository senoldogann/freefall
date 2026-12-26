//! Drives the iPhone's local `Phone` session (`crate::alone`) from the Mac over `crate::companion`, so that every screen read,
//! tap, swipe, typing, screenshot and ability runs locally on the phone (~20 ms per screen read, zero secrets leaving the phone)
//! while the Mac's Claude brain, memory, habits, jobs and consent judge stay unchanged.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

use crate::ax::{AxError, Element, ObjectRef, Param, Request, Response, Skeleton, Translator};
use crate::core::command::{Command, Place};
use crate::core::conceal;
use crate::core::layout::Installed;
use crate::core::screen::Screen;
use crate::phone::{PhoneError, Spot};
use crate::ports::Device;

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
    ReadFront { skeleton: Skeleton, asks_for_code: bool },
    ReadPanel { panel: Place, asks_for_code: bool },
    AxAsk { request: WireRequest },
    ReopenEyes,
    Open { bundle_id: String, link: Option<String> },
    Touch { spot: Spot, hold_ms: u64 },
    Drag { start: Spot, end: Spot, ms: u64 },
    TypeText { field: ObjectRef, text: String },
    LetGo,
    PressReturn,
    Picture,
    Perform { command: Command },
    HomeScreen,
    Arrange { layout_xml: String },
    IsLocked,
    Apps,
}

/// Result returned from the phone's local Rust engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BridgeReply {
    Ok,
    Bool { value: bool },
    Pid { pid: i64 },
    Screen { screen: Screen, secrets: Vec<ObjectRef> },
    Panel { screen: Option<Screen>, secrets: Vec<ObjectRef> },
    Ax { response: Response },
    Picture { png_b64: String },
    HomeScreen { layout_xml: String, installed: Vec<Installed> },
    Apps { apps: Vec<crate::core::catalog::App> },
    NotTyped,
    AxRefused { req_kind: i64, error: i64 },
    AxClosed,
    AxTimeout { req_kind: i64 },
    Error { text: String },
}

/// One pending call from `BridgeDevice` to `Service`, which sends it over `Companion` and fulfills `reply`.
pub struct BridgeCall {
    pub id: u64,
    pub op: BridgeOp,
    pub reply: oneshot::Sender<BridgeReply>,
}

/// Sends `BridgeOp`s over an `mpsc` channel to the active `Companion` session.
#[derive(Clone)]
pub struct BridgeSender {
    next_id: Arc<AtomicU64>,
    tx: mpsc::UnboundedSender<BridgeCall>,
}

impl BridgeSender {
    pub fn new() -> (Self, mpsc::UnboundedReceiver<BridgeCall>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (Self { next_id: Arc::new(AtomicU64::new(1)), tx }, rx)
    }

    pub async fn call(&self, op: BridgeOp) -> Result<BridgeReply, PhoneError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx.send(BridgeCall { id, op, reply: reply_tx }).map_err(|_| PhoneError::OutOfReach)?;
        reply_rx.await.map_err(|_| PhoneError::OutOfReach)
    }
}

/// `Translator` backed by `BridgeOp::AxAsk` for individual AX calls (presses, focus, abilities).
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

/// A `Device` whose eyes, fingers, apps and abilities run locally on the phone through its own loopback tunnel.
pub struct BridgeDevice {
    sender: BridgeSender,
    eyes: BridgeEyes,
    secrets: Mutex<HashSet<ObjectRef>>,
}

impl BridgeDevice {
    pub fn new(sender: BridgeSender) -> Self {
        let eyes = BridgeEyes { sender: sender.clone() };
        Self { sender, eyes, secrets: Mutex::default() }
    }

    fn record_secrets(&self, secrets: Vec<ObjectRef>) {
        if secrets.is_empty() {
            return;
        }
        let mut set = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        set.extend(secrets);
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

    fn conceal(&self, elements: Vec<Element>, _may_show_codes: bool) -> (Vec<Element>, bool) {
        // Secrets are concealed on the phone before any screen leaves it.
        let secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        let has_secret = elements.iter().any(|e| secrets.contains(&e.object));
        (elements, has_secret)
    }

    fn is_secret(&self, field: ObjectRef) -> bool {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner).contains(&field)
    }

    async fn read_front(&self, owner: &str, last: &Screen) -> Result<Screen, AxError> {
        let op = BridgeOp::ReadFront { skeleton: last.skeleton.clone(), asks_for_code: conceal::asks_for_code(owner) };
        match self.sender.call(op).await {
            Ok(BridgeReply::Screen { screen, secrets }) => {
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
        let op = BridgeOp::Drag { start, end, ms: time.as_millis() as u64 };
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
            BridgeReply::Picture { png_b64 } => base64::engine::general_purpose::STANDARD
                .decode(png_b64)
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

    #[tokio::test]
    async fn bridge_device_round_trips_read_front_and_records_secrets() {
        let (sender, mut rx) = BridgeSender::new();
        let mut device = BridgeDevice::new(sender);
        let secret_obj = ObjectRef { pid: 42, id: 7, is_app: false };

        let server = tokio::spawn(async move {
            let first = rx.recv().await.expect("read_front");
            assert!(matches!(first.op, BridgeOp::ReadFront { asks_for_code: false, .. }));
            let screen = Screen { app: "Snapchat".into(), bundle_id: "com.toyopagroup.picaboo".into(), has_secret: true, ..Screen::default() };
            let _ = first.reply.send(BridgeReply::Screen { screen, secrets: vec![secret_obj] });

            let second = rx.recv().await.expect("open");
            assert!(matches!(second.op, BridgeOp::Open { ref bundle_id, .. } if bundle_id == "com.toyopagroup.picaboo"));
            let _ = second.reply.send(BridgeReply::Pid { pid: 42 });

            let third = rx.recv().await.expect("paste");
            assert!(matches!(third.op, BridgeOp::TypeText { ref text, .. } if text == "selam"));
            let _ = third.reply.send(BridgeReply::NotTyped);
        });

        let screen = device.read_front("snapchat aç", &Screen::default()).await.expect("screen");
        assert_eq!(screen.app, "Snapchat");
        assert!(device.is_secret(secret_obj));
        assert_eq!(device.open("com.toyopagroup.picaboo", None).await.expect("pid"), 42);
        assert!(matches!(device.paste((), secret_obj, "selam").await, Err(PhoneError::NotTyped)));
        server.await.expect("server");
    }
}
