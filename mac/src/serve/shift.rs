//! The service at work on a job: what the runner needs of the phone, of Claude and of the app. Between two parts it goes
//! back to listening, so the owner can say something else at any time.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use jiff::civil::DateTime;
use tokio::sync::oneshot::{self, error::TryRecvError};
use tracing::{info, warn};

use super::remember;
use super::appointment::TIME_TO_SAY_IT;
use super::talk::{Guess, judge};
use super::work::{Begun, Share, Unproven, Wish};
use super::{BROKE_OFF, ServeError, Service, now};
use crate::afar::{self, Reach};
use crate::agent::{self, AgentError, Outcome, Proof, Report};
use crate::brain::BrainError;
use crate::bridge::Pump;
use crate::companion::{Companion, FromApp, JobLine, ToApp};
use crate::core::catalog::Catalog;
use crate::core::inquiry::Inquiry;
use crate::core::job::{self, End, Gate, Job, Need, State};
use crate::core::narrate::Doing;
use crate::core::order::Order;
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::handover::{self, Reply, Verdict};
use crate::here::STOPPED;
use crate::jobs::{self, Broken, Crew};
use crate::language::{Both, both};
use crate::phone::{Phone, PhoneError};
use crate::ports::Device;
use crate::store::{Keep, StoreError};

/// Our app answers an order it knows at once, and one it has to carry out soon.
const TIME_TO_REPEAT: Duration = Duration::from_secs(8);

/// So much of a request is said when it is taken up again.
const MOST_LETTERS: usize = 60;

/// Of a job that broke off and is not spoken of any more (`Runner::take_up`).
const HALF_DONE: Both = both("Yarım kaldı. Yeniden istersen kaldığım yerden sürdürürüm.", "This is only half done. Ask for it again and I'll go on where I left off.");

const NO_TRACE: Both = both("Bu işin kaydı bende kalmamış, ne olduğunu bilmiyorum.", "I have no record of this any more, so I don't know what came of it.");

pub fn fresh_id() -> String {
    format!("{:016x}", rand::random::<u64>())
}

/// What the app is told if it asks again for something this Mac was doing when it stopped, and that cannot be undone. Several may have been under way.
pub fn left_over(jobs: &dyn Keep) -> Vec<Begun> {
    let told = |job: &Job| {
        let entry = job.ledger.iter().rfind(|entry| entry.is_open());
        let text = entry.map_or_else(|| BROKE_OFF.into(), |entry| say!("Mac'in yarıda durdu. Bunu yapmış olabilirim, bir daha yapmadım: {}.", "Your Mac stopped halfway. I may have done this, so I didn't do it again: {}.", entry.title()));
        Begun { id: job.id.clone(), result: ToApp::Failed { text } }
    };
    jobs.all().iter().filter(|job| job.parts.is_empty() && job.end.is_none() && !job.id.starts_with(super::appointment::PLAN_ID)).map(told).collect()
}

/// Whether this was his, for the memory and for the next request. What nobody called for was only if something came of it: whoever thinks
/// says with an empty no that it was not said to him (`prompt::NOT_CALLED`), and he may be stopped before he can. After a phrase only that no counts.
pub(super) fn was_for_us(wish: &Wish<'_>, by_phrase: bool, result: &ToApp) -> bool {
    let is_refused = by_phrase && matches!(result, ToApp::Failed { text } if text.is_empty());
    wish.is_watched && ((wish.is_called && !is_refused) || matches!(result, ToApp::Done { text } | ToApp::Answer { text } if !text.is_empty()))
}

/// Whether this may have done what broke off before, in other words. A question that was answered has not, and nor has what did not work.
fn may_have_done_it(wish: &Wish<'_>, report: Option<&Report>) -> bool {
    wish.is_watched && report.is_some_and(|report| matches!(report.outcome, Outcome::Done(_) | Outcome::Parts(_) | Outcome::Needs(_)))
}

/// "Devam et" after an answer may be about that answer. `has_heard`: there is one in this talk.
pub(super) fn is_about_the_answer(said: &str, has_heard: bool) -> bool {
    has_heard && job::goes_on(said) && !fold(said).contains(" yerden ")
}

/// Whether something the owner says while the service is busy counts afterwards as well. Everything else was about something
/// that is over by then.
pub fn comes_next(message: &FromApp) -> bool {
    matches!(message, FromApp::Task { .. } | FromApp::Stop { .. } | FromApp::Unplan { .. } | FromApp::PausePlan { .. } | FromApp::RunPlan { .. } | FromApp::Settings { .. } | FromApp::Answered { .. })
}

/// Whether what is being done makes way for it. What the phone has done by itself, or a plan taken off the list, is only noted afterwards.
pub fn ends_the_work(message: &FromApp) -> bool {
    comes_next(message) && !matches!(message, FromApp::Unplan { .. } | FromApp::PausePlan { .. } | FromApp::RunPlan { .. } | FromApp::Answered { .. })
}

/// The same while somebody only looks whether the owner is done: then his yes or no is about the call that is open.
fn counts_while_he_is_called(message: &FromApp) -> bool {
    comes_next(message) || matches!(message, FromApp::Consent { .. })
}

/// What the phone sends while the Mac is busy. A memory or brain change waits for its page, and what must come next
/// or is about the way to the phone waits in `put_off`, as `work.rs` does.
pub(super) fn put_aside(message: FromApp, put_off: &mut VecDeque<FromApp>, memory: &mut Vec<crate::core::page::Correction>, brain: &mut Vec<crate::brains::Wish>, counts: impl Fn(&FromApp) -> bool) {
    match message {
        FromApp::Memory { correction } => memory.push(correction),
        FromApp::Brain { wish } => brain.push(wish),
        // it says itself which request or job it is about
        message @ (FromApp::Say { .. } | FromApp::Consent { id: Some(_), .. }) => put_off.push_back(message),
        message if counts(&message) || matches!(message, FromApp::Local { .. } | FromApp::Place { .. } | FromApp::HasLetGo { .. } | FromApp::Took(_) | FromApp::Keeps { .. }) => put_off.push_back(message),
        _ => {}
    }
}

impl Service {
    /// Does what the owner wants and returns what to tell him. `None`: it takes several parts, or his own hand, and goes on
    /// as a job, which tells by itself.
    pub(super) async fn fulfil(&mut self, wish: Wish<'_>, guess: Option<Guess>, mut reach: Reach<'_>, catalog: &Catalog, app: Option<&mut Companion>) -> Result<Option<ToApp>, ServeError> {
        if wish.is_watched {
            // he has it in his hand
            self.opened = None;
        }
        // the owner planned what is planned; whoever speaks to a locked phone may be somebody else
        let is_refused = wish.is_watched && !self.choices.now().opens_when_asked && reach.is_locked().await?;
        let answer = match is_refused {
            true => Some(ToApp::Failed { text: say!("Telefon kilitli. Kilidini açıp yeniden söyle.", "The phone is locked. Unlock it and tell me again.") }),
            false if wish.is_watched && wish.attachment.is_none() => match self.take_up(&wish, matches!(reach, Reach::Afar))? {
                Some(text) => Some(ToApp::Done { text }),
                // a card is answered where it stands, and what he asks for in a chat may mean anything else
                None if self.talk.chat.is_some() => None,
                None => match self.runner.hear(&mut self.jobs, wish.words, now())? {
                    Some(text) => Some(ToApp::Done { text: text.to_owned() }),
                    None => self.hear_while_called(wish.words, catalog).await?,
                },
            },
            false => None,
        };
        if answer.is_some() {
            self.forget(guess);
            return Ok(answer);
        }
        // what he says about the memory itself no model has a part in
        if wish.is_watched
            && wish.is_called
            && wish.attachment.is_none()
            && let Some(command) = self.keeper.command(wish.words, now().date())
        {
            self.forget(guess);
            return match self.open_up(&mut reach).await? {
                Ok(()) => self.obey(command, wish.id, reach, app).await.map(Some),
                Err(why) => Ok(Some(ToApp::Failed { text: why.into() })),
            };
        }
        // most of what is done without a thought is done on the screen, but another app is opened by ours
        if matches!(reach, Reach::Afar) && wish.is_called && wish.attachment.is_none() && self.known(wish.request, catalog, wish.recent(&self.talk)).is_some_and(|known| !afar::work_without_screen(&known.lines)) {
            self.forget(guess);
            return Ok(Some(ToApp::Failed { text: afar::FOR_OWNER.into() }));
        }
        self.runner.make_way(&mut self.jobs)?;
        self.approved.clear();
        let added = agent::Additions::default();
        // once it is done he may not be speaking of that any more
        let (is_in_talk, chat) = (wish.recent(&self.talk).is_some() || wish.attachment.is_some(), self.talk.chat.clone());
        let outcome = self.work(&wish, &added, guess, &mut reach, catalog, app).await?;
        let added = added.into_text();
        let words = if added.is_empty() { None } else { Some(format!("{}{added}", wish.words)) };
        let wish = Wish { words: words.as_deref().unwrap_or(wish.words), ..wish };
        let (way, approved) = (outcome.as_ref().map(|report| report.way.clone()).unwrap_or_default(), std::mem::take(&mut self.approved));
        if let Some((before, trail)) = self.broke.take() {
            let job = Job { is_in_talk, chat, ..jobs::broken_off(&self.jobs, wish.id, wish.words, &before, &trail, now()) };
            info!("the phone went away, and this goes on when it is back");
            self.runner.give_way(&mut self.jobs, now())?;
            jobs::save(&mut self.jobs, job)?;
            self.last = None;
            self.talk.start_over();
            return Ok(None);
        }
        // what broke off before may be just what he has asked for now, in other words
        if may_have_done_it(&wish, outcome.as_ref().ok()) {
            self.runner.give_way(&mut self.jobs, now())?;
        }
        let made = |report: &Report| jobs::made_of(&self.jobs, wish.id, wish.words, !wish.is_watched, &report.outcome, now()).map(|job| Job { is_in_talk, chat: chat.clone(), ..job });
        let Some(mut job) = outcome.as_ref().ok().and_then(made) else {
            self.runner.step_aside(now());
            // if it was stopped or whoever thinks was not there, nobody knows whether something that he has not called for was for us
            let is_judged = wish.is_called || outcome.as_ref().is_ok_and(|report| !matches!(report.outcome, Outcome::Stopped));
            let result = self.told(outcome)?;
            // what was not said to us has no answer
            if wish.is_talk()
                && is_judged
                && let ToApp::Done { text } | ToApp::Answer { text } | ToApp::Failed { text } = &result
            {
                self.talk.lately.heard(wish.words, text, Instant::now());
            }
            self.hear(&wish, &result, &way, approved);
            return Ok(Some(result));
        };
        // A plan waiting for his answer resumes the task. Its original words stay in the book for consent.
        if !wish.is_watched && matches!(&outcome, Ok(Report { outcome: Outcome::Needs(_), .. })) {
            job.parts.iter_mut().for_each(|part| part.goal = wish.request.to_owned());
        }
        // it became a job, so it was a request
        self.hear(&Wish { is_called: true, ..wish }, &ToApp::Done { text: String::new() }, &way, approved);
        info!(parts = job.parts.len(), "a job");
        jobs::save(&mut self.jobs, job)?;
        self.last = None;
        self.runner.turns_to(wish.id);
        // the next request is not about its parts
        self.talk.start_over();
        Ok(None)
    }

    /// What nobody called for may be about something in the room.
    fn take_up(&mut self, wish: &Wish<'_>, is_afar: bool) -> Result<Option<String>, StoreError> {
        if !wish.is_called || is_about_the_answer(wish.words, self.talk.just_now().is_some()) {
            return Ok(None);
        }
        // what he says in the middle of a talk is about that, and "evet" says nowhere by itself what it is about
        let leans_on_a_talk = wish.recent(&self.talk).is_some() || Need::Answer.answer(wish.words).is_some();
        let chat = self.talk.chat.as_deref();
        let is_meant = |job: &Job| !(leans_on_a_talk && job.is_of_another_talk(chat));
        let Some(words) = self.runner.take_up(&mut self.jobs, wish.words, is_meant, now())? else { return Ok(None) };
        info!("what broke off is taken up again");
        let words: String = words.chars().take(MOST_LETTERS).collect();
        Ok(Some(if is_afar { afar::GOES_ON_LATER.into() } else { say!("Kaldığım yerden devam ediyorum: {words}", "Going on where I left off: {words}") }))
    }

    /// He says something while he is called to do something himself. Whether that is about it no list of words can tell.
    async fn hear_while_called(&mut self, said: &str, catalog: &Catalog) -> Result<Option<ToApp>, StoreError> {
        let Some(gate) = self.runner.open_gate(&self.jobs).cloned() else { return Ok(None) };
        // what is known word for word is a request of its own
        if self.known(said, catalog, self.talk.just_now()).is_some() {
            return Ok(None);
        }
        Ok(match handover::understand(&self.talk.thinker, &gate, said).await {
            Some(Reply::Other) => None,
            Some(reply @ (Reply::Done | Reply::Stop)) => {
                self.runner.answer(&mut self.jobs, reply == Reply::Done, now())?;
                Some(ToApp::Done { text: say!("Tamam.", "OK.") })
            }
            Some(Reply::Later) => Some(ToApp::Done { text: say!("Bekliyorum.", "I'll wait.") }),
            None => Some(ToApp::Failed { text: say!("Seni anlayamadım. Bitince “devam” de.", "I didn't understand you. Say “continue” when you're done.") }),
        })
    }

    /// What he said is for the memory. What was planned he said long ago, and what came of something added is full of that.
    fn hear(&mut self, wish: &Wish<'_>, result: &ToApp, way: &[String], approved: Vec<String>) {
        if wish.attachment.is_none() && was_for_us(wish, wish.by_phrase(&self.talk), result) {
            self.keeper.hear(remember::turn(wish.words, result, way, approved), now().date());
        }
    }

    /// Whether this is being done, was done last, or is not wanted any more.
    pub(super) fn is_begun(&self, id: &str) -> bool {
        let is_job = jobs::find(&self.jobs, id).is_some_and(|job| !job.parts.is_empty() || job.end.is_some());
        is_job || self.last.as_ref().is_some_and(|last| last.id == id) || self.put_off.contains(&FromApp::Stop { id: id.to_owned() })
    }

    /// Claude did not answer, so nobody asks the same process again.
    pub(super) fn ask_anew(&mut self) {
        self.talk.renew();
        self.judge = judge(&self.talk.thinker);
    }

    pub(super) fn has_work(&self, is_heard: bool) -> bool {
        self.goes_on_with(is_heard).is_some()
    }

    /// The number of the job for which there is something to do now.
    pub(super) fn goes_on_with(&self, is_heard: bool) -> Option<String> {
        self.runner.goes_on_with(&self.jobs, &self.last_app, is_heard, now()).filter(|_| !self.choices.now().works_alone)
    }

    /// Does the next part of a job.
    pub(super) async fn go_on(&mut self, reach: Reach<'_>, catalog: &Catalog, app: Option<&mut Companion>) -> Result<(), ServeError> {
        let mut runner = std::mem::take(&mut self.runner);
        let mut shift = Shift { service: self, reach, catalog, app };
        let result = runner.go_on(&mut shift).await;
        shift.service.runner = runner;
        shift.service.finish_plans(shift.app.as_deref())?;
        self.settle_lesson()?;
        self.opened = self.opened.map(|_| Instant::now());
        Ok(result?)
    }

    /// Learns from the part that was just done, now that it was looked for what came of it. Where that is still open nobody learns anything.
    fn settle_lesson(&mut self) -> Result<(), StoreError> {
        let Some(Unproven { job, part, said, pattern, report }) = self.unproven.take() else { return Ok(()) };
        let end = jobs::find(&self.jobs, &job).and_then(|job| job.part(part)).map(|part| (part.state.clone(), part.tries));
        match (end, pattern) {
            (Some((State::Proven, _)), pattern) => {
                let heard = self.talk.just_now().map(|(_, heard)| heard.to_owned());
                self.draw_lesson(&said, pattern.as_deref(), &report, true, heard.as_deref())
            }
            // its proof was not there, whatever the habit said
            (Some((State::Waiting | State::Failed { .. }, 1..)), Some(pattern)) => self.habits.use_one(&pattern, false, now()),
            _ => Ok(()),
        }
    }

    /// Everything that can be done now, for planned work, before the phone goes back to sleep. How it ended is told only if
    /// that `is_heard`.
    pub(super) async fn carry_on(&mut self, is_heard: bool, mut reach: Reach<'_>, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<(), ServeError> {
        while self.put_off.is_empty() && self.has_work(is_heard) {
            self.go_on(reach.again(), catalog, app.as_deref_mut()).await?;
        }
        Ok(())
    }

    /// A phone that was opened for a job is locked again when nothing more can be done for a while.
    pub(super) async fn lock_again(&mut self, phone: &mut Phone, is_heard: bool) -> Result<(), PhoneError> {
        if self.opened.is_none_or(|last| last.elapsed() < TIME_TO_SAY_IT) || self.has_work(is_heard) {
            return Ok(());
        }
        self.opened = None;
        if phone.is_locked().await? { Ok(()) } else { phone.lock().await }
    }

    /// Looks whether the owner has done what a job waits for.
    pub(super) async fn watch(&mut self, reach: Reach<'_>, catalog: &Catalog, app: Option<&mut Companion>) -> Result<(), ServeError> {
        let mut runner = std::mem::take(&mut self.runner);
        let result = runner.watch(&mut Shift { service: self, reach, catalog, app }).await;
        self.runner = runner;
        Ok(result?)
    }

    /// The app has the result, so it will not ask again for a plain request.
    pub(super) fn put_away(&mut self, id: &str) -> Result<(), StoreError> {
        if jobs::find(&self.jobs, id).is_none_or(|job| !job.parts.is_empty() || job.end.is_some()) {
            return Ok(());
        }
        match self.last.as_ref().filter(|last| last.id == id).map(|last| &last.result) {
            Some(ToApp::Done { text } | ToApp::Answer { text }) => jobs::end(&mut self.jobs, id, text, true),
            Some(ToApp::Failed { text }) => jobs::end(&mut self.jobs, id, text, false),
            _ => jobs::remove(&mut self.jobs, id),
        }
    }

    /// The app asks for something that is over: it has not heard how it ended, or has forgotten it.
    pub(super) fn recall(&mut self, id: &str) {
        if let Some(End { text, has_worked }) = jobs::find(&self.jobs, id).and_then(|job| job.end.clone()) {
            self.last = Some(Begun { id: id.to_owned(), result: ending(text, has_worked) });
        }
    }

    /// Tells what came of the last request, again as well: an app that has heard it already does not listen.
    pub(super) fn tell_last(&mut self, app: Option<&Companion>) {
        if let (Some(app), Some(last)) = (app, &self.last) {
            self.told_at = Some(Instant::now());
            app.send_about(&last.id, last.result.clone());
        }
    }

    /// Out of reach nothing goes on. He reads that where the steps stand; it is no result, and nobody says it aloud.
    pub(super) fn say_that_it_waits(&self, app: Option<&Companion>) {
        let Some(app) = app.filter(|_| self.is_afar) else { return };
        // an app from before shows one of them
        let most = if self.beside.tells_them_apart() { usize::MAX } else { 1 };
        for job in self.jobs.all().iter().rev().filter(|job| stands(job)).take(most) {
            app.send_about(&job.id, ToApp::Working { text: say!("Telefona ulaşınca kaldığım yerden devam ederim", "I'll go on where I left off once I reach the phone"), doing: Doing::Waiting });
        }
    }

    /// Shows the app what there is to do, also that there is nothing any more.
    pub(super) fn show_job(&mut self, app: Option<&Companion>) {
        // out of reach a job stands still, and the app says so by itself
        let Some(app) = app.filter(|_| !self.is_afar) else { return };
        let mut standing: Vec<Job> = self.jobs.all().iter().filter(|job| stands(job)).cloned().collect();
        if !self.beside.tells_them_apart() {
            let called = self.runner.open_call(&self.jobs).map(|(job, card)| (job.clone(), Some(card)));
            return match called.or_else(|| Some((standing.pop()?, None))) {
                Some((job, card)) => self.tell_job(app, &job, card),
                None => app.send(ToApp::Job { job: None }),
            };
        }
        for id in std::mem::take(&mut self.beside.shown).into_iter().filter(|id| standing.iter().all(|job| job.id != *id)) {
            app.send_about(&id, self.end_of(&id, STOPPED));
        }
        for job in &standing {
            self.tell_job(app, job, self.card_of(job));
        }
        if standing.is_empty() && !self.beside.shows_a_job() {
            app.send(ToApp::Job { job: None });
        }
    }

    /// The app has these jobs before it, perhaps since before this Mac was started anew. Of each it hears how far that is, or how it ended.
    pub(super) fn tell_of_jobs(&mut self, ids: &[String], app: Option<&Companion>) {
        let Some(app) = app else { return };
        // a request beside may just have left one of them
        self.jobs.look_again();
        for id in ids {
            if self.beside.tells_again(id) {
                continue;
            }
            match jobs::find(&self.jobs, id).filter(|job| stands(job)).cloned() {
                Some(job) => self.tell_job(app, &job, self.card_of(&job)),
                None => app.send_about(id, self.end_of(id, NO_TRACE)),
            }
        }
    }

    /// The card with which it stands before him. It may wait for him there before he is called for it, and until then nobody looks whether he is done.
    fn card_of(&self, job: &Job) -> Option<Inquiry> {
        match self.runner.open_call(&self.jobs) {
            Some((open, card)) if open.id == job.id => Some(card),
            _ => job.cards().next().map(|(_, gate)| job::on_his_word(&gate.card)),
        }
    }

    /// How far a job is. An app that keeps several has each of them with its request, so the line says which one it is about.
    fn tell_job(&mut self, app: &Companion, job: &Job, card: Option<Inquiry>) {
        let line = ToApp::Job { job: Some(JobLine::of(job, card)) };
        if !self.beside.tells_them_apart() {
            return app.send(line);
        }
        self.beside.shown.insert(job.id.clone());
        app.send_about(&job.id, line);
    }

    /// What has become of a job that does not stand there any more. That was told when it was over, but perhaps to nobody, and an app that has heard it does not listen. `gone`: if the book knows nothing of it.
    fn end_of(&self, id: &str, gone: Both) -> ToApp {
        match jobs::find(&self.jobs, id) {
            Some(Job { end: Some(End { text, has_worked }), .. }) => ending(text.clone(), *has_worked),
            Some(_) => ToApp::Failed { text: HALF_DONE.into() },
            None => ToApp::Failed { text: gone.into() },
        }
    }
}

/// Whether he sees it as one that goes on or waits for him.
fn stands(job: &Job) -> bool {
    !job.parts.is_empty() && !job.is_quiet()
}

fn ending(text: String, has_worked: bool) -> ToApp {
    if has_worked { ToApp::Done { text } } else { ToApp::Failed { text } }
}

struct Shift<'a> {
    service: &'a mut Service,
    reach: Reach<'a>,
    catalog: &'a Catalog,
    app: Option<&'a mut Companion>,
}

/// Has the phone that does everything by itself do something, over the app that is on the line. `None`: it hung up.
async fn through<T>(pump: &mut Pump, app: Option<&mut Companion>, service: &mut Service, counts: impl Fn(&FromApp) -> bool, work: impl Future<Output = T>) -> Option<T> {
    let app = app?;
    tokio::pin!(work);
    loop {
        tokio::select! {
            biased;
            done = &mut work => return Some(done),
            (id, op) = pump.next() => app.send(ToApp::Bridge { id, op }),
            message = app.incoming.recv() => match message? {
                FromApp::BridgeResult { id, reply } => pump.answer(id, *reply),
                message => put_aside(message, &mut service.put_off, &mut service.keeper.postponed, &mut service.brains.postponed, &counts),
            },
        }
    }
}

impl Shift<'_> {
    /// Why it does not go on, for an owner who is looking at the steps.
    fn explain(&self, job: &str, why: String) {
        if let Some(app) = &self.app {
            app.send_about(job, ToApp::Working { text: why, doing: Doing::Waiting });
        }
    }

    async fn work(&mut self, wish: &Wish<'_>) -> Result<Outcome, Broken> {
        // he asked for this on an open phone or planned it, so it may be opened for the rest of it, too
        let was_locked = self.reach.is_locked().await.map_err(|_| Broken::Off)?;
        if self.service.open_up(&mut self.reach).await.map_err(|_| Broken::Off)?.is_err() {
            self.explain(wish.id, say!("Telefonun kilidini açınca devam ederim", "I'll go on once you unlock the phone"));
            return Err(Broken::NotNow);
        }
        if was_locked {
            self.service.opened = Some(Instant::now());
        }
        let result = match self.service.work(wish, &agent::Additions::default(), None, &mut self.reach, self.catalog, self.app.as_deref_mut()).await {
            Ok(result) => result,
            Err(ServeError::Store(error)) => return Err(error.into()),
            Err(ServeError::Brain(error)) => Err(error.into()),
            Err(error) => {
                warn!(%error, "a part broke off");
                return Err(Broken::Off);
            }
        };
        let not_now = |error: BrainError| {
            warn!(%error, "claude failed");
            Broken::NotNow
        };
        match result {
            Ok(Report { outcome: Outcome::Stopped, .. }) => {
                self.service.talk.start_over();
                Err(Broken::PutOff)
            }
            Ok(report) => {
                // the next part gets a Claude that knows nothing of this one, warmed up while this part is being proven
                if report.thoughts > 0 { self.service.talk.start_over() } else { self.service.talk.last_used = None }
                Ok(report.outcome)
            }
            Err(AgentError::Store(error)) => Err(error.into()),
            Err(AgentError::Brain(error)) => {
                self.explain(wish.id, say!("{} Sonra devam ederim.", "{} I'll go on after that.", self.service.why_silent(&error)));
                self.service.ask_anew();
                Err(not_now(error))
            }
            Err(error) => {
                warn!(%error, "a part broke off");
                Err(Broken::Off)
            }
        }
    }
}

impl Crew for Shift<'_> {
    fn jobs(&mut self) -> &mut dyn Keep {
        &mut self.service.jobs
    }

    fn now(&self) -> DateTime {
        now()
    }

    fn app(&self) -> String {
        self.service.last_app.clone()
    }

    fn is_heard(&self) -> bool {
        self.app.is_some()
    }

    async fn act(&mut self, job: &Job, number: usize) -> Result<Outcome, Broken> {
        self.service.last_app = job.part(number).map(|part| part.app.clone()).unwrap_or_default();
        let (request, alone) = (job.brief(number), job.alone(number, now()));
        self.work(&Wish { id: &job.id, is_watched: !job.is_planned, request: &request, words: &job.words, is_called: true, page: None, attachment: None, share: Some(Share { part: number, proof: None, alone: alone.as_ref() }) }).await
    }

    async fn check(&mut self, job: &Job, number: usize) -> Result<bool, Broken> {
        let Some(proof) = Proof::of(job, number) else { return Ok(false) };
        let (request, start) = (proof.request(), Instant::now());
        // there is nothing to ask the owner when somebody only looks
        let outcome = self.work(&Wish { id: &job.id, is_watched: false, request: &request, words: &job.words, is_called: true, page: None, attachment: None, share: Some(Share { part: number, proof: Some(&proof), alone: None }) }).await?;
        let is_seen = matches!(outcome, Outcome::Done(_));
        info!(part = number, is_seen, ms = start.elapsed().as_secs_f64() * 1000.0, "looked for its proof");
        Ok(is_seen)
    }

    async fn repeat(&mut self, key: &str, order: &Order) -> Option<Result<String, String>> {
        let app = self.app.as_deref_mut()?;
        app.send(ToApp::Order { id: key.to_owned(), order: order.clone() });
        let answer = async {
            loop {
                match app.incoming.recv().await? {
                    FromApp::Did { id, receipt } if id == key => return receipt.answer(true),
                    message => put_aside(message, &mut self.service.put_off, &mut self.service.keeper.postponed, &mut self.service.brains.postponed, comes_next),
                }
            }
        };
        tokio::time::timeout(TIME_TO_REPEAT, answer).await.ok().flatten()
    }

    fn has_word(&self) -> bool {
        !self.service.put_off.is_empty() || self.app.as_ref().is_some_and(|app| !app.incoming.is_empty())
    }

    fn has_stopped(&self, job: &str) -> bool {
        self.service.put_off.contains(&FromApp::Stop { id: job.to_owned() })
    }

    async fn lead_to(&mut self, gate: &Gate) -> Result<bool, Broken> {
        let app = gate.apps.first();
        match &mut self.reach {
            Reach::Here(phone) => {
                phone.let_go();
                match app {
                    // on a locked phone he finds it when he comes
                    Some(bundle_id) if !phone.is_locked().await.unwrap_or(true) => phone.open(bundle_id, None).await.map(|_| true).map_err(|_| Broken::Off),
                    _ => Ok(false),
                }
            }
            Reach::Bridge(device, pump) => {
                device.let_go();
                let Some(bundle_id) = app else { return Ok(false) };
                let opened = through(pump, self.app.as_deref_mut(), self.service, comes_next, device.open(bundle_id, None)).await;
                opened.and_then(Result::ok).map(|_| true).ok_or(Broken::Off)
            }
            Reach::Afar => Err(Broken::Off),
        }
    }

    async fn look(&mut self) -> Option<Screen> {
        match &mut self.reach {
            Reach::Here(phone) => {
                if !phone.eyes().is_open() {
                    phone.reopen_eyes().await.ok()?;
                }
                agent::read(*phone, "", &Screen::default()).await.ok()
            }
            Reach::Bridge(device, pump) => through(pump, self.app.as_deref_mut(), self.service, counts_while_he_is_called, device.read_front("", &Screen::default())).await?.ok(),
            Reach::Afar => None,
        }
    }

    fn ask_whether_done(&mut self, job: &Job, gate: &Gate, screen: &Screen) {
        self.service.verdict = Some(handover::look_meanwhile(&self.service.talk.thinker, &job.words, gate, screen));
    }

    fn verdict(&mut self) -> Option<Verdict> {
        let told = self.service.verdict.as_mut().map(oneshot::Receiver::try_recv);
        match told {
            Some(Err(TryRecvError::Empty)) => None,
            Some(Ok(verdict)) => Some(verdict),
            Some(Err(TryRecvError::Closed)) | None => Some(Verdict::Unknown),
        }
    }

    fn show(&mut self, job: &Job, card: Option<&Inquiry>) {
        if let Some(app) = self.app.as_deref() {
            self.service.tell_job(app, job, card.cloned());
        }
    }

    fn conclude(&mut self, job: &Job, text: &str, has_worked: bool) {
        info!(parts = job.parts.len(), has_worked, "a job is over");
        if !job.is_planned {
            self.service.talk.lately.heard(&job.words, text, Instant::now());
        }
        self.service.last = Some(Begun { id: job.id.clone(), result: ending(text.to_owned(), has_worked) });
        // an app that has not seen this one yet would not know what it is about
        self.show(job, None);
        self.service.tell_last(self.app.as_deref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_and_brain_changes_are_put_off_while_the_mac_is_busy() {
        use crate::brains::Wish;
        use crate::core::page::Correction;
        use crate::core::provider::Provider;

        let mut put_off = VecDeque::new();
        let (mut memory, mut brain) = (Vec::new(), Vec::new());
        let correction = Correction::ForgetEverything;
        let wish = Wish::DropKey { provider: Provider::OpenAi };
        put_aside(FromApp::Memory { correction: correction.clone() }, &mut put_off, &mut memory, &mut brain, comes_next);
        put_aside(FromApp::Brain { wish: wish.clone() }, &mut put_off, &mut memory, &mut brain, comes_next);
        assert_eq!(memory, [correction]);
        assert_eq!(brain, [wish]);
        assert_eq!(put_off.len(), 0);
        put_aside(FromApp::HasLetGo { is_done: true }, &mut put_off, &mut memory, &mut brain, comes_next);
        assert!(matches!(put_off.pop_back(), Some(FromApp::HasLetGo { .. })), "or it would be waited for in vain");
        put_aside(FromApp::Local { ready: false, is_outside: false, apps: Vec::new() }, &mut put_off, &mut memory, &mut brain, comes_next);
        put_aside(FromApp::Place { address: std::net::Ipv4Addr::new(100, 64, 0, 42), port: None }, &mut put_off, &mut memory, &mut brain, comes_next);
        assert_eq!(put_off.len(), 2);
    }

    /// He answers the card of one job while this Mac waits for a receipt of another one.
    #[test]
    fn what_is_about_another_request_is_heard_afterwards() {
        let says = [
            FromApp::Consent { about: "Göndereyim mi?".into(), is_given: true, words: None, id: Some("other".into()) },
            FromApp::Say { id: "other".into(), text: "ama yarın".into() },
        ];
        let (mut put_off, mut memory, mut brain) = (VecDeque::new(), Vec::new(), Vec::new());
        says.iter().for_each(|message| put_aside(message.clone(), &mut put_off, &mut memory, &mut brain, comes_next));
        assert_eq!(put_off, says);
        // an app from before says it of whatever is at hand, and that is over by then
        put_aside(FromApp::Consent { about: "Göndereyim mi?".into(), is_given: true, words: None, id: None }, &mut put_off, &mut memory, &mut brain, comes_next);
        assert_eq!(put_off.len(), 2);
    }

    #[test]
    fn what_the_phone_did_meanwhile_is_heard_afterwards_and_stops_nothing() {
        for has_changed in [true, false] {
            let answered = FromApp::Answered { has_changed, words: "saat kaç".into(), answer: "On dört otuz.".into(), ago: 0 };
            assert!(comes_next(&answered) && !ends_the_work(&answered));
        }
        assert!(ends_the_work(&FromApp::Stop { id: "1".into() }));
    }
}
