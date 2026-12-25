//! The part that runs all the time: waits for the phone, listens to the owner, keeps appointments.

mod shift;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use jiff::Zoned;
use jiff::civil::DateTime;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::{info, warn};

use crate::agent::{self, Agent, AgentError, Errand, Event, Outcome, Proof, Report, Task};
use crate::brain::{self, Brain, BrainError};
use crate::companion::{self, Companion, FromApp, Missing, PlanLine, ToApp};
use crate::consent::{self, Consent};
use crate::control;
use crate::core::account::{self, SignIn};
use crate::core::catalog::Catalog;
use crate::core::guard::Limits;
use crate::core::habit;
use crate::core::prompt;
use crate::core::schedule::{self, Plan};
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::jobs::{self, Book, Runner};
use crate::phone::{self, Phone, PhoneError, Unlocking};
use crate::remote;
use crate::setup;
use crate::store::{self, Choices, Habits, Jobs, Plans, StoreError};
use crate::teacher;
use crate::way::{Kind, Way};

const TICK: Duration = Duration::from_secs(1);
const BETWEEN_REPAIRS: Duration = Duration::from_secs(60);
const BETWEEN_LOOKS_AT_SIGN_IN: Duration = Duration::from_secs(6 * 60 * 60);
/// How often to look for an app that was just opened.
const GLANCE: Duration = Duration::from_millis(250);
/// Shorter than the pause after which the app takes a sentence for finished.
const SHORT_PAUSE: Duration = Duration::from_millis(300);
const BETWEEN_SEARCHES: Duration = Duration::from_secs(2);
/// After this long a new request starts a new conversation.
const MEMORY: Duration = Duration::from_secs(180);
/// "Hayır, o değil" is about something that happened no longer ago than this.
const REGRET: Duration = Duration::from_secs(90);
/// Long enough for the app to say what came of a plan before the phone goes back to sleep.
const TIME_TO_SAY_IT: Duration = Duration::from_secs(12);
const TIME_TO_APPEAR: Duration = Duration::from_secs(6);
/// A sentence that nobody finishes for this long is not waited for any more.
const SENTENCE: Duration = Duration::from_secs(10);
const BROKE_OFF: &str = "Telefonla bağlantım koptu, iş yarım kalmış olabilir.";
const APP: &str = "dev.freefall.app";

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error(transparent)]
    Brain(#[from] BrainError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Phone(#[from] PhoneError),
    #[error("cannot listen to commands on this Mac: {0}")]
    Control(#[from] std::io::Error),
}

pub async fn serve(udid: &str, model: &str) -> Result<(), ServeError> {
    let jobs = Jobs::load()?;
    let mut service = Service {
        udid: udid.to_owned(),
        way: Way::new(udid, store::anywhere(udid)?),
        key: store::shared_key()?,
        talk: Conversation::new(model)?,
        judge: judge()?,
        plans: Plans::load()?,
        is_passcode_wrong: false,
        is_paired: false,
        last: shift::left_over(&jobs),
        rehearsals: control::listen()?,
        habits: Habits::load()?,
        choices: Choices::load()?,
        lessons: mpsc::unbounded_channel(),
        last_habit: None,
        sign_in: None,
        sign_ins: watch_sign_in(),
        jobs,
        runner: Runner::default(),
        put_off: VecDeque::new(),
        last_app: String::new(),
        opened: None,
    };
    let mut was_missing = false;
    let mut brought_back: Option<Instant> = None;
    loop {
        match Phone::connect(&mut service.way).await {
            Ok(phone) => {
                was_missing = false;
                info!(way = ?phone.way(), "phone connected");
                match service.attend(phone).await {
                    Err(ServeError::Phone(error)) => info!(%error, "phone lost"),
                    Err(error) => return Err(error),
                    Ok(()) => info!("phone gone or asleep"),
                }
            }
            // after an update of iOS, or on a phone Xcode has not seen yet
            Err(PhoneError::Missing(what)) if brought_back.is_none_or(|last| last.elapsed() > BETWEEN_REPAIRS) => {
                brought_back = Some(Instant::now());
                info!(what, is_back = setup::bring_tools_back(udid).await, "the phone had lost Xcode's tools");
            }
            Err(error) if !was_missing => {
                was_missing = true;
                info!(%error, "waiting for the phone");
            }
            Err(_) => {}
        }
        tokio::time::sleep(BETWEEN_SEARCHES).await;
    }
}

/// Looks at the sign-in now and then. It ends after some weeks, and then nothing works any more.
fn watch_sign_in() -> mpsc::UnboundedReceiver<SignIn> {
    let (tell, sign_ins) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            match brain::sign_in().await {
                Ok(sign_in) => {
                    if tell.send(sign_in).is_err() {
                        return;
                    }
                }
                Err(error) => warn!(%error, "cannot tell how claude is signed in"),
            }
            tokio::time::sleep(BETWEEN_LOOKS_AT_SIGN_IN).await;
        }
    });
    sign_ins
}

fn judge() -> Result<Brain, BrainError> {
    Brain::start(consent::JUDGE_MODEL, consent::JUDGE)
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
        Ok(Self { model: model.to_owned(), current: Brain::start(model, prompt::SYSTEM)?, spare: Brain::start(model, prompt::SYSTEM)?, last_used: None })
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
        let allowance = std::mem::take(&mut self.current.allowance);
        self.current = std::mem::replace(&mut self.spare, Brain::start(&self.model, prompt::SYSTEM)?);
        self.current.allowance = allowance;
        self.last_used = None;
        Ok(())
    }
}

struct Service {
    udid: String,
    way: Way,
    /// Known to the app on the phone and to nobody else.
    key: Vec<u8>,
    talk: Conversation,
    /// The second opinion on steps that cannot be undone.
    judge: Brain,
    plans: Plans,
    /// The phone refused the passcode; trying it again could lock the owner out.
    is_passcode_wrong: bool,
    /// The app was told the key. It is told once; an app that forgets it asks the owner.
    is_paired: bool,
    /// The app asks again for a task whose result it did not get. The task is not done again for that.
    last: Option<Begun>,
    rehearsals: mpsc::UnboundedReceiver<String>,
    habits: Habits,
    choices: Choices,
    /// Habits come in from here when they are ready; nobody waits for them.
    lessons: (mpsc::UnboundedSender<Lesson>, mpsc::UnboundedReceiver<Lesson>),
    /// The habit that was used or learned last, in case it was the wrong one.
    last_habit: Option<(String, Instant)>,
    /// Nil until Claude Code has told.
    sign_in: Option<SignIn>,
    sign_ins: mpsc::UnboundedReceiver<SignIn>,
    /// What takes several parts, and how far it is.
    jobs: Jobs,
    runner: Runner,
    /// What the owner wanted while something was being done. It comes next.
    put_off: VecDeque<FromApp>,
    /// The app the last part of a job was about.
    last_app: String,
    /// When something was done last on a phone that was opened for a job.
    opened: Option<Instant>,
}

/// A pattern and its lines.
type Lesson = (String, Vec<String>);

/// A request that needs no thinking.
struct Known {
    /// Nil for what needs no habit, such as opening an app.
    pattern: Option<String>,
    lines: Vec<String>,
}

/// A task that is not begun a second time, and what the app is to hear if it asks for it once more.
struct Begun {
    id: String,
    result: ToApp,
}

/// A question that was put to the model before the owner had finished speaking.
struct Guess {
    words: String,
    screen: Screen,
    is_following: bool,
}

/// What the owner said, or what was planned.
struct Wish<'a> {
    /// What it is written down under.
    id: &'a str,
    /// The owner waits for it in the app, which knows the number, and can be asked.
    is_watched: bool,
    request: &'a str,
    words: &'a str,
    /// Plans have nothing to do with what was just talked about.
    is_new_talk: bool,
    share: Option<Share<'a>>,
}

/// The part of a job that a wish is about.
struct Share<'a> {
    part: usize,
    /// If it is only to be looked whether it is done.
    proof: Option<&'a Proof>,
}

impl Service {
    /// Returns when the phone has gone.
    async fn attend(&mut self, mut phone: Phone) -> Result<(), ServeError> {
        let catalog = Catalog::new(phone.apps().await?);
        let mut news = phone.tell_about(&[companion::AWAKE, phone::LOCK_CHANGED]).await?;
        let mut app = self.find_app(&mut phone).await?;
        self.runner.wake();
        phone.is_locked().await?;
        let mut opened_early = None;
        let mut hearing: Option<(String, Instant)> = None;
        let mut last_word: Option<Instant> = None;
        let mut guess: Option<Guess> = None;
        // what the app said while the screen was read for a guess or while something was being done
        let mut came: Option<Option<FromApp>> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            if came.is_none() {
                came = self.put_off.pop_front().map(Some);
            }
            let is_pause = async {
                match &hearing {
                    Some((_, last)) => tokio::time::sleep_until((*last + SHORT_PAUSE).into()).await,
                    None => std::future::pending().await,
                }
            };
            let is_speaking = last_word.is_some_and(|last| last.elapsed() < SENTENCE);
            let message = tokio::select! {
                // what the owner says comes before the next part of a job, which is the last of these
                biased;
                message = async { match came.take() { Some(message) => message, None => next(&mut app).await } } => Some(message),
                () = is_pause => {
                    let Some((words, since)) = hearing.take() else { continue };
                    if !self.choices.now().opens_when_asked && phone.is_locked().await? {
                        continue;
                    }
                    if words.split_whitespace().count() < 2 || guess.as_ref().is_some_and(|last| fold(&last.words) == fold(&words)) {
                        continue;
                    }
                    let screen = tokio::select! {
                        biased;
                        // an app that is just starting shows nothing for a second or two, and what the owner says goes first
                        message = next(&mut app) => {
                            came = Some(message);
                            hearing = Some((words, since));
                            continue;
                        }
                        screen = agent::read(&phone, &words) => screen,
                    };
                    let Ok(screen) = screen else { continue };
                    guess = match self.think_ahead(words, screen, guess.take(), &catalog).await {
                        // it was only a guess: the sentence itself gets a fresh conversation
                        Err(error) => {
                            warn!(%error, "thinking ahead failed");
                            self.talk.start_over()?;
                            None
                        }
                        Ok(guess) => Some(guess),
                    };
                    continue;
                }
                name = news.next() => {
                    match name.as_deref() {
                        None => return Ok(()),
                        Some(phone::LOCK_CHANGED) => {
                            phone.forget_lock();
                            self.runner.wake();
                            // asked now, so that nobody has to wait for it later
                            info!(is_locked = phone.is_locked().await?, "lock changed");
                        }
                        Some(_) => app = self.find_app(&mut phone).await?,
                    }
                    continue;
                }
                Some((pattern, lines)) = self.lessons.1.recv() => {
                    info!(lines = lines.len(), "habit learned");
                    self.habits.learn(&pattern, lines, now())?;
                    self.last_habit = Some((pattern, Instant::now()));
                    continue;
                }
                Some(sign_in) = self.sign_ins.recv() => {
                    self.sign_in = Some(sign_in);
                    self.show_notices(app.as_ref());
                    continue;
                }
                Some(words) = self.rehearsals.recv() => {
                    phone.open(APP, Some(&companion::rehearsal_link(&self.key, &words))).await?;
                    continue;
                }
                _ = ticks.tick() => None,
                () = std::future::ready(()), if !is_speaking && self.has_work(app.is_some()) => {
                    // whoever does the part takes the place of the Claude that was asked too early
                    if let Some(guess) = guess.take() {
                        self.forget(&guess)?;
                    }
                    self.go_on(&mut phone, &catalog, app.as_mut()).await?;
                    continue;
                }
            };
            match message {
                Some(None) => {
                    info!("app gone");
                    app = None;
                }
                Some(Some(FromApp::Consent { is_given })) => {
                    self.opened = None;
                    self.runner.answer(&mut self.jobs, is_given, now())?;
                    self.show_job(app.as_ref());
                }
                Some(Some(FromApp::Stop { id })) => self.runner.stop(&mut self.jobs, &id)?,
                Some(Some(FromApp::Hello { .. } | FromApp::Proof { .. } | FromApp::Did { .. } | FromApp::Ping)) => {}
                Some(Some(FromApp::Note { text })) => info!(text, "app note"),
                Some(Some(FromApp::Settings { settings })) => {
                    info!(mode = ?settings.mode, "settings");
                    self.choices.change(settings)?;
                }
                Some(Some(FromApp::Place { address })) => {
                    if store::anywhere(&self.udid)?.is_none_or(|known| known.address != address) && remote::is_private(address) {
                        info!("the phone can be reached from anywhere");
                        store::keep_place(address)?;
                        self.way = Way::new(&self.udid, store::anywhere(&self.udid)?);
                        // the way home would end at the door
                        if phone.way() == Kind::Network {
                            return Ok(());
                        }
                    }
                }
                Some(Some(FromApp::Unplan { id })) => {
                    self.plans.remove(id)?;
                    self.show_plans(app.as_ref());
                }
                // the app somebody talks about can open before the sentence is over
                Some(Some(FromApp::Hearing { text })) => {
                    last_word = Some(Instant::now());
                    hearing = Some((text.clone(), Instant::now()));
                    if self.known(&text, &catalog).is_some() {
                        hearing = None;
                        if let Some(app) = &app {
                            app.send(ToApp::Known { text: text.clone() });
                        }
                    }
                    if let Some(named) = catalog.mentioned(&text)
                        && opened_early.as_ref() != Some(&named.bundle_id)
                        && !phone.is_locked().await?
                    {
                        opened_early = Some(named.bundle_id.clone());
                        info!("opening early");
                        phone.open(&named.bundle_id, None).await?;
                    }
                }
                Some(Some(FromApp::Task { id, text })) => {
                    if let Some(last_word) = last_word.take() {
                        info!(quiet_ms = last_word.elapsed().as_millis(), "sentence complete");
                    }
                    opened_early = None;
                    hearing = None;
                    self.recall(&id);
                    if !self.is_begun(&id) {
                        let wish = Wish { id: &id, is_watched: true, request: &text, words: &text, is_new_talk: false, share: None };
                        if let Some(result) = self.fulfil(wish, guess.take(), &mut phone, &catalog, app.as_mut()).await? {
                            self.last = Some(Begun { id: id.clone(), result });
                        }
                    }
                    self.tell_last(app.as_ref());
                    if app.is_some() {
                        self.put_away(&id)?;
                    }
                    self.show_plans(app.as_ref());
                    self.show_notices(app.as_ref());
                    self.show_job(app.as_ref());
                }
                None => {
                    if !phone.is_there() {
                        return Ok(());
                    }
                    if app.is_none() && !phone.eyes().is_open() {
                        phone.reopen_eyes().await?;
                    }
                    self.watch(&mut phone, &catalog, app.as_mut()).await?;
                    self.lock_again(&mut phone, app.is_some()).await?;
                    while let Some(plan) = schedule::due(self.plans.all(), now()) {
                        self.plans.begin(plan.id, now())?;
                        self.keep_appointment(&plan, &mut phone, &catalog, &mut app).await?;
                    }
                }
            }
        }
    }

    /// What to do for a request that was carried out before, or that anybody can understand.
    fn known(&self, words: &str, catalog: &Catalog) -> Option<Known> {
        if let Some((pattern, lines)) = habit::recall(self.habits.all(), words) {
            return Some(Known { pattern: Some(pattern), lines });
        }
        let name = habit::app_to_open(words)?;
        let app = catalog.to_open(&name)?;
        Some(Known { pattern: None, lines: vec![format!("open \"{}\"", app.name), format!("done \"{name} açık.\"")] })
    }

    /// Has a habit made of what just worked, while nobody waits for it.
    fn teach(&self, said: &str, report: &Report) {
        let result = match &report.outcome {
            Outcome::Done(text) | Outcome::Answer(text) => text.clone(),
            _ => return,
        };
        // what the app did by itself carries a date that will be over next time
        // and opening an app needs no lesson
        let is_only_open = report.way.iter().filter(|line| !line.starts_with("done")).all(|line| line.starts_with("open ") && !line.contains("\" at \""));
        if report.thoughts == 0 || is_only_open || report.way.iter().any(|line| ["alarm ", "timer ", "remind ", "event ", "agenda ", "weather ", "schedule "].iter().any(|order| line.starts_with(order))) {
            return;
        }
        let (said, way, page, tell) = (said.to_owned(), report.way.clone(), report.page.clone(), self.lessons.0.clone());
        tokio::spawn(async move {
            match teacher::learn(&teacher::Finished { said: &said, way: &way, result: &result, page: &page }).await {
                Ok(Some(lesson)) => drop(tell.send(lesson)),
                Ok(None) => info!("nothing to learn from that"),
                Err(error) => warn!(%error, "the teacher failed"),
            }
        });
    }

    /// The owner paused. If that was all, the answer is on its way before anybody knows; if not, it is thrown away.
    async fn think_ahead(&mut self, words: String, screen: Screen, last: Option<Guess>, catalog: &Catalog) -> Result<Guess, BrainError> {
        if let Some(last) = last {
            self.forget(&last)?;
        }
        let is_following = self.talk.goes_on()?;
        let message = agent::first_message(&words, is_following, catalog, &self.plans, &screen);
        self.talk.current.ask(&message, None).await?;
        info!("thinking ahead");
        Ok(Guess { words, screen, is_following })
    }

    /// A wrong guess must not become part of a new talk. In one that goes on it is just one more thing that was said.
    fn forget(&mut self, guess: &Guess) -> Result<(), BrainError> {
        if guess.is_following { Ok(()) } else { self.talk.start_over() }
    }

    /// The app on the phone, if it is running and is what it says it is.
    async fn find_app(&mut self, phone: &mut Phone) -> Result<Option<Companion>, PhoneError> {
        match Companion::connect(phone, &self.key).await {
            Ok(app) => {
                info!("app connected");
                self.is_paired = true;
                self.show_plans(Some(&app));
                self.show_notices(Some(&app));
                self.tell_last(Some(&app));
                self.show_job(Some(&app));
                self.runner.wake();
                return Ok(Some(app));
            }
            Err(Missing::Absent) => {}
            Err(Missing::Unpaired) if self.is_paired => {}
            Err(Missing::Unpaired) => {
                info!("introducing this Mac to the app");
                self.is_paired = true;
                phone.open(APP, Some(&companion::pairing_link(&self.key))).await?;
            }
            Err(Missing::Stranger) => warn!("something on the phone answers in the app's place"),
        }
        Ok(None)
    }

    fn show_plans(&self, app: Option<&Companion>) {
        let line = |plan: &Plan| PlanLine { id: plan.id, when: schedule::in_turkish(&plan.when), task: plan.task.clone() };
        if let Some(app) = app {
            app.send(ToApp::Plans { plans: self.plans.all().iter().map(line).collect() });
        }
    }

    fn show_notices(&self, app: Option<&Companion>) {
        if let Some(app) = app {
            app.send(ToApp::Notices { notices: self.notices() });
        }
    }

    fn notices(&self) -> Vec<String> {
        self.sign_in.as_ref().map(|sign_in| account::notices(sign_in, &self.talk.current.allowance, &Zoned::now())).unwrap_or_default()
    }

    async fn keep_appointment(&mut self, plan: &Plan, phone: &mut Phone, catalog: &Catalog, app: &mut Option<Companion>) -> Result<(), ServeError> {
        info!(plan = plan.id, "plan due");
        // for planned work nobody may be there to notice a mistake, so the phone is always asked
        phone.forget_lock();
        let was_locked = phone.is_locked().await?;
        // what is left of the last time is out of date
        if let Some(id) = jobs::unfinished(&self.jobs, &plan.words, true).map(|job| job.id.clone()) {
            self.runner.stop(&mut self.jobs, &id)?;
            self.show_job(app.as_ref());
        }
        let id = shift::fresh_id();
        let wish = Wish { id: &id, is_watched: false, request: &plan.task, words: &plan.words, is_new_talk: true, share: None };
        let result = self.fulfil(wish, None, phone, catalog, app.as_mut()).await?;
        self.put_away(&id)?;
        if result.is_none() {
            self.carry_on(false, phone, catalog, app.as_mut()).await?;
        }
        // the owner hears of it from the app, which has to be in front to speak; a locked phone shows it to nobody
        if !phone.is_locked().await? {
            phone.open(APP, None).await?;
            let start = Instant::now();
            while app.is_none() && start.elapsed() < TIME_TO_APPEAR {
                tokio::time::sleep(GLANCE).await;
                *app = self.find_app(phone).await?;
            }
        }
        match (&*app, result) {
            (Some(app), Some(result)) => {
                let (text, has_worked) = match result {
                    ToApp::Done { text } | ToApp::Answer { text } => (text, true),
                    ToApp::Failed { text } => (text, false),
                    _ => (String::new(), false),
                };
                app.send(ToApp::Report { request: plan.task.clone(), text, has_worked });
            }
            (Some(_), None) => self.carry_on(true, phone, catalog, app.as_mut()).await?,
            (None, _) => {}
        }
        if was_locked && !phone.ask_whether_locked().await? {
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

    async fn work(&mut self, wish: &Wish<'_>, guess: Option<Guess>, phone: &mut Phone, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<Result<Report, AgentError>, ServeError> {
        // another program that reads the screen ends our reading of it
        if !phone.eyes().is_open() {
            *phone = Phone::connect(&mut self.way).await?;
        }
        if let Err(why) = self.open_up(phone).await? {
            return Ok(Ok(Report { outcome: Outcome::Failed(why.to_owned()), way: Vec::new(), page: String::new(), thoughts: 0, is_out_of_date: false }));
        }
        if wish.is_new_talk && self.talk.last_used.is_some() {
            self.talk.start_over()?;
        }
        let guess = match guess {
            Some(guess) if fold(&guess.words) == fold(wish.words) => Some(guess),
            Some(wrong) => {
                self.forget(&wrong)?;
                None
            }
            None => None,
        };
        // whoever says "hayır, o değil" does not want the same again
        if let Some((pattern, _)) = self.last_habit.take_if(|(_, since)| habit::is_correction(wish.words) || since.elapsed() > REGRET)
            && habit::is_correction(wish.words)
        {
            info!("habit forgotten");
            self.habits.forget(&pattern)?;
        }
        let known = if guess.is_none() { self.known(wish.request, catalog) } else { None };
        let (pattern, lines) = known.map_or((None, Vec::new()), |known| (known.pattern, known.lines));
        let is_ahead = guess.is_some();
        let is_following = match &guess {
            Some(guess) => guess.is_following,
            None => self.talk.goes_on()?,
        };
        let (stop, stopped) = watch::channel(false);
        let (steps, mut news) = mpsc::unbounded_channel();
        // what the owner wrote or read stays out of the log unless it is asked for
        let is_traced = std::env::var_os("FREEFALL_TRACE").is_some();
        let notify = move |event: Event| match event {
            Event::Starting { what } => {
                let _ = steps.send(what);
            }
            Event::Step { line, ms, problem } if is_traced => info!(line, ms = ms.round(), problem, "step"),
            Event::Thought { ms } => info!(ms = ms.round(), "thought"),
            Event::Step { .. } | Event::Shown { .. } => {}
        };
        let tell = |app: &Companion, message: ToApp| if wish.is_watched { app.send_about(wish.id, message) } else { app.send(message) };
        if wish.is_watched && wish.share.is_none() {
            self.last = Some(Begun { id: wish.id.to_owned(), result: ToApp::Failed { text: BROKE_OFF.to_owned() } });
        }
        let start = Instant::now();
        // nobody watches planned work, so there is nobody to ask
        let (ask, mut questions) = mpsc::unbounded_channel();
        let mode = if wish.is_watched { self.choices.now().mode(now()) } else { self.choices.now().mode_for_plans(now()) };
        let consent = Consent { mode, judge: &mut self.judge, owner: (app.is_some() && wish.is_watched).then_some(ask) };
        let (hands, mut orders) = mpsc::unbounded_channel();
        let hands = app.is_some().then_some(hands);
        let proof = wish.share.as_ref().and_then(|share| share.proof);
        let limits = Limits { may_change: proof.is_none(), apps: None };
        let book = match &wish.share {
            None => Book::new(&mut self.jobs, wish.id, wish.words, None),
            Some(Share { part, proof: None }) => Book::new(&mut self.jobs, wish.id, wish.words, Some(*part)),
            Some(Share { part, proof: Some(_) }) => Book::shut(&mut self.jobs, wish.id, wish.words, *part),
        };
        let task = Task { request: wish.request, words: wish.words, plans: &mut self.plans, is_following, known: lines, limits, consent, book, hands, stopped };
        let mut open_question: Option<oneshot::Sender<bool>> = None;
        let mut open_order: Option<(String, oneshot::Sender<Result<String, String>>)> = None;
        let outcome = {
            let work = async {
                match proof {
                    Some(proof) => Agent::prove(phone, &mut self.talk.current, catalog, task, proof, &notify).await,
                    None => Agent::run(phone, &mut self.talk.current, catalog, task, guess.map(|guess| guess.screen), &notify).await,
                }
            };
            tokio::pin!(work);
            loop {
                tokio::select! {
                    outcome = &mut work => break outcome,
                    // of a job only the parts are shown
                    Some(text) = news.recv() => if let Some(app) = &app && wish.share.is_none() { tell(app, ToApp::Working { text }) },
                    Some((inquiry, reply)) = questions.recv() => {
                        open_question = Some(reply);
                        if let Some(app) = &app { tell(app, ToApp::Ask { inquiry }) }
                    }
                    Some(Errand { id, order, reply }) = orders.recv() => {
                        open_order = Some((id.clone(), reply));
                        if let Some(app) = &app { tell(app, ToApp::Order { id, order }) }
                    }
                    message = heard(&mut app) => match message {
                        Some(FromApp::Did { id, is_done, text }) => if let Some((_, reply)) = open_order.take_if(|(open, _)| *open == id) { let _ = reply.send(if is_done { Ok(text) } else { Err(text) }); },
                        Some(FromApp::Settings { settings }) => self.choices.change(settings)?,
                        Some(FromApp::Consent { is_given }) => if let Some(reply) = open_question.take() { let _ = reply.send(is_given); },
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
        info!(ms = start.elapsed().as_millis(), is_ahead, "finished");
        self.talk.last_used = Some(Instant::now());
        if let Ok(report) = &outcome {
            if is_traced {
                let page: String = report.page.lines().take(6).collect::<Vec<_>>().join(" / ").chars().take(260).collect();
                info!(outcome = ?report.outcome, page, "result");
            }
            info!(thoughts = report.thoughts, habit = pattern.is_some(), is_out_of_date = report.is_out_of_date, "way");
            if let Some(pattern) = pattern {
                self.habits.use_one(&pattern, !report.is_out_of_date, now())?;
                self.last_habit = Some((pattern, Instant::now()));
            }
            if wish.share.is_none() {
                self.teach(wish.request, report);
            }
        }
        Ok(outcome)
    }

    /// Why Claude did not answer, for the owner.
    fn why_silent(&self, error: &BrainError) -> String {
        match (error, self.notices().into_iter().next()) {
            (BrainError::Costs(_), _) => "Mac'teki Claude artık aboneliğinle çalışmıyor, para harcamamak için durdum. Terminal'de claude auth login yaz.".into(),
            (_, Some(notice)) => notice,
            (_, None) => "Claude'a ulaşamadım. Mac'in internete bağlı mı?".into(),
        }
    }

    /// What the app is told about how it went.
    fn told(&mut self, outcome: Result<Report, AgentError>) -> Result<ToApp, ServeError> {
        Ok(match outcome.map(|report| report.outcome) {
            Ok(Outcome::Done(text)) => ToApp::Done { text },
            Ok(Outcome::Answer(text)) => ToApp::Answer { text },
            Ok(Outcome::Failed(text)) => ToApp::Failed { text },
            Ok(Outcome::Stopped) => ToApp::Failed { text: "Durdurdum.".into() },
            // these have become jobs
            Ok(Outcome::Parts(_) | Outcome::Needs(_)) => ToApp::Failed { text: BROKE_OFF.to_owned() },
            Err(AgentError::Brain(error)) => {
                warn!(%error, "claude failed");
                let text = self.why_silent(&error);
                self.ask_anew()?;
                ToApp::Failed { text }
            }
            Err(error) => {
                warn!(%error, "task broke off");
                ToApp::Failed { text: BROKE_OFF.to_owned() }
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
