//! The Freefall app on the phone: the owner's words come from it, and what happens goes back to it. The Mac
//! reaches it through the encrypted tunnel iOS opens to a paired computer, or the app calls through the owner's private network
//! (`crate::bell`). Any other app on the phone could knock there or pretend to be Freefall, so both sides first prove that they
//! know the same key.

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hmac::{Hmac, Mac};
use idevice::ReadWrite;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use socket2::{SockRef, TcpKeepalive};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{Semaphore, mpsc};
use tracing::{info, warn};

use crate::along::{Piece, Took};
use crate::brains;
use crate::bridge::{BridgeOp, BridgeReply};
use crate::consent::Inquiry;
use crate::core::catalog::App;
use crate::core::job;
use crate::core::narrate::Doing;
use crate::core::order::{Order, Receipt};
use crate::core::page::{Correction, Forgotten, Page};
pub use crate::core::schedule::PlanLine;
use crate::core::schedule::{Edge, PlanKey, Said};
use crate::core::settings::Settings;
use crate::phone::Phone;
use crate::recount;
use crate::secure_records::{Channel, Records, Side};
use crate::store::StoreError;

const PORT: u16 = 47811;
/// The notification the app posts when its door is open.
pub const AWAKE: &str = "dev.freefall.app.awake";
const TIME_TO_GREET: Duration = Duration::from_secs(3);
const TIME_TO_DRAIN: Duration = Duration::from_secs(3);
// 4 KiB of JSON and exactly one newline, as on the phone.
const LONGEST_GREETING: u64 = 4096 + 1;
static GREETING_SLOTS: Semaphore = Semaphore::const_new(4);
/// A phone that has gone says nothing, so it is asked now and then while the app is on the line.
const KNOCKS: TcpKeepalive = TcpKeepalive::new().with_time(Duration::from_secs(20)).with_interval(Duration::from_secs(5)).with_retries(4);

/// Apps from before 2026-12-27 listen only after a call and do not say so.
fn was_called() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Before {
    pub words: String,
    pub answer: String,
}

/// What he has added in the typing field. It goes to whoever thinks and nowhere else: not to the disk and not into the log.
#[derive(Clone, PartialEq, Deserialize)]
pub struct Attachment {
    /// JPEGs in base64. Whoever has looked at them leaves none, and `text` says what they show.
    pub pictures: Vec<String>,
    /// Of a file, or what is said in a video.
    pub text: String,
}

/// What a video brings along.
const MOST_PICTURES: usize = 8;

impl Attachment {
    pub fn is_sound(&self) -> bool {
        self.pictures.len() <= MOST_PICTURES && !self.pictures.iter().any(String::is_empty) && !(self.pictures.is_empty() && self.text.trim().is_empty())
    }
}

/// Nothing of it, wherever a message may be written out some day.
impl std::fmt::Debug for Attachment {
    fn fmt(&self, form: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(form, "Attachment({} pictures, {} letters)", self.pictures.len(), self.text.chars().count())
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromApp {
    /// `nonce` is for the Mac to prove itself with.
    /// `orders` are the kinds of `core::order::Order` it knows. An older app says nothing about them.
    Hello {
        nonce: String,
        is_paired: bool,
        #[serde(default)]
        orders: Vec<String>,
        #[serde(default)]
        has_introduction: bool,
        /// Whether it can take over what this Mac has learned (`crate::along`).
        #[serde(default)]
        takes_along: bool,
        /// Whether it can show what another program of this Mac has Freefall do (`ToApp::Visitor`). An older app says nothing about it.
        #[serde(default)]
        shows_visitors: bool,
        /// Whether it draws how a request was done (`crate::recount`), and can be told that this Mac names the moments of it.
        #[serde(default)]
        shows_steps: bool,
        #[serde(default)]
        shows_chats: bool,
        /// Whether it keeps each job with its request, also one that it has not heard of before. Only then several are done at once for it. The first app with chats does not.
        #[serde(default)]
        keeps_jobs: bool,
        #[serde(default, deserialize_with = "secure_version")]
        secure_version: Option<u8>,
    },
    Proof { proof: String },
    /// Whether the phone can read and press by itself, through the tunnel of the app (`ios/Route`), and what apps it has.
    Local {
        ready: bool,
        /// Mobile data is its only network. There every look of the Mac goes to and fro several times, and one of its own does not.
        #[serde(default)]
        is_outside: bool,
        #[serde(default)]
        apps: Vec<App>,
    },
    /// Answer to a `ToApp::Bridge` request executed locally on the phone.
    BridgeResult { id: u64, reply: Box<BridgeReply> },
    /// The owner may speak now, about whatever he looks at.
    Listening,
    /// What was understood so far of a sentence that is still being said. An older app sends it only of one that he has called for.
    Hearing {
        text: String,
        #[serde(default)]
        by_phrase: bool,
        #[serde(default = "was_called")]
        is_called: bool,
    },
    /// Sent again with the same `id` if the connection broke before anything came of it.
    /// `is_called`: he called for it. Otherwise the microphone was still open after an answer, and it may have been said to somebody else.
    /// `by_phrase`: he called with a phrase and not with a button, and iOS takes other talk for that phrase now and then.
    Task {
        chat: Option<String>,
        #[serde(default)]
        before: Vec<Before>,
        id: String,
        text: String,
        #[serde(default = "was_called")]
        is_called: bool,
        #[serde(default)]
        by_phrase: bool,
        /// He said it so long before this was sent, because it stood in the line of the app.
        #[serde(default)]
        waited_ms: u64,
        /// Only to a Mac that has said that it takes some (`ToApp::AtOnce`).
        attachment: Option<Attachment>,
    },
    /// The jobs of this Mac that the app has before it, once on each line after it has heard `ToApp::AtOnce`. It hears of each how far it is, or how it ended.
    Keeps { jobs: Vec<String> },
    /// The owner's answer to `ToApp::Ask` or to what a job needs. `about` is the `Inquiry::id` of what he had before him: one that has expired
    /// must not answer the next.
    /// `id`: the request that has asked. Two of them may ask the same in the same words. An app from before does not say which it was.
    Consent { about: String, #[serde(default)] is_given: bool, words: Option<String>, id: Option<String> },
    Say { id: String, text: String },
    /// The app has answered him by itself, so what was said here before that is not the last thing any more.
    /// `has_changed`: it set, wrote or deleted something. An app that is older does not say so, nor what he said and heard.
    Answered {
        #[serde(default)]
        has_changed: bool,
        #[serde(default)]
        words: String,
        #[serde(default)]
        answer: String,
        /// So many seconds before this was sent, because no Mac was there.
        #[serde(default)]
        ago: u32,
    },
    /// What came of `ToApp::Order`: what to tell the owner, or why it did not work.
    Did { id: String, #[serde(flatten)] receipt: Receipt },
    /// Sent after every greeting and whenever the owner changes something.
    Settings { settings: Settings },
    /// The owner does not want the task or job with this number any more.
    Stop { id: String },
    /// Forgets a plan.
    Unplan { id: u32, task: Option<String>, since: Option<jiff::civil::DateTime> },
    PausePlan { #[serde(flatten)] key: PlanKey, is_paused: bool },
    RunPlan { #[serde(flatten)] key: PlanKey },
    /// The owner has arrived at a place for which something is planned, or left it, `ago` seconds before this was sent. Said again on every new line for a while.
    Reached { place: String, edge: Edge, ago: u32 },
    /// The owner forgets, changes or locks something on the page "Hafıza".
    Memory { correction: Correction },
    /// The owner gives a key, examines a model or lets somebody else think on the page "Beyin".
    Brain { wish: brains::Wish },
    /// The phone's address in a private network, through which it can be reached from anywhere, and the port at which iOS last let the
    /// app in. An older app knows none.
    Place {
        address: Ipv4Addr,
        port: Option<u16>,
    },
    /// A button of the phone brought the app to the front, where it has nothing to show. Said again until the app from
    /// before is back.
    StepAside,
    /// How the app itself is doing.
    Note { text: String },
    /// Name the moments of a request that was done, for its picture. Sent only to a Mac that has said `ToApp::Recounts`.
    Recount {
        id: String,
        #[serde(flatten)]
        request: recount::Told,
    },
    /// What became of a `ToApp::Along`.
    Took(Took),
    /// The same of a `ToApp::LetGo`.
    HasLetGo { is_done: bool },
    /// A network can go without a word, so an app that wakes up asks whether this Mac is still there.
    Ping,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToApp {
    Hello { nonce: String, proof: String, #[serde(skip_serializing_if = "Option::is_none")] secure_version: Option<u8> },
    Ready,
    /// This Mac answers `FromApp::Recount`. Sent after `Ready` to an app that says it draws the steps.
    Recounts,
    /// So many requests are done at once on this line. Sent after `Ready` to an app that keeps jobs, which sends no second `FromApp::Task` while one is under way before it has heard this.
    /// `takes_attachments`: what he adds to a request is read here. An app from before passes over it. This is always told before `Plans`, by which an app knows a Mac from before, that says nothing of it.
    AtOnce { count: usize, takes_attachments: bool },
    /// The answer to it: what holds of what was written, which may be nothing.
    Recounted { id: String, moments: Vec<recount::Moment> },
    Pong,
    Writing { text: String },
    Missed,
    /// The next so many things that he has said to the request have reached whoever is at it. Words that are never counted were said too late, and the app asks for
    /// them anew.
    Heard { count: usize },
    Helpers { helpers: Vec<crate::agent::Helper> },
    Note { from: String, to: String, text: String },
    Picture { jpeg_b64: String, name: String },
    Working { text: String, doing: Doing },
    /// The owner has to look at the phone, which he may not have in his hand: said out loud as well.
    Look { text: String },
    /// A question the owner answers with yes or no.
    Ask {
        #[serde(flatten)]
        inquiry: Inquiry,
    },
    /// Nobody waits for the answer to the question with this `Inquiry::id` any more, and what it was about was not done. An app from before
    /// 2026-12-28 passes over it and goes on showing the question.
    Expired { about: String },
    /// The last word about a request that waits for the owner now (`JobLine::need`). It rests in the book, and his answer begins it again.
    Rests,
    /// This Mac has heard that the phone works alone, and is out of it from now on (`Settings::works_alone`).
    /// `is_left_behind`: what it has learned did not come along, or not all of it.
    Leaving {
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        is_left_behind: bool,
    },
    /// A piece of what this Mac has learned, for a phone that works alone from now on. The app passes it to its engine unread.
    Along(Piece),
    /// He wants everything forgotten, so all that the phone has ever learned goes, too. The app passes it to its engine as well.
    LetGo,
    /// This much of a sentence is a request that needs no thinking, so nobody has to wait whether more comes.
    Known { text: String },
    /// Something the app does by itself, once for each `id`.
    Order { id: String, order: Order },
    Done { text: String },
    /// The opening of a long answer, said before its end, which follows as `Answer`. An app from before 2026-12-30 passes over it and says the
    /// opening with the answer, as before.
    Opening { text: String },
    Answer { text: String },
    Failed { text: String },
    /// What came of something planned, which the app did not ask for itself.
    Report { request: String, text: String, has_worked: bool },
    /// The job at hand, whenever something about it changes. `None` once there is none any more. For an app that keeps jobs each has lines of its own, which go with its number as the task, and comes to an
    /// end like a request: `Done` or `Failed` with that number.
    Job { job: Option<JobLine> },
    /// Everything that is planned, whenever that changes.
    Plans { plans: Vec<PlanLine> },
    /// Everything that is remembered, whenever that changes, and what was forgotten just now.
    Memory {
        #[serde(flatten)]
        page: Page,
        #[serde(skip_serializing_if = "Option::is_none")]
        forgotten: Option<Forgotten>,
    },
    /// Who can think and who does, whenever that changes.
    Brains {
        #[serde(flatten)]
        page: brains::Page,
    },
    /// What the owner has to know about his Claude, whenever that changes.
    Notices { notices: Vec<String> },
    /// Where this Mac hears the app ring and call (`crate::bell`) when it has let go of the phone or is not let in.
    /// `proof` is of the address, because whoever could tell the app another one would hear its calls.
    Bell { address: Ipv4Addr, proof: String },
    /// What the phone lets this Mac in with, so that the tunnel of the app can go in as well. Locked for this line (`Companion::seal`):
    /// whoever has it can operate the phone.
    Introduction { record: String },
    /// One local `Phone` operation executed inside the iPhone app (`crate::alone`).
    Bridge { id: u64, op: BridgeOp },
    /// Another program of this Mac has Freefall do this for it, and what follows about the same task is about that. Sent only to an app that
    /// says it shows it.
    Visitor { name: String, request: String },
    /// For tests, where nobody can open a link on the phone: a debug build of the app opens this one of `rehearsal_link` itself.
    Rehearse { link: String },
}

impl Said {
    pub fn uncertain() -> Self {
        Self { text: say!("Planladığın şeyi başlattım ama ne olduğunu bilmiyorum.", "I started what you had planned, but I don't know what came of it."), has_worked: false }
    }

    pub fn of(result: &ToApp) -> Self {
        match result {
            ToApp::Done { text } | ToApp::Answer { text } => Self { text: text.clone(), has_worked: true },
            ToApp::Failed { text } if !text.is_empty() => Self { text: text.clone(), has_worked: false },
            _ => Self::uncertain(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobLine {
    pub id: String,
    pub request: String,
    pub steps: Vec<job::Line>,
    pub progress: Option<String>,
    /// It goes on only when the owner says yes or has done what this says.
    pub need: Option<Inquiry>,
}

impl JobLine {
    pub fn of(job: &job::Job, need: Option<Inquiry>) -> Self {
        Self { id: job.id.clone(), request: job.words.clone(), steps: job.lines(), progress: job.progress(), need }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The app is not running.
    Absent,
    /// It is there, but does not know this Mac yet.
    Unpaired,
    /// Whoever answered does not know the key.
    Stranger,
    /// The pairing already requires protected records.
    LegacyRefused,
    /// The version floor could not be established.
    FloorUnavailable,
    /// It hung up in the middle of the greeting: it was closed just then, or it does not believe this Mac.
    HungUp,
}

/// A message as it goes to the app, with the task it is about.
#[derive(Debug, Serialize)]
struct Line {
    #[serde(flatten)]
    message: ToApp,
    #[serde(skip_serializing_if = "Option::is_none")]
    task: Option<String>,
}

impl ToApp {
    /// The engine uses the same task field as the Mac for news of a job.
    pub fn about(self, task: &str) -> impl Serialize {
        Line { message: self, task: Some(task.to_owned()) }
    }
}

/// Takes what the app says and hands back what is for the service. The rest is for a request beside the one at hand (`serve::beside`), which hears it at once, whatever the service is at.
pub type Sorts = Arc<dyn Fn(FromApp) -> Option<FromApp> + Send + Sync>;

/// What the app has said and the service has not looked at yet.
pub struct Incoming {
    line: mpsc::UnboundedReceiver<FromApp>,
    sorts: Sorts,
}

impl Incoming {
    /// The next of it. A request may have been begun beside after this came in, and then that one has to hear it, above all his stop.
    pub async fn recv(&mut self) -> Option<FromApp> {
        loop {
            let message = self.line.recv().await?;
            // a receipt all of them have heard already
            let message = if matches!(message, FromApp::Did { .. }) { Some(message) } else { (self.sorts)(message) };
            if message.is_some() {
                return message;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.line.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.line.len()
    }

    /// For whoever is there alone: nothing is begun beside it.
    pub fn of_one(&mut self) -> &mut mpsc::UnboundedReceiver<FromApp> {
        &mut self.line
    }
}

pub struct Companion {
    pub incoming: Incoming,
    outgoing: mpsc::UnboundedSender<Line>,
    /// The orders this app carries out, by their kinds.
    orders: Vec<String>,
    /// Whether the tunnel of the app knows already what the phone lets this Mac in with.
    has_introduction: bool,
    /// Whether it can take over what this Mac has learned. Never over a line that is not sealed.
    pub takes_along: bool,
    pub shows_visitors: bool,
    pub shows_chats: bool,
    pub keeps_jobs: bool,
    /// Known to nobody but the two that share the key, and to nobody who only passed on what they said to each other.
    seal: [u8; 32],
}

/// What every app knew before it said so.
const FIRST_ORDERS: [&str; 8] = ["alarm", "timer", "remind", "event", "agenda", "weather", "alarms", "silence"];

/// Nothing the app sends is as long, not even a picture. Whoever sends more without an end is somebody else.
const LONGEST_LINE: u64 = 8 << 20;

/// What the two sides call themselves in their proofs. A call has names of its own, or another app on the phone could knock at the app
/// and call here at the same time, and pass on what each of the two says to prove itself.
struct Sides {
    channel: Channel,
    mac: &'static str,
    app: &'static str,
}

const ENTERED: Sides = Sides { channel: Channel::Entered, mac: "mac", app: "app" };
const CALLED: Sides = Sides { channel: Channel::Called, mac: "mac-call", app: "app-call" };

// Absence selects the private migration's legacy path. A present null, wrong type or unknown version is a refusal.
fn secure_version<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<Option<u8>, D::Error> {
    match u8::deserialize(decoder)? {
        1 => Ok(Some(1)),
        _ => Err(serde::de::Error::custom("unknown secure version")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FloorFailure {
    InvalidKey,
    InvalidMarker,
    Keychain(i32),
    Storage,
    Cache,
}

impl From<StoreError> for FloorFailure {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::PairKey => Self::InvalidKey,
            StoreError::PairVersion => Self::InvalidMarker,
            StoreError::Keychain(error) => Self::Keychain(error.code()),
            _ => Self::Storage,
        }
    }
}

trait VersionFloor: Sync {
    fn requires(&self, key: &[u8]) -> Result<bool, FloorFailure>;
    fn keep(&self, key: &[u8]) -> Result<(), FloorFailure>;
}

struct StoredFloor;

impl VersionFloor for StoredFloor {
    fn requires(&self, key: &[u8]) -> Result<bool, FloorFailure> {
        crate::store::companion_is_sealed(key).map_err(Into::into)
    }

    fn keep(&self, key: &[u8]) -> Result<(), FloorFailure> {
        crate::store::seal_companion(key).map_err(Into::into)
    }
}

/// A positive observation is permanent for this live pairing. Never cache an unset
/// marker: it may have changed since our last read. A failed operation does not promote
/// the cache; a later admission must consult durable storage again.
struct PositiveFloor<F> {
    key: [u8; 32],
    store: F,
    sealed: Mutex<bool>,
}

impl<F> PositiveFloor<F> {
    fn new(key: [u8; 32], store: F) -> Self {
        Self { key, store, sealed: Mutex::new(false) }
    }

    fn check_key(&self, key: &[u8]) -> Result<(), FloorFailure> {
        if self.key == key { Ok(()) } else { Err(FloorFailure::InvalidKey) }
    }
}

impl<F: VersionFloor> VersionFloor for PositiveFloor<F> {
    fn requires(&self, key: &[u8]) -> Result<bool, FloorFailure> {
        self.check_key(key)?;
        let mut sealed = self.sealed.lock().map_err(|_| FloorFailure::Cache)?;
        if !*sealed {
            *sealed = self.store.requires(key)?;
        }
        Ok(*sealed)
    }

    fn keep(&self, key: &[u8]) -> Result<(), FloorFailure> {
        self.check_key(key)?;
        let mut sealed = self.sealed.lock().map_err(|_| FloorFailure::Cache)?;
        if !*sealed {
            self.store.keep(key)?;
            *sealed = true;
        }
        Ok(())
    }
}

/// The immutable pairing generation used by every companion admission during one service lifetime.
pub(crate) struct Pairing(PositiveFloor<StoredFloor>);

impl Pairing {
    pub(crate) fn load() -> Result<Self, StoreError> {
        let key = crate::store::shared_key()?.try_into().map_err(|_| StoreError::PairKey)?;
        Ok(Self(PositiveFloor::new(key, StoredFloor)))
    }

    pub(crate) fn key(&self) -> &[u8] { &self.0.key }
}

fn floor_error(operation: &'static str, failure: FloorFailure) -> Missing {
    let (category, status_code) = match failure {
        FloorFailure::InvalidKey => ("invalid_key", None),
        FloorFailure::InvalidMarker => ("invalid_marker", None),
        FloorFailure::Keychain(code) => ("keychain", Some(code)),
        FloorFailure::Storage => ("storage", None),
        FloorFailure::Cache => ("cache", None),
    };
    info!(operation, category, ?status_code, "companion version floor unavailable");
    Missing::FloorUnavailable
}

fn check_floor(floor: &impl VersionFloor, key: &[u8], legacy: bool) -> Result<(), Missing> {
    let sealed = floor.requires(key).map_err(|failure| floor_error("read", failure))?;
    if sealed && legacy {
        warn!("the app on the phone is from before the sealed lines and is not let in: put a current one there");
        return Err(Missing::LegacyRefused);
    }
    Ok(())
}

struct Greeting {
    orders: Vec<String>,
    has_introduction: bool,
    takes_along: bool,
    shows_visitors: bool,
    shows_steps: bool,
    shows_chats: bool,
    keeps_jobs: bool,
    seal: [u8; 32],
    records: Option<Mutex<Records>>,
}

async fn newline(reader: &mut (impl AsyncBufRead + Unpin), limit: u64) -> Option<Vec<u8>> {
    let mut line = if limit == LONGEST_GREETING { Vec::with_capacity(limit as usize) } else { Vec::new() };
    reader.take(limit).read_until(b'\n', &mut line).await.ok()?;
    (line.pop()? == b'\n').then_some(line)
}

// The same buffered reader retains any records already received with the final greeting line.
async fn read_payload(reader: &mut (impl AsyncBufRead + Unpin), records: Option<&Mutex<Records>>) -> Option<Vec<u8>> {
    let Some(records) = records else { return newline(reader, LONGEST_LINE).await };
    let mut header = [0; 4];
    reader.read_exact(&mut header).await.ok()?;
    let len = records.lock().ok()?.body_len(&header).ok()?;
    let mut frame = header.to_vec();
    frame.resize(4 + len, 0);
    reader.read_exact(&mut frame[4..]).await.ok()?;
    records.lock().ok()?.open(&frame).ok()
}

async fn write_payload(writer: &mut (impl AsyncWrite + Unpin), mut json: Vec<u8>, records: Option<&Mutex<Records>>) -> Option<()> {
    let frame = if let Some(records) = records {
        records.lock().ok()?.seal(&json).ok()?
    } else {
        json.push(b'\n');
        json
    };
    writer.write_all(&frame).await.ok()?;
    writer.flush().await.ok()
}

impl Companion {
    pub(crate) async fn connect(phone: &Phone, pairing: &Pairing, sorts: Sorts) -> Result<Self, Missing> {
        Self::meet(phone.knock(PORT).await.ok_or(Missing::Absent)?, pairing.key(), &ENTERED, &pairing.0, sorts).await
    }

    /// The same where the app called.
    pub(crate) async fn answer(line: TcpStream, pairing: &Pairing, sorts: Sorts) -> Result<Self, Missing> {
        Self::answer_with_floor(line, pairing.key(), &pairing.0, sorts).await
    }

    async fn answer_with_floor(line: TcpStream, key: &[u8], floor: &impl VersionFloor, sorts: Sorts) -> Result<Self, Missing> {
        let _admission = GREETING_SLOTS.try_acquire().map_err(|_| Missing::Absent)?;
        // without this the phone waits a moment before every line; with it everything works, only not as fast
        let _ = line.set_nodelay(true);
        let _ = SockRef::from(&line).set_tcp_keepalive(&KNOCKS);
        Self::meet(Box::new(line), key, &CALLED, floor, sorts).await
    }

    async fn meet(stream: Box<dyn ReadWrite>, key: &[u8], sides: &Sides, floor: &impl VersionFloor, sorts: Sorts) -> Result<Self, Missing> {
        let (reader, mut writer) = tokio::io::split(stream);
        let mut reader = BufReader::new(reader);
        let greeting = tokio::time::timeout(TIME_TO_GREET, Self::greet(&mut reader, &mut writer, key, sides, floor)).await.map_err(|_| Missing::Absent)??;
        Ok(Self::over(reader, writer, greeting, sorts))
    }

    async fn greet(reader: &mut (impl AsyncBufRead + Unpin), writer: &mut (impl AsyncWrite + Unpin), key: &[u8], sides: &Sides, floor: &impl VersionFloor) -> Result<Greeting, Missing> {
        let hello = newline(reader, LONGEST_GREETING).await.ok_or(Missing::Absent)?;
        let FromApp::Hello { nonce, is_paired, orders, has_introduction, takes_along, shows_visitors, shows_steps, shows_chats, keeps_jobs, secure_version } = serde_json::from_slice(&hello).map_err(|_| Missing::Stranger)? else {
            return Err(Missing::Stranger)
        };
        let secure = if secure_version.is_some() {
            let pair_key: &[u8; 32] = key.try_into().map_err(|_| Missing::Stranger)?;
            Some((pair_key, challenge(&nonce).ok_or(Missing::Stranger)?))
        } else { None };
        // A storage fault is not an invitation to pair again. Even an unpaired legacy greeting
        // cannot lower an already protected pairing's version.
        check_floor(floor, key, secure.is_none())?;
        if !is_paired {
            return Err(Missing::Unpaired);
        }

        let own: [u8; 16] = rand::random();
        let own_hex = hex(&own);
        let seal = code(key, "introduction", &format!("{nonce}:{own_hex}")).finalize().into_bytes().into();
        let transcript = format!("{nonce}:{own_hex}:{}", hex(&Sha256::digest(&hello)));
        // A secure greeting never tries the old proof or newline format after selecting v1.
        let (mac_role, app_role, mac_input, app_input) = if secure_version.is_some() {
            (secure_role(sides.channel, Side::Mac), secure_role(sides.channel, Side::App), transcript.as_str(), transcript.as_str())
        } else {
            (sides.mac.to_owned(), sides.app.to_owned(), nonce.as_str(), own_hex.as_str())
        };
        let reply = ToApp::Hello { nonce: own_hex.clone(), proof: proof(key, &mac_role, mac_input), secure_version };
        let json = serde_json::to_vec(&reply).map_err(|_| Missing::HungUp)?;
        write_payload(writer, json, None).await.ok_or(Missing::HungUp)?;
        let line = newline(reader, LONGEST_GREETING).await.ok_or(Missing::HungUp)?;
        let FromApp::Proof { proof: theirs } = serde_json::from_slice(&line).map_err(|_| Missing::Stranger)? else {
            return Err(Missing::Stranger)
        };
        if !is_proof(key, &app_role, app_input, &theirs) {
            return Err(Missing::Stranger);
        }
        let records = if let Some((pair_key, app_nonce)) = secure {
            // Only a verified app may raise the floor; make it durable before any protected reply.
            floor.keep(pair_key).map_err(|failure| floor_error("write", failure))?;
            Some(Mutex::new(Records::new(pair_key, &app_nonce, &own, sides.channel, Side::Mac)))
        } else {
            // Check again at admission, rather than relying on what was read before the proof.
            check_floor(floor, key, true)?;
            None
        };
        // Ready is the first authenticated record, before callers or queues can see this Companion.
        let ready = serde_json::to_vec(&ToApp::Ready).map_err(|_| Missing::HungUp)?;
        write_payload(writer, ready, records.as_ref()).await.ok_or(Missing::HungUp)?;
        let orders = if orders.is_empty() { FIRST_ORDERS.map(str::to_owned).to_vec() } else { orders };
        Ok(Greeting { orders, has_introduction, takes_along: takes_along && records.is_some(), shows_visitors, shows_steps, shows_chats, keeps_jobs, seal, records })
    }

    fn over(mut reader: impl AsyncBufRead + Unpin + Send + 'static, mut writer: impl AsyncWrite + Unpin + Send + 'static, greeting: Greeting, sorts: Sorts) -> Self {
        let Greeting { orders, has_introduction, takes_along, shows_visitors, shows_steps, shows_chats, keeps_jobs, seal, records } = greeting;
        let (heard, line) = mpsc::unbounded_channel();
        let incoming = Incoming { line, sorts: sorts.clone() };
        let (outgoing, mut queue) = mpsc::unbounded_channel::<Line>();
        // whoever only listens does not keep the connection open
        let answers = outgoing.downgrade();
        tokio::spawn(async move {
            let receive = async {
                loop {
                    let line = tokio::select! {
                        line = read_payload(&mut reader, records.as_ref()) => line,
                        () = heard.closed() => return true, // local close; the writer can drain
                    };
                    let Some(line) = line else { return false };
                    match serde_json::from_slice(&line) {
                        Ok(FromApp::Ping) => {
                            if answers.upgrade().is_none_or(|answers| answers.send(Line { message: ToApp::Pong, task: None }).is_err()) {
                                return true;
                            }
                        }
                        Ok(FromApp::Hello { .. } | FromApp::Proof { .. }) => return false,
                        Ok(message) => {
                            if sorts(message).is_some_and(|message| heard.send(message).is_err()) {
                                return true;
                            }
                        }
                        // what it was about is the owner's business, but not that nobody understood it
                        Err(error) => {
                            info!(kind = ?error.classify(), column = error.column(), length = line.len(), "a line of the app was not understood");
                        }
                    }
                }
            };
            let send = async {
                while let Some(line) = queue.recv().await {
                    if !shows_chats && matches!(line.message, ToApp::Writing { .. } | ToApp::Missed | ToApp::Heard { .. } | ToApp::Helpers { .. } | ToApp::Note { .. } | ToApp::Picture { .. }) {
                        continue;
                    }
                    let Ok(json) = serde_json::to_vec(&line) else { continue };
                    if write_payload(&mut writer, json, records.as_ref()).await.is_none() {
                        break;
                    }
                }
            };
            // On local completion only, let accepted replies finish. A failed record or connection
            // cancels the writer instead; a peer that stops reading cannot hold a local close forever.
            tokio::pin!(send);
            tokio::select! {
                graceful = receive => {
                    if graceful {
                        let _ = tokio::time::timeout(TIME_TO_DRAIN, &mut send).await;
                    }
                },
                () = &mut send => {}
            }
            // Drop both halves even if the stream would not finish a shutdown.
        });
        let companion = Self { incoming, outgoing, orders, has_introduction, takes_along, shows_visitors, shows_chats, keeps_jobs, seal };
        if shows_steps {
            companion.send(ToApp::Recounts);
        }
        companion
    }

    /// Tells the tunnel of the app what the phone lets this Mac in with, unless it knows. Another app on the phone may stand in between and
    /// pass on every line, so it is locked.
    pub fn introduce(&self, record: &[u8]) {
        if self.has_introduction {
            return;
        }
        let nonce: [u8; 12] = rand::random();
        if let Ok(locked) = ChaCha20Poly1305::new((&self.seal).into()).encrypt(&Nonce::from(nonce), record) {
            self.send(ToApp::Introduction { record: base64::engine::general_purpose::STANDARD.encode([&nonce[..], &locked].concat()) });
        }
    }

    /// Whether the line is known to have ended. One that died without a word is found out later.
    pub fn is_gone(&self) -> bool {
        self.incoming.line.is_closed()
    }

    /// Whether the app on the phone is new enough for this.
    pub fn knows(&self, order: &Order) -> bool {
        self.orders.iter().any(|kind| kind == order.kind())
    }

    /// The same as `send_about` for whoever reads `incoming` at the same time.
    pub fn sayer(&self) -> impl Fn(&str, ToApp) + use<> {
        let outgoing = self.outgoing.clone();
        move |task, message| {
            let _ = outgoing.send(Line { message, task: Some(task.to_owned()) });
        }
    }

    /// The same for whoever is there longer than this line. It does not keep the line open, and returns false once that is known to have ended.
    pub fn sayer_as_long_as_it_lasts(&self) -> impl Fn(&str, ToApp) -> bool + Send + use<> {
        let outgoing = self.outgoing.downgrade();
        move |task, message| outgoing.upgrade().is_some_and(|outgoing| outgoing.send(Line { message, task: Some(task.to_owned()) }).is_ok())
    }

    /// The kinds of orders this app carries out.
    pub fn orders(&self) -> Vec<String> {
        self.orders.clone()
    }

    pub fn send(&self, message: ToApp) {
        // an app that has gone away hears nothing; the task goes on
        let _ = self.outgoing.send(Line { message, task: None });
    }

    /// The same about one task, so that the app does not take it for news of the next one.
    pub fn send_about(&self, task: &str, message: ToApp) {
        let _ = self.outgoing.send(Line { message, task: Some(task.to_owned()) });
    }
}

/// The link that tells the app the key, once. Every page can open such a link, so the app asks the owner for his face before it believes a new key.
pub fn pairing_link(key: &[u8]) -> String {
    format!("freefall://pair?key={}", hex(key))
}

/// The link that tells an app where this Mac is called, after it was deleted and put on the phone again away from home. The app has kept the key in
/// the Keychain, and believes the address only with this proof, which is good for nothing else.
pub fn bell_link(key: &[u8], address: Ipv4Addr) -> String {
    format!("freefall://mac?address={address}&proof={}", proof(key, "bell", &address.to_string()))
}

/// For tests: has a debug build of the app hear these words.
pub fn rehearsal_link(key: &[u8], words: &str) -> String {
    format!("freefall://rehearse?key={}&words={}", hex(key), crate::core::links::encoded(words))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn challenge(text: &str) -> Option<[u8; 16]> {
    if text.len() != 32 || !text.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')) {
        return None;
    }
    let bytes: Option<Vec<_>> = (0..32).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect();
    bytes?.try_into().ok()
}

fn secure_role(channel: Channel, side: Side) -> String {
    let role = match side { Side::Mac => "mac", Side::App => "app" };
    format!("freefall/companion/v1/{}/proof/{role}", channel.name())
}

fn code(key: &[u8], who: &str, nonce: &str) -> Hmac<Sha256> {
    let mut code = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any length will do");
    code.update(format!("{who}:{nonce}").as_bytes());
    code
}

fn proof(key: &[u8], who: &str, nonce: &str) -> String {
    hex(&code(key, who, nonce).finalize().into_bytes())
}

/// Where this Mac is called, for whoever knows the key.
pub fn bell(key: &[u8], address: Ipv4Addr) -> ToApp {
    ToApp::Bell { address, proof: proof(key, "bell", &address.to_string()) }
}

fn is_proof(key: &[u8], who: &str, nonce: &str, proof: &str) -> bool {
    let bytes: Option<Vec<u8>> = (0..proof.len()).step_by(2).map(|at| u8::from_str_radix(proof.get(at..at + 2)?, 16).ok()).collect();
    bytes.is_some_and(|bytes| code(key, who, nonce).verify_slice(&bytes).is_ok())
}

#[cfg(test)]
impl Companion {
    /// An app at the other end of a line in memory, which has greeted already.
    pub(crate) fn for_a_test(stream: tokio::io::DuplexStream) -> Self {
        Self::over_memory(stream, Greeting { orders: Vec::new(), has_introduction: false, takes_along: true, shows_visitors: false, shows_steps: false, shows_chats: false, keeps_jobs: false, seal: [0; 32], records: None }, Arc::new(Some))
    }

    /// The same with one that shows chats, and keeps a job with each of them or not.
    pub(crate) fn with_chats_for_a_test(stream: tokio::io::DuplexStream, keeps_jobs: bool, sorts: Sorts) -> Self {
        let orders = FIRST_ORDERS.map(str::to_owned).to_vec();
        Self::over_memory(stream, Greeting { orders, has_introduction: false, takes_along: true, shows_visitors: false, shows_steps: false, shows_chats: true, keeps_jobs, seal: [0; 32], records: None }, sorts)
    }

    fn over_memory(stream: tokio::io::DuplexStream, greeting: Greeting, sorts: Sorts) -> Self {
        let (reader, writer) = tokio::io::split(stream);
        Self::over(BufReader::new(reader), writer, greeting, sorts)
    }
}

#[cfg(test)]
impl Pairing {
    pub(crate) fn for_a_test() -> Self {
        Self(PositiveFloor::new([7; 32], StoredFloor))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct MemoryFloor {
        pinned: Mutex<std::collections::HashSet<Vec<u8>>>,
        fail_read: bool,
        fail_write: bool,
        ambiguous_write: bool,
        reads: AtomicUsize,
        writes: AtomicUsize,
    }

    impl VersionFloor for MemoryFloor {
        fn requires(&self, key: &[u8]) -> Result<bool, FloorFailure> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            if self.fail_read { return Err(FloorFailure::Keychain(-25308)) }
            Ok(self.pinned.lock().map_err(|_| FloorFailure::Storage)?.contains(key))
        }

        fn keep(&self, key: &[u8]) -> Result<(), FloorFailure> {
            self.writes.fetch_add(1, Ordering::Relaxed);
            if self.fail_write { return Err(FloorFailure::Keychain(-25308)) }
            self.pinned.lock().map_err(|_| FloorFailure::Storage)?.insert(key.to_vec());
            if self.ambiguous_write { return Err(FloorFailure::Keychain(-25308)) }
            Ok(())
        }
    }


    #[tokio::test]
    async fn a_line_that_has_ended_is_known_before_anything_is_sent_on_it() {
        let (own, theirs) = tokio::io::duplex(64);
        let (reader, writer) = tokio::io::split(own);
        let mut app = Companion::over(BufReader::new(reader), writer, Greeting { orders: Vec::new(), has_introduction: false, takes_along: false, shows_visitors: false, shows_steps: false, shows_chats: false, keeps_jobs: false, seal: [0; 32], records: None }, Arc::new(Some));
        assert!(!app.is_gone());
        drop(theirs);
        assert!(app.incoming.recv().await.is_none());
        assert!(app.is_gone());
    }

    /// The page of the link is seen by whoever is in the private network, so the key must not be on it.
    #[test]
    fn the_link_to_this_mac_proves_its_address_and_nothing_else() {
        let (key, address) = ([7; 32], Ipv4Addr::new(100, 64, 0, 42));
        let link = bell_link(&key, address);
        let proof = link.strip_prefix("freefall://mac?address=100.64.0.42&proof=").expect("the address stands there");
        assert!(is_proof(&key, "bell", "100.64.0.42", proof) && !is_proof(&key, "bell", "100.64.0.43", proof) && !is_proof(&key, "mac-call", "100.64.0.42", proof));
        assert!(!link.contains(&hex(&key)));
    }
    use crate::core::guard::Mode;
    use crate::core::page::{Kind, Row};

    #[test]
    fn receipt_history_survives_the_wire() {
        let read = |extra: &str| serde_json::from_str::<FromApp>(&format!(r#"{{"type":"did","id":"fixture","is_done":false,"text":"fixture"{extra}}}"#)).expect("an answer");
        let old = read("");
        assert_eq!(old, read(r#","prior_unknown":false"#));
        assert_ne!(old, read(r#","prior_unknown":true"#));
    }

    #[test]
    fn both_sides_speak_the_same_lines() {
        let read = |line: &str| serde_json::from_str::<FromApp>(line).ok();
        assert_eq!(read(r#"{"type":"task","id":"a1","text":"saat kaç"}"#), Some(FromApp::Task { chat: None, before: Vec::new(), id: "a1".into(), text: "saat kaç".into(), is_called: true, by_phrase: false, waited_ms: 0, attachment: None }), "an app from before");
        assert_eq!(read(r#"{"type":"task","id":"a1","text":"saat kaç","is_called":false}"#), Some(FromApp::Task { chat: None, before: Vec::new(), id: "a1".into(), text: "saat kaç".into(), is_called: false, by_phrase: false, waited_ms: 0, attachment: None }));
        assert_eq!(read(r#"{"type":"task","id":"a1","text":"saat kaç","by_phrase":true}"#), Some(FromApp::Task { chat: None, before: Vec::new(), id: "a1".into(), text: "saat kaç".into(), is_called: true, by_phrase: true, waited_ms: 0, attachment: None }));
        assert!(matches!(read(r#"{"type":"task","id":"a1","text":"saat kaç","waited_ms":4200}"#), Some(FromApp::Task { waited_ms: 4200, .. })));
        let Some(FromApp::Task { attachment: Some(added), .. }) = read(r#"{"type":"task","id":"a1","text":"bu ne","attachment":{"pictures":["/9gB"],"text":"Gizli"}}"#) else { panic!("something added") };
        assert!(added == Attachment { pictures: vec!["/9gB".into()], text: "Gizli".into() } && added.is_sound());
        assert_eq!(format!("{added:?}"), "Attachment(1 pictures, 5 letters)", "nothing of it is ever written out");
        assert_eq!(read(r#"{"type":"keeps","jobs":["a1"]}"#), Some(FromApp::Keeps { jobs: vec!["a1".into()] }));
        assert_eq!(read(r#"{"type":"hearing","text":"saat"}"#), Some(FromApp::Hearing { text: "saat".into(), by_phrase: false, is_called: true }), "an app from before");
        assert_eq!(read(r#"{"type":"consent","about":"Göndereyim mi?\nAli, WhatsApp\nGeliyorum","is_given":true}"#), Some(FromApp::Consent { words: None, id: None, about: "Göndereyim mi?\nAli, WhatsApp\nGeliyorum".into(), is_given: true }));
        assert_eq!(read(r#"{"type":"consent","about":"Göndereyim mi?","words":"önce göster","id":"a1"}"#), Some(FromApp::Consent { words: Some("önce göster".into()), id: Some("a1".into()), about: "Göndereyim mi?".into(), is_given: false }));
        assert_eq!(read(r#"{"type":"stop","id":"a1"}"#), Some(FromApp::Stop { id: "a1".into() }));
        assert_eq!(read(r#"{"type":"answered","has_changed":true}"#), Some(FromApp::Answered { has_changed: true, words: String::new(), answer: String::new(), ago: 0 }), "an app from before");
        assert_eq!(read(r#"{"type":"answered","has_changed":false,"words":"saat kaç","answer":"14.30","ago":60}"#), Some(FromApp::Answered { has_changed: false, words: "saat kaç".into(), answer: "14.30".into(), ago: 60 }));
        assert_eq!(read(r#"{"type":"hearing","text":"onu sekize al","is_called":false}"#), Some(FromApp::Hearing { text: "onu sekize al".into(), by_phrase: false, is_called: false }));
        assert_eq!(read(r#"{"type":"place","address":"100.64.0.42"}"#), Some(FromApp::Place { address: Ipv4Addr::new(100, 64, 0, 42), port: None }), "an app from before");
        assert_eq!(read(r#"{"type":"place","address":"100.64.0.42","port":58104}"#), Some(FromApp::Place { address: Ipv4Addr::new(100, 64, 0, 42), port: Some(58104) }));
        assert_eq!(read(r#"{"type":"step_aside"}"#), Some(FromApp::StepAside));
        assert_eq!(read(r#"{"type":"listening"}"#), Some(FromApp::Listening));
        let settings = Settings { mode: Mode::Full, until: "2026-12-25T10:30:00".parse().ok(), opens_when_asked: true, works_alone: false, language: Language::Turkish };
        assert_eq!(read(r#"{"type":"settings","settings":{"mode":"full","until":"2026-12-25T10:30:00","opens_when_asked":true}}"#), Some(FromApp::Settings { settings }));
        let alone = Settings { works_alone: true, ..settings };
        assert_eq!(read(r#"{"type":"settings","settings":{"mode":"full","until":"2026-12-25T10:30:00","opens_when_asked":true,"works_alone":true}}"#), Some(FromApp::Settings { settings: alone }));
        let forget = Correction::Forget { id: "fact:12".into() };
        assert_eq!(read(r#"{"type":"memory","correction":{"do":"forget","id":"fact:12"}}"#), Some(FromApp::Memory { correction: forget }));
        assert_eq!(read(r#"{"type":"memory","correction":{"do":"forget_everything"}}"#), Some(FromApp::Memory { correction: Correction::ForgetEverything }));
        let row = Row { id: "fact:12".into(), kind: Kind::Wish, text: "Kahveyi sütlü içiyorsun.".into(), reason: "Öyle dedin.".into(), is_locked: Some(false) };
        let page = ToApp::Memory { page: Page { rows: vec![row], names: vec!["Spotify".into()] }, forgotten: None };
        let line = r#"{"type":"memory","rows":[{"id":"fact:12","kind":"wish","text":"Kahveyi sütlü içiyorsun.","reason":"Öyle dedin.","is_locked":false}],"names":["Spotify"]}"#;
        assert_eq!(serde_json::to_string(&Line { message: page, task: None }).ok().as_deref(), Some(line));
        let write = |task: Option<&str>| serde_json::to_string(&Line { message: ToApp::Answer { text: "27.2".into() }, task: task.map(str::to_owned) }).ok();
        assert_eq!(write(Some("a1")).as_deref(), Some(r#"{"type":"answer","text":"27.2","task":"a1"}"#));
        assert_eq!(write(None).as_deref(), Some(r#"{"type":"answer","text":"27.2"}"#));
        assert_eq!(serde_json::to_string(&ToApp::Leaving { is_left_behind: true }).ok().as_deref(), Some(r#"{"type":"leaving","is_left_behind":true}"#));
        assert_eq!(serde_json::to_string(&ToApp::LetGo).ok().as_deref(), Some(r#"{"type":"let_go"}"#));
        assert_eq!(serde_json::to_string(&ToApp::AtOnce { count: 3, takes_attachments: true }).ok().as_deref(), Some(r#"{"type":"at_once","count":3,"takes_attachments":true}"#));
        assert_eq!(read(&crate::along::has_let_go(true)), Some(FromApp::HasLetGo { is_done: true }));
        assert_eq!(serde_json::to_string(&ToApp::Leaving { is_left_behind: false }).ok().as_deref(), Some(r#"{"type":"leaving"}"#));
        assert_eq!(serde_json::to_string(&ToApp::Expired { about: "Göndereyim mi?\nAli, WhatsApp\nGeliyorum".into() }).ok().as_deref(), Some(r#"{"type":"expired","about":"Göndereyim mi?\nAli, WhatsApp\nGeliyorum"}"#));
        let need = Inquiry { question: "Giriş yapman gerekiyor".into(), place: "Trendyol".into(), content: "Bitince devam ederim.".into(), yes: "Devam".into(), vault: None };
        let line = |need| JobLine { id: "a1".into(), request: "Siparişimi bul".into(), steps: vec![job::Line { title: "Siparişi bul".into(), state: "parked" }], progress: None, need };
        let job = |job| serde_json::to_string(&ToApp::Job { job }).unwrap_or_default();
        assert_eq!(job(None), r#"{"type":"job","job":null}"#);
        assert_eq!(job(Some(line(None))), r#"{"type":"job","job":{"id":"a1","request":"Siparişimi bul","steps":[{"title":"Siparişi bul","state":"parked"}],"progress":null,"need":null}}"#);
        assert!(job(Some(line(Some(need)))).ends_with(r#""need":{"question":"Giriş yapman gerekiyor","place":"Trendyol","content":"Bitince devam ederim.","yes":"Devam"}}}"#));
    }

    /// The app's side of a call, up to the moment at which the Mac believes it.
    async fn call(at: std::net::SocketAddr, key: &[u8]) -> tokio::io::Lines<BufReader<TcpStream>> {
        let mut app = BufReader::new(TcpStream::connect(at).await.expect("called"));
        app.write_all(b"{\"type\":\"hello\",\"nonce\":\"00ff\",\"is_paired\":true}\n").await.expect("said");
        let mut lines = app.lines();
        let hello: serde_json::Value = serde_json::from_str(&lines.next_line().await.expect("a line").expect("a greeting")).expect("json");
        let theirs = hello["proof"].as_str().expect("a proof");
        // the app believes the first only where it has called itself, and the second only of a Mac that has come to it
        assert!(is_proof(key, "mac-call", "00ff", theirs) && !is_proof(key, "mac", "00ff", theirs));
        let own = proof(key, "app-call", hello["nonce"].as_str().expect("a nonce"));
        lines.get_mut().write_all(format!("{{\"type\":\"proof\",\"proof\":\"{own}\"}}\n").as_bytes()).await.expect("said");
        lines
    }

    /// An app from before says nothing of the steps, and is told nothing of them.
    #[tokio::test]
    async fn only_an_app_that_draws_the_steps_hears_that_this_mac_names_them() {
        for (says, hears) in [("", None), (",\"shows_steps\":true", Some(r#"{"type":"recounts"}"#)), (",\"shows_chats\":true", None), (",\"shows_chats\":true,\"keeps_jobs\":true", None)] {
            let key = [7; 32];
            let (mac, app) = tokio::io::duplex(8192);
            let peer = async {
                let mut app = BufReader::new(app).lines();
                app.get_mut().write_all(format!("{{\"type\":\"hello\",\"nonce\":\"00ff\",\"is_paired\":true{says}}}\n").as_bytes()).await.expect("hello");
                let hello: serde_json::Value = serde_json::from_str(&app.next_line().await.expect("a line").expect("a greeting")).expect("json");
                let own = proof(&key, "app", hello["nonce"].as_str().expect("a nonce"));
                app.get_mut().write_all(format!("{{\"type\":\"proof\",\"proof\":\"{own}\"}}\n").as_bytes()).await.expect("proof");
                assert_eq!(app.next_line().await.expect("a line").as_deref(), Some(r#"{"type":"ready"}"#));
                app
            };
            let floor = MemoryFloor::default();
            let (connected, mut app) = tokio::join!(Companion::meet(Box::new(mac), &key, &ENTERED, &floor, Arc::new(Some)), peer);
            let connected = connected.expect("our app");
            connected.send_about("a1", ToApp::Writing { text: "Deneme".into() });
            connected.send(ToApp::Missed);
            connected.send(ToApp::Heard { count: 2 });
            connected.sayer()("a1", ToApp::Picture { jpeg_b64: "AA==".into(), name: "Test".into() });
            connected.send_about("a1", ToApp::Helpers { helpers: vec![] });
            connected.send_about("a1", ToApp::Note { from: "A".into(), to: "*".into(), text: "Tax".into() });
            assert_eq!(connected.keeps_jobs, says.contains("keeps_jobs"));
            if says.contains("shows_chats") {
                assert!(connected.shows_chats);
                for expected in [r#"{"type":"writing","text":"Deneme","task":"a1"}"#, r#"{"type":"missed"}"#, r#"{"type":"heard","count":2}"#, r#"{"type":"picture","jpeg_b64":"AA==","name":"Test","task":"a1"}"#, r#"{"type":"helpers","helpers":[],"task":"a1"}"#, r#"{"type":"note","from":"A","to":"*","text":"Tax","task":"a1"}"#] {
                    assert_eq!(app.next_line().await.expect("a line").as_deref(), Some(expected));
                }
            }
            drop(connected);
            assert_eq!(app.next_line().await.expect("a line or the end").as_deref(), hears, "{says}");
            assert!(app.next_line().await.expect("the end").is_none());
        }
    }

    #[test]
    fn a_recount_and_its_answer_are_these_lines() {
        let line = r#"{"type":"recount","id":"a1","said":"saat kaç","told":"On.","steps":[{"at":1.2,"what":"Saat açılıyor"}]}"#;
        let request = crate::recount::Told { said: "saat kaç".into(), told: "On.".into(), steps: vec![crate::recount::Step { at: 1.2, what: "Saat açılıyor".into() }] };
        assert_eq!(serde_json::from_str::<FromApp>(line).expect("a line"), FromApp::Recount { id: "a1".into(), request });
        let answer = ToApp::Recounted { id: "a1".into(), moments: vec![crate::recount::Moment { at: 1.2, what: "Saat açıldı".into(), more: String::new() }] };
        assert_eq!(serde_json::to_string(&answer).expect("json"), r#"{"type":"recounted","id":"a1","moments":[{"at":1.2,"what":"Saat açıldı","more":""}]}"#);
    }

    #[tokio::test]
    async fn an_app_that_calls_is_greeted_and_hears_when_nobody_needs_it_any_more() {
        let key = [7; 32];
        let bell = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bound");
        let at = bell.local_addr().expect("bound");
        let mac = async { Companion::answer_with_floor(bell.accept().await.expect("called").0, &key, &MemoryFloor::default(), Arc::new(Some)).await };
        let (app, mut lines) = tokio::join!(mac, call(at, &key));
        assert_eq!(lines.next_line().await.expect("a line").as_deref(), Some(r#"{"type":"ready"}"#));
        let app = app.expect("our app");
        app.introduce(b"what lets one in");
        let line: serde_json::Value = serde_json::from_str(&lines.next_line().await.expect("a line").expect("the record")).expect("json");
        let locked = base64::engine::general_purpose::STANDARD.decode(line["record"].as_str().expect("text")).expect("base64");
        assert!(!locked.windows(4).any(|part| part == b"lets"));
        let opened = ChaCha20Poly1305::new((&app.seal).into()).decrypt(&Nonce::from(<[u8; 12]>::try_from(&locked[..12]).expect("a nonce")), &locked[12..]);
        assert_eq!(opened.as_deref(), Ok(&b"what lets one in"[..]));
        drop(app);
        assert_eq!(lines.next_line().await.expect("an end"), None);
    }

    /// What the app says to prove itself to a Mac that has come to it proves nothing in a call.
    #[tokio::test]
    async fn a_proof_from_the_other_door_is_not_believed_and_nobody_is_listened_to_for_ever() {
        let key = [7; 32];
        let bell = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bound");
        let at = bell.local_addr().expect("bound");
        let relayed = async {
            let mut other = BufReader::new(TcpStream::connect(at).await.expect("called"));
            other.write_all(b"{\"type\":\"hello\",\"nonce\":\"00ff\",\"is_paired\":true}\n").await.expect("said");
            let mut line = String::new();
            other.read_line(&mut line).await.expect("a greeting");
            let hello: serde_json::Value = serde_json::from_str(&line).expect("json");
            let passed_on = proof(&key, "app", hello["nonce"].as_str().expect("a nonce"));
            other.write_all(format!("{{\"type\":\"proof\",\"proof\":\"{passed_on}\"}}\n").as_bytes()).await.expect("said");
            other
        };
        let mac = async { Companion::answer_with_floor(bell.accept().await.expect("called").0, &key, &MemoryFloor::default(), Arc::new(Some)).await };
        let (app, mut other) = tokio::join!(mac, relayed);
        assert_eq!(app.err(), Some(Missing::Stranger));
        // and the line is closed on this side in both directions, so writing on fails
        let endless = async { while other.write_all(&[b'x'; 65_536]).await.is_ok() {} };
        tokio::time::timeout(std::time::Duration::from_secs(2), endless).await.expect("it was hung up on");
    }

    use tokio::io::DuplexStream;

    async fn read_secure(reader: &mut BufReader<DuplexStream>, records: &mut Records) -> serde_json::Value {
        let mut header = [0; 4];
        reader.read_exact(&mut header).await.expect("record header");
        let length = records.body_len(&header).expect("record length");
        let mut frame = header.to_vec();
        frame.resize(4 + length, 0);
        reader.read_exact(&mut frame[4..]).await.expect("record body");
        serde_json::from_slice(&records.open(&frame).expect("authenticated record")).expect("json")
    }

    /// The peer is in memory; no device, pairing store or real account is involved.
    async fn secure_peer_to_proof(stream: DuplexStream, key: &[u8; 32], context: &str, channel: Channel, valid_proof: bool) -> (BufReader<DuplexStream>, Records) {
        let mut peer = BufReader::new(stream);
        let app_nonce = [3; 16];
        let app_hex = hex(&app_nonce);
        let greeting = format!("{{\"type\":\"hello\",\"nonce\":\"{app_hex}\",\"is_paired\":true,\"orders\":[\"fixture\"],\"has_introduction\":true,\"secure_version\":1}}");
        peer.write_all(&greeting.as_bytes()[..9]).await.expect("fragment");
        tokio::task::yield_now().await;
        peer.write_all(&greeting.as_bytes()[9..]).await.expect("remainder");
        peer.write_all(b"\n").await.expect("newline");
        let mut line = Vec::new();
        peer.read_until(b'\n', &mut line).await.expect("greeting");
        let hello: serde_json::Value = serde_json::from_slice(&line).expect("json hello");
        assert_eq!(hello["secure_version"], 1);
        let mac_hex = hello["nonce"].as_str().expect("challenge");
        let mac_nonce: Vec<u8> = (0..mac_hex.len()).step_by(2).map(|i| u8::from_str_radix(&mac_hex[i..i+2],16).expect("hex nonce")).collect();
        let mac_nonce: [u8; 16] = mac_nonce.try_into().expect("16 bytes");
        let digest = hex(&Sha256::digest(greeting.as_bytes()));
        let peer_proof = |role: &str| {
            let context = format!("freefall/companion/v1/{context}/proof/{role}:{app_hex}:{mac_hex}:{digest}");
            let mut hmac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("fixture key");
            hmac.update(context.as_bytes());
            hex(&hmac.finalize().into_bytes())
        };
        assert_eq!(hello["proof"], peer_proof("mac"));
        let app_proof = if valid_proof { peer_proof("app") } else { "00".repeat(32) };
        let proof = format!("{{\"type\":\"proof\",\"proof\":\"{app_proof}\"}}\n");
        let mut records = Records::new(key, &app_nonce, &mac_nonce, channel, Side::App);
        // Proof and first record share one write, while the greeting and another record are fragmented.
        let mut final_bytes = proof.into_bytes();
        final_bytes.extend(records.seal(br#"{"type":"listening"}"#).expect("first record"));
        peer.write_all(&final_bytes).await.expect("proof and record");
        (peer, records)
    }

    async fn secure_peer(stream: DuplexStream, key: &[u8; 32], context: &str, channel: Channel) -> (BufReader<DuplexStream>, Records) {
        let (mut peer, mut records) = secure_peer_to_proof(stream, key, context, channel, true).await;
        let ready = read_secure(&mut peer, &mut records).await;
        assert_eq!(ready["type"], "ready");
        (peer, records)
    }

    async fn old_greeting(key: &[u8; 32], sides: &Sides, floor: &impl VersionFloor, is_paired: bool, expected: Result<(), Missing>) {
        let (mac, app) = tokio::io::duplex(8192);
        let peer = async {
            let mut app = BufReader::new(app);
            app.write_all(format!("{{\"type\":\"hello\",\"nonce\":\"00ff\",\"is_paired\":{is_paired}}}\n").as_bytes()).await.expect("legacy hello");
            let mut line = Vec::new();
            app.read_until(b'\n', &mut line).await.expect("legacy response");
            if expected.is_err() {
                assert!(line.is_empty(), "refused before replying");
                return;
            }
            let hello: serde_json::Value = serde_json::from_slice(&line).expect("legacy hello");
            assert!(hello["secure_version"].is_null());
            assert!(is_proof(key, sides.mac, "00ff", hello["proof"].as_str().expect("proof")));
            let app_proof = proof(key, sides.app, hello["nonce"].as_str().expect("nonce"));
            app.write_all(format!("{{\"type\":\"proof\",\"proof\":\"{app_proof}\"}}\n").as_bytes()).await.expect("legacy proof");
            line.clear();
            app.read_until(b'\n', &mut line).await.expect("legacy Ready");
            assert_eq!(line, b"{\"type\":\"ready\"}\n");
        };
        let (result, ()) = tokio::join!(Companion::meet(Box::new(mac), key, sides, floor, Arc::new(Some)), peer);
        assert_eq!(result.map(|_| ()), expected);
    }

    #[tokio::test]
    async fn protected_floor_follows_the_pairing_across_both_doors() {
        let trial = async {
            for (sides, other, context, channel) in [
                (&ENTERED, &CALLED, "entered", Channel::Entered),
                (&CALLED, &ENTERED, "called", Channel::Called),
            ] {
                let key = [7; 32];
                let floor = MemoryFloor::default();
                old_greeting(&key, other, &floor, true, Ok(())).await;
                assert_eq!(floor.requires(&key), Ok(false));

                // The first protected connection pins the version, and a protected reconnect through
                // the other door still works with the same already-pinned pairing.
                for (door, context, channel) in [(sides, context, channel), (other, other.channel.name(), other.channel)] {
                    let (mac, app) = tokio::io::duplex(8192);
                    let (connected, (_peer, _records)) = tokio::join!(Companion::meet(Box::new(mac), &key, door, &floor, Arc::new(Some)), secure_peer(app, &key, context, channel));
                    let mut connected = connected.expect("protected connection");
                    assert_eq!(floor.requires(&key), Ok(true));
                    assert_eq!(connected.incoming.recv().await, Some(FromApp::Listening));
                    drop(connected);
                    old_greeting(&key, other, &floor, true, Err(Missing::LegacyRefused)).await;
                }
                old_greeting(&key, sides, &floor, false, Err(Missing::LegacyRefused)).await;
                old_greeting(&[8; 32], other, &floor, true, Ok(())).await;
                assert_eq!(floor.requires(&[8; 32]), Ok(false));
                assert_eq!(floor.requires(&key), Ok(true));
            }
        };
        tokio::time::timeout(Duration::from_secs(2), trial).await.expect("bounded synthetic conversation");
    }

    #[test]
    fn cached_floor_remembers_only_durable_positive_for_its_pairing() {
        let key = [7; 32];
        let floor = PositiveFloor::new(key, MemoryFloor::default());
        assert_eq!(floor.requires(&key), Ok(false));
        assert_eq!(floor.requires(&key), Ok(false));
        assert_eq!(floor.store.reads.load(Ordering::Relaxed), 2);

        // The durable state may have changed since we last observed an unset marker.
        floor.store.pinned.lock().expect("test floor").insert(key.to_vec());
        assert_eq!(floor.requires(&key), Ok(true));
        assert_eq!(floor.requires(&key), Ok(true));
        assert_eq!(floor.keep(&key), Ok(()));
        assert_eq!(floor.store.reads.load(Ordering::Relaxed), 3);
        assert_eq!(floor.store.writes.load(Ordering::Relaxed), 0);
        assert_eq!(floor.requires(&[8; 32]), Err(FloorFailure::InvalidKey));
        assert_eq!(floor.keep(&[8; 32]), Err(FloorFailure::InvalidKey));
        assert_eq!(floor.store.reads.load(Ordering::Relaxed), 3);
        assert_eq!(floor.store.writes.load(Ordering::Relaxed), 0);

        // A fresh object recovers its own state from the durable backend.
        let same_pairing = PositiveFloor::new(key, floor.store);
        assert_eq!(same_pairing.requires(&key), Ok(true));
        assert_eq!(same_pairing.requires(&key), Ok(true));
        assert_eq!(same_pairing.keep(&key), Ok(()));
        assert_eq!(same_pairing.store.reads.load(Ordering::Relaxed), 4);
        assert_eq!(same_pairing.store.writes.load(Ordering::Relaxed), 0);
        let new_key = [8; 32];
        let different_pairing = PositiveFloor::new(new_key, same_pairing.store);
        assert_eq!(different_pairing.requires(&new_key), Ok(false));
        assert_eq!(different_pairing.store.reads.load(Ordering::Relaxed), 5);
    }

    #[test]
    fn failed_floor_operations_cannot_promote_the_cache() {
        let key = [7; 32];
        let floor = PositiveFloor::new(key, MemoryFloor { fail_write: true, ..MemoryFloor::default() });
        assert_eq!(floor.keep(&key), Err(FloorFailure::Keychain(-25308)));
        assert_eq!(floor.requires(&key), Ok(false));
        assert_eq!(floor.keep(&key), Err(FloorFailure::Keychain(-25308)));
        assert_eq!(floor.store.writes.load(Ordering::Relaxed), 2);

        let floor = PositiveFloor::new(key, MemoryFloor { fail_read: true, ..MemoryFloor::default() });
        for _ in 0..2 {
            assert_eq!(floor.requires(&key), Err(FloorFailure::Keychain(-25308)));
        }
        assert_eq!(floor.store.reads.load(Ordering::Relaxed), 2);

        // If a write took effect but reported an error, the next connection must
        // consult the durable marker before deciding anything about legacy admission.
        let floor = PositiveFloor::new(key, MemoryFloor { ambiguous_write: true, ..MemoryFloor::default() });
        assert_eq!(floor.keep(&key), Err(FloorFailure::Keychain(-25308)));
        assert_eq!(floor.store.reads.load(Ordering::Relaxed), 0);
        assert_eq!(floor.requires(&key), Ok(true));
        assert_eq!(floor.store.reads.load(Ordering::Relaxed), 1);
        assert_eq!(floor.keep(&key), Ok(()));
        assert_eq!(floor.store.writes.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn protected_reconnections_across_doors_do_not_reread_or_rewrite_the_floor() {
        let trial = async {
            let key = [7; 32];
            let floor = PositiveFloor::new(key, MemoryFloor::default());
            old_greeting(&key, &ENTERED, &floor, true, Ok(())).await;
            assert_eq!(floor.store.reads.load(Ordering::Relaxed), 2);
            for _ in 0..2 {
                for sides in [&CALLED, &ENTERED] {
                    let (mac, app) = tokio::io::duplex(8192);
                    let (connected, (_peer, _records)) = tokio::join!(
                        Companion::meet(Box::new(mac), &key, sides, &floor, Arc::new(Some)),
                        secure_peer(app, &key, sides.channel.name(), sides.channel)
                    );
                    let mut connected = connected.expect("protected connection");
                    assert_eq!(connected.incoming.recv().await, Some(FromApp::Listening));
                    drop(connected);
                    old_greeting(&key, sides, &floor, true, Err(Missing::LegacyRefused)).await;
                }
            }
            // Exactly two reads for the unset legacy admission and one for the
            // first protected greeting. Only that first greeting must keep the marker.
            assert_eq!(floor.store.reads.load(Ordering::Relaxed), 3);
            assert_eq!(floor.store.writes.load(Ordering::Relaxed), 1);
        };
        tokio::time::timeout(Duration::from_secs(2), trial).await.expect("bounded synthetic conversations");
    }

    #[tokio::test]
    async fn no_protected_ready_when_proof_or_floor_write_fails() {
        let trial = async {
            for valid_proof in [false, true] {
                let floor = MemoryFloor { fail_write: valid_proof, ..MemoryFloor::default() };
                let key = [7; 32];
                let (mac, app) = tokio::io::duplex(8192);
                let (connected, (mut peer, _records)) = tokio::join!(
                    Companion::meet(Box::new(mac), &key, &CALLED, &floor, Arc::new(Some)),
                    secure_peer_to_proof(app, &key, "called", Channel::Called, valid_proof)
                );
                assert_eq!(connected.err(), Some(if valid_proof { Missing::FloorUnavailable } else { Missing::Stranger }));
                assert!(peer.read_u8().await.is_err(), "no Ready or application record");
                assert_eq!(floor.requires(&key), Ok(false), "no floor without proof and successful storage");
            }
        };
        tokio::time::timeout(Duration::from_secs(2), trial).await.expect("bounded synthetic conversation");
    }

    #[tokio::test]
    async fn floor_read_failure_never_requests_pairing() {
        let floor = MemoryFloor { fail_read: true, ..MemoryFloor::default() };
        for version in ["", ",\"secure_version\":1"] {
            let (mac, mut app) = tokio::io::duplex(8192);
            app.write_all(format!("{{\"type\":\"hello\",\"nonce\":\"03030303030303030303030303030303\",\"is_paired\":false{version}}}\n").as_bytes()).await.expect("hello");
            let result = Companion::meet(Box::new(mac), &[7; 32], &ENTERED, &floor, Arc::new(Some)).await;
            assert_eq!(result.err(), Some(Missing::FloorUnavailable));
            assert!(app.read_u8().await.is_err(), "no handshake reply");
        }
        assert!(floor.pinned.lock().expect("test floor").is_empty());
    }

    #[tokio::test]
    async fn protected_connection_preserves_buffered_bytes_and_full_duplex_records() {
        let trial = async {
            for (sides, name, channel) in [(&ENTERED, "entered", Channel::Entered), (&CALLED, "called", Channel::Called)] {
                let key = [7; 32];
                let (mac, app) = tokio::io::duplex(8192);
                let floor = MemoryFloor::default();
                let (connected, (mut peer, mut records)) = tokio::join!(Companion::meet(Box::new(mac), &key, sides, &floor, Arc::new(Some)), secure_peer(app, &key, name, channel));
                let mut connected = connected.expect("mutual greeting");
                assert_eq!(connected.incoming.recv().await, Some(FromApp::Listening));
                assert_eq!(connected.orders, ["fixture"]);
                assert!(connected.has_introduction);

                let record = records.seal(br#"{"type":"ping"}"#).expect("ping");
                peer.write_all(&record[..2]).await.expect("fragment of header");
                connected.send_about("fixture", ToApp::Answer {text: "fixture answer".into()});
                let answer = read_secure(&mut peer, &mut records).await;
                assert_eq!(answer["type"], "answer");
                assert_eq!(answer["task"], "fixture");
                peer.write_all(&record[2..6]).await.expect("header and part of body");
                tokio::task::yield_now().await;
                peer.write_all(&record[6..]).await.expect("remaining body");
                assert_eq!(read_secure(&mut peer, &mut records).await["type"], "pong");
                // The first queued reply cannot fit in the duplex buffer. Drop the owner before
                // reading either accepted reply; ordinary local completion still drains them in order.
                let pending = "x".repeat(12_000);
                connected.send(ToApp::Answer {text: pending.clone()});
                connected.send_about("last", ToApp::Answer {text: "last reply".into()});
                tokio::task::yield_now().await;
                drop(connected);
                assert!(read_secure(&mut peer, &mut records).await["text"] == pending);
                assert_eq!(read_secure(&mut peer, &mut records).await["task"], "last");
                assert!(peer.read_u8().await.is_err(), "both halves end");
            }
        };
        tokio::time::timeout(Duration::from_secs(2), trial).await.expect("bounded synthetic conversation");
    }

    #[tokio::test]
    async fn unknown_authenticated_application_message_does_not_end_the_connection() {
        let trial = async {
            let key = [7; 32];
            let (mac, app) = tokio::io::duplex(8192);
            let floor = MemoryFloor::default();
            let (connected, (mut peer, mut records)) = tokio::join!(Companion::meet(Box::new(mac), &key, &CALLED, &floor, Arc::new(Some)), secure_peer(app, &key, "called", Channel::Called));
            let mut connected = connected.expect("mutual greeting");
            assert_eq!(connected.incoming.recv().await, Some(FromApp::Listening));
            let mut frames = records.seal(br#"{"type":"future_fixture"}"#).expect("unknown application type");
            frames.extend(records.seal(br#"{"type":"note","text":"fixture known"}"#).expect("known application type"));
            peer.write_all(&frames).await.expect("both authenticated records");
            assert_eq!(connected.incoming.recv().await, Some(FromApp::Note { text: "fixture known".into() }));
            peer.write_all(&records.seal(br#"{"type":"ping"}"#).expect("ping")).await.expect("ping record");
            assert_eq!(read_secure(&mut peer, &mut records).await["type"], "pong");
        };
        tokio::time::timeout(Duration::from_secs(2), trial).await.expect("bounded synthetic conversation");
    }

    #[tokio::test]
    async fn protected_record_failure_ends_the_connection_without_dispatching() {
        let trial = async {
            let key = [7; 32];
            let (mac, app) = tokio::io::duplex(8192);
            let floor = MemoryFloor::default();
            let (connected, (mut peer, mut records)) = tokio::join!(Companion::meet(Box::new(mac), &key, &CALLED, &floor, Arc::new(Some)), secure_peer(app, &key, "called", Channel::Called));
            let mut connected = connected.expect("mutual greeting");
            assert_eq!(connected.incoming.recv().await, Some(FromApp::Listening));
            let mut record = records.seal(br#"{"type":"listening"}"#).expect("test record");
            *record.last_mut().expect("tag") ^= 1;
            peer.write_all(&record).await.expect("invalid record");
            assert_eq!(connected.incoming.recv().await, None);
            assert!(peer.read_u8().await.is_err(), "failed authentication closes both halves");
        };
        tokio::time::timeout(Duration::from_secs(2), trial).await.expect("bounded synthetic conversation");
    }

    #[tokio::test]
    async fn greeting_rejects_oversize_and_invalid_versions_before_answering() {
        for size in [4096, 4097] {
            let (mut writer, reader) = tokio::io::duplex(8192);
            let mut input = vec![b' '; size];
            input.push(b'\n');
            writer.write_all(&input).await.expect("fixture");
            let line = newline(&mut BufReader::new(reader), LONGEST_GREETING).await;
            assert_eq!(line.map(|bytes| bytes.len()), (size == 4096).then_some(size));
        }
        for line in [
            format!("{{\"type\":\"hello\",\"nonce\":\"{}\",\"is_paired\":true}}\n", "0".repeat(4096)),
            r#"{"type":"hello","nonce":"03030303030303030303030303030303","is_paired":true,"secure_version":null}"#.to_owned() + "\n",
            r#"{"type":"hello","nonce":"03030303030303030303030303030303","is_paired":true,"secure_version":2}"#.to_owned() + "\n",
            r#"{"type":"hello","nonce":"03030303030303030303030303030303","is_paired":true,"secure_version":"1"}"#.to_owned() + "\n",
        ] {
            let (mac, mut app) = tokio::io::duplex(8192);
            app.write_all(line.as_bytes()).await.expect("greeting");
            let result = tokio::time::timeout(Duration::from_millis(100), Companion::meet(Box::new(mac), &[7; 32], &ENTERED, &MemoryFloor::default(), Arc::new(Some))).await.expect("immediate rejection");
            assert!(result.is_err());
            assert!(app.read_u8().await.is_err(), "rejected before responding");
        }
    }

    #[test]
    fn protected_proofs_and_ready_match_shared_handshake_vectors() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!("../../ios/Reflex/Tests/ReflexTests/Resources/secure_records.json")).expect("shared fixture");
        let text = |value: &serde_json::Value, field: &str| value[field].as_str().expect("fixture text").to_owned();
        let key_text = text(&fixture, "pair_key_hex");
        let key: [u8; 32] = (0..key_text.len()).step_by(2).map(|i| u8::from_str_radix(&key_text[i..i+2],16).expect("fixture hex")).collect::<Vec<_>>().try_into().expect("fixture key");
        let app = text(&fixture, "app_nonce_hex");
        let mac = text(&fixture, "mac_nonce_hex");
        let (app_nonce, mac_nonce) = (challenge(&app).expect("fixture nonce"), challenge(&mac).expect("fixture nonce"));
        let handshakes = fixture["handshakes"].as_array().expect("handshake fixtures");
        assert_eq!(handshakes.len(), 2);
        for case in handshakes {
            let channel = match text(case, "context").as_str() {
                "entered" => Channel::Entered,
                "called" => Channel::Called,
                _ => panic!("fixture context"),
            };
            let digest = hex(&Sha256::digest(text(case, "hello_json").as_bytes()));
            assert_eq!(digest, text(case, "hello_sha256_hex"));
            let transcript = format!("{app}:{mac}:{digest}");
            assert_eq!(proof(&key, &secure_role(channel, Side::Mac), &transcript), text(case, "mac_proof_hex"));
            assert_eq!(proof(&key, &secure_role(channel, Side::App), &transcript), text(case, "app_proof_hex"));
            let mut records = Records::new(&key, &app_nonce, &mac_nonce, channel, Side::Mac);
            let frame = records.seal(&serde_json::to_vec(&ToApp::Ready).expect("Ready JSON")).expect("Ready record");
            assert_eq!(hex(&frame), text(case, "ready_frame_hex"));
        }
    }

    /// Legacy proof stays bound to its side, nonce and pairing key.
    #[test]
    fn a_proof_holds_for_one_side_and_one_nonce_only() {
        let key = [7; 32];
        let made = proof(&key, "mac", "00ff");
        assert_eq!(made, "5af661d9b145752326bbbd2eefdf356d4f4bc418cab3024bcf084c41cb52879d");
        assert!(is_proof(&key, "mac", "00ff", &made));
        assert!(!is_proof(&key, "app", "00ff", &made));
        assert!(!is_proof(&key, "mac", "00fe", &made));
        assert!(!is_proof(&[8; 32], "mac", "00ff", &made));
        assert!(!is_proof(&key, "mac", "00ff", ""));
    }
}
