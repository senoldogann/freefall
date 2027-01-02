//! What is the same whether the phone is at hand or out of reach: what the app tells that needs no screen, and what comes from
//! within this Mac while nobody waits for it.

use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tracing::info;

use super::known::Lesson;
use super::talk::Guess;
use super::{ServeError, Service, now};
use crate::brain::Brain;
use crate::brains::{self, Brains};
use crate::companion::{Companion, FromApp, ToApp};
use crate::core::account::SignIn;
use crate::core::lesson::Stretch;
use crate::keeper::{Found, Keeper};
use crate::{jobs, recount};

/// What comes from within this Mac.
pub(super) enum Within {
    /// The conversations had something to say about the owner.
    Found(Found),
    Lesson(Lesson),
    Brains(brains::News),
    SignIn(SignIn),
}

/// The next of it. Nothing is lost if somebody stops waiting.
pub(super) async fn within(keeper: &mut Keeper, lessons: &mut mpsc::UnboundedReceiver<Lesson>, brains: &mut Brains, sign_ins: &mut mpsc::UnboundedReceiver<SignIn>) -> Within {
    tokio::select! {
        Some(found) = keeper.found() => Within::Found(found),
        Some(lesson) = lessons.recv() => Within::Lesson(lesson),
        Some(news) = brains.news() => Within::Brains(news),
        Some(sign_in) = sign_ins.recv() => Within::SignIn(sign_in),
        else => std::future::pending().await,
    }
}

impl Service {
    pub(super) fn take_in(&mut self, news: Within, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<(), ServeError> {
        match news {
            Within::Found(found) => self.learn(&found, guess, app)?,
            Within::Lesson(Lesson::Others { pattern, others }) => {
                info!(others = others.len(), "other ways to say it learned");
                self.habits.rephrase(&pattern, &others)?;
            }
            Within::Lesson(Lesson::Habit { pattern, stretch: Stretch { lines, is_cut }, language }) => {
                info!(lines = lines.len(), is_cut, "habit learned");
                language.within(|| if is_cut { self.habits.learn_so_far(&pattern, lines, now()) } else { self.habits.learn(&pattern, lines, now()) })?;
                self.last_habit = Some((pattern, Instant::now()));
                self.show_memory(app);
            }
            Within::Brains(news) => {
                self.brains.take(news)?;
                self.show_brains(app);
            }
            Within::SignIn(sign_in) => {
                // whoever was asked before knows the last account only
                if self.meet(sign_in) {
                    guess.take();
                }
                self.show_notices(app);
            }
        }
        Ok(())
    }

    pub(super) async fn listen(&mut self, message: FromApp, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<Option<FromApp>, ServeError> {
        if let FromApp::Consent { about, words: Some(words), id, .. } = message {
            if self.is_open(&about, id.as_deref()) {
                let reply = match self.runner.open_gate(&self.jobs) {
                    Some(gate) => crate::handover::understand(&self.talk.thinker, gate, &words).await,
                    None => None,
                };
                self.runner.answer_in_words(&mut self.jobs, &about, &words, reply, now())?;
                self.opened = None;
            } else if let Some(id) = id {
                let gate = jobs::find(&self.jobs, &id).and_then(|job| job.gate(job.asked_in(&about)?)).filter(|gate| gate.need.is_by_hand());
                let reply = match gate {
                    Some(gate) => crate::handover::understand(&self.talk.thinker, gate, &words).await,
                    None => None,
                };
                let is_answered = jobs::answer_in_words(&mut self.jobs, &id, &about, &words, reply, now())?;
                self.goes_on_after(&id, is_answered);
            }
            self.show_job(app);
            return Ok(None);
        }
        self.heed(message, guess, app)
    }

    /// Whether this question stands before him, and is that of the job that he has answered.
    fn is_open(&self, about: &str, id: Option<&str>) -> bool {
        self.runner.belongs_to_open(&self.jobs, about) && id.is_none_or(|id| self.runner.open_call(&self.jobs).is_some_and(|(job, _)| job.id == id))
    }

    /// He has answered a card of this job, which stood before him in its chat while he was called for another one.
    fn goes_on_after(&mut self, id: &str, is_answered: bool) {
        if is_answered {
            self.opened = None;
            self.runner.turns_to(id);
        } else {
            info!("an answer to a question that is not open any more");
        }
    }

    /// What was put off comes one after the other. A request may have been begun beside since, and then that one has to hear it.
    pub(super) fn next_put_off(&mut self) -> Option<FromApp> {
        // A plan takes the service's seat. Leave room for answers to the requests holding it.
        while let Some(index) = self.put_off.iter().position(|message| !matches!(message, FromApp::RunPlan { .. }) || self.beside.is_free_for("")) {
            let message = self.put_off.remove(index)?;
            if let Some(mut message) = self.beside.lanes.hears(message) {
                self.add_what_came_after(&mut message);
                return Some(message);
            }
        }
        None
    }

    /// A request was put off, and what he has added to it stands behind it. It is begun with that.
    fn add_what_came_after(&mut self, message: &mut FromApp) {
        let FromApp::Task { id, text, .. } = message else { return };
        if self.is_begun(id) {
            return;
        }
        let beside = &mut self.beside;
        self.put_off.retain(|other| {
            let FromApp::Say { id: about, text: more } = other else { return true };
            // an app whose line broke asks once more for one that waits here already, and that is begun with what stands in the line
            if about == id && !beside.adds(id, more) {
                text.push_str(&format!("\n{more}"));
                beside.has_heard(id, 1);
            }
            about != id
        });
    }

    /// Does what the app tells, or hands it back if that is about the screen or a request.
    pub(super) fn heed(&mut self, message: FromApp, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<Option<FromApp>, ServeError> {
        self.recounter.heed(&message);
        match message {
            FromApp::Recount { id, request } => self.recount(id, request, app),
            // one that waits is begun with it. Between two parts of a job nobody is at it, and whoever does the next one reads it there
            FromApp::Say { id, text } => if !self.beside.adds(&id, &text) && jobs::hear_more(&mut self.jobs, &id, &text)? { self.beside.has_heard(&id, 1) },
            FromApp::Consent { words: Some(_), .. } => return Ok(Some(message)),
            FromApp::Consent { about, is_given, words: None, id } => {
                if self.is_open(&about, id.as_deref()) {
                    self.opened = None;
                    self.runner.answer(&mut self.jobs, is_given, now())?;
                } else {
                    let is_answered = match &id {
                        Some(id) => jobs::answer(&mut self.jobs, id, &about, is_given, now())?,
                        None => false,
                    };
                    self.goes_on_after(id.as_deref().unwrap_or_default(), is_answered);
                }
                self.show_job(app);
            }
            FromApp::Stop { id } => {
                self.beside.drops(&id);
                // nobody waits any more until he is done at the page of it
                self.beside.turns.lets_go_of(&id);
                self.runner.stop(&mut self.jobs, &id)?;
                // the app has ended that by itself
                self.beside.shown.remove(&id);
            }
            FromApp::Keeps { jobs } => self.tell_of_jobs(&jobs, app),
            FromApp::Note { text } => info!(text, "app note"),
            FromApp::Answered { has_changed, words, answer, ago } => {
                self.told_at = Some(Instant::now());
                if words.is_empty() {
                    // an older app does not say what it was, and what stands here is not the last thing any more
                    self.talk.lately.clear();
                }
                if let Some(at) = Instant::now().checked_sub(Duration::from_secs(ago.into())) {
                    self.talk.lately.heard(&words, &answer, at);
                }
                // what broke off may be just that, in other words
                if has_changed {
                    self.runner.give_way(&mut self.jobs, now())?;
                }
            }
            FromApp::Settings { settings } => {
                info!(mode = ?settings.mode, "settings");
                let is_another_language = settings.language != self.choices.now().language;
                self.change(settings)?;
                // it was greeted in the other one
                if is_another_language {
                    self.show_plans(app);
                    self.show_notices(app);
                    self.show_memory(app);
                }
            }
            FromApp::Unplan { id, task, since } => {
                self.plans.look_again()?;
                if self.plans.all().iter().any(|plan| plan.id == id && task.as_ref().is_none_or(|task| plan.task == *task) && since.is_none_or(|since| plan.since == since)) {
                    self.plans.remove(id)?;
                }
                self.show_plans(app);
            }
            FromApp::RunPlan { .. } if !self.beside.is_free_for("") => {
                if !self.put_off.contains(&message) {
                    self.put_off.push_back(message);
                }
            }
            FromApp::RunPlan { .. } => return Ok(Some(message)),
            FromApp::PausePlan { key, is_paused } => {
                self.plans.pause(&key, is_paused, now())?;
                self.show_plans(app);
            }
            FromApp::Reached { place, edge, ago } => {
                info!(ago, "he has arrived or left");
                // what is due by that is begun like what is due by the clock
                self.plans.reach(&place, edge, now().saturating_sub(jiff::Span::new().seconds(i64::from(ago))))?;
                self.show_plans(app);
            }
            FromApp::Memory { correction } => self.correct(&correction, guess, app)?,
            FromApp::Brain { wish } => self.choose(wish, guess, app)?,
            FromApp::HasLetGo { is_done } => self.has_let_go(is_done)?,
            FromApp::Took(took) => self.go_on_joining(took, app)?,
            FromApp::Hello { .. } | FromApp::Proof { .. } | FromApp::Did { .. } | FromApp::Ping => {}
            FromApp::Task { .. } | FromApp::Hearing { .. } | FromApp::Listening | FromApp::StepAside | FromApp::Place { .. } | FromApp::Local { .. } | FromApp::BridgeResult { .. } => return Ok(Some(message)),
        }
        Ok(None)
    }

    /// Has the moments of a request named beside whatever else goes on. Nothing is begun while he speaks or something is under way, and the app names them itself then.
    fn recount(&mut self, id: String, request: recount::Told, app: Option<&Companion>) {
        let Some(app) = app.filter(|_| self.recounter.is_free() && self.beside.is_empty() && !self.has_work(true)) else { return };
        let mut brain = Brain::start(&self.talk.thinker, &recount::instructions());
        brain.keep_allowance(self.talk.current.allowance());
        let say = app.sayer();
        self.recounter.begin(async move {
            let moments = recount::recount(&mut brain, &request).await;
            say(&id, ToApp::Recounted { id: id.clone(), moments });
        });
    }

    /// Tells what came of the request with this number, and everything that it may have changed.
    pub(super) fn tell_all(&mut self, id: &str, app: Option<&Companion>) -> Result<(), ServeError> {
        self.tell_last(app);
        if app.is_some() {
            self.put_away(id)?;
        }
        self.show_all(app);
        Ok(())
    }

    /// Everything that a request may have changed.
    pub(super) fn show_all(&mut self, app: Option<&Companion>) {
        self.show_plans(app);
        self.show_memory(app);
        self.show_notices(app);
        self.show_job(app);
    }

    /// What had to wait while something was being done.
    pub(super) fn catch_up(&mut self, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<(), ServeError> {
        for wish in std::mem::take(&mut self.brains.postponed) {
            self.choose(wish, guess, app)?;
        }
        for correction in std::mem::take(&mut self.keeper.postponed) {
            self.correct(&correction, guess, app)?;
        }
        if self.keeper.tick(&mut self.habits, now())? {
            self.show_memory(app);
        }
        Ok(())
    }
}
