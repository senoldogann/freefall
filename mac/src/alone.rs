//! The phone works by itself through its own loopback packet tunnel (`ios/Route`, 10.7.0.2 <-> 10.7.0.1).
//!
//! Once connected, `LocalPhone` holds an open RemotePairing `Phone` session (screen reader, HID touch, app service, pasteboard,
//! screen capture, lockdown) and executes `BridgeOp`s from the Mac locally in a few milliseconds — keeping secrets on the phone.

use std::net::{IpAddr, Ipv4Addr};
use std::pin::pin;
use std::time::{Duration, Instant};

use base64::Engine as _;
use tokio::time::Instant as Clock;

use crate::abilities::{self, Chosen, Trouble};
use crate::agent;
use crate::ax::{self, AxError, ObjectRef, Skeleton, Translator};
use crate::bridge::{BridgeOp, BridgeReply};
use crate::core::catalog::App;
use crate::core::guard;
use crate::core::screen::Screen;
use crate::phone::{self, KnownSecrets, LOCK_CHANGED, News, Phone, PhoneError};
use crate::ports::Device;
use crate::remote::{self, PortSource, RouteFailure, Stage, Step, Through};
use crate::watch::{Looked, Pages, Until, look_until, read_on};
use crate::way::{Route, Way};

/// Where the tunnel of the app leads, and where the phone seems to be when it calls itself (`ios/Route`).
pub const ITSELF: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 1);
const CALLER: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 2);

#[derive(Debug, thiserror::Error)]
pub enum AloneError {
    #[error(transparent)]
    Entry(#[from] RouteFailure),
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
    service_failure: Option<RouteFailure>,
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
/// Whoever holds a locked phone may be anybody.
const LOCKED: &str = "the phone is locked, and only its owner can open it";

impl LocalPhone {
    /// Goes in over `10.7.0.1:<port>` (0 = 49152). Only this needs mobile data to be off for a moment where there is no Wi-Fi; nothing is
    /// opened yet.
    pub async fn enter(record: &[u8], port: u16, source: PortSource, through: Through) -> Result<Self, RouteFailure> {
        let start = Clock::now();
        let (port, source) = if port == 0 { (remote::PORT, PortSource::Usual) } else { (port, source) };
        // Whoever is the tunnel names it. Everybody else can see whether there is one.
        if through.is_none() && remote::own_address(ITSELF).await != Some(IpAddr::V4(CALLER)) {
            return Err(Step::at(Stage::TunnelInterface, start, port, source).failed("interface_unavailable"));
        }
        let tcp = Step::at(Stage::FirstTcp, start, port, source);
        let door = remote::dial_itself(ITSELF, port, through, tcp).await?;
        let route = remote::enter_at(door, ITSELF, record, through, (port, source), start).await?;
        Ok(Self::holding(route))
    }

    fn holding(route: Route) -> Self {
        Self {
            route, way: Way::new("", None), phone: None, secrets: KnownSecrets::default(), last_app: None, news: None,
            slow: None, asked_lock: Duration::ZERO, service_failure: None,
        }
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
        let start = Clock::now();
        self.service_failure = None;
        let mut service = None;
        let mut mark = |name, port| service = Some(Step::service(start, name, port));
        let opened = match self.phone.take() {
            Some(phone) if phone.eyes().is_open() => Ok(phone),
            Some(mut phone) => phone.reopen_eyes_tracked(&mut mark).await.map(|()| phone),
            None => {
                let open = Phone::over_tracked(self.route.clone(), &mut self.way, self.secrets.clone(), &mut mark);
                match tokio::time::timeout(TIME_TO_OPEN, open).await {
                    Ok(result) => result,
                    Err(_) => Err(PhoneError::Slow(TIME_TO_OPEN)),
                }
            }
        };
        match opened {
            Ok(phone) => Ok(self.phone.insert(phone)),
            Err(error) => {
                if let Some(step) = service {
                    let cause = match remote::transport_error(&self.route.tunnel) {
                        Some(cause) => cause,
                        None => service_error(&error),
                    };
                    self.service_failure = Some(step.failed(cause));
                }
                Err(error)
            }
        }
    }

    /// The last failure to open a service during this operation.
    pub fn take_service_failure(&mut self) -> Option<RouteFailure> {
        self.service_failure.take()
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
                Ok(true) => return BridgeReply::Error { text: LOCKED.into() },
                Err(PhoneError::Ax(error)) => return map_ax_error(error),
                Err(error) => return BridgeReply::Error { text: error.to_string() },
            }
        }
        let last_app = self.last_app.clone().unwrap_or_else(|| HOME_SCREEN.to_owned());
        let sent_for = match &op {
            BridgeOp::GoTo { bundle_id, .. } | BridgeOp::Open { bundle_id, .. } => Some(bundle_id.clone()),
            _ => None,
        };
        let reply = match op {
            op @ (BridgeOp::CloseApps { .. } | BridgeOp::Turn { .. }) => self.carry_out_unless_locked(op, &last_app).await,
            op => self.carry_out(op, &last_app).await,
        };
        self.last_app = app_after(sent_for, &reply).or(self.last_app.take());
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

    /// The same for what asks and presses many times in a row: once the phone has told of its lock, nothing more is asked or pressed until
    /// it has said that it is open.
    async fn carry_out_unless_locked(&mut self, op: BridgeOp, last_app: &str) -> BridgeReply {
        // it listens since the lock was asked for
        let Some(mut news) = self.news.take() else { return BridgeReply::Error { text: "nobody would tell if the phone was locked".into() } };
        let mut route = self.route.clone();
        // whoever cannot say whether it is locked counts as locked
        let reply = unless_locked(self.carry_out(op, last_app), async || news.next().await.is_some(), async || phone::is_locked(&mut route).await.unwrap_or(true)).await;
        let Some(reply) = reply else {
            // it was left in the middle of a question, and whoever asks next must not get the answer
            self.phone = None;
            return BridgeReply::Error { text: LOCKED.into() };
        };
        self.news = Some(news);
        reply
    }

    async fn carry_out(&mut self, op: BridgeOp, last_app: &str) -> BridgeReply {
        // to ask for the lock the services may have had to be opened, and whoever waits has waited for that, too
        let time_left = abilities::LONGEST_IN_ONE.saturating_sub(self.asked_lock);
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
            BridgeOp::CloseApps { chosen } => close_apps(phone, &chosen, time_left).await,
            op => perform(phone, op, last_app).await,
        }
    }
}

/// What comes of the deed, or nothing if the phone was locked before its end. `has_changed` waits for news about the lock and says no if there
/// will be none any more. While the phone is asked whether it is locked, which takes up to a second, the deed stands still.
pub async fn unless_locked<T>(deed: impl Future<Output = T>, mut has_changed: impl AsyncFnMut() -> bool, mut is_locked: impl AsyncFnMut() -> bool) -> Option<T> {
    let mut deed = pin!(deed);
    loop {
        tokio::select! {
            biased;
            is_told = has_changed() => if !is_told || is_locked().await { return None },
            done = &mut deed => return Some(done),
        }
    }
}

/// The app he is in after this, if it is one that is brought back to him: the one that was read, or the one that was sent for and that nobody has read
/// yet. "X'i aç" is over before anybody reads X, and a button of the phone may bring ours over it.
fn app_after(sent_for: Option<String>, reply: &BridgeReply) -> Option<String> {
    let app = match reply {
        BridgeReply::Screen { screen, .. } | BridgeReply::Acted { screen: Some(screen), .. } => Some(screen.bundle_id.clone()),
        BridgeReply::Ok | BridgeReply::Pid { .. } => sent_for,
        _ => None,
    };
    app.filter(|app| ![guard::OWN, HOME_SCREEN, ""].contains(&app.as_str()))
}

fn service_error(error: &PhoneError) -> String {
    match error {
        PhoneError::Service { source, .. } => remote::device_error(source),
        PhoneError::Missing(_) => "service_not_advertised".to_owned(),
        PhoneError::Slow(_) | PhoneError::Ax(AxError::Stuck | AxError::Timeout(_)) => "timeout".to_owned(),
        PhoneError::Ax(AxError::Io(error)) => remote::io_error(error),
        PhoneError::Ax(AxError::Closed) => "closed".to_owned(),
        PhoneError::Ax(AxError::Archive(_)) => "invalid_accessibility_reply".to_owned(),
        PhoneError::Ax(AxError::Refused { error, .. }) => format!("accessibility {error}"),
        _ => "service_failed".to_owned(),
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
                Ok(Pages { found, now, is_all, has_gap }) => {
                    let secrets = now.items.iter().map(|item| item.object).filter(|object| phone.is_secret(*object)).collect();
                    BridgeReply::Read { found, screen: now, secrets, is_all, has_gap }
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
        BridgeOp::Drag { start, end, ms, rests } => {
            let done = if rests { phone.slide(start, end).await } else { phone.drag(start, end, Duration::from_millis(ms)).await };
            match done {
                Ok(()) => BridgeReply::Ok,
                Err(e) => BridgeReply::Error { text: e.to_string() },
            }
        }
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
        BridgeOp::CloseApps { chosen } => close_apps(phone, &chosen, abilities::LONGEST_IN_ONE).await,
        BridgeOp::Turn { place, is_on } => match abilities::turn_at(&place, is_on, phone).await {
            Ok(()) => BridgeReply::Ok,
            Err(trouble) => map_trouble(trouble),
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

async fn close_apps<D: Device>(phone: &mut D, chosen: &Chosen, longest: Duration) -> BridgeReply {
    match abilities::sweep(chosen, phone, longest).await {
        Ok(swept) => BridgeReply::Swept { swept },
        Err(trouble) => map_trouble(trouble),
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

fn map_trouble(trouble: Trouble) -> BridgeReply {
    match trouble {
        Trouble::Refused(why) => BridgeReply::Refused { why },
        Trouble::Phone(PhoneError::Ax(error)) => map_ax_error(error),
        Trouble::Phone(error) => BridgeReply::Error { text: error.to_string() },
        Trouble::Store(error) => BridgeReply::Error { text: error.to_string() },
    }
}

/// Goes the whole way once and tells how long each step took. Nothing on the screen is told, only how much of it there is.
pub async fn try_out(record: &[u8], port: u16, tell: &(dyn Fn(&str) + Sync)) -> Result<(), AloneError> {
    let start = Instant::now();
    let after = |what: &str| tell(&format!("{:.0} ms: {what}", start.elapsed().as_secs_f64() * 1000.0));
    let mut local = LocalPhone::enter(record, port, PortSource::Explicit, None).await?;
    after("let in");
    let front = ax::front_app(local.at_work().await?.eyes()).await?;
    after(&format!("process {} is in front", front.pid));
    let Look { things, took, .. } = local.look().await?;
    after(&format!("a page of {things} things read in {:.0} ms", took.as_secs_f64() * 1000.0));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use idevice::rsd::{RsdHandshake, RsdService};
    use idevice::tcp::adapter::Adapter;
    use socket2::SockRef;
    use tokio::io::AsyncReadExt;
    use tokio::net::{TcpListener, TcpStream};

    use super::*;
    use crate::ax::session::SERVICE;
    use crate::way::Kind;

    /// When it is told, and what the phone answers then: whether it is locked, or that nobody tells any more.
    type Told = &'static [(u64, Option<bool>)];

    /// News may be about an open phone, too. From the moment of the news nothing is pressed until the phone has said that it is open, however
    /// long that takes, and nothing at all if it is locked or nobody tells any more.
    #[tokio::test(start_paused = true)]
    async fn nothing_is_pressed_between_the_news_of_a_lock_and_the_answer() {
        // and when the last press may be
        let cases: [(Told, Option<u64>); 4] = [(&[(1000, Some(false)), (2500, Some(true))], Some(2500)), (&[(2000, Some(true))], Some(2000)), (&[(2000, None)], Some(2000)), (&[(2000, Some(false))], None)];
        for question in [0, 50, 300, 800, 3000].map(Duration::from_millis) {
            for (news, locked_at) in cases {
                let (mut told, answer, is_asking, presses, start) = (news.iter(), Cell::new(true), Cell::new(false), RefCell::new(Vec::new()), Clock::now());
                let has_changed = async || {
                    let Some((at, is_locked)) = told.next() else { return std::future::pending().await };
                    tokio::time::sleep_until(start + Duration::from_millis(*at)).await;
                    answer.set(is_locked.unwrap_or(true));
                    is_locked.is_some()
                };
                let is_locked = async || {
                    is_asking.set(true);
                    tokio::time::sleep(question).await;
                    is_asking.set(false);
                    answer.get()
                };
                let deed = async {
                    for _ in 0..20 {
                        tokio::time::sleep(Duration::from_millis(280)).await;
                        assert!(!is_asking.get(), "pressed while the phone was asked, {question:?}, {news:?}");
                        presses.borrow_mut().push(start.elapsed().as_millis());
                    }
                };
                let is_done = unless_locked(deed, has_changed, is_locked).await.is_some();
                let presses = presses.into_inner();
                assert_eq!(is_done, locked_at.is_none(), "{question:?}, {news:?}");
                match locked_at {
                    Some(at) => assert!(presses.len() >= 3 && presses.iter().all(|press| *press <= at.into()), "{question:?}, {news:?}: {presses:?}"),
                    None => assert_eq!(presses.len(), 20, "{question:?}, {news:?}"),
                }
            }
        }
    }

    #[test]
    fn the_app_he_is_brought_back_to_is_also_one_that_was_only_opened() {
        let (app, other) = (|name: &str| Some(name.to_owned()), "com.example.app");
        let seen = BridgeReply::Screen { screen: Screen { bundle_id: other.into(), ..Screen::default() }, secrets: Vec::new(), is_still: true };
        assert_eq!(app_after(None, &seen), app(other));
        assert_eq!(app_after(app(other), &BridgeReply::Ok), app(other), "gone to");
        assert_eq!(app_after(app(other), &BridgeReply::Pid { pid: 7 }), app(other), "opened");
        assert_eq!(app_after(app(other), &BridgeReply::Error { text: "no".into() }), None, "the phone refused it");
        assert_eq!(app_after(None, &BridgeReply::Pid { pid: 7 }), None, "brought back, so it is known already");
        for never in [guard::OWN, HOME_SCREEN] {
            assert_eq!(app_after(app(never), &BridgeReply::Ok), None, "{never}");
        }
    }

    #[tokio::test]
    async fn a_reset_during_a_developer_service_reports_its_advertised_port() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.expect("listen on loopback");
        let port = listener.local_addr().expect("local address").port();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept on loopback");
            let mut syn = [0; 60];
            socket.read_exact(&mut syn).await.expect("read the first tunneled TCP header");
            assert_eq!(u16::from_be_bytes([syn[42], syn[43]]), port);
            SockRef::from(&socket).set_linger(Some(Duration::ZERO)).expect("reset on drop");
        });
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await.expect("connect on loopback");
        let place = |text: &str| text.parse().expect("IPv6 address");
        let tunnel = Adapter::new(Box::new(stream), place("fd00::1"), place("fd00::2")).to_async_handle();
        let service = RsdService { entitlement: String::new(), port, uses_remote_xpc: false, features: None, service_version: None };
        let services = RsdHandshake { services: [(SERVICE.to_owned(), service)].into(), protocol_version: 0, properties: Default::default(), uuid: String::new() };
        let route = Route { tunnel, services, kind: Kind::Anywhere, pulse: None, held: None };
        let mut phone = LocalPhone::holding(route);
        let reply = phone.execute(BridgeOp::Apps).await;
        assert!(matches!(reply, BridgeReply::Error { .. }));
        let failure = phone.take_service_failure().expect("developer service failed");
        assert_eq!((failure.stage, failure.port, failure.port_source), (Stage::Service, Some(port), PortSource::ServiceDirectory));
        assert_eq!(failure.service.as_deref(), Some(SERVICE));
        assert!(failure.error.starts_with("ConnectionReset (errno "), "{failure}");
        server.await.expect("peer finished");
    }
}
