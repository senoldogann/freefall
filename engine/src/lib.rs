//! The agent inside the app of the phone (`freefall::here`), up to three requests at once, and the voice (`../voice`) beside it. Swift reaches it through
//! the C calls at the end; `include/freefall_here.h` describes them.
//!
//! Each request has a thread, a mind, a judge and a line to the app of its own. What they share: the screen, which one of them has at a time (`freefall::here::turns`), the book with all files in its
//! folder (`freefall::here::desk`), and what may be spent in a day (`freefall::brain::Till`).
//!
//! No two can wait for each other. The screen is all that one request waits for while another one has it, and it holds no lock then. Locks are held for a few lines or for the disk, never while
//! somebody thinks, while the phone does something or while the app is told a line. Who needs two of them takes `OPEN` first, then the turn at the desk, then `PLACE` or `FRESH`; all others here are
//! taken alone.

mod planned;
mod thinkers;

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use freefall::agent::Outcome;
use freefall::along::{self, FromMac, Gathered, Gathering, Piece, Took, Went};
use freefall::brain::{Brain, BrainError, Endpoint, Thinker};
use freefall::bridge::BridgeReply;
use freefall::companion::{Attachment, Before, FromApp, ToApp};
use freefall::core::action::{self, Action};
use freefall::core::atlas::{self, Atlas};
use freefall::core::catalog::{App, Catalog};
use freefall::core::fact::{self, Fact};
use freefall::core::forget::{self, Command};
use freefall::core::guard::Mode;
use freefall::core::habit::Habit;
use freefall::core::lesson;
use freefall::core::page::{self, Correction, Forgotten, Thing};
use freefall::core::prompt;
use freefall::core::usage::Diary;
use freefall::core::vault;
use freefall::here::desk::Desk;
use freefall::here::speaking::{self, Seen};
use freefall::here::plans::{Selection, Started};
use freefall::here::turns::Turns;
use freefall::here::{self, Line, Minds, Planning, Remembering, Shelf, Wish};
use freefall::jobs::Lasting;
use freefall::language::{Both, Language, both};
use freefall::recount::{self, Recounter};
use freefall::keeper;
use freefall::seal::Seal;
use freefall::store::{self, Facts, Habits, Jobs, Maps, Passing, StoreError};
use freefall::{memory, say, teacher};
use jiff::civil::{Date, DateTime};
use tokio::sync::mpsc::{self, UnboundedSender};
use tracing::{info, warn};

use thinkers::{Thinkers, Watched};

pub use freefall_voice::*;

type Tell = extern "C" fn(*const c_char, *mut c_void);

const NOT_DUE: Both = both("Bu plan başlatılmış ya da zamanı geçmiş. Planlananlar sayfasına bak.", "This plan was started already, or its time is over. Have a look at the Plans page.");

/// One request, as the app has it.
#[derive(serde::Deserialize)]
struct Request {
    /// That of the app: in it he is answered, and the model is told of it.
    language: Language,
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
    /// The plan that he has started. What it asks for and what he said then are in the diary, and `words` do not count.
    plan: Option<Selection>,
    /// What he said shortly before and what he heard, the last at the end.
    #[serde(default)]
    before: Vec<Before>,
    chat: Option<String>,
    #[serde(default)]
    shows_chats: bool,
    /// What is in the vault, without a value of it.
    #[serde(default)]
    vault: Vec<vault::Entry>,
    /// He answers the card of a job that rests; `id` and `words` are those of the job then.
    answer: Option<Given>,
    attachment: Option<Attachment>,
    /// He said it longer ago than now, because it stood in the line of the app.
    #[serde(default)]
    waited_ms: u64,
}

/// Which card he answered, and how.
#[derive(serde::Deserialize)]
struct Given {
    about: String,
    #[serde(default)]
    is_given: bool,
    words: Option<String>,
}

/// A sentence that is still being said.
#[derive(serde::Deserialize)]
struct Hearing {
    language: Language,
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
        self.say(&line.unwrap_or_else(|| format!(r#"{{"type":"failed","text":"{}"}}"#, here::BROKE_OFF)));
    }

    fn say(self, line: &str) {
        let line = CString::new(line.replace('\0', " ")).unwrap_or_default();
        (self.0)(line.as_ptr(), self.1);
    }
}

fn is_last(message: &ToApp) -> bool {
    matches!(message, ToApp::Done { .. } | ToApp::Answer { .. } | ToApp::Failed { .. } | ToApp::Rests)
}

/// So many requests are done at once.
const MOST_OPEN: usize = 3;

/// The way to a request that is being done.
struct Open {
    id: String,
    say: UnboundedSender<FromApp>,
}

impl Open {
    /// Its receiver is gone as soon as it is over.
    fn is_under_way(&self) -> bool {
        !self.say.is_closed()
    }
}

static OPEN: Mutex<Vec<Open>> = Mutex::new(Vec::new());

fn open() -> std::sync::MutexGuard<'static, Vec<Open>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The book, and the turn of whoever reads or writes any file in its folder.
fn desk() -> &'static Arc<Desk> {
    static DESK: LazyLock<Arc<Desk>> = LazyLock::new(Arc::default);
    &DESK
}

/// Whose turn it is at the screen.
fn turns() -> &'static Arc<Turns> {
    static TURNS: LazyLock<Arc<Turns>> = LazyLock::new(|| Turns::new(Box::new(clock)));
    &TURNS
}

/// Where everything lies, and what it is sealed with, once the app has told. It stays the same as long as a request is done.
static PLACE: Mutex<Option<(PathBuf, Seal)>> = Mutex::new(None);

/// What a Mac is sending.
static COMING: Mutex<Gathering> = Mutex::new(Gathering::new());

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

/// Whoever thinks for a request, and with a key also who made him.
struct Thinking {
    mind: Watched,
    thinkers: Option<Thinkers>,
    /// He has thought about the last request, too.
    is_following: bool,
    /// The same mind and purse, for what the request leaves to teach.
    teacher: Option<Thinker>,
}

/// The made-up model of a test.
fn rehearsed(address: &str, instructions: &str) -> Option<Brain> {
    is_here(address).then(|| {
        let endpoint = Endpoint { base: address.to_owned(), key: None, model: "rehearsed".into(), effort: None };
        Brain::start(&Thinker::Other(endpoint), instructions)
    })
}

/// `task` is what is to be done. `None` if it cannot be begun.
fn mind(request: &Request, task: &str, catalog: &Catalog, habits: &[Habit]) -> Option<Thinking> {
    // a test that names a made-up model must never reach a real one
    if request.thinker.is_some() && request.rehearsed_model.is_some() {
        return None;
    }
    // a plan that he starts is not what they were just talking about
    if request.plan.is_some() {
        thinkers::forget_talk();
    }
    if let Some((mind, thinkers)) = request.thinker.as_ref().and_then(|choice| Thinkers::who_heard(choice, request.chat.as_deref(), clock())) {
        let teacher = thinkers.thinker();
        return Some(Thinking { mind, thinkers: Some(thinkers), is_following: true, teacher: Some(teacher) });
    }
    if let Some(thinkers) = request.thinker.as_ref().and_then(Thinkers::new) {
        let teacher = thinkers.thinker();
        return Some(Thinking { mind: thinkers.mind(), thinkers: Some(thinkers), is_following: false, teacher: Some(teacher) });
    }
    let (brain, teacher) = match &request.rehearsed_model {
        Some(address) if is_here(address) => {
            let endpoint = Endpoint { base: address.clone(), key: None, model: "rehearsed".into(), effort: None };
            let thinker = Thinker::Other(endpoint);
            (Some(Brain::start(&thinker, prompt::system())), Some(thinker))
        }
        Some(_) => (None, None),
        None => {
            let before = request.before.last().filter(|_| request.plan.is_none()).map(|before| (before.words.as_str(), before.answer.as_str()));
            let known = request.is_called && request.attachment.is_none() && here::known_with(habits, task, request.mode, catalog, before).is_some();
            (known.then(|| Brain::Nobody { why: "nobody thinks on the phone yet".into() }), None)
        }
    };
    brain.map(|brain| Thinking { mind: Watched::without_key(brain), thinkers: None, is_following: false, teacher })
}

/// "tr" or "en". `None` if it is neither.
///
/// # Safety
/// `language` ends with a zero.
unsafe fn spoken(language: *const c_char) -> Option<Language> {
    // SAFETY: see above.
    let language = unsafe { CStr::from_ptr(language) };
    serde_json::from_value(language.to_str().ok()?.into()).ok()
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
        let open = open();
        if open.iter().any(Open::is_under_way) {
            return false;
        }
        let (folder, seal) = (Path::new(folder), Seal::new(&secret));
        thinkers::open_till(folder, &seal);
        let mut papers = desk().turn();
        *PLACE.lock().unwrap_or_else(PoisonError::into_inner) = Some((folder.to_owned(), seal.clone()));
        let opened = Jobs::load_from(folder, &seal).and_then(|jobs| {
            Habits::load_from(folder, &seal)?;
            Facts::load_from(folder, &seal)?;
            Ok(jobs)
        });
        match opened {
            Ok(jobs) => {
                papers.lay_out(jobs);
                true
            }
            Err(error) => {
                warn!(reason = reason(&error), "the book did not open");
                // A book that cannot be read is left on disk, and no request may use one that did not open.
                papers.put_away();
                false
            }
        }
    }))
    .unwrap_or(false)
}

/// Joins what a Mac has sent with what is here.
fn take_in(package: &along::Package) -> Option<Vec<String>> {
    let _turn = desk().turn();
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
        forget_fresh();
        let _turn = desk().turn();
        let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((folder, _)) = place.as_ref() else { return false };
        store::forget_everything(folder).inspect(|()| info!("everything is forgotten")).inspect_err(|error| warn!(reason = reason(error), "not everything is forgotten")).is_ok()
    })
    .unwrap_or(false)
}

/// The facts he has said just now, for "bunu unut", until another thing is learned: in each chat its own, the last one at the end.
static FRESH: Mutex<Vec<(Option<String>, Vec<u32>)>> = Mutex::new(Vec::new());
/// Of so many chats they are known.
const MOST_FRESH: usize = 10;

/// What was learned last in this chat, which is nothing from now on.
fn take_fresh(chat: Option<&str>) -> Vec<u32> {
    let mut fresh = FRESH.lock().unwrap_or_else(PoisonError::into_inner);
    fresh.iter().position(|(other, _)| other.as_deref() == chat).map(|at| fresh.remove(at).1).unwrap_or_default()
}

fn keep_fresh(chat: Option<&str>, facts: Vec<u32>) {
    take_fresh(chat);
    let mut fresh = FRESH.lock().unwrap_or_else(PoisonError::into_inner);
    fresh.push((chat.map(str::to_owned), facts));
    if fresh.len() > MOST_FRESH {
        fresh.remove(0);
    }
}

/// Nothing of what was just talked about in any chat is to be remembered by whoever thought.
fn forget_fresh() {
    FRESH.lock().unwrap_or_else(PoisonError::into_inner).clear();
    thinkers::forget_talk();
}

/// The book's memory for the app, as `here::Remembering`: each call has its turn at the desk, reads the files again
/// and writes only through `Facts`, `Habits` and `Maps`. It never touches the diary or `taken`, and never recounts.
struct AppBook {
    folder: PathBuf,
    seal: Seal,
    /// In which he says it.
    chat: Option<String>,
    forgotten: Option<Forgotten>,
}

impl AppBook {
    fn stores(&self) -> Result<(Facts, Habits, Maps), StoreError> {
        Ok((Facts::load_from(&self.folder, &self.seal)?, Habits::load_from(&self.folder, &self.seal)?, Maps::load_from(&self.folder, &self.seal)?))
    }

    fn correct(&mut self, correction: &Correction, catalog: &Catalog, today: Date) -> Result<Option<ToApp>, StoreError> {
        let turn = desk().turn();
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
                Habits::ways(&self.folder, &self.seal)?.keep(Vec::new())?;
                self.forgotten = Some(Forgotten { words: Vec::new(), is_everything: true });
                Some(fact::forgotten(facts.now(), &ids, today))
            }
            (Correction::Change { text, .. }, Some(Thing::Fact(id))) => {
                let text = text.trim();
                let is_allowed = facts.now().facts.iter().any(|fact| fact.id == id && fact::is_live(fact, today) && fact.text != text) && !text.is_empty() && !fact::is_secret(text, facts.now().facts.iter().find(|fact| fact.id == id).and_then(|fact| fact.slot.as_deref()));
                changed = is_allowed;
                is_allowed.then(|| fact::changed(facts.now(), id, text, today))
            }
            (Correction::Lock { is_locked, .. }, Some(Thing::Fact(id))) => Some(fact::locked(facts.now(), id, *is_locked)),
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
        let forgot = changed && matches!(correction, Correction::Forget { .. } | Correction::ForgetEverything);
        drop(turn);
        if forgot {
            forget_fresh();
        }
        Ok(Some(ToApp::Memory { page: rows, forgotten: self.forgotten.take() }))
    }
}

impl Remembering for AppBook {
    fn welcome(&mut self, catalog: &Catalog, today: Date) -> Result<Option<ToApp>, StoreError> {
        let _turn = desk().turn();
        let (facts, habits, maps) = self.stores()?;
        let forgotten = self.forgotten.take();
        let rows = page::page(facts.now(), habits.all(), &[], maps.now(), &Diary::default(), catalog, today);
        if rows.rows.is_empty() && forgotten.is_none() {
            return Ok(None);
        }
        Ok(Some(ToApp::Memory { page: rows, forgotten }))
    }

    fn command(&mut self, said: &str, catalog: &Catalog, today: Date) -> Result<Option<Vec<ToApp>>, StoreError> {
        let turn = desk().turn();
        let (mut facts, mut habits, mut maps) = self.stores()?;
        let Some(command) = forget::command(said, &facts.now().facts, today) else { return Ok(None) };
        let (ids, forgotten) = match command {
            Command::Show => {
                let rows = page::page(facts.now(), habits.all(), &[], maps.now(), &Diary::default(), catalog, today);
                return Ok(Some(vec![ToApp::Memory { page: rows, forgotten: None }, ToApp::Done { text: say!("Tamam.", "Done.") }]));
            }
            Command::ForgetThis => {
                let ids = take_fresh(self.chat.as_deref());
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
                Habits::ways(&self.folder, &self.seal)?.keep(Vec::new())?;
                (ids, Some(Forgotten { words: Vec::new(), is_everything: true }))
            }
        };
        let memory = fact::forgotten(facts.now(), &ids, today);
        keeper::change_stores(&mut facts, &mut habits, &mut maps, memory, today)?;
        let rows = page::page(facts.now(), habits.all(), &[], maps.now(), &Diary::default(), catalog, today);
        drop(turn);
        if forgotten.as_ref().is_some_and(|forgotten| forgotten.is_everything) {
            forget_fresh();
        } else {
            // what he has just said in another chat is another thing
            take_fresh(self.chat.as_deref());
            thinkers::forget_talk();
        }
        Ok(Some(vec![ToApp::Memory { page: rows, forgotten }, ToApp::Done { text: say!("Tamam.", "Done.") }]))
    }
}

/// What was seen of his apps, and how a long request was done. Nobody is asked for it.
fn learn_the_way(folder: &Path, seal: &Seal, finished: &here::Finished, catalog: &Catalog, today: Date) {
    let _turn = desk().turn();
    let learned = || -> Result<(), StoreError> {
        let mut maps = Maps::load_from(folder, seal)?;
        maps.learn(keeper::mapped(maps.now(), &finished.report, today));
        maps.write_down()?;
        let mut ways = Habits::ways(folder, seal)?;
        if let Some((told, has_helped)) = finished.way.as_ref().zip(teacher::has_helped(&finished.report.outcome, finished.report.thoughts)) {
            info!(has_helped, thoughts = finished.report.thoughts, "a way was told");
            ways.use_one(&told.pattern, has_helped, finished.when)?;
        }
        if !(finished.is_called && finished.is_heard) {
            return Ok(());
        }
        match teacher::way_to_keep(&finished.said, &finished.report, &finished.turn.approved, Some(&finished.heard_before), catalog) {
            Some(Ok(lines)) => ways.learn(&finished.said, lines, finished.when),
            Some(Err(why)) => {
                info!(why, "no way is kept");
                Ok(())
            }
            None => Ok(()),
        }
    };
    if let Err(error) = learned() {
        warn!(reason = reason(&error), "what was seen on the way is not kept");
    }
}

/// Facts are learned after the last line, in the mind and purse that did the request, and only from what he said to the phone. It holds no lock while it asks.
async fn learn_facts(folder: &Path, seal: &Seal, chat: Option<&str>, finished: &here::Finished, thinker: Option<&Thinker>, today: Date) {
    if finished.is_called && (memory::is_telling(&finished.said) || memory::is_forgetting(&finished.said)) && let Some(thinker) = thinker {
        let known = {
            let _turn = desk().turn();
            match Facts::load_from(folder, seal) {
                Ok(facts) => Some(facts.now().facts.clone()),
                Err(error) => {
                    warn!(reason = reason(&error), "the memory did not open");
                    None
                }
            }
        };
        if let Some(known) = known {
            let refs: Vec<&Fact> = known.iter().collect();
            match memory::learn(thinker, std::slice::from_ref(&finished.turn), &refs, today).await {
                Ok(lesson) => {
                    let mut is_forgotten = false;
                    {
                        let _turn = desk().turn();
                        let loaded = match (Facts::load_from(folder, seal), Habits::load_from(folder, seal), Maps::load_from(folder, seal)) {
                            (Ok(facts), Ok(habits), Ok(maps)) => Ok((facts, habits, maps)),
                            (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => Err(error),
                        };
                        match loaded {
                            Ok((mut facts, mut habits, mut maps)) => {
                                let taken = keeper::lesson_taken(facts.now(), &[], &lesson, today);
                                if let Err(error) = keeper::change_stores(&mut facts, &mut habits, &mut maps, taken.memory, today) {
                                    warn!(reason = reason(&error), "the memory is not kept");
                                } else {
                                    if !taken.added.is_empty() {
                                        keep_fresh(chat, taken.added.clone());
                                    }
                                    is_forgotten = taken.forgotten.is_some();
                                }
                            }
                            Err(error) => warn!(reason = reason(&error), "the memory is not kept"),
                        }
                    }
                    if is_forgotten {
                        take_fresh(chat);
                        thinkers::forget_talk();
                    }
                }
                Err(error) => warn!(%error, "what he said about himself was not understood"),
            }
        }
    }
}

/// Teaches what a finished request leaves behind, as `learn_facts` does.
async fn learn_habit(folder: &Path, seal: &Seal, finished: &here::Finished, thinker: Option<&Thinker>) {
    if finished.pattern.is_none() && finished.report.thoughts == 0 {
        return;
    }
    // first keep how the habit that was used fared
    let broken = {
        let _turn = desk().turn();
        let mut habits = match Habits::load_from(folder, seal) {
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
    let is_about_before = lesson::is_about(&finished.report.way, &finished.heard_before, &finished.said);
    let ready = match teacher::ready(&finished.said, &finished.report, memory::is_telling(&finished.said), is_about_before) {
        Ok(ready) => ready,
        Err(why) => return info!(why = why.kind(), "nothing learned"),
    };
    let learned = match teacher::lesson(thinker, &finished.said, &[], &[], &ready, broken.as_ref()).await {
        Ok(learned) => learned,
        Err(error) => return warn!(%error, "the teacher failed"),
    };
    let (pattern, stretch) = match learned {
        Ok(learned) => learned,
        Err(why) => return info!(why = why.kind(), "nothing learned"),
    };
    // the file may have changed while the teacher thought, so read it again before writing
    let _turn = desk().turn();
    let mut habits = match Habits::load_from(folder, seal) {
        Ok(habits) => habits,
        Err(error) => return warn!(reason = reason(&error), "the learned habit is not written"),
    };
    let written = if stretch.is_cut { habits.learn_so_far(&pattern, stretch.lines, finished.when) } else { habits.learn(&pattern, stretch.lines, finished.when) };
    if let Err(error) = written {
        warn!(reason = reason(&error), "the learned habit is not written");
    }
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

/// What he has added, in words. Pictures are looked at first, by whoever thinks, and nothing is done if that fails: `Err` is what he hears then.
async fn read(attachment: Attachment, words: &mut String, id: &str, reader: Option<Watched>, incoming: &mut mpsc::UnboundedReceiver<FromApp>, listener: Listener) -> Result<String, String> {
    let Attachment { pictures, text } = attachment;
    if pictures.is_empty() {
        return Ok(text);
    }
    let Some(reader) = reader else { return here::looked_at(Err(BrainError::Silent), text) };
    listener.tell(&here::looks());
    let question = prompt::inspection(words);
    let answer = reader.inspect(&question, pictures);
    tokio::pin!(answer);
    loop {
        tokio::select! {
            biased;
            message = incoming.recv() => match message {
                None => return Err(here::STOPPED.into()),
                Some(FromApp::Stop { id: stopped }) if stopped == id => return Err(here::STOPPED.into()),
                Some(FromApp::Say { id: target, text }) if target == id => {
                    words.push('\n');
                    words.push_str(&text);
                    listener.tell(&ToApp::Heard { count: 1 });
                }
                _ => {}
            },
            seen = &mut answer => return here::looked_at(seen, text),
        }
    }
}

/// What is remembered of him when a request begins. What does not open it goes on without.
#[derive(Default)]
struct Remembered {
    habits: Vec<Habit>,
    facts: Vec<Fact>,
    ways: Vec<Habit>,
    atlas: Atlas,
}

fn remembered(folder: &Path, seal: &Seal) -> Remembered {
    let _turn = desk().turn();
    let habits = Habits::load_from(folder, seal).inspect_err(|error| warn!(reason = reason(error), "habits did not open"));
    let facts = Facts::load_from(folder, seal).inspect_err(|error| warn!(reason = reason(error), "facts did not open"));
    let kept = Habits::ways(folder, seal).and_then(|ways| Ok((ways.all().to_vec(), Maps::load_from(folder, seal)?.now().clone())));
    let (ways, atlas) = kept.inspect_err(|error| warn!(reason = reason(error), "ways and maps did not open")).unwrap_or_default();
    Remembered { habits: habits.map(|habits| habits.all().to_vec()).unwrap_or_default(), facts: facts.map(|facts| facts.now().facts.clone()).unwrap_or_default(), ways, atlas }
}

/// The one line about a plan of which nothing is done now.
fn not_due(listener: Listener) -> bool {
    listener.end(Some(&ToApp::Failed { text: NOT_DUE.into() }));
    true
}

/// The one request that is being told once more for its picture. The next one that he begins ends it; those that are under way then do not mind.
static RECOUNTER: Mutex<Recounter> = Mutex::new(Recounter::new());

fn recounter() -> std::sync::MutexGuard<'static, Recounter> {
    RECOUNTER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A request of which the app wants the moments named, and who is to do it.
#[derive(serde::Deserialize)]
struct Recount {
    language: Language,
    id: String,
    #[serde(flatten)]
    told: recount::Told,
    /// Where a made-up model of a test answers for nothing, as in `Request`.
    rehearsed_model: Option<String>,
    thinker: Option<thinkers::Choice>,
}

/// The one line of a recount. It is said also where the work is dropped, or Swift would wait for ever.
struct Answer {
    listener: Listener,
    id: String,
    moments: Vec<recount::Moment>,
}

impl Drop for Answer {
    fn drop(&mut self) {
        let line = serde_json::to_string(&ToApp::Recounted { id: std::mem::take(&mut self.id), moments: std::mem::take(&mut self.moments) });
        self.listener.say(&line.unwrap_or_default());
    }
}

fn tell_once_more(request: Recount, listener: Listener) -> bool {
    let Some(runtime) = thinkers::runtime() else { return false };
    let _runtime = runtime.enter();
    let instructions = recount::instructions();
    let mind = match (&request.thinker, &request.rehearsed_model) {
        (Some(choice), None) => Thinkers::new(choice).map(|thinkers| thinkers.recounter(&instructions)),
        (None, Some(address)) => rehearsed(address, &instructions).map(Watched::without_key),
        _ => None,
    };
    let Some(mut mind) = mind else { return false };
    let answer = Answer { listener, id: request.id, moments: Vec::new() };
    recounter().begin(request.language.during(async move {
        // as a whole: a field alone would be taken in, and the line said at once without it
        let mut answer = answer;
        answer.moments = recount::recount(&mut mind, &request.told).await;
    }));
    true
}

/// # Safety
/// `request` ends with a zero; `tell` can be called with `context` from any thread until its one line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_recount(request: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let request = unsafe { CStr::from_ptr(request) };
    let tell_once_more = |request: Recount| request.language.within(|| tell_once_more(request, Listener(tell, context)));
    catch_unwind(AssertUnwindSafe(|| serde_json::from_slice(request.to_bytes()).is_ok_and(tell_once_more))).unwrap_or(false)
}

/// He speaks, or asks for something else.
#[unsafe(no_mangle)]
pub extern "C" fn freefall_here_recount_stop() {
    let _ = catch_unwind(|| recounter().stop());
}

fn begin(request: Request, listener: Listener) -> bool {
    recounter().stop();
    if request.attachment.as_ref().is_some_and(|attachment| request.plan.is_some() || request.answer.is_some() || !attachment.is_sound()) {
        return false;
    }
    if !freefall::clock::shows(request.local_time) {
        warn!("the clock of the app is in no time zone");
        return false;
    }
    let now = freefall::clock::now();
    // before anything is begun: a plan that nobody can do now goes on waiting
    let planned = match &request.plan {
        None => None,
        Some(occurrence) => match planned::look_up(occurrence, now) {
            Some(planned) => Some(planned),
            None => return not_due(listener),
        },
    };
    let catalog = Catalog::new(request.apps.clone());
    let task = planned.as_ref().map_or(request.words.as_str(), |Started { task, .. }| task);
    let (say, mut incoming) = mpsc::unbounded_channel();
    {
        let mut open = open();
        open.retain(Open::is_under_way);
        if open.len() >= MOST_OPEN || open.iter().any(|open| open.id == request.id) {
            return false;
        }
        // if it cannot be begun after all, its place is free again as soon as `incoming` is gone
        open.push(Open { id: request.id.clone(), say });
    }
    let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner).clone();
    // if it goes on with a job that has waited for him, that does not wait from now on
    let mut page = desk().page(&request.id);
    if page.is_none() {
        warn!(reason = "not_open", "the book is not open");
    }
    let Remembered { habits, facts, ways, atlas } = place.as_ref().filter(|_| page.is_some()).map(|(folder, seal)| remembered(folder, seal)).unwrap_or_default();
    let Some(thinking) = mind(&request, task, &catalog, &habits) else { return false };
    // from here on it is begun, and whatever happens it is not done a second time
    let Some(mut held) = planned::Held::take(request.plan.as_ref().filter(|_| page.is_some()), &request.id, now).filter(|held| request.plan.is_none() || held.started.is_some()) else {
        drop((page, incoming));
        return not_due(listener);
    };
    let Thinking { mind: brain, mut thinkers, is_following, teacher } = thinking;
    if let Some(thinkers) = thinkers.as_mut().filter(|_| request.attachment.is_some()) {
        thinkers.has_attachment = true;
    }
    let has_attachment = thinkers.as_ref().is_some_and(|thinkers| thinkers.has_attachment);
    let language = request.language;
    let work = move || {
        // kept here, not inside the closure of the maker, so that whatever is left of him is dropped with the runtime entered
        let mut brain = Some(brain);
        let mut heard = None;
        let carried = catch_unwind(AssertUnwindSafe(|| {
            Some(thinkers::runtime()?.block_on(async {
                let mut words = request.words;
                let attachment = match request.attachment {
                    None => None,
                    Some(attachment) => {
                        let reader = match &request.rehearsed_model {
                            Some(address) => rehearsed(address, prompt::INSPECT).map(Watched::without_key),
                            None => thinkers.as_ref().map(Thinkers::reader),
                        };
                        match read(attachment, &mut words, &request.id, reader, &mut incoming, listener).await {
                            Ok(text) => Some(text),
                            Err(text) => return here::Carried { last: ToApp::Failed { text }, finished: None },
                        }
                    }
                };
                let (outgoing, mut lines) = mpsc::unbounded_channel();
                let started = held.started.as_ref();
                let words = started.map_or(words.as_str(), |started| &started.words);
                let planning = Planning { plans: held.plans.as_mut(), task: started.map(|started| started.task.as_str()) };
                let wish = Wish { id: &request.id, chat: request.chat.as_deref(), words, is_called: request.is_called, by_phrase: request.by_phrase, seen: seen(request.seen, request.seen_ms), before: request.before.into_iter().map(|before| (before.words, before.answer)).collect(), is_following, answer: request.answer.map(|given| (given.about, given.is_given, given.words)), attachment: attachment.as_deref(), waited: Duration::from_millis(request.waited_ms) };
                let mut app_book = place.as_ref().filter(|_| page.is_some()).map(|(folder, seal)| AppBook { folder: folder.clone(), seal: seal.clone(), chat: request.chat.clone(), forgotten: None });
                let mut passing = Passing::default();
                let memory = app_book.as_mut().map(|book| book as &mut dyn Remembering);
                let shelf = match &mut page {
                    Some(page) => Shelf { jobs: page, lasting: Lasting::Kept, planning, layouts: None, habits: &habits, facts: &facts, ways: &ways, atlas: &atlas, memory },
                    // what is not in a book that lasts is not planned either
                    None => Shelf { jobs: &mut passing, lasting: Lasting::Lost, planning: Planning::default(), layouts: None, habits: &habits, facts: &facts, ways: &ways, atlas: &atlas, memory },
                };
                // the first mind was made before we answered true; each part after it gets a fresh one, out of the same purse and the same till
                let another = || match &request.rehearsed_model {
                    Some(address) => rehearsed(address, prompt::system()).map(Watched::without_key),
                    None => thinkers.as_ref().map(Thinkers::mind),
                };
                let mut maker = || brain.take().or_else(another);
                let mut judge = thinkers.as_ref().and_then(Thinkers::judge);
                let mut ear = thinkers.as_ref().map(Thinkers::listener);
                let minds = Minds { mind: &mut maker, judge: judge.as_mut(), listener: ear.as_mut(), web: thinkers.as_ref().and_then(Thinkers::web), vault: &request.vault, heard: Some(&mut heard) };
                // on the heap: the whole request, with what it keeps, does not fit on the stack of this thread
                let mut work = Box::pin(here::carry_out(&wish, request.mode, &catalog, minds, shelf, Line { incoming: &mut incoming, outgoing: &outgoing, turns: turns() }, &clock));
                let mut job = None;
                let mut tell = |message: ToApp| {
                    if !request.shows_chats && matches!(message, ToApp::Helpers { .. } | ToApp::Note { .. }) { return }
                    if let ToApp::Job { job: current } = &message {
                        job = current.as_ref().map(|job| job.id.clone());
                    }
                    if let Some(id) = job.as_deref()
                        && matches!(message, ToApp::Working { .. } | ToApp::Missed | ToApp::Heard { .. } | ToApp::Helpers { .. } | ToApp::Note { .. } | ToApp::Picture { .. })
                    {
                        if let Ok(line) = serde_json::to_string(&message.about(id)) {
                            listener.say(&line);
                        }
                    } else {
                        listener.tell(&message);
                    }
                };
                let carried = loop {
                    tokio::select! {
                        biased;
                        Some(message) = lines.recv() => tell(message),
                        carried = &mut work => break carried,
                    }
                };
                while let Ok(message) = lines.try_recv() {
                    tell(message);
                }
                carried
            }))
        }));
        let carried = carried.ok().flatten();
        if let Some(carried) = &carried {
            held.ended(&request.id, &carried.last);
        }
        // its jobs are at rest before the app may begin the next request with the last line
        drop(page);
        let chat = request.chat;
        if let Some((mind, thinkers)) = heard.zip(thinkers) {
            thinkers.listen_on(mind, chat.clone(), clock());
        }
        // whoever hears the last line may begin the next request at once
        incoming.close();
        listener.end(carried.as_ref().map(|carried| &carried.last));
        // what the thinking cost is heard to its end in there, and what the request leaves to learn goes on without waiting
        let _runtime = thinkers::runtime().map(tokio::runtime::Runtime::enter);
        if let Some((folder, seal)) = place
            && let Some(finished) = carried.and_then(|carried| carried.finished)
            && let Some(runtime) = thinkers::runtime()
        {
            runtime.spawn(language.during(async move {
                let today = freefall::clock::now().date();
                // he may have gone on about what he had added before, and then the lines are full of it
                if !has_attachment {
                    learn_the_way(&folder, &seal, &finished, &catalog, today);
                }
                learn_facts(&folder, &seal, chat.as_deref(), &finished, teacher.as_ref(), today).await;
                if !has_attachment {
                    learn_habit(&folder, &seal, &finished, teacher.as_ref()).await;
                }
            }));
        }
        drop(brain);
    };
    std::thread::Builder::new().name("agent".into()).stack_size(AGENT_STACK).spawn(move || language.within(work)).is_ok()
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
/// `provider` and `language` end with a zero; `key` points to `length` readable bytes. All live until this returns. `tell` can be called with `context` from any thread
/// until its one line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_models(provider: *const c_char, key: *const u8, length: usize, language: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if provider.is_null() {
            return false;
        }
        // SAFETY: see above.
        let Some(language) = (unsafe { spoken(language) }) else { return false };
        // SAFETY: both pointers were checked, and the caller keeps them readable until this returns. An empty field may come without a place.
        let (provider, bytes) = unsafe { (CStr::from_ptr(provider), if key.is_null() { &[] } else { std::slice::from_raw_parts(key, length) }) };
        let listener = Listener(tell, context);
        provider.to_str().is_ok_and(|provider| thinkers::check_key(provider, std::str::from_utf8(bytes).ok(), None, language, move |line| listener.say(line)))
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
    let begin = |request: Request| request.language.within(|| begin(request, Listener(tell, context)));
    catch_unwind(AssertUnwindSafe(|| serde_json::from_slice(request.to_bytes()).is_ok_and(begin))).unwrap_or(false)
}

/// # Safety
/// `hearing` ends with a zero; `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_ahead(hearing: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let hearing = unsafe { CStr::from_ptr(hearing) };
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(Hearing { language, words, mode, apps, seen: reply, seen_ms, looked_ms, opened }) = serde_json::from_slice(hearing.to_bytes()) else { return false };
        let seen = seen(reply, seen_ms);
        let hearing = speaking::Hearing { words: &words, mode, seen: seen.as_ref(), since_look: looked_ms.map(Duration::from_millis), opened: opened.as_deref() };
        let mut next = language.within(|| speaking::next(&hearing, &Catalog::new(apps)));
        // what is in front is not what he looks at while a request has the screen, and nothing is opened over its page
        let may_go_on = if next.opens.is_some() { turns().opens_early() } else { !turns().is_taken() };
        if !may_go_on {
            (next.opens, next.op) = (None, None);
        }
        let Ok(line) = serde_json::to_string(&next) else { return false };
        Listener(tell, context).say(&line);
        true
    }))
    .unwrap_or(false)
}

/// # Safety
/// `local_time` and `language` end with a zero; `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_waiting(local_time: *const c_char, language: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let (local_time, language) = unsafe { (CStr::from_ptr(local_time), spoken(language)) };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(language) = language else { return false };
        let Some(now) = local_time.to_str().ok().and_then(|time| time.parse::<DateTime>().ok()) else { return false };
        let waiting = language.within(|| here::waiting(desk().turn().resting(), now));
        for message in &waiting {
            Listener(tell, context).tell(message);
        }
        !waiting.is_empty()
    }))
    .unwrap_or(false)
}

/// # Safety
/// `job` and `language` end with a zero; `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_give_up(job: *const c_char, language: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let (job, language) = unsafe { (CStr::from_ptr(job), spoken(language)) };
    catch_unwind(AssertUnwindSafe(|| {
        let (Some(language), Ok(job)) = (language, job.to_str()) else { return false };
        // at it like a request, so that none goes on with it meanwhile
        let Some(mut page) = desk().page(job) else { return false };
        let given_up = language.within(|| here::give_up(&mut page, job)).inspect_err(|error| warn!(reason = reason(error), "the job is still in the book"));
        drop(page);
        let Ok(Some(last)) = given_up else { return false };
        turns().lets_go_of(job);
        Listener(tell, context).end(Some(&last));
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
/// `correction` and `language` end with a zero, the first is a `Correction` as JSON; `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_correct(correction: *const c_char, language: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    if correction.is_null() {
        return false;
    }
    // SAFETY: the pointer was checked, and the caller keeps the string readable until this returns.
    let (correction, language) = unsafe { (CStr::from_ptr(correction), spoken(language)) };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(language) = language else { return false };
        let Ok(correction) = serde_json::from_slice::<Correction>(correction.to_bytes()) else { return false };
        let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some((folder, seal)) = place else { return false };
        let mut app_book = AppBook { folder, seal, chat: None, forgotten: None };
        let today = freefall::clock::now().date();
        match language.within(|| app_book.correct(&correction, &Catalog::new(Vec::new()), today)) {
            Ok(Some(line)) => match serde_json::to_string(&line) {
                Ok(line) => {
                    Listener(tell, context).say(&line);
                    true
                }
                Err(_) => false,
            },
            Ok(None) => false,
            Err(error) => {
                warn!(reason = reason(&error), "what he asked on the page is not done");
                false
            }
        }
    }))
    .unwrap_or(false)
}

/// # Safety
/// `local_time` and `language` end with a zero; `tell` can be called with `context` until this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_plans(local_time: *const c_char, language: *const c_char, tell: Tell, context: *mut c_void) -> bool {
    // SAFETY: see above.
    let (local_time, language) = unsafe { (CStr::from_ptr(local_time), spoken(language)) };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(language) = language else { return false };
        let Some(now) = local_time.to_str().ok().and_then(|time| time.parse::<DateTime>().ok()).filter(|time| freefall::clock::shows(*time)) else { return false };
        let Some(page) = language.within(|| planned::page(now)).and_then(|page| serde_json::to_string(&page).ok()) else { return false };
        Listener(tell, context).say(&page);
        true
    }))
    .unwrap_or(false)
}

/// # Safety
/// `arrival` ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_reached(arrival: *const c_char) -> bool {
    // SAFETY: see above.
    let arrival = unsafe { CStr::from_ptr(arrival) };
    catch_unwind(|| serde_json::from_slice(arrival.to_bytes()).is_ok_and(|arrival| planned::reached(&arrival))).unwrap_or(false)
}

/// # Safety
/// `line` ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_change_plan(line: *const c_char) -> bool {
    // SAFETY: see above.
    let line = unsafe { CStr::from_ptr(line) };
    catch_unwind(|| serde_json::from_slice(line.to_bytes()).is_ok_and(planned::change)).unwrap_or(false)
}

#[unsafe(no_mangle)]
pub extern "C" fn freefall_here_unplan(plan: u32) -> bool {
    catch_unwind(|| planned::remove(plan)).unwrap_or(false)
}

/// # Safety
/// `request` and `line` end with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freefall_here_hear(request: *const c_char, line: *const c_char) -> bool {
    // SAFETY: see above.
    let (request, line) = unsafe { (CStr::from_ptr(request), CStr::from_ptr(line)) };
    let Ok(message) = serde_json::from_slice::<FromApp>(line.to_bytes()) else { return false };
    open().iter().find(|open| open.id.as_bytes() == request.to_bytes()).is_some_and(|open| open.say.send(message).is_ok())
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
        // SAFETY: the sender lives until the test has heard the last line, and lines come one after the other. A test hears it before `send` has returned and may be over
        // then, so what is sent on is a sender of our own.
        let (told, line) = unsafe { ((*context.cast::<std::sync::mpsc::Sender<String>>()).clone(), CStr::from_ptr(line)) };
        told.send(line.to_string_lossy().into_owned()).expect("the test listens");
    }

    fn request(words: &str, local_time: DateTime, model: Option<&str>) -> String {
        serde_json::json!({ "language": "tr", "id": "a1", "words": words, "is_called": true, "by_phrase": false, "mode": "smart", "local_time": local_time, "rehearsed_model": model,
            "apps": [{ "bundle_id": "com.apple.Preferences", "name": "Settings", "schemes": [] }] }).to_string()
    }

    fn task(id: &str, words: &str, model: Option<&str>) -> String {
        serde_json::json!({ "language": "tr", "id": id, "words": words, "is_called": true, "by_phrase": false, "mode": "smart", "local_time": freefall::clock::now(), "rehearsed_model": model,
            "apps": [{ "bundle_id": "com.apple.Preferences", "name": "Settings", "schemes": [] }] }).to_string()
    }

    fn ask(request: &str, told: &std::sync::mpsc::Sender<String>) -> bool {
        let request = CString::new(request).expect("no zero");
        // SAFETY: the tests wait for the last line.
        unsafe { freefall_here_begin(request.as_ptr(), keep, std::ptr::from_ref(told).cast_mut().cast()) }
    }

    /// To the request with this id.
    fn say(id: &str, line: &str) -> bool {
        let (id, line) = (CString::new(id).expect("no zero"), CString::new(line).expect("no zero"));
        // SAFETY: both live until this returns.
        unsafe { freefall_here_hear(id.as_ptr(), line.as_ptr()) }
    }

    /// For a test with one request at a time: to that one.
    fn hear(line: &str) -> bool {
        let id = open().iter().find(|open| open.is_under_way()).map(|open| open.id.clone());
        id.is_some_and(|id| say(&id, line))
    }

    fn open_book(folder: &Path, key: &[u8]) -> bool {
        let folder = CString::new(folder.to_str().expect("a UTF-8 folder")).expect("no zero");
        // SAFETY: both live until this returns.
        unsafe { freefall_here_open(folder.as_ptr(), key.as_ptr(), key.len()) }
    }

    /// A local model that answers each request with this one line.
    fn model_answers(answer: &str) -> String {
        model_that_keeps(answer, std::sync::Arc::default())
    }

    /// The same, and what it was asked.
    fn model_that_keeps(answer: &str, asked: std::sync::Arc<Mutex<Vec<String>>>) -> String {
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
                asked.lock().unwrap_or_else(PoisonError::into_inner).push(String::from_utf8_lossy(&request).into_owned());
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
        let now = freefall::clock::now();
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
        let now = freefall::clock::now();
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
            assert!(!ask(&request("Telefonu kilitle", now, None).replace(r#""id":"a1""#, &format!(r#""id":"a{round}""#)), &told), "the same one is not begun twice");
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
        let shown = freefall::clock::now() + jiff::Span::new().hours(3);
        let mut orders = 0;
        let (last, _) = run(request(ALARM, shown, Some(&model_answers(ALARM_LINE))), |line| answer_phone(line, &mut orders));
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        assert!(freefall::clock::now().duration_until(shown).abs() < jiff::SignedDuration::from_secs(60), "and for everything that is asked and written down after it");
        assert!(freefall::clock::shows(freefall::clock::now()));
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

    fn recount_of(model: &str) -> CString {
        let request = serde_json::json!({ "language": "tr", "id": "a1", "said": "deneme alarmı kur", "told": "Kuruldu.", "steps": [{ "at": 1.2, "what": "Alarm kuruluyor" }], "rehearsed_model": model });
        CString::new(request.to_string()).expect("no zero")
    }

    fn told_once_more(model: &str, told: &std::sync::mpsc::Sender<String>) -> bool {
        // SAFETY: the tests wait for the one line.
        unsafe { freefall_here_recount(recount_of(model).as_ptr(), keep, std::ptr::from_ref(told).cast_mut().cast()) }
    }

    /// Takes the question and never answers.
    fn model_that_is_silent() -> (std::net::TcpListener, String) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        (listener, base)
    }

    #[test]
    fn the_moments_are_named_and_the_next_request_goes_first() {
        let _serial = one_at_a_time();
        let folder = temp_folder();
        assert!(open_book(&folder, &[7u8; 32]));
        let (told, lines) = std::sync::mpsc::channel::<String>();
        let line = || serde_json::from_str::<Value>(&lines.recv_timeout(Duration::from_secs(5)).expect("a line")).expect("json");
        assert!(told_once_more(&model_answers("moment 1.2 \"Alarm kuruldu\" \"\""), &told));
        assert_eq!(line(), serde_json::json!({ "type": "recounted", "id": "a1", "moments": [{ "at": 1.2, "what": "Alarm kuruldu", "more": "" }] }));
        // nothing is asked of a model elsewhere
        assert!(!told_once_more("https://example.com/v1", &told));

        let (_listener, silent) = model_that_is_silent();
        for stop in [true, false] {
            assert!(told_once_more(&silent, &told));
            assert!(lines.recv_timeout(Duration::from_millis(100)).is_err(), "it waits for the model");
            let (other, last) = std::sync::mpsc::channel::<String>();
            if stop {
                freefall_here_recount_stop();
            } else {
                assert!(ask(&task("b1", ALARM, Some(&silent)), &other));
            }
            assert_eq!(line()["moments"], serde_json::json!([]), "stopped at once, long before anybody gives up waiting");
            if !stop {
                // and one that is under way does not mind
                assert!(told_once_more(&model_answers("moment 1.2 \"Alarm kuruldu\" \"\""), &told));
                assert_eq!(line()["moments"][0]["what"], "Alarm kuruldu");
                assert!(hear(r#"{"type":"stop","id":"b1"}"#));
                while !last.recv_timeout(Duration::from_secs(30)).expect("a line").starts_with(r#"{"type":"failed""#) {}
            }
        }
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

    // What this phone plans

    const PLANNED: &str = "her sabah yedide alarmımı kur";

    /// Call as a test of the plans of this phone does, with its book open.
    fn arrives(at: DateTime) -> bool {
        let arrival = CString::new(serde_json::json!({ "place": "home", "edge": "arrive", "at": at }).to_string()).expect("a line");
        // SAFETY: it ends with a zero.
        unsafe { freefall_here_reached(arrival.as_ptr()) }
    }

    fn plans(now: DateTime) -> Value {
        let (told, lines) = std::sync::mpsc::channel::<String>();
        let now = CString::new(now.to_string()).expect("no zero");
        // SAFETY: both live until this returns.
        assert!(unsafe { freefall_here_plans(now.as_ptr(), c"tr".as_ptr(), keep, std::ptr::from_ref(&told).cast_mut().cast()) });
        serde_json::from_str(&lines.try_recv().expect("one line")).expect("json")
    }

    /// One that came due five minutes ago, as an earlier request left it, and how it stands on the page.
    fn a_plan_that_is_due(folder: &Path, now: DateTime) -> Value {
        assert!(open_book(folder, &[7u8; 32]));
        let mut diary = freefall::here::plans::Diary::load_from(folder, &Seal::new(&[7u8; 32])).expect("opened");
        let when = freefall::core::schedule::When::Once { at: now - jiff::Span::new().minutes(5) };
        diary.plans.add(when, ALARM, PLANNED, now - jiff::Span::new().hours(1)).expect("written");
        let due = plans(now)["due"][0].clone();
        assert_eq!(due["plan"], 1, "{due}");
        due
    }

    fn start(id: &str, due: &Value, model: &str) -> String {
        let mut request: Value = serde_json::from_str(&task(id, "", Some(model))).expect("json");
        request["plan"] = serde_json::json!({ "plan": due["plan"], "at": due["at"] });
        request.to_string()
    }

    #[test]
    fn a_plan_that_he_starts_does_what_it_asks_for_once() {
        let _serial = one_at_a_time();
        let (folder, now) = (temp_folder(), freefall::clock::now());
        let due = a_plan_that_is_due(&folder, now);
        let asked = std::sync::Arc::<Mutex<Vec<String>>>::default();
        let base = model_that_keeps(ALARM_LINE, asked.clone());
        let mut orders = 0;
        let (last, _) = run(start("p1", &due, &base), |line| answer_phone(line, &mut orders));
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        {
            let asked = asked.lock().expect("the list");
            // his words alone would have it planned once more
            assert!(asked[0].contains(ALARM) && !asked[0].contains(PLANNED), "{}", asked[0]);
        }
        let page = plans(now);
        assert_eq!((&page["plans"], &page["due"], &page["troubles"]), (&serde_json::json!([]), &serde_json::json!([]), &serde_json::json!([])));
        // a second touch, also after the app was opened again
        assert!(open_book(&folder, &[7u8; 32]));
        let (last, _) = run(start("p2", &due, &base), |line| answer_phone(line, &mut orders));
        assert_eq!((last["type"].as_str(), last["text"].as_str(), orders), (Some("failed"), Some(NOT_DUE.turkish), 1));
        assert_eq!(asked.lock().expect("the list").len(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_plan_paused_resumed_and_run_now_through_the_app() {
        let _serial = one_at_a_time();
        let (folder, now) = (temp_folder(), freefall::clock::now());
        assert!(open_book(&folder, &[7u8; 32]));
        let mut diary = freefall::here::plans::Diary::load_from(&folder, &Seal::new(&[7u8; 32])).expect("opened");
        diary.plans.add(freefall::core::schedule::parse("daily 08:00").expect("daily"), ALARM, PLANNED, now).expect("written");
        let page = || plans(now)["plans"][0].clone();
        let pause = |mut row: Value, paused| {
            row["type"] = "pause_plan".into();
            row["is_paused"] = Value::Bool(paused);
            row["local_time"] = serde_json::json!(now);
            let line = CString::new(row.to_string()).expect("json");
            // SAFETY: the string lives through the call.
            unsafe { freefall_here_change_plan(line.as_ptr()) }
        };
        let old = page();
        assert!(pause(old.clone(), true));
        assert_eq!(page()["slots"], serde_json::json!([]));
        assert!(!pause(old, false));
        assert!(pause(page(), false));
        let base = model_that_keeps(ALARM_LINE, Default::default());
        let mut request: Value = serde_json::from_str(&task("now", "", Some(&base))).expect("json");
        request["plan"] = page();
        let mut orders = 0;
        let mut during = Value::Null;
        let (last, _) = run(request.to_string(), |line| {
            if line["type"] == "order" {
                during = plans(now);
            }
            answer_phone(line, &mut orders);
        });
        assert_eq!(during["plans"][0]["is_running"], true);
        assert_eq!(during["troubles"], serde_json::json!([]));
        assert_eq!((last["type"].as_str(), orders), (Some("done"), 1), "{last}");
        assert_eq!(page()["last"]["text"], last["text"]);
        request["id"] = "twice".into();
        let (again, _) = run(request.to_string(), |line| answer_phone(line, &mut orders));
        assert_eq!((again["type"].as_str(), orders), (Some("failed"), 1));
        let mut row = page();
        row["type"] = "unplan".into();
        row["local_time"] = serde_json::json!(now);
        let line = CString::new(row.to_string()).expect("json");
        // SAFETY: the string lives through the call.
        assert!(unsafe { freefall_here_change_plan(line.as_ptr()) });
        assert!(page().is_null());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The whole way in English: what he asks for goes to whoever thinks, who hears of the language, and everything that comes back is in it.
    #[test]
    fn an_english_phone_is_asked_and_answered_in_english() {
        let _serial = one_at_a_time();
        let (folder, now) = (temp_folder(), freefall::clock::now());
        assert!(open_book(&folder, &[7u8; 32]));
        let english = |request: String| request.replace(r#""language":"tr""#, r#""language":"en""#);
        let asked = std::sync::Arc::<Mutex<Vec<String>>>::default();
        let base = model_that_keeps("alarm \"2099-01-05 08:00\"\nschedule \"weekdays 08:00\" \"Tell me the weather\"\ndone \"I planned it.\"", asked.clone());
        let mut orders = 0;
        // a sentence that needs no thought in Turkish needs one here
        let (last, lines) = run(english(task("e1", "Telefonu kilitle", Some(&base))), |line| {
            if line["type"] == "ask" {
                let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a question");
                assert_eq!((inquiry.question.as_str(), inquiry.yes.as_str()), ("Should I plan it?", "Plan it"));
                assert!(hear(&serde_json::json!({ "type": "consent", "about": inquiry.id(), "is_given": true }).to_string()));
            }
            answer_phone(line, &mut orders);
        });
        assert_eq!((last["type"].as_str(), last["text"].as_str(), orders), (Some("done"), Some("I planned it."), 1), "{last}");
        let said: Vec<&str> = lines.iter().filter(|line| line["type"] == "working").filter_map(|line| line["text"].as_str()).collect();
        assert!(said.contains(&"Thinking") && said.contains(&"Setting the alarm") && said.contains(&"Planning"), "{said:?}");
        let asked = asked.lock().expect("what was asked")[0].clone();
        assert!(asked.contains("Phone language: English") && asked.contains("Text Tom and Emma") && !asked.contains("Hava Durumu"), "{asked}");
        let page = |language: &CStr| {
            let (told, lines) = std::sync::mpsc::channel::<String>();
            let now = CString::new(now.to_string()).expect("no zero");
            // SAFETY: all live until this returns.
            let is_told = unsafe { freefall_here_plans(now.as_ptr(), language.as_ptr(), keep, std::ptr::from_ref(&told).cast_mut().cast()) };
            is_told.then(|| serde_json::from_str::<Value>(&lines.recv().expect("a page")).expect("json")["plans"][0]["when"].clone())
        };
        assert_eq!((page(c"en"), page(c"tr"), page(c"fi")), (Some("Weekdays 08:00".into()), Some("Hafta içi 08:00".into()), None));
        // stopped on the way
        let (last, _) = run(english(task("e2", "What is new", Some(&model_answers("wait\nwait\nwait\nlook")))), |line| {
            if line["type"] == "working" {
                assert!(hear(r#"{"type":"stop","id":"e2"}"#));
            }
            answer_phone(line, &mut orders);
        });
        assert_eq!((last["type"].as_str(), last["text"].as_str()), (Some("failed"), Some("I stopped.")), "{last}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_plan_that_nobody_can_do_now_goes_on_waiting() {
        let _serial = one_at_a_time();
        let (folder, now) = (temp_folder(), freefall::clock::now());
        let due = a_plan_that_is_due(&folder, now);
        let (told, _lines) = std::sync::mpsc::channel::<String>();
        // nobody thinks there
        assert!(!ask(&start("p1", &due, "https://example.com/v1"), &told));
        assert_eq!(plans(now)["due"][0], due);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn what_he_asks_for_later_is_planned_here_and_can_be_taken_away() {
        let _serial = one_at_a_time();
        let (folder, now) = (temp_folder(), freefall::clock::now());
        assert!(open_book(&folder, &[7u8; 32]));
        let asked = std::sync::Arc::<Mutex<Vec<String>>>::default();
        let base = model_that_keeps("schedule \"daily 08:00\" \"Hava durumunu söyle\"\ndone \"Planladım.\"", asked.clone());
        let mut orders = 0;
        let (last, _) = run(task("a1", "Her sabah sekizde hava durumunu söyle", Some(&base)), |line| {
            // nobody judges here, so he is asked
            if line["type"] == "ask" {
                let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a question");
                assert_eq!((inquiry.question.as_str(), inquiry.yes.as_str()), ("Planlayayım mı?", "Planla"));
                assert!(hear(&serde_json::json!({ "type": "consent", "about": inquiry.id(), "is_given": true }).to_string()));
            }
            answer_phone(line, &mut orders);
        });
        assert_eq!((last["type"].as_str(), last["text"].as_str()), (Some("done"), Some("Planladım.")), "{last}");
        // or it is told that nothing can be kept here, and refuses
        assert!(asked.lock().expect("what was asked")[0].contains("<plans_are_kept>"));
        let page = plans(now);
        assert_eq!((page["plans"][0]["task"].as_str(), page["plans"][0]["when"].as_str()), (Some("Hava durumunu söyle"), Some("Her gün 08:00")));
        assert_eq!(page["plans"][0]["slots"], serde_json::json!([{ "kind": "daily", "hour": 8, "minute": 0 }]));
        assert!(freefall_here_unplan(1));
        assert_eq!(plans(now)["plans"], serde_json::json!([]));
        let _ = std::fs::remove_dir_all(&folder);
    }

    const ARRIVING: &str = "schedule \"arrive home\" \"Kediyi besle\"\ndone \"Planladım.\"";

    /// What the app says of the place: it watches it, or why it does not.
    fn watches(line: &Value, answer: Result<(), &str>, watched: &mut Vec<String>) {
        if line["type"] == "order" {
            watched.push(format!("{} {}", line["order"]["kind"].as_str().unwrap_or_default(), line["order"]["place"].as_str().unwrap_or_default()));
            let reply = serde_json::json!({ "type": "did", "id": line["id"], "is_done": answer.is_ok(), "text": answer.err().unwrap_or("") });
            assert!(hear(&reply.to_string()), "{reply}");
        } else if line["type"] == "ask" {
            let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a question");
            assert!(hear(&serde_json::json!({ "type": "consent", "about": inquiry.id(), "is_given": true }).to_string()));
        } else {
            answer_phone(line, &mut 0);
        }
    }

    #[test]
    fn a_plan_of_a_place_is_made_once_the_app_watches_it_and_is_due_on_arrival() {
        let _serial = one_at_a_time();
        let (folder, now) = (temp_folder(), freefall::clock::now());
        assert!(open_book(&folder, &[7u8; 32]));
        let mut watched = Vec::new();
        let (last, _) = run(task("w1", "Eve varınca kediyi beslememi hatırlat", Some(&model_answers(ARRIVING))), |line| watches(line, Ok(()), &mut watched));
        assert_eq!((last["type"].as_str(), watched.as_slice()), (Some("done"), ["watch home".to_owned()].as_slice()), "{last}");
        let page = plans(now);
        assert_eq!((&page["plans"][0]["watch"], &page["plans"][0]["slots"], &page["due"]), (&serde_json::json!({ "place": "home", "edge": "arrive" }), &serde_json::json!([]), &serde_json::json!([])));
        assert_eq!(page["plans"][0]["when"], "Eve varınca");
        // an arrival right after it was planned is the one at which he stood there
        assert!(arrives(now) && plans(now)["due"] == serde_json::json!([]));
        let later = now + jiff::Span::new().minutes(5);
        assert!(arrives(later));
        // the page takes only what the clock shows now, so this looks into the book
        let diary = freefall::here::plans::Diary::load_from(&folder, &Seal::new(&[7u8; 32])).expect("opened");
        assert_eq!(diary.page(later, &Default::default()).due.iter().map(|due| due.occurrence.plan).collect::<Vec<_>>(), [1001]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_plan_of_a_place_that_cannot_be_watched_is_not_made_and_he_hears_why() {
        let _serial = one_at_a_time();
        let (folder, now) = (temp_folder(), freefall::clock::now());
        assert!(open_book(&folder, &[7u8; 32]));
        let mut watched = Vec::new();
        let why = "Konumuna her zaman izin vermeden bunu yapamam.";
        let (last, _) = run(task("w2", "Eve varınca kediyi beslememi hatırlat", Some(&model_answers(ARRIVING))), |line| watches(line, Err(why), &mut watched));
        assert_eq!((last["type"].as_str(), last["text"].as_str(), watched.len()), (Some("failed"), Some(why), 1), "{last}");
        assert_eq!(plans(now)["plans"], serde_json::json!([]));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
