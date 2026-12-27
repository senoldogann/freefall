//! One request from the owner's words to what came of it, with the app and the owner at hand while it is worked on.

use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot, watch};
use tracing::{info, warn};

use super::known::{From, Known};
use super::talk::{Guess, Thought, judge};
use super::{BROKE_OFF, ServeError, Service, now, remember, shift};
use crate::abilities;
use crate::afar::{Afar, Reach};
use crate::agent::{Agent, AgentError, Errand, Event, Outcome, Proof, Report, Start, Task};
use crate::brain::{self, BrainError};
use crate::bridge::{BridgeOp, Pump};
use crate::companion::{Companion, FromApp, ToApp};
use crate::consent::Consent;
use crate::core::action;
use crate::core::catalog::Catalog;
use crate::core::guard::{Limits, Mode};
use crate::core::habit;
use crate::core::inquiry::Inquiry;
use crate::core::job::Alone;
use crate::core::order::{self, Order};
use crate::core::prompt;
use crate::core::provider::Provider;
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::jobs::Book;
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
    /// Plans have nothing to do with what was just talked about.
    pub(super) is_new_talk: bool,
    /// What he looks at while he says it, if that was read in time.
    pub(super) page: Option<&'a Screen>,
    /// The app that was opened for him while he said it. What he names does not stand there for him yet.
    pub(super) opened: Option<&'a str>,
    pub(super) share: Option<Share<'a>>,
}

/// The lines for what he names on this page, which is pressed without a thought. What nobody called for may have been said to somebody else, and
/// only whoever thinks can tell.
fn pressed_at_once(wish: &Wish<'_>, page: &Screen) -> Option<Vec<String>> {
    wish.is_called.then(|| abilities::at_hand(wish.request, page)).flatten()
}

/// Where the agent begins.
fn begins(thought: Option<Thought>, opened: Option<&str>, page: Option<&Screen>) -> Start {
    match (thought, opened) {
        (Some(thought), Some(app)) if thought.screen.bundle_id != app => Start::Left(thought.screen, app.to_owned()),
        (Some(thought), _) => Start::Asked(thought.screen),
        (None, Some(app)) => Start::Opened(page.filter(|page| page.bundle_id == app).cloned()),
        (None, None) => page.cloned().map_or(Start::Blank, Start::Seen),
    }
}

impl Wish<'_> {
    /// The page he speaks of, if an app that was opened early has taken its place.
    fn left_behind(&self, page: Option<&Screen>) -> Option<Screen> {
        page.filter(|page| self.is_called && self.opened.is_some_and(|app| page.bundle_id != app)).cloned()
    }

    /// Planned work and individual job parts are independent of the owner's conversation.
    pub(super) fn recent<'a>(&self, talk: &'a super::talk::Conversation) -> Option<(&'a str, &'a str)> {
        if self.is_watched && self.share.is_none() { talk.just_now() } else { None }
    }
}

/// The part of a job that a wish is about.
pub(super) struct Share<'a> {
    pub(super) part: usize,
    /// If it is only to be looked whether it is done.
    pub(super) proof: Option<&'a Proof>,
    /// If it stands on its own, so that a habit may do it and another one may come of it.
    pub(super) alone: Option<&'a Alone>,
}

/// The same while a task runs; returns `None` if the app hung up so pending bridge calls do not wait forever.
pub(super) async fn heard(app: &mut Option<&mut Companion>, has_bridge: bool) -> Option<FromApp> {
    match app {
        Some(app) => match app.incoming.recv().await {
            Some(message) => Some(message),
            None if has_bridge => None,
            None => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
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
    pub(super) async fn open_up(&mut self, reach: &mut Reach<'_>) -> Result<Result<(), &'static str>, PhoneError> {
        let Reach::Here(phone) = reach else { return Ok(Ok(())) };
        if !phone.is_locked().await? {
            return Ok(Ok(()));
        }
        let Some(passcode) = store::passcode(&self.udid) else { return Ok(Err("Telefon kilitliydi ve şifresini bilmiyorum.")) };
        if self.is_passcode_wrong {
            return Ok(Err("Telefon kilitliydi, bildiğim şifre yanlış."));
        }
        let result = phone.unlock(&passcode).await?;
        info!(?result, "unlocking");
        match result {
            Unlocking::Open => Ok(Ok(())),
            Unlocking::NoKeypad => Ok(Err("Telefon kilitliydi ve şifre ekranını açamadım.")),
            Unlocking::Refused => {
                self.is_passcode_wrong = true;
                Ok(Err("Telefon şifreyi kabul etmedi. Yanlış olabilir, bir daha denemeyeceğim."))
            }
        }
    }

    /// If whoever thinks does not answer, somebody else is asked once: a program may have ended, and the Mac may be signed in with
    /// another account by now. What was done until then is in the book, so nothing of it is done twice.
    pub(super) async fn work(&mut self, wish: &Wish<'_>, guess: Option<Guess>, reach: &mut Reach<'_>, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // somebody other than Claude may have been out of reach only while the owner was still speaking
        let was_guess = guess.is_some() && !self.talk.thinker.is_claude();
        let first = self.try_to_work(wish, guess, wish.page, reach, catalog, app.as_deref_mut()).await?;
        let Err(AgentError::Brain(error)) = &first else { return Ok(first) };
        let is_plan = self.brains.provider() == Provider::ClaudePlan;
        let is_another = is_plan && brain::sign_in().await.is_ok_and(|sign_in| self.meet(sign_in));
        if !is_another && !was_guess && !matches!(error, BrainError::Stopped(_)) {
            return Ok(first);
        }
        warn!(%error, is_another, "somebody else is asked");
        if !is_another {
            self.ask_anew();
        }
        let catalog = self.catalog.clone();
        self.try_to_work(wish, None, None, reach, &catalog, app).await
    }

    async fn try_to_work(&mut self, wish: &Wish<'_>, guess: Option<Guess>, page: Option<&Screen>, reach: &mut Reach<'_>, catalog: &Catalog, app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // another program that reads the screen ends our reading of it
        if let Reach::Here(phone) = reach
            && !phone.eyes().is_open()
        {
            **phone = Phone::connect(&mut self.way).await?;
        }
        // what was read before that is the lock screen
        let page = if reach.is_locked().await? { None } else { page };
        if let Err(why) = self.open_up(reach).await? {
            return Ok(Ok(Report { outcome: Outcome::Failed(why.to_owned()), way: Vec::new(), page: String::new(), thoughts: 0, is_out_of_date: false, gap: None, steps: Vec::new(), apps: None }));
        }
        let result = match reach {
            Reach::Here(phone) => self.have_it_done(wish, guess, page, *phone, None, catalog, app).await,
            Reach::Bridge(device, pump) => self.have_it_done(wish, guess, page, *device, Some(pump), catalog, app).await,
            Reach::Afar => self.have_it_done(wish, guess, page, &mut Afar, None, catalog, app).await,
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
    async fn have_it_done<D: Device>(&mut self, wish: &Wish<'_>, guess: Option<Guess>, page: Option<&Screen>, phone: &mut D, mut pump: Option<&mut Pump>, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        if wish.is_new_talk && self.talk.last_used.is_some() {
            self.talk.start_over();
        }
        if self.judge.as_mut().is_some_and(|judge| !judge.mind.is_there()) {
            self.judge = judge(&self.talk.thinker);
        }
        let guess = match guess {
            Some(guess) if fold(&guess.words) == fold(wish.words) => Some(guess),
            Some(wrong) => {
                self.forget(&wrong);
                None
            }
            None => None,
        };
        // whoever says "hayır, o değil" does not want the same again, but he says it once and not for every part of the job that it becomes
        if wish.share.is_none()
            && wish.is_called
            && let Some((pattern, _)) = self.last_habit.take_if(|(_, since)| habit::is_correction(wish.words) || since.elapsed() > REGRET)
            && habit::is_correction(wish.words)
        {
            info!("habit forgotten");
            self.habits.forget(&pattern)?;
        }
        let known = match &wish.share {
            // a way that is known is gone without a thought, and nobody would ask whether this was said to us
            None if guess.as_ref().is_none_or(|guess| guess.thought.is_none()) && wish.is_called => self.known(wish.request, catalog, wish.recent(&self.talk)),
            Some(Share { alone: Some(alone), .. }) => self.known_part(alone, catalog),
            _ => None,
        };
        // what he names stands on the page he looks at: then nothing else of that name is meant, and nobody has to say where it is
        let at_hand = page.or(guess.as_ref().and_then(|guess| guess.thought.as_ref()).map(|thought| &thought.screen)).filter(|_| wish.opened.is_none() && known.as_ref().is_none_or(Known::is_page)).and_then(|page| pressed_at_once(wish, page));
        let (known, guess) = match at_hand {
            Some(lines) => {
                if let Some(guess) = guess {
                    self.forget(&guess);
                }
                (Some(Known { from: From::Page, pattern: None, lines }), None)
            }
            None => (known, guess),
        };
        // nobody was asked about that page while he spoke, and the phone shows another one by now
        let guess = match wish.left_behind(page) {
            Some(left) if known.is_none() && guess.as_ref().is_none_or(|guess| guess.thought.is_none()) => self.think_ahead(wish.words.to_owned(), Some(left), guess, catalog).await,
            _ => guess,
        };
        let from = known.as_ref().map(|known| known.from);
        let (pattern, lines) = known.map_or((None, Vec::new()), |known| (known.pattern, known.lines));
        // of a guess about the wrong page only the search is left
        let (thought, mut ahead) = guess.map_or((None, None), |guess| (guess.thought, guess.search));
        let is_ahead = thought.is_some();
        let is_following = match &thought {
            Some(thought) => thought.is_following,
            None => self.talk.goes_on(),
        };
        let (stop, stopped) = watch::channel(false);
        let (steps, mut news) = mpsc::unbounded_channel();
        // what the owner wrote or read stays out of the log unless it is asked for
        let is_traced = std::env::var_os("FREEFALL_TRACE").is_some() && fold(wish.words) == fold(&self.last_rehearsed);
        let notify = move |event: Event| match event {
            Event::Starting { what, doing } => {
                let _ = steps.send(ToApp::Working { text: what, doing });
            }
            Event::Look { place } => {
                info!("iOS waits for the owner's face");
                let _ = steps.send(ToApp::Look { text: format!("Telefona bakar mısın? {place} için yüzün gerekiyor.") });
            }
            Event::Step { line, ms, problem } if is_traced => info!(line, ms = ms.round(), problem, "step"),
            Event::Thought { ms } => info!(ms = ms.round(), "thought"),
            // where the time goes may be read there, but not what was done
            Event::Step { line, ms, problem } => info!(kind = action::kind(&line), ms = ms.round(), fits = problem.is_none(), "step"),
            Event::Shown { screen } => info!(lines = screen.lines().count(), "page"),
        };
        let tell = |app: &Companion, message: ToApp| if wish.is_watched { app.send_about(wish.id, message) } else { app.send(message) };
        if wish.is_watched && wish.share.is_none() {
            self.last = Some(Begun { id: wish.id.to_owned(), result: ToApp::Failed { text: BROKE_OFF.to_owned() } });
        }
        let begin = begins(thought, wish.opened, page);
        let start = Instant::now();
        // nobody watches planned work, so there is nobody to ask
        let (ask, mut questions) = mpsc::unbounded_channel();
        let mode = match (wish.is_watched, wish.is_called) {
            // whoever judges knows only the words, and they may have been said to somebody else
            (true, false) => Mode::Ask,
            (true, true) => self.choices.now().mode(now()),
            (false, _) => self.choices.now().mode_for_plans(now()),
        };
        // with a guess they were told already
        let facts = if is_ahead { Vec::new() } else { self.keeper.tell(wish.request, is_following, now().date()) };
        // what was planned, and a part of a job, is not about what he has just heard
        let before = wish.recent(&self.talk).map(|(words, answer)| prompt::before(words, answer)).unwrap_or_default() + if wish.is_called { "" } else { prompt::NOT_CALLED };
        let consent = Consent { mode, judge: self.judge.as_mut(), owner: (app.is_some() && wish.is_watched).then_some(ask) };
        let (hands, mut orders) = mpsc::unbounded_channel();
        let (web, mut lookups) = mpsc::unbounded_channel();
        let again = web.clone();
        let web = self.talk.searcher.is_some().then_some(web);
        let hands = app.is_some().then_some(hands);
        let proof = wish.share.as_ref().and_then(|share| share.proof);
        let limits = Limits { may_change: proof.is_none(), apps: None };
        let book = match &wish.share {
            None => Book::new(&mut self.jobs, wish.id, wish.words, None),
            Some(Share { part, proof: None, .. }) => Book::new(&mut self.jobs, wish.id, wish.words, Some(*part)),
            Some(Share { part, proof: Some(_), .. }) => Book::shut(&mut self.jobs, wish.id, wish.words, *part),
        };
        let task = Task { request: wish.request, words: wish.words, plans: &mut self.plans, layouts: &mut self.layouts, facts, before, atlas: self.keeper.maps.now(), told: &mut self.talk.told, his: self.keeper.his(), is_following, is_called: wish.is_called, known: lines, limits, consent, book, hands, web, stopped };
        let mut open_question: Option<(Inquiry, oneshot::Sender<bool>)> = None;
        let mut open_order: Option<(String, oneshot::Sender<Result<String, String>>)> = None;
        let is_bridged = pump.is_some();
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
                        open_question = Some((inquiry.clone(), reply));
                        if let Some(app) = &app { tell(app, ToApp::Ask { inquiry }) }
                    }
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
                    Some(Question { text, reply }) = lookups.recv() => {
                        let begun = ahead.take();
                        let is_taken = begun.as_ref().is_some_and(|ahead| ahead.started.elapsed() < STILL_TRUE && fold(&text) == fold(&ahead.words));
                        if let Some(ahead) = &begun {
                            info!(is_taken, ms = ahead.started.elapsed().as_millis(), "searched ahead");
                        }
                        if let Some(ahead) = begun.filter(|_| is_taken) {
                            let again = again.clone();
                            tokio::spawn(async move {
                                match ahead.answer().await {
                                    // it was not for the internet as he said it; as the thought has written it, it may be
                                    Err(BrainError::Refused(_)) => drop(again.send(Question { text, reply })),
                                    answer => drop(reply.send(answer.map_err(|error| error.to_string()))),
                                }
                            });
                        } else if let Some(searcher) = &mut self.talk.searcher {
                            let answer = searcher.look_up(text);
                            tokio::spawn(async move { reply.send(answer.await.map_err(|error| error.to_string())) });
                        }
                    },
                    message = heard(&mut app, is_bridged) => match message {
                        // without the app nobody reaches the phone
                        None => {
                            if let Some(pump) = &mut pump {
                                pump.hang_up();
                            }
                            app = None;
                        }
                        Some(FromApp::BridgeResult { id, reply }) => if let Some(pump) = &mut pump { pump.answer(id, *reply) },
                        // it asks once more after its line broke, and this is being done
                        Some(FromApp::Task { id, .. }) if wish.is_watched && id == wish.id => {}
                        Some(FromApp::Did { id, is_done, text }) => {
                            if self.weather_order.take_if(|order| *order == id).is_some() {
                                self.is_weather_refused = !is_done;
                            }
                            if let Some((_, reply)) = open_order.take_if(|(open, _)| *open == id) { let _ = reply.send(if is_done { Ok(text) } else { Err(text) }); }
                        }
                        Some(FromApp::Settings { settings }) => self.choices.change(settings)?,
                        Some(FromApp::Consent { about, is_given }) => if let Some((inquiry, reply)) = open_question.take_if(|(inquiry, _)| inquiry.id() == about) {
                            self.approved.extend(remember::person(&inquiry).filter(|_| is_given));
                            let _ = reply.send(is_given);
                        },
                        Some(FromApp::Note { text }) => info!(text, "app note"),
                        Some(FromApp::Memory { correction }) => self.keeper.postponed.push(correction),
                        Some(FromApp::Brain { wish }) => self.brains.postponed.push(wish),
                        // how the phone is reached from now on is heeded after this
                        Some(message @ (FromApp::Local { .. } | FromApp::Place { .. })) => self.put_off.push_back(message),
                        Some(message) if shift::comes_next(&message) => {
                            // makes way as soon as the step at hand is over; a job goes on later, and planned work is finished first
                            if !matches!(message, FromApp::Unplan { .. }) && (wish.is_watched || wish.share.is_some()) {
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
                None => self.draw_lesson(wish.request, pattern.as_deref(), report, phone.is_in_reach())?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::{ObjectRef, Rect};
    use crate::core::screen::{Item, Role};

    /// "Devam'a bas" may be said to somebody at another machine while the microphone is still open after an answer.
    #[test]
    fn what_nobody_called_for_presses_nothing_without_a_thought() {
        let button = Item {
            object: ObjectRef { pid: 1, id: 1, is_app: false },
            role: Role::Button,
            label: "Devam".into(),
            value: String::new(),
            whole: None,
            is_selected: false,
            is_enabled: true,
            is_focused: false,
            is_web: false,
            frame: Rect::default(),
        };
        let page = Screen { bundle_id: "com.example.app".into(), items: vec![button], ..Screen::default() };
        let said = |words, is_called| pressed_at_once(&Wish { id: "a1", is_watched: true, request: words, words, is_called, is_new_talk: false, page: Some(&page), opened: None, share: None }, &page);
        for words in ["Devam'a bas", "Devam"] {
            assert_eq!(said(words, true), Some(vec!["tap \"Devam\"".to_owned(), "done \"\"".to_owned()]), "{words}");
            assert_eq!(said(words, false), None, "{words}");
        }
    }

    #[test]
    fn whoever_thinks_is_asked_about_the_page_he_means_and_not_about_the_app_in_front_of_it() {
        let page = |bundle_id: &str| Screen { bundle_id: bundle_id.into(), ..Screen::default() };
        let (his, app) = (page("com.example.app"), "com.example.new");
        let wish = |is_called, opened| Wish { id: "a1", is_watched: true, request: "Yeni'den bunu gönder", words: "Yeni'den bunu gönder", is_called, is_new_talk: false, page: Some(&his), opened, share: None };
        assert_eq!(wish(true, Some(app)).left_behind(Some(&his)).as_ref(), Some(&his));
        assert_eq!(wish(true, Some(app)).left_behind(Some(&page(app))), None, "it is in front");
        assert_eq!(wish(true, None).left_behind(Some(&his)), None, "nothing has taken its place");
        assert_eq!(wish(false, Some(app)).left_behind(Some(&his)), None, "nobody called");

        let thought = Thought { screen: his.clone(), is_following: false };
        assert!(matches!(begins(Some(thought), Some(app), Some(&his)), Start::Left(left, opened) if left == his && opened == app));
        assert!(matches!(begins(None, Some(app), Some(&his)), Start::Opened(None)), "a page that is gone is not shown as the one in front");
    }
}
