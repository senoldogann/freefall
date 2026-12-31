//! The iPhone, through the developer services iOS itself offers to a paired Mac.

mod apps;
mod camera;
mod command;
mod home;
mod keys;
mod lock;
mod news;
mod reader;

use std::borrow::Cow;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use idevice::core_device::hid::{TOUCHSCREEN_STATE_CONTACT, TOUCHSCREEN_STATE_RELEASE, UniversalHidServiceClient};
use idevice::core_device::CoreDeviceServiceClient;
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use idevice::{IdeviceError, ReadWrite, RsdService};
use plist::Value;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tracing::warn;

use crate::ax::session::{Companion, Session};
use crate::ax::{self, AxError, Element, ObjectRef, Skeleton};
use crate::core::conceal::{self, Concealed, Secrets};
use crate::front::{Front, HUB};
use crate::picture;
use crate::way::{Route, Way, WayError};
use keys::{Tools, open_tools};
use reader::{Guard, end_reader, open_eyes};

pub use keys::{Keyboard, Typing, key};
pub use lock::Unlocking;
pub use news::{FRONT_CHANGED, LOCK_CHANGED, News};

pub type Stream = Box<dyn ReadWrite>;

#[derive(Debug, thiserror::Error)]
pub enum PhoneError {
    #[error("the phone's {service} does not answer: {source}")]
    Service { service: &'static str, source: IdeviceError },
    #[error(transparent)]
    Way(#[from] WayError),
    #[error("the phone offers no {0}; is Developer Mode on and Xcode's device support installed?")]
    Missing(&'static str),
    #[error("the picture of the screen: {0}")]
    Picture(#[from] picture::PictureError),
    #[error("the virtual keyboard failed: {0}")]
    Keyboard(String),
    #[error("the text did not arrive in the field")]
    NotTyped,
    #[error("something else is in front")]
    NotInFront,
    #[error("nobody can enter the phone now")]
    OutOfReach,
    #[error("the way is open, but the services over it did not come within {0:?}")]
    Slow(Duration),
    #[error(transparent)]
    Ax(#[from] AxError),
}

impl PhoneError {
    /// Whether the phone may have gone away, and did not only fail to do one thing. Over a dead tunnel every service fails in a way of its own, so
    /// whatever ends a request counts, unless it says that the phone is there.
    pub fn is_far(&self) -> bool {
        !matches!(self, Self::Missing(_) | Self::Picture(_) | Self::Keyboard(_) | Self::NotTyped | Self::NotInFront)
    }
}

fn from(service: &'static str) -> impl Fn(IdeviceError) -> PhoneError {
    move |source| match source {
        // iOS does not list it any more: the developer image has gone, as after every update
        IdeviceError::ServiceNotFound => PhoneError::Missing(service),
        source => PhoneError::Service { service, source },
    }
}

/// A place on the screen, each axis from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
}

impl Spot {
    fn panel(self) -> (u16, u16) {
        let scaled = |value: f64| (value.clamp(0.0, 1.0) * 65535.0).round() as u16;
        (scaled(self.x), scaled(self.y))
    }
}

const APPS_SERVICE: &str = "com.apple.coredevice.appservice";

type MarkService<'a> = &'a mut (dyn FnMut(Cow<'static, str>, Option<u16>) + Send);

fn mark_service(mark: MarkService<'_>, services: &RsdHandshake, name: impl Into<Cow<'static, str>>) {
    let name = name.into();
    let port = services.services.get(name.as_ref()).map(|service| service.port);
    mark(name, port);
}

async fn open_stream(tunnel: &AdapterHandle, services: &RsdHandshake, name: &'static str) -> Result<Stream, PhoneError> {
    let port = services.services.get(name).ok_or(PhoneError::Missing(name))?.port;
    Ok(Box::new(tunnel.clone().connect(port).await.map_err(|error| from(name)(error.into()))?))
}

/// An app on its way to the front.
#[derive(Debug, Clone, Copy)]
struct Coming {
    process: i64,
    /// It is read until then, whatever iOS says is in front.
    until: Instant,
}

pub struct Phone {
    route: Route,
    /// Shared with whoever looks which app is in front, for as long as that takes.
    eyes: Arc<Session>,
    /// Keeps iOS from building trees for the eyes.
    companion: Companion,
    /// Since when the companion is gone, and how many trees had come by then.
    calm: Option<(Instant, usize)>,
    /// Looks after the eyes for as long as they are in use.
    guard: Guard,
    fingers: UniversalHidServiceClient<Stream>,
    apps: CoreDeviceServiceClient<Stream>,
    /// For the next time something is typed.
    tools: Option<JoinHandle<Result<Tools, PhoneError>>>,
    /// The app that was opened last, and its process.
    opened: Option<(String, i64)>,
    /// The app that was sent for and has not come to the front yet.
    coming: Mutex<Option<Coming>>,
    /// Still attached after a search was typed, in case Return comes next.
    keyboard: Option<Keyboard>,
    /// Whether it is locked, until it says that this changed.
    lock: Option<bool>,
    /// Fields that held a password or code once.
    secrets: KnownSecrets,
    /// How many bytes the last picture of the screen had, as iOS made it.
    pictured: usize,
}

/// Where the time of a small picture went.
#[derive(Debug, Clone, Copy)]
pub struct Development {
    /// Until iOS began to send it.
    pub made: Duration,
    pub came: Duration,
    pub bytes: usize,
    pub shrunk: Duration,
}

impl std::fmt::Display for Development {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "iOS made it in {} ms, {} KB came in {} ms, made small in {} ms", self.made.as_millis(), self.bytes >> 10, self.came.as_millis(), self.shrunk.as_millis())
    }
}

/// What held a secret once is remembered for as long as the way is open, whatever becomes of the services over it.
pub type KnownSecrets = Arc<Mutex<Secrets>>;

impl Phone {
    pub async fn connect(way: &mut Way) -> Result<Self, PhoneError> {
        let route = way.open().await?;
        Self::over(route, way).await
    }

    /// Goes to work over a way that is open.
    pub async fn over(route: Route, way: &mut Way) -> Result<Self, PhoneError> {
        Self::over_tracked(route, way, KnownSecrets::default(), &mut |_, _| {}).await
    }

    pub(crate) async fn over_tracked(route: Route, way: &mut Way, secrets: KnownSecrets, mark: MarkService<'_>) -> Result<Self, PhoneError> {
        let Route { mut tunnel, mut services, .. } = route.clone();
        mark_service(mark, &services, APPS_SERVICE);
        // A connection that broke could not say goodbye, and iOS goes on building trees for whoever has not. Nobody hears of
        // them, but every question waits behind them. Without this everything works, only not as fast.
        if way.may_renew_reader()
            && let Err(error) = end_reader(&mut tunnel, &services).await
        {
            warn!(%error, "the screen reader goes on as it was left");
        }
        let (eyes, companion) = open_eyes(&mut tunnel, &services, mark).await?;
        let eyes = Arc::new(eyes);
        if companion.is_refused() {
            warn!("iOS lets only one session in, so it goes on building trees of the screen");
        }
        let guard = Guard::over(&eyes, tunnel.clone(), services.clone());
        mark_service(mark, &services, UniversalHidServiceClient::<Stream>::rsd_service_name());
        let fingers = UniversalHidServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(from("touch service"))?;
        mark_service(mark, &services, APPS_SERVICE);
        let apps = open_service(&mut tunnel, &services, APPS_SERVICE).await?;
        let tools = Some(tokio::spawn(open_tools(tunnel.clone(), services.clone())));
        Ok(Self { route, eyes, companion, calm: None, guard, fingers, apps, tools, opened: None, coming: Mutex::default(), keyboard: None, lock: None, secrets, pictured: 0 })
    }

    pub fn way(&self) -> &Route {
        &self.route
    }

    /// Whether the phone still answers. On a cable every service says so itself.
    pub fn is_there(&self) -> bool {
        self.route.pulse.as_ref().is_none_or(|pulse| pulse.is_beating())
    }

    /// Somebody who finds out which app is in front.
    pub fn front(&self) -> Front {
        Front::watch(self.route.tunnel.clone(), self.route.services.clone())
    }

    /// Has him look now, because something else is there since `at`.
    pub fn look_who_is_in_front(&self, front: &Front, at: Instant) {
        front.look(at, self.eyes.clone(), self.opened.clone());
    }

    /// Begins to read what is in front, which goes on while the phone is used for something else.
    pub fn look_ahead(&self, last: Skeleton) -> JoinHandle<Result<ax::Page, AxError>> {
        let eyes = self.eyes.clone();
        tokio::spawn(async move { ax::read_front(&*eyes, &last).await })
    }

    /// Connects to an app on the phone that listens on `port`, inside the tunnel. `None` if none does.
    pub async fn knock(&self, port: u16) -> Option<Stream> {
        let mut tunnel = self.route.tunnel.clone();
        // nobody there is an answer, too, but some phones keep silent instead
        let stream = tokio::time::timeout(Duration::from_secs(2), tunnel.connect(port)).await.ok()?.ok()?;
        Some(Box::new(stream))
    }

    /// The page without its secrets, and what was hidden in it.
    pub fn conceal(&self, elements: Vec<Element>, may_show_codes: bool) -> Concealed {
        let mut secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        conceal::conceal(elements, &mut secrets, may_show_codes)
    }

    /// The text with whole account numbers in the place of their masks, if this phone still knows them.
    pub(crate) fn whole(&self, text: &str, ids: &[u64]) -> Option<String> {
        self.secrets.lock().unwrap_or_else(std::sync::PoisonError::into_inner).whole(text, ids)
    }

    pub fn is_secret(&self, field: ObjectRef) -> bool {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner).contains(&field)
    }

    pub fn hide(&self, field: ObjectRef, text: &str) {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner).hide(field, text);
    }

    /// What the screen shows, and hands that need no finger.
    pub fn eyes(&self) -> &Session {
        &self.eyes
    }

    pub async fn touch(&mut self, spot: Spot, hold: Duration) -> Result<(), PhoneError> {
        let (x, y) = spot.panel();
        if hold <= Duration::from_millis(50) {
            return self.fingers.tap(x, y).await.map_err(from("touch service"));
        }
        // a long press is a drag that goes nowhere
        let steps = (hold.as_millis() / 25) as u32;
        self.fingers.drag(x, y, x, y, steps, 25).await.map_err(from("touch service"))
    }

    pub async fn drag(&mut self, start: Spot, end: Spot, time: Duration) -> Result<(), PhoneError> {
        let ((x1, y1), (x2, y2)) = (start.panel(), end.panel());
        let steps = (time.as_millis() / 8).max(2) as u32;
        self.fingers.drag(x1, y1, x2, y2, steps, 8).await.map_err(from("touch service"))
    }

    pub async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        slide(&mut self.fingers, start, end).await
    }

    /// The same as a small JPEG. Nothing but PNG can be asked for: iOS 27.2 refuses "jpeg" (2026-12-26).
    pub async fn small_picture(&mut self) -> Result<(Vec<u8>, Development), PhoneError> {
        let taken = develop(take_picture(&self.route, |_| ()).await?).await?;
        self.pictured = taken.1.bytes;
        Ok(taken)
    }

    /// The same, and a finger that moves the page on meanwhile (`watch::picture_ahead`).
    pub async fn small_picture_and_slide(&mut self, start: Spot, end: Spot) -> Result<((Vec<u8>, Development), Moved), PhoneError> {
        let (route, fingers) = (&self.route, &mut self.fingers);
        let shot = async |made: oneshot::Sender<usize>| develop(take_picture(route, |bytes| _ = made.send(bytes)).await?).await;
        let (taken, moved) = crate::watch::picture_ahead(self.pictured, (start, end), shot, async |start, end| slide(fingers, start, end).await).await?;
        self.pictured = taken.1.bytes;
        Ok((taken, moved))
    }

    /// A PNG of the screen.
    pub async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        Ok(take_picture(&self.route, |_| ()).await?.png().to_vec())
    }
}

/// What came of a finger that was to go while a picture came, `None` if it stayed where it was.
pub type Moved = Option<Result<(), PhoneError>>;

async fn take_picture(route: &Route, made: impl FnOnce(usize)) -> Result<camera::Picture, PhoneError> {
    let mut stream = open_stream(&route.tunnel, &route.services, HUB).await?;
    camera::take(&mut stream, made).await.map_err(from("screen capture"))
}

/// Makes it small on a thread of its own: a finger that stops for as long as this takes lets the page roll on.
async fn develop(picture: camera::Picture) -> Result<(Vec<u8>, Development), PhoneError> {
    let making = tokio::task::spawn_blocking(move || {
        let start = Instant::now();
        let small = picture::small(picture.png())?;
        Ok((small, Development { made: picture.made, came: picture.came, bytes: picture.png().len(), shrunk: start.elapsed() }))
    });
    making.await.unwrap_or_else(|error| std::panic::resume_unwind(error.into_panic()))
}

async fn slide(fingers: &mut UniversalHidServiceClient<Stream>, start: Spot, end: Spot) -> Result<(), PhoneError> {
    let points = crate::watch::movement(start, end);
    let mut sent = Ok(());
    for (spot, wait) in &points {
        let (x, y) = spot.panel();
        sent = fingers.send_touchscreen(TOUCHSCREEN_STATE_CONTACT, x, y, None).await.map_err(from("touch service"));
        if sent.is_err() {
            break;
        }
        tokio::time::sleep(*wait).await;
    }
    // the finger lifts even if a step failed, or it stays on the page
    let (x, y) = end.panel();
    let lifted = fingers.send_touchscreen(TOUCHSCREEN_STATE_RELEASE, x, y, None).await.map_err(from("touch service"));
    sent.and(lifted)
}

pub(crate) fn dictionary(entries: Vec<(&str, Value)>) -> Value {
    Value::Dictionary(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}

async fn open_service(tunnel: &mut AdapterHandle, services: &RsdHandshake, name: &'static str) -> Result<CoreDeviceServiceClient<Stream>, PhoneError> {
    CoreDeviceServiceClient::new(open_stream(tunnel, services, name).await?).await.map_err(from(name))
}


#[cfg(test)]
mod tests {
    use idevice::tcp::adapter::Adapter;

    use super::*;

    /// Only for this error the service has the image brought back.
    #[tokio::test]
    async fn a_phone_without_the_developer_image_misses_something() {
        let (ours, _theirs) = tokio::io::duplex(1 << 16);
        let place = |text: &str| text.parse().expect("an address");
        let mut tunnel = Adapter::new(Box::new(ours), place("fd00::1"), place("fd00::2")).to_async_handle();
        let mut services = RsdHandshake { services: Default::default(), protocol_version: 0, properties: Default::default(), uuid: String::new() };
        let touch = UniversalHidServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(from("touch service")).map(drop);
        let apps = open_service(&mut tunnel, &services, APPS_SERVICE).await.map(drop);
        assert!(matches!((touch, apps), (Err(PhoneError::Missing(_)), Err(PhoneError::Missing(_)))));
    }
}
