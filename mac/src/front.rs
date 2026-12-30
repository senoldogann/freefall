//! Which app is in front. The phone only tells that something else is. The screen reader says at once which process that is,
//! and a list of all that runs says whose process it is. That list is 80 KB, so it is asked for only when a process comes to the
//! front that nobody has seen before: every change of the app had cost it, up to 2.5 MB in a minute of the owner's mobile data
//! (2026-12-25).
//!
//! Others found (Swipt, iOS 27.3): SpringBoard always counts as in front and so do parts of iOS that nobody opens; an
//! app keeps it in the app switcher; while one app takes the place of another both have it.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use idevice::dvt::remote_server::{Channel, RemoteServerClient};
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use idevice::{IdeviceError, ReadWrite};
use plist::Value;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tracing::warn;

use crate::ax::session::Session;
use crate::ax::{self, Translator};
use crate::core::guard::OWN;
use crate::core::screen::HOME_SCREEN;

/// The service of Instruments, which opens channels to many others.
pub const HUB: &str = "com.apple.instruments.dtservicehub";
const PROCESSES: &str = "com.apple.instruments.server.services.deviceinfo";
/// An app that goes by faster was not used, and all that changes meanwhile is one question.
const SETTLING: Duration = Duration::from_millis(400);
const PATIENCE: Duration = Duration::from_secs(5);
/// The screen reader says who is in front at once, or it is stuck.
const TIME_TO_SAY_WHO: Duration = Duration::from_secs(1);
/// iOS refuses the list now and then. If it always does, it is left alone until the phone comes back.
const MOST_FAILURES: u32 = 3;
/// What iOS counts as being in front whatever else is (iOS 27.2 beta 4, 2026-12-30): the home screen, the screen reader's own, the keyboard and a tool of the developer mode.
const ALWAYS: [&str; 4] = [HOME_SCREEN, "com.apple.AccessibilityUIServer", "com.apple.InputUI", "com.apple.HangHUD"];

#[derive(Debug, thiserror::Error)]
enum FrontError {
    #[error("the phone offers no {HUB}")]
    Missing,
    #[error(transparent)]
    Service(#[from] IdeviceError),
    #[error("no answer in {} s", PATIENCE.as_secs())]
    Silent,
    #[error("the list of what runs is no list")]
    Unreadable,
}

/// The apps in front, by bundle id, and when the phone said that this had changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub at: Instant,
    pub apps: Vec<String>,
}

/// A process on the phone.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub pid: i64,
    pub is_in_front: bool,
    pub app: Option<String>,
}

/// What runs on the phone right now, over a connection of its own. `None` if iOS does not say.
pub async fn running(tunnel: AdapterHandle, services: &RsdHandshake) -> Option<Vec<Running>> {
    let found = listed(tunnel, services.clone()).await.inspect_err(|error| warn!(%error, "cannot tell what runs on the phone")).ok()?;
    Some(found.iter().filter_map(process).collect())
}

/// The app that ours has just covered. iOS goes on counting it for 0.6 to 1.2 s (`lab leaves:`), so ask at once. If there is none, or more than one, it is the home screen,
/// which is never wrong.
pub fn covered(running: &[Running]) -> &str {
    let mut others = running.iter().filter(|process| process.is_in_front).filter_map(|process| process.app.as_deref()).filter(|app| *app != OWN && !ALWAYS.contains(app));
    match (others.next(), others.next()) {
        (Some(app), None) => app,
        _ => HOME_SCREEN,
    }
}

/// Something else is in front since `at`.
struct Changed<E> {
    at: Instant,
    eyes: Arc<E>,
    /// What was opened last and its process, which nobody has to ask for.
    opened: Option<(String, i64)>,
}

pub struct Front {
    ask: mpsc::UnboundedSender<Changed<Session>>,
    shown: mpsc::UnboundedReceiver<Shown>,
    watching: AbortHandle,
}

impl Front {
    /// Nothing is opened on the phone before somebody asks.
    pub fn watch(tunnel: AdapterHandle, services: RsdHandshake) -> Self {
        let (ask, asked) = mpsc::unbounded_channel();
        let (tell, shown) = mpsc::unbounded_channel();
        let watching = tokio::spawn(watch(move || listed(tunnel.clone(), services.clone()), asked, tell)).abort_handle();
        Self { ask, shown, watching }
    }

    /// Call when something else is in front since `at`. Nobody waits for the answer; it comes from `next`.
    pub fn look(&self, at: Instant, eyes: Arc<Session>, opened: Option<(String, i64)>) {
        // whoever has given up looking says nothing more
        let _ = self.ask.send(Changed { at, eyes, opened });
    }

    pub async fn next(&mut self) -> Shown {
        match self.shown.recv().await {
            Some(shown) => shown,
            None => std::future::pending().await,
        }
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        self.watching.abort();
    }
}

/// Whose processes they are, by their numbers. iOS does not give a number to somebody else as long as anybody remembers it.
type Names = HashMap<i64, String>;

/// Answers until nobody asks any more. `list` brings all that runs.
async fn watch<E: Translator, L: Future<Output = Result<Vec<Value>, FrontError>>>(mut list: impl FnMut() -> L, mut asked: mpsc::UnboundedReceiver<Changed<E>>, tell: mpsc::UnboundedSender<Shown>) {
    let mut names = Names::new();
    let mut failures = 0;
    while let Some(mut changed) = asked.recv().await {
        tokio::time::sleep(SETTLING).await;
        while let Ok(later) = asked.try_recv() {
            changed = later;
        }
        names.extend(changed.opened.map(|(app, pid)| (pid, app)));
        let apps = match who(&*changed.eyes, &names).await {
            Some(app) => vec![app],
            None if failures >= MOST_FAILURES => continue,
            None => match list().await {
                Ok(processes) => {
                    failures = 0;
                    names = processes.iter().filter_map(|value| Some((process(value)?.pid, bundle_id(value)?))).collect();
                    in_front(&processes)
                }
                Err(error) => {
                    failures += 1;
                    warn!(%error, failures, "cannot tell which app is in front");
                    continue;
                }
            },
        };
        if tell.send(Shown { at: changed.at, apps }).is_err() {
            return;
        }
    }
}

/// The app in front, if its process is known. This asks the screen reader and not the app, which may be about to leave.
async fn who(eyes: &impl Translator, names: &Names) -> Option<String> {
    let app = tokio::time::timeout(TIME_TO_SAY_WHO, ax::front_app(eyes)).await.ok()?.ok()?;
    names.get(&app.pid).cloned()
}

async fn listed(mut tunnel: AdapterHandle, services: RsdHandshake) -> Result<Vec<Value>, FrontError> {
    let port = services.services.get(HUB).ok_or(FrontError::Missing)?.port;
    let stream: Box<dyn ReadWrite> = Box::new(patient(async { Ok(tunnel.connect(port).await?) }).await?);
    let mut hub = RemoteServerClient::new(stream);
    let mut processes = patient(hub.make_channel(PROCESSES)).await?;
    list(&mut processes).await
}

async fn list<R: ReadWrite>(processes: &mut Channel<'_, R>) -> Result<Vec<Value>, FrontError> {
    patient(processes.call_method(Some(Value::from("runningProcesses")), None, true)).await?;
    patient(processes.read_message()).await?.data.and_then(Value::into_array).ok_or(FrontError::Unreadable)
}

/// A phone that has gone does not say so, and one lost message must not end the watch for good.
async fn patient<T>(work: impl Future<Output = Result<T, IdeviceError>>) -> Result<T, FrontError> {
    Ok(tokio::time::timeout(PATIENCE, work).await.map_err(|_| FrontError::Silent)??)
}

fn in_front(processes: &[Value]) -> Vec<String> {
    processes.iter().filter(|value| process(value).is_some_and(|process| process.is_in_front)).filter_map(bundle_id).collect()
}

fn bundle_id(process: &Value) -> Option<String> {
    process.as_dictionary()?.get("bundleIdentifier")?.as_string().map(str::to_owned)
}

fn process(value: &Value) -> Option<Running> {
    let fields = value.as_dictionary()?;
    Some(Running {
        pid: fields.get("pid")?.as_signed_integer()?,
        is_in_front: fields.get("foregroundRunning").and_then(Value::as_boolean).unwrap_or(false),
        app: bundle_id(value),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

    use super::*;
    use crate::ax::{AxError, Data, Request, Response, wire};
    use plist::Dictionary;
    use tokio::io::{AsyncWriteExt, DuplexStream};

    const MAPS: &str = "com.apple.Maps";
    const MUSIC: &str = "com.spotify.client";
    const HOME: &str = "com.apple.springboard";

    fn process(bundle_id: Option<&str>, pid: i64, is_in_front: bool) -> Value {
        let mut fields = Dictionary::from_iter([("pid".to_owned(), Value::from(pid)), ("foregroundRunning".to_owned(), Value::from(is_in_front))]);
        fields.extend(bundle_id.map(|id| ("bundleIdentifier".to_owned(), Value::from(id))));
        Value::Dictionary(fields)
    }

    #[test]
    fn the_app_that_ours_has_covered_is_told_from_what_is_always_there() {
        let running = |apps: &[(Option<&str>, bool)]| (1..).zip(apps).filter_map(|(pid, (app, is_in_front))| super::process(&process(*app, pid, *is_in_front))).collect::<Vec<_>>();
        let always = [(Some(HOME), true), (Some("com.apple.AccessibilityUIServer"), true), (Some("com.apple.InputUI"), true), (Some("com.apple.HangHUD"), true), (None, true), (Some(MUSIC), false)];
        let with = |more: &[(Option<&str>, bool)]| covered(&running(&[&always[..], more].concat())).to_owned();
        assert_eq!(with(&[(Some(MAPS), true), (Some(OWN), true)]), MAPS);
        // ours is not there yet
        assert_eq!(with(&[(Some(MAPS), true)]), MAPS);
        assert_eq!(with(&[(Some(MAPS), false), (Some(OWN), true)]), HOME);
        // he was just changing from one to another
        assert_eq!(with(&[(Some(MAPS), true), (Some("com.apple.mobilenotes"), true), (Some(OWN), true)]), HOME);
    }

    /// Says which process is in front. 0: it is stuck.
    #[derive(Default)]
    struct Eyes(AtomicI64);

    impl Translator for Eyes {
        async fn ask(&self, request: Request) -> Result<Response, AxError> {
            let pid = self.0.load(Ordering::SeqCst);
            if pid == 0 {
                return std::future::pending().await;
            }
            let fields = HashMap::from([("pid".into(), Data::Int(pid.into())), ("objectID".into(), Data::Int(1)), ("isApplicationElement".into(), Data::Bool(true))]);
            Ok(Response { kind: request.kind, notification: 0, error: 0, result: Data::Object { class: "AXPTranslationObject".into(), fields } })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn all_that_runs_is_asked_for_only_when_somebody_new_is_in_front() {
        let (eyes, lists) = (Arc::new(Eyes::default()), Arc::new(AtomicUsize::new(0)));
        let (ask, asked) = mpsc::unbounded_channel();
        let (tell, mut shown) = mpsc::unbounded_channel();
        let list = {
            let (eyes, lists) = (eyes.clone(), lists.clone());
            move || {
                lists.fetch_add(1, Ordering::SeqCst);
                let front = eyes.0.load(Ordering::SeqCst);
                std::future::ready(Ok([(HOME, 30), (MAPS, 41), (MUSIC, 42)].map(|(app, pid)| process(Some(app), pid, pid == front || app == HOME)).into_iter().chain([process(None, 9, false)]).collect()))
            }
        };
        tokio::spawn(watch(list, asked, tell));
        let start = Instant::now();
        let mut comes = async |pid: i64, times: u64, opened: Option<(String, i64)>| {
            eyes.0.store(pid, Ordering::SeqCst);
            // what changes meanwhile is one question, about the last time
            for time in 1..=times {
                assert!(ask.send(Changed { at: start + Duration::from_secs(time), eyes: eyes.clone(), opened: opened.clone() }).is_ok());
            }
            let Shown { at, apps } = shown.recv().await.expect("somebody tells");
            assert_eq!(at, start + Duration::from_secs(times));
            (apps, lists.load(Ordering::SeqCst))
        };
        assert_eq!(comes(41, 3, None).await, (vec![HOME.to_owned(), MAPS.to_owned()], 1));
        assert_eq!(comes(42, 1, None).await, (vec![MUSIC.to_owned()], 1));
        assert_eq!(comes(30, 1, None).await, (vec![HOME.to_owned()], 1));
        // what was opened by us is known already, and of whoever is not the list tells
        assert_eq!(comes(77, 1, Some(("com.new".to_owned(), 77))).await, (vec!["com.new".to_owned()], 1));
        assert_eq!(comes(78, 1, None).await, (vec![HOME.to_owned()], 2));
        // a screen reader that is stuck does not hold it up for long
        assert_eq!(comes(0, 1, None).await, (vec![HOME.to_owned()], 3));
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_that_is_always_refused_is_left_alone() {
        let (ask, asked) = mpsc::unbounded_channel();
        let (tell, mut shown) = mpsc::unbounded_channel();
        let lists = Arc::new(AtomicUsize::new(0));
        let count = lists.clone();
        let watching = tokio::spawn(watch(
            move || {
                count.fetch_add(1, Ordering::SeqCst);
                std::future::ready(Err(FrontError::Missing))
            },
            asked,
            tell,
        ));
        for _ in 0..5 {
            let eyes = Arc::new(Eyes(AtomicI64::new(5)));
            assert!(ask.send(Changed { at: Instant::now(), eyes, opened: None }).is_ok());
            tokio::time::sleep(SETTLING * 2).await;
        }
        drop(ask);
        watching.await.expect("no panic");
        assert_eq!((lists.load(Ordering::SeqCst), shown.recv().await), (MOST_FAILURES as usize, None));
    }

    /// Reads the next question, answers it and tells what it was.
    async fn reply(phone: &mut DuplexStream, value: Option<Value>) -> Option<String> {
        let question = wire::read(phone).await.expect("a question");
        let answer = value.map_or_else(|| wire::acknowledge(&question), |value| wire::answer(&question, value));
        phone.write_all(&answer).await.expect("written");
        question.method()
    }

    #[tokio::test]
    async fn the_list_is_asked_for_as_xcode_does() {
        let (mac, mut phone) = tokio::io::duplex(1 << 20);
        let asking = tokio::spawn(async move {
            let mut hub = RemoteServerClient::new(mac);
            let mut processes = patient(hub.make_channel(PROCESSES)).await?;
            Ok::<_, FrontError>(in_front(&list(&mut processes).await?))
        });
        assert_eq!(reply(&mut phone, None).await.as_deref(), Some("_requestChannelWithCode:identifier:"));
        let running = [process(Some(HOME), 30, true), process(None, 9, true), process(Some(MAPS), 41, false)];
        assert_eq!(reply(&mut phone, Some(Value::Array(running.to_vec()))).await.as_deref(), Some("runningProcesses"));
        assert_eq!(asking.await.expect("no panic").expect("a list"), [HOME]);
    }
}
