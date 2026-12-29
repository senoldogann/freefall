//! The agent inside the app of the phone (`freefall::here`), one request at a time, and the voice (`../voice`) beside it. Swift reaches it through
//! the C calls at the end; `include/freefall_here.h` describes them.

mod thinkers;

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use freefall::agent::Outcome;
use freefall::along::{self, FromMac, Gathered, Gathering, Piece, Took, Went};
use freefall::brain::{Brain, Endpoint, Thinker};
use freefall::bridge::BridgeReply;
use freefall::companion::{FromApp, ToApp};
use freefall::core::action::{self, Action};
use freefall::core::atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::fact::{self, Fact};
use freefall::core::forget::{self, Command};
use freefall::core::guard::Mode;
use freefall::core::habit::Habit;
use freefall::core::page::{self, Correction, Forgotten, Thing};
use freefall::core::prompt;
use freefall::core::usage::Diary;
use freefall::here::speaking::{self, Seen};
use freefall::here::{self, Line, Minds, Remembering, Shelf, Wish};
use freefall::jobs::Lasting;
use freefall::keeper;
use freefall::seal::Seal;
use freefall::store::{self, Facts, Habits, Jobs, Keep, Maps, Passing, StoreError};
use freefall::{memory, teacher};
use jiff::civil::DateTime;
use tokio::sync::mpsc::{self, UnboundedSender};
use tracing::{info, warn};

use thinkers::{Thinkers, Watched};

pub use freefall_voice::*;

type Tell = extern "C" fn(*const c_char, *mut c_void);

const BROKE: &str = "Bir aksilik oldu, iş yarım kalmış olabilir.";

/// One request, as the app has it.
#[derive(serde::Deserialize)]
struct Request {
    id: String,
    words: String,
    is_called: bool,
    by_phrase: bool,
    mode: Mode,
    /// All apps of the phone, as the tunnel tells them (`BridgeReply::Apps`).
    apps: Vec<App>,
    /// What the clock of the phone shows its owner.
    local_time: DateTime,
    /// Where a made-up model of a test answers for nothing. Everything but this very device is refused.
    rehearsed_model: Option<String>,
    /// Whom the owner chose to think with a key of his (`freefall_here_key`).
    thinker: Option<thinkers::Choice>,
    /// The page that was read while he spoke, as the tunnel told it, and how many milliseconds ago that began.
    seen: Option<BridgeReply>,
    seen_ms: Option<u64>,
}

/// A sentence that is still being said.
#[derive(serde::Deserialize)]
struct Hearing {
    words: String,
    mode: Mode,
    apps: Vec<App>,
    seen: Option<BridgeReply>,
    seen_ms: Option<u64>,
    /// So many milliseconds ago the last look began, whatever came of it.
    looked_ms: Option<u64>,
    /// The app that was opened for this sentence.
    opened: Option<String>,
}

/// Without its age nobody knows whether he still looks at it.
fn seen(reply: Option<BridgeReply>, ms: Option<u64>) -> Option<Seen> {
    reply.zip(ms).map(|(reply, ms)| Seen { reply, age: Duration::from_millis(ms) })
}

/// Where the lines go. Swift promises that the context may be used from any thread until the last line.
#[derive(Clone, Copy)]
struct Listener(Tell, *mut c_void);

// SAFETY: see above; `include/freefall_here.h` says so, too.
unsafe impl Send for Listener {}

impl Listener {
    /// On the way. The last line comes from `end` alone: with it Swift gives up the context, and anything after it would use what is gone.
    fn tell(self, message: &ToApp) {
        if !is_last(message)
            && let Ok(line) = serde_json::to_string(message)
        {
            self.say(&line);
        }
    }

    /// Once, whatever came of it. A line that could not be written would leave the owner waiting for ever.
    fn end(self, message: Option<&ToApp>) {
        let line = message.filter(|message| is_last(message)).and_then(|message| serde_json::to_string(message).ok());
        self.say(&line.unwrap_or_else(|| format!(r#"{{"type":"failed","text":"{BROKE}"}}"#)));
    }

    fn say(self, line: &str) {
        let line = CString::new(line.replace('\0', " ")).unwrap_or_default();
        (self.0)(line.as_ptr(), self.1);
    }
}

fn is_last(message: &ToApp) -> bool {
    matches!(message, ToApp::Done { .. } | ToApp::Answer { .. } | ToApp::Failed { .. })
}

/// To the request that is being done.
static OPEN: Mutex<Option<UnboundedSender<FromApp>>> = Mutex::new(None);

fn open() -> std::sync::MutexGuard<'static, Option<UnboundedSender<FromApp>>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The book between requests. `Held` while one request is done: that request has taken the jobs out, and another `open` must wait for its last line.
enum Slot {
    Empty,
    Loaded(Jobs),
    Held,
}

static BOOK: Mutex<Slot> = Mutex::new(Slot::Empty);

fn book() -> std::sync::MutexGuard<'static, Slot> {
    BOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where everything lies, and what it is sealed with, once the app has told.
static PLACE: Mutex<Option<(PathBuf, Seal)>> = Mutex::new(None);

/// What a Mac is sending.
static COMING: Mutex<Gathering> = Mutex::new(Gathering::new());

/// Puts the book back if a request ends, also when it ends through a caught panic.
struct BookGuard(Option<Jobs>);

impl Drop for BookGuard {
    fn drop(&mut self) {
        let mut slot = book();
        *slot = match self.0.take() {
            Some(jobs) => Slot::Loaded(jobs),
            None => Slot::Empty,
        };
    }
}

/// A word of a fixed list for a book that did not open, never the text of an error.
fn reason(error: &StoreError) -> &'static str {
    match error {
        StoreError::Sealed { .. } => "sealed",
        StoreError::Damaged { .. } => "damaged",
        StoreError::File { .. } => "file",
        StoreError::Key(_) | StoreError::PairKey | StoreError::PairVersion => "key",
        StoreError::Layout(_) | StoreError::Keychain(_) => "other",
    }
}

/// The room this thread has: a request that became a job runs agent after agent inside it, and in a test build that does not fit in
/// the stack a thread gets by itself. A release build needs far less; the test build needs more than eight megabytes.
const AGENT_STACK: usize = 16 * 1024 * 1024;

/// Since the phone was started, also while it slept.
fn clock() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `time` lives until it returns, and this clock is always there.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &raw mut time) };
    Duration::new(u64::try_from(time.tv_sec).unwrap_or(0), u32::try_from(time.tv_nsec).unwrap_or(0))
}

/// Only a model on this very device, with nothing but a port behind it.
fn is_here(address: &str) -> bool {
    address.strip_prefix("http://127.0.0.1:").is_some_and(|rest| rest.split_once('/').map_or(rest, |(port, _)| port).parse::<u16>().is_ok())
}

/// Whoever thinks for this request, and with a key also who made him. `None` if it cannot be begun.
struct Thinking {
    brain: Watched,
    thinkers: Option<Thinkers>,
    /// The same mind and purse, for what the request leaves to teach.
    teacher: Option<Thinker>,
}

fn mind(request: &Request, catalog: &Catalog, habits: Option<&[Habit]>) -> Option<Thinking> {
    // a test that names a made-up model must never reach a real one
    if request.thinker.is_some() && request.rehearsed_model.is_some() {
        return None;
    }
    if let Some(thinkers) = request.thinker.as_ref().and_then(Thinkers::new) {
        let teacher = thinkers.thinker();
        return Some(Thinking { brain: thinkers.mind(), thinkers: Some(thinkers), teacher: Some(teacher) });
    }
    let (brain, teacher) = match &request.rehearsed_model {
        Some(address) if is_here(address) => {
            let endpoint = Endpoint { base: address.clone(), key: None, model: "rehearsed".into(), takes_effort: false };
            let thinker = Thinker::Other(endpoint);
            (Some(Brain::start(&thinker, &prompt::SYSTEM)), Some(thinker))
        }
        Some(_) => (None, None),
        None => {
            let known = request.is_called && here::known_with(habits.unwrap_or(&[]), &request.words, request.mode, catalog).is_some();
            (known.then(|| Brain::Nobody { why: "nobody thinks on the phone yet".into() }), None)
        }
    };
    brain.map(|brain| Thinking { brain: Watched::without_key(brain), thinkers: None, teacher })
}

/// # Safety
/// `folder` ends with a zero and is UTF-8; `key` points to `key_length` readable bytes and lives until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_open(folder: *const c_char, key: *const u8, key_length: usize) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if folder.is_null() || key.is_null() || key_length != 32 {
            return false;
        }
        // SAFETY: both pointers were checked, and the caller keeps them readable until this returns.
        let Ok(folder) = (unsafe { CStr::from_ptr(folder) }).to_str() else { return false };
        // SAFETY: `key` has 32 readable bytes. They are copied at once and never kept, logged or written out.
        let bytes = unsafe { std::slice::from_raw_parts(key, key_length) };
        let Ok(secret) = <[u8; 32]>::try_from(bytes) else { return false };
        let mut slot = book();
        if matches!(&*slot, Slot::Held) {
            return false;
        }
        let (folder, seal) = (Path::new(folder), Seal::new(&secret));
        thinkers::open_till(folder, &seal);
        *PLACE.lock().unwrap_or_else(PoisonError::into_inner) = Some((folder.to_owned(), seal.clone()));
        let opened = Jobs::load_from(folder, &seal).and_then(|jobs| {
            Habits::load_from(folder, &seal)?;
            Facts::load_from(folder, &seal)?;
            Ok(jobs)
        });
        match opened {
            Ok(jobs) => {
                *slot = Slot::Loaded(jobs);
                true
            }
            Err(error) => {
                warn!(reason = reason(&error), "the book did not open");
                // A book that cannot be read is left on disk, and no request may use one that did not open.
                *slot = Slot::Empty;
                false
            }
        }
    }))
    .unwrap_or(false)
}

/// Joins what a Mac has sent with what is here. Nothing else opens or writes the files meanwhile; a request that is under way holds only the jobs, which are not among them.
fn take_in(package: &along::Package) -> Option<Vec<String>> {
    let _book = book();
    let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((folder, seal)) = place.as_ref() else {
        warn!(reason = "not_open", "what the Mac has learned is not taken");
        return None;
    };
    let left = along::take_in(folder, seal, package);
    left.inspect(|left| info!(?left, "what the Mac has learned is here")).inspect_err(|error| warn!(reason = reason(error), "what the Mac has learned is not taken")).ok()
}

/// Whether nothing of what was ever learned is left on the phone, also of what is only on its way.
fn let_go() -> bool {
    catch_unwind(|| {
        *COMING.lock().unwrap_or_else(PoisonError::into_inner) = Gathering::new();
        let _book = book();
        let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((folder, _)) = place.as_ref() else { return false };
        store::forget_everything(folder).inspect(|()| info!("everything is forgotten")).inspect_err(|error| warn!(reason = reason(error), "not everything is forgotten")).is_ok()
    })
    .unwrap_or(false)
}

/// Teaches what a finished request leaves behind, after its last line, in the mind and purse that did it. It holds no lock while it asks.
async fn learn_after(folder: PathBuf, seal: Seal, finished: here::Finished, thinker: Option<Thinker>) {
    if finished.pattern.is_none() && finished.report.thoughts == 0 {
        return;
    }
    // first keep how the habit that was used fared, reading the file again under the book's lock
    let broken = {
        let _book = book();
        let mut habits = match Habits::load_from(&folder, &seal) {
            Ok(habits) => habits,
            Err(error) => return warn!(reason = reason(&error), "habits did not open"),
        };
        if let Some(pattern) = finished.pattern.as_deref()
            && let Err(error) = habits.use_one(pattern, !finished.report.is_out_of_date, finished.when)
        {
            return warn!(reason = reason(&error), "the habit's use is not kept");
        }
        finished.pattern.as_deref().and_then(|pattern| habits.all().iter().find(|habit| habit.pattern == pattern).cloned())
    };
    let is_cut = finished.broken.as_ref().is_some_and(|habit| habit.is_cut);
    let is_new = finished.pattern.is_none() || finished.report.is_out_of_date || (is_cut && finished.report.gap.is_none());
    if !(is_new && finished.is_heard && finished.report.thoughts > 0) {
        return;
    }
    // an answer alone is not a way to do again
    if matches!(finished.report.outcome, Outcome::Answer(_))
        && finished.report.way.iter().all(|line| matches!(action::parse(line), Ok(Action::Answer(_))))
    {
        return;
    }
    let Some(thinker) = thinker else { return };
    // no talk before yet, so nothing can have just been heard in a way that makes it another one
    let ready = match teacher::ready(&finished.said, &finished.report, memory::is_telling(&finished.said), false) {
        Ok(ready) => ready,
        Err(why) => return info!(why = why.kind(), "nothing learned"),
    };
    let learned = match teacher::lesson(&thinker, &finished.said, &[], &[], &ready, broken.as_ref()).await {
        Ok(learned) => learned,
        Err(error) => return warn!(%error, "the teacher failed"),
    };
    let (pattern, stretch) = match learned {
        Ok(learned) => learned,
        Err(why) => return info!(why = why.kind(), "nothing learned"),
    };
    // the file may have changed while the teacher thought, so read it again before writing
    let _book = book();
    let mut habits = match Habits::load_from(&folder, &seal) {
        Ok(habits) => habits,
        Err(error) => return warn!(reason = reason(&error), "the learned habit is not written"),
    };
    let written = if stretch.is_cut { habits.learn_so_far(&pattern, stretch.lines, finished.when) } else { habits.learn(&pattern, stretch.lines, finished.when) };
    if let Err(error) = written {
        warn!(reason = reason(&error), "the learned habit is not written");
    }
}

/// The facts he has said just now, for "bunu unut", until another thing is learned.
static FRESH: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The book's memory for the app, as `here::Remembering`: each call takes the lock of the book, reads the files again
/// and writes only through `Facts`, `Habits` and `Maps`. It never touches the diary or `taken`, and never recounts.
struct AppBook {
    folder: PathBuf,
    seal: Seal,
    forgotten: Option<Forgotten>,
}

impl AppBook {
    fn stores(&self) -> Result<(Facts, Habits, Maps), StoreError> {
        Ok((Facts::load_from(&self.folder, &self.seal)?, Habits::load_from(&self.folder, &self.seal)?, Maps::load_from(&self.folder, &self.seal)?))
    }
}

impl Remembering for AppBook {
    fn welcome(&mut self, catalog: &Catalog, today: jiff::civil::Date) -> Result<Option<ToApp>, StoreError> {
        let _book = book();
        let (facts, habits, maps) = self.stores()?;
        let forgotten = self.forgotten.take();
        let rows = page::page(facts.now(), habits.all(), &[], maps.now(), &Diary::default(), catalog, today);
        if rows.rows.is_empty() && forgotten.is_none() {
            return Ok(None);
        }
        Ok(Some(ToApp::Memory { page: rows, forgotten }))
    }

    fn correct(&mut self, correction: &Correction, catalog: &Catalog, today: jiff::civil::Date) -> Result<Option<ToApp>, StoreError> {
        let _book = book();
        let (mut facts, mut habits, mut maps) = self.stores()?;
        let thing = match correction {
            Correction::Forget { id } | Correction::Change { id, .. } | Correction::Lock { id, .. } => Thing::read(id),
            Correction::ForgetEverything => None,
        };
        let mut changed = true;
        let after = match (correction, thing) {
            (Correction::Forget { .. }, Some(Thing::Fact(id))) => {
                let forgotten = keeper::words_of(&facts.now().facts, &[id], today);
                self.forgotten = Some(forgotten);
                Some(fact::forgotten(facts.now(), &[id], today))
            }
            (Correction::Forget { .. }, Some(Thing::Habit(pattern))) => {
                habits.forget(&pattern)?;
                None
            }
            (Correction::Forget { .. }, Some(Thing::Map(app))) => {
                maps.forget(atlas::forgotten(maps.now(), &app))?;
                None
            }
            (Correction::ForgetEverything, None) => {
                let ids: Vec<u32> = facts.now().facts.iter().map(|fact| fact.id).collect();
                habits.keep(Vec::new())?;
                maps.forget(atlas::Atlas::default())?;
                self.forgotten = Some(Forgotten { words: Vec::new(), is_everything: true });
                Some(fact::forgotten(facts.now(), &ids, today))
            }
            (Correction::Change { text, .. }, Some(Thing::Fact(id))) => {
                let text = text.trim();
                let is_allowed = facts.now().facts.iter().any(|fact| fact.id == id && fact::is_live(fact, today) && fact.text != text) && !text.is_empty() && !fact::is_secret(text, facts.now().facts.iter().find(|fact| fact.id == id).and_then(|fact| fact.slot.as_deref()));
                changed = is_allowed;
                is_allowed.then(|| fact::changed(facts.now(), id, text, today))
            }
            (Correction::Lock { is_locked, .. }, Some(Thing::Fact(id))) => {
                Some(fact::locked(facts.now(), id, *is_locked))
            }
            _ => {
                changed = false;
                None
            }
        };
        if let Some(after) = after {
            keeper::change_stores(&mut facts, &mut habits, &mut maps, after, today)?;
        } else if !changed {
            return Ok(None);
        }
        let rows = page::page(facts.now(), habits.all(), &[], maps.now(), &Diary::default(), catalog, today);
        Ok(Some(ToApp::Memory { page: rows, forgotten: self.forgotten.take() }))
    }

    fn command(&mut self, said: &str, catalog: &Catalog, today: jiff::civil::Date) -> Result<Option<Vec<ToApp>>, StoreError> {
        let _book = book();
        let (mut facts, mut habits, mut maps) = self.stores()?;
        let Some(command) = forget::command(said, &facts.now().facts, today) else { return Ok(None) };
        let (ids, forgotten) = match command {
            Command::Show => {
                let rows = page::page(facts.now(), habits.all(), &[], maps.now(), &Diary::default(), catalog, today);
                return Ok(Some(vec![ToApp::Memory { page: rows, forgotten: None }, ToApp::Done { text: "Tamam.".into() }]));
            }
            Command::ForgetThis => {
                let ids = std::mem::take(&mut *FRESH.lock().unwrap_or_else(PoisonError::into_inner));
                let forgotten = keeper::words_of(&facts.now().facts, &ids, today);
                (ids, Some(forgotten))
            }
            Command::Forget(ids) => {
                let forgotten = keeper::words_of(&facts.now().facts, &ids, today);
                (ids, Some(forgotten))
            }
            Command::ForgetEverything => {
                let ids: Vec<u32> = facts.now().facts.iter().map(|fact| fact.id).collect();
                habits.keep(Vec::new())?;
                maps.forget(atlas::Atlas::default())?;
                (ids, Some(Forgotten { words: Vec::new(), is_everything: true }))
            }
        };
        let memory = fact::forgotten(facts.now(), &ids, today);
        keeper::change_stores(&mut facts, &mut habits, &mut maps, memory, today)?;
        let rows = page::page(facts.now(), habits.all(), &[], maps.now(), &Diary::default(), catalog, today);
        Ok(Some(vec![ToApp::Memory { page: rows, forgotten }, ToApp::Done { text: "Tamam.".into() }]))
    }
}

/// Asks what he has just said about himself, and writes it, reading the file again under the lock after the model has
/// answered. Returns the facts learned in this turn.
async fn learn_memory(folder: &Path, seal: &Seal, said: &str, thinker: &Thinker, today: jiff::civil::Date) -> Vec<u32> {
    let known = {
        let _book = book();
        match Facts::load_from(folder, seal) {
            Ok(facts) => facts.now().facts.clone(),
            Err(error) => {
                warn!(reason = reason(&error), "the memory did not open");
                return Vec::new();
            }
        }
    };
    let talk = [memory::Turn { said: said.to_owned(), result: "Answered.".into(), written: Vec::new(), approved: Vec::new() }];
    let refs: Vec<&Fact> = known.iter().collect();
    let lesson = match memory::learn(thinker, &talk, &refs, today).await {
        Ok(lesson) => lesson,
        Err(error) => {
            warn!(%error, "what he said about himself was not understood");
            return Vec::new();
        }
    };
    let _book = book();
    let (mut facts, mut habits, mut maps) = match (Facts::load_from(folder, seal), Habits::load_from(folder, seal), Maps::load_from(folder, seal)) {
        (Ok(facts), Ok(habits), Ok(maps)) => (facts, habits, maps),
        (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
            warn!(reason = reason(&error), "the memory is not kept");
            return Vec::new();
        }
    };
    let taken = keeper::lesson_taken(facts.now(), &[], &lesson, today);
    if let Err(error) = keeper::change_stores(&mut facts, &mut habits, &mut maps, taken.memory, today) {
        warn!(reason = reason(&error), "the memory is not kept");
        return Vec::new();
    }
    if !taken.added.is_empty() {
        *FRESH.lock().unwrap_or_else(PoisonError::into_inner) = taken.added.clone();
    }
    taken.added
}

/// What to answer to a piece.
fn take(piece: Piece) -> Took {
    let mut took = piece.answer(Went::Refused);
    // whatever goes wrong with it, the Mac hears it at once and does not wait
    let went = catch_unwind(AssertUnwindSafe(|| {
        let gathered = COMING.lock().unwrap_or_else(PoisonError::into_inner).add(piece);
        match gathered {
            Gathered::NotYet => (Went::Next, Vec::new()),
            Gathered::Whole(package) => take_in(&package).map_or((Went::Refused, Vec::new()), |left| (Went::Kept, left)),
            Gathered::Broken => (Went::Refused, Vec::new()),
        }
    }));
    (took.went, took.left) = went.unwrap_or((Went::Refused, Vec::new()));
    took
}

fn begin(request: Request, listener: Listener) -> bool {
    if !freefall::clock::shows(request.local_time) {
        warn!("the clock of the app is in no time zone");
        return false;
    }
    let catalog = Catalog::new(request.apps.clone());
    let today = freefall::clock::now().date();
    let (say, mut incoming) = mpsc::unbounded_channel();
    let (held, habits, facts, thinking, place) = {
        let mut open = open();
        // its receiver is gone as soon as the last request is over
        if open.as_ref().is_some_and(|open| !open.is_closed()) {
            return false;
        }
        let mut slot = book();
        if matches!(&*slot, Slot::Held) {
            return false;
        }
        let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // the book must still open now; if its habits no longer do, the request may go on without them, but learns nothing
        let habits = match &*slot {
            Slot::Loaded(_) => place.as_ref().map(|(folder, seal)| match Habits::load_from(folder, seal) {
                Ok(habits) => Some(habits.all().to_vec()),
                Err(error) => {
                    warn!(reason = reason(&error), "habits did not open");
                    None
                }
            }).unwrap_or(None),
            Slot::Empty | Slot::Held => None,
        };
        let facts = match &*slot {
            Slot::Loaded(_) => place.as_ref().map(|(folder, seal)| match Facts::load_from(folder, seal) {
                Ok(facts) => facts.now().facts.clone(),
                Err(error) => {
                    warn!(reason = reason(&error), "facts did not open");
                    Vec::new()
                }
            }).unwrap_or_default(),
            Slot::Empty | Slot::Held => Vec::new(),
        };
        let Some(thinking) = mind(&request, &catalog, habits.as_deref()) else { return false };
        let held = match std::mem::replace(&mut *slot, Slot::Held) {
            Slot::Loaded(jobs) => Some(jobs),
            Slot::Empty => None,
            Slot::Held => return false,
        };
        *open = Some(say);
        (held, habits, facts, thinking, place)
    };
    if held.is_none() {
        warn!(reason = "not_open", "the book is not open");
    }
    let Thinking { brain, thinkers, teacher } = thinking;
    let is_command = forget::command(&request.words, &facts, today).is_some();
    let guard = BookGuard(held);
    let done = std::thread::Builder::new().name("agent".into()).stack_size(AGENT_STACK).spawn(move || {
        let mut held = guard;
        // kept here, not inside the closure of the maker, so that whatever is left of him is dropped with the runtime entered
        let mut brain = Some(brain);
        let carried = catch_unwind(AssertUnwindSafe(|| {
            Some(thinkers::runtime()?.block_on(async {
                let (outgoing, mut lines) = mpsc::unbounded_channel();
                if !is_command
                    && (memory::is_telling(&request.words) || memory::is_forgetting(&request.words))
                    && let Some((folder, seal)) = place.as_ref()
                    && let Some(thinker) = teacher.as_ref()
                {
                    let _ = learn_memory(folder, seal, &request.words, thinker, today).await;
                }
                let mut app_book = place.as_ref().map(|(folder, seal)| AppBook { folder: folder.clone(), seal: seal.clone(), forgotten: None });
                let wish = Wish { id: &request.id, words: &request.words, is_called: request.is_called, by_phrase: request.by_phrase, seen: seen(request.seen, request.seen_ms) };
                let mut passing = Passing::default();
                let shelf = match held.0.as_mut() {
                    Some(jobs) => Shelf { jobs: jobs as &mut dyn Keep, lasting: Lasting::Kept },
                    None => Shelf { jobs: &mut passing, lasting: Lasting::Lost },
                };
                // the first mind was made before we answered true; each part after it gets a fresh one, out of the same purse and the same till
                let mut maker = || brain.take().or_else(|| thinkers.as_ref().map(Thinkers::mind));
                let mut judge = thinkers.as_ref().and_then(Thinkers::judge);
                let minds = Minds { mind: &mut maker, judge: judge.as_mut(), web: thinkers.as_ref().and_then(Thinkers::web) };
                // on the heap: the whole request, with what it keeps, does not fit on the stack of this thread
                let memory = app_book.as_mut().map(|book| book as &mut dyn Remembering);
                let mut work = Box::pin(here::carry_out_with_memory(&wish, request.mode, &catalog, minds, shelf, Line { incoming: &mut incoming, outgoing: &outgoing }, &clock, habits.as_deref(), Some(&facts), memory));
                let carried = loop {
                    tokio::select! {
                        biased;
                        Some(message) = lines.recv() => listener.tell(&message),
                        carried = &mut work => break carried,
                    }
                };
                while let Ok(message) = lines.try_recv() {
                    listener.tell(&message);
                }
                carried
            }))
        }));
        let carried = carried.ok().flatten();
        // the book is back before the app may begin the next request with the last line
        drop(held);
        // whoever hears the last line may begin the next request at once
        incoming.close();
        listener.end(carried.as_ref().map(|carried| &carried.last));
        // what the thinking cost is heard to its end in there, and what the request leaves to learn goes on without waiting
        let _runtime = thinkers::runtime().map(tokio::runtime::Runtime::enter);
        if let Some((folder, seal)) = place
            && let Some(finished) = carried.and_then(|carried| carried.finished)
            && let Some(runtime) = thinkers::runtime()
        {
            runtime.spawn(learn_after(folder, seal, finished, teacher));
        }
        drop(brain);
    });
    done.is_ok()
}

/// # Safety
/// `provider` is null or ends with a zero; `key` is null or points to `length` readable bytes. Both live until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_key(provider: *const c_char, key: *const u8, length: usize) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if length == 0 {
            thinkers::keep_key(None, None);
            return true;
        }
        if provider.is_null() || key.is_null() {
            return thinkers::keep_key(None, None);
        }
        // SAFETY: both pointers were checked, and the caller keeps them readable until this returns.
        let (provider, bytes) = unsafe { (CStr::from_ptr(provider), std::slice::from_raw_parts(key, length)) };
        thinkers::keep_key(provider.to_str().ok(), std::str::from_utf8(bytes).ok())
    }))
    .unwrap_or(false)
}

/// # Safety
/// `provider` ends with a zero; `key` points to `length` readable bytes. Both live until this returns. `tell` can be called with `context` from any thread
/// until its one line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_models(provider: *const c_char, key: *const u8, length: usize, tell: Tell, context: *mut c_void) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if provider.is_null() {
            return false;
        }
        // SAFETY: both pointers were checked, and the caller keeps them readable until this returns. An empty field may come without a place.
        let (provider, bytes) = unsafe { (CStr::from_ptr(provider), if key.is_null() { &[] } else { std::slice::from_raw_parts(key, length) }) };
        let listener = Listener(tell, context);
        provider.to_str().is_ok_and(|provider| thinkers::check_key(provider, std::str::from_utf8(bytes).ok(), None, move |line| listener.say(line)))
    }))
    .unwrap_or(false)
}

/// # Safety
/// `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_trouble(tell: Tell, context: *mut c_void) -> bool {
    catch_unwind(AssertUnwindSafe(|| thinkers::trouble().map(|line| Listener(tell, context).say(&line)).is_some())).unwrap_or(false)
}

/// Returns at once.
#[unsafe(no_mangle)]
pub extern "C" fn freefall_here_dial() -> bool {
    catch_unwind(thinkers::dial).unwrap_or(false)
}

/// Whole cents of today, or -1.
#[unsafe(no_mangle)]
pub extern "C" fn freefall_here_spent() -> i64 {
    catch_unwind(|| thinkers::spent_cents().and_then(|cents| i64::try_from(cents).ok()).unwrap_or(-1)).unwrap_or(-1)
}

/// # Safety
/// `request` ends with a zero; `tell` can be called with `context` from any thread until the last line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_begin(request: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let request = unsafe { CStr::from_ptr(request) };
    // a panic must not run into Swift: it would end the app
    catch_unwind(AssertUnwindSafe(|| serde_json::from_slice(request.to_bytes()).is_ok_and(|request| begin(request, Listener(tell, context))))).unwrap_or(false)
}

/// # Safety
/// `hearing` ends with a zero; `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_ahead(hearing: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let hearing = unsafe { CStr::from_ptr(hearing) };
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(Hearing { words, mode, apps, seen: reply, seen_ms, looked_ms, opened }) = serde_json::from_slice(hearing.to_bytes()) else { return false };
        let seen = seen(reply, seen_ms);
        let hearing = speaking::Hearing { words: &words, mode, seen: seen.as_ref(), since_look: looked_ms.map(Duration::from_millis), opened: opened.as_deref() };
        let Ok(line) = serde_json::to_string(&speaking::next(&hearing, &Catalog::new(apps))) else { return false };
        Listener(tell, context).say(&line);
        true
    }))
    .unwrap_or(false)
}

/// # Safety
/// `line` ends with a zero; `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_learned(line: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let line = unsafe { CStr::from_ptr(line) };
    catch_unwind(AssertUnwindSafe(|| {
        let answer = match serde_json::from_slice(line.to_bytes()) {
            Ok(FromMac::Along(piece)) => take(piece).line(),
            Ok(FromMac::LetGo) => along::has_let_go(let_go()),
            Err(_) => return false,
        };
        Listener(tell, context).say(&answer);
        true
    }))
    .unwrap_or(false)
}

/// # Safety
/// `line` ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_hear(line: *const c_char) -> bool {
    // SAFETY: see above.
    let line = unsafe { CStr::from_ptr(line) };
    let Ok(message) = serde_json::from_slice::<FromApp>(line.to_bytes()) else { return false };
    open().as_ref().is_some_and(|open| open.send(message).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use freefall::consent::Inquiry;
    use freefall::core::job::Job;
    use freefall::core::ledger::{Entry, State, Step};
    use freefall::core::screen::Screen;
    use freefall::jobs;
    use serde_json::Value;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    const ALARM: &str = "Sabah yediye alarm kur";
    const ALARM_LINE: &str = "alarm \"06:41\"";

    static SERIAL: Mutex<()> = Mutex::new(());
    static FOLDERS: AtomicU64 = AtomicU64::new(0);

    fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn temp_folder() -> PathBuf {
        let number = FOLDERS.fetch_add(1, Ordering::SeqCst);
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
        let folder = std::env::temp_dir().join(format!("freefall-engine-{}-{time}-{number}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    extern "C" fn keep(line: *const c_char, context: *mut c_void) {
        // SAFETY: the sender lives as long as the test, and lines come one after the other.
        let (told, line) = unsafe { (&*context.cast::<std::sync::mpsc::Sender<String>>(), CStr::from_ptr(line)) };
        told.send(line.to_string_lossy().into_owned()).expect("the test listens");
    }

    fn request(words: &str, local_time: DateTime, model: Option<&str>) -> String {
        serde_json::json!({ "id": "a1", "words": words, "is_called": true, "by_phrase": false, "mode": "smart", "local_time": local_time, "rehearsed_model": model,
            "apps": [{ "bundle_id": "com.apple.Preferences", "name": "Settings", "schemes": [] }] }).to_string()
    }

    fn task(id: &str, words: &str, model: Option<&str>) -> String {
        serde_json::json!({ "id": id, "words": words, "is_called": true, "by_phrase": false, "mode": "smart", "local_time": jiff::Zoned::now().datetime(), "rehearsed_model": model,
            "apps": [{ "bundle_id": "com.apple.Preferences", "name": "Settings", "schemes": [] }] }).to_string()
    }

    fn ask(request: &str, told: &std::sync::mpsc::Sender<String>) -> bool {
        let request = CString::new(request).expect("no zero");
        // SAFETY: the tests wait for the last line.
        unsafe { freefall_here_begin(request.as_ptr(), keep, std::ptr::from_ref(told).cast_mut().cast()) }
    }

    fn hear(line: &str) -> bool {
        let line = CString::new(line).expect("no zero");
        // SAFETY: it lives until this returns.
        unsafe { freefall_here_hear(line.as_ptr()) }
    }

    fn open_book(folder: &Path, key: &[u8]) -> bool {
        let folder = CString::new(folder.to_str().expect("a UTF-8 folder")).expect("no zero");
        // SAFETY: both live until this returns.
        unsafe { freefall_here_open(folder.as_ptr(), key.as_ptr(), key.len()) }
    }

    /// A local model that answers each request with this one line.
    fn model_answers(answer: &str) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        let answer = answer.to_owned();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let count = match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(count) => count,
                    };
                    request.extend_from_slice(&buffer[..count]);
                    let text = String::from_utf8_lossy(&request).into_owned();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length = head.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:").and_then(|value| value.trim().parse::<usize>().ok())).unwrap_or(0);
                        if body.len() >= length {
                            break;
                        }
                    }
                }
                if stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").is_err() {
                    continue;
                }
                let chunk = serde_json::json!({ "choices": [{ "delta": { "content": answer } }] });
                let _ = writeln!(stream, "data: {chunk}\n");
                let _ = stream.write_all(b"data: [DONE]\n\n");
            }
        });
        base
    }

    /// Answers the hands of the app, and counts the orders that reached it.
    fn answer_phone(line: &Value, orders: &mut usize) {
        match line["type"].as_str() {
            Some("bridge") => match line["op"]["op"].as_str() {
                Some("is_locked") => {
                    let reply = serde_json::json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "bool", "value": false } });
                    assert!(hear(&reply.to_string()), "{reply}");
                }
                Some("read_front") => {
                    let reply = serde_json::json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "screen", "screen": Screen::default(), "secrets": [], "is_still": true } });
                    assert!(hear(&reply.to_string()), "{reply}");
                }
                Some("let_go") => {}
                other => panic!("unexpected bridge operation: {other:?}"),
            },
            Some("order") => {
                *orders += 1;
                let reply = serde_json::json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Kuruldu." });
                assert!(hear(&reply.to_string()), "{reply}");
            }
            _ => {}
        }
    }

    fn run(request: String, mut on: impl FnMut(&Value)) -> (Value, Vec<Value>) {
        let (told, lines) = std::sync::mpsc::channel::<String>();
        assert!(ask(&request, &told), "the request begins");
        let mut seen = Vec::new();
        loop {
            let text = lines.recv_timeout(Duration::from_secs(30)).expect("a line");
            let line: Value = serde_json::from_str(&text).expect("json");
            on(&line);
            if matches!(line["type"].as_str(), Some("done" | "answer" | "failed")) {
                seen.push(line.clone());
                return (line, seen);
            }
            seen.push(line);
        }
    }

    fn seed_open_job(folder: &Path, key: &[u8; 32], words: &str) {
        let seal = Seal::new(key);
        let mut book = Jobs::load_from(folder, &seal).expect("an empty book");
        let now = jiff::Zoned::now().datetime();
        let mut job = Job::new("a1", words, false, Vec::new(), now);
        job.ledger = vec![Entry {
            key: "k1".into(),
            step: Step { part: None, kind: "order".into(), app: "Freefall".into(), about: String::new(), content: "06:41 alarmı".into(), is_final: true, order: None },
            state: State::Pressed,
            at: now,
            was_there: false,
            listed_on: String::new(),
            after: Vec::new(),
        }];
        jobs::save(&mut book, job).expect("written");
    }

    /// All in one, because there is one agent for the whole app.
    #[test]
    fn one_request_after_the_other_is_done_over_two_calls() {
        let _serial = one_at_a_time();
        // another test may have left a book in which this very request is done already
        let folder = temp_folder();
        assert!(open_book(&folder, &[7u8; 32]));
        let (told, lines) = std::sync::mpsc::channel::<String>();
        let now = jiff::Zoned::now().datetime();
        let next = || serde_json::from_str::<serde_json::Value>(&lines.recv_timeout(Duration::from_secs(10)).expect("a line")).expect("json");
        assert!(!hear(r#"{"type":"stop","id":"a1"}"#), "nothing is being done");
        for (why, nothing) in [
            ("needs a thought", request("Yarın yağmur yağarsa Ali'ye haber ver", now, None)),
            ("a clock that goes wrong", request("Telefonu kilitle", now + jiff::Span::new().minutes(5), None)),
            ("a model somewhere else", request("Telefonu kilitle", now, Some("https://example.com/v1"))),
            ("one that only looks near", request("Telefonu kilitle", now, Some("http://127.0.0.1:80@example.com/v1"))),
            ("no request", "{}".to_owned()),
        ] {
            assert!(!ask(&nothing, &told), "{why}");
        }
        for round in 0..2 {
            assert!(ask(&request("Telefonu kilitle", now, None).replace(r#""id":"a1""#, &format!(r#""id":"a{round}""#)), &told), "round {round}");
            assert!(!ask(&request("Telefonu kilitle", now, None), &told), "one at a time");
            let last = loop {
                let line = next();
                match line["type"].as_str() {
                    Some("bridge") => {
                        // the way is closed, and that is the answer to everything
                        let reply = serde_json::json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "error", "text": "closed" } });
                        // nobody waits for the last one, which takes our keyboard away
                        assert!(hear(&reply.to_string()) || line["op"]["op"] == "let_go", "{line}");
                    }
                    Some("failed" | "done" | "answer") => break line,
                    _ => {}
                }
            };
            assert_eq!(last["type"], "failed", "{last}");
        }
        assert!(lines.recv_timeout(Duration::from_millis(300)).is_err(), "the last line is the last one");
        assert!(!hear(r#"{"type":"stop","id":"a1"}"#), "it is over");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// On an iPhone the engine takes UTC for the time of its owner, and refused every request (2026-12-29).
    #[test]
    fn the_time_of_the_app_counts_where_the_engine_believes_in_another_one() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        assert!(open_book(&folder, &[7u8; 32]));
        let shown = jiff::Zoned::now().datetime() + jiff::Span::new().hours(3);
        let mut orders = 0;
        let (last, _) = run(request(ALARM, shown, Some(&model_answers(ALARM_LINE))), |line| answer_phone(line, &mut orders));
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        assert!(freefall::clock::now().duration_until(shown).abs() < jiff::SignedDuration::from_secs(60), "and for everything that is asked and written down after it");
        assert!(freefall::clock::shows(jiff::Zoned::now().datetime()));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_book_is_kept_over_a_restart_and_answers_the_same_id() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let key = [7u8; 32];
        assert!(open_book(&folder, &key), "an empty folder opens");
        let base = model_answers(ALARM_LINE);
        let mut orders = 0;
        let (last, _) = run(task("a1", ALARM, Some(&base)), |line| answer_phone(line, &mut orders));
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        assert_eq!(last["text"], "Kuruldu.", "{last}");
        // the app was ended and opened again: the same folder and key open the book on the disk
        assert!(open_book(&folder, &key), "the book opens again");
        let mut again = 0;
        let (last, seen) = run(task("a1", ALARM, Some("http://127.0.0.1:1/v1")), |line| answer_phone(line, &mut again));
        assert_eq!((last["type"].as_str(), again), (Some("done"), 0), "{last}");
        assert_eq!(last["text"], "Kuruldu.", "{last}");
        assert!(seen.iter().all(|line| line["type"] != "order"), "{seen:?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn two_requests_share_the_book_and_the_second_sees_what_the_first_left() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let key = [7u8; 32];
        assert!(open_book(&folder, &key));
        let base = model_answers(ALARM_LINE);
        let mut orders = 0;
        let (last, _) = run(task("a1", ALARM, Some(&base)), |line| answer_phone(line, &mut orders));
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        // no second open: the next request uses the same book
        let mut again = 0;
        let (last, seen) = run(task("a1", ALARM, Some("http://127.0.0.1:1/v1")), |line| answer_phone(line, &mut again));
        assert_eq!((last["type"].as_str(), again), (Some("done"), 0), "{last}");
        assert_eq!(last["text"], "Kuruldu.", "{last}");
        assert!(seen.iter().all(|line| line["type"] != "order"), "{seen:?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_book_with_another_key_is_refused_and_left_untouched() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let key = [7u8; 32];
        let other = [8u8; 32];
        let sealed = Seal::new(&key).close("jobs", b"[]").expect("sealed");
        let path = folder.join("jobs.sealed");
        std::fs::write(&path, &sealed).expect("written");
        assert!(!open_book(&folder, &other), "another key must not open the book");
        let base = model_answers(ALARM_LINE);
        let mut orders = 0;
        let (last, seen) = run(task("a1", ALARM, Some(&base)), |line| answer_phone(line, &mut orders));
        assert_eq!(orders, 0, "{seen:?}");
        assert!(seen.iter().all(|line| line["type"] != "order"), "{seen:?}");
        assert_eq!(last["type"], "failed", "{last}");
        let text = last["text"].as_str().expect("a text");
        assert!(!text.trim().is_empty() && !text.contains('\n'), "{text:?}");
        assert_eq!(std::fs::read(&path).expect("still there"), sealed, "the book on disk must not be overwritten or emptied");
        assert!(open_book(&folder, &key), "the key that fits still opens the same book");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_half_book_is_refused_and_left_untouched() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let key = [7u8; 32];
        let whole = Seal::new(&key).close("jobs", b"[]").expect("sealed");
        let half = &whole[..whole.len() / 2];
        let path = folder.join("jobs.sealed");
        std::fs::write(&path, half).expect("written");
        assert!(!open_book(&folder, &key), "a half file must not open as a whole book");
        let base = model_answers(ALARM_LINE);
        let mut orders = 0;
        let (last, seen) = run(task("a1", ALARM, Some(&base)), |line| answer_phone(line, &mut orders));
        assert_eq!(orders, 0, "{seen:?}");
        assert!(seen.iter().all(|line| line["type"] != "order"), "{seen:?}");
        assert_eq!(last["type"], "failed", "{last}");
        let text = last["text"].as_str().expect("a text");
        assert!(!text.trim().is_empty() && !text.contains('\n'), "{text:?}");
        assert_eq!(std::fs::read(&path).expect("still there"), half, "the half book must not be overwritten or emptied");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_folder_that_is_not_there_opens_as_a_new_book() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        std::fs::remove_dir_all(&folder).expect("gone");
        let key = [7u8; 32];
        assert!(open_book(&folder, &key), "a folder that is not there yet opens empty");
        let base = model_answers(ALARM_LINE);
        let mut orders = 0;
        let (last, _) = run(task("a1", ALARM, Some(&base)), |line| answer_phone(line, &mut orders));
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        assert!(folder.join("jobs.sealed").is_file(), "the book is written where there was no folder");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_book_can_be_opened_twice_but_not_while_a_request_holds_it() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let other = temp_folder();
        let key = [7u8; 32];
        assert!(open_book(&folder, &key));
        assert!(open_book(&folder, &key), "a second call without a request opens it again");
        let base = model_answers(ALARM_LINE);
        let mut orders = 0;
        let (last, _) = run(task("a1", ALARM, Some(&base)), |line| {
            if line["type"] == "order" {
                assert!(!open_book(&other, &key), "a request holds the book until its last line");
            }
            answer_phone(line, &mut orders);
        });
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        assert!(open_book(&other, &key), "after the request the book can be opened again");
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn the_same_words_are_asked_about_first() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let key = [7u8; 32];
        seed_open_job(&folder, &key, ALARM);
        assert!(open_book(&folder, &key));
        let mut asked: Option<Inquiry> = None;
        let mut orders = 0;
        let (last, seen) = run(task("b2", ALARM, Some("http://127.0.0.1:1/v1")), |line| {
            if line["type"] == "ask" {
                let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a question");
                assert_eq!(inquiry.question, "Bunu daha önce yapmış olabilirim. Yine de yapayım mı?");
                assert!(inquiry.content.contains("06:41 alarmı"), "{inquiry:?}");
                let reply = serde_json::json!({ "type": "consent", "about": inquiry.id(), "is_given": false });
                assert!(hear(&reply.to_string()), "{reply}");
                asked = Some(inquiry);
            }
            answer_phone(line, &mut orders);
        });
        assert!(asked.is_some(), "the owner is asked before anything is done");
        assert_eq!(orders, 0, "{seen:?}");
        assert_eq!(last["type"], "failed", "{last}");
        assert!(last["text"].as_str().is_some_and(|text| text.contains("bir daha yapmadım")), "{last}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_step_that_cannot_be_written_down_is_not_done() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let key = [7u8; 32];
        // the book opens empty, but the fresh file it writes first cannot be made
        std::fs::create_dir_all(folder.join("jobs.new")).expect("a folder in place of the new file");
        assert!(open_book(&folder, &key), "an empty book opens");
        let base = model_answers(ALARM_LINE);
        let mut orders = 0;
        let (last, seen) = run(task("a1", ALARM, Some(&base)), |line| answer_phone(line, &mut orders));
        assert_eq!(orders, 0, "{seen:?}");
        assert!(seen.iter().all(|line| line["type"] != "order"), "{seen:?}");
        assert_eq!(last["type"], "failed", "{last}");
        let text = last["text"].as_str().expect("a text");
        assert!(!text.trim().is_empty() && !text.contains('\n'), "{text:?}");
        assert!(!folder.join("jobs.sealed").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn open_answers_no_to_bad_arguments_without_crashing() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        let folder = CString::new(folder.to_str().expect("a UTF-8 folder")).expect("no zero");
        let key = [7u8; 32];
        // SAFETY: the pointers that are not null live until the calls return.
        assert!(!unsafe { freefall_here_open(std::ptr::null(), key.as_ptr(), 32) }, "a null folder");
        assert!(!unsafe { freefall_here_open(folder.as_ptr(), std::ptr::null(), 32) }, "a null key");
        assert!(!unsafe { freefall_here_open(folder.as_ptr(), key.as_ptr(), 31) }, "a short key");
        assert!(!unsafe { freefall_here_open(folder.as_ptr(), key.as_ptr(), 33) }, "a long key");
        let not_utf8 = CString::new(vec![0xffu8]).expect("no zero");
        assert!(!unsafe { freefall_here_open(not_utf8.as_ptr(), key.as_ptr(), 32) }, "a folder that is no UTF-8");
    }
}
