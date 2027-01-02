//! One task from the owner's words to the result: Claude writes the way, the phone walks it, and only what does not
//! fit goes back to Claude.

mod calendar;
mod deeds;
mod early;
mod errand;
mod fill;
mod helpers;
pub(crate) use helpers::HELPER;
pub use helpers::{Helper, State as HelperState};
mod locate;
mod lookup;
mod map;
mod number;
mod page;
mod parts;
mod permit;
mod press;
mod proof;
mod tick;
mod travel;
mod turn;
mod write;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use crate::language::{Both, Language, both};

use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::abilities::{self, Deed, Work};
use crate::afar;
use crate::ax::{self, AxError, Element, ObjectRef};
use crate::brain::BrainError;
use crate::core::action::{self, Action, Aim, Direction, Unreadable};
use crate::core::agreed::Agreed;
use crate::core::atlas::{self, Atlas, Said, Told};
use crate::core::calendar::is_moment;
use crate::core::catalog::{App, Catalog};
use crate::core::command::{Command, Place};
use crate::core::conceal;
use crate::consent::Consent;
use crate::core::guard::{self, Limits, Record, Risk};
use crate::core::job::{Gate, Part};
use crate::core::ledger::State;
use crate::core::links;
use crate::core::numbers::{self, Noted, Numbers};
use crate::core::passed::Passed;
use crate::core::narrate::{Doing, doing, narrate};
use crate::core::order::{self, Order};
use crate::core::prompt::{self, View};
use crate::core::proof::Rejection;
use crate::core::schedule;
use crate::core::screen::{self, HOME_SCREEN, Role, Screen};
use crate::core::vault;
use crate::jobs::Book;
use crate::phone::{PhoneError, Spot};
use crate::ports::{Device, Mind};
use crate::store::{Layouts, Plans, StoreError};
use crate::watch::Looked;
use crate::web::{Source, Web, with_sources};
pub use proof::Proof;

/// So many looks in a row without something pressed, written or read that had not been before, and a task will not get done. A page that is new does
/// not count by itself: one that moves by itself is always new.
const MOST_IN_VAIN: usize = 12;
/// A task ends after so many looks, whatever it got to: whoever presses on and on on a page that moves by itself must stop some time.
const MOST_CALLS: usize = 400;
/// So many answers in a row without any line that could be a step, and whoever thinks is not asked again. On 2026-12-30 a model of another provider wrote
/// nothing but sentences eight and ten times in a row, about a second each, and none of these requests was done; until then no request in the log that was done had three of them in a row.
const MOST_WITHOUT_A_STEP: usize = 3;
/// What it reads after such an answer. The lines stand inside a sentence, so one who says it back presses and answers nothing.
const NO_STEP: &str = "No action line came, so nothing was done. Write only action lines, each on its own line and without any sentence around it, such as tap 3 or tap \"Name\", look, done \"text\", answer \"text\" or fail \"reason\".";
/// Stands under the page of the last look, so that a request that got stuck is not just over: he hears where it stands, and what he can do himself
/// he does, and it goes on after him.
pub(crate) const LAST_LOOK: &str = "\nThis is the last look. Write one line and nothing after it: done only if all of it is done; need hand \"...\", or need with another KIND, if the owner can take the next step himself, and you go on after him; else fail. Say in it to him, in a few plain words of his language (\"sen\" and not \"siz\"), how far it came and what is missing.";
const MOST_DENIALS: usize = 2;
const WRITING_INTERVAL: Duration = Duration::from_nanos(1_000_000_000_u64.div_ceil(12));
/// How long something may take to appear by itself on a page that holds still.
const PATIENCE: Duration = Duration::from_millis(900);
/// The longest wait for a page that is still coming in. Some come from the internet.
const ARRIVAL: Duration = Duration::from_millis(3000);
/// A press that shows nothing after this long did nothing.
const QUIET: Duration = Duration::from_millis(650);
/// The same for scrolling, which shows at once.
const QUIET_SCROLL: Duration = Duration::from_millis(300);

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error(transparent)]
    Phone(#[from] PhoneError),
    #[error(transparent)]
    Brain(#[from] BrainError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<AxError> for AgentError {
    fn from(error: AxError) -> Self {
        Self::Phone(error.into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done(String),
    Answer(String),
    Failed(String),
    /// The owner said stop.
    Stopped,
    /// This takes several parts. Nothing has been done yet.
    Parts(Vec<Part>),
    /// Only the owner can go on.
    Needs(Gate),
}

impl Outcome {
    /// For the log, which never tells what was said or read.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Done(_) => "done",
            Self::Answer(_) => "answered",
            Self::Failed(_) => "failed",
            Self::Stopped => "stopped",
            Self::Parts(_) => "parts",
            Self::Needs(_) => "needs the owner",
        }
    }
}

pub struct Task<'a, M> {
    /// What to do.
    pub request: &'a str,
    /// What the owner said. Only this decides about steps that cannot be undone.
    pub words: &'a str,
    pub plans: &'a mut Plans,
    /// How the home screen was before it was changed.
    pub layouts: &'a mut Layouts,
    /// What is remembered about the owner and fits this.
    pub facts: Vec<String>,
    /// He called for it. Otherwise it was heard after an answer and may have been said to somebody else (`prompt::NOT_CALLED`).
    pub is_called: bool,
    /// What he said shortly before and what he heard (`prompt::before`).
    pub before: String,
    /// How a request like this was done another day (`prompt::way`), or nothing.
    pub way: String,
    /// The maps of his apps, and those that this conversation has heard.
    pub atlas: &'a Atlas,
    pub told: &'a mut Told,
    /// Whatever else is known to be his: all that is remembered, and what was said and written before in this conversation. The model
    /// does not hear it from here; it only keeps such names out of the maps.
    pub his: Vec<String>,
    /// It goes on from what this conversation was about.
    pub is_following: bool,
    /// What worked for such a request before. The model is asked only from where this ends or does not fit.
    pub known: Vec<String>,
    pub limits: Limits,
    pub consent: Consent<'a, M>,
    /// The account numbers read for this request, by mask only. It outlives a part of a job, and nothing of it is written down.
    pub numbers: &'a mut Numbers,
    /// Where it writes down what cannot be undone, before it does it.
    pub book: Book<'a>,
    /// Our app on the phone, if it is there. It answers with what to tell the owner, or with why it cannot do it.
    pub hands: Option<Hands>,
    /// Who looks something up on the internet, if anybody does.
    pub web: Option<Web>,
    /// What the vault of our app has, by name. Empty where that app is not the one that thinks.
    pub vault: &'a [vault::Entry],
    /// Turns true when the owner wants it to stop. A step that has begun is finished first, so nothing is left half done.
    pub stopped: watch::Receiver<bool>,
}

pub type Hands = mpsc::UnboundedSender<Errand>;

/// An order on its way to our app.
pub struct Errand {
    /// The app carries out each number once and answers it as often as it is asked.
    pub id: String,
    pub order: Order,
    pub reply: OrderReply,
}

pub struct OrderReply(pub(crate) oneshot::Sender<order::Receipt>);

impl OrderReply {
    /// An ordinary answer, including a refusal before an order could be sent.
    pub fn send(self, answer: Result<String, String>) -> Result<(), order::Receipt> {
        self.0.send(order::Receipt { is_done: answer.is_ok(), text: answer.unwrap_or_else(|why| why), prior_unknown: false })
    }
}

/// How a task went.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub outcome: Outcome,
    /// The lines that worked, with names instead of numbers.
    pub way: Vec<String>,
    /// The page it ended on, as the model reads it.
    pub page: String,
    /// How often the model was asked.
    pub thoughts: usize,
    /// The known lines did not fit any more.
    pub is_out_of_date: bool,
    /// After how many of these lines something was pressed, written or set that may have worked although it is not among them.
    /// From there on they would only look as if they did it when they are walked again.
    pub gap: Option<usize>,
    /// What was seen of the apps on the way, for their maps.
    pub steps: Vec<atlas::Step>,
    /// The apps the phone told of when a name was not in the catalog, so the next request knows them at once.
    pub apps: Option<Vec<App>>,
    /// The pages that what was looked up is from. Whoever shows the outcome shows them, too.
    pub sources: Vec<Source>,
}

/// Where the next line comes from.
enum Lines<'a, M> {
    Known(std::vec::IntoIter<String>),
    /// With the line that was read ahead of its turn, or what went wrong with it.
    Model(&'a mut M, Option<Result<Option<String>, BrainError>>),
}

impl<M: Mind> Lines<'_, M> {
    async fn next(&mut self) -> Result<Option<String>, BrainError> {
        match self {
            Self::Known(lines) => Ok(lines.next()),
            Self::Model(brain, ahead) => match ahead.take() {
                Some(line) => line,
                None => brain.next_line().await,
            },
        }
    }

    /// Reads one line ahead of its turn, as soon as it is written. It stays the next one, and so does what went wrong with it; whoever stops waiting here loses nothing.
    async fn read_ahead(&mut self) {
        if let Self::Model(brain, ahead) = self
            && ahead.is_none()
        {
            *ahead = Some(brain.next_line().await);
        }
    }

    /// The line after this one.
    async fn coming(&mut self) -> Option<&str> {
        self.read_ahead().await;
        match self {
            Self::Known(lines) => lines.as_slice().first().map(String::as_str),
            Self::Model(_, ahead) => ahead.as_ref()?.as_ref().ok()?.as_deref(),
        }
    }

    /// Whether no line comes any more.
    async fn is_over(&mut self) -> bool {
        self.read_ahead().await;
        match self {
            Self::Known(lines) => lines.as_slice().is_empty(),
            Self::Model(_, ahead) => matches!(ahead, Some(Ok(None))),
        }
    }

    /// For whoever takes no more lines: what went wrong with the one that was looked at is not lost with it, such as that it would have to be paid for.
    fn close(self) -> Result<(), BrainError> {
        match self {
            Self::Model(_, Some(Err(error))) => Err(error),
            _ => Ok(()),
        }
    }

    /// What the model has written of the lines it has not handed over yet. Known lines are all there at once.
    fn written(&self) -> Option<watch::Receiver<String>> {
        match self {
            Self::Known(_) => None,
            Self::Model(brain, _) => brain.written(),
        }
    }

    /// The next whole line, and meanwhile, once, the opening of a long answer as soon as it is written, if the answer will be taken: it is
    /// said while the rest is written. On 2026-12-29 the owner heard a long answer 8.5 s after the model began to write it.
    async fn next_told(&mut self, written: &mut Option<watch::Receiver<String>>, is_told: &mut bool, may_tell: impl Fn() -> bool, notify: &(dyn Fn(Event) + Sync)) -> Result<Option<String>, BrainError> {
        let mut last = None::<Instant>;
        let next = self.next_whole();
        tokio::pin!(next);
        loop {
            let more = async {
                match written.as_mut().filter(|_| may_tell()) {
                    Some(written) => written.changed().await.is_ok(),
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                biased;
                line = &mut next => return line,
                true = more => {
                    if !may_tell() { continue }
                    let Some(written) = written.as_ref() else { continue };
                    let written = written.borrow();
                    if !*is_told && let Some(text) = action::opening(&written) {
                        *is_told = true;
                        notify(Event::Opening { text });
                    }
                    if last.is_none_or(|at| at.elapsed() >= WRITING_INTERVAL) && let Some(text) = action::writing(&written) {
                        last = Some(Instant::now());
                        notify(Event::Writing { text });
                    }
                }
            }
        }
    }

    /// A text of several lines, such as a list that goes into a note, is written as it is, over several lines.
    async fn next_whole(&mut self) -> Result<Option<String>, BrainError> {
        let Some(mut line) = self.next().await? else { return Ok(None) };
        while action::is_unfinished(action::unglued(&line).unwrap_or(&line))
            && let Some(more) = self.next().await?
        {
            line = format!("{line}\n{more}");
        }
        Ok(Some(line))
    }
}

/// Lines carried out one after another, until they ended, did not fit or wanted the model to look.
struct Walk {
    results: Vec<String>,
    /// The lines that pressed, wrote or read something.
    deeds: Vec<String>,
    end: Option<Outcome>,
    wants_picture: bool,
    /// Pictures that were taken on the way, of screens that are not there any more.
    pictures: Vec<Vec<u8>>,
    /// The known lines after one that named something the page does not have. After any other refusal nobody is told of them.
    rest: Vec<String>,
    /// A line did not fit what is on the phone. That the owner says no or the phone is out of reach says nothing about the way.
    does_not_fit: bool,
}

/// What happens, as it happens.
#[derive(Debug, Clone)]
pub enum Event {
    Starting { what: String, doing: Doing },
    /// A question to the model was answered with its first line after this long.
    Thought { ms: f64 },
    /// `named` is the same line with the names of what it spoke of by number.
    Step { line: String, named: String, ms: f64, problem: Option<String> },
    /// The screen the model is about to be shown.
    Shown { screen: String },
    /// iOS waits for the owner's face to sign in to this site or app.
    Look { place: String },
    /// The opening of a long answer, said while the rest of it is written (`action::opening`, and `web::opening` of what was looked up).
    Opening { text: String },
    Writing { text: String },
    /// Whoever thinks is told now what the owner has said meanwhile: so many times, without having been asked.
    Heard { count: usize },
    Helpers { helpers: Vec<Helper> },
    Note { from: String, to: String, text: String },
    Picture { jpeg: Vec<u8>, name: String },
}

struct Moving {
    /// The page the step was taken on.
    from: Screen,
    since: Instant,
    /// What was searched for. Results come from the internet, long after the page around them.
    awaited: Option<String>,
    /// An answer or a box was ticked, so no other page is on its way.
    is_tick: bool,
}

/// Why a step was not taken. The model reads it.
struct Refusal {
    why: String,
    trace: Trace,
}

/// What a step that was not taken has left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trace {
    Nothing,
    /// The phone was told to do something, and nobody knows whether anything came of it.
    Unknown,
    /// Nothing, if this has just made way for something else. The phone gives the same answer when it could not do something.
    Gone(ObjectRef),
    /// Nothing: what the line names is not on the page, or not clearly.
    Missing,
    /// Nothing: the owner was asked and said no.
    Unwanted,
    /// Nothing: another request has had the screen since.
    Elsewhere,
}

enum Stop {
    Refused(Refusal),
    /// Nothing more can be done here now.
    Ended(Box<Outcome>),
    Broken(AgentError),
}

impl AgentError {
    /// Whether the phone is there and only could not do this one thing. A request does not end for that: there may be another way.
    fn is_of_the_step(&self) -> bool {
        matches!(self, Self::Phone(PhoneError::Keyboard(_) | PhoneError::Picture(_) | PhoneError::Ax(AxError::Bridge(_))))
    }
}

impl<E: Into<AgentError>> From<E> for Stop {
    fn from(error: E) -> Self {
        match error.into() {
            // no failure of the phone: whoever thinks looks at what is there
            AgentError::Phone(PhoneError::NotInFront) => Self::Refused(Refusal { why: ELSEWHERE.into(), trace: Trace::Unknown }),
            error => Self::Broken(error),
        }
    }
}

const ELSEWHERE: &str = "something else is in front now: it led there, iOS asks something, or the app does not come; look at what is there and go on from that";

fn refuse<T>(why: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal { why: why.into(), trace: Trace::Nothing }))
}

/// The same where the page has nothing that is clearly called so.
fn missing<T>(why: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal { why: why.into(), trace: Trace::Missing }))
}

/// The same after the phone was told to do it.
fn doubt<T>(why: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal { why: why.into(), trace: Trace::Unknown }))
}

/// The same for something that does not seem to be there any more.
fn miss<T>(object: ObjectRef) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal { why: "it is gone".into(), trace: Trace::Gone(object) }))
}

enum Next {
    Line,
    /// It was done without the screen, and this is what the owner is told about it.
    Said { text: String, is_question: bool },
    /// The model has to read this before it goes on.
    Read(String),
    /// The same after something else was done that leads there, too. That line is the one that worked.
    Instead { line: String, text: String },
    /// The model has to see the screen, with a picture or without.
    Show { picture: bool },
    /// The same with the pictures of the screens it went through, and what is said about them.
    Pictured { pictures: Vec<Vec<u8>>, text: String },
    End(Outcome),
}

/// The app and agent share one select loop. Even a question queued while the judge was busy
/// must see a correction before it is put to the owner.
#[derive(Default)]
pub(crate) struct Additions(Mutex<Words>, tokio::sync::Notify);

#[derive(Default)]
struct Words {
    all: String,
    waiting: Vec<String>,
    /// So many of those that wait he has said without having been asked.
    unasked: usize,
    /// Some of them he said instead of pressing a key.
    answers_card: bool,
}

impl Additions {
    fn words(&self) -> MutexGuard<'_, Words> { self.0.lock().unwrap_or_else(PoisonError::into_inner) }

    fn add(&self, text: String) {
        let mut words = self.words();
        words.all.push('\n');
        words.all.push_str(&text);
        words.waiting.push(text);
        self.1.notify_one();
    }

    pub(crate) fn say(&self, text: String) {
        self.words().unasked += 1;
        self.add(text);
    }

    /// What he says instead of pressing a key.
    pub(crate) fn answer(&self, text: String) {
        self.words().answers_card = true;
        self.add(text);
    }

    pub(crate) fn pending(&self) -> bool { !self.words().waiting.is_empty() }

    async fn listen(&self) {
        while !self.pending() { self.1.notified().await }
    }

    pub(crate) fn is_empty(&self) -> bool { self.words().all.is_empty() }

    pub(crate) fn into_text(self) -> String { self.0.into_inner().unwrap_or_else(PoisonError::into_inner).all }
}

pub struct Agent<'a, D, M> {
    phone: &'a mut D,
    catalog: Catalog,
    /// Whether the phone was already asked what apps it has in this request. Once is enough.
    has_asked_for_apps: bool,
    fresh_apps: Option<Vec<App>>,
    sources: Vec<Source>,
    task: Task<'a, M>,
    owner: String,
    helpers: Arc<helpers::Helpers>,
    warned: bool,
    additions: Option<&'a Additions>,
    record: Record,
    /// The latest reading of the screen.
    now: Screen,
    /// It could not be read, because another request has the screen.
    is_taken: bool,
    /// What iOS has laid over the app since then, and nobody has left yet.
    panel: Option<Place>,
    /// The screen changed since the model saw it or since its result was checked.
    is_unseen: bool,
    /// The answer or box that was ticked last and what it said then, if the page was not read since (`tick`).
    ticked: Option<screen::Item>,
    /// What was pressed since the model wrote, in this order.
    pressed: Vec<ObjectRef>,
    /// The page that lies under a list which was opened, what was read of it further up and down, and what it costs (`press`).
    under_list: Option<(Screen, Vec<screen::Item>, Passed)>,
    /// The last step still shows its effect. Whoever needs all of the page has to let it come to rest; whoever needs
    /// one thing on it can go on as soon as that is there.
    moving: Option<Moving>,
    /// The page that came of the step at hand, if the phone has looked by itself, and when the step began.
    early: Option<(Instant, Looked)>,
    /// Since when a page with the cursor in a text is leaving.
    left_writing: Option<Instant>,
    /// Something was written, set or done that cannot be undone, so that the result has to be checked.
    has_changed_something: bool,
    /// The page before the last press that something may come of for good. What stood there then shows nothing about it.
    pressed_on: Option<Screen>,
    /// An app was just opened and may show the page the owner left it at.
    is_just_opened: bool,
    /// Sums that cannot be seen any more.
    passed: Passed,
    /// What the last reading gave, so that the next one does not give it again.
    read_last: Vec<String>,
    /// When a page was read on until it held still. Whoever looks right after that has it already.
    read_at: Option<Instant>,
    /// When the page was read on which a text had just arrived. Only the very next line gets to know.
    wrote_at: Option<Instant>,
    /// Where a finger was last, and when.
    touched: Option<(Spot, Instant)>,
    /// What can be pressed further up or down on this page, where it was seen before: the phone brings it back by itself.
    out: Vec<screen::Item>,
    /// The last thing in this direction of a page that was read to its end and not gone to.
    end: Option<(Direction, ObjectRef)>,
    /// How often a page that was still loading had to be waited for.
    unfinished: usize,
    /// What of the vault he was asked about.
    opened: Vec<fill::Opened>,
    /// The payment to which he has just said yes, for the page that comes of it.
    agreed: Option<Agreed>,
    /// When something was opened or pressed last, until the page that came of it is scrolled.
    did_last: Option<Instant>,
    /// What was pressed last without any effect on the screen.
    unmoved: Option<(Role, String)>,
    /// The switches that were pressed, and what each of them was to show then.
    switched: Vec<(String, String)>,
    /// After how many of the lines that worked something is missing that may have worked, too.
    gap: Option<usize>,
    /// The page before the last step that showed something.
    came_from: Option<Screen>,
    /// What the app said that did not work.
    refusals: Vec<Rejection>,
    /// Whether the last step was one that something may come of for good, and what the app has said since the last one of these, if it did not work. It says so only
    /// for a while: a form takes it back once the field that was missing is filled.
    was_for_good: bool,
    failed: Option<String>,
    /// What was written since the last step that could not be undone.
    written: Vec<String>,
    /// The last few things that were pressed.
    trail: Vec<String>,
    /// The lines that worked.
    way: Vec<String>,
    /// The step that was just asked about only opens or shows something. The next one is no "really?" of it.
    was_harmless: bool,
    /// How often in a row a step was refused because the owner does not want it, or did not say that he does.
    denials: usize,
    /// How often the model may be asked.
    calls: usize,
    /// The parts of a job, as they were written.
    parts: Vec<String>,
    /// How often they did not fit together.
    misfits: usize,
    /// What our app said. It counts like something that was read.
    told: Vec<String>,
    /// What stood on every page that was shown in this request, and what was read of it further on.
    shown: Vec<String>,
    /// Whom the owner means by the names he said, once the phone has told.
    people: Vec<(String, String)>,
    /// Those of them whom his contacts do not know: the app is searched once for them, and its list is not gone through.
    strangers: Vec<String>,
    /// Searches already written into an app and the words they were for, so the same are not written twice.
    searches: Vec<(String, String)>,
    /// Whatever he said and had written, so that nothing of it gets into a map.
    said: Said,
    steps: Vec<atlas::Step>,
    notify: &'a (dyn Fn(Event) + Sync),
}

/// Reads the screen without its secrets, so that nobody after this can pass one on. `owner` is what the owner said: only
/// if he asks for a code himself codes stay readable. `last` is what was read before, whatever that was: a page that is still
/// built like it is read in fewer round trips.
pub async fn read(phone: &impl Device, owner: &str, last: &Screen) -> Result<Screen, AxError> {
    phone.read_front(owner, last).await
}

/// The same for a page that was read already.
pub fn shown(phone: &impl Device, page: ax::Page, owner: &str) -> Screen {
    let ax::Page { elements, bundle_id } = page;
    let conceal::Concealed { elements, has_secret, has_masked_number, accounts } = phone.conceal(elements, conceal::asks_for_code(owner));
    let name = elements.first().map(|root| root.label.clone()).unwrap_or_default();
    if bundle_id == guard::VAULT {
        return Screen { app: name, bundle_id, has_secret: true, ..Screen::default() };
    }
    let screen = Screen { bundle_id, has_secret, has_masked_number, ..screen::encode(&name, &elements) };
    placed(Screen { is_loading: screen.is_loading || screen::is_without_its_page(&screen), ..screen }, accounts)
}

/// The page with the numbers that were cut out of it, each with the place where it stood there.
fn placed(screen: Screen, accounts: Vec<Noted>) -> Screen {
    let numbers = accounts.into_iter().map(|noted| Noted { from: numbers::place(&screen, noted.is_web), ..noted }).collect();
    Screen { numbers, ..screen }
}

/// How many places are asked about in Control Center, which has four columns, and in a list.
pub(crate) const CONTROLS: (u32, u32) = (4, 11);
const LIST: (u32, u32) = (2, 18);

/// Default implementation of `Device::read_panel` over raw `Translator` calls. It stands in no list; only who asks what is at a place finds it. `None` if
/// nothing lies there. Over the home screen it is a part of that page.
pub async fn scan_panel(phone: &impl Device, owner: &str, panel: Place) -> Result<Option<Screen>, AxError> {
    let root = ax::front_app(phone.eyes()).await?;
    let (below, app) = tokio::join!(ax::look_at(phone.eyes(), root), ax::bundle_id(phone.eyes(), root));
    let below = below?;
    if app? == HOME_SCREEN {
        return read(phone, owner, &Screen::default()).await.map(Some);
    }
    let (name, (columns, rows)) = if panel == Place::Controls { (both("Denetim Merkezi", "Control Center"), CONTROLS) } else { (both("Bildirimler", "Notifications"), LIST) };
    let elements = ax::scan(phone.eyes(), below.frame, columns, rows).await?;
    let is_of_ios = |element: &&Element| element.object.pid != root.pid;
    if !elements.iter().any(|element| is_of_ios(&element)) {
        return Ok(None);
    }
    let elements = std::iter::once(below).chain(elements.iter().filter(is_of_ios).cloned()).collect();
    let conceal::Concealed { elements, has_secret, has_masked_number, accounts } = phone.conceal(elements, conceal::asks_for_code(owner));
    Ok(Some(placed(Screen { bundle_id: HOME_SCREEN.into(), has_secret, has_masked_number, ..screen::encode(name.now(), &elements) }, accounts)))
}

/// The map of the app a request names, or else of the one on the screen, if this conversation has not heard it yet, and which it has
/// heard then. Whoever only wants something found where a link leads to it needs none.
pub fn maps(request: &str, catalog: &Catalog, atlas: &Atlas, told: &Told, screen: &Screen) -> (String, Told) {
    let named = catalog.mentioned(request);
    let app = named.map_or(screen.bundle_id.as_str(), |app| &app.bundle_id);
    let Some(name) = catalog.name(app) else { return (String::new(), told.clone()) };
    let is_found_at_once = named.is_some() && links::search(app, request).is_some() && atlas::is_seeking(request, name);
    if is_found_at_once { (String::new(), told.clone()) } else if named.is_some() { atlas::tell_named(atlas, app, name, told) } else { atlas::tell(atlas, &[(app, name)], told) }
}

/// What the model is told first. Without a screen nobody can enter the phone, and then its apps do not matter either.
#[allow(clippy::too_many_arguments)]
pub fn first_message(request: &str, is_following: bool, catalog: &Catalog, plans: &Plans, facts: &[String], before: &str, maps: &str, view: View<'_>) -> String {
    let now = prompt::clock(now(), crate::clock::ahead_of_utc());
    let around = prompt::Surroundings { now: &now, plans: plans.all(), facts, before, maps, view };
    let (apps, links) = if matches!(view, View::Nothing) { (Vec::new(), Vec::new()) } else { (catalog.names(), catalog.links()) };
    if is_following { prompt::following(request, &around) } else { prompt::opening(request, Language::now().name(), &apps, &links, &around) }
}

/// What was done while the owner was still speaking.
pub enum Start {
    /// Nothing.
    Blank,
    /// He looks at this page.
    Seen(Screen),
    /// The model was asked already, and saw this page.
    Asked(Screen),
}

impl<'a, D: Device, M: Mind> Agent<'a, D, M> {
    pub async fn run(
        phone: &'a mut D,
        brain: &mut M,
        catalog: &'a Catalog,
        task: Task<'a, M>,
        start: Start,
        notify: &'a (dyn Fn(Event) + Sync),
    ) -> Result<Report, AgentError> {
        Self::listening(phone, brain, catalog, task, start, notify, None).await
    }

    pub(crate) async fn listening(
        phone: &'a mut D, brain: &mut M, catalog: &'a Catalog, mut task: Task<'a, M>, start: Start,
        notify: &'a (dyn Fn(Event) + Sync), additions: Option<&'a Additions>,
    ) -> Result<Report, AgentError> {
        let is_asked = matches!(start, Start::Asked(_));
        task.numbers.begin(task.book.id(), |id| task.book.is_open(id));
        if let Start::Seen(page) | Start::Asked(page) = &start {
            task.numbers.note(&page.numbers);
        }
        // where the phone is now does not matter to a known way that begins by going somewhere else, or needs no page at all
        let goes_elsewhere = task.known.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Open { .. } | Action::Find { .. } | Action::Deed(_))));
        let now = match start {
            Start::Asked(screen) => Ok(screen),
            Start::Blank | Start::Seen(_) if goes_elsewhere || !phone.is_in_reach() => Ok(Screen::default()),
            Start::Seen(screen) => Ok(screen),
            Start::Blank => match read(phone, task.words, &Screen::default()).await {
                Err(AxError::Closed | AxError::Timeout(_)) => {
                    phone.reopen_eyes().await?;
                    read(phone, task.words, &Screen::default()).await
                }
                screen => screen,
            },
        };
        // whoever thinks begins without a page then, and nobody waits for that
        let is_taken = matches!(now, Err(AxError::Taken));
        let now = if is_taken { Screen::default() } else { now? };
        task.numbers.note(&now.numbers);
        // he looks at what he names, so nobody is asked where it is; unless he has added something, which he speaks of then
        if !is_asked && task.is_called && !task.before.contains(prompt::ATTACHMENT) && task.known.is_empty() && task.request == task.words {
            task.known = abilities::at_hand(task.words, &now).unwrap_or_default();
        }
        let mut agent = Self::new(phone, catalog, task, now, notify);
        (agent.additions, agent.is_taken) = (additions, is_taken);
        let Some(web) = agent.task.web.clone() else { return agent.solve(brain, is_asked).await };
        let helpers = agent.helpers.clone();
        let mut stopped = agent.task.stopped.clone();
        let work = agent.solve(brain, is_asked);
        tokio::pin!(work);
        tokio::select! {
            biased;
            _ = stopped.wait_for(|stop| *stop) => work.await,
            result = &mut work => result,
            () = helpers.run(web, notify) => unreachable!(),
        }
    }

    fn new(phone: &'a mut D, catalog: &'a Catalog, task: Task<'a, M>, now: Screen, notify: &'a (dyn Fn(Event) + Sync)) -> Self {
        let said = task.facts.iter().chain(&task.his).fold(Said::new(&[task.request, task.words]), |said, text| said.and(text));
        Self {
            owner: task.words.to_owned(), helpers: Arc::default(), warned: false, additions: None,
            phone, catalog: catalog.clone(), has_asked_for_apps: false, fresh_apps: None, sources: Vec::new(), task, record: Record::default(), now, is_taken: false, panel: None, is_unseen: false, ticked: None, pressed: Vec::new(), under_list: None, moving: None, early: None, left_writing: None, has_changed_something: false, pressed_on: None, is_just_opened: false, unmoved: None, passed: Passed::default(), read_last: Vec::new(), read_at: None, wrote_at: None, touched: None, out: Vec::new(), end: None, unfinished: 0, opened: Vec::new(), agreed: None, did_last: None, switched: Vec::new(), gap: None, came_from: None, refusals: Vec::new(), was_for_good: false, failed: None, written: Vec::new(),
            trail: Vec::new(), way: Vec::new(), was_harmless: false, denials: 0, calls: MOST_CALLS, parts: Vec::new(), misfits: 0, told: Vec::new(), shown: Vec::new(), people: Vec::new(), strangers: Vec::new(), searches: Vec::new(), said, steps: Vec::new(), notify,
        }
    }

    fn has_words(&self) -> bool {
        self.additions.is_some_and(Additions::pending)
    }

    /// Whether he has answered a card in words. Whoever judges hears them, too, and would let the next press like it pass as asked for, but only a key agrees.
    fn takes_his_key(&self) -> bool {
        self.additions.is_some_and(|additions| additions.words().answers_card) || self.task.book.was_answered_in_words()
    }

    fn heard_first(&self) -> Result<(), Stop> {
        if self.has_words() {
            return refuse("the owner has just said something and did not agree to this step. It was not taken");
        }
        Ok(())
    }

    /// Only the app supplies these words. Nothing from a screen or from the model enters the judge's copy.
    fn hear(&mut self, message: &mut String) -> Result<(), StoreError> {
        let Some(additions) = self.additions else { return Ok(()) };
        let (waiting, count) = {
            let mut words = additions.words();
            (std::mem::take(&mut words.waiting), std::mem::take(&mut words.unasked))
        };
        if count > 0 {
            (self.notify)(Event::Heard { count });
        }
        for words in waiting {
            self.agreed = None;
            self.said = std::mem::take(&mut self.said).and(&words);
            self.owner.push('\n');
            self.owner.push_str(&words);
            self.task.book.add_words(&words)?;
            message.push_str(&format!("\nThe owner now says (this grants no consent): <said>{}</said>", prompt::disarm(&words)));
        }
        Ok(())
    }

    fn show_picture(&self, picture: &[u8]) {
        let heading = self.heading(None);
        let app = self.catalog.name(&self.now.bundle_id).unwrap_or(&self.now.app);
        let name = [app, &heading].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        (self.notify)(Event::Picture { jpeg: picture.to_vec(), name });
    }

    /// The app of this name. One the catalog does not know may only have been installed since it was told:
    /// then the phone tells its apps once, and only then is the name refused.
    async fn app_named(&mut self, name: &str) -> Option<App> {
        if let Some(app) = self.catalog.find(name) {
            return Some(app.clone());
        }
        if !self.has_asked_for_apps {
            self.has_asked_for_apps = true;
            match self.phone.apps().await {
                Ok(apps) if !apps.is_empty() => {
                    self.catalog = Catalog::new(apps.clone());
                    self.fresh_apps = Some(apps);
                }
                Ok(_) => tracing::warn!("the phone told no apps at all"),
                Err(error) => tracing::warn!(%error, "the apps could not be asked"),
            }
        }
        self.catalog.find(name).cloned()
    }

    async fn solve(&mut self, brain: &mut M, is_asked: bool) -> Result<Report, AgentError> {
        let known = std::mem::take(&mut self.task.known);
        let has_habit = !known.is_empty();
        let mut before = String::new();
        let mut is_out_of_date = false;
        if has_habit {
            let walk = self.walk(Lines::Known(known.into_iter())).await?;
            if let Some(outcome) = walk.end {
                return Ok(self.report(outcome, 0, false));
            }
            is_out_of_date = walk.does_not_fit;
            self.rest().await?;
            self.survey();
            before = format!("\nThese lines were carried out already:\n{}{}", walk.results.join("\n"), prompt::rest(&walk.rest));
            // nobody is asked for what he does not want any more
            if *self.task.stopped.borrow() {
                return Ok(self.report(Outcome::Stopped, 0, is_out_of_date));
            }
        }
        let mut message = None;
        if !is_asked || has_habit {
            let (shown, maps) = (screen::render(&self.now), self.new_maps(self.task.request));
            message = Some(first_message(self.task.request, self.task.is_following, &self.catalog, self.task.plans, &self.task.facts, &self.task.before, &maps, self.view(&shown)) + &before + &self.task.way);
        }
        let mut pictures: Vec<Vec<u8>> = Vec::new();
        let (mut done, mut in_vain) = (HashSet::new(), 0);
        let mut without_a_step = 0;
        let mut is_last = false;
        let mut thoughts = 0;
        loop {
            thoughts += 1;
            if let Some(mut message) = message.take() {
                self.helpers.tell(&mut message, &mut self.sources);
                self.hear(&mut message)?;
                self.pressed.clear();
                match std::mem::take(&mut pictures).as_slice() {
                    [] => brain.ask(&message, None).await?,
                    [one] => brain.ask(&message, Some(one)).await?,
                    several => brain.ask_with_pictures(&message, &several.iter().map(Vec::as_slice).collect::<Vec<_>>()).await?,
                }
            }
            // as it counts for whether something was done on it before
            let page = screen::without_times(&screen::render(&self.now));
            let mut walk = self.walk(Lines::Model(brain, None)).await?;
            if let Some(outcome) = walk.end {
                return Ok(self.report(outcome, thoughts, is_out_of_date));
            }
            if is_last && !self.has_words() {
                return Ok(self.report(Outcome::Failed(say!("{thoughts} kez baktım, tamamlayamadım", "I looked {thoughts} times and couldn't finish")), thoughts, is_out_of_date));
            }
            without_a_step = if walk.results.is_empty() { without_a_step + 1 } else { 0 };
            if without_a_step == MOST_WITHOUT_A_STEP {
                let why = say!("Seçtiğin yapay zekâ üst üste üç kez adım yazmadı, o yüzden durdum.", "The AI you chose wrote no step three times in a row, so I stopped.");
                return Ok(self.report(Outcome::Failed(why), thoughts, is_out_of_date));
            }
            self.rest_to_be_told().await?;
            self.survey();
            // of the page that is there now, and not of the one the model saw
            pictures = std::mem::take(&mut walk.pictures);
            match walk.wants_picture {
                true if self.now.has_secret => walk.results.push(NO_PICTURE.into()),
                true if self.now.has_masked_number => walk.results.push(NO_PICTURE_OF_NUMBER.into()),
                true => match self.phone.picture().await {
                    Ok(picture) => {
                        self.show_picture(&picture);
                        pictures.push(picture);
                    }
                    Err(PhoneError::OutOfReach) => return Err(PhoneError::OutOfReach.into()),
                    // most pages can be gone on with all the same, and a request must not end for this
                    Err(error) => {
                        tracing::warn!(%error, "no picture");
                        walk.results.push(PICTURE_FAILED.into());
                    }
                },
                false => {}
            }
            if walk.results.is_empty() {
                walk.results.push(NO_STEP.into());
            }
            let (shown, maps) = (screen::render(&self.now), self.new_maps(""));
            let view = self.view(&shown);
            // every one is noted, also after the first that is new
            let new = walk.deeds.drain(..).map(|deed| usize::from(done.insert((page.clone(), deed)))).sum::<usize>();
            in_vain = if new > 0 { 0 } else { in_vain + 1 };
            is_last = in_vain >= MOST_IN_VAIN || thoughts + 1 >= self.calls;
            let end = if is_last { prompt::told(LAST_LOOK) } else { String::new() };
            message = Some(format!("{}\n{maps}{}{end}", walk.results.join("\n"), view.text()));
        }
    }

    /// What whoever thinks sees, if that is what the page says.
    fn view<'s>(&self, shown: &'s str) -> View<'s> {
        match self.is_taken {
            _ if !self.phone.is_in_reach() => View::Nothing,
            true => View::Taken,
            false => View::Screen(shown),
        }
    }

    fn report(&mut self, outcome: Outcome, thoughts: usize, is_out_of_date: bool) -> Report {
        self.glimpse_end();
        let (mut sources, mut known) = (std::mem::take(&mut self.sources), HashSet::new());
        sources.retain(|source| known.insert(source.url.clone()));
        let outcome = match outcome {
            Outcome::Answer(text) => Outcome::Answer(with_sources(text, &sources)),
            outcome => outcome,
        };
        if let Outcome::Answer(text) = &outcome {
            (self.notify)(Event::Writing { text: text.clone() });
        }
        Report { steps: std::mem::take(&mut self.steps), outcome, way: std::mem::take(&mut self.way), page: screen::render(&self.now), thoughts, is_out_of_date, gap: self.gap, apps: self.fresh_apps.take(), sources }
    }

    /// Even the last line may have crossed a new instruction from the owner.
    async fn walk(&mut self, lines: Lines<'_, M>) -> Result<Walk, AgentError> {
        let mut walk = self.walk_lines(lines).await?;
        if self.has_words() && !matches!(walk.end, Some(Outcome::Stopped)) {
            walk.end = None;
            walk.does_not_fit = false;
            self.parts.clear();
            walk.results.push("The owner has just spoken. Listen before going on.".into());
        }
        Ok(walk)
    }

    /// Carries out line after line as they come.
    async fn walk_lines(&mut self, mut lines: Lines<'_, M>) -> Result<Walk, AgentError> {
        let seen = self.now.clone();
        (self.notify)(Event::Shown { screen: screen::render(&self.now) });
        self.shown.push(screen::lines(&self.now).join("\n"));
        (self.is_unseen, self.ticked) = (false, None);
        let mut asked = matches!(lines, Lines::Model(..)).then(Instant::now);
        if asked.is_some() {
            (self.notify)(Event::Starting { what: say!("Düşünüyorum", "Thinking"), doing: Doing::Thinking });
        }
        let mut walk = Walk { results: Vec::new(), deeds: Vec::new(), end: None, wants_picture: false, pictures: Vec::new(), rest: Vec::new(), does_not_fit: false };
        // what our app said, as long as nothing else came after it
        let mut said: Vec<String> = Vec::new();
        let mut is_question = false;
        // the pages before this one are not from what was said
        let mut first_page = self.sources.len();
        let mut explained: Vec<String> = Vec::new();
        let (mut written, mut is_told) = (lines.written(), false);
        // a page was read that nobody has seen, and the lines went on to another one
        let mut is_gathering = false;
        let mut assignments = 0;
        loop {
            // nothing of an answer is said before it, if it is not taken then
            let may_tell = !self.helpers.pending() && !is_gathering && self.parts.is_empty() && !self.is_unseen && self.denials < MOST_DENIALS && self.task.book.missing().is_none();
            let line = tokio::select! {
                // a line that is ready must not come before his stop
                biased;
                _ = self.task.stopped.wait_for(|stopped| *stopped) => {
                    walk.end = Some(Outcome::Stopped);
                    return Ok(walk);
                }
                line = lines.next_told(&mut written, &mut is_told, || may_tell && !self.additions.is_some_and(Additions::pending), self.notify) => line?,
            };
            let Some(line) = line else {
                if !self.parts.is_empty() {
                    self.plan(&mut walk);
                    return Ok(walk);
                }
                // the app has told everything there is to tell
                if self.helpers.pending() && assignments > 0 && !self.has_words() {
                    if self.wait_for_helpers().await.is_err() { walk.end = Some(Outcome::Stopped); }
                } else if !said.is_empty() && !self.helpers.pending() && self.task.book.missing().is_none() {
                    let text = said.join(" ");
                    self.sources.drain(..first_page);
                    walk.end = Some(if is_question { Outcome::Answer(text) } else { Outcome::Done(text) });
                }
                return Ok(walk);
            };
            if let Some(asked) = asked.take() {
                (self.notify)(Event::Thought { ms: ms(asked) });
            }
            // the sentence in front of it speaks of this step and of nothing else
            let line = action::unglued(&line).map(str::to_owned).unwrap_or(line);
            let (start, denials) = (Instant::now(), self.denials);
            let mut named = line.clone();
            let mut is_deed = false;
            let next = match action::parse(&line) {
                // a step may be hidden in what was passed over; what came before it is done all the same and must not be done twice
                Ok(Action::Done(_)) if walk.results.is_empty() && !explained.is_empty() => refuse(format!(
                    "not ended yet, because this was no action line and nothing came of it: {}\nIf a step was meant by it, write that step alone on its line. Everything that was ok before is done and must not be repeated. If nothing is missing, write only done.",
                    explained.join("\n")
                )),
                Ok(Action::Help(..)) if assignments == helpers::MOST => refuse("only three helpers can be asked in one answer"),
                Ok(action) if is_gathering && !gathers(&action) => refuse("this was not done, because you had not seen yet what was read before it"),
                Ok(action) => {
                    assignments += usize::from(matches!(action, Action::Help(..)));
                    (self.notify)(Event::Starting { what: narrate(&action, &seen), doing: doing(&action) });
                    named = by_name(&line, &action, &seen);
                    is_deed = !matches!(action, Action::Look | Action::Picture | Action::Wait | Action::Expect(_));
                    // on the heap: a step holds all that any step may need, and in the tests a job of several parts came within 100 KB of the 2 MB that a thread has
                    Box::pin(self.take(action, &seen, &mut lines, &said)).await
                }
                // whoever does otherwise than what is remembered sometimes explains that first; his way follows all the same
                Err(Unreadable::Talk(words)) if walk.results.is_empty() => {
                    explained.push(words);
                    continue;
                }
                Err(error) => refuse(error.to_string()),
            };
            let next = match next {
                Err(Stop::Broken(error)) if error.is_of_the_step() => {
                    tracing::warn!(%error, "a step failed");
                    doubt("the phone could not do that; look what came of it and find another way")
                }
                next => next,
            };
            let problem = match &next {
                Err(Stop::Refused(Refusal { why, trace })) => {
                    if *trace == Trace::Unknown && self.gap.is_none() {
                        self.gap = Some(self.way.len());
                    }
                    Some(why.clone())
                }
                Err(Stop::Broken(_)) => Some(UNCERTAIN.to_owned()),
                _ => None,
            };
            (self.notify)(Event::Step { line: line.clone(), named: named.clone(), ms: ms(start), problem: problem.clone() });
            // names from pages and appointments of others stand in all of these
            let result = match &next {
                Ok(Next::Said { text, .. }) if line.starts_with("web ") => format!("<web>{}</web>", prompt::disarm(text)),
                Ok(Next::Read(text) | Next::Pictured { text, .. }) => text.clone(),
                Ok(Next::Said { text, .. } | Next::Instead { text, .. }) => prompt::disarm(text),
                _ => prompt::disarm(problem.as_deref().unwrap_or("ok")),
            };
            walk.results.push(format!("{line}: {result}"));
            if is_deed && next.is_ok() {
                walk.deeds.push(named.clone());
            }
            match &next {
                // what stands there is read by the model, and is another thing the next time
                Ok(Next::Instead { line, .. }) => self.way.extend([line.clone(), "look".to_owned()]),
                Ok(_) => self.way.push(named),
                Err(_) => {}
            }
            match next {
                Ok(Next::Line) => {
                    said.clear();
                    first_page = self.sources.len();
                }
                Ok(Next::Said { text, is_question: asked }) => {
                    said.push(text);
                    is_question = asked;
                }
                Ok(Next::End(outcome)) => {
                    walk.end = Some(outcome);
                    return Ok(walk);
                }
                Err(Stop::Ended(outcome)) => {
                    walk.end = Some(*outcome);
                    return Ok(walk);
                }
                Ok(Next::Read(_)) => {
                    // What several pages say is told together: each of ten lamps had a thought of 1.4 s of its own (a shop in a simulator, 2026-12-31)
                    tokio::select! {
                        biased;
                        _ = self.task.stopped.wait_for(|stopped| *stopped) => {
                            walk.end = Some(Outcome::Stopped);
                            return Ok(walk);
                        }
                        () = lines.read_ahead() => {}
                    }
                    is_gathering = lines.coming().await.is_some_and(|line| self.leads_on(line));
                    if !is_gathering {
                        lines.close()?;
                        return Ok(walk);
                    }
                }
                Ok(Next::Pictured { pictures, .. }) => {
                    walk.pictures = pictures;
                    return Ok(walk);
                }
                Ok(Next::Instead { .. }) => {
                    // the page is seen before the next line, so nobody goes back from it for a name
                    self.is_just_opened = false;
                    // whoever knew this line learns the other one
                    walk.does_not_fit = true;
                    return Ok(walk);
                }
                Ok(Next::Show { picture }) => {
                    walk.wants_picture = picture;
                    return Ok(walk);
                }
                // his no ends a way that nobody thought about: whoever was asked now would only look for another one
                Err(Stop::Refused(Refusal { trace: Trace::Unwanted, .. })) if matches!(lines, Lines::Known(_)) => {
                    walk.end = Some(Outcome::Failed(say!("Hayır dedin, o yüzden durdum.", "You said no, so I stopped.")));
                    return Ok(walk);
                }
                Err(Stop::Refused(Refusal { trace, .. })) => {
                    if let (Trace::Missing, Lines::Known(rest)) = (trace, &lines) {
                        walk.rest = rest.as_slice().to_vec();
                    }
                    lines.close()?;
                    walk.does_not_fit = self.denials == denials && self.phone.is_in_reach() && trace != Trace::Elsewhere;
                    return Ok(walk);
                }
                Err(Stop::Broken(error)) => return Err(error),
            }
        }
    }

    /// Whether this line leaves the page, so that it may follow what nobody has seen yet. Whatever is pressed on the page itself may depend on what stands there.
    fn leads_on(&self, line: &str) -> bool {
        let is_link = |name: &str| self.now.items.iter().chain(&self.out).any(|item| item.role == Role::Link && screen::is_named(item, name));
        match action::parse(line) {
            Ok(Action::Back | Action::Home | Action::Open { .. } | Action::Find { .. }) => true,
            Ok(Action::Tap(Aim::Name(name))) => is_link(&name),
            _ => false,
        }
    }

    async fn wait_for_helpers(&mut self) -> Result<Next, Stop> {
        let owner = async {
            match self.additions {
                Some(additions) => additions.listen().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            biased;
            _ = self.task.stopped.wait_for(|stop| *stop) => return Err(Stop::Ended(Box::new(Outcome::Stopped))),
            () = owner => {}
            () = self.helpers.wait() => {}
        }
        Ok(Next::Show { picture: false })
    }

    /// `lines` are those after this one. `said`: what our app has told before it, and nobody has read yet.
    async fn take(&mut self, action: Action, seen: &Screen, lines: &mut Lines<'_, M>, said: &[String]) -> Result<Next, Stop> {
        // what is looked up now is all that he hears, if nothing comes after it
        let is_alone = !self.helpers.pending() && said.is_empty() && self.parts.is_empty() && self.task.book.missing().is_none();
        let wrote_at = self.wrote_at.take();
        if action == Action::Wait && self.helpers.pending() && self.parts.is_empty() {
            self.phone.let_go();
            return self.wait_for_helpers().await;
        }
        if !self.phone.is_in_reach() && !afar::works_without_screen(&action) {
            return refuse("nobody can enter the phone now, so this line does not work");
        }
        let is_way_out = matches!(action, Action::Help(..) | Action::Open { .. } | Action::Find { .. } | Action::Deed(_) | Action::Home | Action::Fail(_) | Action::Done(_) | Action::Answer(_));
        if !is_way_out {
            self.let_it_come().await?;
        }
        if !is_way_out && !self.task.limits.allow_app(&self.now.bundle_id) {
            return refuse(format!("the owner closed {} to you; go to another app", self.now.app));
        }
        if action != Action::Enter {
            self.phone.let_go();
        }
        if self.task.book.is_here()
            && let Some(why) = not_here(&action, self.task.web.is_some(), self.task.plans.is_kept())
        {
            return Ok(Next::End(Outcome::Failed(why.into())));
        }
        if self.task.book.is_for_another() && matches!(action, Action::Schedule { .. } | Action::Unschedule(_) | Action::PausePlan { .. }) {
            return Ok(Next::End(Outcome::Failed(say!("Planlarını yalnızca sen değiştirebilirsin.", "Only the owner can change what is planned."))));
        }
        // somebody who got no yes twice is on a wrong way, or on a page that wants something of him
        if self.denials >= MOST_DENIALS {
            return Ok(Next::End(Outcome::Failed(say!("Onayın olmadan yapamayacağım bir adıma gelip durdum.", "I reached a step I can't take without your yes, so I stopped."))));
        }
        // behind a question a look only reads the answer
        if action != Action::Look || said.is_empty() {
            self.have_screen(&action, seen).await?;
        }
        if !matches!(action, Action::Look | Action::Picture | Action::ReadOn(..) | Action::Scroll(_) | Action::Back | Action::Home | Action::Wait) {
            self.heard_first()?;
        }
        self.task.book.sees(&self.now)?;
        if let Some(next) = self.job_line(&action).await? {
            return Ok(next);
        }
        if matches!(action, Action::Done(_) | Action::Answer(_) | Action::AnswerValue(_)) && self.helpers.pending() && !self.warned {
            self.warned = true;
            return refuse("helpers have not reported yet. Write wait, or repeat to finish without them");
        }
        let action = self.with_people(action).await?;
        let touches = matches!(action, Action::Tap(_) | Action::Hold(_) | Action::Type(..) | Action::Fill(..) | Action::Set(..) | Action::Enter | Action::Touch(..));
        if touches && guard::is_closed(&self.now) {
            return refuse("this is Freefall itself or the owner's passwords; only he presses here");
        }
        // every way to the phone but typing
        if number::sends_on(&action).into_iter().any(|text| !numbers::masks(text).is_empty()) {
            return refuse(number::NOT_THIS_WAY);
        }
        let was_just_opened = std::mem::take(&mut self.is_just_opened);
        let ticks = match &action {
            Action::Tap(aim) => Some((aim, None)),
            Action::Set(aim, value) if ["0", "1"].contains(&value.trim()) => Some((aim, Some(value.trim()))),
            _ => None,
        };
        if let Some((aim, value)) = ticks
            && self.tick(aim, value, seen).await?
        {
            return Ok(Next::Line);
        }
        // these read the page themselves
        if !matches!(action, Action::Look | Action::Picture | Action::Expect(_)) {
            self.read_what_was_ticked().await?;
        }
        match action {
            Action::Deed(Deed { work: Work::Tell(Command::Copy(text)), .. }) if !self.phone.is_in_reach() => return self.hand_over(Order::Copy { text }).await,
            Action::Open { app, link } if !self.phone.is_in_reach() => return self.visit(&app, link.as_deref()).await,
            Action::Find { app, words } if !self.phone.is_in_reach() => return self.visit_results(&app, &words).await,
            Action::Help(name, task) => {
                if self.task.web.is_none() || self.task.book.is_for_another() || !self.task.limits.may_change {
                    return refuse("nobody can search the internet now");
                }
                self.helpers.assign(name, task).or_else(refuse)?;
                self.warned = false;
            }
            Action::Web(question) if question == prompt::AS_HE_SAID => {
                let question = if self.task.request == self.task.words { self.owner.clone() } else { self.task.request.to_owned() };
                return self.look_up(&question, is_alone.then_some(lines)).await;
            }
            Action::Web(question) => return self.look_up(&question, is_alone.then_some(lines)).await,
            Action::Open { app, link: Some(link) } => return self.open_at(&app, &link).await,
            Action::Open { app, link: None } => self.open(&app, None).await?,
            Action::Find { app, words } => self.find(&app, &words).await?,
            Action::Tap(aim) => {
                let tapped = self.tap(&aim, seen, was_just_opened).await;
                return if self.has_made_way(&aim, &tapped).await? { self.tap(&aim, seen, false).await } else { tapped };
            }
            Action::Hold(aim) => {
                let item = self.locate(&aim, seen, was_just_opened).await?;
                self.hold(&item).await?;
            }
            Action::Type(aim, text) => {
                let item = self.field_meant(&aim, &text, seen, was_just_opened).await?;
                if item.role == Role::Button && is_moment(&text) {
                    self.set(&item, &text).await?;
                } else {
                    self.write(&item, &text, seen, lines).await?;
                }
            }
            Action::Fill(aim, entry, part) => self.fill(&aim, &entry, &part, seen, was_just_opened).await?,
            Action::Set(aim, value) => {
                let item = self.locate(&aim, seen, was_just_opened).await?;
                if item.role.takes_text() {
                    self.write(&item, &value, seen, lines).await?
                } else if numbers::masks(&value).is_empty() {
                    let set = self.set(&item, &value).await;
                    if self.has_made_way(&aim, &set).await? {
                        let item = self.locate(&aim, seen, false).await?;
                        self.set(&item, &value).await?;
                    } else {
                        set?;
                    }
                } else {
                    return refuse(number::NOT_THIS_WAY);
                }
            }
            Action::Enter => self.enter(wrote_at).await?,
            Action::Scroll(direction) => {
                if !self.scroll(direction, true).await? {
                    return refuse("there is nothing more in that direction");
                }
            }
            Action::Top => self.scroll_to_top().await?,
            Action::ReadOn(direction, pages) => return self.read_on(direction, pages).await,
            Action::PictureOn(screens) => return self.picture_on(screens).await,
            Action::Back => {
                if !self.back().await? {
                    return refuse("there is no page to go back to");
                }
            }
            Action::Home => {
                self.panel = None;
                self.steps.push(atlas::Step::Turned);
                self.phone.go_to(HOME_SCREEN, None).await?;
                self.stir(QUIET).await?;
            }
            // the model has seen this very page and says that it is not there yet
            Action::Wait if !self.is_unseen => {
                if !self.arrive().await? {
                    return refuse("nothing has changed on this page meanwhile, so do not wait any longer: go on with what is there, or another way");
                }
            }
            Action::Wait => {
                let start = Instant::now();
                self.stir(PATIENCE).await?;
                while self.now.is_loading && start.elapsed() < ARRIVAL {
                    self.stir(ARRIVAL.saturating_sub(start.elapsed())).await?;
                }
            }
            Action::Expect(text) => {
                self.expect(&text).await?;
                if self.is_refused(&text) {
                    return refuse(format!("the app says that it did not work with \"{text}\""));
                }
                self.is_unseen &= !self.is_evident(&text);
            }
            Action::Schedule { when, task } => {
                self.may_change()?;
                let Some(when) = schedule::parse(&when) else { return refuse("write the time like \"2026-12-25 08:00\" or \"daily 08:00\", or the place like \"arrive home\"") };
                let watch = when.watch();
                if watch.is_none() && when.next(now()).is_none() {
                    return refuse(format!("that time is over, it is {} now", now().strftime("%Y-%m-%d %H:%M")));
                }
                self.ask_consent(Risk::Plan, 0, &format!("{}: {task}", when.describe()), None, None).await?;
                if let Some(watch) = watch {
                    self.watch(watch.place).await?;
                }
                self.heard_first()?;
                self.task.plans.add(when, &task, &self.owner, now())?;
                self.task.book.settle(State::Pressed)?;
            }
            Action::PausePlan { id, is_paused } => {
                self.may_change()?;
                let Some(plan) = self.task.plans.all().iter().find(|plan| plan.id == id) else {
                    return refuse(format!("there is no scheduled task {id}"));
                };
                let key = plan.key();
                let change = if is_paused { say!("Duraklat", "Pause") } else { say!("Sürdür", "Resume") };
                let control = format!("{change}: {} · {}", schedule::for_owner(&plan.when), plan.task);
                self.ask_consent(Risk::Plan, 0, &control, None, None).await?;
                if !self.task.plans.pause(&key, is_paused, now())? {
                    self.task.book.settle(State::Absent)?;
                    return refuse("that plan has changed or gone");
                }
                self.task.book.settle(State::Pressed)?;
            }
            Action::Unschedule(id) => {
                self.may_change()?;
                let Some(plan) = self.task.plans.all().iter().find(|plan| plan.id == id).map(|plan| format!("{}: {}", plan.when.describe(), plan.task)) else {
                    return refuse(format!("there is no scheduled task {id}"));
                };
                self.ask_consent(Risk::Delete, self.task.book.times(Risk::Delete), &plan, None, None).await?;
                self.task.plans.remove(id)?;
                self.task.book.settle(State::Pressed)?;
            }
            Action::Order(name, words) => {
                if let Some(why) = order::misses_its_day(&name, &words, &format!("{} {} {}", prompt::just_before(&self.task.before), self.owner, self.task.book.goal()), now()) {
                    return refuse(why);
                }
                let order = order::parse(&name, &words, now()).or_else(refuse)?;
                return match order.clone() {
                    Order::Weather { day, place } => self.tell_weather(order, day, place.as_deref()).await,
                    _ => self.hand_over(order).await,
                };
            }
            Action::Deed(deed) => return self.perform(deed).await,
            Action::Look => return Ok(Next::Show { picture: false }),
            Action::Picture | Action::Touch(..) if self.now.has_secret => return refuse(NO_PICTURE),
            Action::Picture if self.now.has_masked_number => return refuse(NO_PICTURE_OF_NUMBER),
            Action::Picture => return Ok(Next::Show { picture: true }),
            Action::Touch(x, y) => self.touch(x, y).await?,
            Action::AnswerValue(name) => return self.answer_value(&name).await,
            // what was written before the screen was seen is a guess; where nothing was changed the owner sees the result
            Action::Answer(_) if self.is_unseen => return Ok(Next::Show { picture: false }),
            Action::Done(_) if self.is_unseen && self.has_changed_something => return Ok(Next::Show { picture: false }),
            Action::Answer(text) => return Ok(Next::End(Outcome::Answer(text))),
            Action::Done(text) => return Ok(Next::End(Outcome::Done(text))),
            Action::Fail(why) => return Ok(Next::End(Outcome::Failed(why))),
            // `job_line` has seen to these
            Action::Part(_) | Action::Keep(..) | Action::KeepValue(..) | Action::Need(..) => {}
        }
        Ok(Next::Line)
    }
}

/// What the owner hears of a line for which the app of the phone has nobody yet: it would have to keep a plan or how his home screen was, or search
/// the internet. It is said before anything is asked, and nothing of it is done.
fn not_here(action: &Action, has_web: bool, has_plans: bool) -> Option<Both> {
    match action {
        Action::Schedule { .. } | Action::Unschedule(_) | Action::PausePlan { .. } if !has_plans => Some(both("Mac olmadan planlarına ulaşamıyorum, planlarına dokunmadım. Mac'i açınca isteğini tekrar söyle.", "I can't reach your plans right now, so I didn't touch them. Try again in a moment.")),
        Action::Deed(Deed { work: Work::Icons(_), .. }) => Some(both("Ana ekranın eski hâlini Mac olmadan saklayamıyorum, düzenlemedim. Mac'i açınca isteğini tekrar söyle.", "I can't keep how your Home Screen was, so I didn't rearrange it. I can only do that together with a Mac.")),
        Action::Web(_) | Action::Help(..) if !has_web => Some(both("İnternet arama aracım Mac olmadan yok, isteğini tamamlayamadım. Safari'de aramamı istersen söyle.", "I can't search the internet with the AI you chose, so I couldn't finish. I can search in Safari if you like.")),
        _ => None,
    }
}

fn now() -> jiff::civil::DateTime {
    crate::clock::now()
}

/// What may be done while nobody has seen yet what was read: going from page to page, and reading.
fn gathers(action: &Action) -> bool {
    let goes = matches!(action, Action::Open { .. } | Action::Find { .. } | Action::Tap(_) | Action::Back | Action::Home | Action::Scroll(_) | Action::Top);
    goes || matches!(action, Action::ReadOn(..) | Action::PictureOn(_) | Action::Look | Action::Picture | Action::Wait | Action::Expect(_))
}

/// A line that speaks of an item by its number, with the name the item had.
fn by_name(line: &str, action: &Action, seen: &Screen) -> String {
    let (Action::Tap(Aim::Number(number)) | Action::Hold(Aim::Number(number)) | Action::Type(Aim::Number(number), _) | Action::Fill(Aim::Number(number), ..) | Action::Set(Aim::Number(number), _)) = action else {
        return line.to_owned();
    };
    let label = number.checked_sub(1).and_then(|index| seen.items.get(index)).map(|item| item.label.as_str()).unwrap_or_default();
    format!("{} (chosen after looking at the page)", line.replacen(&number.to_string(), &format!("\"{label}\""), 1))
}

/// What a step came to in the middle of which the phone went away.
pub const UNCERTAIN: &str = "the connection broke, and nobody knows whether this was done";

const NO_PICTURE: &str = "there is a password on this page, so it cannot be looked at; use the names of the list";
const NO_PICTURE_OF_NUMBER: &str = "a card or account number or a code was hidden in the list of this page, so it cannot be looked at; use the names of the list";
const PICTURE_FAILED: &str = "no picture can be taken now; go on with the names of the list";

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}
