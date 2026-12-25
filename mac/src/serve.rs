//! The part that runs all the time: waits for the phone, listens to the owner, keeps appointments.

mod remember;

use std::time::{Duration, Instant};

use jiff::Zoned;
use jiff::civil::DateTime;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::{info, warn};

use crate::agent::{self, Agent, AgentError, Errand, Event, Outcome, Report, Task};
use crate::brain::{self, Brain, BrainError, Mind};
use crate::brains::{self, Brains};
use crate::companion::{self, Companion, FromApp, Missing, PlanLine, ToApp};
use crate::consent::{self, Consent};
use crate::control;
use crate::core::account::{self, SignIn};
use crate::core::catalog::Catalog;
use crate::core::fact;
use crate::core::guard::Limits;
use crate::core::habit;
use crate::core::prompt;
use crate::core::provider::{Provider, Trouble, explain};
use crate::core::schedule::{self, Plan};
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::keeper::Keeper;
use crate::memory;
use crate::phone::{self, Phone, PhoneError, Unlocking};
use crate::remote;
use crate::setup;
use crate::store::{self, Choices, Habits, Plans, StoreError};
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

pub async fn serve(udid: &str) -> Result<(), ServeError> {
    let seal = store::seal()?;
    let brains = Brains::load()?;
    let mind = brains.mind();
    let mut service = Service {
        udid: udid.to_owned(),
        way: Way::new(udid, store::anywhere(udid)?),
        key: store::shared_key()?,
        talk: Conversation::new(&mind)?,
        judge: judge(&mind)?,
        brains,
        plans: Plans::load(&seal)?,
        is_passcode_wrong: false,
        is_paired: false,
        last: None,
        rehearsals: control::listen()?,
        habits: Habits::load(&seal)?,
        keeper: Keeper::load(&seal, mind)?,
        choices: Choices::load()?,
        lessons: mpsc::unbounded_channel(),
        last_habit: None,
        sign_in: None,
        sign_ins: watch_sign_in(),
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

/// Nobody but Claude judges.
fn judge(mind: &Mind) -> Result<Option<Brain>, BrainError> {
    mind.is_claude().then(|| Brain::start(&mind.with_claude(consent::JUDGE_MODEL), consent::JUDGE)).transpose()
}

fn now() -> DateTime {
    Zoned::now().datetime()
}

/// The talk so far, and a fresh one that is already warm for the next.
struct Conversation {
    mind: Mind,
    current: Brain,
    spare: Brain,
    last_used: Option<Instant>,
}

impl Conversation {
    fn new(mind: &Mind) -> Result<Self, BrainError> {
        Ok(Self { mind: mind.clone(), current: Brain::start(mind, prompt::SYSTEM)?, spare: Brain::start(mind, prompt::SYSTEM)?, last_used: None })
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
        self.current = std::mem::replace(&mut self.spare, Brain::start(&self.mind, prompt::SYSTEM)?);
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
    judge: Option<Brain>,
    /// Whom the owner lets think.
    brains: Brains,
    plans: Plans,
    /// The phone refused the passcode; trying it again could lock the owner out.
    is_passcode_wrong: bool,
    /// The app was told the key. It is told once; an app that forgets it asks the owner.
    is_paired: bool,
    /// The app asks again for a task whose result it did not get. The task is not done again for that.
    last: Option<Begun>,
    rehearsals: mpsc::UnboundedReceiver<String>,
    habits: Habits,
    /// What is known about the owner.
    keeper: Keeper,
    choices: Choices,
    /// Habits come in from here when they are ready; nobody waits for them.
    lessons: (mpsc::UnboundedSender<Lesson>, mpsc::UnboundedReceiver<Lesson>),
    /// The habit that was used or learned last, in case it was the wrong one.
    last_habit: Option<(String, Instant)>,
    /// Nil until Claude Code has told.
    sign_in: Option<SignIn>,
    sign_ins: mpsc::UnboundedReceiver<SignIn>,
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
    /// Only what comes from the app has one.
    id: Option<&'a str>,
    request: &'a str,
    words: &'a str,
    /// Plans have nothing to do with what was just talked about.
    is_new_talk: bool,
}

impl Service {
    /// Returns when the phone has gone.
    async fn attend(&mut self, mut phone: Phone) -> Result<(), ServeError> {
        let catalog = Catalog::new(phone.apps().await?);
        self.keeper.meet(&catalog);
        let mut news = phone.tell_about(&[companion::AWAKE, phone::LOCK_CHANGED, phone::FRONT_CHANGED]).await?;
        let mut front = phone.front();
        let mut app = self.find_app(&mut phone).await?;
        phone.is_locked().await?;
        let mut opened_early = None;
        let mut hearing: Option<(String, Instant)> = None;
        let mut last_word: Option<Instant> = None;
        let mut guess: Option<Guess> = None;
        // what the app said while the screen was read for a guess
        let mut came: Option<Option<FromApp>> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let is_pause = async {
                match &hearing {
                    Some((_, last)) => tokio::time::sleep_until((*last + SHORT_PAUSE).into()).await,
                    None => std::future::pending().await,
                }
            };
            let message = tokio::select! {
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
                told = news.next() => {
                    let Some((name, at)) = told else { return Ok(()) };
                    match name.as_str() {
                        phone::LOCK_CHANGED => {
                            phone.forget_lock();
                            // asked now, so that nobody has to wait for it later
                            info!(is_locked = phone.is_locked().await?, "lock changed");
                        }
                        phone::FRONT_CHANGED => {}
                        _ => {
                            app = self.find_app(&mut phone).await?;
                            continue;
                        }
                    }
                    if !phone.is_locked().await? {
                        front.look(at);
                    }
                    continue;
                }
                shown = front.next() => {
                    self.keeper.saw(&shown, now())?;
                    continue;
                }
                Some(found) = self.keeper.found() => {
                    self.learn(&found, &mut guess, app.as_ref())?;
                    continue;
                }
                Some((pattern, lines)) = self.lessons.1.recv() => {
                    info!(lines = lines.len(), "habit learned");
                    self.habits.learn(&pattern, lines, now())?;
                    self.last_habit = Some((pattern, Instant::now()));
                    self.show_memory(app.as_ref(), None);
                    continue;
                }
                Some(news) = self.brains.news() => {
                    self.brains.take(news)?;
                    self.show_brains(app.as_ref());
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
            };
            match message {
                Some(None) => {
                    info!("app gone");
                    app = None;
                }
                Some(Some(FromApp::Hello { .. } | FromApp::Proof { .. } | FromApp::Consent { .. } | FromApp::Did { .. } | FromApp::Stop | FromApp::Ping)) => {}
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
                Some(Some(FromApp::Memory { correction })) => self.correct(&correction, &mut guess, app.as_ref())?,
                Some(Some(FromApp::Brain { wish })) => self.choose(wish, &mut guess, app.as_ref())?,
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
                        self.keeper.opened(&named.bundle_id);
                    }
                }
                Some(Some(FromApp::Task { id, text })) => {
                    if let Some(last_word) = last_word.take() {
                        info!(quiet_ms = last_word.elapsed().as_millis(), "sentence complete");
                    }
                    opened_early = None;
                    hearing = None;
                    let result = match &self.last {
                        Some(last) if last.id == id => last.result.clone(),
                        _ => {
                            let wish = Wish { id: Some(&id), request: &text, words: &text, is_new_talk: false };
                            let begun = Instant::now();
                            let result = self.fulfil(wish, guess.take(), &mut phone, &catalog, app.as_mut()).await?;
                            self.keeper.worked(begun);
                            result
                        }
                    };
                    if let Some(app) = &app {
                        app.send_about(&id, result.clone());
                    }
                    self.last = Some(Begun { id, result });
                    self.show_plans(app.as_ref());
                    self.show_memory(app.as_ref(), None);
                    self.show_notices(app.as_ref());
                }
                None => {
                    if !phone.is_there() {
                        return Ok(());
                    }
                    if app.is_none() && !phone.eyes().is_open() {
                        phone.reopen_eyes().await?;
                    }
                    while let Some(plan) = schedule::due(self.plans.all(), now()) {
                        self.plans.begin(plan.id, now())?;
                        let begun = Instant::now();
                        self.keep_appointment(&plan, &mut phone, &catalog, &mut app).await?;
                        self.keeper.worked(begun);
                    }
                    for wish in std::mem::take(&mut self.brains.postponed) {
                        self.choose(wish, &mut guess, app.as_ref())?;
                    }
                    for correction in std::mem::take(&mut self.keeper.postponed) {
                        self.correct(&correction, &mut guess, app.as_ref())?;
                    }
                    if self.keeper.tick(&mut self.habits, now())? {
                        self.show_memory(app.as_ref(), None);
                    }
                }
            }
        }
    }

    /// What to do for a request that was carried out before, or that anybody can understand.
    fn known(&self, words: &str, catalog: &Catalog) -> Option<Known> {
        // nobody has to think about what `obey` answers
        if self.keeper.command(words, now().date()).is_some() {
            return Some(Known { pattern: None, lines: Vec::new() });
        }
        let names = self.keeper.names(now().date());
        if let Some((pattern, lines)) = habit::recall(self.habits.all(), words, &names) {
            return Some(Known { pattern: Some(pattern), lines });
        }
        let name = habit::app_to_open(words)?;
        let app = catalog.to_open(fact::meant(&names, &name).unwrap_or(&name))?;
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
        // and what he only wants known is no work to do again
        if report.thoughts == 0 || is_only_open || memory::is_telling(said) || report.way.iter().any(|line| ["alarm ", "timer ", "remind ", "event ", "agenda ", "weather ", "schedule "].iter().any(|order| line.starts_with(order))) {
            return;
        }
        let (said, way, page, tell) = (said.to_owned(), report.way.clone(), report.page.clone(), self.lessons.0.clone());
        let (mind, names) = (self.talk.mind.clone(), self.keeper.names(now().date()));
        tokio::spawn(async move {
            match teacher::learn(&mind, &teacher::Finished { said: &said, way: &way, result: &result, page: &page, names: &names }).await {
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
        let facts = self.keeper.tell(&words, is_following, now().date());
        let message = agent::first_message(&words, is_following, catalog, &self.plans, &facts, &screen);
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
                self.show_memory(Some(&app), None);
                self.show_brains(Some(&app));
                self.show_notices(Some(&app));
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

    /// They are about the owner's plan, which matters only while it is used.
    fn notices(&self) -> Vec<String> {
        let sign_in = self.sign_in.as_ref().filter(|_| self.brains.provider() == Provider::ClaudePlan);
        sign_in.map(|sign_in| account::notices(sign_in, &self.talk.current.allowance(), &Zoned::now())).unwrap_or_default()
    }

    fn show_brains(&self, app: Option<&Companion>) {
        if let Some(app) = app {
            app.send(ToApp::Brains { page: self.brains.page() });
        }
    }

    /// Does what the owner wants on the page "Beyin". If somebody else thinks from now on, everything begins anew.
    fn choose(&mut self, wish: brains::Wish, guess: &mut Option<Guess>, app: Option<&Companion>) -> Result<(), ServeError> {
        if self.brains.obey(wish)? {
            let mind = self.brains.mind();
            guess.take();
            self.talk = Conversation::new(&mind)?;
            self.judge = judge(&mind)?;
            self.keeper.mind = mind;
            self.show_notices(app);
        }
        self.show_brains(app);
        Ok(())
    }

    async fn keep_appointment(&mut self, plan: &Plan, phone: &mut Phone, catalog: &Catalog, app: &mut Option<Companion>) -> Result<(), ServeError> {
        info!(plan = plan.id, "plan due");
        // for planned work nobody may be there to notice a mistake, so the phone is always asked
        phone.forget_lock();
        let was_locked = phone.is_locked().await?;
        let wish = Wish { id: None, request: &plan.task, words: &plan.words, is_new_talk: true };
        let result = self.fulfil(wish, None, phone, catalog, app.as_mut()).await?;
        // the owner hears of it from the app, which has to be in front to speak; a locked phone shows it to nobody
        if !phone.is_locked().await? {
            phone.open(APP, None).await?;
            let start = Instant::now();
            while app.is_none() && start.elapsed() < TIME_TO_APPEAR {
                tokio::time::sleep(GLANCE).await;
                *app = self.find_app(phone).await?;
            }
        }
        if let Some(app) = app {
            let (text, has_worked) = match result {
                ToApp::Done { text } | ToApp::Answer { text } => (text, true),
                ToApp::Failed { text } => (text, false),
                _ => (String::new(), false),
            };
            app.send(ToApp::Report { request: plan.task.clone(), text, has_worked });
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

    async fn fulfil(&mut self, wish: Wish<'_>, guess: Option<Guess>, phone: &mut Phone, catalog: &Catalog, mut app: Option<&mut Companion>) -> Result<ToApp, ServeError> {
        // another program that reads the screen ends our reading of it
        if !phone.eyes().is_open() {
            *phone = Phone::connect(&mut self.way).await?;
        }
        // the owner planned what is planned; whoever speaks to a locked phone may be somebody else
        let may_open = wish.id.is_none() || self.choices.now().opens_when_asked;
        if !may_open && phone.is_locked().await? {
            return Ok(ToApp::Failed { text: "Telefon kilitli. Kilidini açıp yeniden söyle.".into() });
        }
        if let Err(why) = self.open_up(phone).await? {
            return Ok(ToApp::Failed { text: why.to_owned() });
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
        if let Some(id) = wish.id
            && let Some(command) = self.keeper.command(wish.words, now().date())
        {
            return self.obey(command, id, phone, app).await;
        }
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
        let tell = |app: &Companion, message: ToApp| match wish.id {
            Some(id) => app.send_about(id, message),
            None => app.send(message),
        };
        if let Some(id) = wish.id {
            self.last = Some(Begun { id: id.to_owned(), result: ToApp::Failed { text: BROKE_OFF.to_owned() } });
        }
        let start = Instant::now();
        // nobody watches planned work, so there is nobody to ask
        let (ask, mut questions) = mpsc::unbounded_channel();
        let mode = if wish.id.is_some() { self.choices.now().mode(now()) } else { self.choices.now().mode_for_plans(now()) };
        let consent = Consent { mode, judge: self.judge.as_mut(), owner: (app.is_some() && wish.id.is_some()).then_some(ask) };
        let (hands, mut orders) = mpsc::unbounded_channel();
        let hands = app.is_some().then_some(hands);
        let limits = Limits { may_change: true, apps: None };
        // with a guess they were told already
        let facts = if is_ahead { Vec::new() } else { self.keeper.tell(wish.request, is_following, now().date()) };
        let task = Task { request: wish.request, words: wish.words, plans: &mut self.plans, facts, is_following, known: lines, limits, consent, hands, stopped };
        let mut open_question: Option<(String, oneshot::Sender<bool>)> = None;
        let mut approved: Vec<String> = Vec::new();
        let mut open_order: Option<(String, oneshot::Sender<Result<String, String>>)> = None;
        let outcome = {
            let work = Agent::run(phone, &mut self.talk.current, catalog, task, guess.map(|guess| guess.screen), &notify);
            tokio::pin!(work);
            loop {
                tokio::select! {
                    outcome = &mut work => break outcome,
                    Some(text) = news.recv() => if let Some(app) = &app { tell(app, ToApp::Working { text }) },
                    Some((inquiry, reply)) = questions.recv() => {
                        open_question = Some((inquiry.place.clone(), reply));
                        if let Some(app) = &app { tell(app, ToApp::Ask { inquiry }) }
                    }
                    Some(Errand { id, order, reply }) = orders.recv() => {
                        open_order = Some((id.clone(), reply));
                        if let Some(app) = &app { tell(app, ToApp::Order { id, order }) }
                    }
                    message = heard(&mut app) => match message {
                        Some(FromApp::Did { id, is_done, text }) => if let Some((_, reply)) = open_order.take_if(|(open, _)| *open == id) { let _ = reply.send(if is_done { Ok(text) } else { Err(text) }); },
                        Some(FromApp::Settings { settings }) => self.choices.change(settings)?,
                        Some(FromApp::Stop) => {
                            open_question = None;
                            let _ = stop.send(true);
                        }
                        Some(FromApp::Consent { is_given }) => if let Some((place, reply)) = open_question.take() {
                            approved.extend(remember::person(&place).filter(|_| is_given));
                            let _ = reply.send(is_given);
                        },
                        Some(FromApp::Memory { correction }) => self.keeper.postponed.push(correction),
                        Some(FromApp::Brain { wish }) => self.brains.postponed.push(wish),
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
            self.teach(wish.request, report);
            if report.thoughts == 0 && !is_ahead {
                self.keeper.untell();
            }
        }
        let way = outcome.as_ref().map(|report| report.way.clone()).unwrap_or_default();
        let result = match outcome.map(|report| report.outcome) {
            Ok(Outcome::Done(text)) => ToApp::Done { text },
            Ok(Outcome::Answer(text)) => ToApp::Answer { text },
            Ok(Outcome::Failed(text)) => ToApp::Failed { text },
            Ok(Outcome::Stopped) => ToApp::Failed { text: "Durdurdum.".into() },
            Err(AgentError::Brain(error)) => {
                warn!(%error, "whoever thinks failed");
                let notice = self.notices().into_iter().next().filter(|_| error.trouble() != Trouble::Costs);
                let text = notice.unwrap_or_else(|| explain(self.brains.provider(), error.trouble()));
                self.talk.start_over()?;
                self.judge = judge(&self.talk.mind)?;
                ToApp::Failed { text }
            }
            Err(error) => {
                warn!(%error, "task broke off");
                ToApp::Failed { text: BROKE_OFF.to_owned() }
            }
        };
        // what was planned he said long ago
        if wish.id.is_some() {
            self.keeper.hear(remember::turn(wish.words, &result, &way, approved), now().date());
        }
        Ok(result)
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
