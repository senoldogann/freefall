//! One request from the owner's words to what came of it, with the app and the owner at hand while it is worked on.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};
use tracing::{info, warn};

use super::beside::{self, Asked};
use super::known::{From, Known};
use super::lending::{Giving, is_for_the_service};
use super::question::{OpenQuestion, expired};
use super::talk::{Guess, is_thought_about, judge};
use super::{BROKE_OFF, ServeError, Service, next, now, shift};
use crate::abilities;
use crate::afar::{Afar, AsksLock, Reach};
use crate::agent::{Additions, Agent, AgentError, Errand, Event, OrderReply, Outcome, Proof, Report, Start, Task};
use crate::brain::{self, BrainError};
use crate::bridge::{BridgeOp, Pump};
use crate::companion::{self, Companion, FromApp, ToApp};
use crate::consent::Consent;
use crate::core::action;
use crate::core::catalog::{App, Catalog};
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
use crate::web::{Failure, Purpose, Question};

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
    /// What he has added to it, as it was read. The same words mean another thing with something else, so nothing that is known by the words alone answers it, and nothing is learned from it.
    pub(super) attachment: Option<&'a str>,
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

/// Whether the app says this about the request or job with this number. What has none is about whatever is at hand.
fn is_about(message: &FromApp, id: &str) -> bool {
    match message {
        FromApp::Say { id: about, .. } | FromApp::Stop { id: about } | FromApp::Consent { id: Some(about), .. } => about == id,
        _ => true,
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
    pub(super) async fn work(&mut self, wish: &Wish<'_>, added: &Additions, guess: Option<Guess>, reach: &mut Reach<'_>, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // somebody other than Claude may have been out of reach only while the owner was still speaking
        let was_guess = guess.is_some() && !self.talk.thinker.is_claude();
        let way = self.way_for(wish, catalog);
        let first = self.try_to_work(wish, added, guess, wish.page, way, reach, catalog, app.as_deref_mut()).await?;
        let Err(AgentError::Brain(error)) = &first else { return Ok(first) };
        // A retry with the old request could take the very step he just changed.
        if !added.is_empty() { return Ok(first) }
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
        self.try_to_work(wish, added, None, None, None, reach, &catalog, app).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn try_to_work(&mut self, wish: &Wish<'_>, added: &Additions, guess: Option<Guess>, page: Option<&Screen>, way: Option<Habit>, reach: &mut Reach<'_>, catalog: &Catalog, app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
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
        let asks_lock = reach.asks_lock();
        let result = match reach {
            Reach::Here(phone) => self.have_it_done(wish, added, guess, page, way, *phone, None, &asks_lock, catalog, app).await,
            Reach::Bridge(device, pump) => self.have_it_done(wish, added, guess, page, way, *device, Some(pump), &asks_lock, catalog, app).await,
            Reach::Afar => self.have_it_done(wish, added, guess, page, way, &mut Afar, None, &asks_lock, catalog, app).await,
        }?;
        self.jobs.turns_away();
        if let Ok(report) = &result
            && let Some(apps) = &report.apps
        {
            self.knows_apps(apps.clone())?;
        }
        Ok(result)
    }

    /// An app installed since the catalog was told is known from the next request on.
    pub(super) fn knows_apps(&mut self, apps: Vec<App>) -> Result<(), store::StoreError> {
        self.apps.replace(apps.clone())?;
        self.catalog = Catalog::new(apps);
        self.keeper.meet(&self.catalog);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn have_it_done<D: Device>(&mut self, wish: &Wish<'_>, added: &Additions, guess: Option<Guess>, page: Option<&Screen>, way: Option<Habit>, phone: &mut D, mut pump: Option<&mut Pump>, asks_lock: &AsksLock, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // of what is done beside it only what comes from now on counts for it
        self.jobs.turns_to(wish.id);
        // plans have nothing to do with what was just talked about
        if !wish.is_talk() && self.talk.last_used.is_some() {
            self.talk.start_over();
        }
        if self.judge.as_mut().is_some_and(|judge| !judge.mind.is_there()) {
            self.judge = judge(&self.talk.thinker);
        }
        let guess = match guess {
            Some(wrong) if wish.attachment.is_some() || !is_thought_about(wish.words, Some(&wrong)) => {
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
            None if guess.is_none() && wish.is_called && wish.attachment.is_none() => self.known(wish.request, catalog, wish.recent(&self.talk)),
            Some(Share { alone: Some(alone), .. }) => self.known_part(alone, catalog),
            _ => None,
        };
        // what he names stands on the page he looks at: then nothing else of that name is meant, and nobody has to say where it is
        let at_hand = page.or(guess.as_ref().map(|guess| &guess.screen)).filter(|_| wish.is_called && wish.attachment.is_none() && known.as_ref().is_none_or(Known::is_page)).and_then(|page| abilities::at_hand(wish.request, page));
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
        self.talk.has_attachment = wish.attachment.is_some() || is_following && self.talk.has_attachment;
        let trail = Arc::new(Mutex::new(Trail::default()));
        let walked = trail.clone();
        let (stop, stopped) = watch::channel(false);
        let (steps, mut news) = mpsc::unbounded_channel();
        let chats = app.as_ref().is_some_and(|app| app.shows_chats);
        let plain = wish.share.is_none();
        // what the owner wrote or read stays out of the log unless it is asked for
        let is_traced = std::env::var_os("FREEFALL_TRACE").is_some() && fold(wish.words) == fold(&self.last_rehearsed);
        let notify = move |event: Event| {
            walked.lock().unwrap_or_else(PoisonError::into_inner).hear(&event, now());
            match &event {
                Event::Look { .. } => info!("iOS waits for the owner's face"),
                Event::Step { line, ms, problem, .. } if is_traced => info!(line, ms = ms.round(), problem, "step"),
                Event::Thought { ms } => info!(ms = ms.round(), "thought"),
                Event::Opening { text } => info!(letters = text.chars().count(), "the opening of an answer is said before its end"),
                Event::Step { line, ms, problem, .. } => info!(kind = action::kind(line), ms = ms.round(), fits = problem.is_none(), why = problem.as_deref().map(reason::word), "step"),
                Event::Shown { screen } if is_traced => info!(lines = screen.lines().count(), "page\n{screen}"),
                Event::Shown { screen } => info!(lines = screen.lines().count(), "page"),
                _ => {}
            }
            let show = match event {
                Event::Writing { .. } => chats && plain,
                Event::Opening { .. } => plain,
                Event::Look { .. } => true,
                Event::Starting { .. } => plain || chats,
                _ => chats,
            };
            if show && let Some(message) = crate::here::shown(event) {
                let _ = steps.send(message);
            }
        };
        let tell = |app: &Companion, message: ToApp| if wish.is_watched || chats && !plain { app.send_about(wish.id, message) } else { app.send(message) };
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
        let attached = wish.attachment.map(prompt::attached).unwrap_or_default();
        let before = earlier.clone() + &attached + prompt::doubt(wish.is_called, wish.by_phrase(&self.talk));
        let consent = Consent { mode, judge: self.judge.as_mut(), owner: (app.is_some() && wish.is_watched).then_some(ask) };
        let (hands, mut orders) = mpsc::unbounded_channel();
        let (web, mut lookups) = mpsc::unbounded_channel();
        let web = self.talk.searcher.is_some().then_some(web);
        let hands = app.is_some().then_some(hands);
        let proof = wish.share.as_ref().and_then(|share| share.proof);
        let limits = Limits { may_change: proof.is_none(), apps: None };
        let chat = self.talk.chat.clone();
        let book = match &wish.share {
            None if wish.recent(&self.talk).is_some() || wish.attachment.is_some() => Book::new(&mut self.jobs, wish.id, wish.words, None).in_talk(chat.as_deref()),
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
                    None => Agent::listening(phone, &mut self.talk.current, catalog, task, begin, &notify, Some(added)).await,
                }
            };
            tokio::pin!(work);
            loop {
                // what he wants besides is begun as soon as there is room for it
                while let Some(asked) = self.beside.comes_up_beside() {
                    self.opened = None;
                    let giving = Giving { keeper: &self.keeper, habits: &self.habits, choices: &self.choices, catalog, mind: &self.talk.mind, thinker: &self.talk.thinker, spare: &mut self.talk.spare, language: self.talk.language, searcher: self.talk.searcher.as_ref() };
                    let (stock, thinking) = giving.to(&asked);
                    self.beside.begin(asked, stock, thinking);
                }
                tokio::select! {
                    biased;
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
                        // one more request ends nothing where the app shows both, and from afar it comes after this one
                        Some(message @ FromApp::Task { .. }) if self.beside.tells_them_apart() => match Asked::of(&message).filter(|asked| !self.beside.is_written_down(&asked.id)) {
                            Some(asked) => if !self.beside.has_it_read(&asked, &self.talk.thinker) {
                                let is_for_the_service = is_for_the_service(&asked, &self.keeper, &self.beside);
                                self.beside.lines_up(asked, is_for_the_service);
                            },
                            None => self.put_off.push_back(message),
                        },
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
                        Some(FromApp::Say { id, text }) if wish.id == id && proof.is_none() => {
                            added.say(text);
                            if let Some(open) = open_question.take() && let Some(app) = &app {
                                tell(app, ToApp::Expired { about: open.inquiry.id() });
                            }
                        }
                        // one that waits may be begun beside before this is over, and then with what he has added to it
                        Some(FromApp::Say { id, text }) if self.beside.adds(&id, &text) => {}
                        // a job that waits for him hears that when this is over
                        Some(message @ (FromApp::Consent { id: Some(_), .. } | FromApp::Say { .. })) if !is_about(&message, wish.id) => self.put_off.push_back(message),
                        Some(FromApp::Consent { about, is_given, words, .. }) => if let Some(question) = open_question.take_if(|question| question.inquiry.id() == about) {
                            match question.respond(is_given, words, added) {
                                Ok(person) => self.approved.extend(person),
                                Err(about) => if let Some(app) = app.as_ref().filter(|_| wish.share.is_none()) { tell(app, ToApp::Expired { about }) },
                            }
                        },
                        Some(FromApp::Note { text }) => info!(text, "app note"),
                        Some(FromApp::Memory { correction }) => self.keeper.postponed.push(correction),
                        Some(FromApp::Brain { wish }) => self.brains.postponed.push(wish),
                        // how the phone is reached from now on is heeded after this
                        Some(message @ (FromApp::Local { .. } | FromApp::Place { .. } | FromApp::Reached { .. } | FromApp::HasLetGo { .. } | FromApp::Took(_) | FromApp::Keeps { .. })) => self.put_off.push_back(message),
                        Some(message) if shift::comes_next(&message) => {
                            if let FromApp::Stop { id } = &message {
                                self.beside.drops(id);
                            }
                            // where several are under way he says which of them is to end
                            let is_about_another = self.beside.tells_them_apart() && !is_about(&message, wish.id);
                            // makes way as soon as the step at hand is over; a job goes on later, and planned work is finished first
                            if shift::ends_the_work(&message) && !is_about_another && (wish.is_watched || wish.share.is_some()) {
                                open_question = None;
                                let _ = stop.send(true);
                            }
                            self.put_off.push_back(message);
                        }
                        _ => {}
                    },
                    Some(message) = news.recv() => if let Some(app) = &app { tell(app, message) },
                    outcome = &mut work => break outcome,
                    Some(wanted) = self.beside.wants.recv() => match wanted.op {
                        // out of reach of this Mac nobody does anything on the phone for it any more
                        _ if !self.beside.goes_on_beside() => self.beside.hangs_up_on(&wanted.lane),
                        // if he allows that it is opened for whatever he wants, as soon as this is over
                        BridgeOp::IsLocked if !self.choices.now().opens_when_asked => self.beside.hears_of_the_lock(wanted, asks_lock),
                        _ => self.beside.answers(&wanted, beside::known(&wanted.op, self.apps.all())),
                    },
                    Some(over) = self.beside.overs.recv() => self.beside.ended.push_back(over),
                    Some(read) = self.beside.reads.recv() => self.beside.has_read(read),
                    // in a test he says the next thing while this is under way. Our app is not opened for it, because that would take the screen
                    Some(words) = self.rehearsals.recv(), if app.is_some() && self.beside.goes_on_beside() => if let Some(app) = &app {
                        app.send(ToApp::Rehearse { link: companion::rehearsal_link(self.pairing.key(), &words) });
                    },
                    (id, op) = asked(&mut pump) => match &app {
                        Some(app) => app.send(ToApp::Bridge { id, op }),
                        None => if let Some(pump) = &mut pump { pump.hang_up() },
                    },
                    Some((inquiry, reply)) = questions.recv() => {
                        info!("the owner is asked");
                        // dropped, it counts as not answered, and never as a yes
                        if let Some(app) = &app && !added.pending() {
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
                    Some(Question { purpose, text, opening, writing, mut reply }) = lookups.recv() => {
                        if reply.is_closed() { continue }
                        let begun = if purpose == Purpose::Owner { ahead.take() } else { None };
                        let is_taken = begun.as_ref().is_some_and(|ahead| ahead.started.elapsed() < STILL_TRUE && fold(&text) == fold(&ahead.words));
                        if let Some(ahead) = &begun {
                            info!(is_taken, ms = ahead.started.elapsed().as_millis(), "searched ahead");
                        }
                        let Some(searcher) = &mut self.talk.searcher else { continue };
                        let answer = match begun.filter(|_| is_taken) {
                            Some(ahead) => futures_util::future::Either::Left(ahead.answer(opening, writing)),
                            None => futures_util::future::Either::Right(searcher.answer(purpose, text, opening, writing)),
                        };
                        tokio::spawn(async move {
                            tokio::select! {
                                biased;
                                () = reply.closed() => {}
                                found = answer => drop(reply.send(found.map_err(|error| Failure::new(&error, error.to_string())))),
                            }
                        });
                    },
                }
            }
        };
        // The last update may have been written in the same poll that finished the request.
        if let Some(app) = &app {
            while let Ok(message) = news.try_recv() {
                tell(app, message);
            }
        }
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
                // what he has added is written down nowhere, so without him nobody could go on with it
                None if wish.is_watched && wish.is_called && wish.attachment.is_none() && !is_deed => self.broke = Some((earlier, trail)),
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
            // he may have gone on about what he had added before, and then the lines are full of it
            let may_learn = !self.talk.has_attachment;
            if proof.is_none() && may_learn {
                self.keeper.walked(report, now().date());
            }
            if let Some(pattern) = &pattern {
                self.last_habit = Some((pattern.clone(), Instant::now()));
            }
            match &wish.share {
                None if added.is_empty() && may_learn => {
                    let heard = self.talk.just_now().map(|(_, heard)| heard.to_owned());
                    self.draw_lesson(wish.request, pattern.as_deref(), report, phone.is_in_reach(), heard.as_deref())?;
                    if wish.is_watched && wish.is_called && phone.is_in_reach() {
                        let approved = self.approved.clone();
                        self.keep_way(wish.words, told.as_ref(), report, &approved, heard.as_deref())?;
                    }
                }
                // whether that was right nobody knows before its proof was read
                Some(Share { part, alone: Some(alone), .. }) => self.unproven = Some(Unproven { job: wish.id.to_owned(), part: *part, said: alone.said.clone(), pattern, report: report.clone() }),
                _ => {}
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
    use std::collections::VecDeque;

    use super::*;
    use crate::brain::BrainError;
    use crate::consent::Judge;
    use crate::core::{atlas::{Atlas, Told}, numbers::Numbers};
    use crate::ports::Mind;
    use crate::seal::Seal;
    use crate::store::{Layouts, Passing, Plans};

    struct Script(Vec<String>);

    impl Mind for Script {
        async fn ask(&mut self, message: &str, _: Option<&[u8]>) -> Result<(), BrainError> {
            self.0.push(message.to_owned());
            Ok(())
        }

        async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
            Ok(Some(if self.0.len() == 1 { "schedule \"daily 08:00\" \"hava durumunu söyle\"" } else { "answer \"Peki.\"" }.into()))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn chat_words_go_back_to_the_service_agent_without_agreement() {
        let (ask, mut questions) = mpsc::unbounded_channel();
        let added = Additions::default();
        let (_stop, stopped) = watch::channel(false);
        let mut mind = Script(Vec::new());
        let mut plans = Plans::none();
        let (mut jobs, mut phone) = (Passing::default(), Afar);
        let task = Task {
            request: "planla", words: "planla", plans: &mut plans, layouts: &mut Layouts::none(), facts: Vec::new(), before: String::new(),
            way: String::new(), atlas: &Atlas::default(), numbers: &mut Numbers::default(), told: &mut Told::new(), his: Vec::new(),
            is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
            consent: Consent { mode: Mode::Ask, judge: None, owner: Some(ask) }, book: Book::new(&mut jobs, "a", "planla", None),
            hands: None, web: None, vault: &[], stopped,
        };
        let catalog = Catalog::new(Vec::new());
        let (report, person) = tokio::join!(Agent::listening(&mut phone, &mut mind, &catalog, task, Start::Blank, &|_| {}, Some(&added)), async {
            let (inquiry, reply) = questions.recv().await.expect("a card");
            OpenQuestion { inquiry, reply }.respond(true, Some("yalnız bugün".into()), &added)
        });
        assert_eq!(person, Ok(None));
        assert_eq!(report.expect("a report").outcome, Outcome::Answer("Peki.".into()));
        assert!(plans.all().is_empty() && mind.0[1].contains("yalnız bugün"));
    }

    /// Says one of these after the other, each after a question.
    struct Turns(VecDeque<&'static [&'static str]>, VecDeque<&'static str>);

    impl Turns {
        fn new(turns: &[&'static [&'static str]]) -> Self { Self(turns.iter().copied().collect(), VecDeque::new()) }
    }

    impl Mind for Turns {
        async fn ask(&mut self, _: &str, _: Option<&[u8]>) -> Result<(), BrainError> {
            self.1 = self.0.pop_front().unwrap_or_default().iter().copied().collect();
            Ok(())
        }

        async fn next_line(&mut self) -> Result<Option<String>, BrainError> { Ok(self.1.pop_front().map(str::to_owned)) }
    }

    /// Whoever judges hears his words, too, and says then that he has asked for it. Only his key agrees.
    #[tokio::test(start_paused = true)]
    async fn chat_words_on_a_card_leave_the_next_press_to_his_key() {
        const PLAN: &str = "schedule \"daily 08:00\" \"hava durumunu söyle\"";
        let folder = std::env::temp_dir().join(format!("freefall-words-{}", std::process::id()));
        let mut plans = Plans::load_from(&folder, &Seal::new(&[7; 32])).expect("a folder of its own");
        let (ask, mut questions) = mpsc::unbounded_channel();
        let added = Additions::default();
        let (_stop, stopped) = watch::channel(false);
        let (mut mind, mut judge) = (Turns::new(&[&[PLAN], &[PLAN, "answer \"Planladım.\""]]), Judge::new(Turns::new(&[&["unsure"], &["asked"]])));
        let (mut jobs, mut phone) = (Passing::default(), Afar);
        let task = Task {
            request: "planla", words: "planla", plans: &mut plans, layouts: &mut Layouts::none(), facts: Vec::new(), before: String::new(),
            way: String::new(), atlas: &Atlas::default(), numbers: &mut Numbers::default(), told: &mut Told::new(), his: Vec::new(),
            is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
            consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: Some(ask) }, book: Book::new(&mut jobs, "a", "planla", None),
            hands: None, web: None, vault: &[], stopped,
        };
        let catalog = Catalog::new(Vec::new());
        let (report, cards) = tokio::join!(Agent::listening(&mut phone, &mut mind, &catalog, task, Start::Blank, &|_| {}, Some(&added)), async {
            let mut cards = 0;
            while let Some((inquiry, reply)) = questions.recv().await {
                let words = (cards == 0).then(|| "olur, ama adı kısa olsun".to_owned());
                OpenQuestion { inquiry, reply }.respond(true, words, &added).expect("somebody waits for it");
                cards += 1;
            }
            cards
        });
        assert_eq!((report.expect("a report").outcome, cards, plans.all().len()), (Outcome::Answer("Planladım.".into()), 2, 1));
        std::fs::remove_dir_all(folder).expect("clean up");
    }
}
