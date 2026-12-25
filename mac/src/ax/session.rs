//! A session with the iPhone's `remoteAXService`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use plist::Value;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use super::archive::{self, Data, Request, Response};
use super::wire::{self, Message};
use super::{AxError, Translator};

/// The name the phone lists the service under.
pub const SERVICE: &str = "com.apple.accessibility.axAuditDaemon.remoteAXService";
/// What Xcode 27 answers when the phone asks for the host's version.
const HOST_VERSION: i64 = 7;
/// Answers take 5 to 60 ms over a cable. An app that is just loading a page full of pictures needs seconds, and giving
/// up too early is worse than waiting: the phone's service can get stuck when a client leaves in the middle of that.
const PATIENCE: Duration = Duration::from_secs(10);
const TIME_TO_GREET: Duration = Duration::from_secs(3);

struct Waiter {
    kind: i64,
    asked: Unanswered,
    reply: oneshot::Sender<Response>,
}

type Waiters = Arc<Mutex<VecDeque<Waiter>>>;

/// A question the phone has not answered yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unanswered {
    pub since: Instant,
    /// The app it is about.
    pub pid: Option<i64>,
}

/// Tells how long a session has been waiting, to whoever watches over it.
pub struct Waiting(Waiters);

impl Waiting {
    pub fn oldest(&self) -> Option<Unanswered> {
        lock(&self.0).front().map(|waiter| waiter.asked)
    }
}

pub struct Session {
    outgoing: mpsc::UnboundedSender<Vec<u8>>,
    waiters: Waiters,
    next_id: AtomicU32,
    tasks: [JoinHandle<()>; 2],
}

impl Session {
    /// The phone answers only a host that introduces itself and says that it needs accessibility.
    pub async fn open(stream: impl AsyncRead + AsyncWrite + Send + 'static) -> Result<Self, AxError> {
        let (reader, mut writer) = tokio::io::split(stream);
        let mut reader = BufReader::with_capacity(1 << 16, Box::pin(reader));
        let abilities = [("com.apple.private.DTXBlockCompression", 0), ("com.apple.private.DTXConnection", 1)];
        writer.write_all(&wire::call(1, "_notifyOfPublishedCapabilities:", &[archive::encode_numbers(&abilities)], false)).await?;
        writer.write_all(&wire::call(2, "deviceAPIVersion", &[], true)).await?;
        writer.flush().await?;
        loop {
            let message = tokio::time::timeout(TIME_TO_GREET, wire::read(&mut reader)).await.map_err(|_| AxError::Stuck)??;
            if let Some(reply) = courtesy(&message) {
                writer.write_all(&reply).await?;
                writer.flush().await?;
            }
            if message.id == 2 && message.conversation == 1 {
                break;
            }
        }
        writer.write_all(&wire::call(3, "clientNeedsAccessibility:", &[archive::encode(Value::Boolean(true))], false)).await?;
        writer.flush().await?;

        let waiters = Waiters::default();
        let (outgoing, mut queue) = mpsc::unbounded_channel::<Vec<u8>>();
        let write = tokio::spawn(async move {
            while let Some(mut bytes) = queue.recv().await {
                // requests that are ready together travel together
                while let Ok(more) = queue.try_recv() {
                    bytes.extend_from_slice(&more);
                }
                if writer.write_all(&bytes).await.is_err() || writer.flush().await.is_err() {
                    break;
                }
            }
        });
        let read = tokio::spawn({
            let (outgoing, waiters) = (outgoing.clone(), waiters.clone());
            async move {
                while let Ok(message) = wire::read(&mut reader).await {
                    if let Some(reply) = courtesy(&message) {
                        let _ = outgoing.send(reply);
                    }
                    if let Some(response) = response(&message) {
                        deliver(&waiters, response);
                    }
                }
                // dropping the waiters tells them that nothing will come
                lock(&waiters).clear();
            }
        });
        Ok(Self { outgoing, waiters, next_id: AtomicU32::new(4), tasks: [write, read] })
    }

    pub fn waiting(&self) -> Waiting {
        Waiting(self.waiters.clone())
    }

    pub fn is_open(&self) -> bool {
        self.tasks.iter().all(|task| !task.is_finished())
    }
}

impl Drop for Session {
    /// Says goodbye. The writing task ends by itself once the goodbye is on its way.
    fn drop(&mut self) {
        let goodbye = wire::call(self.next_id.fetch_add(1, Ordering::Relaxed), "clientNeedsAccessibility:", &[archive::encode(Value::Boolean(false))], false);
        let _ = self.outgoing.send(goodbye);
        self.tasks[1].abort();
    }
}

impl Translator for Session {
    async fn ask(&self, request: Request) -> Result<Response, AxError> {
        let (reply, answer) = oneshot::channel();
        let kind = request.kind;
        if !self.is_open() {
            return Err(AxError::Closed);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let argument = archive::encode(Value::Data(archive::encode_request(&request)));
        let call = wire::call(id, "processDataFromHost:", &[argument], false);
        {
            // the order of the questions and the order of those who wait must be the same
            let mut waiters = lock(&self.waiters);
            waiters.push_back(Waiter { kind, asked: Unanswered { since: Instant::now(), pid: request.about() }, reply });
            self.outgoing.send(call).map_err(|_| AxError::Closed)?;
        }
        match tokio::time::timeout(PATIENCE, answer).await {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(_)) => Err(AxError::Closed),
            Err(_) => {
                // Without its answer the order of all later ones is in doubt, so this session is over. Whoever needs
                // one opens a new one, which takes less time than waiting did.
                self.tasks.iter().for_each(JoinHandle::abort);
                Err(AxError::Timeout(kind))
            }
        }
    }
}

fn lock(waiters: &Waiters) -> std::sync::MutexGuard<'_, VecDeque<Waiter>> {
    waiters.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every message that wants a reply gets one, or the phone stops talking.
fn courtesy(message: &Message) -> Option<Vec<u8>> {
    if !message.wants_reply {
        return None;
    }
    let asks_version = message.method().as_deref() == Some("hostAPIVersion");
    Some(if asks_version { wire::answer(message, HOST_VERSION.into()) } else { wire::acknowledge(message) })
}

fn response(message: &Message) -> Option<Response> {
    if message.method().as_deref() != Some("processDataFromRemoteDevice:") {
        return None;
    }
    let Data::Bytes(inner) = archive::decode(message.arguments.first()?).ok()? else { return None };
    archive::decode_response(&inner).ok().filter(|response| response.notification == 0)
}

/// An iPhone's answers say what kind of question they answer, but not about which element; they come in the order of
/// the questions (iOS 27.2, 2026-12-24). So the oldest question of a kind gets the answer, even if whoever asked it
/// has given up: passing the answer on to the next question would give an element the name of another one.
fn deliver(waiters: &Waiters, response: Response) {
    let mut waiters = lock(waiters);
    let position = waiters.iter().position(|waiter| waiter.kind == response.kind);
    if let Some(waiter) = position.and_then(|position| waiters.remove(position)) {
        let _ = waiter.reply.send(response);
    }
}
