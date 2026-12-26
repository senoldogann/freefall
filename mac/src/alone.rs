//! The phone works by itself through its own loopback packet tunnel (`ios/Route`, 10.7.0.2 <-> 10.7.0.1).
//!
//! Once connected, `LocalPhone` holds an open RemotePairing `Phone` session (screen reader, HID touch, app service, pasteboard,
//! screen capture, lockdown) and executes `BridgeOp`s from the Mac locally in a few milliseconds — keeping secrets on the phone.

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use base64::Engine as _;

use crate::agent;
use crate::ax::{self, AxError, Translator};
use crate::bridge::{BridgeOp, BridgeReply};
use crate::core::catalog::App;
use crate::core::screen::Screen;
use crate::phone::{Phone, PhoneError};
use crate::remote::{self, Answer};
use crate::way::Way;

/// Where the tunnel of the app leads, and where the phone seems to be when it calls itself (`ios/Route`).
pub const ITSELF: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 1);
const CALLER: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 2);

#[derive(Debug, thiserror::Error)]
pub enum AloneError {
    #[error("the tunnel of the app is not there")]
    NoTunnel,
    #[error("the phone did not open: {0}")]
    Shut(String),
    #[error("the phone did not let itself in: {0}")]
    Refused(#[from] idevice::IdeviceError),
    #[error(transparent)]
    Phone(#[from] PhoneError),
    #[error("the screen cannot be read: {0}")]
    Blind(#[from] AxError),
}

/// Persistent local `Phone` session living inside the iPhone app.
pub struct LocalPhone {
    phone: Phone,
}

impl LocalPhone {
    /// Connects to this phone's own RemotePairing daemon over `10.7.0.1:<port>` (0 = default 49152).
    pub async fn connect(record: &[u8], port: u16) -> Result<Self, AloneError> {
        if remote::own_address(ITSELF).await != Some(IpAddr::V4(CALLER)) {
            return Err(AloneError::NoTunnel);
        }
        let door = match remote::dial_itself(ITSELF, port).await {
            Answer::Open(door) => door,
            other => return Err(AloneError::Shut(format!("{other:?}"))),
        };
        let route = remote::enter(door, ITSELF, record).await?;
        let phone = Phone::over(route, &mut Way::new("", None)).await?;
        Ok(Self { phone })
    }

    pub fn is_alive(&self) -> bool {
        self.phone.is_there() && self.phone.eyes().is_open()
    }

    pub async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        self.phone.apps().await
    }

    /// Executes one `BridgeOp` locally on the iPhone and returns the wire reply.
    pub async fn execute(&mut self, op: BridgeOp) -> BridgeReply {
        match op {
            BridgeOp::ReadFront { skeleton, asks_for_code } => {
                let owner = if asks_for_code { "doğrulama kodu" } else { "" };
                let last = Screen { skeleton, ..Screen::default() };
                match agent::read(&self.phone, owner, &last).await {
                    Ok(screen) => {
                        let secrets = screen.items.iter().map(|i| i.object).filter(|o| self.phone.is_secret(*o)).collect();
                        BridgeReply::Screen { screen, secrets }
                    }
                    Err(e) => map_ax_error(e),
                }
            }
            BridgeOp::ReadPanel { panel, asks_for_code } => {
                let owner = if asks_for_code { "doğrulama kodu" } else { "" };
                match agent::scan_panel(&self.phone, owner, panel).await {
                    Ok(screen) => {
                        let secrets = screen
                            .as_ref()
                            .map(|s| s.items.iter().map(|i| i.object).filter(|o| self.phone.is_secret(*o)).collect())
                            .unwrap_or_default();
                        BridgeReply::Panel { screen, secrets }
                    }
                    Err(e) => map_ax_error(e),
                }
            }
            BridgeOp::AxAsk { request } => {
                let Some(request) = request.into_request() else {
                    return BridgeReply::Error { text: "unknown ax parameter".into() };
                };
                match self.phone.eyes().ask(request).await {
                    Ok(response) => BridgeReply::Ax { response },
                    Err(e) => map_ax_error(e),
                }
            }
            BridgeOp::ReopenEyes => match self.phone.reopen_eyes().await {
                Ok(()) => BridgeReply::Ok,
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Open { bundle_id, link } => match self.phone.open(&bundle_id, link.as_deref()).await {
                Ok(pid) => BridgeReply::Pid { pid },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Touch { spot, hold_ms } => match self.phone.touch(spot, Duration::from_millis(hold_ms)).await {
                Ok(()) => BridgeReply::Ok,
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Drag { start, end, ms } => match self.phone.drag(start, end, Duration::from_millis(ms)).await {
                Ok(()) => BridgeReply::Ok,
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::TypeText { field, text } => {
                let typing = match self.phone.prepare_typing(&text).await {
                    Ok(t) => t,
                    Err(e) => return BridgeReply::Error { text: e.to_string() },
                };
                match self.phone.paste(typing, field, &text).await {
                    Ok(()) => BridgeReply::Ok,
                    Err(PhoneError::NotTyped) => BridgeReply::NotTyped,
                    Err(e) => BridgeReply::Error { text: e.to_string() },
                }
            }
            BridgeOp::LetGo => {
                self.phone.let_go();
                BridgeReply::Ok
            }
            BridgeOp::PressReturn => match self.phone.press_return().await {
                Ok(()) => BridgeReply::Ok,
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Picture => match self.phone.picture().await {
                Ok(bytes) => BridgeReply::Picture { png_b64: base64::engine::general_purpose::STANDARD.encode(bytes) },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Perform { command } => match self.phone.perform(&command).await {
                Ok(value) => BridgeReply::Bool { value },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::HomeScreen => match self.phone.home_screen().await {
                Ok((layout, installed)) => {
                    let mut xml = Vec::new();
                    if let Err(e) = layout.to_writer_xml(&mut xml) {
                        return BridgeReply::Error { text: e.to_string() };
                    }
                    BridgeReply::HomeScreen { layout_xml: String::from_utf8_lossy(&xml).into_owned(), installed }
                }
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Arrange { layout_xml } => match plist::from_bytes(layout_xml.as_bytes()) {
                Ok(layout) => match self.phone.arrange(layout).await {
                    Ok(()) => BridgeReply::Ok,
                    Err(e) => BridgeReply::Error { text: e.to_string() },
                },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::IsLocked => match self.phone.is_locked().await {
                Ok(value) => BridgeReply::Bool { value },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Apps => match self.phone.apps().await {
                Ok(apps) => BridgeReply::Apps { apps },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
        }
    }
}

fn map_ax_error(e: AxError) -> BridgeReply {
    match e {
        AxError::Refused { kind, error } => BridgeReply::AxRefused { req_kind: kind, error },
        AxError::Timeout(kind) => BridgeReply::AxTimeout { req_kind: kind },
        AxError::Closed => BridgeReply::AxClosed,
        other => BridgeReply::Error { text: other.to_string() },
    }
}

/// Goes the whole way once and tells how long each step took. Nothing on the screen is told, only how much of it there is.
pub async fn try_out(record: &[u8], port: u16, tell: &(dyn Fn(&str) + Sync)) -> Result<(), AloneError> {
    let start = Instant::now();
    let after = |what: &str| tell(&format!("{:.0} ms: {what}", start.elapsed().as_secs_f64() * 1000.0));
    let local = LocalPhone::connect(record, port).await?;
    after("connected locally (screen reader, touch and apps are ready)");
    let front = ax::front_app(local.phone.eyes()).await?;
    after(&format!("process {} is in front", front.pid));
    let begun = Instant::now();
    let screen = agent::read(&local.phone, "", &Screen::default()).await?;
    after(&format!("a page of {} things read in {:.0} ms", screen.items.len(), begun.elapsed().as_secs_f64() * 1000.0));
    Ok(())
}
