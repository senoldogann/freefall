//! The iPhone, through the developer services iOS itself offers to a paired Mac.

mod command;
mod home;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::future::Future;
use std::time::{Duration, Instant};

use idevice::core_device::hid::{KeyboardUsage, MainKeyboardService, UniversalHidServiceClient};
use idevice::core_device::{AppServiceClient, CoreDeviceServiceClient, ImageFormat, ScreenCaptureServiceClient};
use idevice::installation_proxy::InstallationProxyClient;
use idevice::lockdown::LockdownClient;
use idevice::rsd::RsdHandshake;
use idevice::notification_proxy::NotificationProxyClient;
use idevice::tcp::handle::AdapterHandle;
use idevice::{IdeviceError, ReadWrite, RemoteXpcClient, RsdService};
use plist::{Dictionary, Value};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinHandle};
use tracing::{info, warn};

use crate::ax::session::{self, Companion, SERVICE, Session, Unanswered, Waiting};
use crate::ax::{self, Act, AxError, Element, ObjectRef};
use crate::clipboard::{self, Clipboard, Contents};
use crate::core::catalog::App;
use crate::core::conceal::{self, Secrets};
use crate::core::screen::HOME_SCREEN;
use crate::front::{self, Front};
use crate::remote::Control;
use crate::way::{Kind, Pulse, Route, Way, WayError};

pub type Stream = Box<dyn ReadWrite>;

#[derive(Debug, thiserror::Error)]
pub enum PhoneError {
    #[error("the phone's {service} does not answer: {source}")]
    Service { service: &'static str, source: IdeviceError },
    #[error(transparent)]
    Way(#[from] WayError),
    #[error("the phone offers no {0}; is Developer Mode on and Xcode's device support installed?")]
    Missing(&'static str),
    #[error("the virtual keyboard failed: {0}")]
    Keyboard(String),
    #[error("the text did not arrive in the field")]
    NotTyped,
    #[error(transparent)]
    Ax(#[from] AxError),
}

fn from(service: &'static str) -> impl Fn(IdeviceError) -> PhoneError {
    move |source| PhoneError::Service { service, source }
}

/// iOS shows the keypad only a while after the keyboard has gone.
const KEYPAD_ARRIVES: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlocking {
    Open,
    /// The passcode was typed and the phone stayed locked.
    Refused,
    /// The phone never asked for it, so nothing was typed.
    NoKeypad,
}

/// Until iOS has noticed a new keyboard, its keys go nowhere.
const KEYBOARD_ARRIVES: Duration = Duration::from_millis(250);
const KEY_TIME: Duration = Duration::from_millis(15);

/// Keys by their place on a keyboard.
pub mod key {
    pub const A: u16 = 0x04;
    pub const V: u16 = 0x19;
    pub const Q: u16 = 0x14;
    pub const THREE: u16 = 0x20;
    pub const RETURN: u16 = 0x28;
    pub const SPACE: u16 = 0x2c;
    pub const CONTROL: u16 = 0xe0;
    pub const SHIFT: u16 = 0xe1;
    pub const COMMAND: u16 = 0xe3;
}

/// A place on the screen, each axis from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// Whoever has to wait longer to hear which app is in front opens it.
const TIME_TO_SAY_WHICH: Duration = Duration::from_millis(200);

/// What typing needs, opened ahead of time, because that takes longer than typing.
struct Tools {
    clipboard: Clipboard,
    keys: UniversalHidServiceClient<Stream>,
}

/// A text on its way into a field: the keyboard is attached, and the clipboard holds the text instead of what the owner
/// had there. It has to end in `paste` or `take_back`.
pub struct Typing {
    clipboard: Clipboard,
    keyboard: Keyboard,
    kept: Option<Contents>,
}

impl Typing {
    /// Gives the owner's clipboard back. One that iOS did not let us read cannot come back, so our text at least does
    /// not stay there.
    pub async fn take_back(mut self) -> Result<Keyboard, PhoneError> {
        match self.kept {
            Some(contents) => self.clipboard.restore(contents).await,
            None => self.clipboard.write_text("").await,
        }
        .map_err(from("clipboard"))?;
        Ok(self.keyboard)
    }
}

const APPS_SERVICE: &str = "com.apple.coredevice.appservice";
const KEYS_SERVICE: &str = "com.apple.coredevice.hid.universalhidservice";

async fn open_stream(tunnel: &AdapterHandle, services: &RsdHandshake, name: &'static str) -> Result<Stream, PhoneError> {
    let port = services.services.get(name).ok_or(PhoneError::Missing(name))?.port;
    Ok(Box::new(tunnel.clone().connect(port).await.map_err(|error| from(name)(error.into()))?))
}

async fn open_clipboard(tunnel: &AdapterHandle, services: &RsdHandshake) -> Result<Clipboard, PhoneError> {
    Clipboard::open(open_stream(tunnel, services, clipboard::SERVICE).await?).await.map_err(from("clipboard"))
}

async fn open_tools(tunnel: AdapterHandle, services: RsdHandshake) -> Result<Tools, PhoneError> {
    let keys = async {
        let mut service = RemoteXpcClient::new(open_stream(&tunnel, &services, KEYS_SERVICE).await?).await.map_err(from("keyboard"))?;
        service.do_handshake().await.map_err(from("keyboard"))?;
        Ok(UniversalHidServiceClient::new(service))
    };
    let (clipboard, keys) = tokio::try_join!(open_clipboard(&tunnel, &services), keys)?;
    Ok(Tools { clipboard, keys })
}

/// The clipboard is read and filled while iOS gets used to the new keyboard.
async fn take_up(tools: Tools, text: &str) -> Result<Typing, PhoneError> {
    let Tools { mut clipboard, keys } = tools;
    let fill = async {
        let kept = clipboard.read().await;
        (clipboard.write_text(text).await.map_err(from("clipboard")), kept)
    };
    let ((filled, kept), keyboard) = tokio::join!(fill, plug_in(keys));
    match (filled, keyboard) {
        (Ok(()), Ok(keyboard)) => Ok(Typing { clipboard, keyboard, kept }),
        (filled, keyboard) => {
            // the owner's clipboard goes back whatever happened
            if let Some(contents) = kept {
                clipboard.restore(contents).await.map_err(from("clipboard"))?;
            }
            Err(filled.err().or(keyboard.err()).unwrap_or(PhoneError::NotTyped))
        }
    }
}

/// A keyboard that exists only as long as this value, because iOS hides its own while another one is attached.
pub struct Keyboard {
    service: UniversalHidServiceClient<Stream>,
    board: MainKeyboardService,
}

async fn plug_in(mut service: UniversalHidServiceClient<Stream>) -> Result<Keyboard, PhoneError> {
    let board = service.create_main_keyboard().await.map_err(|error| PhoneError::Keyboard(error.to_string()))?;
    tokio::time::sleep(KEYBOARD_ARRIVES).await;
    Ok(Keyboard { service, board })
}

impl Keyboard {
    async fn press(&mut self, combinations: &[&[u16]]) -> Result<(), PhoneError> {
        let broken = |error: &dyn std::fmt::Display| PhoneError::Keyboard(error.to_string());
        for combination in combinations {
            let keys = combination.iter().map(|key| KeyboardUsage::new(*key)).collect::<Result<Vec<_>, _>>().map_err(|error| broken(&error))?;
            // down one after another and up in reverse, as fingers do: Command counts only if it was there first
            for held in (1..=keys.len()).chain((0..keys.len()).rev()) {
                self.service.set_main_keyboard_usages(&mut self.board, keys[..held].iter().copied()).await.map_err(|error| broken(&error))?;
                tokio::time::sleep(KEY_TIME).await;
            }
        }
        Ok(())
    }
}

/// The notification for every locking and unlocking.
pub const LOCK_CHANGED: &str = "com.apple.springboard.lockstate";
/// The one for every change of what is in front, once that app has arrived, also to and from the home screen and after
/// unlocking, but not for locking.
pub const FRONT_CHANGED: &str = "com.apple.mobile.SubstantialTransition";

/// What the phone tells without being asked, by the names iOS and apps give it.
pub struct News {
    names: mpsc::UnboundedReceiver<(String, Instant)>,
    listening: AbortHandle,
}

impl News {
    async fn subscribe(mut service: NotificationProxyClient, names: &[&str]) -> Result<Self, PhoneError> {
        service.observe_notifications(names).await.map_err(from("notifications"))?;
        let (tell, names) = mpsc::unbounded_channel();
        let listening = tokio::spawn(async move {
            while let Ok(name) = service.receive_notification().await {
                if tell.send((name, Instant::now())).is_err() {
                    break;
                }
            }
        });
        Ok(Self { names, listening: listening.abort_handle() })
    }

    /// What was told and when, which may be a while ago. `None` once the phone has gone.
    pub async fn next(&mut self) -> Option<(String, Instant)> {
        self.names.recv().await
    }
}

impl Drop for News {
    fn drop(&mut self) {
        self.listening.abort();
    }
}

pub struct Phone {
    kind: Kind,
    pulse: Option<Pulse>,
    _control: Option<Control>,
    tunnel: AdapterHandle,
    services: RsdHandshake,
    /// Shared with whoever looks which app is in front, for as long as that takes.
    eyes: Arc<Session>,
    /// Keeps iOS from building trees for the eyes.
    companion: Companion,
    /// Since when the companion is gone, and how many trees had come by then.
    calm: Option<(Instant, usize)>,
    /// How often trees came all the same.
    /// Looks after the eyes for as long as they are in use.
    guard: Guard,
    fingers: UniversalHidServiceClient<Stream>,
    apps: CoreDeviceServiceClient<Stream>,
    /// For the next time something is typed.
    tools: Option<JoinHandle<Result<Tools, PhoneError>>>,
    /// The app that was opened last, and its process.
    opened: Option<(String, i64)>,
    /// Still attached after a search was typed, in case Return comes next.
    keyboard: Option<Keyboard>,
    /// Whether it is locked, until it says that this changed.
    lock: Option<bool>,
    /// Fields that held a password or code once.
    secrets: Mutex<Secrets>,
}

impl Phone {
    pub async fn connect(way: &mut Way) -> Result<Self, PhoneError> {
        let Route { mut tunnel, mut services, kind, pulse, control } = way.open().await?;
        // A connection that broke could not say goodbye, and iOS goes on building trees for whoever has not. Nobody hears of
        // them, but every question waits behind them. Without this everything works, only not as fast.
        if way.may_renew_reader()
            && let Err(error) = end_reader(&mut tunnel, &services).await
        {
            warn!(%error, "the screen reader goes on as it was left");
        }
        let (eyes, companion) = open_eyes(&mut tunnel, &mut services).await?;
        let eyes = Arc::new(eyes);
        if companion.is_refused() {
            warn!("iOS lets only one session in, so it goes on building trees of the screen");
        }
        let guard = Guard::over(&eyes, tunnel.clone(), services.clone());
        let fingers = UniversalHidServiceClient::connect_rsd(&mut tunnel, &mut services).await.map_err(from("touch service"))?;
        let apps = open_service(&mut tunnel, &services, APPS_SERVICE).await?;
        let tools = Some(tokio::spawn(open_tools(tunnel.clone(), services.clone())));
        Ok(Self { kind, pulse, _control: control, tunnel, services, eyes, companion, calm: None, guard, fingers, apps, tools, opened: None, keyboard: None, lock: None, secrets: Mutex::default() })
    }

    pub fn way(&self) -> Kind {
        self.kind
    }

    /// Whether the phone still answers. On a cable every service says so itself.
    pub fn is_there(&self) -> bool {
        self.pulse.as_ref().is_none_or(Pulse::is_beating)
    }

    /// Has the phone tell whenever one of these notifications is posted on it.
    pub async fn tell_about(&mut self, names: &[&str]) -> Result<News, PhoneError> {
        let service = NotificationProxyClient::connect_rsd(&mut self.tunnel, &mut self.services).await.map_err(from("notifications"))?;
        News::subscribe(service, names).await
    }

    /// Somebody who finds out which app is in front.
    pub fn front(&self) -> Front {
        Front::watch(self.tunnel.clone(), self.services.clone())
    }

    /// Has him look now, because something else is there since `at`.
    pub fn look_who_is_in_front(&self, front: &Front, at: Instant) {
        front.look(at, self.eyes.clone(), self.opened.clone());
    }

    /// After something else read the screen, which ends our reading.
    pub async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        let (eyes, companion) = open_eyes(&mut self.tunnel, &mut self.services).await?;
        (self.eyes, self.companion) = (Arc::new(eyes), companion);
        self.calm = None;
        self.guard = Guard::over(&self.eyes, self.tunnel.clone(), self.services.clone());
        info!("the screen reader is a new one");
        Ok(())
    }

    /// Returns when one of the two sessions has left, once for every pair, and the eyes may be others then. Until that has
    /// happened, some four seconds after connecting, iOS still builds trees, and a question may get stuck behind one.
    pub async fn settle(&mut self) {
        if let Some(successor) = self.companion.successor().await {
            self.eyes = Arc::new(successor);
            self.guard = Guard::over(&self.eyes, self.tunnel.clone(), self.services.clone());
        }
    }

    /// Call now and then while nobody waits for anything, because the eyes may be exchanged for others. If iOS builds trees of
    /// the screen all the same, a new pair of sessions ends that.
    pub async fn quieten(&mut self, way: &mut Way) -> Result<(), PhoneError> {
        if self.companion.is_here() || self.companion.is_refused() {
            return Ok(());
        }
        let trees = self.eyes.trees();
        let (since, expected) = *self.calm.get_or_insert((Instant::now(), trees));
        // what was being built when the companion left still comes
        if since.elapsed() < LAST_TREES {
            self.calm = Some((since, trees));
            return Ok(());
        }
        if trees == expected || !way.may_quieten() {
            return Ok(());
        }
        warn!("iOS builds trees of the screen that nobody asked for");
        end_reader(&mut self.tunnel, &self.services).await?;
        self.reopen_eyes().await
    }

    /// Connects to an app on the phone that listens on `port`, inside the tunnel. `None` if none does.
    pub async fn knock(&self, port: u16) -> Option<Stream> {
        let mut tunnel = self.tunnel.clone();
        // nobody there is an answer, too, but some phones keep silent instead
        let stream = tokio::time::timeout(Duration::from_secs(2), tunnel.connect(port)).await.ok()?.ok()?;
        Some(Box::new(stream))
    }

    /// The page without its secrets, and whether it has any.
    pub fn conceal(&self, elements: Vec<Element>, may_show_codes: bool) -> (Vec<Element>, bool) {
        let mut secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        let elements = conceal::conceal(elements, &mut secrets, may_show_codes);
        let has_secret = elements.iter().any(|element| secrets.contains(&element.object));
        (elements, has_secret)
    }

    pub fn is_secret(&self, field: ObjectRef) -> bool {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner).contains(&field)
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

    /// Attaches a keyboard and puts `text` on the clipboard. It can go on while the field is being focused, which takes as
    /// long.
    pub fn prepare_typing(&mut self, text: &str) -> impl Future<Output = Result<Typing, PhoneError>> + use<> {
        let (ready, tunnel, services, text) = (self.tools.take(), self.tunnel.clone(), self.services.clone(), text.to_owned());
        self.keyboard = None;
        async move {
            if let Some(ready) = ready
                && let Ok(Ok(tools)) = ready.await
                && let Ok(typing) = take_up(tools, &text).await
            {
                return Ok(typing);
            }
            // connections that waited for hours may have died in the meantime
            take_up(open_tools(tunnel, services).await?, &text).await
        }
    }

    /// Replaces the text of the focused `field` with `text`, in any language, by pasting it. The keyboard stays until
    /// `let_go`.
    pub async fn paste(&mut self, mut typing: Typing, field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        let typed = self.paste_with(&mut typing.keyboard, field, text).await;
        self.keyboard = Some(typing.take_back().await?);
        self.tools = Some(tokio::spawn(open_tools(self.tunnel.clone(), self.services.clone())));
        typed
    }

    async fn paste_with(&self, keyboard: &mut Keyboard, field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        let before = ax::look_at(self.eyes(), field).await?.value;
        keyboard.press(&[&[key::COMMAND, key::A], &[key::COMMAND, key::V]]).await?;
        // the owner's own clipboard must not come back before the paste went through, or it would be pasted instead
        if self.wait_for_text(field, &before, text).await? { Ok(()) } else { Err(PhoneError::NotTyped) }
    }

    /// Takes the keyboard away, so that iOS shows its own again, whose Return key says what it does.
    pub fn let_go(&mut self) {
        self.keyboard = None;
    }

    pub async fn press_return(&mut self) -> Result<(), PhoneError> {
        match &mut self.keyboard {
            Some(keyboard) => keyboard.press(&[&[key::RETURN]]).await,
            None => self.press_keys(&[&[key::RETURN]]).await,
        }
    }

    async fn wait_for_text(&self, field: ObjectRef, before: &str, text: &str) -> Result<bool, PhoneError> {
        for _ in 0..40 {
            let now = ax::look_at(self.eyes(), field).await?.value;
            // a password field only shows dots, and an unchanged text needs no change
            if now != before || now == text {
                return Ok(true);
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        Ok(false)
    }

    /// Presses key combinations, for example Return.
    pub async fn press_keys(&mut self, combinations: &[&[u16]]) -> Result<(), PhoneError> {
        let service = UniversalHidServiceClient::connect_rsd(&mut self.tunnel, &mut self.services).await.map_err(from("keyboard"))?;
        plug_in(service).await?.press(combinations).await
    }

    /// Brings an app to the front, at a link inside it if one is given. Returns its process.
    pub async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        // while apps change places questions get stuck behind a tree, and nobody else sorts the sessions out during a job
        if self.companion.has_left() {
            self.settle().await;
        }
        if link.is_none()
            && let Some(process) = self.is_open(bundle_id).await
        {
            return Ok(process);
        }
        let mut options = vec![
            ("arguments", Value::Array(Vec::new())),
            ("environmentVariables", dictionary(Vec::new())),
            ("standardIOUsesPseudoterminals", true.into()),
            ("startStopped", false.into()),
            ("terminateExisting", false.into()),
            ("user", dictionary(vec![("active", true.into())])),
            ("platformSpecificOptions", Value::Data(NO_OPTIONS.to_vec())),
        ];
        options.extend(link.map(|link| ("payloadURL", dictionary(vec![("relative", link.into())]))));
        let name = dictionary(vec![("bundleIdentifier", dictionary(vec![("_0", bundle_id.into())]))]);
        let request = [("applicationSpecifier", name), ("options", dictionary(options)), ("standardIOIdentifiers", dictionary(Vec::new()))];
        let request = request.into_iter().map(|(key, value)| (key.to_owned(), value)).collect();
        let answer = self.apps.invoke_with_plist("com.apple.coredevice.feature.launchapplication", request).await.map_err(from("app service"))?;
        let process = answer.as_dictionary().and_then(|answer| answer.get("processToken")).and_then(|token| token.as_dictionary());
        let pid = process.and_then(|token| token.get("processIdentifier")).and_then(|pid| pid.as_signed_integer());
        let process = pid.ok_or_else(|| from("app service")(IdeviceError::UnexpectedResponse("no process in the launch answer".into())))?;
        self.opened = Some((bundle_id.to_owned(), process));
        Ok(process)
    }

    /// The process of an app that was opened last and is still in front. An app opens while its name is still being said, and
    /// iOS takes 0.6 s once more to bring to the front what is there already; the screen reader says in 0.03 s that it is.
    /// The home screen has more than one page to come back from, so it is always asked for.
    async fn is_open(&self, bundle_id: &str) -> Option<i64> {
        let (_, process) = self.opened.as_ref().filter(|(opened, _)| opened == bundle_id && opened != HOME_SCREEN)?;
        let in_front = tokio::time::timeout(TIME_TO_SAY_WHICH, ax::front_app(self.eyes())).await;
        in_front.is_ok_and(|app| app.is_ok_and(|app| app.pid == *process)).then_some(*process)
    }

    /// Whether iOS wants the passcode before it lets anyone in.
    pub async fn ask_whether_locked(&mut self) -> Result<bool, PhoneError> {
        let mut settings = LockdownClient::connect_rsd(&mut self.tunnel, &mut self.services).await.map_err(from("lock state"))?;
        let state = settings.get_value(Some("PasswordProtected"), None).await.map_err(from("lock state"))?;
        let is_locked = state.as_boolean().unwrap_or(true);
        self.lock = Some(is_locked);
        Ok(is_locked)
    }

    /// The same without asking again, as long as the phone has not said that it changed. For somebody who is waiting.
    pub async fn is_locked(&mut self) -> Result<bool, PhoneError> {
        match self.lock {
            Some(is_locked) => Ok(is_locked),
            None => self.ask_whether_locked().await,
        }
    }

    /// Call when the phone tells `LOCK_CHANGED`.
    pub fn forget_lock(&mut self) {
        self.lock = None;
    }

    /// Wakes the phone and types the passcode, once: a wrong one must not lock the owner out.
    pub async fn unlock(&mut self, passcode: &str) -> Result<Unlocking, PhoneError> {
        if !self.ask_whether_locked().await? {
            return Ok(Unlocking::Open);
        }
        // one key wakes the phone, the next one asks for the passcode
        self.press_keys(&[&[key::SPACE]]).await?;
        tokio::time::sleep(Duration::from_millis(600)).await;
        self.press_keys(&[&[key::SPACE]]).await?;
        let Some(keys) = self.wait_for_keypad(passcode).await? else {
            // Face ID may have been faster
            return Ok(if self.ask_whether_locked().await? { Unlocking::NoKeypad } else { Unlocking::Open });
        };
        for key in keys {
            ax::act(self.eyes(), key, Act::Press).await?;
        }
        for _ in 0..12 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if !self.ask_whether_locked().await? {
                return Ok(Unlocking::Open);
            }
        }
        Ok(Unlocking::Refused)
    }

    /// The keys to press for `passcode`, once the keypad is on the screen.
    async fn wait_for_keypad(&self, passcode: &str) -> Result<Option<Vec<ObjectRef>>, PhoneError> {
        let start = std::time::Instant::now();
        while start.elapsed() < KEYPAD_ARRIVES {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let Ok(root) = ax::front_app(self.eyes()).await else { continue };
            let Ok(elements) = ax::walk(self.eyes(), root).await else { continue };
            let key = |digit: char| elements.iter().find(|element| element.label == digit.to_string() && element.children.is_empty()).map(|element| element.object);
            // The field says "0 / 6 değer girildi". Digits somebody left there would make a wrong passcode of the right one.
            let is_empty = !elements.iter().any(|element| element.value.starts_with(|first: char| ('1'..='9').contains(&first)));
            // all ten have to be there, or it is something else with numbers on it
            if is_empty && ('0'..='9').all(|digit| key(digit).is_some()) {
                return Ok(passcode.chars().map(key).collect());
            }
        }
        Ok(None)
    }

    /// Puts the phone to sleep.
    pub async fn lock(&mut self) -> Result<(), PhoneError> {
        self.lock = None;
        self.press_keys(&[&[key::COMMAND, key::CONTROL, key::Q]]).await
    }

    pub async fn apps(&mut self) -> Result<Vec<App>, PhoneError> {
        let mut service = AppServiceClient::connect_rsd(&mut self.tunnel, &mut self.services).await.map_err(from("app service"))?;
        let apps = service.list_apps(false, true, false, false, true).await.map_err(from("app service"))?;
        let mut schemes = self.schemes().await.map_err(from("list of links"))?;
        let app = |bundle_id: String, name| App { schemes: schemes.remove(&bundle_id).unwrap_or_default(), bundle_id, name };
        Ok(apps.into_iter().filter(|app| !app.is_hidden).map({
            let mut app = app;
            move |found| app(found.bundle_identifier, found.name)
        }).collect())
    }

    /// How the links begin that each app takes as its own, by bundle id.
    async fn schemes(&mut self) -> Result<HashMap<String, Vec<String>>, IdeviceError> {
        let own = |app: &Value| -> Vec<String> {
            let types = app.as_dictionary().and_then(|app| app.get("CFBundleURLTypes")).and_then(Value::as_array);
            let lists = types.into_iter().flatten().filter_map(|kind| kind.as_dictionary()?.get("CFBundleURLSchemes")?.as_array());
            lists.flatten().filter_map(|scheme| scheme.as_string().map(str::to_owned)).collect()
        };
        Ok(self.look_up(&["CFBundleIdentifier", "CFBundleURLTypes"]).await?.iter().map(|(bundle_id, app)| (bundle_id.clone(), own(app))).collect())
    }

    /// What iOS knows about every app that is installed, also about those whose program it has put away for now. Asked for
    /// everything, it sends megabytes.
    async fn look_up(&mut self, attributes: &[&str]) -> Result<Dictionary, IdeviceError> {
        let mut service = InstallationProxyClient::connect_rsd(&mut self.tunnel, &mut self.services).await?;
        let attributes = attributes.iter().map(|name| Value::from(*name)).collect();
        let options = dictionary(vec![("ApplicationType", "Any".into()), ("ShowPlaceholders", true.into()), ("ReturnAttributes", Value::Array(attributes))]);
        let mut request = Vec::new();
        dictionary(vec![("Command", "Lookup".into()), ("ClientOptions", options)]).to_writer_xml(&mut request)?;
        let length = u32::try_from(request.len()).unwrap_or_default().to_be_bytes();
        service.idevice.send_raw(&[&length[..], &request].concat()).await?;
        let length = service.idevice.read_raw(4).await?;
        let length = <[u8; 4]>::try_from(length).map(u32::from_be_bytes).unwrap_or_default();
        let answer: Value = plist::from_bytes(&service.idevice.read_raw(length as usize).await?)?;
        let apps = answer.into_dictionary().and_then(|mut answer| answer.remove("LookupResult")).and_then(Value::into_dictionary);
        apps.ok_or_else(|| IdeviceError::UnexpectedResponse("no list of apps in the answer".into()))
    }

    /// A PNG of the screen.
    pub async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        let mut camera = ScreenCaptureServiceClient::connect_rsd(&mut self.tunnel, &mut self.services).await.map_err(from("screen capture"))?;
        camera.take_screenshot(None, ImageFormat::Png).await.map_err(from("screen capture"))
    }
}

fn dictionary(entries: Vec<(&str, Value)>) -> Value {
    Value::Dictionary(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}

/// An empty property list, for launches without special options.
const NO_OPTIONS: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict/></plist>";

const LAST_TREES: Duration = Duration::from_secs(3);

/// iOS's screen reading service can get stuck for good. It exists only for clients like this one, and iOS starts a new
/// one as soon as somebody asks for it, so a stuck one is ended.
const READER: &str = "/AccessibilityAudit.framework/Support/axauditd";
const KILL: u32 = 9;

/// A question may wait this long, and four times as long as an answer usually takes, before somebody looks whether the app it
/// is about is still in front.
const DOUBT: Duration = Duration::from_millis(400);
/// Which app is in front iOS knows at once or never. Ten times as long as usual on top of that, for a slow network.
const LONGEST_ANSWER: Duration = Duration::from_secs(2);
/// An app in front may be busy with a page. Answers that came at all came within three seconds, nearly all of them within 0.3.
const LONGEST_ANSWER_OF_AN_APP: Duration = Duration::from_secs(4);
/// iOS starts the next screen reader only so long after it started the last one, however early that one was ended.
const BETWEEN_STARTS: Duration = Duration::from_secs(10);

/// iOS puts an app to sleep in the middle of an answer as soon as another one has taken its place, for example because the
/// owner speaks up while something is being done. That answer never comes, and until then the screen reader answers nobody:
/// 17 s went by like that (2026-12-25). A new reader takes 0.2 s.
struct Guard(AbortHandle);

/// What is to be done about the question that waits the longest.
#[derive(Debug, PartialEq)]
enum Doubt {
    None,
    /// If this app is not in front any more, nobody will answer.
    Look(i64),
    End,
}

/// `reader` is how long the screen reader has been there. Whoever ends a young one has to wait for the next all the same, and
/// meanwhile the answer may still come.
fn doubt(waited: Duration, about: Option<i64>, usual: Duration, reader: Duration) -> Doubt {
    if waited < DOUBT + usual * 4 || reader < BETWEEN_STARTS {
        return Doubt::None;
    }
    let longest = usual * 10 + if about.is_some() { LONGEST_ANSWER_OF_AN_APP } else { LONGEST_ANSWER };
    if waited > longest { Doubt::End } else { about.map_or(Doubt::None, Doubt::Look) }
}

impl Guard {
    fn over(eyes: &Session, tunnel: AdapterHandle, services: RsdHandshake) -> Self {
        Self(tokio::spawn(watch_over(eyes.waiting(), tunnel, services)).abort_handle())
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn watch_over(waiting: Waiting, mut tunnel: AdapterHandle, services: RsdHandshake) {
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let Some(question) = waiting.oldest() else { continue };
        let Unanswered { since, pid } = question;
        let is_lost = match doubt(since.elapsed(), pid, waiting.usual(), waiting.greeted().elapsed()) {
            Doubt::None => false,
            Doubt::End => true,
            // iOS refuses to say what runs now and then, and must not hold this up
            Doubt::Look(pid) => match tokio::time::timeout(Duration::from_secs(1), front::running(tunnel.clone(), &services)).await {
                Ok(Some(running)) => !running.iter().any(|process| process.pid == pid && process.is_in_front),
                _ => false,
            },
        };
        if !is_lost || waiting.oldest() != Some(question) {
            continue;
        }
        let ended = end_reader(&mut tunnel, &services).await;
        info!(ms = since.elapsed().as_secs_f64() * 1000.0, has_worked = ended.is_ok(), about = ?pid, "nobody answered any more, so the screen reader was ended");
        return;
    }
}

async fn end_reader(tunnel: &mut AdapterHandle, services: &RsdHandshake) -> Result<(), PhoneError> {
    let port = services.services.get(APPS_SERVICE).ok_or(PhoneError::Missing(APPS_SERVICE))?.port;
    let stream = tunnel.connect(port).await.map_err(|error| from("app service")(error.into()))?;
    let mut service = AppServiceClient::new(Box::new(stream) as Stream).await.map_err(from("app service"))?;
    let running = service.list_processes().await.map_err(from("app service"))?;
    for process in running.iter().filter(|process| process.executable_url.as_ref().is_some_and(|path| path.relative.ends_with(READER))) {
        service.send_signal(process.pid, KILL).await.map_err(from("app service"))?;
    }
    Ok(())
}

async fn open_eyes(tunnel: &mut AdapterHandle, services: &mut RsdHandshake) -> Result<(Session, Companion), PhoneError> {
    // it also keeps silent while the app in front is busy, as one that is just starting; ending it then only makes things
    // worse (github.com/Derrors/iphone-control/issues/416)
    let first = greet_eyes(tunnel, services).await;
    let second = if let Err(PhoneError::Ax(AxError::Stuck)) = first { greet_eyes(tunnel, services).await } else { first };
    match second {
        Err(PhoneError::Ax(AxError::Stuck)) => {
            end_reader(tunnel, services).await?;
            tokio::time::sleep(Duration::from_millis(600)).await;
            greet_eyes(tunnel, services).await
        }
        other => other,
    }
}

async fn greet_eyes(tunnel: &mut AdapterHandle, services: &RsdHandshake) -> Result<(Session, Companion), PhoneError> {
    let port = services.services.get(SERVICE).ok_or(PhoneError::Missing(SERVICE))?.port;
    let greet = async || {
        let stream = tunnel.clone().connect(port).await.map_err(|error| from(SERVICE)(error.into()))?;
        Ok::<Session, PhoneError>(Session::open(stream).await?)
    };
    session::pair(greet).await
}

async fn open_service(tunnel: &mut AdapterHandle, services: &RsdHandshake, name: &'static str) -> Result<CoreDeviceServiceClient<Stream>, PhoneError> {
    let port = services.services.get(name).ok_or(PhoneError::Missing(name))?.port;
    let stream = tunnel.connect(port).await.map_err(|error| from(name)(error.into()))?;
    CoreDeviceServiceClient::new(Box::new(stream) as Stream).await.map_err(from(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_waits_for_ever_and_no_young_reader_is_ended() {
        let after = |waited: u64, about: Option<i64>, usual: u64, reader: u64| doubt(Duration::from_millis(waited), about, Duration::from_millis(usual), Duration::from_secs(reader));
        // an app that has gone to sleep will not answer; one in front gets its time
        assert_eq!((after(300, Some(7), 0, 60), after(600, Some(7), 0, 60), after(4_100, Some(7), 0, 60)), (Doubt::None, Doubt::Look(7), Doubt::End));
        assert_eq!((after(1_900, None, 0, 60), after(2_100, None, 0, 60)), (Doubt::None, Doubt::End));
        // over a slow network everything takes longer
        assert_eq!((after(1_900, Some(7), 400, 60), after(5_900, None, 400, 60), after(6_100, None, 400, 60)), (Doubt::None, Doubt::None, Doubt::End));
        // the next reader comes ten seconds after this one began, however early it is ended
        assert_eq!((after(8_000, None, 0, 9), after(8_000, None, 0, 10)), (Doubt::None, Doubt::End));
    }
}
