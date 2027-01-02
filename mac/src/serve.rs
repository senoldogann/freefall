//! The part that runs all the time: waits for the phone, listens to the owner, keeps appointments.

mod afar;
mod ahead;
mod appointment;
mod asleep;
#[cfg(test)]
mod added;
#[cfg(test)]
mod at_once;
pub mod beside;
mod farewell;
mod heed;
mod known;
mod lending;
mod membership;
pub(crate) mod question;
mod remember;
mod shift;
mod talk;
mod tell;
mod visit;
mod work;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jiff::Zoned;
use jiff::civil::DateTime;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

use crate::abilities;
use crate::afar::Reach;
use crate::agent::{self};
use crate::aside::Behind;
use crate::awake;
use crate::bell::Bell;
use crate::brain::{Brain, BrainError};
use crate::bridge::Takes;
use crate::brains::Brains;
use crate::companion::{self, Companion, FromApp, Pairing, ToApp};
use crate::consent::Judge;
use crate::control;
use crate::programs::{self, Call, Circumstances};
use crate::core::account::SignIn;
use crate::core::catalog::Catalog;
use crate::core::guard::OWN;
use crate::core::numbers::Numbers;
use crate::core::schedule::{self};
use crate::core::screen::Screen;
use crate::core::settings::Settings;
use crate::handover::Verdict;
use crate::here::desk::{Desk, Page};
use crate::here::speaking;
use crate::jobs::{Runner, Trail};
use crate::language::{Both, both};
use crate::keeper::Keeper;
use crate::phone::{self, Phone, PhoneError};
use crate::setup;
use crate::recount::Recounter;
use crate::store::{self, Apps, Choices, Debts, Habits, Jobs, Layouts, Plans, StoreError};
use crate::way::{self, Kind, Route, Way};
use ahead::Ahead;
use asleep::reach;
use beside::{Asked, Beside, next_wanted};
use farewell::{Farewell, Joining};
use heed::within;
use known::Lesson;
use membership::{SignIns, watch_sign_in};
use talk::{Conversation, Guess, is_thought_about, judge};
use work::{Begun, Unproven, Wish};

const TICK: Duration = Duration::from_secs(1);
const BETWEEN_REPAIRS: Duration = Duration::from_secs(60);
/// Shorter than the pause after which the app takes a sentence for finished.
/// Not shorter still: the recognizer writes the next word after 200 to 300 ms, and with 150 ms the rehearsed sentences of 2026-12-31 had 82 instead of 32 thoughts thrown
/// away. After each of them the next one meets a Claude that is not warm yet.
const SHORT_PAUSE: Duration = Duration::from_millis(300);
const BETWEEN_SEARCHES: Duration = Duration::from_secs(2);
/// A phone that goes sooner than this may only have let the Mac in, and its services failed.
const ATTENDED: Duration = Duration::from_secs(60);
/// So long after it rang the app is looked for once a second.
const TIME_TO_FIND: Duration = Duration::from_secs(10);
/// An app that has no Mac rings and calls at the same time, and may have been found by its ring when the call is heard.
const SAME_MOMENT: Duration = Duration::from_secs(2);
/// How long an app that was let go may take to call.
const TIME_TO_CALL: Duration = Duration::from_secs(5);
/// A sentence that nobody finishes for this long is not waited for any more.
const SENTENCE: Duration = Duration::from_secs(10);
const BROKE_OFF: Both = both("Telefonla bağlantım koptu, iş yarım kalmış olabilir.", "I lost the connection to the phone, so this may be half done.");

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
    #[error("cannot keep this Mac awake: {0}")]
    Awake(std::io::Error),
}

pub async fn serve(udid: &str) -> Result<(), ServeError> {
    let _awake = awake::stay_awake().map_err(ServeError::Awake)?;
    let seal = store::seal()?;
    // requests beside the one at hand write in the same book
    let desk = Arc::new(Desk::default());
    desk.turn().lay_out(Jobs::load(&seal)?);
    let jobs = desk.page_of_the_service().expect("it was laid out just now");
    let beside = Beside::new(&desk, (store::folder(), seal.clone()), beside::in_a_thread);
    let mut left = shift::left_over(&jobs).into_iter();
    let last = left.next();
    left.for_each(|Begun { id, result }| beside.keeps(&id, result));
    let brains = Brains::load()?;
    let apps = Apps::load(&seal)?;
    let choices = Choices::load()?;
    // in the language that he has chosen
    let talk = Conversation::new(&brains.thinker());
    let (rehearsals, calls) = control::listen()?;
    let mut service = Service {
        udid: udid.to_owned(),
        way: Way::new(udid, store::anywhere(udid)?),
        pairing: Pairing::load()?,
        keeper: Keeper::load(&seal, talk.thinker.clone())?,
        judge: judge(&talk.thinker),
        talk,
        brains,
        numbers: Numbers::default(),
        plans: Plans::load(&seal)?.beside_others(&desk),
        debts: Debts::load(&seal)?,
        told_at: None,
        layouts: Layouts::load(&seal)?.beside_others(&desk),
        is_passcode_wrong: false,
        is_paired: false,
        last,
        rehearsals,
        calls,
        habits: Habits::load(&seal)?,
        wanted: Wanted::by(&choices.now()),
        breaks: 0,
        is_letting_go: false,
        joining: Joining::default(),
        choices,
        lessons: mpsc::unbounded_channel(),
        last_habit: None,
        unproven: None,
        is_weather_refused: false,
        weather_order: None,
        sign_in: None,
        sign_ins: watch_sign_in(),
        looked_at_limit: Instant::now(),
        jobs,
        beside,
        runner: Runner::default(),
        verdict: None,
        put_off: VecDeque::new(),
        catalog: Catalog::new(apps.all().to_vec()),
        apps,
        is_afar: false,
        bell: Bell::silent(),
        called: None,
        last_app: String::new(),
        opened: None,
        approved: Vec::new(),
        broke: None,
        behind: Behind::unknown(),
        rehearsed: None,
        last_rehearsed: String::new(),
        is_called_in_vain: false,
        has_lost_way_at_rest: false,
        rang: None,
        recounter: Recounter::new(),
    };
    service.finish_plans(None)?;
    service.find_other_words()?;
    let mut open: Option<Route> = None;
    let mut was_missing = false;
    let mut brought_back: Option<Instant> = None;
    loop {
        if service.wanted == Wanted::No && service.called.is_none() {
            open = None;
            service.stay_out().await?;
        }
        let started = Instant::now();
        // it may ring or call while it is searched for
        service.hang_bell().await;
        let is_shut_out = was_missing || open.as_ref().is_none_or(Route::is_gone);
        let found = match service.called.take_if(|_| is_shut_out) {
            Some(line) => match service.attend_from_afar(line, open.as_ref(), &mut brought_back).await? {
                Some(phone) => Ok(phone),
                None => continue,
            },
            None => tokio::select! {
                found = reach(open.as_ref(), &mut service.way) => found,
                line = service.bell.call(), if is_shut_out => {
                    service.called = Some(line);
                    continue;
                }
            },
        };
        match found {
            Ok(phone) => {
                was_missing = false;
                service.hang_bell().await;
                let route = phone.way().clone();
                info!(way = ?route.kind, "phone connected");
                open = route.lasts().then(|| route.clone());
                let connected = Instant::now();
                match service.attend(phone).await {
                    Err(ServeError::Phone(error)) => info!(%error, "phone lost"),
                    Err(error) => return Err(error),
                    Ok(End::Gone) => info!("phone gone or asleep"),
                    Ok(End::Dead) => {
                        info!("nobody answers over the way that was there");
                        open = None;
                        continue;
                    }
                    Ok(End::Outside) => {
                        info!("the phone is outside and does better by itself");
                        // the app calls as soon as it hears that nobody is on the line any more. The way there stays open meanwhile
                        service.called = tokio::time::timeout(TIME_TO_CALL, service.bell.call()).await.ok();
                        was_missing = service.called.is_some();
                        service.is_called_in_vain = service.called.is_none();
                        continue;
                    }
                    Ok(End::SentAway) => continue,
                    Ok(End::AtRest) => {
                        service.rest(&route).await?;
                        continue;
                    }
                }
                let was_attended = connected.elapsed() >= ATTENDED;
                tokio::time::sleep(rest(was_attended, service.way.is_hopeful(), started.elapsed())).await;
                continue;
            }
            // after an update of iOS, or on a phone Xcode has not seen yet
            Err(PhoneError::Missing(what)) if may_repair(brought_back) => repair(udid, what, &mut brought_back).await,
            Err(error) if !was_missing => {
                was_missing = true;
                info!(%error, "waiting for the phone");
            }
            Err(_) => {}
        }
        if service.called.is_some() {
            continue;
        }
        tokio::select! {
            () = tokio::time::sleep(rest(false, service.way.is_hopeful(), started.elapsed())) => {}
            () = service.bell.rings() => {
                info!("the phone rings");
                service.rang = Some(Instant::now());
                service.way.hurry();
            }
            line = service.bell.call() => service.called = Some(line),
        }
    }
}

fn may_repair(last: Option<Instant>) -> bool {
    last.is_none_or(|last| last.elapsed() > BETWEEN_REPAIRS)
}

async fn repair(udid: &str, what: &str, last: &mut Option<Instant>) {
    *last = Some(Instant::now());
    info!(what, is_back = setup::bring_tools_back(udid).await, "the phone had lost Xcode's tools");
}

/// How long the phone is left in peace before the next search. Whoever was here until now is looked for at once. While the
/// phone may be back at any moment, the time counts from the start of the last search, which mostly takes longer.
fn rest(was_attended: bool, is_hopeful: bool, searched: Duration) -> Duration {
    match (was_attended, is_hopeful) {
        (true, _) => Duration::ZERO,
        (false, true) => BETWEEN_SEARCHES.saturating_sub(searched),
        (false, false) => BETWEEN_SEARCHES,
    }
}

fn now() -> DateTime {
    Zoned::now().datetime()
}

/// Whether the owner wants a Mac at all, as his app said last (`Settings::works_alone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    Yes,
    No,
    /// It was no, and the app has called since and not said yet why. Until it has nobody goes into the phone.
    Unsaid,
}

impl Wanted {
    fn by(settings: &Settings) -> Self {
        if settings.works_alone { Self::No } else { Self::Yes }
    }

    /// The app is on the line.
    fn called(self) -> Self {
        if self == Self::No { Self::Unsaid } else { self }
    }

    /// It has gone again.
    fn hung_up(self) -> Self {
        if self == Self::Unsaid { Self::No } else { self }
    }
}

struct Service {
    udid: String,
    way: Way,
    /// Known to the app on the phone and to nobody else.
    pairing: Pairing,
    talk: Conversation,
    /// The second opinion on steps that cannot be undone.
    judge: Option<Judge<Brain>>,
    /// Whom the owner lets think.
    brains: Brains,
    plans: Plans,
    /// The account numbers read for the requests that stand (`core::numbers`). In memory only.
    numbers: Numbers,
    /// The reports that are owed for plans that came due, until the owner has heard them.
    debts: Debts,
    /// When something was told last, an answer or a report. What is owed must not cut it off.
    told_at: Option<Instant>,
    layouts: Layouts,
    /// The phone refused the passcode; trying it again could lock the owner out.
    is_passcode_wrong: bool,
    /// The app was told the key. It is told once; an app that forgets it asks the owner.
    is_paired: bool,
    /// The app asks again for a task whose result it did not get. The task is not done again for that.
    last: Option<Begun>,
    rehearsals: mpsc::UnboundedReceiver<String>,
    /// What other programs of this Mac ask for (`crate::programs`). Whoever is not taken up soon hears by itself that it is busy.
    calls: mpsc::UnboundedReceiver<Call>,
    habits: Habits,
    /// What is known about the owner.
    keeper: Keeper,
    choices: Choices,
    wanted: Wanted,
    /// How often in a row the line ended while what was learned was handed over (`farewell`).
    breaks: u32,
    /// The app was told on this line to let go of everything and has not answered yet.
    is_letting_go: bool,
    /// What is joined with the phone beside the work, because something was forgotten here.
    joining: Joining,
    /// Habits come in from here when they are ready; nobody waits for them.
    lessons: (mpsc::UnboundedSender<Lesson>, mpsc::UnboundedReceiver<Lesson>),
    /// The habit that was used or learned last, in case it was the wrong one.
    last_habit: Option<(String, Instant)>,
    /// What the last part of a job did, until it was looked for what came of it.
    unproven: Option<Unproven>,
    /// Our app could not tell the weather the last time. It is asked all the same, to hear when it can, but nobody waits for that.
    is_weather_refused: bool,
    /// The number under which it was asked last.
    weather_order: Option<String>,
    /// Nil until Claude Code has told.
    sign_in: Option<SignIn>,
    sign_ins: SignIns,
    /// When it was looked last whether a plan that is used up is still the one that counts.
    looked_at_limit: Instant,
    /// What takes several parts, and how far it is. What a request beside is at is not in it.
    jobs: Page,
    /// Requests that are done at the same time as the one at hand, and whose turn it is at the screen.
    beside: Beside,
    runner: Runner,
    /// Whether the owner is done with what only he can do, as soon as whoever looks at the page has told.
    verdict: Option<oneshot::Receiver<Verdict>>,
    /// What the owner wanted while something was being done. It comes next.
    put_off: VecDeque<FromApp>,
    /// The apps that were on the phone when it was last here, as they are kept and as they are looked for.
    apps: Apps,
    catalog: Catalog,
    /// The app is on the line, and nobody can read or press, so jobs stand still.
    is_afar: bool,
    /// Where the phone rings and calls.
    bell: Bell,
    /// The app called, and nobody has answered yet.
    called: Option<TcpStream>,
    /// The app the last part of a job was about.
    last_app: String,
    /// When something was done last on a phone that was opened for a job.
    opened: Option<Instant>,
    /// Whom the steps of the request at hand were about that he agreed to, such as "Fatma Hanım".
    approved: Vec<String>,
    /// What the request at hand had done when the phone went away, and what he had heard before it.
    broke: Option<(String, Trail)>,
    /// Kept while the phone is away: whoever presses the button of a phone that slept wants the app from before, too.
    behind: Behind,
    /// What is to be tried on the phone as soon as it is taken up again.
    rehearsed: Option<String>,
    /// The sentence the app was made to hear last. Only what comes of it may be read in the log of a test.
    last_rehearsed: String,
    /// The app was let go to call, and did not. It is kept from then on, or it would be let go for ever.
    is_called_in_vain: bool,
    /// The phone is not let go again after that.
    has_lost_way_at_rest: bool,
    /// When the app rang last. It is looked for until it is found, for a while: a phone that is just waking up may not open at once.
    rang: Option<Instant>,
    /// The request that is being told once more for its picture.
    recounter: Recounter,
}

/// How it ends that a phone is attended to.
enum End {
    Gone,
    /// The way is there, and nobody answers at its other end, but the app has called.
    Dead,
    /// The phone is on mobile data and reads and presses by itself.
    Outside,
    /// Nobody needs it.
    AtRest,
    /// Its owner wants no Mac.
    SentAway,
}

impl Service {
    async fn attend(&mut self, mut phone: Phone) -> Result<End, ServeError> {
        let apps = phone.apps().await?;
        let mut catalog = Catalog::new(apps.clone());
        self.apps.replace(apps)?;
        self.catalog = catalog.clone();
        self.keeper.meet(&catalog);
        let mut news = phone.tell_about(&[companion::AWAKE, phone::LOCK_CHANGED, phone::FRONT_CHANGED]).await?;
        let mut front = phone.front();
        let mut app = self.find_app(&mut phone).await?;
        let mut came_in = Instant::now();
        self.runner.wake();
        let mut locked = None;
        if phone.is_locked().await? {
            locked = Some(Instant::now());
        } else {
            phone.look_who_is_in_front(&front, Instant::now());
        }
        // later only changes are written, and whoever wants to try something has to know whether the phone is in use
        self.talk.lately.is_locked = locked.is_some();
        info!(is_locked = locked.is_some(), "lock at the start");
        if let Some(words) = self.rehearsed.take() {
            self.rehearse(&words, app.as_ref(), &mut phone).await?;
        }
        // the phone is on mobile data and can read and press by itself
        let mut is_outside = false;
        let mut opened_early = None;
        let mut hearing: Option<(String, Instant)> = None;
        let mut last_word: Option<Instant> = None;
        let mut guess: Option<Guess> = None;
        let mut ahead = Ahead::default();
        // the apps in front, as the phone told last
        let mut on_screen: Vec<String> = Vec::new();
        // what the app said while the screen was read for a guess or while something was being done
        let mut came: Option<Option<FromApp>> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            while let Some(over) = self.beside.ended.pop_front() {
                self.sees_out(over, app.as_ref())?;
                catalog = self.catalog.clone();
            }
            // what is under way is finished first
            if self.wanted == Wanted::No && self.beside.is_empty() {
                match self.take_leave(app.as_mut()).await? {
                    Farewell::Said => return Ok(End::SentAway),
                    Farewell::Unheard => {
                        // the app opens its door again as soon as it notices, and is looked for as after a ring
                        app = None;
                        (self.wanted, self.rang) = (Wanted::Unsaid, Some(Instant::now()));
                    }
                    Farewell::Wanted => {}
                }
                continue;
            }
            if came.is_none() {
                came = self.next_put_off().or_else(|| self.beside.comes_up().map(FromApp::from)).map(Some);
            }
            let is_speaking = last_word.is_some_and(|last| last.elapsed() < SENTENCE);
            let goes_on_with = if is_speaking { None } else { self.goes_on_with(app.is_some()).filter(|job| self.beside.is_free_for(job)) };
            let message = tokio::select! {
                // what the owner says comes before the next part of a job, which is the last of these
                biased;
                () = phone.settle() => None,
                // before he can ask for anything that rests on what it leaves
                Some(over) = self.beside.overs.recv() => {
                    self.beside.ended.push_back(over);
                    continue;
                }
                Some(read) = self.beside.reads.recv() => {
                    self.beside.has_read(read);
                    continue;
                }
                message = async { match came.take() { Some(message) => message, None => next(app.as_mut()).await } } => Some(message),
                Some(wanted) = next_wanted(&mut self.beside.postponed, &mut self.beside.wants) => {
                    if wanted.op.takes() == Takes::TheScreen {
                        // what was read or thought about until now is about another page
                        ahead.finish().await;
                        self.forget(guess.take());
                    }
                    self.lend_a_hand(wanted, &mut phone, &catalog, app.as_mut(), &mut came).await?;
                    continue;
                }
                () = pause(&hearing) => {
                    let Some((words, since)) = hearing.take() else { continue };
                    // it goes beside, where somebody else thinks about it
                    if !self.beside.turns.is_his() {
                        continue;
                    }
                    if !self.choices.now().opens_when_asked && phone.is_locked().await? {
                        continue;
                    }
                    if !self.is_to_be_guessed(&words, guess.as_ref()) {
                        continue;
                    }
                    let nothing = Screen::default();
                    let screen = tokio::select! {
                        biased;
                        // an app that is just starting shows nothing for a second or two, and what the owner says goes first
                        message = next(app.as_mut()) => {
                            came = Some(message);
                            hearing = Some((words, since));
                            continue;
                        }
                        screen = async {
                            match ahead.page().await {
                                Some(page) => Ok(agent::shown(&phone, page.clone(), &words)),
                                None => agent::read(&phone, &words, &nothing).await,
                            }
                        } => screen,
                    };
                    let Ok(screen) = screen else { continue };
                    if let Some(app) = app.as_ref().filter(|_| self.talk.is_called)
                        && abilities::at_hand(&words, &screen).is_some()
                    {
                        // he sees what he names, so nobody has to think, and nobody waits whether more comes
                        app.send(ToApp::Known { text: words });
                        continue;
                    }
                    guess = self.guess_ahead(words, Some(screen), guess.take(), &catalog).await;
                    continue;
                }
                told = news.next() => {
                    let Some((name, at)) = told else { return Ok(End::Gone) };
                    match name.as_str() {
                        phone::LOCK_CHANGED => {
                            phone.forget_lock();
                            ahead.forget();
                            self.runner.wake();
                            // asked now, so that nobody has to wait for it later
                            let is_locked = phone.is_locked().await?;
                            locked = is_locked.then(|| locked.unwrap_or_else(Instant::now));
                            self.talk.lately.is_locked = is_locked;
                            info!(is_locked, "lock changed");
                        }
                        phone::FRONT_CHANGED => ahead.forget(),
                        // an app that opens rings more than once, and only while no Mac is with it. This one it has let in since
                        _ if app.is_some() && at < came_in => continue,
                        _ => {
                            self.rang = Some(at);
                            app = self.find_app(&mut phone).await?;
                            came_in = Instant::now();
                            if app.is_none() {
                                info!("the app rang, but nobody opened");
                            }
                            continue;
                        }
                    }
                    if !phone.is_locked().await? {
                        phone.look_who_is_in_front(&front, at);
                    }
                    continue;
                }
                shown = front.next() => {
                    on_screen.clone_from(&shown.apps);
                    self.keeper.saw(&shown, now())?;
                    self.behind.saw(self.keeper.in_front());
                    continue;
                }
                () = self.bell.rings() => continue,
                line = self.bell.call() => {
                    self.is_called_in_vain = false;
                    if app.is_some() && came_in.elapsed() < SAME_MOMENT {
                        continue;
                    }
                    // whoever calls has proved nothing yet, so the app that is here stays until then
                    let found = self.find_app(&mut phone).await?;
                    if found.is_some() {
                        app = found;
                        came_in = Instant::now();
                        continue;
                    }
                    if phone.way().is_gone() {
                        self.called = Some(line);
                        return Ok(End::Gone);
                    }
                    if !phone.way().answers().await {
                        self.called = Some(line);
                        return Ok(End::Dead);
                    }
                    if let Some(caller) = self.answer(line).await {
                        app = Some(caller);
                        came_in = Instant::now();
                    }
                    continue;
                }
                news = within(&mut self.keeper, &mut self.lessons.1, &mut self.brains, &mut self.sign_ins.1) => {
                    self.take_in(news, &mut guess, app.as_ref())?;
                    continue;
                }
                Some(words) = self.rehearsals.recv() => {
                    self.rehearse(&words, app.as_ref(), &mut phone).await?;
                    continue;
                }
                Some(call) = self.calls.recv() => {
                    let mut circumstances = Circumstances { is_locked: phone.is_locked().await?, on_screen: &on_screen, ..self.circumstances(&call)? };
                    circumstances.is_busy |= is_speaking || hearing.is_some() || guess.is_some() || came.is_some();
                    if programs::admit(&call, circumstances) {
                        ahead.forget();
                        let _at_hand = self.beside.sits_down("");
                        self.visit(call, &mut phone, &catalog, &mut app).await?;
                    }
                    continue;
                }
                _ = ticks.tick() => {
                    // this only saves time, so it may neither come between his words nor cost the connection
                    if !is_speaking && hearing.is_none() && guess.is_none() && self.beside.turns.is_his()
                        && let Err(error) = phone.quieten(&mut self.way).await
                    {
                        warn!(%error, "the trees could not be stopped");
                    }
                    None
                }
                job = std::future::ready(goes_on_with.unwrap_or_default()), if goes_on_with.is_some() => {
                    let Some(at_hand) = self.beside.sits_down(&job) else { continue };
                    // whoever does the part takes the place of the Claude that was asked too early
                    self.forget(guess.take());
                    self.go_on(Reach::Here(&mut phone), &catalog, app.as_mut()).await?;
                    self.leaves_the_screen(&at_hand, &job);
                    continue;
                }
            };
            let message = match message {
                Some(Some(message)) => match self.listen(message, &mut guess, app.as_ref()).await? {
                    Some(message) => Some(Some(message)),
                    None => continue,
                },
                message => message,
            };
            match message {
                Some(None) => {
                    info!("app gone");
                    app = None;
                    is_outside = false;
                }
                // while a request has the screen nothing is brought back, and the app says it again
                Some(Some(FromApp::StepAside)) => if !self.beside.turns.is_taken() {
                    self.behind.bring_back(&mut phone).await;
                    ahead.forget();
                }
                Some(Some(FromApp::Listening)) => {
                    // he may be about to say "vazgeç", so nothing goes on until he has said something
                    last_word = Some(Instant::now());
                    ahead.forget();
                    // what is in front may be a page of a request beside
                    if self.beside.turns.is_his() && !phone.is_locked().await? {
                        ahead.look(|last| phone.look_ahead(last));
                    }
                }
                Some(Some(FromApp::Place { address, port })) => {
                    let known = store::anywhere(&self.udid)?;
                    let moved = known.as_ref().is_none_or(|known| known.address != address);
                    if let Some(port) = way::told(known.as_ref(), address, port) {
                        info!("the phone can be reached from anywhere");
                        store::keep_place(address, port)?;
                        self.way.moves(store::anywhere(&self.udid)?);
                        // the way home would end at the door; a new port alone ends nothing
                        if moved && phone.way().kind == Kind::Network {
                            return Ok(End::Gone);
                        }
                        if moved {
                            self.hang_bell().await;
                            self.show_bell(app.as_ref()).await;
                        }
                    }
                }
                // the app somebody talks about can open before the sentence is over
                Some(Some(FromApp::Hearing { text, by_phrase, is_called })) => {
                    (self.talk.by_phrase, self.talk.is_called) = (by_phrase, is_called);
                    last_word = Some(Instant::now());
                    hearing = Some((text.clone(), Instant::now()));
                    // of what may have been said to somebody else nothing is begun before it is judged
                    let known = is_called.then(|| self.known(&text, &catalog, self.talk.just_now())).flatten();
                    if known.is_some() {
                        hearing = None;
                        if let Some(app) = &app {
                            app.send(ToApp::Known { text: text.clone() });
                        }
                    }
                    let lines = known.as_ref().map(|known| known.lines.as_slice());
                    if is_called
                        && let Some(named) = speaking::to_open(&text, lines, opened_early.as_deref(), &catalog)
                        // he may only be telling what he is waiting for at his page
                        && !self.runner.is_undisturbed(&self.jobs, now())
                        && !phone.is_locked().await?
                        && self.beside.turns.opens_early()
                    {
                        opened_early = Some(named.bundle_id.clone());
                        info!("opening early");
                        ahead.finish().await;
                        phone.open(&named.bundle_id, None).await?;
                        self.keeper.opened(&named.bundle_id);
                    } else if opened_early.is_none() && self.beside.turns.is_his() && speaking::has_use_for_page(lines) && !is_thought_about(&text, guess.as_ref()) && !phone.is_locked().await? {
                        ahead.look(|last| phone.look_ahead(last));
                    }
                }
                Some(Some(FromApp::RunPlan { key })) => {
                    if let Some(app) = app.as_mut() {
                        self.forget(guess.take());
                        ahead.forget();
                        opened_early = None;
                        self.run_plan(&key, Reach::Here(&mut phone), &catalog, app).await?;
                    }
                }
                Some(Some(message @ FromApp::Task { .. })) => {
                    let Some(mut asked) = Asked::of(&message) else { continue };
                    if let Some(last_word) = last_word.take() {
                        info!(quiet_ms = last_word.elapsed().as_millis(), "sentence complete");
                    }
                    opened_early = None;
                    hearing = None;
                    self.recall(&asked.id);
                    let is_begun = self.is_begun(&asked.id);
                    let at_hand = if is_begun { None } else { self.takes_itself(&mut asked, &catalog) };
                    if !is_begun && at_hand.is_none() {
                        // somebody else thinks about it, and sees another page
                        self.forget(guess.take());
                        ahead.forget();
                        continue;
                    }
                    let Asked { id, text, is_called, by_phrase, chat, before, attachment, .. } = asked;
                    self.select_chat(chat, before, &mut guess);
                    (self.talk.by_phrase, self.talk.is_called) = (by_phrase, is_called);
                    if let Some(at_hand) = at_hand {
                        let page = ahead.page().await.cloned().map(|page| agent::shown(&phone, page, &text));
                        ahead.forget();
                        let wish = Wish { id: &id, is_watched: true, request: &text, words: &text, is_called, page: page.as_ref(), attachment: attachment.as_ref().map(|added| added.text.as_str()), share: None };
                        let begun = Instant::now();
                        let result = self.fulfil(wish, guess.take(), Reach::Here(&mut phone), &catalog, app.as_mut()).await?;
                        catalog = self.catalog.clone();
                        self.keeper.worked(begun);
                        if let Some(result) = result {
                            self.remembers(&id, result);
                        }
                        self.leaves_the_screen(&at_hand, &id);
                    }
                    self.tell_all(&id, app.as_ref())?;
                }
                Some(Some(FromApp::Local { ready, is_outside: is_away, .. })) => {
                    is_outside = ready && is_away;
                    self.is_called_in_vain &= is_away;
                }
                // `heed` has seen to the rest
                Some(Some(_)) => {}
                None => {
                    if !phone.is_there() {
                        return Ok(End::Gone);
                    }
                    self.look_at_limit();
                    if self.is_unwanted(app.as_ref()) {
                        self.wanted = Wanted::No;
                    }
                    if app.is_none() && self.rang.is_some_and(|at| at.elapsed() < TIME_TO_FIND) {
                        app = self.find_app(&mut phone).await?;
                        // it may have ended a rest with a call that nobody has answered, and does not call twice
                        if app.is_none()
                            && let Some(line) = self.called.take()
                        {
                            app = self.answer(line).await;
                        }
                        came_in = Instant::now();
                    }
                    if app.is_none() && !phone.eyes().is_open() {
                        phone.reopen_eyes().await?;
                    }
                    // at the page of a request beside nobody can see whether he is done with his
                    if !self.beside.turns.is_taken() {
                        self.watch(Reach::Here(&mut phone), &catalog, app.as_mut()).await?;
                    }
                    if self.beside.is_empty() {
                        self.lock_again(&mut phone, app.is_some()).await?;
                    } else if self.plans.look_again()? {
                        // one of them has planned something, which may be due soon
                        self.show_plans(app.as_ref());
                    }
                    // the phone did it by itself, or he said no more: such a guess must not hold anything up, nor be taken for the same words later
                    if !is_speaking && hearing.is_none() {
                        self.forget(guess.take());
                    }
                    self.own_up(app.as_ref())?;
                    if !is_speaking && hearing.is_none() && guess.is_none() && locked.is_none() && came_in.elapsed() > appointment::BEFORE_OWED && !self.has_work(app.is_some()) {
                        self.tell_owed(app.as_ref())?;
                    }
                    if !is_speaking && hearing.is_none() && guess.is_none() {
                        self.join_beside(app.as_ref())?;
                        // he may have opened the app to say something
                        if came_in.elapsed() > appointment::BEFORE_OWED {
                            self.look_around();
                        }
                    }
                    while let Some(plan) = schedule::due(self.plans.all(), now()).filter(|_| self.beside.is_free_for("") && !self.choices.now().works_alone && (locked.is_some() || !self.runner.is_undisturbed(&self.jobs, now()))) {
                        let Some(_at_hand) = self.beside.sits_down("") else { break };
                        let Some(id) = self.begin_plan(&plan, false, app.as_ref())? else { continue };
                        let begun = Instant::now();
                        self.keep_appointment(&plan, &id, &mut phone, &catalog, &mut app).await?;
                        self.keeper.worked(begun);
                    }
                    self.catch_up(&mut guess, app.as_ref())?;
                    let is_needed = app.is_some() || !self.beside.is_empty() || is_speaking || guess.is_some() || self.opened.is_some() || self.has_work(false) || self.runner.is_watching(now());
                    if !is_needed && self.can_let_go(phone.way(), locked.map(|since| since.elapsed())) {
                        return Ok(End::AtRest);
                    }
                }
            }
            if is_outside && self.may_hand_over(phone.way()) {
                return Ok(End::Outside);
            }
        }
    }
}

impl Service {
    /// What makes the app hear these words.
    fn rehearsal(&mut self, words: &str) -> String {
        words.strip_prefix("say:").unwrap_or(words).clone_into(&mut self.last_rehearsed);
        companion::rehearsal_link(self.pairing.key(), words)
    }

    /// Opens the app for a rehearsal, as a link would. A locked phone opens nothing, and after a night of tests the app stayed mute (2026-12-31): whether it makes
    /// a sound is told over its line.
    async fn rehearse(&mut self, words: &str, app: Option<&Companion>, phone: &mut Phone) -> Result<(), ServeError> {
        let link = self.rehearsal(words);
        // nor does it take the screen from a request beside
        match app.filter(|_| matches!(words, "silent" | "aloud") || self.beside.turns.is_taken()) {
            Some(app) => app.send(ToApp::Rehearse { link }),
            None => drop(phone.open(OWN, Some(&link)).await?),
        }
        Ok(())
    }

    /// Whether the phone, which can do everything by itself, is to do so from now on. Over a cable the Mac is faster, and an app that cannot
    /// call would be left alone.
    fn may_hand_over(&self, route: &Route) -> bool {
        route.kind == Kind::Anywhere && self.bell.place().is_some() && !self.is_called_in_vain && !self.needs_the_phone() && self.beside.is_empty()
    }
}

/// The app's next message, `None` when it has gone. Without an app this never ends.
async fn next(app: Option<&mut Companion>) -> Option<FromApp> {
    match app {
        Some(app) => app.incoming.recv().await,
        None => std::future::pending().await,
    }
}

/// Waits until the owner has paused long enough that his sentence is over.
async fn pause(hearing: &Option<(String, Instant)>) {
    match hearing {
        Some((_, last)) => tokio::time::sleep_until((*last + SHORT_PAUSE).into()).await,
        None => std::future::pending().await,
    }
}

impl Service {
    /// Asks whoever thinks early, and starts the talk over when it fails: it was only a guess.
    async fn guess_ahead(&mut self, words: String, screen: Option<Screen>, last: Option<Guess>, catalog: &Catalog) -> Option<Guess> {
        match self.think_ahead(words, screen, last, catalog).await {
            Ok(guess) => Some(guess),
            Err(error) => {
                warn!(%error, "thinking ahead failed");
                self.talk.start_over();
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_phone_that_was_here_until_now_is_looked_for_without_a_rest() {
        let searched = Duration::from_millis(1500);
        assert_eq!(rest(true, false, searched), Duration::ZERO);
        // somebody who may be back at any moment is looked for every two seconds, or as fast as the searches go
        assert_eq!(rest(false, true, searched), BETWEEN_SEARCHES - searched);
        assert_eq!(rest(false, true, Duration::from_secs(3)), Duration::ZERO);
        // away for long, or reached and its services failed
        assert_eq!(rest(false, false, searched), BETWEEN_SEARCHES);
    }
}
