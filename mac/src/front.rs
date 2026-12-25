//! Which app is in front. The phone only tells that something else is; one look at what runs there says what. It needs
//! no accessibility for that, which would slow the phone down.
//!
//! Others found (Swipt, iOS 27.3): SpringBoard always counts as in front and so do parts of iOS that nobody opens; an
//! app keeps it in the app switcher; while one app takes the place of another both have it.

use std::future::Future;
use std::time::{Duration, Instant};

use idevice::dvt::remote_server::{Channel, RemoteServerClient};
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use idevice::{IdeviceError, ReadWrite};
use plist::Value;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tracing::warn;

const HUB: &str = "com.apple.instruments.dtservicehub";
const PROCESSES: &str = "com.apple.instruments.server.services.deviceinfo";
/// An app that goes by faster was not used, and all that changes meanwhile is one question.
const SETTLING: Duration = Duration::from_millis(400);
const PATIENCE: Duration = Duration::from_secs(5);
/// iOS refuses this service now and then. If it always does, it is left alone until the phone comes back.
const MOST_FAILURES: u32 = 3;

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
    pub name: String,
    pub is_in_front: bool,
}

/// What runs on the phone right now, over a connection of its own. `None` if iOS does not say.
pub async fn running(tunnel: AdapterHandle, services: &RsdHandshake) -> Option<Vec<Running>> {
    let look = async {
        let mut hub = open(tunnel, services).await?;
        let mut processes = patient(hub.make_channel(PROCESSES)).await?;
        list(&mut processes).await
    };
    let found = look.await.inspect_err(|error| warn!(%error, "cannot tell what runs on the phone")).ok()?;
    Some(found.iter().filter_map(process).collect())
}

pub struct Front {
    ask: mpsc::UnboundedSender<Instant>,
    shown: mpsc::UnboundedReceiver<Shown>,
    watching: AbortHandle,
}

impl Front {
    /// Nothing is opened on the phone before somebody asks.
    pub fn watch(tunnel: AdapterHandle, services: RsdHandshake) -> Self {
        let (ask, asked) = mpsc::unbounded_channel();
        let (tell, shown) = mpsc::unbounded_channel();
        let watching = tokio::spawn(watch(tunnel, services, asked, tell)).abort_handle();
        Self { ask, shown, watching }
    }

    /// Call when something else is in front since `at`. Nobody waits for the answer; it comes from `next`.
    pub fn look(&self, at: Instant) {
        // whoever has given up looking says nothing more
        let _ = self.ask.send(at);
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

async fn watch(tunnel: AdapterHandle, services: RsdHandshake, mut asked: mpsc::UnboundedReceiver<Instant>, tell: mpsc::UnboundedSender<Shown>) {
    let mut failures = 0;
    while let Some(at) = asked.recv().await {
        let answered = match open(tunnel.clone(), &services).await {
            Ok(hub) => answer(hub, at, &mut asked, &tell, &mut failures).await,
            Err(error) => Err(error),
        };
        let Err(error) = answered else { return };
        failures += 1;
        warn!(%error, failures, "cannot tell which app is in front");
        if failures >= MOST_FAILURES {
            return;
        }
    }
}

async fn open(mut tunnel: AdapterHandle, services: &RsdHandshake) -> Result<RemoteServerClient<Box<dyn ReadWrite>>, FrontError> {
    let port = services.services.get(HUB).ok_or(FrontError::Missing)?.port;
    let stream = patient(async { Ok(tunnel.connect(port).await?) }).await?;
    Ok(RemoteServerClient::new(stream))
}

/// Answers over one connection for as long as it holds. Returns when nobody asks any more.
async fn answer(mut hub: RemoteServerClient<Box<dyn ReadWrite>>, first: Instant, asked: &mut mpsc::UnboundedReceiver<Instant>, tell: &mpsc::UnboundedSender<Shown>, failures: &mut u32) -> Result<(), FrontError> {
    let mut processes = patient(hub.make_channel(PROCESSES)).await?;
    let mut at = first;
    loop {
        tokio::time::sleep(SETTLING).await;
        while let Ok(later) = asked.try_recv() {
            at = later;
        }
        let apps = in_front(&list(&mut processes).await?);
        *failures = 0;
        if tell.send(Shown { at, apps }).is_err() {
            return Ok(());
        }
        match asked.recv().await {
            Some(next) => at = next,
            None => return Ok(()),
        }
    }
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
    let bundle_id = |process: &Value| process.as_dictionary()?.get("bundleIdentifier")?.as_string().map(str::to_owned);
    processes.iter().filter(|value| process(value).is_some_and(|process| process.is_in_front)).filter_map(bundle_id).collect()
}

fn process(value: &Value) -> Option<Running> {
    let fields = value.as_dictionary()?;
    Some(Running {
        pid: fields.get("pid")?.as_signed_integer()?,
        name: fields.get("name").and_then(Value::as_string).unwrap_or_default().to_owned(),
        is_in_front: fields.get("foregroundRunning").and_then(Value::as_boolean).unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::wire;
    use plist::Dictionary;
    use tokio::io::{AsyncWriteExt, DuplexStream};

    fn process(bundle_id: Option<&str>, is_in_front: Option<bool>) -> Value {
        let mut fields = Dictionary::from_iter([("pid".to_owned(), Value::from(42)), ("name".to_owned(), Value::from("x"))]);
        fields.extend(bundle_id.map(|id| ("bundleIdentifier".to_owned(), Value::from(id))));
        fields.extend(is_in_front.map(|is| ("foregroundRunning".to_owned(), Value::from(is))));
        Value::Dictionary(fields)
    }

    /// Reads the next question, answers it and tells what it was.
    async fn reply(phone: &mut DuplexStream, value: Option<Value>) -> Option<String> {
        let question = wire::read(phone).await.expect("a question");
        let answer = value.map_or_else(|| wire::acknowledge(&question), |value| wire::answer(&question, value));
        phone.write_all(&answer).await.expect("written");
        question.method()
    }

    #[tokio::test]
    async fn one_question_is_asked_for_all_that_changed_in_a_moment() {
        let (mac, mut phone) = tokio::io::duplex(1 << 20);
        let (ask, mut asked) = mpsc::unbounded_channel();
        let (tell, mut shown) = mpsc::unbounded_channel();
        let start = Instant::now();
        let watching = tokio::spawn(async move { answer(RemoteServerClient::new(mac), start, &mut asked, &tell, &mut 2).await });
        assert_eq!(reply(&mut phone, None).await.as_deref(), Some("_requestChannelWithCode:identifier:"));
        // two more changes before anybody looked
        let last = start + Duration::from_millis(300);
        ask.send(start + Duration::from_millis(100)).expect("heard");
        ask.send(last).expect("heard");
        let list = [process(Some("com.apple.springboard"), Some(true)), process(None, None), process(Some("com.spotify.client"), Some(true)), process(Some("com.apple.Maps"), Some(false))];
        assert_eq!(reply(&mut phone, Some(Value::Array(list.to_vec()))).await.as_deref(), Some("runningProcesses"));
        assert_eq!(shown.recv().await, Some(Shown { at: last, apps: vec!["com.apple.springboard".into(), "com.spotify.client".into()] }));
        // the same connection serves the next change
        ask.send(last + Duration::from_secs(9)).expect("heard");
        reply(&mut phone, Some(Value::Array(Vec::new()))).await;
        assert_eq!(shown.recv().await.map(|shown| shown.apps), Some(Vec::new()));
        // a phone that has gone is a problem and no silence
        drop(phone);
        ask.send(start).expect("heard");
        assert!(watching.await.expect("no panic").is_err());
    }
}
