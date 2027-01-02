//! Carries out jobs: one part after another, each by a Claude that knows nothing but what it needs, and only what was seen
//! on the phone counts as done. Everything that happens is on the disk before the next thing begins, so a job goes on
//! after anything that can break: the phone, the app, this Mac.

use std::future::Future;

use jiff::ToSpan;
use jiff::civil::DateTime;
use tracing::info;

use crate::agent::{Event, Outcome, UNCERTAIN};
use crate::core::action::{self, Action, Aim};
use crate::core::guard::Risk;
use crate::core::inquiry::Inquiry;
use crate::core::job::{self, Gate, Job, Need, Next, Part};
use crate::core::ledger::{self, Entry, Step};
use crate::core::order::Order;
use crate::core::proof;
use crate::core::screen::{Role, Screen, lines, reads_much_the_same, reads_the_same_but_for_numbers};
use crate::core::words::fold;
use crate::handover::{Reply, Verdict};
use crate::here::desk::Trace;
use crate::language::{Both, both};
use crate::store::{Keep, StoreError};

/// So many of those that are over are kept. An app asks again within seconds, or when somebody opens it the next time.
const MOST_ENDED: usize = 20;

/// So many hours the same words may be the same request once more.
pub const ASKED_AGAIN_WITHIN: i64 = 1;

pub const ALREADY: Both = both("Bunu zaten yapıyorum.", "I'm already on it.");

/// How a job ended with which he does not want to go on.
pub const LEFT: Both = both("Peki, bıraktım.", "All right, I left it.");

/// The last step of a job that must not happen twice and may have happened.
pub fn may_have_done(job: &Job) -> Option<&Entry> {
    job.ledger.iter().rfind(|entry| entry.step.is_final && (entry.is_open() || entry.state == ledger::State::Confirmed))
}

/// Puts a job back after something happened to it. Of plain requests only the last one is worth keeping.
pub fn save(jobs: &mut dyn Keep, job: Job) -> Result<(), StoreError> {
    jobs.change(&mut |all, _| with(all, &job))
}

/// These jobs with this one as it is now. `None`: it is there just so.
fn with(all: &[Job], job: &Job) -> Option<Vec<Job>> {
    let is_plain = |job: &Job| job.parts.is_empty() && job.end.is_none();
    // what a request that broke off may have done for good is known only from it, and he may ask for the same again
    let may_be_asked_again = |other: &Job| may_have_done(other).is_some() && other.since >= job.since.saturating_sub(ASKED_AGAIN_WITHIN.hours());
    let is_kept = |other: &&Job| other.id == job.id || !(is_plain(other) && is_plain(job)) || may_be_asked_again(other);
    let mut all: Vec<Job> = all.iter().filter(is_kept).cloned().collect();
    match all.iter_mut().find(|other| other.id == job.id) {
        Some(place) if place == job => return None,
        Some(place) => place.clone_from(job),
        None => all.push(job.clone()),
    }
    let mut surplus = all.iter().filter(|job| job.end.is_some()).count().saturating_sub(MOST_ENDED);
    all.retain(|job| job.end.is_none() || surplus == 0 || { surplus -= 1; false });
    Some(all)
}

/// Keeps nothing of a request but how it ended.
pub fn end(jobs: &mut dyn Keep, id: &str, text: &str, has_worked: bool) -> Result<(), StoreError> {
    let ended = find(jobs, id).map(|job| job.ended(text, has_worked));
    ended.map_or(Ok(()), |job| save(jobs, job))
}

pub fn remove(jobs: &mut dyn Keep, id: &str) -> Result<(), StoreError> {
    jobs.change(&mut |all, _| all.iter().any(|job| job.id == id).then(|| all.iter().filter(|job| job.id != id).cloned().collect()))
}

pub fn find<'a>(jobs: &'a dyn Keep, id: &str) -> Option<&'a Job> {
    jobs.all().iter().find(|job| job.id == id)
}

/// His answer to a card of this job, however long ago whoever showed it came to an end. False: nothing waits for that answer any more.
pub fn answer(jobs: &mut dyn Keep, id: &str, about: &str, is_yes: bool, now: DateTime) -> Result<bool, StoreError> {
    let Some(job) = find(jobs, id).cloned() else { return Ok(false) };
    if about == job.renewal().id() {
        return if is_yes { save(jobs, job.renewed(now)) } else { end(jobs, id, LEFT.now(), false) }.map(|()| true);
    }
    let Some(number) = job.asked_in(about) else { return Ok(false) };
    let answered = job.answered(number, is_yes);
    save(jobs, if is_yes { answered.renewed(now) } else { answered }).map(|()| true)
}

/// He has something more to say about a job that none of its parts is being done of. False: there is none any more.
pub fn hear_more(jobs: &mut dyn Keep, id: &str, words: &str) -> Result<bool, StoreError> {
    let Some(job) = find(jobs, id).filter(|job| !job.parts.is_empty() && job.end.is_none()) else { return Ok(false) };
    let job = job.with_words(words);
    save(jobs, job).map(|()| true)
}

/// Only a call for his own hand may be over on his word. In particular a doubt stays in the ledger.
pub fn answer_in_words(jobs: &mut dyn Keep, id: &str, about: &str, words: &str, reply: Option<Reply>, now: DateTime) -> Result<bool, StoreError> {
    let Some(job) = find(jobs, id) else { return Ok(false) };
    if about == job.renewal().id() {
        return still_wanted(jobs, id, words, now);
    }
    let Some(number) = job.asked_in(about) else { return Ok(false) };
    reply_to_part(jobs, id, number, words, reply, now)
}

/// He was asked whether he still wants it at all. Whatever is no plain no is something to go on with, and each step that asks will ask again.
fn still_wanted(jobs: &mut dyn Keep, id: &str, words: &str, now: DateTime) -> Result<bool, StoreError> {
    if Need::Hand.answer(words) == Some(false) {
        return end(jobs, id, LEFT.now(), false).map(|()| true);
    }
    let Some(job) = find(jobs, id) else { return Ok(false) };
    let job = job.renewed(now).with_words(words);
    save(jobs, job).map(|()| true)
}

fn reply_to_part(jobs: &mut dyn Keep, id: &str, number: usize, words: &str, reply: Option<Reply>, now: DateTime) -> Result<bool, StoreError> {
    let Some(job) = find(jobs, id) else { return Ok(false) };
    let Some(gate) = job.gate(number) else { return Ok(false) };
    let next = match (gate.need.is_by_hand(), reply) {
        (true, Some(Reply::Done)) => job.answered(number, true).renewed(now),
        (true, Some(Reply::Stop)) => job.answered(number, false),
        // The page stays his if nobody could tell whether he is done.
        (true, Some(Reply::Later) | None) => return Ok(false),
        _ => job.answered_in_words(number, words).renewed(now),
    };
    save(jobs, next).map(|()| true)
}

/// He does not want it any more. What was done for good stays known for a while, or the same words would do it once more.
pub fn give_up(jobs: &mut dyn Keep, id: &str) -> Result<(), StoreError> {
    match find(jobs, id).filter(|job| may_have_done(job).is_some()).cloned() {
        Some(job) => save(jobs, Job { parts: Vec::new(), ..job }),
        None => remove(jobs, id),
    }
}

/// The plan that began with the same words and is not done yet.
pub fn unfinished<'a>(jobs: &'a dyn Keep, words: &str) -> Option<&'a Job> {
    jobs.all().iter().find(|job| !job.parts.is_empty() && job.is_planned && job.was_asked(words))
}

/// All that he asked for with these words and that is not done yet.
fn same<'a>(jobs: &'a dyn Keep, words: &str) -> impl Iterator<Item = &'a Job> {
    jobs.all().iter().filter(move |job| !job.parts.is_empty() && !job.is_planned && job.was_asked(words))
}

/// The job that a request becomes if it takes several parts or the owner's own hand.
pub fn made_of(jobs: &dyn Keep, id: &str, words: &str, is_planned: bool, outcome: &Outcome, now: DateTime) -> Option<Job> {
    match outcome {
        Outcome::Parts(parts) => Some(Job::new(id, words, is_planned, parts.clone(), now)),
        Outcome::Needs(gate) => {
            let (ledger, beside) = find(jobs, id).map(|job| (job.ledger.as_slice(), job.beside.clone())).unwrap_or_default();
            Some(Job { beside, ..Job::of_one(id, words, is_planned, gate.clone(), ledger, now) })
        }
        _ => None,
    }
}

/// The kind of a step that only fills in a form.
const WRITING: &str = "writing";
/// So many texts that came after a press are kept.
const MOST_WORDS: usize = 12;

/// What a request has done, from what happens in it. If it breaks off, this is all that is left of it.
#[derive(Debug, Clone, Default)]
pub struct Trail {
    /// The app it was in.
    app: String,
    lines: Vec<String>,
    /// When the step at hand began, and the last one that the phone answered.
    begun: Option<DateTime>,
    seen: Option<DateTime>,
    /// Nobody has seen yet what came of the last line.
    is_open: bool,
    /// What was pressed since a page was shown.
    pressed: Vec<String>,
}

impl Trail {
    pub fn hear(&mut self, event: &Event, now: DateTime) {
        match event {
            Event::Shown { screen } => {
                let app = screen.strip_prefix("app \"").and_then(|rest| rest.split_once('"')).map(|(app, _)| app);
                self.app = app.filter(|app| !app.is_empty()).unwrap_or(&self.app).to_owned();
                self.is_open = false;
                self.pressed.clear();
            }
            Event::Starting { .. } => self.begun = Some(now),
            Event::Step { named, problem, .. } if problem.is_none() || problem.as_deref() == Some(UNCERTAIN) => {
                let parsed = action::parse(named);
                if let Ok(Action::Open { app, .. } | Action::Find { app, .. }) = &parsed {
                    self.app.clone_from(app);
                }
                if problem.is_none() {
                    self.seen = self.begun;
                }
                if let Ok(Action::Tap(Aim::Name(name)) | Action::Hold(Aim::Name(name))) = &parsed {
                    self.pressed.push(name.clone());
                }
                if !matches!(parsed, Ok(Action::Look | Action::Picture | Action::PictureOn(_) | Action::Wait | Action::Done(_) | Action::Answer(_) | Action::AnswerValue(_) | Action::Fail(_))) {
                    self.lines.push(named.clone());
                    self.is_open = true;
                }
            }
            _ => {}
        }
    }

    /// The lines, and what was pressed last.
    fn told(&self) -> (Vec<String>, Vec<String>) {
        let last = self.lines.len().saturating_sub(1);
        let lines = self.lines.iter().enumerate().map(|(at, line)| if self.is_open && at == last { format!("{line} ({UNCERTAIN})") } else { line.clone() }).collect();
        (lines, self.pressed.clone())
    }
}

/// The job that a plain request becomes when the phone went away in the middle of it, with what its book has. `before`: what he had heard until then.
pub fn broken_off(jobs: &dyn Keep, id: &str, words: &str, before: &str, trail: &Trail, now: DateTime) -> Job {
    let ledger = find(jobs, id).map(|job| ledger::broken_off(&job.ledger, trail.seen)).unwrap_or_default();
    let app = if trail.app.is_empty() { "iPhone" } else { &trail.app };
    Job::broken(id, words, app, before, trail.told(), ledger, now)
}

/// The same for a job that was made of one and broke off again. One of several parts has the traces of each part in its book.
pub fn broken_again(jobs: &mut dyn Keep, id: &str, trail: &Trail) -> Result<(), StoreError> {
    find(jobs, id).filter(|job| job.broke.is_some()).map(|job| job.broken_again(trail.told())).map_or(Ok(()), |job| save(jobs, job))
}

/// Whether a book inside the app of the phone is still there after iOS has ended the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lasting {
    Kept,
    /// Then nobody would know afterwards what was done, so nothing is done that must not happen twice.
    Lost,
    /// It is not inside the app but on a Mac, where nothing is missing that the service has.
    OnTheMac,
}

impl Lasting {
    fn in_the_app(self) -> Option<Self> {
        (self != Self::OnTheMac).then_some(self)
    }
}

/// Where whoever does something on the phone writes down what cannot be undone, before he does it. A plain request has a
/// book, too: if this Mac stops in the middle of it and the app asks again, it must not be done twice.
pub struct Book<'a> {
    jobs: &'a mut dyn Keep,
    id: &'a str,
    words: &'a str,
    part: Option<usize>,
    /// Somebody only looks whether something is done, so nothing may be written.
    is_shut: bool,
    /// The request is done inside the app of the phone (`crate::here`), where there are no plans and no jobs. `None` on this Mac.
    here: Option<Lasting>,
    /// The request is another program's and not the owner's (`crate::programs`): it neither plans nor becomes a job.
    is_for_another: bool,
    /// The step that is being taken.
    at_hand: Option<String>,
    /// The heading of the page that shows what is to be deleted, before it is opened.
    listed_on: Option<String>,
    /// The numbers of what our own app was told to do in this try.
    told: Vec<String>,
    /// An appointment that was not written, because one stands there at that time already. Whoever wants it all the same says so once more.
    held_back: Option<Order>,
    /// What the page said before the last press.
    before: Vec<String>,
    /// He has just said yes to the step that comes, and knows that it may be the second of its kind.
    has_agreed: bool,
    /// That step is what was pressed when the line broke.
    is_again: bool,
    /// He goes on with a talk, in this chat.
    is_in_talk: bool,
    chat: Option<&'a str>,
    /// What another request has done of what was to be written down last.
    elsewhere: Option<Entry>,
}

/// Number, original order, and any state that number already had before this delivery.
type IntendedOrder = (String, Order, Option<ledger::State>);

/// The same for any step that is written down. An order that another request has given meanwhile is that one under its number, and our app does it once.
type Written = (String, Option<Order>, Option<ledger::State>);

/// Whoever thinks reads it where a step is not taken because of `Book::done_elsewhere`.
const ELSEWHERE: &str = "the owner has asked for the same in another chat, and it is done there or about to be. Do not do it again";

/// What may have happened of what other requests of the same words have written down. An order that both have given under one number holds up neither of them: else nobody would do the rest.
fn of_these_words<'a>(beside: &'a [Trace], words: &str, own: &[Entry]) -> impl DoubleEndedIterator<Item = &'a Entry> {
    beside.iter().filter(move |trace| trace.entry.state != ledger::State::Absent && job::is_asked_in(&trace.words, words) && own.iter().all(|entry| entry.key != trace.entry.key)).map(|trace| &trace.entry)
}

/// The same order as another request has given it meanwhile, under a number that this one has not told our app yet.
fn of_this_order<'a>(beside: &'a [Trace], order: &Order, told: &[String], id: &str) -> Option<&'a Trace> {
    let is_same = |trace: &&Trace| trace.entry.step.order.as_ref().is_some_and(|theirs| theirs.is_same(order));
    beside.iter().filter(|trace| trace.job != id && trace.entry.state != ledger::State::Absent && !told.contains(&trace.entry.key)).find(is_same)
}

impl<'a> Book<'a> {
    pub fn new(jobs: &'a mut dyn Keep, id: &'a str, words: &'a str, part: Option<usize>) -> Self {
        Self { jobs, id, words, part, is_shut: false, here: None, is_for_another: false, at_hand: None, listed_on: None, told: Vec::new(), held_back: None, before: Vec::new(), has_agreed: false, is_again: false, is_in_talk: false, chat: None, elsewhere: None }
    }

    /// For what he says in a talk that goes on, or with something added. "Evet, gönder" means something else in another one, and "bunu gönder" with another picture, so there the same words count
    /// only together with the same step.
    pub fn in_talk(self, chat: Option<&'a str>) -> Self {
        Self { is_in_talk: true, chat, ..self }
    }

    /// The parts of a job come when nobody is at that talk any more, so it knows that by itself.
    fn is_in_talk(&self) -> bool {
        self.is_in_talk || self.job().is_some_and(|job| job.is_in_talk)
    }

    /// For somebody who only looks.
    pub fn shut(jobs: &'a mut dyn Keep, id: &'a str, words: &'a str, part: usize) -> Self {
        Self { is_shut: true, ..Self::new(jobs, id, words, Some(part)) }
    }

    /// For a request that is done by `here::carry_out`, inside the app of the phone or beside another one on a Mac.
    pub fn here(jobs: &'a mut dyn Keep, id: &'a str, words: &'a str, lasting: Lasting) -> Self {
        Self { here: lasting.in_the_app(), ..Self::new(jobs, id, words, None) }
    }

    /// A part of a job that the crew there does, or the proof that looks at what it did.
    pub fn here_of(jobs: &'a mut dyn Keep, id: &'a str, words: &'a str, part: usize, lasting: Lasting, is_shut: bool) -> Self {
        Self { is_shut, here: lasting.in_the_app(), ..Self::new(jobs, id, words, Some(part)) }
    }

    /// For what another program asks for.
    pub fn for_another(jobs: &'a mut dyn Keep, id: &'a str) -> Self {
        // none of its words are written down
        Self { is_for_another: true, ..Self::new(jobs, id, "", None) }
    }

    pub fn id(&self) -> &str {
        self.id
    }

    /// Whether the job with this number still stands.
    pub fn is_open(&self, id: &str) -> bool {
        find(self.jobs, id).is_some_and(|job| job.end.is_none())
    }

    pub fn is_for_another(&self) -> bool {
        self.is_for_another
    }

    pub fn is_here(&self) -> bool {
        self.here.is_some()
    }

    /// Whether nobody may know afterwards what is written down now.
    pub fn may_be_lost(&self) -> bool {
        self.here == Some(Lasting::Lost)
    }

    fn job(&self) -> Option<&Job> {
        find(self.jobs, self.id)
    }

    /// The part of the job that is being done, if this belongs to one.
    fn page(&self) -> Option<(&Job, &Part)> {
        let job = self.job()?;
        Some((job, job.part(self.part?)?))
    }

    pub fn is_of_job(&self) -> bool {
        self.part.is_some()
    }

    /// Whether this goes on with a request that broke off.
    pub fn is_after_break(&self) -> bool {
        self.page().is_some_and(|(job, _)| job.broke.is_some())
    }

    /// Whether this was pressed right before the line broke, so that nobody has seen what came of it.
    pub fn was_pressed_last(&self, control: &str) -> bool {
        self.page().and_then(|(job, _)| job.broke.as_ref()).is_some_and(|broke| broke.pressed.iter().any(|name| fold(name) == fold(control)))
    }

    /// He said yes to the step that comes next.
    pub fn agreed(&mut self, control: &str) {
        self.has_agreed = true;
        self.is_again = self.was_pressed_last(control);
    }

    /// The phone took a press.
    pub fn took(&mut self) -> Result<(), StoreError> {
        if std::mem::take(&mut self.is_again) { self.forget_pressed() } else { Ok(()) }
    }

    /// What was pressed when the line broke was pressed again, or it does no harm. The next "Devam" is another one.
    pub fn forget_pressed(&mut self) -> Result<(), StoreError> {
        let job = self.page().filter(|(job, _)| job.broke.as_ref().is_some_and(|broke| !broke.pressed.is_empty())).map(|(job, _)| job.without_pressed());
        job.map_or(Ok(()), |job| save(self.jobs, job))
    }

    /// What the owner was asked for the part at hand, and what he said.
    pub fn answer(&self) -> Option<&(Inquiry, bool)> {
        self.page()?.1.answer.as_ref()
    }

    pub(crate) fn already_answered(&self, card: &Inquiry) -> bool {
        self.page().is_some_and(|(_, part)| part.replies.iter().any(|(asked, _)| asked == card))
    }

    /// Whether a card about a step of this part was answered in words.
    pub(crate) fn was_answered_in_words(&self) -> bool { self.page().is_some_and(|(_, part)| part.takes_his_key) }

    pub(crate) fn add_words(&mut self, words: &str) -> Result<(), StoreError> {
        let Some((job, part)) = self.page() else { return Ok(()) };
        let number = part.number;
        let mut job = job.with_words(words);
        if let Some(part) = job.parts.iter_mut().find(|part| part.number == number) {
            part.answer = None;
        }
        save(self.jobs, job)
    }

    /// He said no.
    pub fn decline(&mut self, card: Inquiry) -> Result<(), StoreError> {
        self.page().map(|(job, part)| job.declined(part.number, &card)).map_or(Ok(()), |job| save(self.jobs, job))
    }

    /// What the part at hand is about, for whoever judges its steps.
    pub fn goal(&self) -> String {
        self.page().map(|(job, part)| job.fill(&part.goal)).unwrap_or_default()
    }

    pub fn app(&self) -> Option<&str> {
        self.page().map(|(_, part)| part.app.as_str())
    }

    /// How often the part at hand has taken a step of this kind before, in an earlier try as well.
    pub fn times(&self, risk: Risk) -> usize {
        self.taken().filter(|kind| *kind == risk.name()).count()
    }

    /// The kinds of all steps that it has taken, by their names (`Risk::name`).
    pub fn taken(&self) -> impl Iterator<Item = &str> {
        let is_one = |entry: &&Entry| entry.step.part == self.part && entry.state == ledger::State::Confirmed;
        self.job().into_iter().flat_map(|job| &job.ledger).filter(is_one).map(|entry| entry.step.kind.as_str())
    }

    /// What has to be handed on and was not yet.
    pub fn missing(&self) -> Option<&str> {
        if self.is_shut { None } else { self.page().and_then(|(job, part)| job.missing(part.number)) }
    }

    /// Hands something on, or says why it may not take the place of what an earlier part gave.
    pub fn keep(&mut self, name: &str, texts: &[String], refusals: &[proof::Rejection]) -> Result<Result<(), String>, StoreError> {
        match self.page().map(|(job, part)| job.handed_on(part.number, name, texts, refusals)) {
            Some(Ok(job)) => save(self.jobs, job).map(Ok),
            Some(Err(why)) => Ok(Err(why)),
            None => Ok(Ok(())),
        }
    }

    /// Somebody presses something on this page. If it lists what is to be deleted, this is where it will be missed.
    pub fn passes(&mut self, screen: &Screen) {
        let gone = self.page().map(|(job, part)| job.proof(part.number).1).unwrap_or_default();
        if self.listed_on.is_none() && !gone.is_empty() && gone.iter().all(|text| proof::shows(screen, text)) {
            self.listed_on = screen.items.iter().find(|item| item.role == Role::Title).map(|item| item.label.clone()).or(Some(screen.app.clone()));
        }
    }

    /// Another request of the same words that is done at the same time has done this for good, or is about to. Whichever of them comes second does not do it again, and this is what he hears of it.
    pub fn done_elsewhere(&self) -> Option<String> {
        let (beside, own) = (self.jobs.beside(), self.job().map(|job| job.ledger.as_slice()).unwrap_or_default());
        // in a talk nobody can tell before the step is there
        let of_these = if self.is_in_talk() { None } else { of_these_words(&beside, self.words, own).next_back() };
        let title = self.elsewhere.as_ref().or(of_these)?.title();
        Some(say!("Aynısını başka bir sohbette de istedin. Orada yaptım ya da yapıyorum, burada bir daha yapmadım: {title}.", "You asked for the same in another chat. I did it there, or I'm doing it now, so I didn't do it again here: {title}."))
    }

    /// Why nothing that cannot be undone may be done just now.
    pub fn doubt(&self) -> Option<String> {
        self.job().and_then(|job| ledger::doubt(&job.ledger, self.part))
    }

    /// Writes down a step that cannot be undone and is about to be taken. `Err` says why it must not be.
    pub fn intend(&mut self, risk: Risk, screen: &Screen, about: &str, content: &str, now: DateTime) -> Result<Result<(), String>, StoreError> {
        let step = Step { part: self.part, kind: risk.name().into(), app: screen.app.clone(), about: about.into(), content: content.into(), is_final: true, order: None };
        self.write(step, Some(screen), 0, now).map(|result| result.map(drop))
    }

    fn is_mine(&self, entry: &Entry) -> bool {
        entry.step.part == self.part && entry.state != ledger::State::Absent
    }

    /// What an earlier try had our own app do, if it was this.
    fn known_order(&self, order: &Order) -> Option<IntendedOrder> {
        let job = self.job()?;
        // for one thing of a list one of a kind is enough
        let is_single = self.page().is_some_and(|(_, part)| part.item.is_some());
        let is_same = |old: &Order| old.is_like(order) || (is_single && std::mem::discriminant(old) == std::mem::discriminant(order));
        let mut mine = job.ledger.iter().filter(|entry| self.is_mine(entry) && !self.told.contains(&entry.key)).filter_map(|entry| Some((entry, entry.step.order.as_ref()?)));
        mine.find(|(_, old)| is_same(old)).map(|(entry, old)| (entry.key.clone(), old.clone(), Some(entry.state)))
    }

    /// Takvim shows what is new a moment later. Whoever does not see it there writes it once more, in other words.
    fn is_there_already(&mut self, order: &Order) -> Option<String> {
        if !matches!(order, Order::Event { .. }) || self.held_back.take().as_ref() == Some(order) {
            return None;
        }
        let is_there = |entry: &&Entry| entry.state == ledger::State::Confirmed && self.told.contains(&entry.key) && entry.step.order.as_ref().is_some_and(|old| old.is_like(order));
        let title = self.job()?.ledger.iter().find(is_there)?.step.content.clone();
        self.held_back = Some(order.clone());
        Some(format!("not written: in this request the phone has already put \"{title}\" into the calendar at that very time, and it said that it worked. A page of the calendar may show it only later. If this is the same appointment, it is done. Only if he asked for a second one at that time, give this line once more"))
    }

    /// Whether our own app would be told something that it was not told before the line broke. The owner may have done that himself meanwhile.
    pub fn is_new_after_break(&self, order: &Order) -> bool {
        self.is_after_break() && self.known_order(order).is_none()
    }

    /// The same for something our own app does. Returns the number it knows it by and what to tell it. What an earlier try had
    /// it do is told once more just as it was, whatever words this one has for it: under its number the app does it once.
    pub fn intend_order(&mut self, order: &Order, now: DateTime) -> Result<Result<IntendedOrder, String>, StoreError> {
        let before = self.job().map_or(0, |job| job.ledger.iter().filter(|entry| self.is_mine(entry) && self.told.contains(&entry.key) && entry.step.order.as_ref() == Some(order)).count());
        let (key, order, prior) = match self.known_order(order) {
            Some(known) => known,
            None => {
                if let Some(why) = self.is_there_already(order) {
                    return Ok(Err(why));
                }
                let step = Step { part: self.part, kind: "order".into(), app: "Freefall".into(), about: String::new(), content: order.title(), is_final: true, order: Some(order.clone()) };
                match self.write(step, None, before, now)? {
                    Ok((key, theirs, prior)) => (key, theirs.unwrap_or_else(|| order.clone()), prior),
                    Err(why) => return Ok(Err(why)),
                }
            }
        };
        self.told.push(key.clone());
        self.at_hand = Some(key.clone());
        Ok(Ok((key, order, prior)))
    }

    /// A text goes into a form.
    pub fn wrote(&mut self, screen: &Screen, text: &str, now: DateTime) -> Result<(), StoreError> {
        self.trace(WRITING, screen, text, now)
    }

    /// Something is pressed. Not every button that does something for good says so. In a part that has such a step it may be
    /// any of them, until there was one that did.
    pub fn pressed(&mut self, screen: &Screen, control: &str, now: DateTime) -> Result<(), StoreError> {
        let is_awaited = self.page().is_some_and(|(job, part)| part.is_final && !job.traces(part.number).iter().any(|entry| entry.step.is_final));
        if is_awaited { self.trace(ledger::PRESSING, screen, control, now) } else { Ok(()) }
    }

    /// It can be undone, as far as anybody can tell, but whoever does the part again has to know that something may be there.
    fn trace(&mut self, kind: &str, screen: &Screen, content: &str, now: DateTime) -> Result<(), StoreError> {
        if self.part.is_some() && !self.is_shut {
            let step = Step { part: self.part, kind: kind.into(), app: screen.app.clone(), about: String::new(), content: content.into(), is_final: false, order: None };
            self.write(step, Some(screen), 0, now)?.ok();
            self.at_hand = None;
        }
        Ok(())
    }

    fn write(&mut self, step: Step, screen: Option<&Screen>, before: usize, now: DateTime) -> Result<Result<Written, String>, StoreError> {
        self.at_hand = None;
        if self.is_shut {
            return Ok(Err("only look, change nothing".into()));
        }
        let plain = || Job { is_in_talk: self.is_in_talk, chat: self.chat.map(str::to_owned), ..Job::new(self.id, self.words, false, Vec::new(), now) };
        let job = self.job().cloned().unwrap_or_else(plain);
        let has_agreed = std::mem::take(&mut self.has_agreed);
        let objection = if has_agreed { ledger::objection_after_a_yes } else { ledger::objection };
        if step.is_final && let Some(why) = self.doubt().or_else(|| objection(&job.ledger, &step)) {
            return Ok(Err(why));
        }
        let (there, gone) = self.part.map(|part| job.proof(part)).unwrap_or_default();
        let key = ledger::key(self.id, &step, before);
        // pressed once more, what it did the first time was not there before
        // a sheet that asks "really?" does not show the thing either, but it stood in the list before
        let was_seen = there.is_empty() && self.listed_on.is_some();
        let was_there = !was_seen && screen.is_some_and(|screen| proof::is_shown(screen, &there, &gone)) && job.ledger.iter().all(|entry| entry.key != key || entry.was_there || entry.state == ledger::State::Absent);
        let state = if step.is_final { ledger::State::Intended } else { ledger::State::Pressed };
        let entry = Entry { key: key.clone(), step, state, at: now, was_there, listed_on: self.listed_on.clone().unwrap_or_default(), after: Vec::new() };
        self.before = screen.map(|screen| proof::new_words(screen, &[])).unwrap_or_default();
        let prior = job.ledger.iter().find(|entry| entry.key == key).map(|entry| entry.state);
        let (id, words, told, is_in_talk) = (self.id, self.words, &self.told, self.is_in_talk());
        let (mut written, mut elsewhere) = (Err(ELSEWHERE.to_owned()), None);
        // looked at and written in one go, or two requests that come to it at the same time would both find nothing
        self.jobs.change(&mut |all, beside| {
            elsewhere = of_these_words(beside, words, &job.ledger).rfind(|theirs| entry.step.is_final && (!is_in_talk || theirs.step.is_like(&entry.step))).cloned();
            let (entry, prior) = match entry.step.order.as_ref().and_then(|order| of_this_order(beside, order, told, id)).map(|trace| &trace.entry) {
                Some(theirs) => (Entry { key: theirs.key.clone(), step: Step { part: entry.step.part, ..theirs.step.clone() }, ..entry.clone() }, Some(theirs.state)),
                None if elsewhere.is_some() => return None,
                None => (entry.clone(), prior),
            };
            written = Ok((entry.key.clone(), entry.step.order.clone(), prior));
            with(all, &job.intended(entry))
        })?;
        self.at_hand = written.as_ref().ok().map(|(key, ..)| key.clone());
        self.elsewhere = elsewhere.filter(|_| written.is_err());
        Ok(written)
    }

    /// What the app writes after the last press of a part is kept for whoever looks for the proof. It proves nothing by itself: a page that asks
    /// once more has the same words on it as the one that says that it was done.
    pub fn sees(&mut self, screen: &Screen) -> Result<(), StoreError> {
        let Some((job, part)) = self.page().filter(|_| !self.is_shut) else { return Ok(()) };
        let Some(entry) = job.ledger.iter().rfind(|entry| entry.step.part == Some(part.number)) else { return Ok(()) };
        if entry.state != ledger::State::Pressed || entry.step.kind == WRITING || entry.step.app != screen.app {
            return Ok(());
        }
        let new: Vec<String> = proof::new_words(screen, &self.before).into_iter().filter(|text| !entry.after.contains(text)).collect();
        if new.is_empty() || entry.after.len() >= MOST_WORDS {
            return Ok(());
        }
        let after = entry.after.iter().cloned().chain(new).take(MOST_WORDS).collect();
        let seen = Entry { after, ..entry.clone() };
        let ledger = job.ledger.iter().map(|entry| if entry.key == seen.key { seen.clone() } else { entry.clone() }).collect();
        let job = Job { ledger, ..job.clone() };
        save(self.jobs, job)
    }

    /// What came of the step at hand. A control that was gone was not pressed, but the one before it may have been: iOS
    /// asks "really?", and both belong to one step.
    pub fn settle(&mut self, state: ledger::State) -> Result<(), StoreError> {
        let Some((job, key)) = self.job().cloned().zip(self.at_hand.clone()) else { return Ok(()) };
        let Some(entry) = job.ledger.iter().find(|entry| entry.key == key) else { return Ok(()) };
        if entry.state == state || (state == ledger::State::Absent && entry.state != ledger::State::Intended) {
            return Ok(());
        }
        save(self.jobs, Job { ledger: ledger::settled(&job.ledger, &key, state), ..job })
    }

    /// The app itself says that the step at hand did not work, so it was not taken: it may be tried again, and nobody has to look whether it is done.
    pub fn refused(&mut self) -> Result<(), StoreError> {
        let Some((job, key)) = self.job().cloned().zip(self.at_hand.clone()) else { return Ok(()) };
        let is_pressed = job.ledger.iter().any(|entry| entry.key == key && entry.state == ledger::State::Pressed);
        if is_pressed { save(self.jobs, Job { ledger: ledger::settled(&job.ledger, &key, ledger::State::Absent), ..job }) } else { Ok(()) }
    }

    /// The phone knows whom the owner means by a name that was heard otherwise.
    pub fn call(&mut self, said: &str, meant: &str) -> Result<(), StoreError> {
        let Some(job) = self.job().filter(|_| said != meant).zip(self.part).map(|(job, part)| job.called(part, said, meant)) else { return Ok(()) };
        save(self.jobs, job)
    }

    /// The next step has nothing to do with the last one.
    pub fn turn_page(&mut self) {
        self.at_hand = None;
    }
}

/// Why something ended without a result.
#[derive(Debug)]
pub enum Broken {
    /// The phone went away in the middle of it.
    Off,
    /// Claude or our app cannot be asked or the phone cannot be opened now, which may last for hours.
    NotNow,
    /// The owner has said something, and that comes first.
    PutOff,
    Store(StoreError),
}

impl From<StoreError> for Broken {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// Whoever does the work: the service with the owner's phone, or a test with a simulated one.
pub trait Crew {
    fn jobs(&mut self) -> &mut dyn Keep;
    fn now(&self) -> DateTime;
    /// The app that was used last, by its name.
    fn app(&self) -> String;
    /// Whether the owner's app is there to tell him something.
    fn is_heard(&self) -> bool;
    /// Has a fresh Claude do a part, with everything it writes down in the job's book.
    fn act(&mut self, job: &Job, number: usize) -> impl Future<Output = Result<Outcome, Broken>>;
    /// Whether a part's proof can be read on a freshly opened page.
    fn check(&mut self, job: &Job, number: usize) -> impl Future<Output = Result<bool, Broken>>;
    /// Tells our app once more, under the number it knows, what it was told before. `None` if it does not answer.
    fn repeat(&mut self, key: &str, order: &Order) -> impl Future<Output = Option<Result<String, String>>>;
    /// Brings the page to the front on which the owner has something to do. False if the phone is locked: he finds it when he comes.
    fn lead_to(&mut self, gate: &Gate) -> impl Future<Output = Result<bool, Broken>>;
    /// Whether the owner has said or pressed something that nobody has looked at yet.
    fn has_word(&self) -> bool;
    /// Whether his stop of this job is among that.
    fn has_stopped(&self, job: &str) -> bool;
    /// What the screen shows, for whoever waits for the owner.
    fn look(&mut self) -> impl Future<Output = Option<Screen>>;
    /// Has somebody look whether this screen shows that the owner is done, while everything else goes on. A new question takes the place of the last.
    fn ask_whether_done(&mut self, job: &Job, gate: &Gate, screen: &Screen);
    /// What came of that. `None`: nothing yet.
    fn verdict(&mut self) -> Option<Verdict>;
    /// Shows the owner how far a job is, and what he has to do for it to go on.
    fn show(&mut self, job: &Job, card: Option<&Inquiry>);
    /// Tells him how it ended.
    fn conclude(&mut self, job: &Job, text: &str, has_worked: bool);
}

/// The owner was called and is not done yet.
#[derive(Debug, Clone, PartialEq)]
struct Call {
    job: String,
    /// The part for which he has something to do. `None`: he is asked whether he still wants the job.
    part: Option<usize>,
    since: DateTime,
    /// He has wanted something else since, so the page he was led to is not in front any more.
    is_left: bool,
    /// Nobody looks any more whether he is done, and he was told so.
    is_on_his_word: bool,
    /// The phone was locked, so the page is still to be opened.
    is_closed: bool,
}

/// What was seen of the page the owner is at.
#[derive(Debug, Default)]
struct Watch {
    /// How it looks, and since when it has not changed.
    still: Option<(Screen, DateTime)>,
    /// Somebody looks at this one now.
    asked: Option<Screen>,
    /// On this one he was not done yet, or nobody could tell.
    last: Option<(Screen, Verdict)>,
    /// How often somebody has looked, and before when nobody looks at the same page again.
    looks: usize,
    pause: Option<(i64, DateTime)>,
}

/// Does jobs. Between two parts it comes back, so that whoever calls it can listen to the owner.
#[derive(Debug, Default)]
pub struct Runner {
    /// The job it does, and nothing of the others in the book. `None`: whichever is at hand.
    only: Option<String>,
    /// The one he has dealt with last, which goes on before those that he has asked for later.
    first: Option<String>,
    waiting: Option<Call>,
    watch: Watch,
    /// How often in a row it could not go on, and until when it does not try again.
    pause: Option<(u32, DateTime)>,
}

/// Seconds until the next try after something went away. Each one in a row is twice as long, up to a few minutes.
const FIRST_PAUSE: i64 = 2;
const LONGEST_PAUSE: i64 = 300;

/// Seconds without a change after which it is worth asking whether the owner is done.
const STILL: i64 = 4;
/// The pause after a look that brought nothing, in seconds. For the same page it doubles, up to the longest; for new pages it begins after many.
const FIRST_LOOK_AGAIN: i64 = 5;
const LAST_LOOK_AGAIN: i64 = 60;
const MANY_LOOKS: usize = 12;
/// Minutes after which nobody watches any more whether the owner has done something. He can still say so.
const WATCH: i64 = 10;
/// Seconds he has to look at something he asked for in between, before a job takes the screen again.
const GLANCE: i64 = 10;

impl Runner {
    pub fn of(id: &str) -> Self {
        Self { only: Some(id.to_owned()), ..Self::default() }
    }

    /// The job that can go on, and what comes next in it. What the owner asked for last comes first. Nobody is at it, so
    /// whatever was running was broken off. How a job ended is told when somebody is there to hear it.
    fn at_hand(&self, jobs: &dyn Keep, app: &str, is_heard: bool, now: DateTime) -> Option<(Job, Next)> {
        if self.pause.is_some_and(|(_, until)| now < until) {
            return None;
        }
        let (first, others): (Vec<&Job>, Vec<&Job>) = jobs.all().iter().rev().partition(|job| self.first.as_ref() == Some(&job.id));
        // as long as he is asked something he is asked nothing else, or two of them would take turns at that for ever. What needs nobody goes on
        let mut is_asked = false;
        // what broke off goes on only while he can stop it: he may have done that while the line was gone
        for job in first.into_iter().chain(others).filter(|job| self.only.as_ref().is_none_or(|only| *only == job.id)).filter(|job| !job.parts.is_empty() && (job.broke.is_none() || is_heard && !job.is_quiet())).map(Job::picked_up) {
            let next = job.next(app, now);
            // the screen is his until he is done, or until there is something else to do in this job
            let has_page = |number: usize| job.gate(number).is_some_and(|gate| gate.need.is_by_hand());
            let is_his = |call: &Call| call.part.is_none_or(|number| next == Next::Owner(number) && !(call.is_left && has_page(number)));
            if let Some(call) = self.waiting.as_ref().filter(|call| call.job == job.id && is_his(call)) {
                if call.part.is_some_and(has_page) {
                    return None;
                }
                is_asked = true;
                continue;
            }
            if next != Next::Later && (next != Next::Over || is_heard) && (!is_asked || next == Next::Over || needs_nobody(&job, next, now)) {
                return Some((job, next));
            }
        }
        None
    }

    pub fn has_work(&self, jobs: &dyn Keep, app: &str, is_heard: bool, now: DateTime) -> bool {
        self.goes_on_with(jobs, app, is_heard, now).is_some()
    }

    /// The number of the job for which `go_on` does something now.
    pub fn goes_on_with(&self, jobs: &dyn Keep, app: &str, is_heard: bool, now: DateTime) -> Option<String> {
        self.at_hand(jobs, app, is_heard, now).map(|(job, _)| job.id)
    }

    /// He has just asked for this job, or answered a card of it while he was called for another one: several of them can stand before him, each in a chat of its own.
    pub fn turns_to(&mut self, id: &str) {
        self.first = Some(id.to_owned());
        self.wake();
    }

    /// Does one thing for the first job that can go on.
    pub async fn go_on(&mut self, crew: &mut impl Crew) -> Result<(), StoreError> {
        let (app, is_heard, now) = (crew.app(), crew.is_heard(), crew.now());
        let Some((job, next)) = self.at_hand(crew.jobs(), &app, is_heard, now) else { return Ok(()) };
        // what another job has asked him he may answer meanwhile. Once this one is over he is asked again
        let may_stay = needs_nobody(&job, next, now) && self.open_gate(crew.jobs()).is_none();
        self.waiting.take_if(|call| !may_stay || call.job == job.id);
        self.watch = Watch::default();
        save(crew.jobs(), job.clone())?;
        let result = match next {
            Next::Over => {
                let (text, has_worked) = job.result();
                // on the disk before anybody hears it, or it would be done again for an app that has not
                end(crew.jobs(), &job.id, &text, has_worked)?;
                crew.conclude(&job, &text, has_worked);
                Ok(())
            }
            _ if job.is_old(now) => {
                crew.show(&job, Some(&job.renewal()));
                self.waiting = Some(Call { job: job.id.clone(), part: None, since: now, is_left: false, is_on_his_word: false, is_closed: false });
                Ok(())
            }
            Next::Part(number) => {
                // another part or job may have him at a page
                self.make_way(crew.jobs())?;
                let job = find(crew.jobs(), &job.id).cloned().unwrap_or(job);
                let id = job.id.clone();
                let end = do_part(crew, job, number).await;
                // he is asked for another one and called for this one only after that, but what it waits for stands in its chat at once
                if self.waiting.is_some()
                    && let Some(job) = find(crew.jobs(), &id).cloned()
                    && let Some((_, gate)) = job.cards().next()
                {
                    crew.show(&job, Some(&job::on_his_word(&gate.card)));
                }
                end
            }
            Next::Owner(number) => self.call_owner(crew, job, number).await,
            Next::Later => Ok(()),
        };
        let times = self.pause.take().map_or(0, |(times, _)| times);
        match result {
            Ok(()) | Err(Broken::PutOff) => Ok(()),
            Err(Broken::Off | Broken::NotNow) => {
                let pause = (FIRST_PAUSE << times.min(10)).min(LONGEST_PAUSE);
                self.pause = Some((times + 1, crew.now().saturating_add(pause.seconds())));
                Ok(())
            }
            Err(Broken::Store(error)) => Err(error),
        }
    }

    /// Only the owner can go on. Something that may have worked is looked for once more before he is bothered with it.
    async fn call_owner(&mut self, crew: &mut impl Crew, mut job: Job, number: usize) -> Result<(), Broken> {
        let Some(gate) = job.gate(number).cloned() else { return Ok(()) };
        let steps: Vec<_> = job.traces(number).iter().map(|entry| (entry.step.kind.clone(), entry.step.is_final, entry.state, entry.was_there)).collect();
        info!(part = number, need = ?gate.need, ?steps, "the owner is needed");
        if gate.need == Need::Doubt {
            self.make_way(crew.jobs())?;
            job = find(crew.jobs(), &job.id).cloned().unwrap_or(job);
            if is_done(crew, &job, number).await? {
                save(crew.jobs(), job.proven(number))?;
                return Ok(());
            }
            job = job.called_for(number);
            save(crew.jobs(), job.clone())?;
        }
        // once: if he goes elsewhere by himself after that, he fetches what the page asks for
        let is_to_be_led = gate.need.is_by_hand() && !gate.was_led;
        let is_led = is_to_be_led && crew.lead_to(&gate).await?;
        if is_led {
            job = job.led(number);
            save(crew.jobs(), job.clone())?;
        }
        crew.show(&job, Some(&gate.card));
        self.waiting = Some(Call { job: job.id.clone(), part: Some(number), since: crew.now(), is_left: false, is_on_his_word: false, is_closed: is_to_be_led && !is_led });
        Ok(())
    }

    /// The job the owner was called for, and what he sees of it.
    pub fn open_call<'a>(&self, jobs: &'a dyn Keep) -> Option<(&'a Job, Inquiry)> {
        let call = self.waiting.as_ref()?;
        let job = find(jobs, &call.job)?;
        let card = match call.part {
            Some(number) => job.gate(number)?.card.clone(),
            None => job.renewal(),
        };
        Some((job, card))
    }

    /// Whether he answered the card that is open, and not one before it with the same question.
    pub fn belongs_to_open(&self, jobs: &dyn Keep, about: &str) -> bool {
        let Some((job, card)) = self.open_call(jobs) else { return false };
        match self.waiting.as_ref().and_then(|call| job.gate(call.part?)) {
            Some(gate) => gate.is_asked_in(about),
            None => about == card.id(),
        }
    }

    /// Something has changed that may have been in the way.
    pub fn wake(&mut self) {
        self.pause = None;
        // the phone may be open now
        self.waiting = self.waiting.take().map(|call| Call { is_left: call.is_left || call.is_closed, ..call });
    }

    /// The phone is about to be used for something else that he wants. That is on the disk before it happens, so that he is brought back to his
    /// page even if this Mac stops in the middle of it.
    pub fn make_way(&mut self, jobs: &mut dyn Keep) -> Result<(), StoreError> {
        self.waiting = self.waiting.take().map(|call| Call { is_left: true, ..call });
        jobs.change(&mut |all, _| Some(all.iter().map(Job::left).collect()).filter(|left: &Vec<Job>| left != all))
    }

    /// The owner has just got something else that he wanted, and looks at it.
    pub fn step_aside(&mut self, now: DateTime) {
        self.pause = Some((0, now.saturating_add(GLANCE.seconds())));
    }

    pub fn answer_in_words(&mut self, jobs: &mut dyn Keep, about: &str, words: &str, reply: Option<Reply>, now: DateTime) -> Result<(), StoreError> {
        let Some(call) = self.waiting.clone().filter(|_| self.belongs_to_open(jobs, about)) else { return Ok(()) };
        let is_answered = match call.part {
            Some(part) => reply_to_part(jobs, &call.job, part, words, reply, now)?,
            None => still_wanted(jobs, &call.job, words, now)?,
        };
        if is_answered {
            self.waiting = None;
            self.wake();
        }
        Ok(())
    }

    /// The owner pressed yes or no on what he was asked.
    pub fn answer(&mut self, jobs: &mut dyn Keep, is_yes: bool, now: DateTime) -> Result<(), StoreError> {
        let Some(call) = self.waiting.take() else { return Ok(()) };
        self.wake();
        let Some(job) = find(jobs, &call.job).cloned() else { return Ok(()) };
        match (call.part, is_yes) {
            (Some(number), true) => save(jobs, job.answered(number, true).renewed(now)),
            (Some(number), false) => save(jobs, job.answered(number, false)),
            (None, true) => save(jobs, job.renewed(now)),
            (None, false) => end(jobs, &call.job, LEFT.now(), false),
        }
    }

    /// Where he is called to do something himself, while that call is open.
    pub fn open_gate<'a>(&self, jobs: &'a dyn Keep) -> Option<&'a Gate> {
        let call = self.waiting.as_ref()?;
        find(jobs, &call.job)?.gate(call.part?).filter(|gate| gate.need.is_by_hand())
    }

    /// Whether what he says is a yes or a no to what he was called for or asked, as far as the words alone tell.
    fn answered(&self, jobs: &dyn Keep, said: &str) -> Option<bool> {
        let call = self.waiting.as_ref()?;
        match call.part {
            Some(number) => find(jobs, &call.job)?.gate(number)?.need.answer(said),
            // whether he still wants the job at all
            None => Need::Hand.answer(said).or(Need::Answer.answer(said)),
        }
    }

    /// Whether he is at a page now from which nothing that was planned may take him: as long as somebody looks whether he is done. A page that
    /// could not be opened he is not at.
    pub fn is_undisturbed(&self, jobs: &dyn Keep, now: DateTime) -> bool {
        self.open_gate(jobs).is_some() && self.waiting.as_ref().is_some_and(|call| !call.is_left && !call.is_closed && !call.is_on_his_word && now < call.since.saturating_add(WATCH.minutes()))
    }

    /// Whether he says that what stands still is to go on, however long ago that was, or says a request that broke off once more: then its words.
    /// Not while he was called for something, because it is about that. `is_meant`: whether the same words are about this job where he says them now.
    pub fn take_up(&mut self, jobs: &mut dyn Keep, said: &str, is_meant: impl Fn(&Job) -> bool, now: DateTime) -> Result<Option<String>, StoreError> {
        // whether he still wants it at all he may answer with the request itself
        if self.waiting.as_ref().is_some_and(|call| call.part.is_some()) {
            return Ok(None);
        }
        // done a second time it would be there twice, whether he says its words or "devam et"
        let has_double = |job: &&Job| job.broke.is_some() && same(jobs, &job.words).any(|other| other.broke.is_none());
        let is_same = |job: &&Job| job.broke.is_some() && job.was_asked(said) && is_meant(job);
        let job = jobs.all().iter().rfind(|job| !job.parts.is_empty() && !job.is_planned && (job::goes_on(said) || is_same(job)) && !has_double(job)).map(|job| job.renewed(now));
        let Some(job) = job else { return Ok(None) };
        self.waiting = None;
        self.wake();
        let words = job.words.clone();
        save(jobs, job).map(|()| Some(words))
    }

    /// He wants something else now, perhaps the same in other words. What broke off neither goes on by itself nor asks any more.
    pub fn give_way(&mut self, jobs: &mut dyn Keep, now: DateTime) -> Result<(), StoreError> {
        let after: Vec<Job> = jobs.all().iter().filter(|job| !job.is_forgotten(now)).map(|job| job.gives_way(now)).collect();
        self.waiting.take_if(|call| after.iter().any(|job| job.id == call.job && job.is_quiet()));
        if after == jobs.all() { Ok(()) } else { jobs.replace(after) }
    }

    /// If what the owner says is only about a job, this is what he hears: it goes on, it stops, or it is on its way already.
    /// Only the service on the Mac asks this.
    pub fn hear(&mut self, jobs: &mut dyn Keep, said: &str, now: DateTime) -> Result<Option<&'static str>, StoreError> {
        if let Some(is_yes) = self.answered(jobs, said) {
            self.answer(jobs, is_yes, now)?;
            return Ok(Some(both("Tamam.", "OK.").now()));
        }
        // done a second time it would be there twice; what broke off long ago goes on only by `take_up`
        if same(jobs, said).any(|job| job.broke.is_none() || !job.is_old(now)) {
            self.wake();
            return Ok(Some(ALREADY.now()));
        }
        // a question of a job is open, and that is no answer to it
        if (job::goes_on(said) || same(jobs, said).next().is_some()) && self.waiting.as_ref().is_some_and(|call| call.part.is_some()) {
            return Ok(Some(both("Önce sorduğum soruya cevap ver: evet ya da hayır.", "First answer what I asked you: yes or no.").now()));
        }
        let last = jobs.all().iter().rfind(|job| !job.parts.is_empty()).map(|job| job.id.clone());
        match last.filter(|_| Need::Hand.answer(said) == Some(false)) {
            Some(id) => self.stop(jobs, &id).map(|()| Some(both("Durdurdum.", "Stopped.").now())),
            None => Ok(None),
        }
    }

    /// He does not want this any more. What was done stays done.
    pub fn stop(&mut self, jobs: &mut dyn Keep, id: &str) -> Result<(), StoreError> {
        self.waiting.take_if(|call| call.job == id);
        remove(jobs, id)
    }

    /// Whether `watch` has something to look for.
    pub fn is_watching(&self, now: DateTime) -> bool {
        self.waiting.as_ref().is_some_and(|call| call.part.is_some() && (!call.is_on_his_word || now < call.since.saturating_add(WATCH.minutes())))
    }

    /// Notices by itself when the owner has done what only he can do: the page has changed and holds still, and whoever looks at it says so. The
    /// verdict comes later and counts only if the page is still the one that was looked at.
    pub async fn watch(&mut self, crew: &mut impl Crew) -> Result<(), StoreError> {
        let now = crew.now();
        let Some(call) = self.waiting.clone().filter(|call| !call.is_on_his_word) else { return Ok(()) };
        let Some((number, job)) = call.part.zip(find(crew.jobs(), &call.job).cloned()) else { return Ok(()) };
        let Some(gate) = job.gate(number).filter(|gate| gate.need.is_by_hand()) else {
            self.waiting = Some(Call { is_on_his_word: true, ..call });
            return Ok(());
        };
        if now >= call.since.saturating_add(WATCH.minutes()) {
            let job = job.on_his_word(number);
            crew.show(&job, job.gate(number).map(|gate| &gate.card));
            self.waiting = Some(Call { is_on_his_word: true, ..call });
            return save(crew.jobs(), job);
        }
        let screen = crew.look().await.filter(|screen| job.may_be_past(number, screen));
        // he may have said no while the screen was read, and that comes before whatever anybody else has seen
        if crew.has_word() {
            return Ok(());
        }
        if let Some((asked, verdict)) = self.watch.asked.take().map(|asked| (asked, crew.verdict())) {
            let Some(verdict) = verdict else {
                self.watch.asked = Some(asked);
                return Ok(());
            };
            // to the last number: "3/3" may have become "1/3"
            let is_there = screen.as_ref().is_some_and(|screen| asked.bundle_id == screen.bundle_id && lines(&asked) == lines(screen));
            // with a clock on it the page is never the same again, so there he has to be done on it twice
            let is_alike = screen.as_ref().is_some_and(|screen| reads_the_same_but_for_numbers(&asked, screen));
            let was_done = self.watch.last.as_ref().is_some_and(|(last, verdict)| *verdict == Verdict::Done && reads_the_same_but_for_numbers(last, &asked));
            if verdict == Verdict::Done && (is_there || is_alike && was_done) {
                return self.answer(crew.jobs(), true, now);
            }
            // what was seen of a page that is gone says nothing about this one
            let pause = self.watch.pause.map_or(FIRST_LOOK_AGAIN, |(pause, _)| (pause * 2).min(LAST_LOOK_AGAIN));
            self.watch.pause = Some((pause, now.saturating_add(pause.seconds())));
            self.watch.last = (verdict != Verdict::Done || is_alike).then_some((asked, verdict));
        }
        let Some(screen) = screen else {
            self.watch.still = None;
            return Ok(());
        };
        match &self.watch.still {
            Some((last, since)) if reads_much_the_same(last, &screen) => {
                if *since <= now.saturating_sub(STILL.seconds()) && self.watch.is_worth_a_look(&screen, now) {
                    if !self.watch.last.as_ref().is_some_and(|(last, _)| reads_the_same_but_for_numbers(last, &screen)) {
                        self.watch.pause = None;
                    }
                    crew.ask_whether_done(&job, gate, &screen);
                    (self.watch.asked, self.watch.looks) = (Some(screen), self.watch.looks + 1);
                }
            }
            _ => self.watch.still = Some((screen, now)),
        }
        Ok(())
    }
}

impl Watch {
    /// The same page is looked at again only if nobody could tell or its numbers have changed, and then after a pause.
    fn is_worth_a_look(&self, screen: &Screen, now: DateTime) -> bool {
        let is_rested = self.pause.is_none_or(|(_, until)| now >= until);
        match &self.last {
            Some((last, verdict)) if reads_the_same_but_for_numbers(last, screen) => is_rested && (*verdict != Verdict::Busy || lines(last) != lines(screen)),
            _ => is_rested || self.looks < MANY_LOOKS,
        }
    }
}

/// Whether this takes no word of his. Before he is asked whether something is to be done again it is looked for once more.
fn needs_nobody(job: &Job, next: Next, now: DateTime) -> bool {
    !job.is_old(now)
        && match next {
            Next::Part(_) => true,
            Next::Owner(number) => job.gate(number).is_some_and(|gate| gate.need == Need::Doubt && !gate.was_called),
            Next::Later | Next::Over => false,
        }
}

/// Whether what a part did can be seen. What could be read before it was done shows nothing.
async fn is_done(crew: &mut impl Crew, job: &Job, number: usize) -> Result<bool, Broken> {
    let (there, gone) = job.proof(number);
    if (there.is_empty() && gone.is_empty()) || !job.can_be_shown(number) { Ok(false) } else { is_seen(crew, job, number).await }
}

async fn is_seen(crew: &mut impl Crew, job: &Job, number: usize) -> Result<bool, Broken> {
    unless_stopped(crew, job)?;
    crew.check(job, number).await
}

/// One try at a part. If it breaks off, what was written down until then decides how it goes on.
async fn do_part(crew: &mut impl Crew, job: Job, number: usize) -> Result<(), Broken> {
    let result = try_part(crew, job.clone(), number).await;
    let now = find(crew.jobs(), &job.id).cloned().unwrap_or(job);
    let (job, end) = match result {
        Ok(job) => (job, Ok(())),
        Err(Broken::Off) => (now.broken_off(number), Err(Broken::Off)),
        Err(broken @ (Broken::NotNow | Broken::PutOff)) => (now.put_off(number), Err(broken)),
        Err(broken) => return Err(broken),
    };
    save(crew.jobs(), job)?;
    end
}

/// His stop may have come in while this job was at something, and nobody has looked at it yet. It comes before anything more is asked or done for the job.
fn unless_stopped(crew: &impl Crew, job: &Job) -> Result<(), Broken> {
    if crew.has_stopped(&job.id) { Err(Broken::PutOff) } else { Ok(()) }
}

async fn try_part(crew: &mut impl Crew, mut job: Job, number: usize) -> Result<Job, Broken> {
    // our own app does a thing once, however often it is told
    let orders: Vec<(String, Order)> = job.open(number).into_iter().filter_map(|entry| Some((entry.key.clone(), entry.step.order.clone()?))).collect();
    if !orders.is_empty() && !crew.is_heard() {
        return Err(Broken::NotNow);
    }
    for (key, order) in orders {
        unless_stopped(crew, &job)?;
        job = match crew.repeat(&key, &order).await {
            Some(Ok(_)) => job.settled(&key, ledger::State::Confirmed),
            Some(Err(_)) => job.settled(&key, ledger::State::Absent),
            None => return Err(Broken::Off),
        };
        save(crew.jobs(), job.clone())?;
    }
    if !job.traces(number).is_empty() {
        // a note that was only overlooked would be there twice, so before it is written anew it is looked for once more
        if is_done(crew, &job, number).await? || (job.open(number).is_empty() && is_done(crew, &job, number).await?) {
            return Ok(match job.missing(number) {
                Some(name) if !job.open(number).is_empty() => job.half_done(number, name),
                Some(_) => return again(crew, job, number).await,
                None => job.proven(number),
            });
        }
        if !job.open(number).is_empty() {
            return Ok(job.doubted(number, crew.now()));
        }
    }
    again(crew, job, number).await
}

/// Has it done, from its beginning. What stands in the ledger is not done again.
async fn again(crew: &mut impl Crew, job: Job, number: usize) -> Result<Job, Broken> {
    unless_stopped(crew, &job)?;
    let job = job.begun(number);
    save(crew.jobs(), job.clone())?;
    crew.show(&job, None);
    let outcome = crew.act(&job, number).await?;
    // with what was found out and written down meanwhile
    let job = find(crew.jobs(), &job.id).cloned().unwrap_or(job);
    match outcome {
        Outcome::Done(said) | Outcome::Answer(said) => conclude(crew, job, number, Ok(said)).await,
        Outcome::Failed(why) => conclude(crew, job, number, Err(why)).await,
        Outcome::Parts(_) => conclude(crew, job, number, Err(say!("adımlar tutmadı", "the steps didn't fit together"))).await,
        Outcome::Needs(gate) => Ok(job.parked(number, gate)),
        Outcome::Stopped => Err(Broken::PutOff),
    }
}

/// What a try has come to. That a model says "done" proves nothing, and that it gives up does not mean that nothing
/// happened.
async fn conclude(crew: &mut impl Crew, job: Job, number: usize, end: Result<String, String>) -> Result<Job, Broken> {
    let job = end.as_ref().map_or_else(|_| job.clone(), |said| job.told(number, said));
    save(crew.jobs(), job.clone())?;
    let (there, gone) = job.proof(number);
    let open = job.open(number);
    let missing = job.missing(number).map(str::to_owned);
    if end.is_ok() && missing.is_none() {
        // it was seen before or our own app says so, or there is nothing to look for and the phone took every press
        let is_receipt = open.is_empty() && job.traces(number).iter().any(|entry| entry.step.is_final && entry.state == ledger::State::Confirmed);
        let is_plain = there.is_empty() && gone.is_empty() && open.iter().all(|entry| entry.state == ledger::State::Pressed);
        if is_receipt || is_plain {
            return Ok(job.proven(number));
        }
    }
    // whether our own app did something it tells itself as soon as it is back
    if open.iter().any(|entry| entry.step.order.is_some()) {
        return Err(Broken::Off);
    }
    let may_have_worked = !open.is_empty() || (end.is_ok() && job.has_acted(number));
    // an app may be installed already: whoever finds it so and says so has only pressed his way there
    let is_so_already = end.is_ok() && job.has_only_pressed(number);
    let was_seen = (may_have_worked || (end.is_ok() && missing.is_none())) && if is_so_already { is_seen(crew, &job, number).await? } else { is_done(crew, &job, number).await? };
    Ok(match (end, missing) {
        (_, Some(name)) if was_seen => job.half_done(number, &name),
        (_, None) if was_seen => job.proven(number),
        _ if may_have_worked => job.doubted(number, crew.now()),
        (Err(why), _) => job.failed(number, &why),
        (Ok(_), Some(name)) => job.failed(number, &say!("{name} bulunamadı", "{name} couldn't be found")),
        (Ok(_), None) => job.failed(number, &say!("sonucu telefonda göremedim", "I couldn't see the result on the phone")),
    })
}

#[cfg(test)]
mod receipt_tests {
    use super::*;
    use crate::companion::FromApp;
    use crate::store::Passing;

    struct Receipts {
        disk: Passing,
        asked: Vec<String>,
    }
    impl Crew for Receipts {
        fn jobs(&mut self) -> &mut dyn Keep { &mut self.disk }
        fn now(&self) -> DateTime { DateTime::default() }
        fn app(&self) -> String { unreachable!() }
        fn is_heard(&self) -> bool { true }
        async fn act(&mut self, _: &Job, _: usize) -> Result<Outcome, Broken> { panic!("a new order was attempted") }
        async fn check(&mut self, _: &Job, _: usize) -> Result<bool, Broken> { panic!("no other proof was requested") }
        async fn repeat(&mut self, key: &str, _: &Order) -> Option<Result<String, String>> {
            self.asked.push(key.into());
            let line = serde_json::json!({"type":"did", "id":key, "is_done":false, "text":"fixture", "prior_unknown":true});
            let FromApp::Did { receipt, .. } = serde_json::from_value(line).expect("a receipt") else { panic!("not a receipt") };
            receipt.answer(true)
        }
        fn has_word(&self) -> bool { unreachable!() }
        fn has_stopped(&self, _: &str) -> bool { false }
        async fn lead_to(&mut self, _: &Gate) -> Result<bool, Broken> { unreachable!() }
        async fn look(&mut self) -> Option<Screen> { unreachable!() }
        fn ask_whether_done(&mut self, _: &Job, _: &Gate, _: &Screen) { unreachable!() }
        fn verdict(&mut self) -> Option<Verdict> { unreachable!() }
        fn show(&mut self, _: &Job, _: Option<&Inquiry>) {}
        fn conclude(&mut self, _: &Job, _: &str, _: bool) { unreachable!() }
    }

    #[tokio::test]
    async fn an_unreadable_receipt_on_recovery_leaves_the_original_entry_open() {
        let mut crew = Receipts { disk: Passing::default(), asked: Vec::new() };
        let mut book = Book::new(&mut crew.disk, "fixture", "fixture", Some(1));
        let now = DateTime::default();
        let order = Order::Timer { seconds: 1 };
        let key = book.intend_order(&order, now).expect("kept").expect("intended").0;
        let before = find(&crew.disk, "fixture").expect("present").clone();
        assert_eq!(before.open(1).len(), 1);
        assert!(matches!(try_part(&mut crew, before.clone(), 1).await, Err(Broken::Off)));
        assert_eq!(crew.asked, [key]);
        assert_eq!(find(&crew.disk, "fixture"), Some(&before));
    }
}

#[cfg(test)]
pub(crate) mod several_tests {
    use super::*;
    use crate::companion::{JobLine, ToApp};
    use crate::store::Passing;

    /// Does every part at once, and remembers what was done and shown. Nothing of it can be seen afterwards.
    #[derive(Default)]
    struct Quick {
        disk: Passing,
        seen: Vec<String>,
        looks: usize,
        now: DateTime,
        is_stopped: bool,
        /// The next part comes to this.
        comes_to: Option<Gate>,
    }

    /// A job that has sent something, and nobody could see it there. Comes back with what its question is known by.
    pub(crate) fn in_doubt(jobs: &mut dyn Keep, id: &str, now: DateTime) -> String {
        let parts = job::read(&["part 1 \"Ali'ye geliyorum yaz\" in \"WhatsApp\" sends proof \"Geliyorum\"".to_owned()], &|_| true).expect("a part");
        save(jobs, Job::new(id, "Ali'ye geliyorum yaz", false, parts, now)).expect("kept");
        let screen = Screen { app: "WhatsApp".into(), ..Screen::default() };
        Book::new(jobs, id, "Ali'ye geliyorum yaz", Some(1)).intend(Risk::Send, &screen, "Ali", "Geliyorum", now).expect("kept").expect("allowed");
        let job = find(jobs, id).expect("it is there").doubted(1, now);
        let about = job.gate(1).expect("a doubt").card.id();
        save(jobs, job).expect("kept");
        about
    }

    impl Crew for Quick {
        fn jobs(&mut self) -> &mut dyn Keep { &mut self.disk }
        fn now(&self) -> DateTime { self.now }
        fn app(&self) -> String { String::new() }
        fn is_heard(&self) -> bool { true }
        async fn act(&mut self, job: &Job, _: usize) -> Result<Outcome, Broken> {
            if let Some(gate) = self.comes_to.take() {
                return Ok(Outcome::Needs(gate));
            }
            self.seen.push(format!("{} is done", job.id));
            Ok(Outcome::Done("Oldu.".into()))
        }
        async fn check(&mut self, _: &Job, _: usize) -> Result<bool, Broken> {
            self.looks += 1;
            Ok(false)
        }
        /// He stops the job while our app is asked.
        async fn repeat(&mut self, _: &str, order: &Order) -> Option<Result<String, String>> {
            self.seen.push(format!("{} once more", order.title()));
            self.is_stopped = true;
            Some(Err("Olmadı.".into()))
        }
        fn has_word(&self) -> bool { self.is_stopped }
        fn has_stopped(&self, _: &str) -> bool { self.is_stopped }
        async fn lead_to(&mut self, _: &Gate) -> Result<bool, Broken> { Ok(false) }
        async fn look(&mut self) -> Option<Screen> { None }
        fn ask_whether_done(&mut self, _: &Job, _: &Gate, _: &Screen) {}
        fn verdict(&mut self) -> Option<Verdict> { None }
        fn show(&mut self, job: &Job, card: Option<&Inquiry>) {
            if card.is_some() {
                self.seen.push(format!("{} asks", job.id));
            }
        }
        fn conclude(&mut self, job: &Job, _: &str, _: bool) { self.seen.push(format!("{} is over", job.id)) }
    }

    /// Each of them stands before him in a chat of its own, and he answers the one that he was asked before the other. The runner has called him for one at a time only.
    #[tokio::test]
    async fn he_may_answer_any_of_the_jobs_that_wait_for_him() {
        let (mut crew, mut runner, now) = (Quick::default(), Runner::default(), DateTime::default());
        let card = |id: &str| Inquiry { question: "Göndereyim mi?".into(), place: id.into(), content: "Geliyorum".into(), yes: "Gönder".into(), vault: None };
        for id in ["one", "two"] {
            save(&mut crew.disk, Job::of_one(id, id, false, Gate::answer(card(id), now), &[], now)).expect("kept");
            runner.turns_to(id);
            runner.go_on(&mut crew).await.expect("kept");
        }
        assert_eq!(crew.seen, ["one asks", "two asks"]);
        assert!(!runner.has_work(&crew.disk, "", true, now));
        assert!(!runner.belongs_to_open(&crew.disk, &card("one").id()) && answer(&mut crew.disk, "one", &card("one").id(), true, now).expect("kept"));
        runner.turns_to("one");
        while runner.has_work(&crew.disk, "", true, now) {
            runner.go_on(&mut crew).await.expect("kept");
        }
        // and the other one is still there, and asks once more now that the first is over
        assert_eq!(crew.seen[2..], ["one is done", "one is over", "two asks"]);
        assert!(runner.belongs_to_open(&crew.disk, &card("two").id()));
    }

    fn in_parts(id: &str, lines: &[&str], now: DateTime) -> Job {
        let lines: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
        Job::new(id, id, false, job::read(&lines, &|_| true).expect("parts"), now)
    }

    /// Our app says that it has not done what it was told before the line broke, and would be told the next thing, and whoever thinks would begin the part anew. By then he has stopped it.
    #[tokio::test]
    async fn his_stop_comes_before_anything_more_of_that_job() {
        let (mut crew, mut runner, now) = (Quick::default(), Runner::default(), DateTime::default());
        save(&mut crew.disk, in_parts("list", &["part 1 \"sütü ve ekmeği ekle\" in \"Anımsatıcılar\""], now)).expect("kept");
        for text in ["süt", "ekmek"] {
            let order = Order::Remind { text: text.into(), at: None, days: Vec::new() };
            Book::new(&mut crew.disk, "list", "list", Some(1)).intend_order(&order, now).expect("kept").expect("allowed");
        }
        runner.go_on(&mut crew).await.expect("kept");
        assert_eq!(crew.seen, ["süt anımsatıcısı once more"]);
        let states = find(&crew.disk, "list").expect("nobody has read the stop yet").ledger.iter().map(|entry| entry.state).collect::<Vec<_>>();
        assert_eq!(states, [ledger::State::Absent, ledger::State::Intended], "the receipt is written down");
        // it lies there already when a part begins
        runner.go_on(&mut crew).await.expect("kept");
        assert_eq!(crew.seen.len(), 1);
        // nor does anybody look once more for what may have been done
        let mut crew = Quick { is_stopped: true, now: now.saturating_add(11.seconds()), ..Quick::default() };
        in_doubt(&mut crew.disk, "one", now);
        runner.go_on(&mut crew).await.expect("kept");
        assert!(crew.looks == 0 && crew.seen.is_empty());
    }

    /// An app that has not heard it asks again, and nothing with that number may be begun then.
    #[tokio::test]
    async fn a_job_that_he_has_declined_leaves_its_end() {
        for answers in [
            |runner: &mut Runner, crew: &mut Quick, _: &str| runner.answer(&mut crew.disk, false, crew.now).map(|()| true),
            |_: &mut Runner, crew: &mut Quick, about: &str| answer(&mut crew.disk, "old", about, false, crew.now),
            |_: &mut Runner, crew: &mut Quick, about: &str| answer_in_words(&mut crew.disk, "old", about, "hayır", None, crew.now),
        ] {
            let (mut crew, mut runner, long_ago) = (Quick::default(), Runner::default(), DateTime::default());
            crew.now = long_ago.saturating_add(13.hours());
            save(&mut crew.disk, in_parts("old", &["part 1 \"notu oku\" in \"Notlar\""], long_ago)).expect("kept");
            runner.go_on(&mut crew).await.expect("kept");
            assert_eq!(crew.seen, ["old asks"]);
            let about = find(&crew.disk, "old").expect("it waits").renewal().id();
            assert!(answers(&mut runner, &mut crew, &about).expect("kept"));
            let end = find(&crew.disk, "old").and_then(|job| job.end.clone()).map(|end| (end.text, end.has_worked));
            assert_eq!(end, Some(("Peki, bıraktım.".into(), false)));
            assert!(!Runner::default().has_work(&crew.disk, "", true, crew.now));
        }
    }

    /// He can answer it anywhere and at any time, perhaps tomorrow. At a page it is otherwise: that is lost as soon as somebody else has the screen.
    #[tokio::test]
    async fn a_question_of_one_job_holds_up_no_other() {
        let now = DateTime::default();
        let card = Inquiry { question: "Göndereyim mi?".into(), place: "Ali".into(), content: "Geliyorum".into(), yes: "Gönder".into(), vault: None };
        let page = Gate::by_hand(Need::Payment, "Öde", "Safari", "com.apple.mobilesafari", &Screen::default(), now);
        for (gate, seen) in [(Gate::answer(card.clone(), now), &["waits asks", "work is done", "work is done", "work is over", "waits asks"][..]), (page, &["waits asks"])] {
            let (mut crew, mut runner) = (Quick::default(), Runner::default());
            save(&mut crew.disk, in_parts("work", &["part 1 \"notu oku\" in \"Notlar\"", "part 2 \"saati oku\" in \"Saat\" after 1"], now)).expect("kept");
            save(&mut crew.disk, Job::of_one("waits", "waits", false, gate, &[], now)).expect("kept");
            runner.turns_to("waits");
            for _ in 0..20 {
                runner.go_on(&mut crew).await.expect("kept");
                let is_open = runner.open_call(&crew.disk).is_some_and(|(job, _)| job.id == "waits");
                assert!(is_open || crew.seen.last().is_some_and(|last| last == "work is over"), "{:?}", crew.seen);
            }
            assert_eq!(crew.seen, seen);
        }
        // what may have been done is looked for once more, and only then he is asked about that as well. Neither of the two is asked again and again
        let (mut crew, mut runner) = (Quick { now: now.saturating_add(11.seconds()), ..Quick::default() }, Runner::default());
        in_doubt(&mut crew.disk, "sends", now);
        save(&mut crew.disk, Job::of_one("waits", "waits", false, Gate::answer(card, now), &[], now)).expect("kept");
        runner.turns_to("waits");
        for _ in 0..20 {
            runner.go_on(&mut crew).await.expect("kept");
        }
        assert_eq!((crew.looks, &crew.seen[..]), (1, &["waits asks".to_owned(), "sends asks".into(), "waits asks".into()][..]));
    }

    /// He is asked for one of them, and another one comes to a page on which only he can go on. Its chat says so at once: without that it would seem to go on there for ever.
    #[tokio::test]
    async fn what_another_job_comes_to_while_he_is_asked_he_sees_as_well() {
        let now = DateTime::default();
        let card = Inquiry { question: "Göndereyim mi?".into(), place: "Ali".into(), content: "Geliyorum".into(), yes: "Gönder".into(), vault: None };
        let page = Gate::by_hand(Need::Login, "Giriş yap", "Safari", "com.apple.mobilesafari", &Screen::default(), now);
        let (mut crew, mut runner) = (Quick { comes_to: Some(page), ..Quick::default() }, Runner::default());
        save(&mut crew.disk, in_parts("work", &["part 1 \"notu oku\" in \"Notlar\""], now)).expect("kept");
        save(&mut crew.disk, Job::of_one("waits", "waits", false, Gate::answer(card.clone(), now), &[], now)).expect("kept");
        runner.turns_to("waits");
        for _ in 0..20 {
            runner.go_on(&mut crew).await.expect("kept");
        }
        assert_eq!(crew.seen, ["waits asks", "work asks"], "each of them once");
        assert!(runner.belongs_to_open(&crew.disk, &card.id()), "the first one is still open");
        // he is done there, and says so on that card
        let about = find(&crew.disk, "work").and_then(|job| job.cards().next().map(|(_, gate)| gate.card.id())).expect("a card");
        assert!(answer(&mut crew.disk, "work", &about, true, now).expect("kept"));
        runner.turns_to("work");
        for _ in 0..20 {
            runner.go_on(&mut crew).await.expect("kept");
        }
        assert_eq!(crew.seen[2..], ["work is done", "work is over", "waits asks"]);
    }

    /// The message may have arrived and the page only been slow. A yes before the second look would send it twice.
    #[tokio::test]
    async fn whether_to_do_it_again_he_is_asked_only_after_the_second_look() {
        let (mut crew, mut runner) = (Quick::default(), Runner::default());
        let about = in_doubt(&mut crew.disk, "one", crew.now);
        // after the app of the phone was ended in between it asks for no more than whether to go on
        let asks = |crew: &Quick| match &crate::here::waiting(crew.disk.all().iter(), crew.now)[..] {
            [ToApp::Job { job: Some(JobLine { need: Some(card), .. }) }] => card.id() == about,
            other => panic!("one card: {other:?}"),
        };
        assert!(find(&crew.disk, "one").is_some_and(|job| job.cards().next().is_none()) && !asks(&crew));
        assert!(!answer(&mut crew.disk, "one", &about, true, crew.now).expect("kept"));
        crew.now = crew.now.saturating_add(11.seconds());
        runner.go_on(&mut crew).await.expect("kept");
        assert!(crew.seen == ["one asks"] && asks(&crew));
        assert!(answer(&mut crew.disk, "one", &about, true, crew.now).expect("kept"));
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;
    use crate::store::Passing;

    fn event(text: &str, hour: i8) -> Order {
        Order::Event { text: text.into(), at: jiff::civil::date(2027, 1, 16).at(hour, 0, 0, 0), end: None, days: Vec::new() }
    }

    /// Takvim shows what is new a moment later, and whoever does not see it writes it once more in other words (the exam of 2026-12-28).
    #[test]
    fn an_appointment_is_not_written_twice_because_it_was_not_seen() {
        let (mut disk, now) = (Passing::default(), DateTime::default());
        let mut book = Book::new(&mut disk, "fixture", "fixture", None);
        let mut tell = |order: &Order, state: ledger::State| {
            let told = book.intend_order(order, now).expect("kept");
            if told.is_ok() {
                book.settle(state).expect("kept");
            }
            told.map(|_| ())
        };
        assert_eq!(tell(&event("Dişçi, Kısa Sokak 5", 14), ledger::State::Confirmed), Ok(()));
        assert!(tell(&event("Dişçi", 14), ledger::State::Confirmed).is_err_and(|why| why.contains("Dişçi, Kısa Sokak 5") && why.contains("once more")));
        // he may have asked for two at that hour: whoever knows that says it again
        assert_eq!(tell(&event("Dişçi", 14), ledger::State::Confirmed), Ok(()));
        assert_eq!(tell(&event("Berber", 16), ledger::State::Absent), Ok(()));
        assert_eq!(tell(&event("Berber", 16), ledger::State::Confirmed), Ok(()), "the first one did not happen");
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;
    use crate::store::Passing;

    #[derive(Default)]
    struct Counted {
        disk: Passing,
        writes: usize,
    }

    impl Keep for Counted {
        fn all(&self) -> &[Job] { self.disk.all() }
        fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
            self.disk.replace(jobs)?;
            self.writes += 1;
            Ok(())
        }
    }

    fn ongoing(id: &str) -> Job {
        Job::broken(id, "fixture request", "Freefall", "", (Vec::new(), Vec::new()), Vec::new(), DateTime::default())
    }

    #[test]
    fn record_identity_and_missing_updates_are_noops() {
        let mut jobs = Counted::default();
        let first = ongoing("first");
        let other = ongoing("other");
        save(&mut jobs, first.clone()).expect("saved first");
        save(&mut jobs, other.clone()).expect("saved other");
        save(&mut jobs, first.clone()).expect("same record");
        remove(&mut jobs, "missing").expect("missing record");
        end(&mut jobs, "missing", "fixture", false).expect("missing record");
        assert_eq!(jobs.writes, 2);
        assert_eq!(jobs.all(), &[first.clone(), other.clone()]);

        end(&mut jobs, "first", "fixture result", false).expect("ended first");
        let ended = first.ended("fixture result", false);
        assert_eq!(jobs.writes, 3);
        assert_eq!(jobs.all(), &[ended, other.clone()]);
        let outcome = find(&jobs, "first").and_then(|job| job.end.as_ref()).expect("terminal");
        assert_eq!((outcome.text.as_str(), outcome.has_worked), ("fixture result", false));
        end(&mut jobs, "first", "fixture result", false).expect("same result");
        assert_eq!(jobs.writes, 3);

        remove(&mut jobs, "first").expect("removed first");
        assert_eq!(jobs.writes, 4);
        assert_eq!(jobs.all(), &[other]);
    }

    #[test]
    fn twenty_completed_records_and_ongoing_work_are_kept() {
        let mut jobs = Passing::default();
        let ongoing = ongoing("ongoing");
        let ended: Vec<Job> = (0..21).map(|n| {
            Job::new(&format!("completed-{n}"), "fixture request", false, Vec::new(), DateTime::default())
                .ended(&format!("fixture result {n}"), n % 2 == 0)
        }).collect();

        save(&mut jobs, ended[0].clone()).expect("saved oldest");
        save(&mut jobs, ongoing.clone()).expect("saved ongoing");
        for finished in &ended[1..] {
            save(&mut jobs, finished.clone()).expect("saved completed");
        }
        let expected: Vec<Job> = std::iter::once(ongoing).chain(ended.into_iter().skip(1)).collect();
        assert_eq!(jobs.all(), expected.as_slice());
    }
}
