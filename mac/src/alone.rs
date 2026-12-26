//! The phone works by itself through its own loopback packet tunnel (`ios/Route`, 10.7.0.2 <-> 10.7.0.1).
//!
//! Once connected, `LocalPhone` holds an open RemotePairing `Phone` session (screen reader, HID touch, app service, pasteboard,
//! screen capture, lockdown) and executes `BridgeOp`s from the Mac locally in a few milliseconds — keeping secrets on the phone.

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use base64::Engine as _;

use crate::agent;
use crate::ax::{self, AxError, ObjectRef, Skeleton, Translator};
use crate::bridge::{BridgeOp, BridgeReply};
use crate::core::catalog::App;
use crate::core::guard;
use crate::core::screen::Screen;
use crate::phone::{KnownSecrets, LOCK_CHANGED, News, Phone, PhoneError};
use crate::ports::Device;
use crate::remote::{self, Answer, Through};
use crate::watch::{Looked, Pages, Until, look_until, read_on};
use crate::way::{Route, Way};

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

/// The phone, reached from within itself. The way in is kept apart from what goes over it: outside a new way is not to be had, while a
/// screen reader that broke is opened anew over the old one in a moment.
pub struct LocalPhone {
    route: Route,
    /// Kept for as long as the route, because it knows when the screen reader was started last: iOS does not start it twice within ten
    /// seconds.
    way: Way,
    /// Open only while something is done.
    phone: Option<Phone>,
    secrets: KnownSecrets,
    /// The app the owner was in last, besides ours.
    last_app: Option<String>,
    /// Tells when the phone is locked or opened, so that nobody has to ask before every step: asking takes most of a second.
    news: Option<News>,
    /// About the last thing that was done, if it took long, and how much of it the question took whether the phone is locked.
    slow: Option<String>,
    asked_lock: Duration,
}

/// How a page was read, without what is on it.
pub struct Look {
    pub things: usize,
    pub took: Duration,
    /// The services had to be opened for it.
    pub was_anew: bool,
    pub is_locked: bool,
}

/// So long the services may take to open over a way that is there.
const TIME_TO_OPEN: Duration = Duration::from_secs(12);
const HOME_SCREEN: &str = "com.apple.springboard";
/// What takes longer than this is told.
const SLOW: Duration = Duration::from_millis(400);

impl LocalPhone {
    /// Goes in over `10.7.0.1:<port>` (0 = 49152). Only this needs mobile data to be off for a moment where there is no Wi-Fi; nothing is
    /// opened yet.
    pub async fn enter(record: &[u8], port: u16, through: Through) -> Result<Self, AloneError> {
        // whoever is the tunnel himself names it, and everybody else can see whether there is one
        if through.is_none() && remote::own_address(ITSELF).await != Some(IpAddr::V4(CALLER)) {
            return Err(AloneError::NoTunnel);
        }
        let door = match remote::dial_itself(ITSELF, port, through).await {
            Answer::Open(door) => door,
            other => return Err(AloneError::Shut(format!("{other:?}"))),
        };
        let route = remote::enter(door, ITSELF, record, through).await?;
        Ok(Self { route, way: Way::new("", None), phone: None, secrets: KnownSecrets::default(), last_app: None, news: None, slow: None, asked_lock: Duration::ZERO })
    }

    /// Whether the way in is still open, whatever became of the services.
    pub fn is_open(&self) -> bool {
        !self.route.is_gone()
    }

    /// Returns when it is not open any more, and why.
    pub async fn gone(&self) -> String {
        self.route.gone().await
    }

    /// Whether anybody at its other end still answers.
    pub async fn answers(&self) -> bool {
        self.route.answers().await
    }

    /// Lets go of the screen reader, so that the Mac or nobody can have it, and of everything that would knock at this phone.
    pub fn rest(&mut self) -> std::io::Result<()> {
        self.phone = None;
        self.news = None;
        self.route.fall_silent()
    }

    /// The phone with its services open.
    async fn at_work(&mut self) -> Result<&mut Phone, PhoneError> {
        let phone = match self.phone.take() {
            Some(phone) if phone.eyes().is_open() => phone,
            Some(mut phone) => {
                phone.reopen_eyes().await?;
                phone
            }
            None => {
                let open = Phone::over(self.route.clone(), &mut self.way, self.secrets.clone());
                tokio::time::timeout(TIME_TO_OPEN, open).await.map_err(|_| PhoneError::Slow(TIME_TO_OPEN))??
            }
        };
        Ok(self.phone.insert(phone))
    }

    /// Reads the page in front, for a test that must not tell what is on it.
    pub async fn look(&mut self) -> Result<Look, AloneError> {
        let was_anew = self.phone.is_none();
        let start = Instant::now();
        let phone = self.at_work().await?;
        let things = agent::read(phone, "", &Screen::default()).await?.items.len();
        let took = start.elapsed();
        Ok(Look { things, took, was_anew, is_locked: phone.ask_whether_locked().await? })
    }

    pub async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        self.at_work().await?.apps().await
    }

    /// Executes one `BridgeOp` locally on the iPhone and returns the wire reply.
    pub async fn execute(&mut self, op: BridgeOp) -> BridgeReply {
        let (start, name, was_anew) = (Instant::now(), op.name(), self.phone.is_none());
        let reply = self.fulfil(op).await;
        let (took, asked) = (start.elapsed(), std::mem::take(&mut self.asked_lock));
        self.slow = (took > SLOW).then(|| format!("{name} took {} ms, {} of them for the lock{}", took.as_millis(), asked.as_millis(), if was_anew { ", with the services opened" } else { "" }));
        reply
    }

    /// What took long, for the diary.
    pub fn take_slow(&mut self) -> Option<String> {
        self.slow.take()
    }

    async fn fulfil(&mut self, op: BridgeOp) -> BridgeReply {
        if !matches!(op, BridgeOp::IsLocked | BridgeOp::Apps | BridgeOp::LetGo) {
            let start = Instant::now();
            let is_locked = self.is_locked().await;
            self.asked_lock = start.elapsed();
            match is_locked {
                Ok(false) => {}
                // whoever holds a locked phone may be anybody
                Ok(true) => return BridgeReply::Error { text: "the phone is locked, and only its owner can open it".into() },
                Err(PhoneError::Ax(error)) => return map_ax_error(error),
                Err(error) => return BridgeReply::Error { text: error.to_string() },
            }
        }
        let last_app = self.last_app.clone().unwrap_or_else(|| HOME_SCREEN.to_owned());
        let reply = self.carry_out(op, &last_app).await;
        if let BridgeReply::Screen { screen, .. } | BridgeReply::Acted { screen: Some(screen), .. } = &reply
            && ![guard::OWN, HOME_SCREEN, ""].contains(&screen.bundle_id.as_str())
        {
            self.last_app = Some(screen.bundle_id.clone());
        }
        reply
    }

    /// As the phone itself says it: asked once, and again after it has told that it changed. The app hears of it ten seconds late and more.
    async fn is_locked(&mut self) -> Result<bool, PhoneError> {
        let told = self.news.as_mut().and_then(News::told);
        let phone = self.at_work().await?;
        match told {
            Some(told) if told.is_empty() => {}
            Some(_) => phone.forget_lock(),
            // nobody listens yet or any more; first that, or what happens in between would be missed
            None => {
                let news = phone.tell_about(&[LOCK_CHANGED]).await?;
                phone.forget_lock();
                let is_locked = phone.is_locked().await;
                self.news = Some(news);
                return is_locked;
            }
        }
        phone.is_locked().await
    }

    async fn carry_out(&mut self, op: BridgeOp, last_app: &str) -> BridgeReply {
        let phone = match self.at_work().await {
            Ok(phone) => phone,
            Err(PhoneError::Ax(error)) => return map_ax_error(error),
            Err(error) => return BridgeReply::Error { text: error.to_string() },
        };
        match op {
            BridgeOp::Picture => match phone.small_picture().await {
                Ok(bytes) => BridgeReply::Picture { image_b64: base64::engine::general_purpose::STANDARD.encode(bytes) },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::IsLocked => match phone.is_locked().await {
                Ok(value) => BridgeReply::Bool { value },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            BridgeOp::Apps => match phone.apps().await {
                Ok(apps) => BridgeReply::Apps { apps },
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            op => perform(phone, op, last_app).await,
        }
    }
}

/// Does what works on every phone, also on one that a test plays.
pub async fn perform<D: Device>(phone: &mut D, op: BridgeOp, last_app: &str) -> BridgeReply {
    match op {
        BridgeOp::ReadFront { skeleton, asks_for_code, until } => match look(phone, skeleton, asks_for_code, &until).await {
            Ok((Looked { screen, is_still }, secrets)) => BridgeReply::Screen { screen, secrets, is_still },
            Err(e) => map_ax_error(e),
        },
        BridgeOp::Act { request, skeleton, asks_for_code, until } => {
            let Some(request) = request.into_request() else {
                return BridgeReply::Error { text: "unknown ax parameter".into() };
            };
            match phone.eyes().ask(request).await {
                Ok(response) if ax::was_done(&response) => match look(phone, skeleton, asks_for_code, &until).await {
                    Ok((Looked { screen, is_still }, secrets)) => BridgeReply::Acted { was_done: true, screen: Some(screen), secrets, is_still },
                    // it was done all the same, and whoever asks looks himself
                    Err(_) => BridgeReply::Acted { was_done: true, screen: None, secrets: Vec::new(), is_still: false },
                },
                Ok(_) => BridgeReply::Acted { was_done: false, screen: None, secrets: Vec::new(), is_still: false },
                Err(e) => map_ax_error(e),
            }
        }
        BridgeOp::ReadPanel { panel, asks_for_code } => {
            let owner = if asks_for_code { "doğrulama kodu" } else { "" };
            match agent::scan_panel(phone, owner, panel).await {
                Ok(screen) => {
                    let secrets = screen
                        .as_ref()
                        .map(|s| s.items.iter().map(|i| i.object).filter(|o| phone.is_secret(*o)).collect())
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
            match phone.eyes().ask(request).await {
                Ok(response) => BridgeReply::Ax { response },
                Err(e) => map_ax_error(e),
            }
        }
        BridgeOp::ReadOn { direction, pages, most, asks_for_code } => {
            let owner = if asks_for_code { "doğrulama kodu" } else { "" };
            let now = match phone.read_front(owner, &Screen::default()).await {
                Ok(now) => now,
                Err(e) => return map_ax_error(e),
            };
            match read_on(phone, owner, now, direction, pages, most).await {
                Ok(Pages { found, now, is_all }) => {
                    let secrets = now.items.iter().map(|item| item.object).filter(|object| phone.is_secret(*object)).collect();
                    BridgeReply::Read { found, screen: now, secrets, is_all }
                }
                Err(e) => BridgeReply::Error { text: e.to_string() },
            }
        }
        BridgeOp::ReopenEyes => match phone.reopen_eyes().await {
            Ok(()) => BridgeReply::Ok,
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::Open { bundle_id, link } => match phone.open(&bundle_id, link.as_deref()).await {
            Ok(pid) => BridgeReply::Pid { pid },
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::GoTo { bundle_id, link } => match phone.go_to(&bundle_id, link.as_deref()).await {
            Ok(()) => BridgeReply::Ok,
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::BringBack => match phone.open(last_app, None).await {
            Ok(pid) => BridgeReply::Pid { pid },
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::Touch { spot, hold_ms } => match phone.touch(spot, Duration::from_millis(hold_ms)).await {
            Ok(()) => BridgeReply::Ok,
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::Drag { start, end, ms } => match phone.drag(start, end, Duration::from_millis(ms)).await {
            Ok(()) => BridgeReply::Ok,
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::TypeText { field, text } => {
            let typing = match phone.prepare_typing(&text).await {
                Ok(t) => t,
                Err(e) => return BridgeReply::Error { text: e.to_string() },
            };
            match phone.paste(typing, field, &text).await {
                Ok(()) => BridgeReply::Ok,
                Err(PhoneError::NotTyped) => BridgeReply::NotTyped,
                Err(e) => BridgeReply::Error { text: e.to_string() },
            }
        }
        BridgeOp::LetGo => {
            phone.let_go();
            BridgeReply::Ok
        }
        BridgeOp::PressReturn => match phone.press_return().await {
            Ok(()) => BridgeReply::Ok,
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::Perform { command } => match phone.perform(&command).await {
            Ok(value) => BridgeReply::Bool { value },
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        BridgeOp::HomeScreen => match phone.home_screen().await {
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
            Ok(layout) => match phone.arrange(layout).await {
                Ok(()) => BridgeReply::Ok,
                Err(e) => BridgeReply::Error { text: e.to_string() },
            },
            Err(e) => BridgeReply::Error { text: e.to_string() },
        },
        // these need the phone itself
        BridgeOp::Picture | BridgeOp::IsLocked | BridgeOp::Apps => BridgeReply::Error { text: "not here".into() },
    }
}

/// The page, and which of its fields hold secrets.
async fn look(phone: &impl Device, skeleton: Skeleton, asks_for_code: bool, until: &Until) -> Result<(Looked, Vec<ObjectRef>), AxError> {
    let owner = if asks_for_code { "doğrulama kodu" } else { "" };
    let looked = look_until(phone, owner, &Screen { skeleton, ..Screen::default() }, until).await?;
    let secrets = looked.screen.items.iter().map(|item| item.object).filter(|object| phone.is_secret(*object)).collect();
    Ok((looked, secrets))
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
    let mut local = LocalPhone::enter(record, port, None).await?;
    after("let in");
    let front = ax::front_app(local.at_work().await?.eyes()).await?;
    after(&format!("process {} is in front", front.pid));
    let Look { things, took, .. } = local.look().await?;
    after(&format!("a page of {things} things read in {:.0} ms", took.as_secs_f64() * 1000.0));
    Ok(())
}
