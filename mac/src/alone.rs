//! The phone works by itself through its own loopback packet tunnel (`ios/Route`, 10.7.0.2 <-> 10.7.0.1).
//!
//! Once connected, `LocalPhone` holds an open RemotePairing `Phone` session (screen reader, HID touch, app service, pasteboard,
//! screen capture, lockdown) and executes `BridgeOp`s from the Mac locally in a few milliseconds — keeping secrets on the phone.

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use base64::Engine as _;
use tokio::time::Instant as Clock;

use crate::agent;
use crate::ax::{self, AxError, ObjectRef, Skeleton, Translator};
use crate::bridge::{BridgeOp, BridgeReply, Hidden, Turning, WireRequest};
use crate::core::guard;
use crate::core::screen::{HOME_SCREEN, Screen};
use crate::front;
use crate::image::{self, ImageError};
use crate::phone::{Development, KnownSecrets, LOCK_CHANGED, News, Phone, PhoneError};
use crate::ports::Device;
use crate::remote::{self, PortSource, RouteFailure, Stage, Step, Through};
use crate::watch::{Looked, Pages, Until, look_until, read_on};
use crate::way::{Route, Way};

/// Where the tunnel of the app leads, and where the phone seems to be when it calls itself (`ios/Route`).
pub const ITSELF: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 1);
const CALLER: Ipv4Addr = Ipv4Addr::new(10, 7, 0, 2);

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
    /// Where the owner was last, besides our app: an app or the home screen. Nobody knows while nobody looks.
    last_app: Option<String>,
    /// Tells when the phone is locked or opened, so that nobody has to ask before every step: asking takes most of a second.
    news: Option<News>,
    /// About the last thing that was done, if it took long, and how much of it the question took whether the phone is locked.
    slow: Option<String>,
    /// Of the picture that was taken in this operation.
    development: Option<Development>,
    asked_lock: Duration,
    service_failure: Option<RouteFailure>,
}

/// So long the services may take to open over a way that is there.
const TIME_TO_OPEN: Duration = Duration::from_secs(12);
/// So long iOS may take for a question about Apple's image, and for the 20 MB of it.
const TIME_TO_ASK: Duration = Duration::from_secs(15);
const TIME_TO_MOUNT: Duration = Duration::from_secs(90);
/// Our app waits behind this with its leaving.
const TIME_TO_LOOK_BEHIND: Duration = Duration::from_millis(1500);
/// What takes longer than this is told.
const SLOW: Duration = Duration::from_millis(400);

impl LocalPhone {
    /// Goes in over `10.7.0.1:<port>`. Only this needs mobile data to be off for a moment where there is no Wi-Fi; nothing is
    /// opened yet.
    pub async fn enter(record: &[u8], port: u16, source: PortSource, through: Through) -> Result<Self, RouteFailure> {
        let start = Clock::now();
        // Whoever is the tunnel names it. Everybody else can see whether there is one.
        if through.is_none() && remote::own_address(ITSELF).await != Some(IpAddr::V4(CALLER)) {
            return Err(Step::at(Stage::TunnelInterface, start, port, source).failed("interface_unavailable"));
        }
        let tcp = Step::at(Stage::FirstTcp, start, port, source);
        let door = remote::dial_itself(ITSELF, port, through, &tcp).await?;
        let route = remote::enter_at(door, ITSELF, record, through, (port, source), start).await?;
        Ok(Self::holding(route))
    }

    fn holding(route: Route) -> Self {
        Self {
            route, way: Way::new("", None), phone: None, secrets: KnownSecrets::default(), last_app: None, news: None,
            slow: None, development: None, asked_lock: Duration::ZERO, service_failure: None,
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

    /// If Apple's developer image is missing, without which nothing else here works: what Apple has to be asked for a ticket with.
    pub async fn missing_image(&mut self) -> Result<Option<Vec<u8>>, ImageError> {
        tokio::time::timeout(TIME_TO_ASK, image::missing(&mut self.route)).await.map_err(|_| ImageError::Slow(TIME_TO_ASK))?
    }

    pub async fn mount(&mut self, disk: &[u8], ticket: &[u8]) -> Result<(), ImageError> {
        // what is open knows only the services from before
        (self.phone, self.news) = (None, None);
        tokio::time::timeout(TIME_TO_MOUNT, image::mount(&mut self.route, disk, ticket)).await.map_err(|_| ImageError::Slow(TIME_TO_MOUNT))?
    }

    /// Lets go of the screen reader, so that the Mac or nobody can have it, and of everything that would knock at this phone.
    pub fn rest(&mut self) -> std::io::Result<()> {
        self.phone = None;
        self.news = None;
        // he goes where he wants from now on. The home screen is never wrong, an app that he has left is
        self.last_app = None;
        self.route.fall_silent()
    }

    /// The phone with its services open.
    async fn at_work(&mut self) -> Result<&mut Phone, PhoneError> {
        let start = Clock::now();
        self.service_failure = None;
        let mut service = None;
        let mut mark = |name, port| service = Some(Step::service(start, name, port));
        let opened = match self.phone.take() {
            Some(mut phone) if phone.eyes().is_open() => {
                phone.settle_if_left().await;
                Ok(phone)
            }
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

    /// Executes one `BridgeOp` locally on the iPhone and returns the wire reply.
    pub async fn execute(&mut self, op: BridgeOp) -> BridgeReply {
        let (start, name, was_anew) = (Instant::now(), op.name(), self.phone.is_none());
        let reply = self.fulfil(op).await;
        let (took, asked) = (start.elapsed(), std::mem::take(&mut self.asked_lock));
        let development = self.development.take().map(|development| format!("; {development}")).unwrap_or_default();
        self.slow = (took > SLOW).then(|| format!("{name} took {} ms, {} of them for the lock{}{development}", took.as_millis(), asked.as_millis(), if was_anew { ", with the services opened" } else { "" }));
        reply
    }

    /// What took long, for the diary.
    pub fn take_slow(&mut self) -> Option<String> {
        self.slow.take()
    }

    async fn fulfil(&mut self, op: BridgeOp) -> BridgeReply {
        // before anything that opens the services
        if op == BridgeOp::SpareReader {
            self.way.spare_reader();
            return BridgeReply::Ok;
        }
        // before the lock is asked for, which takes longer than iOS remembers. Nobody is told what is found
        if op == BridgeOp::LookBehind {
            let running = tokio::time::timeout(TIME_TO_LOOK_BEHIND, front::running(self.route.tunnel.clone(), &self.route.services)).await;
            self.last_app = running.ok().flatten().map(|running| front::covered(&running).to_owned());
            return BridgeReply::Ok;
        }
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
        let sent_for = sent_for(&op).map(str::to_owned);
        let reply = self.carry_out(op, &last_app).await;
        if let Some(app) = came(sent_for.as_deref(), &reply) {
            self.last_app = Some(app.to_owned());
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
            BridgeOp::Picture { then } => {
                let taken = match then {
                    Some((start, end)) => {
                        // as before a finger that goes by itself
                        phone.be_there().await;
                        phone.small_picture_and_slide(start, end).await
                    }
                    None => phone.small_picture().await.map(|taken| (taken, None)),
                };
                match taken {
                    Ok(((bytes, development), moved)) => {
                        self.development = Some(development);
                        BridgeReply::Picture { image_b64: base64::engine::general_purpose::STANDARD.encode(bytes), moved: moved.map(|moved| moved.is_ok()) }
                    }
                    Err(e) => BridgeReply::Error { text: e.to_string() },
                }
            }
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

fn sent_for(op: &BridgeOp) -> Option<&str> {
    match op {
        BridgeOp::Open { bundle_id, .. } | BridgeOp::GoTo { bundle_id, .. } => Some(bundle_id),
        _ => None,
    }
}

/// What is in front after this, besides our app, if the answer tells. What was only opened counts although nobody has read it: it covers the one before.
fn came<'a>(sent_for: Option<&'a str>, reply: &'a BridgeReply) -> Option<&'a str> {
    let app = match reply {
        BridgeReply::Screen { screen, .. } | BridgeReply::Acted { screen: Some(screen), .. } => Some(screen.bundle_id.as_str()),
        BridgeReply::Ok | BridgeReply::Pid { .. } => sent_for,
        _ => None,
    };
    app.filter(|app| ![guard::OWN, ""].contains(app))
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
        BridgeOp::AxAsk { request: WireRequest { object: Some(object), .. }, turning: Some(Turning { from, wanted }) } => match phone.turn(object, &from, &wanted).await {
            Ok(value) => BridgeReply::Turned { value },
            Err(e) => map_ax_error(e),
        },
        BridgeOp::AxAsk { request, .. } => {
            let Some(request) = request.into_request() else {
                return BridgeReply::Error { text: "unknown ax parameter".into() };
            };
            match phone.eyes().ask(request).await {
                Ok(response) => BridgeReply::Ax { response },
                Err(e) => map_ax_error(e),
            }
        }
        BridgeOp::ReadOn { direction, pages, most, asks_for_code, end } => {
            let owner = if asks_for_code { "doğrulama kodu" } else { "" };
            let now = match phone.read_front(owner, &Screen::default()).await {
                Ok(now) => now,
                Err(e) => return map_ax_error(e),
            };
            match read_on(phone, owner, now, direction, pages, most, end).await {
                Ok(Pages { found, now, is_all, has_gap, left, end, is_still, untold }) => {
                    let secrets = now.items.iter().chain(&left).map(|item| item.object).filter(|object| phone.is_secret(*object)).collect();
                    BridgeReply::Read { found, screen: now, secrets, is_all, has_gap, left, end, is_still, untold }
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
        BridgeOp::TypeText { field, text } => write(phone, field, &text).await,
        BridgeOp::TypeNumbers { field, text, ids } => written(phone.write_numbers(field, &text, &ids).await),
        BridgeOp::TypeHidden { field, text: Hidden(text) } => {
            phone.hide(field, &text);
            write(phone, field, &text).await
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
        // these need the phone itself, or our app and its vault
        BridgeOp::Fill { .. } | BridgeOp::Picture { .. } | BridgeOp::IsLocked | BridgeOp::Apps | BridgeOp::LookBehind | BridgeOp::SpareReader => BridgeReply::Error { text: "not here".into() },
    }
}

async fn write<D: Device>(phone: &mut D, field: ObjectRef, text: &str) -> BridgeReply {
    let typing = match phone.prepare_typing(text).await {
        Ok(typing) => typing,
        Err(error) => return BridgeReply::Error { text: error.to_string() },
    };
    written(phone.paste(typing, field, text).await)
}

fn written(done: Result<(), PhoneError>) -> BridgeReply {
    match done {
        Ok(()) => BridgeReply::Ok,
        Err(PhoneError::NotTyped) => BridgeReply::NotTyped,
        Err(error) => BridgeReply::Error { text: error.to_string() },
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

#[cfg(test)]
mod tests {
    use idevice::rsd::{RsdHandshake, RsdService};
    use idevice::tcp::adapter::Adapter;
    use socket2::SockRef;
    use tokio::io::AsyncReadExt;
    use tokio::net::{TcpListener, TcpStream};

    use super::*;
    use crate::ax::session::SERVICE;
    use crate::way::Kind;

    #[test]
    fn what_was_only_opened_is_what_comes_back() {
        let open = |app: &str| BridgeOp::Open { bundle_id: app.into(), link: None };
        let after = |op: &BridgeOp, reply: &BridgeReply| came(sent_for(op), reply).map(str::to_owned);
        assert_eq!(after(&open("com.apple.Maps"), &BridgeReply::Pid { pid: 41 }).as_deref(), Some("com.apple.Maps"));
        assert_eq!(after(&BridgeOp::GoTo { bundle_id: "com.apple.Maps".into(), link: None }, &BridgeReply::Ok).as_deref(), Some("com.apple.Maps"));
        assert_eq!(after(&open("com.apple.Maps"), &BridgeReply::Error { text: "no".into() }), None);
        // he has left the app before for it
        assert_eq!(after(&open(HOME_SCREEN), &BridgeReply::Pid { pid: 30 }).as_deref(), Some(HOME_SCREEN));
        assert_eq!(after(&open(guard::OWN), &BridgeReply::Pid { pid: 41 }), None);
        // what is brought back is known already, and a press says nothing about apps
        assert_eq!(after(&BridgeOp::BringBack, &BridgeReply::Pid { pid: 41 }), None);
        let screen = Screen { bundle_id: "com.apple.mobilenotes".into(), ..Screen::default() };
        assert_eq!(after(&BridgeOp::IsLocked, &BridgeReply::Screen { screen, secrets: Vec::new(), is_still: true }).as_deref(), Some("com.apple.mobilenotes"));
    }

    /// The app writes this line itself, right after a press on a button (`Assistant.lookBehind`).
    #[test]
    fn the_look_of_the_app_is_understood() {
        let line = include_str!("../../ios/App/Assistant.swift").lines().find_map(|line| line.split_once("here.work(#\"")?.1.strip_suffix("\"#)")).expect("the line");
        assert_eq!(serde_json::from_str::<BridgeOp>(line).expect("an op"), BridgeOp::ReadFront { skeleton: ax::Skeleton::default(), asks_for_code: false, until: crate::watch::Until::Now });
    }

    /// The app writes this line itself, too, when a button brings it to the front (`Assistant.lookWhoIsCovered`).
    #[test]
    fn the_question_who_is_covered_is_understood() {
        let app = include_str!("../../ios/App/Assistant.swift");
        assert!(app.contains(&serde_json::to_string(&BridgeOp::LookBehind).expect("an op")));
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
        let route = Route { tunnel, services, directory: 0, kind: Kind::Anywhere, pulse: None, held: None };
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
