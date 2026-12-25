//! One task from the owner's words to the result: Claude writes the way, the phone walks it, and only what does not
//! fit goes back to Claude.

mod deeds;
mod parts;
mod proof;

use std::time::Duration;

use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::ax::{self, Act, AxError, ObjectRef};
use crate::brain::BrainError;
use crate::core::action::{self, Action, Aim, Direction, Unreadable};
use crate::core::catalog::Catalog;
use crate::core::conceal;
use crate::consent::{self, Consent, Question, Step};
use crate::core::guard::{self, Limits, Record, Risk, Verdict};
use crate::core::job::{Gate, Part};
use crate::core::ledger::State;
use crate::core::links;
use crate::core::narrate::narrate;
use crate::core::order::{self, Order};
use crate::core::prompt;
use crate::core::schedule;
use crate::core::screen::{self, Found, HOME_SCREEN, Item, Role, Screen, has_reached};
use crate::core::signin;
use crate::core::words::fold;
use crate::jobs::Book;
use crate::phone::{PhoneError, Spot};
use crate::ports::{Device, Mind};
use crate::store::{Layouts, Plans, StoreError};
pub use proof::Proof;

/// A task that is not done after this many looks at the screen will not get done.
const MOST_CALLS: usize = 25;
const MOST_PAGES: usize = 12;
const MOST_DENIALS: usize = 2;
/// How long something may take to appear by itself on a page that holds still.
const PATIENCE: Duration = Duration::from_millis(900);
/// The same where something else can be tried if it does not.
const GLIMPSE: Duration = Duration::from_millis(300);
/// The longest wait for a page that is still coming in. Some come from the internet.
const ARRIVAL: Duration = Duration::from_millis(3000);
/// Scrolling for a name ends after this long: a list of settings is through by then, and a feed has no end.
const LONGEST_SEARCH: Duration = Duration::from_millis(2500);
/// A press that shows nothing after this long did nothing.
const QUIET: Duration = Duration::from_millis(650);
/// So long after somebody was led away from a page he wrote on, that page is still leaving. iOS lets no finger press anything
/// meanwhile, but we can: a new note that was opened after 450 ms took no text any more, after 700 ms it did (2026-12-25).
const WRITTEN_PAGE_LEAVES: Duration = Duration::from_millis(750);
/// The same for scrolling, which shows at once.
const QUIET_SCROLL: Duration = Duration::from_millis(300);
const QUIET_PICTURE: Duration = Duration::from_millis(120);
const LONGEST_SETTLE: Duration = Duration::from_millis(1800);
/// So long iOS may wait for the owner's face.
const TIME_FOR_A_FACE: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error(transparent)]
    Phone(#[from] PhoneError),
    #[error(transparent)]
    Brain(#[from] BrainError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the picture of the screen is unreadable: {0}")]
    Picture(#[from] image::ImageError),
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
    /// It goes on from what this conversation was about.
    pub is_following: bool,
    /// What worked for such a request before. The model is asked only from where this ends or does not fit.
    pub known: Vec<String>,
    pub limits: Limits,
    pub consent: Consent<'a, M>,
    /// Where it writes down what cannot be undone, before it does it.
    pub book: Book<'a>,
    /// Our app on the phone, if it is there. It answers with what to tell the owner, or with why it cannot do it.
    pub hands: Option<Hands>,
    /// Turns true when the owner wants it to stop. A step that has begun is finished first, so nothing is left half done.
    pub stopped: watch::Receiver<bool>,
}

pub type Hands = mpsc::UnboundedSender<Errand>;

/// An order on its way to our app.
pub struct Errand {
    /// The app carries out each number once and answers it as often as it is asked.
    pub id: String,
    pub order: Order,
    pub reply: oneshot::Sender<Result<String, String>>,
}

/// Taking longer than this, an order counts as failed. The weather comes from the internet.
const HANDS_PATIENCE: Duration = Duration::from_secs(5);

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
    /// Something was pressed, written or set that may have worked although it is not among the lines that did. Walked again
    /// they would only look as if they did it.
    pub has_gap: bool,
}

/// Where the next line comes from.
enum Lines<'a, M> {
    Known(std::vec::IntoIter<String>),
    Model(&'a mut M),
}

impl<M: Mind> Lines<'_, M> {
    async fn next(&mut self) -> Result<Option<String>, BrainError> {
        match self {
            Self::Known(lines) => Ok(lines.next()),
            Self::Model(brain) => brain.next_line().await,
        }
    }

    /// The lines after this one, as far as they are known. What the model is about to write nobody knows.
    fn coming(&self) -> &[String] {
        match self {
            Self::Known(lines) => lines.as_slice(),
            Self::Model(_) => &[],
        }
    }

    /// A text of several lines, such as a list that goes into a note, is written as it is, over several lines.
    async fn next_whole(&mut self) -> Result<Option<String>, BrainError> {
        let Some(mut line) = self.next().await? else { return Ok(None) };
        while action::is_unfinished(&line)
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
    end: Option<Outcome>,
    wants_picture: bool,
    is_refused: bool,
}

/// What happens, as it happens.
#[derive(Debug, Clone)]
pub enum Event {
    Starting { what: String },
    /// A question to the model was answered with its first line after this long.
    Thought { ms: f64 },
    Step { line: String, ms: f64, problem: Option<String> },
    /// The screen the model is about to be shown.
    Shown { screen: String },
    /// iOS waits for the owner's face to sign in to this site or app.
    Look { place: String },
}

struct Moving {
    /// The page the step was taken on.
    from: Screen,
    since: Instant,
    /// What was searched for. Results come from the internet, long after the page around them.
    awaited: Option<String>,
}

/// Why a step was not taken. The model reads it.
struct Refusal {
    why: String,
    /// The phone was told to do something, and nobody knows whether anything came of it.
    may_have_worked: bool,
}

enum Stop {
    Refused(Refusal),
    /// Nothing more can be done here now.
    Ended(Box<Outcome>),
    Broken(AgentError),
}

impl<E: Into<AgentError>> From<E> for Stop {
    fn from(error: E) -> Self {
        Self::Broken(error.into())
    }
}

fn refuse<T>(why: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal { why: why.into(), may_have_worked: false }))
}

/// The same after the phone was told to do it.
fn doubt<T>(why: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal { why: why.into(), may_have_worked: true }))
}

enum Next {
    Line,
    /// It was done without the screen, and this is what the owner is told about it.
    Said { text: String, is_question: bool },
    /// The model has to read this before it goes on.
    Read(String),
    /// The model has to see the screen, with a picture or without.
    Show { picture: bool },
    End(Outcome),
}

pub struct Agent<'a, D, M> {
    phone: &'a mut D,
    catalog: &'a Catalog,
    task: Task<'a, M>,
    record: Record,
    /// The latest reading of the screen.
    now: Screen,
    /// The screen changed since the model saw it or since its result was checked.
    is_unseen: bool,
    /// The last step still shows its effect. Whoever needs all of the page has to let it come to rest; whoever needs
    /// one thing on it can go on as soon as that is there.
    moving: Option<Moving>,
    /// Since when a page with the cursor in a text is leaving.
    left_writing: Option<Instant>,
    /// Something was written, set or done that cannot be undone, so that the result has to be checked.
    has_changed_something: bool,
    /// An app was just opened and may show the page the owner left it at.
    is_just_opened: bool,
    /// What was pressed last without any effect on the screen.
    unmoved: Option<(Role, String)>,
    /// The switches that were pressed, and what each of them was to show then.
    switched: Vec<(String, String)>,
    /// Something is missing among the lines that worked although it may have worked, too.
    has_gap: bool,
    /// What was written since the last step that could not be undone.
    written: Vec<String>,
    /// The last few things that were pressed.
    trail: Vec<String>,
    /// The lines that worked.
    way: Vec<String>,
    /// The step that was just asked about only opens or shows something. The next one is no "really?" of it.
    was_harmless: bool,
    /// How often in a row a step was refused because the owner does not want it.
    denials: usize,
    /// How often the model may be asked.
    calls: usize,
    /// The parts of a job, as they were written.
    parts: Vec<String>,
    /// How often they did not fit together.
    misfits: usize,
    /// What our app said. It counts like something that was read.
    told: Vec<String>,
    notify: &'a (dyn Fn(Event) + Sync),
}

/// Reads the screen without its secrets, so that nobody after this can pass one on. `owner` is what the owner said: only
/// if he asks for a code himself codes stay readable. `last` is what was read before, whatever that was: a page that is still
/// built like it is read in fewer round trips.
pub async fn read(phone: &impl Device, owner: &str, last: &Screen) -> Result<Screen, AxError> {
    let root = ax::front_app(phone.eyes()).await?;
    let (elements, bundle_id) = tokio::join!(ax::walk_again(phone.eyes(), root, &last.skeleton), ax::bundle_id(phone.eyes(), root));
    let (elements, has_secret) = phone.conceal(elements?, conceal::asks_for_code(owner));
    let name = elements.first().map(|root| root.label.clone()).unwrap_or_default();
    let bundle_id = bundle_id?;
    if bundle_id == guard::VAULT {
        return Ok(Screen { app: name, bundle_id, has_secret: true, ..Screen::default() });
    }
    Ok(Screen { bundle_id, has_secret, ..screen::encode(&name, &elements) })
}

/// What the model is told first.
pub fn first_message(request: &str, is_following: bool, catalog: &Catalog, plans: &Plans, facts: &[String], screen: &Screen) -> String {
    let (shown, now) = (screen::render(screen), now().strftime("%A %Y-%m-%d %H:%M").to_string());
    let around = prompt::Surroundings { now: &now, plans: plans.all(), facts, screen: &shown };
    if is_following { prompt::following(request, &around) } else { prompt::opening(request, "Turkish", &catalog.names(), &catalog.links(), &around) }
}

impl<'a, D: Device, M: Mind> Agent<'a, D, M> {
    /// `asked_early` is the screen that went with the first message, if the model was asked already while the owner
    /// was still speaking.
    pub async fn run(
        phone: &'a mut D,
        brain: &mut M,
        catalog: &'a Catalog,
        task: Task<'a, M>,
        asked_early: Option<Screen>,
        notify: &'a (dyn Fn(Event) + Sync),
    ) -> Result<Report, AgentError> {
        let is_asked = asked_early.is_some();
        // where the phone is now does not matter to a known way that begins by going somewhere else, or needs no page at all
        let goes_elsewhere = task.known.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Open { .. } | Action::Find { .. } | Action::Deed(_))));
        let now = match asked_early {
            Some(screen) => screen,
            None if goes_elsewhere => Screen::default(),
            None => match read(phone, task.words, &Screen::default()).await {
                Err(AxError::Closed | AxError::Timeout(_)) => {
                    phone.reopen_eyes().await?;
                    read(phone, task.words, &Screen::default()).await?
                }
                screen => screen?,
            },
        };
        Self::new(phone, catalog, task, now, notify).solve(brain, is_asked).await
    }

    fn new(phone: &'a mut D, catalog: &'a Catalog, task: Task<'a, M>, now: Screen, notify: &'a (dyn Fn(Event) + Sync)) -> Self {
        Self {
            phone, catalog, task, record: Record::default(), now, is_unseen: false, moving: None, left_writing: None, has_changed_something: false, is_just_opened: false, unmoved: None, switched: Vec::new(), has_gap: false, written: Vec::new(),
            trail: Vec::new(), way: Vec::new(), was_harmless: false, denials: 0, calls: MOST_CALLS, parts: Vec::new(), misfits: 0, told: Vec::new(), notify,
        }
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
            is_out_of_date = walk.is_refused;
            self.rest().await?;
            before = format!("\nThese lines were carried out already:\n{}", walk.results.join("\n"));
        }
        let mut message = (!is_asked || has_habit).then(|| first_message(self.task.request, self.task.is_following, self.catalog, self.task.plans, &self.task.facts, &self.now) + &before);
        let mut picture = None;
        for thoughts in 1..=self.calls {
            if let Some(message) = message.take() {
                brain.ask(&message, picture.take().as_deref()).await?;
            }
            let mut walk = self.walk(Lines::Model(brain)).await?;
            if let Some(outcome) = walk.end {
                return Ok(self.report(outcome, thoughts, is_out_of_date));
            }
            picture = if walk.wants_picture { Some(shrink(&self.phone.picture().await?)?) } else { None };
            self.rest().await?;
            if walk.results.is_empty() {
                walk.results.push("Answer with action lines.".into());
            }
            message = Some(format!("{}\n{}", walk.results.join("\n"), prompt::shown(&screen::render(&self.now))));
        }
        Ok(self.report(Outcome::Failed(format!("{} kez baktım, tamamlayamadım", self.calls)), self.calls, is_out_of_date))
    }

    fn report(&mut self, outcome: Outcome, thoughts: usize, is_out_of_date: bool) -> Report {
        Report { outcome, way: std::mem::take(&mut self.way), page: screen::render(&self.now), thoughts, is_out_of_date, has_gap: self.has_gap }
    }

    /// Carries out line after line as they come.
    async fn walk(&mut self, mut lines: Lines<'_, M>) -> Result<Walk, AgentError> {
        let seen = self.now.clone();
        (self.notify)(Event::Shown { screen: screen::render(&self.now) });
        self.is_unseen = false;
        let mut asked = matches!(lines, Lines::Model(_)).then(Instant::now);
        let mut walk = Walk { results: Vec::new(), end: None, wants_picture: false, is_refused: false };
        // what our app said, as long as nothing else came after it
        let mut said: Vec<String> = Vec::new();
        let mut is_question = false;
        loop {
            let line = tokio::select! {
                line = lines.next_whole() => line?,
                _ = self.task.stopped.wait_for(|stopped| *stopped) => {
                    walk.end = Some(Outcome::Stopped);
                    return Ok(walk);
                }
            };
            let Some(line) = line else {
                if !self.parts.is_empty() {
                    self.plan(&mut walk);
                    return Ok(walk);
                }
                // the app has told everything there is to tell
                if !said.is_empty() && self.task.book.missing().is_none() {
                    let text = said.join(" ");
                    walk.end = Some(if is_question { Outcome::Answer(text) } else { Outcome::Done(text) });
                }
                return Ok(walk);
            };
            if let Some(asked) = asked.take() {
                (self.notify)(Event::Thought { ms: ms(asked) });
            }
            let start = Instant::now();
            let mut named = line.clone();
            let next = match action::parse(&line) {
                Ok(action) => {
                    (self.notify)(Event::Starting { what: narrate(&action, &seen) });
                    named = by_name(&line, &action, &seen);
                    self.take(action, &seen, lines.coming()).await
                }
                // whoever does otherwise than what is remembered sometimes explains that first; his way follows all the same
                Err(Unreadable::Talk(_)) if walk.results.is_empty() => continue,
                Err(error) => refuse(error.to_string()),
            };
            let problem = match &next {
                Err(Stop::Refused(Refusal { why, may_have_worked })) => {
                    self.has_gap |= *may_have_worked;
                    Some(why.clone())
                }
                _ => None,
            };
            (self.notify)(Event::Step { line: line.clone(), ms: ms(start), problem: problem.clone() });
            let result = match &next {
                Ok(Next::Said { text, .. } | Next::Read(text)) => text,
                _ => problem.as_deref().unwrap_or("ok"),
            };
            walk.results.push(format!("{line}: {result}"));
            if next.is_ok() {
                self.way.push(named);
            }
            match next {
                Ok(Next::Line) => said.clear(),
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
                Ok(Next::Read(_)) => return Ok(walk),
                Ok(Next::Show { picture }) => {
                    walk.wants_picture = picture;
                    return Ok(walk);
                }
                Err(Stop::Refused(_)) => {
                    walk.is_refused = true;
                    return Ok(walk);
                }
                Err(Stop::Broken(error)) => return Err(error),
            }
        }
    }

    /// `coming` are the lines after this one, as far as they are known.
    async fn take(&mut self, action: Action, seen: &Screen, coming: &[String]) -> Result<Next, Stop> {
        let is_way_out = matches!(action, Action::Open { .. } | Action::Find { .. } | Action::Deed(_) | Action::Home | Action::Fail(_) | Action::Done(_) | Action::Answer(_));
        if !is_way_out && !self.task.limits.allow_app(&self.now.bundle_id) {
            return refuse(format!("the owner closed {} to you; go to another app", self.now.app));
        }
        if action != Action::Enter {
            self.phone.let_go();
        }
        // somebody who was told no twice is on a wrong way, or on a page that wants something of him
        if self.denials >= MOST_DENIALS {
            return Ok(Next::End(Outcome::Failed("İzin vermediğin bir adıma gelip durdum.".into())));
        }
        if let Some(next) = self.job_line(&action).await? {
            return Ok(next);
        }
        let touches = matches!(action, Action::Tap(_) | Action::Hold(_) | Action::Type(..) | Action::Set(..) | Action::Enter | Action::Touch(..));
        if touches && guard::is_closed(&self.now) {
            return refuse("this is Freefall itself or the owner's passwords; only he presses here");
        }
        let was_just_opened = std::mem::take(&mut self.is_just_opened);
        match action {
            Action::Open { app, link } => self.open(&app, link.as_deref()).await?,
            Action::Find { app, words } => self.find(&app, &words).await?,
            Action::Tap(aim) => {
                let item = self.locate(&aim, seen, was_just_opened).await?;
                if let Some(offer) = self.offer_behind(&item) {
                    self.sign_in(&item, &offer).await?;
                    // whatever stands on the page now, nobody may go on without having seen it
                    return Ok(Next::Show { picture: false });
                }
                // the heading of a page: the way leads through a page that is open already
                if item.role != Role::Title {
                    self.press(&item).await?;
                }
            }
            Action::Hold(aim) => {
                let item = self.locate(&aim, seen, was_just_opened).await?;
                self.hold(&item).await?;
            }
            Action::Type(aim, text) => {
                let item = match self.only_field(&aim) {
                    Some(item) => item,
                    None => self.locate(&aim, seen, was_just_opened).await?,
                };
                self.write(&item, &text, coming).await?;
            }
            Action::Set(aim, value) => {
                let item = self.locate(&aim, seen, was_just_opened).await?;
                self.set(&item, &value).await?;
            }
            Action::Enter => self.enter().await?,
            Action::Scroll(direction) => {
                if !self.scroll(direction, true).await? {
                    return refuse("there is nothing more in that direction");
                }
            }
            Action::Back => {
                if !self.back().await? {
                    return refuse("there is no page to go back to");
                }
            }
            Action::Home => {
                let process = self.phone.open(HOME_SCREEN, None).await?;
                self.arrive(process).await;
                self.stir(QUIET).await?;
            }
            Action::Wait => {
                self.stir(PATIENCE).await?;
            }
            Action::Expect(text) => {
                self.expect(&text).await?;
                self.is_unseen &= !self.is_evident(&text);
            }
            Action::Schedule { when, task } => {
                self.may_change()?;
                let Some(when) = schedule::parse(&when) else { return refuse("write the time like \"2026-12-25 08:00\" or \"daily 08:00\"") };
                if when.next(now()).is_none() {
                    return refuse(format!("that time is over, it is {} now", now().strftime("%Y-%m-%d %H:%M")));
                }
                self.ask_consent(Risk::Plan, 0, &format!("{}: {task}", when.describe())).await?;
                self.task.plans.add(when, &task, self.task.words, now())?;
                self.task.book.settle(State::Pressed)?;
            }
            Action::Unschedule(id) => {
                self.may_change()?;
                if !self.task.plans.remove(id)? {
                    return refuse(format!("there is no scheduled task {id}"));
                }
            }
            Action::Order(name, words) => {
                let order = order::parse(&name, &words, now()).or_else(refuse)?;
                return self.hand_over(order).await;
            }
            Action::Deed(deed) => return self.perform(deed).await,
            Action::Look => return Ok(Next::Show { picture: false }),
            Action::Picture | Action::Touch(..) if self.now.has_secret => return refuse("there is a password on this page, so it cannot be looked at; use the names of the list"),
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

    // Finding things

    async fn locate(&mut self, aim: &Aim, seen: &Screen, may_go_back: bool) -> Result<Item, Stop> {
        match aim {
            Aim::Number(number) => {
                let Some(wanted) = number.checked_sub(1).and_then(|index| seen.items.get(index)) else {
                    return refuse(format!("there is no item {number}"));
                };
                // a number is from the page the model saw, which must not be mistaken for one that is just leaving
                self.rest().await?;
                match screen::relocate(wanted, &self.now) {
                    Some(item) => Ok(item.clone()),
                    None => refuse(format!("item {number} is gone")),
                }
            }
            Aim::Name(name) => {
                if let Some(item) = self.appears(name, if may_go_back { GLIMPSE } else { PATIENCE }).await? {
                    return Ok(item);
                }
                if self.now.items.is_empty() {
                    // what has not come by now is not waited for once more
                    self.moving = None;
                }
                // an app opens where it was left, so its first page may be a few steps back
                for _ in 0..if may_go_back { 4 } else { 0 } {
                    if !self.back().await? {
                        break;
                    }
                    if let Some(item) = self.appears(name, GLIMPSE).await? {
                        return Ok(item);
                    }
                }
                match self.search(name).await? {
                    Some(item) => Ok(item),
                    None => refuse(format!("there is no \"{name}\" on this page, not even further down")),
                }
            }
        }
    }

    /// Where there is one place to write, that is the one the model means, however it calls it. A list with a search field is
    /// no such place: what was to go into a new note would only be looked for.
    fn only_field(&self, aim: &Aim) -> Option<Item> {
        let Aim::Name(name) = aim else { return None };
        let is_search = ["ara", "bul", "search"].iter().any(|word| fold(name).contains(&format!(" {word}")));
        let mut fields = self.now.items.iter().filter(|item| item.role.takes_text());
        match (fields.next(), fields.next()) {
            (Some(only), None) if only.role != Role::Search || is_search => Some(only.clone()),
            _ => None,
        }
    }

    /// Looks for a name on the screen until the page has held still for `hold`.
    async fn appears(&mut self, name: &str, hold: Duration) -> Result<Option<Item>, Stop> {
        let start = Instant::now();
        let mut still_since = start;
        loop {
            // while one page slides over the other, both can be read
            let is_sliding = self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < QUIET);
            let is_leaving = |item: &Item| is_sliding && self.moving.as_ref().is_some_and(|moving| moving.from.items.iter().any(|old| old.object == item.object));
            // an app that is still starting shows nothing, which does not mean that something is missing on its page
            let is_blank = self.now.items.is_empty() && self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < ARRIVAL);
            let is_over = (still_since.elapsed() >= hold && !self.now.is_loading && !is_blank) || start.elapsed() >= ARRIVAL;
            match screen::find_to_press(name, &self.now) {
                Found::One(item) if is_leaving(item) => {}
                // "Sil" is not "Sil: Helsinki": what cannot be undone is pressed only under its own name
                Found::One(item) if !screen::is_named(item, name) && guard::risk_of_item(item, &self.now).is_some_and(|risk| risk != Risk::Setting) => {
                    return refuse(format!("there is no \"{name}\", only \"{}\"; use its number or its full name if you mean that", item.label));
                }
                Found::One(item) => return Ok(Some(item.clone())),
                Found::Several(_) if is_sliding => {}
                Found::Several(items) => {
                    let names: Vec<String> = items.iter().take(6).map(|item| format!("\"{}\"", item.label)).collect();
                    return refuse(format!("several things fit: {}", names.join(", ")));
                }
                Found::None if is_over => return Ok(None),
                Found::None => {}
            }
            let next = self.glance().await?;
            let last = std::mem::replace(&mut self.now, next);
            if !screen::reads_the_same(&self.now, &last) {
                still_since = Instant::now();
            }
        }
    }

    /// Scrolls down for a name, and back to the top if it is nowhere.
    async fn search(&mut self, name: &str) -> Result<Option<Item>, Stop> {
        let start = Instant::now();
        let mut pages = 0;
        while pages < MOST_PAGES && start.elapsed() < LONGEST_SEARCH && self.scroll(Direction::Down, pages == 0).await? {
            pages += 1;
            if let Some(item) = self.appears(name, Duration::ZERO).await? {
                return Ok(Some(item));
            }
        }
        if pages > 0 {
            // iOS scrolls to the top when the status bar is touched
            self.phone.touch(Spot { x: 0.25, y: 0.012 }, Duration::ZERO).await?;
            self.stir(QUIET_SCROLL).await?;
        }
        Ok(None)
    }

    fn spot(&self, item: &Item) -> Spot {
        let (x, y) = item.frame.center();
        Spot { x: x / self.now.frame.width, y: y / self.now.frame.height }
    }

    // Doing things

    /// One reading of the screen, however long the phone needs to have something to show.
    async fn glance(&mut self) -> Result<Screen, AgentError> {
        let (start, mut has_reopened) = (Instant::now(), false);
        loop {
            match read(self.phone, self.task.words, &self.now).await {
                Ok(screen) => return Ok(screen),
                // an app that is just starting has nothing to show yet
                Err(AxError::Refused { .. }) if start.elapsed() < ARRIVAL => tokio::time::sleep(Duration::from_millis(30)).await,
                // a reader that is stuck is ended only after a while, and one new reader is always worth a try
                Err(AxError::Closed | AxError::Timeout(_)) if !has_reopened || start.elapsed() < ARRIVAL => {
                    has_reopened = true;
                    self.phone.reopen_eyes().await?;
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// Waits for the first sign that the last step did something, which it has `quiet` to give.
    async fn stir(&mut self, quiet: Duration) -> Result<bool, AgentError> {
        let since = Instant::now();
        loop {
            let screen = self.glance().await?;
            if !screen::reads_the_same(&screen, &self.now) {
                let is_writing = |screen: &Screen| screen.items.iter().any(|item| item.is_focused && item.role.takes_text() && item.role != Role::Search);
                let headings = |screen: &Screen| screen.items.iter().filter(|item| item.role == Role::Title).map(|item| item.label.clone()).collect::<Vec<_>>();
                // for a moment both pages can be read
                if is_writing(&self.now) && (!is_writing(&screen) || headings(&screen) != headings(&self.now)) {
                    self.left_writing = Some(since);
                }
                self.moving = Some(Moving { from: std::mem::replace(&mut self.now, screen), since, awaited: None });
                self.is_unseen = true;
                return Ok(true);
            }
            if since.elapsed() > quiet {
                return Ok(false);
            }
        }
    }

    /// Lets the page come to rest, for whoever has to read all of it.
    async fn rest(&mut self) -> Result<(), AgentError> {
        let Some(Moving { from, since, awaited }) = self.moving.take() else {
            self.now = self.glance().await?;
            return Ok(());
        };
        let start = Instant::now();
        loop {
            let next = self.glance().await?;
            let last = std::mem::replace(&mut self.now, next);
            let is_sliding = since.elapsed() < QUIET && contains_page(&self.now, &from);
            let is_there = !self.now.is_loading && !self.now.items.is_empty();
            let is_awaited = awaited.as_ref().is_some_and(|words| since.elapsed() < ARRIVAL && !screen::mentions(&self.now, words));
            if (is_there && !is_sliding && !is_awaited && screen::reads_much_the_same(&self.now, &last)) || start.elapsed() > if is_awaited { ARRIVAL } else { LONGEST_SETTLE } {
                return Ok(());
            }
        }
    }

    async fn open(&mut self, name: &str, link: Option<&str>) -> Result<(), Stop> {
        let Some(app) = self.catalog.find(name) else { return refuse(format!("there is no app called {name}")) };
        let (bundle_id, schemes) = (app.bundle_id.clone(), app.schemes.clone());
        if !self.task.limits.allow_app(&bundle_id) {
            return refuse(format!("the owner closed {name} to you"));
        }
        let risk = link.and_then(guard::risk_of_link);
        if let Some(link) = link {
            if !guard::may_open(link, &bundle_id, &schemes, self.task.words) {
                return refuse("the phone does not open such links; go there by pressing");
            }
            if risk.is_some() {
                self.consent(risk, link).await?;
            }
        }
        self.remember(risk);
        let process = self.phone.open(&bundle_id, link).await?;
        self.settle(risk, State::Pressed)?;
        self.arrive(process).await;
        let is_there_already = self.now.bundle_id == bundle_id;
        if !is_there_already || link.is_some() {
            // the page is read when somebody needs it: it may take long to load, and often this was all there was to do
            let blank = Screen { app: name.to_owned(), bundle_id, frame: self.now.frame, ..Screen::default() };
            self.moving = Some(Moving { from: std::mem::replace(&mut self.now, blank), since: Instant::now(), awaited: None });
        }
        self.is_just_opened = link.is_none();
        self.is_unseen = true;
        Ok(())
    }

    /// Waits until an app that was opened is in front. An app that is just leaving must not be read: iOS puts it to sleep in
    /// the middle of an answer, and everybody behind it waits ten seconds (seen on the phone 2026-12-25).
    async fn arrive(&self, process: i64) {
        let start = Instant::now();
        while ax::front_app(self.phone.eyes()).await.ok().map(|app| app.pid) != Some(process) && start.elapsed() < Duration::from_secs(5) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Searches inside an app: by a link where the app has one, else the way everybody does it.
    async fn find(&mut self, name: &str, words: &str) -> Result<(), Stop> {
        let Some(app) = self.catalog.find(name) else { return refuse(format!("there is no app called {name}")) };
        if let Some(link) = links::search(&app.bundle_id, words) {
            self.open(name, Some(&link)).await?;
            self.await_results(words);
            return Ok(());
        }
        self.open(name, None).await?;
        let mut item = match self.locate(&Aim::Name(SEARCH.into()), &Screen::default(), true).await {
            // it calls itself something else, or came only while the pages before it were being closed
            Err(Stop::Refused(why)) => self.now.items.iter().find(|item| item.role == Role::Search).cloned().ok_or(Stop::Refused(why))?,
            found => found?,
        };
        if !item.role.takes_text() {
            // a tab or a magnifying glass that leads to the field
            self.press(&item).await?;
            item = self.field().await?;
        }
        self.put(&item, words).await?;
        // nothing is sent or ordered by searching, whatever the field calls itself
        self.phone.press_return().await?;
        self.await_results(words);
        Ok(())
    }

    fn await_results(&mut self, words: &str) {
        let from = self.moving.take().map_or_else(|| self.now.clone(), |moving| moving.from);
        self.moving = Some(Moving { from, since: Instant::now(), awaited: Some(words.to_owned()) });
        self.is_unseen = true;
    }

    /// The field to write into, once there is one.
    async fn field(&mut self) -> Result<Item, Stop> {
        let start = Instant::now();
        loop {
            let fields = || self.now.items.iter().filter(|item| item.role.takes_text());
            if let Some(item) = fields().find(|item| item.is_focused).or_else(|| fields().find(|item| item.role == Role::Search)).or_else(|| fields().next()) {
                return Ok(item.clone());
            }
            if start.elapsed() > ARRIVAL {
                return refuse("there is no field to write into");
            }
            self.now = self.glance().await?;
        }
    }

    async fn let_written_page_leave(&mut self) {
        if let Some(since) = self.left_writing.take() {
            tokio::time::sleep(WRITTEN_PAGE_LEAVES.saturating_sub(since.elapsed())).await;
        }
    }

    /// Presses without a finger, which cannot miss. A few controls only listen to real touches; those get one when the
    /// model insists after it was told that nothing happened. Nothing is ever pressed twice by itself.
    async fn press(&mut self, item: &Item) -> Result<(), Stop> {
        self.may_press(item)?;
        self.let_written_page_leave().await;
        self.task.book.passes(&self.now);
        let risk = guard::risk_of_item(item, &self.now);
        let is_repeated = self.unmoved.take() == Some((item.role, item.label.clone()));
        if is_repeated && risk.is_some() {
            return refuse("it was pressed already; look what came of it");
        }
        self.consent(risk, &item.label).await?;
        if is_repeated {
            self.remember(risk);
            self.phone.touch(self.spot(item), Duration::ZERO).await?;
        } else {
            self.act_once(item.object, risk).await?;
        }
        self.leave_trail(item);
        if self.stir(QUIET).await? || item.role.takes_value() || item.role.takes_text() || item.is_selected {
            return Ok(());
        }
        self.unmoved = Some((item.role, item.label.clone()));
        doubt("nothing changed on the screen; tap it once more only if you are sure that it is the right thing")
    }

    /// What iOS would sign in with if this were pressed. A page can write the words of iOS itself, so whatever may pay, send or
    /// delete something stays that, however its page speaks of signing in.
    fn offer_behind(&self, item: &Item) -> Option<signin::Offer> {
        let is_graver = guard::risk_of_item(item, &self.now).is_some_and(|risk| risk != Risk::SignIn);
        if is_graver || !signin::takes_up(item, &self.now) { None } else { signin::offer(&self.now) }
    }

    /// iOS signs in with what it keeps itself as soon as the owner has looked at the phone. Nothing of it is ever read here,
    /// and only he can let it happen.
    async fn sign_in(&mut self, button: &Item, offer: &signin::Offer) -> Result<(), Stop> {
        self.may_change()?;
        self.may_press(button)?;
        if offer.is_foreign {
            return refuse("what iOS offers here was kept for another site or is for another device. Close it and end with need login");
        }
        if self.task.consent.owner.is_none() {
            return refuse("nobody is at the phone now to show iOS his face. Leave the page open and end with need login");
        }
        let risk = Some(Risk::SignIn);
        // asked each time, with the place: that a page to sign in was opened before says nothing about where this one signs in
        let title = format!("{} ({})", button.label, offer.title());
        self.ask_consent(Risk::SignIn, self.task.book.times(Risk::SignIn), &title).await?;
        self.task.book.pressed(&self.now, &title, now())?;
        (self.notify)(Event::Look { place: offer.place.clone() });
        self.act_once(button.object, risk).await?;
        self.leave_trail(button);
        let start = Instant::now();
        while start.elapsed() < TIME_FOR_A_FACE {
            if *self.task.stopped.borrow() {
                return Err(Stop::Ended(Box::new(Outcome::Stopped)));
            }
            let screen = self.glance().await?;
            if signin::offer(&screen).is_none() {
                self.moving = Some(Moving { from: std::mem::replace(&mut self.now, screen), since: Instant::now(), awaited: None });
                self.is_unseen = true;
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        doubt("the owner did not look at the phone, so iOS has not signed in. Leave the page open and end with need login")
    }

    /// The same rules as for pressing: many things happen on a long press, too.
    async fn hold(&mut self, item: &Item) -> Result<(), Stop> {
        self.may_press(item)?;
        if self.offer_behind(item).is_some() {
            return refuse("iOS signs in with this; tap it");
        }
        self.task.book.passes(&self.now);
        let risk = guard::risk_of_item(item, &self.now);
        self.consent(risk, &item.label).await?;
        self.remember(risk);
        self.phone.touch(self.spot(item), Duration::from_millis(700)).await?;
        self.settle(risk, State::Pressed)?;
        self.leave_trail(item);
        self.stir(QUIET).await?;
        Ok(())
    }

    /// Has our app do something without the screen.
    async fn hand_over(&mut self, order: Order) -> Result<Next, Stop> {
        let is_question = order.is_question();
        if !is_question {
            self.may_change()?;
        }
        if matches!(order, Order::Silence { .. }) && !order::speaks_of_alarms(self.task.words) {
            return refuse("only the owner himself has an alarm taken away, and he did not speak of one");
        }
        let Some(hands) = self.task.hands.clone() else { return refuse("the phone cannot do this by itself now; do it on the screen") };
        let (id, order) = if is_question { (format!("{:016x}", rand::random::<u64>()), order) } else { self.task.book.intend_order(&order, now())?.or_else(refuse)? };
        for _ in 0..2 {
            let (reply, answer) = oneshot::channel();
            // an app that has gone does not answer
            let _ = hands.send(Errand { id: id.clone(), order: order.clone(), reply });
            match tokio::time::timeout(HANDS_PATIENCE, answer).await {
                Ok(Ok(Ok(text))) => {
                    self.task.book.settle(State::Confirmed)?;
                    self.told.push(text.clone());
                    return Ok(Next::Said { text, is_question });
                }
                Ok(Ok(Err(why))) => {
                    self.task.book.settle(State::Absent)?;
                    return refuse(format!("the phone cannot do this by itself ({why}); do it on the screen"));
                }
                _ => {}
            }
        }
        if is_question {
            return refuse("the phone did not answer; look it up on the screen");
        }
        self.task.book.settle(State::Unknown)?;
        doubt("the phone did not say whether it did this. Do not do it another way, or it may be there twice; end with fail and say that it is not certain")
    }

    fn may_change(&self) -> Result<(), Stop> {
        if self.task.limits.may_change { Ok(()) } else { refuse("refused by the phone: this session may only look") }
    }

    fn may_press(&self, item: &Item) -> Result<(), Stop> {
        if !self.task.limits.allow_pressing(item.role) {
            return refuse("refused by the phone: this session may only look");
        }
        if !item.is_enabled {
            return refuse(format!("\"{}\" is disabled", item.label));
        }
        if self.now.has_secret && guard::shows_a_secret(&item.label) {
            return refuse("what is hidden there stays hidden");
        }
        Ok(())
    }

    fn remember(&mut self, risk: Option<Risk>) {
        self.has_changed_something |= risk.is_some();
        let counts = risk.filter(|_| !std::mem::take(&mut self.was_harmless));
        self.record = std::mem::take(&mut self.record).after(counts);
        if risk.is_some() {
            self.written.clear();
        }
    }

    fn leave_trail(&mut self, item: &Item) {
        let what = if item.label.is_empty() { &item.value } else { &item.label };
        self.trail.push(what.clone());
        let surplus = self.trail.len().saturating_sub(4);
        self.trail.drain(..surplus);
    }

    /// Passes if the step can be undone or the owner wants it.
    async fn consent(&mut self, risk: Option<Risk>, control: &str) -> Result<(), Stop> {
        self.was_harmless = false;
        // a second press after a lost answer must not pass for the "really?" of iOS
        if risk.is_some_and(|risk| !risk.may_be_repeated())
            && let Some(why) = self.task.book.doubt()
        {
            return refuse(why);
        }
        if let Verdict::Ask(risk, times) = guard::judge(risk, &self.record) {
            self.ask_consent(risk, times + self.task.book.times(risk), control).await?;
        }
        Ok(self.task.book.pressed(&self.now, control, now())?)
    }

    /// The heading of the page, often the person or thing it is about.
    /// Of two pages that can be read at once, because one slides over the other, the new one is meant.
    fn heading(&self) -> String {
        let titles = || self.now.items.iter().filter(|item| item.role == Role::Title);
        let is_new = |item: &&Item| self.moving.as_ref().is_none_or(|moving| !moving.from.items.iter().any(|old| old.object == item.object));
        titles().find(is_new).or_else(|| titles().next()).map(|item| item.label.clone()).unwrap_or_default()
    }

    /// Asks for the second opinion while a text is still being typed, if a known way presses something right after it that
    /// needs one. The button may come only with the text; then the judge is told the name by which the way knows it.
    async fn ask_early(&mut self, text: &str, coming: &[String]) {
        let Some(Ok(Action::Tap(Aim::Name(name)))) = coming.first().map(|line| action::parse(line)) else { return };
        let control = match screen::find_to_press(&name, &self.now) {
            Found::One(item) if screen::is_named(item, &name) => item.label.clone(),
            _ => name,
        };
        let Verdict::Ask(risk, times) = guard::judge(guard::risk_of_control(&control, &self.now), &self.record.clone().after(None)) else { return };
        // it will be refused without a question
        if self.task.book.doubt().is_some() {
            return;
        }
        let (page, goal, times) = (self.heading(), self.task.book.goal(), times + self.task.book.times(risk));
        let written = [self.written.as_slice(), &[text.to_owned()]].concat();
        let question = Question { risk, times, owner: self.task.words, part: &goal, app: &self.now.app, page: &page, control: &control, written: &written, trail: &self.trail };
        self.task.consent.ask_early(&question).await;
    }

    async fn ask_consent(&mut self, risk: Risk, times: usize, control: &str) -> Result<(), Stop> {
        let page = self.heading();
        let goal = self.task.book.goal();
        let question = Question { risk, times, owner: self.task.words, part: &goal, app: &self.now.app, page: &page, control, written: &self.written, trail: &self.trail };
        match self.task.consent.find(&question, self.task.book.answer()).await? {
            Step::Free => {
                self.was_harmless = true;
                self.denials = 0;
                self.task.book.turn_page();
                Ok(())
            }
            Step::Go => {
                self.denials = 0;
                self.write_down(risk, &page, control)
            }
            Step::ByHand => refuse(format!("{} is only for the owner's own hand. Leave the page open and end with need hand \"what he has to do\"", risk.name())),
            // no answer is no "no", and a job can wait for it
            Step::AskOwner if self.task.book.is_of_job() => Err(Stop::Ended(Box::new(Outcome::Needs(Gate::answer(consent::for_owner(&question), now()))))),
            step @ (Step::Refuse | Step::Declined | Step::AskOwner) => {
                if step == Step::Declined {
                    self.task.book.decline(consent::for_owner(&question))?;
                }
                self.denials += 1;
                refuse(format!("refused by the phone: the owner does not want {} here. Do not try again", risk.name()))
            }
        }
    }

    /// Presses something that may not be pressed twice. It counts as pressed from before the phone was told, because an
    /// answer can get lost; only if the thing was gone nothing happened for sure.
    async fn act_once(&mut self, object: ObjectRef, risk: Option<Risk>) -> Result<(), Stop> {
        let before = self.record.clone();
        self.remember(risk);
        match ax::act(self.phone.eyes(), object, Act::Press).await {
            Ok(_) => self.settle(risk, State::Pressed),
            Err(AxError::Refused { .. }) => {
                self.record = before;
                self.settle(risk, State::Absent)?;
                refuse("it is gone")
            }
            Err(AxError::Closed | AxError::Timeout(_)) => {
                self.settle(risk, State::Unknown)?;
                self.phone.reopen_eyes().await?;
                doubt("the phone did not say whether it worked; look what came of it and do not press it again before you know")
            }
            Err(error) => Err(error.into()),
        }
    }

    async fn act(&mut self, object: ObjectRef, act: Act) -> Result<bool, Stop> {
        match ax::act(self.phone.eyes(), object, act).await {
            Ok(did) => Ok(did),
            Err(AxError::Refused { .. }) => refuse("it is gone"),
            Err(AxError::Closed | AxError::Timeout(_)) => {
                self.phone.reopen_eyes().await?;
                doubt("the phone did not say whether it worked; look what came of it")
            }
            Err(error) => Err(error.into()),
        }
    }

    async fn write(&mut self, item: &Item, text: &str, coming: &[String]) -> Result<(), Stop> {
        self.may_change()?;
        if !item.role.takes_text() {
            return refuse(format!("a {} takes no text", item.role.name()));
        }
        if !guard::may_type(text, &self.now.bundle_id, self.task.words) {
            return refuse("the phone does not open such addresses; search for it, or go there by pressing");
        }
        if item.role == Role::Password || self.phone.is_secret(item.object) {
            return refuse("only iOS or the owner fills in passwords and codes; leave the page open and end with need login or need code");
        }
        if item.role != Role::Search {
            self.task.book.wrote(&self.now, text, now())?;
        }
        self.ask_early(text, coming).await;
        self.put(item, text).await?;
        if item.role != Role::Search {
            // what Return does here has to be read off iOS's own keyboard
            self.phone.let_go();
        }
        self.remember(None);
        self.has_changed_something |= item.role != Role::Search;
        self.written.push(text.to_owned());
        // what a search suggests comes in by itself
        self.now = self.glance().await?;
        self.is_unseen = true;
        Ok(())
    }

    /// Now and then a field does not take the text, in Notes four times in a row (2026-12-25): the cursor was not there any
    /// more, or it is another field by now. A finger puts it back.
    async fn put(&mut self, item: &Item, text: &str) -> Result<(), Stop> {
        if self.put_once(item, text).await? {
            return Ok(());
        }
        self.phone.let_go();
        self.now = self.glance().await?;
        let is_there = |item: &Item| item.role.takes_text() && fold(&item.text()).contains(fold(text).trim_end());
        if self.now.items.iter().any(is_there) {
            return Ok(());
        }
        let Some(field) = screen::relocate(item, &self.now).cloned() else { return refuse("the field is gone") };
        self.phone.touch(self.spot(&field), Duration::ZERO).await?;
        self.stir(QUIET).await?;
        let field = self.now.items.iter().find(|item| item.is_focused && item.role.takes_text()).cloned().unwrap_or(field);
        if self.put_once(&field, text).await? { Ok(()) } else { doubt("the text did not arrive in the field") }
    }

    /// Returns whether the text arrived.
    async fn put_once(&mut self, item: &Item, text: &str) -> Result<bool, Stop> {
        let typing = self.phone.prepare_typing(text);
        let (typing, field) = tokio::join!(typing, self.focus(item));
        let typing = typing?;
        let field = match field {
            Ok(field) => field,
            Err(problem) => {
                self.phone.take_back(typing).await?;
                return Err(problem);
            }
        };
        match self.phone.paste(typing, field, text).await {
            Err(PhoneError::NotTyped) => Ok(false),
            result => Ok(result.map(|()| true)?),
        }
    }

    /// Puts the cursor into a field and returns the field that has it: a search field often moves when it is used.
    async fn focus(&mut self, item: &Item) -> Result<ObjectRef, Stop> {
        if item.is_focused {
            return Ok(item.object);
        }
        self.let_written_page_leave().await;
        self.act(item.object, Act::Press).await?;
        let start = Instant::now();
        loop {
            self.now = self.glance().await?;
            if let Some(focused) = self.now.items.iter().find(|item| item.is_focused && item.role.takes_text()) {
                return Ok(focused.object);
            }
            if start.elapsed() > QUIET {
                return Ok(item.object);
            }
        }
    }

    async fn set(&mut self, item: &Item, value: &str) -> Result<(), Stop> {
        self.may_change()?;
        if !item.role.takes_value() {
            return refuse(format!("a {} has no value to set; tap it instead", item.role.name()));
        }
        if has_reached(&item.value, value) {
            return Ok(());
        }
        self.has_changed_something = true;
        if item.role == Role::Switch {
            self.switched.push((item.label.clone(), value.to_owned()));
            return self.press(item).await;
        }
        self.turn(item, value).await
    }

    /// Turns a wheel, slider or stepper step by step until it shows the value.
    async fn turn(&mut self, item: &Item, value: &str) -> Result<(), Stop> {
        let number = |text: &str| text.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect::<String>().parse::<i64>().ok();
        let mut act = match (number(value), number(&item.value)) {
            (Some(wanted), Some(now)) if wanted < now => Act::Decrement,
            _ => Act::Increment,
        };
        let mut last = item.value.clone();
        let mut has_turned_back = false;
        for _ in 0..75 {
            self.act(item.object, act).await?;
            let now = ax::look_at(self.phone.eyes(), item.object).await?.value;
            if has_reached(&now, value) {
                self.is_unseen = true;
                self.now = self.glance().await?;
                return Ok(());
            }
            if now == last {
                if has_turned_back {
                    break;
                }
                has_turned_back = true;
                act = if act == Act::Increment { Act::Decrement } else { Act::Increment };
            }
            last = now;
        }
        doubt(format!("it stopped at {last}"))
    }

    /// Return sends, orders or searches, depending on what the key says.
    async fn enter(&mut self) -> Result<(), Stop> {
        self.may_change()?;
        self.now = self.glance().await?;
        // in a search field Return searches, whatever stands on the key
        let is_search = self.now.items.iter().any(|item| item.is_focused && item.role == Role::Search);
        let label = self.now.return_key.clone().unwrap_or_default();
        let risk = if is_search { None } else { guard::risk_of_control(&label, &self.now) };
        self.consent(risk, &label).await?;
        match self.now.return_object {
            Some(key) => self.act_once(key, risk).await?,
            None => {
                self.remember(risk);
                self.phone.press_return().await?;
                self.settle(risk, State::Pressed)?;
            }
        }
        self.stir(QUIET).await?;
        Ok(())
    }

    /// Moves by a page. The phone says itself when a list has ended; where it knows no list, a finger may still move
    /// the page if `may_drag`.
    async fn scroll(&mut self, direction: Direction, may_drag: bool) -> Result<bool, Stop> {
        let act = if direction == Direction::Down { Act::PageDown } else { Act::PageUp };
        // the page that holds most of the screen scrolls, not the bar above or below it
        let middle = self.now.frame.height / 2.0;
        let from_middle = |item: &Item| (item.frame.center().1 - middle).abs();
        let anchor = self.now.items.iter().min_by(|a, b| from_middle(a).total_cmp(&from_middle(b))).map(|item| item.object);
        if let Some(anchor) = anchor
            && self.act(anchor, act).await?
            && self.stir(QUIET_SCROLL).await?
        {
            return Ok(true);
        }
        if !may_drag {
            return Ok(false);
        }
        let (from, to) = if direction == Direction::Down { (0.72, 0.30) } else { (0.30, 0.72) };
        self.phone.drag(Spot { x: 0.5, y: from }, Spot { x: 0.5, y: to }, Duration::from_millis(220)).await?;
        Ok(self.stir(QUIET_SCROLL).await?)
    }

    async fn back(&mut self) -> Result<bool, Stop> {
        if self.moving.is_some() {
            self.rest().await?;
        }
        // a sheet has no way back, but something to close it with
        if let Some(button) = self.now.back.or_else(|| screen::closing(&self.now)) {
            self.act(button, Act::Press).await?;
        } else {
            self.phone.drag(Spot { x: 0.0, y: 0.5 }, Spot { x: 0.8, y: 0.5 }, Duration::from_millis(200)).await?;
        }
        Ok(self.stir(QUIET).await?)
    }

    async fn expect(&mut self, text: &str) -> Result<(), Stop> {
        let (wanted, start) = (fold(text), Instant::now());
        let patience = if self.moving.is_some() { ARRIVAL } else { PATIENCE };
        loop {
            let items = self.now.items.iter().map(Item::text);
            if fold(&items.collect::<Vec<_>>().join(" . ")).contains(&wanted) {
                return Ok(());
            }
            if start.elapsed() > patience {
                return refuse(format!("\"{text}\" is not on the screen"));
            }
            self.now = self.glance().await?;
        }
    }

    /// Whether a text on the screen shows that what was done has worked. One that stands only in the field it was written into may
    /// still wait to be sent or saved, except in a note, which has nothing to press for that. And the name of a switch stands there
    /// whether it has moved or not.
    fn is_evident(&self, text: &str) -> bool {
        let is_open = || self.now.items.iter().any(|item| guard::may_finish(item, &self.now));
        let has_stayed = |(label, value): &(String, String)| self.now.items.iter().any(|item| item.role == Role::Switch && item.label == *label && !has_reached(&item.value, value));
        (crate::core::proof::shows(&self.now, text) || self.now.bundle_id == NOTES || !is_open()) && !self.switched.iter().any(has_stayed)
    }

    /// Reads the answer off the screen without asking the model once more. If it cannot be told apart, the model looks.
    async fn answer_value(&mut self, name: &str) -> Result<Next, Stop> {
        let start = Instant::now();
        loop {
            let value = match screen::find_to_read(name, &self.now) {
                Found::One(item) => value_of(item, name),
                _ => None,
            };
            if let Some(value) = value {
                return Ok(Next::End(Outcome::Answer(value)));
            }
            if start.elapsed() > PATIENCE && !(start.elapsed() < PATIENCE * 6 && self.scroll(Direction::Down, false).await?) {
                return Ok(Next::Show { picture: false });
            }
            self.now = self.glance().await?;
        }
    }

    /// A place on the last picture. If the list knows what is there, its name decides whether that is allowed.
    async fn touch(&mut self, x: u32, y: u32) -> Result<(), Stop> {
        self.may_change()?;
        if signin::offer(&self.now).is_some() {
            return refuse("iOS offers to sign in here; tap its button by its name");
        }
        let spot = Spot { x: f64::from(x) / 1000.0, y: f64::from(y) / 1000.0 };
        let point = (spot.x * self.now.frame.width, spot.y * self.now.frame.height);
        let label = self.now.items.iter().rfind(|item| item.frame.contains(point)).map(|item| item.label.clone()).unwrap_or_default();
        let risk = guard::risk_of_control(&label, &self.now);
        self.consent(risk, &label).await?;
        self.remember(risk);
        self.phone.touch(spot, Duration::ZERO).await?;
        self.settle(risk, State::Pressed)?;
        // pages that need a picture often show no change to those who only read
        self.stir(QUIET_PICTURE).await?;
        Ok(())
    }
}

fn now() -> jiff::civil::DateTime {
    jiff::Zoned::now().datetime()
}

/// A line that speaks of an item by its number, with the name the item had.
fn by_name(line: &str, action: &Action, seen: &Screen) -> String {
    let (Action::Tap(Aim::Number(number)) | Action::Hold(Aim::Number(number)) | Action::Type(Aim::Number(number), _) | Action::Set(Aim::Number(number), _)) = action else {
        return line.to_owned();
    };
    let label = number.checked_sub(1).and_then(|index| seen.items.get(index)).map(|item| item.label.as_str()).unwrap_or_default();
    format!("{} (chosen after looking at the page)", line.replacen(&number.to_string(), &format!("\"{label}\""), 1))
}

/// What the search of an app is asked for by; every other name for it is found, too.
const SEARCH: &str = "Ara";
/// Keeps every letter as it is written.
const NOTES: &str = "com.apple.mobilenotes";

/// Whether everything of `old` can still be read on `new`, next to more.
fn contains_page(new: &Screen, old: &Screen) -> bool {
    !old.items.is_empty() && new.items.len() > old.items.len() && old.items.iter().all(|item| new.items.iter().any(|other| other.label == item.label))
}

/// The value next to a name; some rows read "iOS Sürümü, 27.2" as one label.
fn value_of(item: &Item, name: &str) -> Option<String> {
    if !item.value.is_empty() {
        return Some(item.full_value().to_owned());
    }
    let rest = item.full_label().split_once(", ").filter(|(label, _)| fold(label) == fold(name)).map(|(_, rest)| rest.trim());
    rest.filter(|rest| !rest.is_empty()).map(str::to_owned)
}

/// As wide as text on a phone needs to stay readable; more only takes longer to look at.
const PICTURE_WIDTH: u32 = 620;

/// A picture small enough to be looked at quickly.
fn shrink(png: &[u8]) -> Result<Vec<u8>, image::ImageError> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)?;
    let height = picture.height() * PICTURE_WIDTH / picture.width().max(1);
    let small = picture.resize_exact(PICTURE_WIDTH, height, image::imageops::FilterType::Triangle).into_rgb8();
    let mut jpeg = std::io::Cursor::new(Vec::new());
    small.write_to(&mut jpeg, image::ImageFormat::Jpeg)?;
    Ok(jpeg.into_inner())
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}
