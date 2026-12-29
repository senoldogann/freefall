//! A session with the iPhone's `remoteAXService`.

use std::collections::VecDeque;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures_util::future::{Either, select};
use plist::Value;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, ReadHalf, WriteHalf};
use tokio::sync::{mpsc, oneshot, watch};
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
/// What a message is about that carries a tree of the whole screen, which iOS builds and sends without being asked.
const TREE: i64 = 11;

struct Waiter {
    kind: i64,
    asked: Unanswered,
    reply: oneshot::Sender<Response>,
}

/// Those who wait for an answer, and how long an answer takes at the moment.
#[derive(Default)]
struct Line {
    waiters: VecDeque<Waiter>,
    usual: Duration,
}

impl Line {
    fn learn(&mut self, took: Duration) {
        self.usual = if self.usual.is_zero() { took } else { (self.usual * 7 + took) / 8 };
    }
}

type Waiters = Arc<Mutex<Line>>;

/// A question the phone has not answered yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unanswered {
    pub since: Instant,
    /// The app it is about.
    pub pid: Option<i64>,
}

/// Tells how long a session has been waiting, to whoever watches over it.
pub struct Waiting {
    waiters: Waiters,
    greeted: Instant,
}

impl Waiting {
    pub fn oldest(&self) -> Option<Unanswered> {
        lock(&self.waiters).waiters.front().map(|waiter| waiter.asked)
    }

    /// How long an answer takes at the moment. Over a slow network that is a multiple of what it is at home.
    pub fn usual(&self) -> Duration {
        lock(&self.waiters).usual
    }

    /// Since when the screen reader is there for this session. It may be older.
    pub fn greeted(&self) -> Instant {
        self.greeted
    }
}

pub struct Session {
    greeted: Instant,
    outgoing: mpsc::UnboundedSender<Vec<u8>>,
    waiters: Waiters,
    /// How many trees of the whole screen came without being asked for.
    trees: watch::Receiver<usize>,
    /// An answer never came, so whatever comes now cannot be told apart any more.
    is_given_up: AtomicBool,
    next_id: AtomicU32,
    tasks: [JoinHandle<()>; 2],
}

/// The phone's end of a connection, once it has said that it is there.
pub(super) type Reader<S> = BufReader<Pin<Box<ReadHalf<S>>>>;

/// Introduces this host to one of the services of `axauditd`.
pub(super) async fn greet<S: AsyncRead + AsyncWrite + Send + 'static>(stream: S) -> Result<(Reader<S>, WriteHalf<S>), AxError> {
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
            return Ok((reader, writer));
        }
    }
}

/// Sends whatever is put into the queue, until nobody can put anything into it any more.
pub(super) fn send_through(mut writer: impl AsyncWrite + Send + Unpin + 'static) -> (mpsc::UnboundedSender<Vec<u8>>, JoinHandle<()>) {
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
    (outgoing, write)
}

impl Session {
    /// The phone answers only a host that introduces itself and then says that it needs accessibility.
    pub async fn open(stream: impl AsyncRead + AsyncWrite + Send + 'static) -> Result<Self, AxError> {
        let (mut reader, writer) = greet(stream).await?;
        let waiters = Waiters::default();
        let (count, trees) = watch::channel(0);
        let (outgoing, write) = send_through(writer);
        let read = tokio::spawn({
            let (outgoing, waiters) = (outgoing.clone(), waiters.clone());
            async move {
                while let Ok(message) = wire::read(&mut reader).await {
                    if let Some(reply) = courtesy(&message) {
                        let _ = outgoing.send(reply);
                    }
                    match response(&message) {
                        Some(tree) if tree.kind == TREE => {
                            if is_whole(&tree) {
                                count.send_modify(|count| *count += 1);
                            }
                        }
                        Some(response) => deliver(&waiters, response),
                        None => {}
                    }
                }
                // dropping the waiters tells them that nothing will come
                lock(&waiters).waiters.clear();
            }
        });
        Ok(Self { greeted: Instant::now(), outgoing, waiters, trees, is_given_up: AtomicBool::new(false), next_id: AtomicU32::new(3), tasks: [write, read] })
    }

    /// From here on the phone answers, and builds a tree of the whole screen 0.75 s later and after every change of it.
    pub fn need(&self) {
        self.tell_need(true);
    }

    fn tell_need(&self, is_needed: bool) {
        let _ = self.outgoing.send(wire::call(self.next_id.fetch_add(1, Ordering::Relaxed), "clientNeedsAccessibility:", &[archive::encode(Value::Boolean(is_needed))], false));
    }

    /// How many trees iOS has sent to this session.
    pub fn trees(&self) -> usize {
        *self.trees.borrow()
    }

    pub fn waiting(&self) -> Waiting {
        Waiting { waiters: self.waiters.clone(), greeted: self.greeted }
    }

    pub fn is_open(&self) -> bool {
        !self.is_given_up.load(Ordering::Relaxed) && self.tasks.iter().all(|task| !task.is_finished())
    }
}

impl Drop for Session {
    /// Says goodbye. The writing task ends by itself once the goodbye is on its way.
    fn drop(&mut self) {
        self.tell_need(false);
        self.tasks[1].abort();
    }
}

/// The second of two sessions that need accessibility, which keeps iOS from building trees for either of them.
///
/// Nobody asks for these trees, and there is no way to say so: whenever the screen changes iOS reads all of it, on the same
/// thread on which it answers questions, and sends it along. That was 950 KB for two short requests, next to 136 KB of answers.
/// If the app is put to sleep in the middle of it, the screen reader waits for that app for good and every question behind it
/// waits, too: ten seconds, in one of ten requests (2026-12-25, seen in reports that axauditd left in the middle of it).
///
/// But all sessions share one builder, and it knows only one place to tell that a tree is done. The session that needed
/// accessibility last takes that place, and the other one counts as still waiting for its tree from then on. Whoever waits for a
/// tree gets no other. So the one to which the tree comes has to leave, and the one that got none stays (iOS 27.2,
/// `AXPRemoteCacheManager`; research_notes/2026-12-25-trees.md).
pub struct Companion(Second);

enum Second {
    /// It is not decided yet which of the two leaves.
    Here(JoinHandle<Option<Session>>),
    Gone,
    /// iOS did not let it in, so it builds trees as it always did.
    Refused,
}

/// So much longer than the first session the second one may take to be let in. Without it everything works, only not as fast.
const TIME_FOR_THE_SECOND: Duration = Duration::from_millis(500);

/// Opens both sessions at once. One is enough to go on.
pub async fn pair<E>(greet: impl AsyncFn() -> Result<Session, E>) -> Result<(Session, Companion), E> {
    let (one, two) = (pin!(greet()), pin!(greet()));
    let (Either::Left((first, other)) | Either::Right((first, other))) = select(one, two).await;
    let second = if first.is_ok() { tokio::time::timeout(TIME_FOR_THE_SECOND, other).await.ok() } else { Some(other.await) };
    match (first, second) {
        (Ok(eyes), Some(Ok(second))) if eyes.is_open() => {
            let companion = Companion::of(&eyes, second);
            Ok((eyes, companion))
        }
        (_, Some(Ok(eyes))) | (Ok(eyes), _) => {
            eyes.need();
            Ok((eyes, Companion(Second::Refused)))
        }
        (Err(error), _) => Err(error),
    }
}

impl Companion {
    pub fn of(first: &Session, second: Session) -> Self {
        first.need();
        second.need();
        let (mut ours, mut theirs) = (first.trees.clone(), second.trees.clone());
        Self(Second::Here(tokio::spawn(async move {
            let is_ours = tokio::select! {
                _ = theirs.wait_for(|count| *count > 0) => false,
                _ = ours.wait_for(|count| *count > 0) => true,
            };
            tokio::time::sleep(AFTER_A_TREE).await;
            // whoever is dropped here says goodbye
            is_ours.then_some(second)
        })))
    }

    /// Returns as soon as one of the two leaves, once and never again: the second session, if the tree came to the first one,
    /// whose place it has to take. Whoever gives up waiting for this misses nothing.
    pub async fn successor(&mut self) -> Option<Session> {
        let Second::Here(leaving) = &mut self.0 else { return std::future::pending().await };
        let successor = leaving.await.ok().flatten();
        self.0 = Second::Gone;
        successor
    }

    /// Whether `successor` would return at once.
    pub fn has_left(&self) -> bool {
        matches!(&self.0, Second::Here(leaving) if leaving.is_finished())
    }

    /// Whether iOS was right to let only one of them in. Nothing keeps it from building trees then.
    pub fn is_refused(&self) -> bool {
        matches!(self.0, Second::Refused)
    }

    pub fn is_here(&self) -> bool {
        matches!(self.0, Second::Here(_))
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        if let Second::Here(leaving) = &self.0 {
            leaving.abort();
        }
    }
}

const AFTER_A_TREE: Duration = Duration::from_millis(100);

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
            let mut line = lock(&self.waiters);
            line.waiters.push_back(Waiter { kind, asked: Unanswered { since: Instant::now(), pid: request.about() }, reply });
            self.outgoing.send(call).map_err(|_| AxError::Closed)?;
        }
        match tokio::time::timeout(PATIENCE, answer).await {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(_)) => Err(AxError::Closed),
            Err(_) => {
                // Without its answer the order of all later ones is in doubt, so this session is over. Whoever needs
                // one opens a new one, which takes less time than waiting did. The goodbye still has to go out, or iOS
                // would go on building trees for somebody who has left.
                self.is_given_up.store(true, Ordering::Relaxed);
                Err(AxError::Timeout(kind))
            }
        }
    }
}

fn lock(waiters: &Waiters) -> std::sync::MutexGuard<'_, Line> {
    waiters.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every message that wants a reply gets one, or the phone stops talking.
pub(super) fn courtesy(message: &Message) -> Option<Vec<u8>> {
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

/// What follows a tree has the same kind: the rest of it, and one element at a time when its text changes, which costs nothing.
fn is_whole(tree: &Response) -> bool {
    let Data::Map(entries) = &tree.result else { return false };
    entries.iter().any(|(name, value)| name.text() == "treeDumpType" && value.text() == "AXPTreeDumpTypeInitialDump")
}

/// An iPhone's answers say what kind of question they answer, but not about which element; they come in the order of
/// the questions (iOS 27.2, 2026-12-24). So the oldest question of a kind gets the answer, even if whoever asked it
/// has given up: passing the answer on to the next question would give an element the name of another one.
fn deliver(waiters: &Waiters, response: Response) {
    let mut line = lock(waiters);
    let position = line.waiters.iter().position(|waiter| waiter.kind == response.kind);
    if let Some(waiter) = position.and_then(|position| line.waiters.remove(position)) {
        line.learn(waiter.asked.since.elapsed());
        let _ = waiter.reply.send(response);
    }
}
