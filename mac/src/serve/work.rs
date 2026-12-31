//! One request from the owner's words to what came of it, with the app and the owner at hand while it is worked on.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};
use tracing::{info, warn};

use super::known::{From, Known};
use super::question::{OpenQuestion, expired};
use super::talk::{Guess, is_thought_about, judge};
use super::{BROKE_OFF, ServeError, Service, next, now, shift};
use crate::abilities;
use crate::afar::{Afar, Reach};
use crate::agent::{Agent, AgentError, Errand, Event, OrderReply, Outcome, Proof, Report, Start, Task};
use crate::brain::{self, BrainError};
use crate::bridge::{BridgeOp, Pump};
use crate::companion::{Companion, FromApp, ToApp};
use crate::consent::Consent;
use crate::core::action;
use crate::core::catalog::Catalog;
use crate::core::guard::{Limits, Mode};
use crate::core::habit::{self, Habit};
use crate::core::job::Alone;
use crate::core::order::{self, Order};
use crate::core::prompt;
use crate::core::precedent;
use crate::core::provider::Provider;
use crate::core::reason;
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::jobs::{self, Book, Trail};
use crate::language::{Both, both};
use crate::phone::{Phone, PhoneError, Unlocking};
use crate::ports::Device;
use crate::store;
use crate::web::Question;

/// "Hayır, o değil" is about something that happened no longer ago than this.
const REGRET: Duration = Duration::from_secs(90);

/// A task that is not begun a second time, and what the app is to hear if it asks for it once more.
pub(super) struct Begun {
    pub(super) id: String,
    pub(super) result: ToApp,
}

/// What the owner said, or what was planned.
pub(super) struct Wish<'a> {
    /// What it is written down under.
    pub(super) id: &'a str,
    /// The owner waits for it in the app, which knows the number, and can be asked.
    pub(super) is_watched: bool,
    pub(super) request: &'a str,
    pub(super) words: &'a str,
    /// Not only heard after an answer, when it may have been said to somebody else.
    pub(super) is_called: bool,
    /// What he looks at while he says it, if that was read in time.
    pub(super) page: Option<&'a Screen>,
    pub(super) share: Option<Share<'a>>,
}

impl Wish<'_> {
    /// Planned work and individual job parts are independent of the owner's conversation.
    pub(super) fn recent<'a>(&self, talk: &'a super::talk::Conversation) -> Option<(&'a str, &'a str)> {
        if self.is_talk() { talk.just_now() } else { None }
    }

    /// He has said it just now.
    pub(super) fn is_talk(&self) -> bool { self.is_watched && self.share.is_none() }

    /// He called for it with a phrase, which iOS hears in other talk, too.
    pub(super) fn by_phrase(&self, talk: &super::talk::Conversation) -> bool { self.is_talk() && self.is_called && talk.by_phrase }
}

/// The part of a job that a wish is about.
pub(super) struct Share<'a> {
    pub(super) part: usize,
    /// If it is only to be looked whether it is done.
    pub(super) proof: Option<&'a Proof>,
    /// If it stands on its own, so that a habit may do it and another one may come of it.
    pub(super) alone: Option<&'a Alone>,
}

/// What the phone is asked next, where it does everything by itself.
async fn asked(pump: &mut Option<&mut Pump>) -> (u64, BridgeOp) {
    match pump {
        Some(pump) => pump.next().await,
        None => std::future::pending().await,
    }
}

/// What a part of a job did, until its proof was read.
pub(super) struct Unproven {
    pub(super) job: String,
    pub(super) part: usize,
    pub(super) said: String,
    /// Of the habit that did it.
    pub(super) pattern: Option<String>,
    pub(super) report: Report,
}

/// What was looked up longer ago than this is looked up again: he may have paused, turned away and come back hours later.
const STILL_TRUE: Duration = Duration::from_secs(60);

impl Service {
    pub(super) async fn open_up(&mut self, reach: &mut Reach<'_>) -> Result<Result<(), Both>, PhoneError> {
        let Reach::Here(phone) = reach else { return Ok(Ok(())) };
        if !phone.is_locked().await? {
            return Ok(Ok(()));
        }
        let Some(passcode) = store::passcode(&self.udid) else { return Ok(Err(both("Telefon kilitliydi ve şifresini bilmiyorum.", "The phone was locked, and I don't know its passcode."))) };
        if self.is_passcode_wrong {
            return Ok(Err(both("Telefon kilitliydi, bildiğim şifre yanlış.", "The phone was locked, and the passcode I know is wrong.")));
        }
        let result = phone.unlock(&passcode).await?;
        info!(?result, "unlocking");
        match result {
            Unlocking::Open => Ok(Ok(())),
            Unlocking::NoKeypad => Ok(Err(both("Telefon kilitliydi ve şifre ekranını açamadım.", "The phone was locked, and I couldn't get to the passcode page."))),
            Unlocking::Refused => {
                self.is_passcode_wrong = true;
                Ok(Err(both("Telefon şifreyi kabul etmedi. Yanlış olabilir, bir daha denemeyeceğim.", "The phone refused the passcode. It may be wrong, so I won't try it again.")))
            }
        }
    }

    /// If whoever thinks does not answer, somebody else is asked once: a program may have ended, and the Mac may be signed in with
    /// another account by now. What was done until then is in the book, so nothing of it is done twice.
    pub(super) async fn work(&mut self, wish: &Wish<'_>, guess: Option<Guess>, reach: &mut Reach<'_>, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // somebody other than Claude may have been out of reach only while the owner was still speaking
        let was_guess = guess.is_some() && !self.talk.thinker.is_claude();
        let way = self.way_for(wish, catalog);
        let first = self.try_to_work(wish, guess, wish.page, way, reach, catalog, app.as_deref_mut()).await?;
        let Err(AgentError::Brain(error)) = &first else { return Ok(first) };
        let is_plan = self.brains.provider() == Provider::ClaudePlan;
        let is_another = is_plan && brain::sign_in().await.is_ok_and(|sign_in| self.meet(sign_in));
        if !is_another && !was_guess && !matches!(error, BrainError::Stopped(_) | BrainError::CutOff) {
            return Ok(first);
        }
        warn!(%error, is_another, "somebody else is asked");
        if !is_another {
            self.ask_anew();
        }
        let catalog = self.catalog.clone();
        // some of it may be done already, and whoever is told a way would do all of it again
        self.try_to_work(wish, None, None, None, reach, &catalog, app).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn try_to_work(&mut self, wish: &Wish<'_>, guess: Option<Guess>, page: Option<&Screen>, way: Option<Habit>, reach: &mut Reach<'_>, catalog: &Catalog, app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // another program that reads the screen ends our reading of it
        if let Reach::Here(phone) = reach
            && !phone.eyes().is_open()
        {
            **phone = Phone::connect(&mut self.way).await?;
        }
        // what was read before that is the lock screen
        let page = if reach.is_locked().await? { None } else { page };
        if let Err(why) = self.open_up(reach).await? {
            return Ok(Ok(Report { outcome: Outcome::Failed(why.into()), way: Vec::new(), page: String::new(), thoughts: 0, is_out_of_date: false, gap: None, steps: Vec::new(), apps: None, sources: Vec::new() }));
        }
        let result = match reach {
            Reach::Here(phone) => self.have_it_done(wish, guess, page, way, *phone, None, catalog, app).await,
            Reach::Bridge(device, pump) => self.have_it_done(wish, guess, page, way, *device, Some(pump), catalog, app).await,
            Reach::Afar => self.have_it_done(wish, guess, page, way, &mut Afar, None, catalog, app).await,
        }?;
        // an app installed since the catalog was told is known from the next request on
        if let Ok(report) = &result
            && let Some(apps) = &report.apps
        {
            self.apps.replace(apps.clone())?;
            self.catalog = Catalog::new(apps.clone());
            self.keeper.meet(&self.catalog);
        }
        Ok(result)
    }

    #[allow(clippy::too_many_arguments)]
    async fn have_it_done<D: Device>(&mut self, wish: &Wish<'_>, guess: Option<Guess>, page: Option<&Screen>, way: Option<Habit>, phone: &mut D, mut pump: Option<&mut Pump>, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // plans have nothing to do with what was just talked about
        if !wish.is_talk() && self.talk.last_used.is_some() {
            self.talk.start_over();
        }
        if self.judge.as_mut().is_some_and(|judge| !judge.mind.is_there()) {
            self.judge = judge(&self.talk.thinker);
        }
        let guess = match guess {
            Some(wrong) if !is_thought_about(wish.words, Some(&wrong)) => {
                self.forget(Some(wrong));
                None
            }
            guess => guess,
        };
        // whoever says "hayır, o değil" does not want the same again, but he says it once and not for every part of the job that it becomes
        if wish.share.is_none()
            && wish.is_called
            && let Some((pattern, _)) = self.last_habit.take_if(|(_, since)| habit::is_correction(wish.words) || since.elapsed() > REGRET)
            && habit::is_correction(wish.words)
        {
            info!("habit forgotten");
            self.keeper.copies.owe_joining()?;
            self.habits.forget(&pattern)?;
        }
        if wish.share.is_none()
            && wish.is_called
            && habit::is_correction(wish.words)
            && let Some(wrong) = self.talk.just_now().and_then(|(last, _)| precedent::most_like(self.keeper.ways.all(), last, catalog)).map(|way| way.pattern.clone())
        {
            info!("way forgotten");
            self.keeper.copies.owe_joining()?;
            self.keeper.ways.forget(&wrong)?;
        }
        let known = match &wish.share {
            // a way that is known is gone without a thought, and nobody would ask whether this was said to us
            None if guess.is_none() && wish.is_called => self.known(wish.request, catalog, wish.recent(&self.talk)),
            Some(Share { alone: Some(alone), .. }) => self.known_part(alone, catalog),
            _ => None,
        };
        // what he names stands on the page he looks at: then nothing else of that name is meant, and nobody has to say where it is
        let at_hand = page.or(guess.as_ref().map(|guess| &guess.screen)).filter(|_| wish.is_called && known.as_ref().is_none_or(Known::is_page)).and_then(|page| abilities::at_hand(wish.request, page));
        let (known, guess) = match at_hand {
            Some(lines) => {
                self.forget(guess);
                (Some(Known { from: From::Page, pattern: None, lines }), None)
            }
            None => (known, guess),
        };
        let from = known.as_ref().map(|known| known.from);
        let (pattern, lines) = known.map_or((None, Vec::new()), |known| (known.pattern, known.lines));
        let is_ahead = guess.is_some();
        let is_following = match &guess {
            Some(guess) => guess.is_following,
            None => self.talk.goes_on(),
        };
        let trail = Arc::new(Mutex::new(Trail::default()));
        let walked = trail.clone();
        let (stop, stopped) = watch::channel(false);
        let (steps, mut news) = mpsc::unbounded_channel();
        // what the owner wrote or read stays out of the log unless it is asked for
        let is_traced = std::env::var_os("FREEFALL_TRACE").is_some() && fold(wish.words) == fold(&self.last_rehearsed);
        let notify = move |event: Event| {
            walked.lock().unwrap_or_else(PoisonError::into_inner).hear(&event, now());
            match event {
            Event::Starting { what, doing } => {
                let _ = steps.send(ToApp::Working { text: what, doing });
            }
            Event::Look { place } => {
                info!("iOS waits for the owner's face");
                let _ = steps.send(ToApp::Look { text: say!("Telefona bakar mısın? {place} için yüzün gerekiyor.", "Could you look at the phone? {place} needs your face.") });
            }
            Event::Step { line, ms, problem, .. } if is_traced => info!(line, ms = ms.round(), problem, "step"),
            Event::Thought { ms } => info!(ms = ms.round(), "thought"),
            Event::Opening { text } => {
                info!(letters = text.chars().count(), "the opening of an answer is said before its end");
                let _ = steps.send(ToApp::Opening { text });
            }
            // where the time goes may be read there, but not what was done
            Event::Step { line, ms, problem, .. } => info!(kind = action::kind(&line), ms = ms.round(), fits = problem.is_none(), why = problem.as_deref().map(reason::word), "step"),
            Event::Shown { screen } if is_traced => info!(lines = screen.lines().count(), "page\n{screen}"),
            Event::Shown { screen } => info!(lines = screen.lines().count(), "page"),
            }
        };
        let tell = |app: &Companion, message: ToApp| if wish.is_watched { app.send_about(wish.id, message) } else { app.send(message) };
        if wish.is_watched && wish.share.is_none() {
            self.last = Some(Begun { id: wish.id.to_owned(), result: ToApp::Failed { text: BROKE_OFF.into() } });
        }
        let (begin, mut ahead) = match guess {
            Some(guess) => (Start::Asked(guess.screen), guess.search),
            None => (page.cloned().map_or(Start::Blank, Start::Seen), None),
        };
        let start = Instant::now();
        // nobody watches planned work, so there is nobody to ask
        let (ask, mut questions) = mpsc::unbounded_channel();
        let mode = match (wish.is_watched, wish.is_called) {
            // whoever judges knows only the words, and they may have been said to somebody else
            (true, false) => Mode::Ask,
            (true, true) => self.choices.now().mode(now()),
            (false, _) => self.choices.now().mode_for_plans(now()),
        };
        // what was carried out already must not be done again
        let told = way.filter(|_| lines.is_empty() && phone.is_in_reach());
        // with a guess they were told already
        let facts = if is_ahead { Vec::new() } else { self.keeper.tell(wish.request, is_following, now().date()) };
        // what was planned, and a part of a job, is not about what he has just heard
        let earlier = if wish.is_talk() { self.talk.said_before() } else { String::new() };
        let before = earlier.clone() + prompt::doubt(wish.is_called, wish.by_phrase(&self.talk));
        let consent = Consent { mode, judge: self.judge.as_mut(), owner: (app.is_some() && wish.is_watched).then_some(ask) };
        let (hands, mut orders) = mpsc::unbounded_channel();
        let (web, mut lookups) = mpsc::unbounded_channel();
        let web = self.talk.searcher.is_some().then_some(web);
        let hands = app.is_some().then_some(hands);
        let proof = wish.share.as_ref().and_then(|share| share.proof);
        let limits = Limits { may_change: proof.is_none(), apps: None };
        let book = match &wish.share {
            None => Book::new(&mut self.jobs, wish.id, wish.words, None),
            Some(Share { part, proof: None, .. }) => Book::new(&mut self.jobs, wish.id, wish.words, Some(*part)),
            Some(Share { part, proof: Some(_), .. }) => Book::shut(&mut self.jobs, wish.id, wish.words, *part),
        };
        let task = Task { request: wish.request, words: wish.words, plans: &mut self.plans, layouts: &mut self.layouts, facts, before, way: told.as_ref().map(|way| prompt::way(&way.pattern, &way.lines)).unwrap_or_default(), atlas: self.keeper.maps.now(), numbers: &mut self.numbers, told: &mut self.talk.told, his: self.keeper.his(), is_following, is_called: wish.is_called, known: lines, limits, consent, book, hands, web, vault: &[], stopped };
        let mut open_question: Option<OpenQuestion> = None;
        let mut open_order: Option<(String, OrderReply)> = None;
        let outcome = {
            let work = async {
                match proof {
                    Some(proof) => Agent::prove(phone, &mut self.talk.current, catalog, task, proof, &notify).await,
                    None => Agent::run(phone, &mut self.talk.current, catalog, task, begin, &notify).await,
                }
            };
            tokio::pin!(work);
            loop {
                tokio::select! {
                    outcome = &mut work => break outcome,
                    (id, op) = asked(&mut pump) => match &app {
                        Some(app) => app.send(ToApp::Bridge { id, op }),
                        None => if let Some(pump) = &mut pump { pump.hang_up() },
                    },
                    // of a job only the parts are shown
                    Some(message) = news.recv() => if let Some(app) = &app && (wish.share.is_none() || matches!(message, ToApp::Look { .. })) { tell(app, message) },
                    Some((inquiry, reply)) = questions.recv() => {
                        info!("the owner is asked");
                        // dropped, it counts as not answered, and never as a yes
                        if let Some(app) = &app {
                            open_question = Some(OpenQuestion { inquiry: inquiry.clone(), reply });
                            tell(app, ToApp::Ask { inquiry });
                        }
                    }
                    // a job goes on waiting for him, with the same question
                    about = expired(&mut open_question) => if let Some(app) = app.as_ref().filter(|_| wish.share.is_none()) { tell(app, ToApp::Expired { about }) },
                    Some(Errand { id, order, reply }) = orders.recv() => match &app {
                        Some(app) if !app.knows(&order) => drop(reply.send(Err(order::OLD_APP.into()))),
                        None if order.names_somebody() => drop(reply.send(Err(order::NO_APP.into()))),
                        app => {
                            let is_weather = matches!(order, Order::Weather { .. });
                            if is_weather {
                                self.weather_order = Some(id.clone());
                            }
                            // Apple takes a second and more for its no, so after one nobody waits for the next
                            if is_weather && self.is_weather_refused {
                                drop(reply.send(Err("Apple does not tell this app the weather".into())));
                            } else {
                                open_order = Some((id.clone(), reply));
                            }
                            if let Some(app) = app { tell(app, ToApp::Order { id, order }) }
                        }
                    },
                    // Claude Code's search tells nothing before its end, so there is no opening here
                    Some(Question { text, reply, .. }) = lookups.recv() => {
                        let begun = ahead.take();
                        let is_taken = begun.as_ref().is_some_and(|ahead| ahead.started.elapsed() < STILL_TRUE && fold(&text) == fold(&ahead.words));
                        if let Some(ahead) = &begun {
                            info!(is_taken, ms = ahead.started.elapsed().as_millis(), "searched ahead");
                        }
                        if let Some(ahead) = begun.filter(|_| is_taken) {
                            // what was refused as private is not asked again word for word; the thought can still write a question of its own
                            tokio::spawn(async move { reply.send(ahead.answer().await.map_err(|error| error.to_string())) });
                        } else if let Some(searcher) = &mut self.talk.searcher {
                            let answer = searcher.look_up(text);
                            tokio::spawn(async move { reply.send(answer.await.map_err(|error| error.to_string())) });
                        }
                    },
                    message = next(app.as_deref_mut()) => match message {
                        // without the app nobody reaches the phone
                        None => {
                            if let Some(pump) = &mut pump {
                                pump.hang_up();
                            }
                            app = None;
                            // he can answer only on the line on which he was asked
                            open_question = None;
                        }
                        Some(FromApp::BridgeResult { id, reply }) => if let Some(pump) = &mut pump { pump.answer(id, *reply) },
                        // it asks once more after its line broke, and this is being done
                        Some(FromApp::Task { id, .. }) if wish.is_watched && id == wish.id => {}
                        Some(FromApp::Did { id, receipt }) => {
                            if self.weather_order.take_if(|order| *order == id).is_some() {
                                self.is_weather_refused = !receipt.is_done;
                            }
                            if let Some((_, reply)) = open_order.take_if(|(open, _)| *open == id) { let _ = reply.0.send(receipt); }
                        }
                        Some(FromApp::Settings { settings }) => {
                            // he may want no Mac any more, and this is finished before it leaves
                            self.wanted = super::Wanted::by(&settings);
                            self.keeper.copies.heard(&settings)?;
                            self.choices.change(settings)?;
                        }
                        Some(FromApp::Consent { about, is_given }) => if let Some(question) = open_question.take_if(|question| question.inquiry.id() == about) {
                            match question.answer(is_given) {
                                Ok(person) => self.approved.extend(person),
                                Err(about) => if let Some(app) = app.as_ref().filter(|_| wish.share.is_none()) { tell(app, ToApp::Expired { about }) },
                            }
                        },
                        Some(FromApp::Note { text }) => info!(text, "app note"),
                        Some(FromApp::Memory { correction }) => self.keeper.postponed.push(correction),
                        Some(FromApp::Brain { wish }) => self.brains.postponed.push(wish),
                        // how the phone is reached from now on is heeded after this
                        Some(message @ (FromApp::Local { .. } | FromApp::Place { .. } | FromApp::Reached { .. } | FromApp::HasLetGo { .. } | FromApp::Took(_))) => self.put_off.push_back(message),
                        Some(message) if shift::comes_next(&message) => {
                            // makes way as soon as the step at hand is over; a job goes on later, and planned work is finished first
                            if shift::ends_the_work(&message) && (wish.is_watched || wish.share.is_some()) {
                                open_question = None;
                                let _ = stop.send(true);
                            }
                            self.put_off.push_back(message);
                        }
                        _ => {}
                    },
                }
            }
        };
        if ahead.is_some() {
            info!("searched ahead for nothing");
        }
        info!(ms = start.elapsed().as_millis(), is_ahead, "finished");
        // where nobody asked Claude, he has heard nothing that could go on
        if is_ahead || outcome.as_ref().map_or(true, |report| report.thoughts > 0) {
            self.talk.last_used = Some(Instant::now());
            if wish.is_talk() {
                self.talk.lately.told(true);
            }
        }
        // what is known without a thought is said again as fast, and starting the phone anew ends the line by itself
        let is_deed = matches!(from, Some(From::Ability | From::App | From::Page | From::Memory));
        let trail = trail.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if matches!(&outcome, Err(AgentError::Phone(error)) if error.is_far()) {
            match &wish.share {
                None if wish.is_watched && wish.is_called && !is_deed => self.broke = Some((earlier, trail)),
                Some(Share { proof: None, .. }) => jobs::broken_again(&mut self.jobs, wish.id, &trail)?,
                _ => {}
            }
        }
        if let Ok(report) = &outcome {
            if is_traced {
                let page: String = report.page.lines().take(6).collect::<Vec<_>>().join(" / ").chars().take(260).collect();
                info!(outcome = ?report.outcome, page, "result");
            }
            info!(end = report.outcome.kind(), thoughts = report.thoughts, habit = pattern.is_some(), from = ?from, is_out_of_date = report.is_out_of_date, "way");
            if proof.is_none() {
                self.keeper.walked(report, now().date());
            }
            if let Some(pattern) = &pattern {
                self.last_habit = Some((pattern.clone(), Instant::now()));
            }
            match &wish.share {
                None => {
                    self.draw_lesson(wish.request, pattern.as_deref(), report, phone.is_in_reach())?;
                    if wish.is_watched && wish.is_called && phone.is_in_reach() {
                        self.keep_way(wish.words, told.as_ref(), report)?;
                    }
                }
                // whether that was right nobody knows before its proof was read
                Some(Share { part, alone: Some(alone), .. }) => self.unproven = Some(Unproven { job: wish.id.to_owned(), part: *part, said: alone.said.clone(), pattern, report: report.clone() }),
                Some(_) => {}
            }
            if report.thoughts == 0 && !is_ahead {
                self.keeper.untell();
            }
        }
        Ok(outcome)
    }
}
