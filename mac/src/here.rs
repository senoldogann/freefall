//! One request done inside the app of the phone, without a Mac (research_notes/2026-12-28-agent-in-the-app.md). The agent, its rules and its
//! questions are those of the service. The hands are the tunnel of the app, which is told a `BridgeOp` in the same words as by a Mac, and
//! what the service keeps besides, such as plans, habits and jobs, is not there.
//!
//! On a Mac the same is done for what he asks for while another request has the screen (`serve::beside`). There the hands are those of the service, and all that it keeps is there, too.

pub mod desk;
pub mod plans;
pub mod speaking;
pub mod turns;

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use tokio::sync::{mpsc, oneshot, watch};
use tracing::warn;

use crate::abilities::{self, Deed, Work};
use crate::agent::{Additions, Agent, AgentError, Errand, Event, OrderReply, Outcome, Proof, Report, Start, Task};
use crate::brain::BrainError;
use crate::bridge::{BridgeDevice, BridgeOp, BridgeReply, BridgeSender, Pump};
use crate::clock;
use crate::companion::{FromApp, JobLine, ToApp};
use crate::consent::{Consent, Judge, TIME_TO_ANSWER};
use crate::core::numbers::Numbers;
use crate::core::action::{self, Action};
use crate::core::atlas::{Atlas, Told};
use crate::core::catalog::Catalog;
use crate::core::fact::{self, Fact};
use crate::core::habit::{self, Habit};
use crate::core::guard::{self, Limits, Mode, Rule};
use crate::core::narrate::Doing;
use crate::core::inquiry::Inquiry;
use crate::core::job::{self, End, Gate, Job, Need};
use crate::core::order::{self, Order};
use crate::core::precedent;
use crate::core::prompt;
use crate::core::provider::Trouble;
use crate::core::screen::Screen;
use crate::core::vault::{self, Entry};
use crate::handover::{self, Reply, Verdict};
use crate::language::{Both, both};
use crate::jobs::{self, Book, Broken, Crew, Lasting, Runner};
use crate::keeper;
use crate::memory::{self, Turn};
use crate::phone::PhoneError;
use crate::ports::Mind;
use crate::serve::question::{OpenQuestion, expired};
use crate::store::{Keep, Layouts, Plans, StoreError};
use crate::watch::Until;
use crate::web::Web;
use turns::{Seat, Turns};

/// What the owner said, as `FromApp::Task` has it.
pub struct Wish<'a> {
    pub id: &'a str,
    pub words: &'a str,
    pub is_called: bool,
    pub by_phrase: bool,
    /// What was read while he spoke.
    pub seen: Option<speaking::Seen>,
    /// What he said shortly before and what he heard, the last at the end: "oraya" and "ona da yaz" are about it.
    pub before: Vec<(String, String)>,
    /// The chat in which he says it. A resting job is answered there by its card alone.
    pub chat: Option<&'a str>,
    /// Whoever thinks heard that himself, and the pages of it (`Minds::heard`).
    pub is_following: bool,
    /// The card of this job, the key, and any words in place of it.
    pub answer: Option<(String, bool, Option<String>)>,
    /// What he has added to it, as it was read. Whoever does not think knows nothing of it, so nothing known answers the request and nothing is learned from it.
    pub attachment: Option<&'a str>,
    /// He said it so long ago, because it stood in the line of the app.
    pub waited: Duration,
}

/// Where it is written down what cannot be undone, and whether that is still there after iOS has ended the app.
pub struct Shelf<'a> {
    pub jobs: &'a mut dyn Keep,
    pub lasting: Lasting,
    pub planning: Planning<'a>,
    /// How the home screen was before it was changed. Only a Mac keeps that, and where nobody does it is not changed.
    pub layouts: Option<&'a mut Layouts>,
    pub habits: &'a [Habit],
    pub facts: &'a [Fact],
    /// How long requests were done another day, and what is known of the pages of his apps. Whoever thinks needs fewer thoughts with them.
    pub ways: &'a [Habit],
    pub atlas: &'a Atlas,
    pub memory: Option<&'a mut dyn Remembering>,
}

/// What is planned on this phone.
#[derive(Default)]
pub struct Planning<'a> {
    /// `None` where nobody keeps any. Then none is taken either.
    pub plans: Option<&'a mut Plans>,
    /// He has just started a plan, and this is what it asks for. The words of the request are those with which he planned it.
    pub task: Option<&'a str>,
}

/// To the app and back. What comes in is about this request only: nobody else hears it.
pub struct Line<'a> {
    pub incoming: &'a mut mpsc::UnboundedReceiver<FromApp>,
    pub outgoing: &'a mpsc::UnboundedSender<ToApp>,
    /// Whose turn it is at the screen, among all requests that are done at once.
    pub turns: &'a Arc<Turns>,
}

/// Who thinks, and who helps. Without a judge the owner is asked about every step that needs a yes, and without the web nothing is looked up.
pub struct Minds<'m, 'j, M> {
    /// A mind for the request and a fresh one for each part of a job: the first is made before anybody says yes, the rest as they are needed.
    pub mind: &'m mut dyn FnMut() -> Option<M>,
    /// One for the whole request: the same judge sees every part.
    pub judge: Option<&'j mut Judge<M>>,
    /// Whoever tells what he means while a job waits for him, begun with `handover::LISTENER`. Without one only words that can mean nothing else count.
    pub listener: Option<&'j mut M>,
    /// One for the whole request.
    pub web: Option<Web>,
    /// What the vault of the app has, by name. He is asked before anything of it is written.
    pub vault: &'m [Entry],
    /// Takes whoever has thought about a request to its end, for the next one. Nobody who did a part of a job: it is not what he talks about.
    pub heard: Option<&'j mut Option<M>>,
}

impl<'m, 'j, M> Minds<'m, 'j, M> {
    /// Nobody judges and nothing is looked up, as in a test or an app without a key.
    pub fn alone(mind: &'m mut dyn FnMut() -> Option<M>) -> Self {
        Self { mind, judge: None, listener: None, web: None, vault: &[], heard: None }
    }
}

/// Between two looks at the clock while a question is open.
const TICK: Duration = Duration::from_secs(1);
/// How long our own app may take to say what came of an order.
const TIME_TO_REPEAT: Duration = Duration::from_secs(8);

const LOCKED: Both = both("Telefon kilitli. Kilidini açıp yeniden söyle.", "The phone is locked. Unlock it and tell me again.");
const LOCKED_JOB: Both = both("Telefonun kilidini açınca devam ederim", "I'll go on when you unlock the phone");
pub const BROKE_OFF: Both = both("Bir aksilik oldu, işin bitip bitmediğini bilmiyorum. Sonucu kontrol edip gerekirse yeniden söyle.", "Something went wrong, and I don't know whether it was finished. Check the result, and tell me again if you need to.");
const ABSENT: Both = both("Bunun için düşünmem gerekiyor. Ayarlar'da Beyin sayfasından anahtarına bak.", "I have to think for this. Check your key in Settings, on the Brain page.");
const ASK_AGAIN: Both = both("Bunu daha önce yapmış olabilirim. Yine de yapayım mı?", "I may have done this already. Should I still do it?");
const ASK_AGAIN_PLACE: Both = both("Yarım kalan iş", "Unfinished");
const ASK_AGAIN_YES: Both = both("Yine de yap", "Do it anyway");
const REPLACED: Both = both("Aynı istek yeniden yapıldı.", "The same request was done again.");
pub const STOPPED: Both = both("Durdurdum.", "I stopped.");

/// What a request can do without a thought, and the habit it came from if any.
pub struct Known {
    pub lines: Vec<String>,
    pub pattern: Option<String>,
}

/// What a request used and what came of it, for whoever keeps habits and facts.
pub struct Finished {
    pub said: String,
    pub report: Report,
    pub pattern: Option<String>,
    pub broken: Option<Habit>,
    /// The request of another day whose way was told.
    pub way: Option<Habit>,
    pub is_heard: bool,
    pub is_called: bool,
    pub when: DateTime,
    /// What he said, what came of it, and what was written or agreed to on the way, for the memory.
    pub turn: Turn,
    /// What he had heard shortly before, all of it: what is about that is another thing the next time.
    pub heard_before: String,
}

/// What the app has to do in its book for what is remembered. Both calls take the lock of the book and read the files
/// again; nothing is written to `taken` and no usage is recounted.
pub trait Remembering {
    /// What is remembered now, for the page of the app, and what was forgotten while it was away.
    fn welcome(&mut self, catalog: &Catalog, today: Date) -> Result<Option<ToApp>, StoreError>;
    /// Does what he said about the memory itself, if it is that at all. The last line ends the request.
    fn command(&mut self, said: &str, catalog: &Catalog, today: Date) -> Result<Option<Vec<ToApp>>, StoreError>;
}

/// The last line, and what the request leaves to learn while nobody waits.
pub struct Carried {
    pub last: ToApp,
    pub finished: Option<Finished>,
}

/// The lines of a request that needs neither a thought nor a yes.
pub fn known(words: &str, mode: Mode, catalog: &Catalog) -> Option<Vec<String>> {
    known_with(&[], words, mode, catalog, None).map(|known| known.lines)
}

/// What the phone knows at once, then what was learned before, then what an app opens by itself.
pub fn known_with(habits: &[Habit], words: &str, mode: Mode, catalog: &Catalog, before: Option<(&str, &str)>) -> Option<Known> {
    if let Some(lines) = abilities::known(words, &[], catalog) {
        if lines.iter().all(|line| is_free(line, mode)) {
            return Some(Known { lines, pattern: None });
        }
        return habit::recall_after(habits, words, &[], before).map(|(pattern, lines)| Known { lines, pattern: Some(pattern) });
    }
    if let Some((pattern, lines)) = habit::recall_after(habits, words, &[], before) {
        return Some(Known { lines, pattern: Some(pattern) });
    }
    let lines = abilities::opening(words, &[], catalog).filter(|_| !abilities::may_be_an_answer(words, before))?;
    lines.iter().all(|line| is_free(line, mode)).then_some(Known { lines, pattern: None })
}

fn is_free(line: &str, mode: Mode) -> bool {
    match action::parse(line) {
        // nothing keeps how the home screen was
        Ok(Action::Deed(Deed { work: Work::Icons(_), .. })) => false,
        Ok(Action::Deed(Deed { risk, .. })) => risk.is_none_or(|(risk, _)| guard::rule(mode, risk) == Rule::Free),
        line => line.is_ok(),
    }
}

/// Does it and returns the one last line for the owner; everything before that goes over the line. A fresh mind is made for the request and for each part of a
/// job (`Minds`); where there is nobody yet, that is `Brain::Nobody`. `clock` has to go on while the phone sleeps, as the timers here do not: an open question ends
/// by it, and it may count from any moment.
pub async fn carry_out<'a, 'm, 'j, M: Mind>(wish: &'a Wish<'a>, mode: Mode, catalog: &'a Catalog, mut minds: Minds<'m, 'j, M>, shelf: Shelf<'a>, line: Line<'a>, clock: &'a dyn Fn() -> Duration) -> Carried {
    let (Shelf { jobs, lasting, planning: Planning { plans, task }, layouts, habits, facts, ways, atlas, mut memory }, Line { incoming, outgoing, turns }) = (shelf, line);
    let request = task.unwrap_or(wish.words);
    let begun = (clock::now(), clock());
    // whoever is at it hears what he says about it
    if !jobs.takes_up(wish.id) {
        return Carried { last: ToApp::Failed { text: jobs::ALREADY.into() }, finished: None };
    }
    // the app asks again for what it has not heard the end of. An answer is for a job that rests
    if let Some(job) = jobs::find(jobs, wish.id).filter(|job| wish.answer.is_none() || job.end.is_some()) {
        return Carried { last: left_over(job), finished: None };
    }
    let before = wish.before.iter().filter(|_| task.is_none()).map(|(words, answer)| (words.as_str(), answer.as_str())).collect::<Vec<_>>();
    let (earlier, before) = (prompt::before(&before), before.last().copied());
    let is_known = known_with(habits, request, mode, catalog, before).is_some();
    let about = match task {
        // his tap says nothing about another job
        Some(_) => leave_the_last_time(jobs, wish.words).map(|()| About::SomethingElse),
        // the same words mean another thing with another picture
        None if wish.attachment.is_some() => Ok(About::SomethingElse),
        None => about_standing(jobs, wish, minds.listener.take().filter(|_| !is_known || wish.answer.is_some()), begun.0).await,
    };
    let about = match about {
        Ok(about) => about,
        Err(error) => {
            warn!(%error, "what he wants of a job that stands still is not in the book");
            return Carried { last: ToApp::Failed { text: BROKE_OFF.into() }, finished: None };
        }
    };
    let mut page = wish.seen.as_ref();
    let standing = match about {
        About::ItsEnd(job, text) => {
            // the app has its card on the screen, and hears with this whose end the last line tells
            if let Some(job) = job {
                let _ = outgoing.send(ToApp::Job { job: Some(JobLine::of(&job, None)) });
            }
            return Carried { last: ToApp::Failed { text }, finished: None };
        }
        About::Going(id) => Some(id),
        About::SomethingElse => {
            // the same words again may be what was done already, before the app could hear of it
            if lasting != Lasting::Lost
                && let Some((old_id, title)) = may_have_done(jobs, wish)
            {
                let inquiry = Inquiry { question: ASK_AGAIN.into(), place: ASK_AGAIN_PLACE.into(), content: title.clone(), yes: ASK_AGAIN_YES.into(), vault: None };
                if !ask_again(wish.id, inquiry, &mut *incoming, outgoing, clock).await {
                    // the old one stays open: nothing keeps his answer, and the app may send the same line again
                    return Carried { last: ToApp::Failed { text: not_done(&title) }, finished: None };
                }
                // he may have gone anywhere while he was asked
                page = None;
                // one that another request is still at ends there
                if jobs.takes_up(&old_id) && let Err(error) = jobs::end(jobs, &old_id, REPLACED.now(), false) {
                    warn!(%error, "how it ended is not in the book");
                }
            }
            None
        }
    };
    if standing.is_none() {
        if task.is_none() && wish.is_called && let Some(book) = memory.as_deref_mut() {
            match book.command(wish.words, catalog, clock::now().date()) {
                Ok(Some(lines)) => {
                    if let Some((last, earlier)) = lines.split_last() {
                        for line in earlier {
                            let _ = outgoing.send(line.clone());
                        }
                        return Carried { last: last.clone(), finished: None };
                    }
                }
                Ok(None) => {}
                Err(error) => warn!(%error, "what he said about the memory cannot be done, and the request goes on"),
            }
        }
        if let Some(book) = memory.as_deref_mut() {
            match book.welcome(catalog, clock::now().date()) {
                Ok(Some(line)) => {
                    let _ = outgoing.send(line);
                }
                Ok(None) => {}
                Err(error) => warn!(%error, "what is remembered is not told to the app"),
            }
        }
    }
    // on a Mac the service looks through what was said once it is over
    let facts_are_kept = lasting == Lasting::OnTheMac || (memory.is_some() && lasting == Lasting::Kept);
    let words = standing.as_deref().and_then(|id| jobs::find(jobs, id)).map_or_else(|| wish.words.to_owned(), |job| job.words.clone());
    let id = standing.clone().unwrap_or_else(|| wish.id.to_owned());
    // however this ends, the screen is free again before the last line is told
    let (seat, _leaving) = Seat::waited(turns, &id, wish.waited + clock().saturating_sub(begun.1));
    // if another request has had the screen since, he looked at something else then
    let page = page.filter(|seen| seat.has_seen(seen.age));
    let (sender, pump) = BridgeSender::seated(seat.clone());
    let (stop, stopped) = watch::channel(false);
    let mut app = App {
        id, request_id: wish.id, seat, part: None, words, earlier, chat: wish.chat, attached: wish.attachment.map(prompt::attached).unwrap_or_default(), is_following: wish.is_following && task.is_none(), has_thought: false, mode, catalog, minds, page, jobs, lasting, plans, layouts,
        incoming, outgoing, clock, begun, sender, pump, stop, stopped,
        is_heard: true, mind: None, last_app: String::new(), was_told_locked: false, terminal: None, result: None, pending: VecDeque::new(),
        facts, facts_are_kept, atlas, way: None, report: None, used_pattern: None, approved: Vec::new(), numbers: Numbers::default(),
    };
    if standing.is_some() {
        return Carried { last: app.run_job().await, finished: None };
    }
    let Some(first) = (app.minds.mind)() else { return Carried { last: ToApp::Failed { text: ABSENT.into() }, finished: None } };
    app.mind = Some(first);
    let effective = if wish.is_called { mode } else { Mode::Ask };
    let may_be_known = wish.is_called && wish.attachment.is_none();
    let known_now = if may_be_known { known_with(habits, request, effective, catalog, before) } else { None };
    let first_lines = known_now.as_ref().map(|known| known.lines.clone()).unwrap_or_default();
    app.used_pattern = known_now.and_then(|known| known.pattern);
    // whoever says "hayır, o değil" is not to get the same once more
    app.way = if first_lines.is_empty() && may_be_known && task.is_none() && !habit::is_correction(wish.words) { precedent::most_like(ways, wish.words, catalog) } else { None };
    let outcome = app.do_agent(request, wish.is_called, wish.by_phrase, first_lines, Scope::Plain, None).await;
    // where only he can go on it becomes a job of one part, as on the Mac: he may be done in a minute or in an hour
    if lasting != Lasting::Lost
        && let Ok(outcome) = &outcome
        && let Some(mut job) = jobs::made_of(app.jobs, wish.id, &app.words, !wish.is_called, outcome, app.time())
    {
        (job.is_in_talk, job.chat) = (!app.earlier.is_empty() || wish.attachment.is_some(), wish.chat.map(str::to_owned));
        // the one part of it is what the plan asks for. With the words of the planning it would plan it once more
        if let (Some(task), Outcome::Needs(_)) = (task, outcome) {
            job.parts.iter_mut().for_each(|part| part.goal = task.to_owned());
        }
        if let Err(error) = jobs::save(app.jobs, job) {
            warn!(%error, "a job is not in the book");
            return Carried { last: ToApp::Failed { text: BROKE_OFF.into() }, finished: None };
        }
        return Carried { last: app.run_job().await, finished: None };
    }
    // his next words are not about a plan that he has started
    let is_talk = task.is_none() && matches!(outcome, Ok(Outcome::Done(_) | Outcome::Answer(_) | Outcome::Failed(_)));
    // where nothing had to be thought about, a new one has not even heard which apps there are
    if is_talk && app.is_heard && (app.has_thought || wish.is_following) && let Some(heard) = app.minds.heard.as_deref_mut() {
        *heard = app.mind.take();
    }
    let last = told(outcome);
    let finished = if task.is_none() && wish.answer.is_none() && wish.attachment.is_none() {
        app.report.take().map(|report| {
            let pattern = app.used_pattern.take();
            let broken = pattern.as_deref().and_then(|pattern| habits.iter().find(|habit| habit.pattern == pattern).cloned());
            let turn = memory::turn(&app.words, &last, &report.way, app.approved.clone());
            Finished { said: app.words.clone(), report, pattern, broken, way: app.way.cloned(), is_heard: app.is_heard, is_called: wish.is_called, when: app.time(), turn, heard_before: wish.before.iter().map(|(_, answer)| answer.as_str()).collect::<Vec<_>>().join("\n") }
        })
    } else {
        None
    };
    let ended = match &last {
        ToApp::Done { text } | ToApp::Answer { text } => jobs::end(app.jobs, wish.id, text, true),
        // something was done for good before that. He hears that it failed and may say it again, so the book goes on knowing of it
        ToApp::Failed { .. } if jobs::find(app.jobs, wish.id).is_some_and(|job| jobs::may_have_done(job).is_some()) => Ok(()),
        ToApp::Failed { text } => jobs::end(app.jobs, wish.id, text, false),
        _ => jobs::remove(app.jobs, wish.id),
    };
    // it stays open in the book then, and is not done again either
    if let Err(error) = ended {
        warn!(%error, "how it ended is not in the book");
    }
    Carried { last, finished }
}

/// Those of these jobs that wait for him, as the app shows them after iOS has ended it meanwhile, the one that he asked for first at the beginning. One that broke off without a question asks
/// whether to go on.
pub fn waiting<'a>(jobs: impl Iterator<Item = &'a Job>, now: DateTime) -> Vec<ToApp> {
    let shown = |job: &Job| {
        let card = job.cards().next().map_or_else(|| job.renewal(), |(_, gate)| job::on_his_word(&gate.card));
        ToApp::Job { job: Some(JobLine::of(job, Some(card))) }
    };
    jobs.filter(|job| !job.parts.is_empty() && job.end.is_none() && !job.is_old(now)).map(shown).collect()
}

/// He does not want this job any more, and this is what he hears of it. Nothing if none stands still here with that id: a request that is at it hears that itself.
pub fn give_up(jobs: &mut dyn Keep, id: &str) -> Result<Option<ToApp>, StoreError> {
    if !jobs.takes_up(id) {
        return Ok(None);
    }
    let Some(text) = jobs::find(jobs, id).filter(|job| !job.parts.is_empty() && job.end.is_none()).map(stopped) else { return Ok(None) };
    jobs::give_up(jobs, id).map(|()| Some(ToApp::Failed { text }))
}

/// What a request has to do with a job that stands still.
enum About {
    /// It goes on.
    Going(String),
    /// He does not want it any more, and hears this.
    ItsEnd(Option<Box<Job>>, String),
    SomethingElse,
}

/// What he says about a job that stands still.
enum Meant {
    /// His answer to this card.
    Answer(String, bool),
    GoOn,
    /// It shows him once more what it waits for.
    ToSeeIt,
    Stop,
}

/// A plan that he starts anew: what is left of the last time is out of date, as on the Mac.
fn leave_the_last_time(jobs: &mut dyn Keep, words: &str) -> Result<(), StoreError> {
    let left: Vec<String> = jobs.all().iter().filter(|job| !job.parts.is_empty() && job.end.is_none() && job.was_asked(words)).map(|job| job.id.clone()).collect();
    left.iter().try_for_each(|id| if jobs.takes_up(id) { jobs::give_up(jobs, id) } else { Ok(()) })
}

async fn answer_to_call<M: Mind>(gate: Option<&Gate>, listener: Option<&mut M>, words: &str) -> Option<Reply> {
    let gate = gate.filter(|gate| gate.need.is_by_hand())?;
    match listener {
        Some(listener) => handover::understood_by(listener, gate, words).await,
        None => handover::plain(gate, words),
    }
}

/// A job rests in the book as long as only he can go on, and after the app was ended in the middle of it. Whatever else he wants is done meanwhile. One that another request is at does not
/// stand still.
async fn about_standing<M: Mind>(jobs: &mut dyn Keep, wish: &Wish<'_>, listener: Option<&mut M>, now: DateTime) -> Result<About, StoreError> {
    if let Some((about, is_yes, words)) = &wish.answer {
        if let Some(words) = words {
            let gate = jobs::find(jobs, wish.id).and_then(|job| job.gate(job.asked_in(about)?));
            let reply = answer_to_call(gate, listener, words).await;
            jobs::answer_in_words(jobs, wish.id, about, words, reply, now)?;
        } else {
            jobs::answer(jobs, wish.id, about, *is_yes, now)?;
        }
        // an answer that came too late begins it all the same: it shows what it waits for now
        return Ok(if jobs::find(jobs, wish.id).is_some_and(|job| job.end.is_none()) { About::Going(wish.id.to_owned()) } else { About::ItsEnd(None, jobs::LEFT.into()) });
    }
    let Some(job) = jobs.all().iter().rfind(|job| !job.parts.is_empty() && job.end.is_none() && !jobs.is_anothers(&job.id)).cloned() else { return Ok(About::SomethingElse) };
    let is_same = job.was_asked(wish.words) && says_the_same(wish, &job);
    // A card is answered where it stands. What he asks for in a chat may mean anything else, unless it says itself that it is about what was left
    if wish.chat.is_some() && !is_same && !(job::goes_on(wish.words) && wish.before.is_empty()) {
        return Ok(About::SomethingElse);
    }
    if job::goes_on(wish.words) || is_same || !job.is_old(now) {
        // in a chat only its key answers a card, also where the request was nothing but a yes itself. That he is done with what he had to do there he may say
        let by_word = if wish.chat.is_none() || job::goes_on(wish.words) { job.answered_by(wish.words) } else { None };
        let meant = if let Some((about, is_yes)) = by_word {
            Meant::Answer(about, is_yes)
        } else if job::goes_on(wish.words) {
            Meant::GoOn
        } else if is_same {
            // whether he still wants something from yesterday the runner asks
            Meant::ToSeeIt
        } else {
            let gate = job.parts.iter().filter_map(|part| job.gate(part.number)).find(|gate| gate.need.is_by_hand());
            let reply = match (gate, listener) {
                _ if Need::Hand.answer(wish.words) == Some(false) => Some(Reply::Stop),
                // whether "onayladım, girdik" is about it no list of words can tell
                (Some(gate), Some(listener)) if wish.is_called => handover::understood_by(listener, gate, wish.words).await,
                _ => None,
            };
            match (reply, gate.map(|gate| gate.card.id())) {
                (Some(Reply::Done), Some(about)) => Meant::Answer(about, true),
                (Some(Reply::Later), Some(_)) => Meant::ToSeeIt,
                (Some(Reply::Stop), _) => Meant::Stop,
                _ => return Ok(About::SomethingElse),
            }
        };
        // he may have pressed its key meanwhile, and then another request is at it or has ended it
        if !jobs.takes_up(&job.id) {
            return Ok(About::ItsEnd(None, jobs::ALREADY.into()));
        }
        let Some(job) = jobs::find(jobs, &job.id).filter(|job| job.end.is_none()).cloned() else { return Ok(About::SomethingElse) };
        match meant {
            Meant::Answer(about, is_yes) => {
                jobs::answer(jobs, &job.id, &about, is_yes, now)?;
            }
            Meant::GoOn => jobs::save(jobs, job.renewed(now))?,
            Meant::ToSeeIt => {}
            Meant::Stop => {
                let text = stopped(&job);
                jobs::give_up(jobs, &job.id)?;
                return Ok(About::ItsEnd(Some(Box::new(job)), text));
            }
        }
        return Ok(About::Going(job.id));
    }
    jobs::remove(jobs, &job.id)?;
    Ok(About::SomethingElse)
}

/// What he hears of a job that he has stopped: what was done, and what may have been.
fn stopped(job: &Job) -> String {
    let (done, _) = job.result();
    let unsure = jobs::may_have_done(job).filter(|entry| entry.is_open()).map(|entry| say!("Bunu yapmış olabilirim: {}.", "I may have done this: {}.", entry.title()));
    [STOPPED.into()].into_iter().chain((!done.trim().is_empty()).then_some(done)).chain(unsure).collect::<Vec<_>>().join(" ")
}

/// Whether the same words mean the same as those with which this job began. With something added they are about that, in whichever chat.
fn says_the_same(wish: &Wish<'_>, job: &Job) -> bool {
    wish.attachment.is_some() || wish.before.is_empty() || !job.is_of_another_talk(wish.chat)
}

/// The request in the book that may have done the same thing already: not ended, the same words, no older than an hour,
/// with a step in its ledger that must not happen twice. What is done while this one is open is found where it comes to the same step (`Book::done_elsewhere`), and nobody is asked about it.
/// Two pictures with the same words are two requests as long as both are under way. Of one that broke off nobody knows whether he means that again.
fn may_have_done(jobs: &dyn Keep, wish: &Wish<'_>) -> Option<(String, String)> {
    let (now, beside) = (clock::now(), jobs.beside());
    let may_be_it = |job: &&Job| says_the_same(wish, job) && (wish.attachment.is_none() || !jobs.is_anothers(&job.id));
    jobs.all().iter().rev().filter(may_be_it).find_map(|job| {
        let entry = jobs::may_have_done(job).filter(|entry| !beside.iter().any(|trace| trace.job == job.id && trace.entry.key == entry.key))?;
        (job.end.is_none() && job.was_asked(wish.words) && job.since >= now.saturating_sub(jobs::ASKED_AGAIN_WITHIN.hours())).then(|| (job.id.clone(), entry.title()))
    })
}

fn not_done(title: &str) -> String {
    say!("Bunu yapmış olabilirim, bir daha yapmadım: {title}.", "I may have done this, so I didn't do it again: {title}.")
}

/// Asks the owner once over the line, with the same clock and time as every other question.
async fn ask_again(wish_id: &str, inquiry: Inquiry, incoming: &mut mpsc::UnboundedReceiver<FromApp>, outgoing: &mpsc::UnboundedSender<ToApp>, clock: &dyn Fn() -> Duration) -> bool {
    let (reply, _answer) = oneshot::channel();
    let about = inquiry.id();
    let mut asked = Asked { question: Some(OpenQuestion { inquiry: inquiry.clone(), reply }), at: clock() };
    drop(outgoing.send(ToApp::Ask { inquiry }));
    loop {
        tokio::select! {
            _ = asked.over(clock), if asked.question.is_some() => {
                drop(outgoing.send(ToApp::Expired { about: about.clone() }));
                return false;
            }
            message = incoming.recv() => match message {
                None => return false,
                Some(FromApp::Consent { about: answered, is_given, words, .. }) => {
                    let is_late = asked.is_late(clock);
                    if let Some(question) = asked.question.take_if(|question| question.inquiry.id() == answered) {
                        let is_given = is_given && words.is_none();
                        if is_late || question.answer(is_given).is_err() {
                            drop(outgoing.send(ToApp::Expired { about: answered }));
                            return false;
                        }
                        return is_given;
                    }
                }
                Some(FromApp::Stop { id }) if id == wish_id => {
                    asked.question = None;
                    return false;
                }
                Some(_) => {}
            }
        }
    }
}

/// What the owner hears about a request that is in the book already. It is not done again.
fn left_over(job: &Job) -> ToApp {
    match &job.end {
        Some(End { text, has_worked: true }) => ToApp::Done { text: text.clone() },
        Some(End { text, has_worked: false }) => ToApp::Failed { text: text.clone() },
        None => {
            let open = job.ledger.iter().rfind(|entry| entry.is_open());
            ToApp::Failed { text: open.map_or_else(|| BROKE_OFF.into(), |entry| say!("Yarıda kaldım. Bunu yapmış olabilirim, bir daha yapmadım: {}.", "I was cut off. I may have done this, so I didn't do it again: {}.", entry.title())) }
        }
    }
}

fn told(outcome: Result<Outcome, AgentError>) -> ToApp {
    match outcome {
        Ok(Outcome::Done(text)) => ToApp::Done { text },
        Ok(Outcome::Answer(text)) => ToApp::Answer { text },
        Ok(Outcome::Failed(text)) => ToApp::Failed { text },
        Ok(Outcome::Stopped) => ToApp::Failed { text: STOPPED.into() },
        Ok(Outcome::Parts(_)) => ToApp::Failed { text: say!("Bu iş birkaç ayrı adım istiyor, telefon tek başına henüz hepsini birden yapamıyor. Adımları tek tek söyle.", "This takes several separate steps, and I can't do them all in one go on the phone yet. Tell me the steps one at a time.") },
        Ok(Outcome::Needs(gate)) => ToApp::Failed { text: say!("Buradan sonrası sende: {}. Onu yapınca yeniden söyle.", "The next step is yours: {}. Tell me again when you've done it.", gate.card.content.trim_end_matches('.')) },
        Err(AgentError::Brain(error)) => {
            warn!(%error, "whoever thinks failed");
            ToApp::Failed { text: silent(&error) }
        }
        Err(error) => {
            warn!(%error, "a request broke off");
            ToApp::Failed { text: BROKE_OFF.into() }
        }
    }
}

/// What he reads while somebody looks at the pictures that he has added.
pub fn looks() -> ToApp {
    ToApp::Working { text: say!("Eki inceliyorum", "Looking at what you added"), doing: Doing::Reading }
}

/// What came of looking at his pictures, together with the `text` that nobody had to look at. Without either the request is not begun, and he hears why.
pub fn looked_at(seen: Result<String, BrainError>, text: String) -> Result<String, String> {
    Err(match seen {
        Ok(seen) if !["", prompt::UNREADABLE].contains(&seen.trim().trim_end_matches('.')) => return Ok(format!("{}\n{text}", seen.trim())),
        Ok(_) if !text.trim().is_empty() => return Ok(text),
        Ok(_) => say!("Ekte bir şey seçemedim. Daha net bir fotoğrafla yeniden dene.", "I couldn't make anything out in what you added. Try again with a clearer photo."),
        Err(BrainError::Unseen) => say!("Seçtiğin model görselleri göremiyor, Beyin sayfasından başka bir model seç.", "The model you chose can't see pictures. Choose another one on the Brain page."),
        Err(error) => silent(&error),
    })
}

fn silent(error: &BrainError) -> String {
    let words = match error.trouble() {
        Trouble::Absent => ABSENT,
        #[cfg(feature = "direct")]
        Trouble::Spent(span) => crate::core::provider::spent(span),
        #[cfg(feature = "direct")]
        Trouble::NotKept => crate::core::provider::NOT_KEPT,
        Trouble::Status(401 | 403) => both("Anahtarın kabul edilmedi. Ayarlar'da Beyin sayfasından anahtarına bak.", "Your key wasn't accepted. Check it in Settings, on the Brain page."),
        Trouble::Status(404) => both("Sağlayıcı bu modeli burada kullandırmıyor. Ayarlar'da Beyin sayfasından başka bir model seç.", "The provider doesn't let you use this model here. Choose another one in Settings, on the Brain page."),
        Trouble::NoCredit => both("Hesabında kullanılabilir bakiye yok, düşünemiyorum. Sağlayıcının sayfasından bakiyene bak.", "Your account has no credit left, so I can't think. Check your balance on the provider's site."),
        Trouble::Limit { .. } => both("Hesabının limiti dolmuş, düşünemiyorum. Ayarlar'da Beyin sayfasından başka birini seç.", "Your account has reached its limit, so I can't think. Choose another one in Settings, on the Brain page."),
        Trouble::Declined => both("Düşünen model kendi güvenlik kuralı yüzünden buna cevap vermedi. Başka sözlerle yeniden söyle.", "The model didn't answer this because of its own safety rules. Say it again in other words."),
        Trouble::Wait { .. } => both("Sağlayıcı şu an çok yoğun, işi tamamlayamadım. Biraz sonra yeniden söyle.", "The provider is very busy right now, so I couldn't finish. Tell me again in a moment."),
        Trouble::Status(status) => return say!("Düşünen model hata verdi ({status}), işi tamamlayamadım. Yeniden dene; sürerse Beyin sayfasından başka bir model seç.", "The model ran into an error ({status}), so I couldn't finish. Try again. If it keeps happening, choose another model on the Brain page."),
        _ => both("Düşünen modelden yanıt gelmedi ya da yarıda kesildi, işi tamamlayamadım. Bağlantına bakıp yeniden söyle.", "The model didn't answer or was cut off, so I couldn't finish. Check your connection and tell me again."),
    };
    words.into()
}

/// What the owner sees while it is done.
pub(crate) fn shown(event: Event) -> Option<ToApp> {
    use base64::Engine as _;
    match event {
        Event::Starting { what, doing } => Some(ToApp::Working { text: what, doing }),
        Event::Look { place } => Some(ToApp::Look { text: say!("Telefona bakar mısın? {place} için yüzün gerekiyor.", "Could you look at the phone? {place} needs your face.") }),
        Event::Opening { text } => Some(ToApp::Opening { text }),
        Event::Writing { text } => Some(ToApp::Writing { text }),
        Event::Picture { jpeg, name } => Some(ToApp::Picture { jpeg_b64: base64::engine::general_purpose::STANDARD.encode(jpeg), name }),
        Event::Step { problem: Some(_), .. } => Some(ToApp::Missed),
        Event::Helpers { helpers } => Some(ToApp::Helpers { helpers }),
        Event::Note { from, to, text } => Some(ToApp::Note { from, to, text }),
        Event::Heard { count } => Some(ToApp::Heard { count }),
        Event::Thought { .. } | Event::Step { .. } | Event::Shown { .. } => None,
    }
}

/// A question that the owner has before him, and what the clock said when he got it.
struct Asked {
    question: Option<OpenQuestion>,
    at: Duration,
}

impl Asked {
    fn is_late(&self, clock: &dyn Fn() -> Duration) -> bool {
        clock().saturating_sub(self.at) >= TIME_TO_ANSWER
    }

    /// Resolves with the id of the question once nobody waits for the answer any more, or once its time is over by the clock. It is closed then.
    async fn over(&mut self, clock: &dyn Fn() -> Duration) -> String {
        loop {
            tokio::select! {
                about = expired(&mut self.question) => return about,
                () = tokio::time::sleep(TICK) => {}
            }
            if self.is_late(clock)
                && let Some(question) = self.question.take()
            {
                return question.inquiry.id();
            }
        }
    }
}

/// Which piece of work the agent is asked to do.
#[derive(Debug, Clone, Copy)]
enum Scope {
    /// The request itself, with his questions.
    Plain,
    /// One part of a job; only the card can ask the owner.
    Part(usize),
    /// Looking at what a part did, after the app was opened there.
    Proof(usize),
}

/// The request, the job it became and the way to the app. It is also the `Crew` that `jobs::Runner` drives.
struct App<'a, 'm, 'j, M: Mind> {
    /// The id of the job in the book, or of the request when no job stands.
    id: String,
    /// The id the app gave this request; a standing job may be another one.
    request_id: &'a str,
    /// Its place at the screen.
    seat: Seat,
    /// The part of the job that was worked on last.
    part: Option<usize>,
    /// What he said in the first place.
    words: String,
    mode: Mode,
    catalog: &'a Catalog,
    minds: Minds<'m, 'j, M>,
    /// The page that was read while he spoke: it is for the first part only, because the parts after it begin on pages of their own.
    page: Option<&'a speaking::Seen>,
    /// What he may be going on about, and in which chat. A part of a job is not about it.
    earlier: String,
    chat: Option<&'a str>,
    /// What he has added to the request (`prompt::attached`). It is nowhere but here and with whoever thinks.
    attached: String,
    /// Whether whoever thinks has heard that himself.
    is_following: bool,
    /// Whether anybody had to think about what was done last.
    has_thought: bool,
    jobs: &'a mut dyn Keep,
    lasting: Lasting,
    plans: Option<&'a mut Plans>,
    layouts: Option<&'a mut Layouts>,
    incoming: &'a mut mpsc::UnboundedReceiver<FromApp>,
    outgoing: &'a mpsc::UnboundedSender<ToApp>,
    clock: &'a dyn Fn() -> Duration,
    /// What the clock on the wall showed when this began, and `clock` in the same moment.
    begun: (DateTime, Duration),
    sender: BridgeSender,
    pump: Pump,
    stop: watch::Sender<bool>,
    stopped: watch::Receiver<bool>,
    is_heard: bool,
    mind: Option<M>,
    last_app: String,
    was_told_locked: bool,
    terminal: Option<ToApp>,
    result: Option<(String, bool)>,
    pending: VecDeque<FromApp>,
    /// What is remembered, for the prompt of the request.
    facts: &'a [Fact],
    /// Whether the book is open and keeps facts, so the prompt does not say nothing can be remembered.
    facts_are_kept: bool,
    atlas: &'a Atlas,
    way: Option<&'a Habit>,
    report: Option<Report>,
    used_pattern: Option<String>,
    /// Whom and what the owner agreed to write to or call in this request.
    approved: Vec<String>,
    /// The account numbers read for this request, for all of its parts.
    numbers: Numbers,
}

impl<'a, 'm, 'j, M: Mind> App<'a, 'm, 'j, M> {
    fn time(&self) -> DateTime {
        let (then, at) = self.begun;
        then.saturating_add(i64::try_from((self.clock)().saturating_sub(at).as_secs()).unwrap_or(i64::MAX).seconds())
    }

    fn tell(&self, message: ToApp) {
        let _ = self.outgoing.send(message);
    }

    fn is_stopped(&self) -> bool {
        *self.stopped.borrow()
    }

    fn say_locked(&mut self) {
        if !self.was_told_locked {
            self.was_told_locked = true;
            self.tell(ToApp::Working { text: LOCKED_JOB.into(), doing: Doing::Waiting });
        }
    }

    /// Whether the phone is locked. A job waits then, and says so once.
    async fn lock_check(&mut self, explain: bool) -> Result<bool, Broken> {
        match self.call_bridge(BridgeOp::IsLocked).await {
            Ok(BridgeReply::Bool { value }) => {
                if value {
                    if explain {
                        self.say_locked();
                    }
                } else {
                    self.was_told_locked = false;
                }
                Ok(value)
            }
            _ => Err(Broken::Off),
        }
    }

    /// Sends one bridge operation and pumps the app while it waits for the answer.
    async fn call_bridge(&mut self, op: BridgeOp) -> Result<BridgeReply, PhoneError> {
        if !self.is_heard {
            return Err(PhoneError::OutOfReach);
        }
        let App { sender, pump, incoming, outgoing, stop, id, request_id, is_heard, pending, .. } = self;
        let (id, request_id) = (id.as_str(), *request_id);
        let call = sender.call(op);
        tokio::pin!(call);
        loop {
            tokio::select! {
                biased;
                reply = &mut call => return reply,
                (number, op) = pump.next() => if *is_heard { let _ = outgoing.send(ToApp::Bridge { id: number, op }); } else { pump.hang_up(); },
                message = incoming.recv(), if *is_heard => match message {
                    None => {
                        *is_heard = false;
                        pump.hang_up();
                    }
                    Some(FromApp::BridgeResult { id: number, reply }) => pump.answer(number, *reply),
                    Some(FromApp::Stop { id: stop_id }) if stop_id == id || stop_id == request_id => { stop.send_replace(true); }
                    Some(other) => pending.push_back(other),
                },
            }
        }
    }

    /// Runs the agent for one piece of work, pumping the app and handling stop, questions and orders.
    async fn do_agent(&mut self, request: &str, is_called: bool, by_phrase: bool, known: Vec<String>, scope: Scope, proof: Option<&Proof>) -> Result<Outcome, AgentError> {
        let plain = matches!(scope, Scope::Plain);
        let part = match scope {
            Scope::Plain => None,
            Scope::Part(number) | Scope::Proof(number) => Some(number),
        };
        let is_shut = matches!(scope, Scope::Proof(_));
        let today = self.time().date();
        let App { id, request_id, words, earlier, chat, attached, is_following, has_thought, mode, catalog, jobs, lasting, plans, layouts, incoming, outgoing, clock, begun: _, sender, pump, seat, stop, stopped, is_heard, mind, minds, page, pending, report: recorded, facts, facts_are_kept, atlas, way, approved, numbers, .. } = self;
        let (id, request_id, words) = (id.as_str(), *request_id, words.as_str());
        let effective = if is_called { *mode } else { Mode::Ask };
        let catalog: &Catalog = catalog;
        let jobs = &mut **jobs;
        let lasting = *lasting;
        let outgoing: &mpsc::UnboundedSender<ToApp> = outgoing;
        let clock: &dyn Fn() -> Duration = *clock;
        let incoming = &mut **incoming;
        let stopped_for_task = stopped.clone();
        let mut device = if lasting == Lasting::OnTheMac { BridgeDevice::of_a_mac(sender.clone()) } else { BridgeDevice::new(sender.clone()) };
        let (ask, mut questions) = mpsc::unbounded_channel();
        let added = Additions::default();
        if !is_shut {
            pending.retain(|message| {
                if let FromApp::Say { id: target, text } = message && target == id {
                    added.say(text.clone());
                    return false;
                }
                true
            });
        }
        let (hands, mut orders) = mpsc::unbounded_channel();
        let (mut nowhere, mut no_layouts, mut heard) = (Plans::none(), Layouts::none(), Told::new());
        let tell = |message: ToApp| drop(outgoing.send(message));
        // what a part of a job has found out is not yet what he hears in the end
        let notify = |event: Event| if let Some(message) = shown(event).filter(|message| plain || !matches!(message, ToApp::Opening { .. } | ToApp::Writing { .. })) { tell(message) };
        let before = prompt::doubt(is_called || !plain, by_phrase);
        // a part of a job has nobody who could be asked for his face, so its sign-in is left to him as always
        let vault = minds.vault;
        let vault = if plain { vault } else { &[] };
        let before = format!("{}{}{}{}{before}", if plain { format!("{earlier}{attached}") } else { String::new() }, vault::told(vault, |app| catalog.name(app)), prompt::told(if *facts_are_kept { "" } else { prompt::NOT_KEPT }), prompt::told(if plans.is_some() && lasting != Lasting::OnTheMac { prompt::PLANS_KEPT } else { "" }));
        let known_facts: &[Fact] = facts;
        let facts_told: Vec<String> = fact::fitting(known_facts, request, today).into_iter().map(fact::as_told).collect();
        // what he says now is his, too, and stays out of the maps
        let his = keeper::facts_as_his(known_facts).into_iter().chain([words.to_owned()]).collect();
        // one judge and one way to the web for the request; only a fresh mind is asked for again at each part
        let judge = minds.judge.as_deref_mut().filter(|_| is_called);
        let web = minds.web.clone();
        let book = match (part, is_shut) {
            (None, _) => Book::here(jobs, id, words, lasting),
            (Some(number), true) => Book::here_of(jobs, id, words, number, lasting, true),
            (Some(number), false) => Book::here_of(jobs, id, words, number, lasting, false),
        };
        let book = if earlier.is_empty() && attached.is_empty() { book } else { book.in_talk(*chat) };
        // only Claude has shown that it can judge, so the owner decides himself; a part asks on the card of the job
        let owner = plain.then_some(ask);
        let task = Task {
            request, words, plans: plans.as_deref_mut().unwrap_or(&mut nowhere), layouts: layouts.as_deref_mut().unwrap_or(&mut no_layouts), facts: facts_told, is_called, before: before.to_owned(), way: way.filter(|_| plain).map(|way| prompt::way(&way.pattern, &way.lines)).unwrap_or_default(), atlas, numbers, told: &mut heard, his, is_following: plain && *is_following,
            known,
            limits: Limits { may_change: proof.is_none(), apps: None },
            consent: Consent { mode: effective, judge, owner },
            book, hands: Some(hands), web, vault, stopped: stopped_for_task,
        };
        let brain = mind.as_mut().expect("a mind was made before the agent runs");
        let mut asked = Asked { question: None, at: Duration::ZERO };
        let mut open_order: Option<(String, OrderReply)> = None;
        let thoughts = Cell::new(0);
        let went = {
            let work = async {
                if plain && device.is_locked().await? {
                    return Ok((Outcome::Failed(LOCKED.into()), None));
                }
                match proof {
                    Some(proof) => Agent::prove(&mut device, brain, catalog, task, proof, &notify).await.map(|report| {
                        let outcome = report.outcome.clone();
                        (outcome, Some(report))
                    }),
                    None => {
                        // the page he looks at while he speaks is for the request itself, never for a part of a job
                        let start = match page.filter(|_| plain).and_then(|seen| Some((seen, seen.page(words)?))) {
                            Some((seen, page)) => {
                                device.saw(&seen.reply);
                                Start::Seen(page.clone())
                            }
                            None => Start::Blank,
                        };
                        Agent::listening(&mut device, brain, catalog, task, start, &notify, Some(&added)).await.map(|report| {
                            thoughts.set(report.thoughts);
                            let outcome = report.outcome.clone();
                            (outcome, Some(report))
                        })
                    }
                }
            };
            tokio::pin!(work);
            loop {
                tokio::select! {
                    biased;
                    message = incoming.recv(), if *is_heard => match message {
                        // nobody is there to press, to answer or to hear of it
                        None => {
                            *is_heard = false;
                            pump.hang_up();
                            seat.gives_up();
                            (asked.question, open_order) = (None, None);
                        }
                        Some(FromApp::BridgeResult { id: number, reply }) => pump.answer(number, *reply),
                        Some(FromApp::Did { id: number, receipt }) => if let Some((_, reply)) = open_order.take_if(|(open, _)| *open == number) { drop(reply.0.send(receipt)) },
                        Some(FromApp::Say { id: target, text }) if target == id && !is_shut => {
                            added.say(text);
                            if let Some(open) = asked.question.take() {
                                tell(ToApp::Expired { about: open.inquiry.id() });
                            }
                        }
                        Some(FromApp::Consent { about, is_given, words, .. }) => {
                            // the phone may have slept since, and the clock is looked at only now
                            let is_late = asked.is_late(clock);
                            if let Some(question) = asked.question.take_if(|question| question.inquiry.id() == about) {
                                if is_late {
                                    tell(ToApp::Expired { about });
                                } else {
                                    match question.respond(is_given, words, &added) {
                                        Ok(person) => approved.extend(person),
                                        Err(about) => tell(ToApp::Expired { about }),
                                    }
                                }
                            }
                        }
                        Some(FromApp::Stop { id: stop_id }) if stop_id == id || stop_id == request_id => {
                            asked.question = None;
                            stop.send_replace(true);
                        }
                        Some(other) => pending.push_back(other),
                    },
                    outcome = &mut work => break outcome,
                    (number, op) = pump.next() => if *is_heard { tell(ToApp::Bridge { id: number, op }) } else { pump.hang_up() },
                    // without an app `reply` is dropped, and whoever asks hears at once that there is nobody
                    Some((inquiry, reply)) = questions.recv() => if *is_heard && !added.pending() {
                        asked = Asked { question: Some(OpenQuestion { inquiry: inquiry.clone(), reply }), at: clock() };
                        tell(ToApp::Ask { inquiry });
                    },
                    about = asked.over(clock), if asked.question.is_some() => tell(ToApp::Expired { about }),
                    Some(Errand { id: order_id, order, reply }) = orders.recv() => if *is_heard {
                        open_order = Some((order_id.clone(), reply));
                        tell(ToApp::Order { id: order_id, order });
                    } else {
                        drop(reply.send(Err(order::NO_APP.into())));
                    },
                }
            }
        };
        // our keyboard, if it is still there, would hide that of iOS from him. Nobody waits for the answer
        let let_go = sender.clone();
        tokio::select! {
            biased;
            _ = let_go.call(BridgeOp::LetGo) => {}
            (number, op) = pump.next() => tell(ToApp::Bridge { id: number, op }),
        }
        *has_thought = thoughts.get() > 0;
        let (outcome, report) = match went {
            Ok(went) => went,
            Err(error) => return Err(error),
        };
        self.words.push_str(&added.into_text());
        *recorded = report;
        Ok(outcome)
    }

    /// Shows the open card, or the job that is at hand, as the lines the app already knows.
    fn show_job(&mut self, runner: &Runner) {
        if !self.is_heard {
            return;
        }
        let line = match runner.open_call(self.jobs) {
            Some((job, card)) => Some(JobLine::of(job, Some(card))),
            None => jobs::find(self.jobs, &self.id).filter(|job| job.end.is_none()).map(|job| JobLine::of(job, None)),
        };
        // what became of it the last line says, and without a job the app would take it for stopped
        if line.is_some() {
            self.tell(ToApp::Job { job: line });
        }
    }

    /// What came in between two runs of `Runner`: the owner's answer on the card, or his stop.
    async fn take_words(&mut self, runner: &mut Runner) -> Result<(), StoreError> {
        for message in std::mem::take(&mut self.pending) {
            match message {
                FromApp::Say { id, text } if id == self.id => self.pending.push_back(FromApp::Say { id, text }),
                FromApp::Consent { about, is_given, words, .. } => {
                    if runner.belongs_to_open(self.jobs, &about) {
                        let now = self.time();
                        if let Some(words) = words {
                            let reply = answer_to_call(runner.open_gate(self.jobs), self.minds.listener.as_deref_mut(), &words).await;
                            runner.answer_in_words(self.jobs, &about, &words, reply, now)?;
                        } else {
                            runner.answer(self.jobs, is_given, now)?;
                        }
                        self.show_job(runner);
                    }
                }
                FromApp::Stop { id } if id == self.id || id == self.request_id => { self.stop.send_replace(true); }
                _ => {}
            }
        }
        Ok(())
    }

    /// Waits for the owner or for the clock, while the job cannot go on.
    async fn wait(&mut self) {
        let App { incoming, pending, is_heard, .. } = self;
        tokio::select! {
            message = incoming.recv() => match message {
                Some(message) => pending.push_back(message),
                None => *is_heard = false,
            },
            () = tokio::time::sleep(TICK) => {}
        }
    }

    /// He has stopped it in the middle.
    fn finish_stopped(&mut self) -> ToApp {
        let text = jobs::find(self.jobs, &self.id).map_or_else(|| STOPPED.into(), stopped);
        if let Err(error) = jobs::give_up(self.jobs, &self.id) {
            warn!(%error, "the stopped job is still in the book");
        }
        ToApp::Failed { text }
    }

    /// Drives the job part after part until it is over, stopped, waits for him, or the app is gone.
    async fn run_job(&mut self) -> ToApp {
        let mut runner = Runner::of(&self.id);
        self.show_job(&runner);
        loop {
            if let Err(error) = self.take_words(&mut runner).await {
                warn!(%error, "the job broke off");
                return ToApp::Failed { text: BROKE_OFF.into() };
            }
            if let Some((text, has_worked)) = self.result.take() {
                return if has_worked { ToApp::Done { text } } else { ToApp::Failed { text } };
            }
            if self.is_stopped() {
                return self.finish_stopped();
            }
            if let Some(mut last) = self.terminal.take() {
                if let ToApp::Failed { text } = &mut last {
                    let (done, _) = jobs::find(self.jobs, &self.id).map(Job::result).unwrap_or_default();
                    if !done.trim().is_empty() {
                        *text = format!("{done} {text}");
                    }
                }
                return last;
            }
            if !self.is_heard {
                return ToApp::Failed { text: BROKE_OFF.into() };
            }
            let Some(job) = jobs::find(self.jobs, &self.id).cloned() else {
                return ToApp::Failed { text: BROKE_OFF.into() };
            };
            if let Some(end) = &job.end {
                return if end.has_worked { ToApp::Done { text: end.text.clone() } } else { ToApp::Failed { text: end.text.clone() } };
            }
            if runner.has_work(self.jobs, &self.last_app, self.is_heard, self.time()) {
                if let Err(error) = runner.go_on(self).await {
                    warn!(%error, "the job broke off");
                    return ToApp::Failed { text: BROKE_OFF.into() };
                }
                continue;
            }
            // nobody waits here for him: iOS may put the app to sleep or end it while he is in another one, and he may want something else meanwhile
            if runner.open_call(self.jobs).is_some() {
                if let Some(time) = jobs::find(self.jobs, &self.id).and_then(|job| job.holds(self.time())) {
                    self.seat.keeps_it(&self.id, time);
                }
                return ToApp::Rests;
            }
            self.seat.frees_it();
            self.wait().await;
            if self.was_told_locked && matches!(self.lock_check(false).await, Ok(false)) {
                runner.wake();
            }
        }
    }

    /// Between two parts the screen is free. What shows that a part was done belongs to it: another request could leave something there that passes for it.
    fn turn_to(&mut self, number: usize) {
        if self.part.replace(number).is_some_and(|last| last != number) {
            self.seat.frees_it();
        }
    }

    /// Looks at what a part did, with a mind that did not do it.
    async fn check_proof(&mut self, job: &Job, number: usize) -> Result<bool, Broken> {
        let Some(proof) = Proof::of(job, number) else { return Ok(false) };
        self.turn_to(number);
        if self.lock_check(true).await? {
            return Err(Broken::NotNow);
        }
        self.mind = (self.minds.mind)();
        if self.mind.is_none() {
            self.terminal = Some(ToApp::Failed { text: ABSENT.into() });
            return Err(Broken::PutOff);
        }
        let request = proof.request();
        let outcome = self.do_agent(&request, !job.is_planned, false, Vec::new(), Scope::Proof(number), Some(&proof)).await;
        match outcome {
            Ok(Outcome::Done(_)) => Ok(true),
            Ok(Outcome::Stopped) => Err(Broken::PutOff),
            Ok(_) => Ok(false),
            Err(AgentError::Store(error)) => Err(Broken::Store(error)),
            Err(AgentError::Phone(_)) => Err(Broken::Off),
            Err(AgentError::Brain(error)) => {
                warn!(%error, "whoever thinks failed");
                self.terminal = Some(ToApp::Failed { text: silent(&error) });
                Err(Broken::PutOff)
            }
        }
    }
}

impl<'m, 'j, M: Mind> Crew for App<'_, 'm, 'j, M> {
    fn jobs(&mut self) -> &mut dyn Keep {
        self.jobs
    }

    fn now(&self) -> DateTime {
        self.time()
    }

    fn app(&self) -> String {
        self.last_app.clone()
    }

    fn is_heard(&self) -> bool {
        self.is_heard
    }

    async fn act(&mut self, job: &Job, number: usize) -> Result<Outcome, Broken> {
        self.last_app = job.part(number).map(|part| part.app.clone()).unwrap_or_default();
        if !self.is_heard {
            return Err(Broken::Off);
        }
        self.turn_to(number);
        if self.lock_check(true).await? {
            return Err(Broken::NotNow);
        }
        if self.is_stopped() {
            return Err(Broken::PutOff);
        }
        let next = (self.minds.mind)();
        let Some(mind) = next else {
            self.terminal = Some(ToApp::Failed { text: ABSENT.into() });
            return Err(Broken::PutOff);
        };
        self.mind = Some(mind);
        self.words.clone_from(&job.words);
        let brief = job.brief(number);
        // what nobody had called for is asked about in every part, too
        let outcome = self.do_agent(&brief, !job.is_planned, false, Vec::new(), Scope::Part(number), None).await;
        match outcome {
            Ok(Outcome::Stopped) => Err(Broken::PutOff),
            Ok(outcome) => Ok(outcome),
            Err(AgentError::Store(error)) => Err(Broken::Store(error)),
            Err(AgentError::Phone(_)) => Err(Broken::Off),
            Err(AgentError::Brain(error)) => {
                warn!(%error, "whoever thinks failed");
                self.terminal = Some(ToApp::Failed { text: silent(&error) });
                Err(Broken::PutOff)
            }
        }
    }

    async fn check(&mut self, job: &Job, number: usize) -> Result<bool, Broken> {
        self.check_proof(job, number).await
    }

    async fn repeat(&mut self, key: &str, order: &Order) -> Option<Result<String, String>> {
        if !self.is_heard {
            return None;
        }
        let (job_id, request_id) = (self.id.clone(), self.request_id);
        let App { incoming, outgoing, stop, pending, .. } = self;
        let _ = outgoing.send(ToApp::Order { id: key.to_owned(), order: order.clone() });
        let answer = async {
            loop {
                match incoming.recv().await? {
                    FromApp::Did { id, receipt } if id == key => return receipt.answer(true),
                    FromApp::Stop { id } if id == job_id || id == request_id => { stop.send_replace(true); }
                    other => pending.push_back(other),
                }
            }
        };
        tokio::time::timeout(TIME_TO_REPEAT, answer).await.ok().flatten()
    }

    async fn lead_to(&mut self, gate: &Gate) -> Result<bool, Broken> {
        let Some(bundle_id) = gate.apps.first().cloned() else { return Ok(false) };
        // he is told what he has to do all the same, and nobody takes the screen from another request for that
        if self.lock_check(false).await? || !self.seat.takes_if_free() {
            return Ok(false);
        }
        match self.call_bridge(BridgeOp::Open { bundle_id, link: None }).await {
            Ok(BridgeReply::Pid { .. }) => Ok(true),
            Ok(_) => Ok(false),
            Err(_) => Err(Broken::Off),
        }
    }

    fn has_word(&self) -> bool {
        !self.pending.is_empty() || !self.incoming.is_empty()
    }

    fn has_stopped(&self, _job: &str) -> bool {
        self.is_stopped()
    }

    async fn look(&mut self) -> Option<Screen> {
        match self.call_bridge(BridgeOp::ReadFront { skeleton: Default::default(), asks_for_code: false, until: Until::Now }).await {
            Ok(BridgeReply::Screen { screen, .. }) => Some(screen),
            _ => None,
        }
    }

    fn ask_whether_done(&mut self, _job: &Job, _gate: &Gate, _screen: &Screen) {
        // Nobody at the phone looks at its screen to tell whether the owner is done. He says so with the button on the card.
    }

    fn verdict(&mut self) -> Option<Verdict> {
        // Nobody looks; the owner says it by the button on the card.
        None
    }

    fn show(&mut self, job: &Job, card: Option<&Inquiry>) {
        if !self.is_heard {
            return;
        }
        self.tell(ToApp::Job { job: Some(JobLine::of(job, card.map(job::on_his_word))) });
    }

    fn conclude(&mut self, job: &Job, text: &str, has_worked: bool) {
        self.result = Some((text.to_owned(), has_worked));
        // as on the Mac: the job card goes on without the job, then the last line
        if self.is_heard {
            self.tell(ToApp::Job { job: Some(JobLine::of(job, None)) });
        }
    }
}
