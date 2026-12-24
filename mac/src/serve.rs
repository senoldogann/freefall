//! The part that runs all the time: waits for the phone, listens to the owner, keeps appointments.

use std::time::{Duration, Instant};

use jiff::Zoned;
use jiff::civil::DateTime;
use tokio::sync::{mpsc, watch};

use crate::agent::{Agent, AgentError, Event, Outcome, Task};
use crate::brain::{Brain, BrainError};
use crate::companion::{Companion, FromApp, Kind, ToApp};
use crate::core::catalog::Catalog;
use crate::core::guard::Reach;
use crate::core::schedule::{self, Plan};
use crate::phone::{Phone, PhoneError};
use crate::store::{self, Plans, StoreError};

const TICK: Duration = Duration::from_millis(250);
const BETWEEN_SEARCHES: Duration = Duration::from_secs(2);
/// After this long a new request starts a new conversation.
const MEMORY: Duration = Duration::from_secs(180);
/// Long enough for the app to say what came of a plan before the phone goes back to sleep.
const TIME_TO_SAY_IT: Duration = Duration::from_secs(12);
const APP: &str = "dev.freefall.app";

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error(transparent)]
    Brain(#[from] BrainError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Phone(#[from] PhoneError),
}

pub async fn serve(udid: &str, model: &str) -> Result<(), ServeError> {
    let mut service = Service {
        udid: udid.to_owned(),
        talk: Conversation::new(model)?,
        plans: Plans::load()?,
        last_check: now(),
        is_passcode_wrong: false,
    };
    let mut was_missing = false;
    loop {
        match Phone::connect(udid).await {
            Ok(phone) => {
                was_missing = false;
                println!("the phone is here");
                match service.attend(phone).await {
                    Err(ServeError::Phone(error)) => println!("the phone is gone: {error}"),
                    Err(error) => return Err(error),
                    Ok(()) => {}
                }
            }
            Err(error) if !was_missing => {
                was_missing = true;
                println!("waiting for the phone: {error}");
            }
            Err(_) => {}
        }
        tokio::time::sleep(BETWEEN_SEARCHES).await;
    }
}

fn now() -> DateTime {
    Zoned::now().datetime()
}

/// A Claude process with the talk so far, and a fresh one that is already warm for the next talk.
struct Conversation {
    model: String,
    current: Brain,
    spare: Brain,
    last_used: Option<Instant>,
}

impl Conversation {
    fn new(model: &str) -> Result<Self, BrainError> {
        Ok(Self { model: model.to_owned(), current: Brain::start(model)?, spare: Brain::start(model)?, last_used: None })
    }

    /// Whether the next request belongs to what was just talked about. If not, a new conversation begins.
    fn goes_on(&mut self) -> Result<bool, BrainError> {
        match self.last_used {
            Some(last) if last.elapsed() < MEMORY => return Ok(true),
            Some(_) => self.start_over()?,
            None => {}
        }
        Ok(false)
    }

    fn start_over(&mut self) -> Result<(), BrainError> {
        self.current = std::mem::replace(&mut self.spare, Brain::start(&self.model)?);
        self.last_used = None;
        Ok(())
    }
}

struct Service {
    udid: String,
    talk: Conversation,
    plans: Plans,
    last_check: DateTime,
    /// The phone refused the passcode; trying it again could lock the owner out.
    is_passcode_wrong: bool,
}

/// What the owner said, or what was planned.
struct Wish<'a> {
    request: &'a str,
    words: &'a str,
    /// Plans have nothing to do with what was just talked about.
    is_new_talk: bool,
}

impl Service {
    /// Returns when the phone has gone.
    async fn attend(&mut self, mut phone: Phone) -> Result<(), ServeError> {
        let catalog = Catalog::new(phone.apps().await?);
        let mut app: Option<Companion> = None;
        let mut opened_early = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let message = tokio::select! {
                message = next(&mut app) => Some(message),
                _ = ticks.tick() => None,
            };
            match message {
                Some(None) => {
                    println!("the app is gone");
                    app = None;
                }
                Some(Some(FromApp::Hello | FromApp::Stop)) => {}
                Some(Some(FromApp::Note { text })) => println!("app: {text}"),
                // the app somebody talks about can open before the sentence is over
                Some(Some(FromApp::Hearing { text })) => {
                    if let Some(named) = catalog.mentioned(&text)
                        && opened_early.as_ref() != Some(&named.bundle_id)
                    {
                        opened_early = Some(named.bundle_id.clone());
                        println!("opening early");
                        phone.open(&named.bundle_id, None).await?;
                    }
                }
                Some(Some(FromApp::Task { text })) => {
                    opened_early = None;
                    let wish = Wish { request: &text, words: &text, is_new_talk: false };
                    let result = self.fulfil(wish, &mut phone, &catalog, app.as_mut()).await?;
                    if let Some(app) = &app {
                        app.send(result);
                    }
                }
                None => {
                    if app.is_none() {
                        app = Companion::connect(&self.udid).await;
                        match &app {
                            Some(app) => {
                                println!("the app is here");
                                app.send(ToApp::ready());
                            }
                            None if !phone.eyes().is_open() => return Ok(()),
                            None => {}
                        }
                    }
                    let now = now();
                    for plan in schedule::due(self.plans.all(), self.last_check, now) {
                        self.keep_appointment(&plan, &mut phone, &catalog, &mut app).await?;
                    }
                    self.last_check = now;
                    self.plans.forget_past(now)?;
                }
            }
        }
    }

    async fn keep_appointment(&mut self, plan: &Plan, phone: &mut Phone, catalog: &Catalog, app: &mut Option<Companion>) -> Result<(), ServeError> {
        println!("a plan is due");
        let was_locked = phone.is_locked().await?;
        let wish = Wish { request: &plan.task, words: &plan.words, is_new_talk: true };
        let result = self.fulfil(wish, phone, catalog, None).await?;
        // the owner hears of it from the app, which has to be in front to speak
        phone.open(APP, None).await?;
        for _ in 0..20 {
            if app.is_some() {
                break;
            }
            tokio::time::sleep(TICK).await;
            *app = Companion::connect(&self.udid).await;
        }
        if let Some(app) = app {
            app.send(ToApp { request: Some(plan.task.clone()), ..result });
        }
        if was_locked {
            tokio::time::sleep(TIME_TO_SAY_IT).await;
            phone.lock().await?;
        }
        Ok(())
    }

    async fn open_up(&mut self, phone: &mut Phone) -> Result<Result<(), &'static str>, PhoneError> {
        if !phone.is_locked().await? {
            return Ok(Ok(()));
        }
        let Some(passcode) = store::passcode(&self.udid) else { return Ok(Err("Telefon kilitliydi ve şifresini bilmiyorum.")) };
        if self.is_passcode_wrong {
            return Ok(Err("Telefon kilitliydi, bildiğim şifre yanlış."));
        }
        if phone.unlock(&passcode).await? {
            return Ok(Ok(()));
        }
        self.is_passcode_wrong = true;
        Ok(Err("Telefonun kilidini açamadım. Şifre yanlış olabilir, bir daha denemeyeceğim."))
    }

    async fn fulfil(&mut self, wish: Wish<'_>, phone: &mut Phone, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<ToApp, ServeError> {
        // another program that reads the screen ends our reading of it
        if !phone.eyes().is_open() {
            *phone = Phone::connect(&self.udid).await?;
        }
        if let Err(why) = self.open_up(phone).await? {
            return Ok(ToApp::result(Kind::Failed, why));
        }
        if wish.is_new_talk && self.talk.last_used.is_some() {
            self.talk.start_over()?;
        }
        let is_following = self.talk.goes_on()?;
        let (stop, stopped) = watch::channel(false);
        let (steps, mut news) = mpsc::unbounded_channel();
        // what the owner wrote or read stays out of the log unless it is asked for
        let is_traced = std::env::var_os("FREEFALL_TRACE").is_some();
        let notify = move |event: Event| match event {
            Event::Starting { what } => {
                let _ = steps.send(what);
            }
            Event::Step { line, ms, problem } if is_traced => println!("  {line}  {ms:.0} ms  {}", problem.unwrap_or_default()),
            Event::Thought { ms } => println!("thought {ms:.0} ms"),
            Event::Step { .. } | Event::Shown { .. } => {}
        };
        let start = Instant::now();
        let task = Task { request: wish.request, words: wish.words, plans: &mut self.plans, is_following, reach: Reach::Everything, stopped };
        let outcome = {
            let work = Agent::run(phone, &mut self.talk.current, catalog, task, &notify);
            tokio::pin!(work);
            loop {
                tokio::select! {
                    outcome = &mut work => break outcome,
                    Some(what) = news.recv() => if let Some(app) = &app { app.send(ToApp::result(Kind::Working, &what)) },
                    message = heard(&mut app) => if message == Some(FromApp::Stop) { let _ = stop.send(true); },
                }
            }
        };
        println!("finished in {:.1} s", start.elapsed().as_secs_f64());
        self.talk.last_used = Some(Instant::now());
        Ok(match outcome {
            Ok(Outcome::Done(text)) => ToApp::result(Kind::Done, &text),
            Ok(Outcome::Answer(text)) => ToApp::result(Kind::Answer, &text),
            Ok(Outcome::Failed(text)) => ToApp::result(Kind::Failed, &text),
            Ok(Outcome::Stopped) => ToApp::result(Kind::Failed, "Durdurdum."),
            Err(AgentError::Brain(error)) => {
                println!("claude failed: {error}");
                self.talk.start_over()?;
                ToApp::result(Kind::Failed, "Claude'a ulaşamadım. Mac'te oturum açık mı?")
            }
            Err(error) => {
                println!("the task broke off: {error}");
                ToApp::result(Kind::Failed, "Telefonla bağlantım koptu.")
            }
        })
    }
}

/// The app's next message, `None` when it has gone. Without an app this never ends.
async fn next(app: &mut Option<Companion>) -> Option<FromApp> {
    match app {
        Some(app) => app.incoming.recv().await,
        None => std::future::pending().await,
    }
}

/// The same while a task runs; an app that has gone says nothing more.
async fn heard(app: &mut Option<&mut Companion>) -> Option<FromApp> {
    match app {
        Some(app) => match app.incoming.recv().await {
            Some(message) => Some(message),
            None => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
}
