//! The app is on the line while nobody can enter the phone from this Mac, as on mobile data.
//!
//! If the tunnel of the app holds a way into the phone (`ios/Route`), everything goes on: this Mac thinks, and the phone reads and presses by
//! itself, one round trip for each step. If not, what needs no screen is done as always, and the phone is looked for all the while.

use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use super::asleep::{TIME_TO_OPEN, go_over, reach};
use super::heed::within;
use super::talk::Guess;
use super::work::{Begun, Wish};
use super::{now, BETWEEN_SEARCHES, SHORT_PAUSE, ServeError, Service, TICK, may_repair, next, repair, rest};
use crate::afar::{GOES_ON_LATER, Reach};
use crate::bridge::{BridgeDevice, BridgeSender, Pump};
use crate::companion::{Companion, FromApp, ToApp};
use crate::core::catalog::Catalog;
use crate::core::conceal;
use crate::core::guard;
use crate::core::schedule;
use crate::core::screen::Screen;
use crate::core::words::fold;
use crate::phone::{Phone, PhoneError};
use crate::ports::Device;
use crate::store;
use crate::way::{self, Route, Way};

/// After this long without a word nobody needs this Mac. An app that is still open calls again.
const SILENCE: Duration = Duration::from_secs(120);

/// What he asks right after the call waits no longer than this for the phone to turn out to be in reach.
const TIME_TO_GET_IN: Duration = Duration::from_secs(3);

/// While the phone reads itself, the Mac goes in only after nobody has said anything for this long.
const BEFORE_GOING_IN: Duration = Duration::from_secs(10);

/// The app says together with its proof whether the phone reads itself, and corrects it if its tunnel, which it asks meanwhile, knows better.
/// Whoever goes in sooner takes the screen reader away from a phone that is about to read itself.
const TIME_TO_SAY: Duration = Duration::from_millis(300);

/// A request that is not begun yet.
struct Asked {
    id: String,
    text: String,
    is_called: bool,
    since: Instant,
}

/// A page that was read no longer ago than this is what he looks at while he speaks.
const FRESH: Duration = Duration::from_millis(1500);
/// While he goes on speaking it is read again after this long.
const AGAIN: Duration = Duration::from_millis(900);

/// The phone as its own tunnel reads it, for as long as the app is on the line.
struct Within {
    device: BridgeDevice,
    pump: Pump,
    /// Whether the tunnel holds the way.
    is_ready: bool,
    /// The phone is on mobile data, where the Mac would do worse in it than the phone does by itself.
    is_outside: bool,
    /// The page he looks at, read while he speaks.
    reading: Option<Reading>,
    seen: Option<(Instant, Screen)>,
}

/// When it began, and what comes of it.
type Reading = (Instant, JoinHandle<Option<Screen>>);

/// Waits for the reading that goes on. Nothing is lost if somebody stops waiting.
async fn read(reading: &mut Option<Reading>) -> Option<(Instant, Screen)> {
    let Some((begun, page)) = reading else { return std::future::pending().await };
    let (begun, page) = (*begun, page.await.ok().flatten());
    *reading = None;
    page.map(|page| (begun, page))
}

impl Within {
    fn new() -> Self {
        let (sender, pump) = BridgeSender::new();
        Self { device: BridgeDevice::new(sender), pump, is_ready: false, is_outside: false, reading: None, seen: None }
    }

    fn look(&mut self) {
        if !self.is_ready || self.reading.is_some() || self.seen.as_ref().is_some_and(|(begun, _)| begun.elapsed() < AGAIN) {
            return;
        }
        let device = self.device.clone();
        self.reading = Some((Instant::now(), tokio::spawn(async move { device.read_front("", &Screen::default()).await.ok() })));
    }

    /// Whether the phone knows better than this Mac which app the owner was in before he spoke. At home the Mac was in it until the call, and
    /// what the phone read last by itself may be days old.
    fn knows_the_app_before(&self) -> bool {
        self.is_outside || self.pump.has_shown_an_app()
    }

    /// Nobody waits for it, but what was read before is over. `app`: the one before ours, if this Mac knows better than the phone.
    fn bring_back(&mut self, app: Option<String>) {
        if let Some((_, reading)) = self.reading.take() {
            reading.abort();
        }
        self.seen = None;
        let mut device = self.device.clone();
        tokio::spawn(async move {
            match app {
                Some(app) => device.open(&app, None).await.map(drop),
                None => device.bring_back().await,
            }
        });
    }

    /// The page, if it was read lately and is not our own. One he asks for a code on is read again, because codes were taken out of it.
    fn page(&mut self, words: &str) -> Option<Screen> {
        let is_his = |(begun, page): &(Instant, Screen)| begun.elapsed() < FRESH && page.bundle_id != guard::OWN && !conceal::asks_for_code(words);
        self.seen.take().filter(is_his).map(|(_, page)| page)
    }
}

/// Whether the way that was open before the call still is.
fn is_there(open: Option<&Route>) -> bool {
    open.is_some_and(|route| !route.is_gone())
}

/// Whether this Mac may go into the phone while the app is on the line. iOS's screen reader serves one at a time and starts only once in
/// ten seconds, so nobody goes in before the app has said whether the phone reads itself, nor beside a phone that does and is needed.
fn may_go_in(reads_itself: bool, had_time_to_say: bool, is_idle: bool) -> bool {
    if reads_itself { is_idle } else { had_time_to_say }
}

/// Does the work whenever it `may` be done. What was begun before it was stopped is let go of, and the work begins anew afterwards: its time
/// has run on meanwhile, and a way that is good would be taken for dead.
async fn whenever<T>(mut may: watch::Receiver<bool>, mut work: impl AsyncFnMut() -> T) -> T {
    loop {
        if may.wait_for(|may| *may).await.is_err() {
            return std::future::pending().await;
        }
        tokio::select! {
            biased;
            Ok(()) = may.changed() => {}
            done = work() => return done,
        }
    }
}

/// Has the search stop and waits until it has let go of what it had begun, because nobody looks after it while something is done. Returns
/// what it found if it was just done.
async fn stop<T>(may_go_in: &watch::Sender<bool>, search: impl Future<Output = T>) -> Option<T> {
    tell_news(may_go_in, false);
    tokio::select! {
        biased;
        found = search => Some(found),
        () = std::future::ready(()) => None,
    }
}

/// How long a request waits for this Mac to get in. If somebody answers over the way that was there it takes as long as the screen reader
/// takes, and whoever gives up sooner tells the owner that iOS lets nobody in.
fn time_to_get_in(is_answered: bool) -> Duration {
    if is_answered { TIME_TO_OPEN } else { TIME_TO_GET_IN }
}

/// The same as before is no news.
fn tell_news(to: &watch::Sender<bool>, now: bool) {
    to.send_if_modified(|before| std::mem::replace(before, now) != now);
}

/// What is told to whoever looks for the phone, and what he tells.
struct Search {
    may_go_in: watch::Sender<bool>,
    is_outside: watch::Sender<bool>,
    /// Nobody is let in.
    is_shut: watch::Receiver<bool>,
}

/// Looks for the phone until it can be entered, over the way that is still `open` if there is one. While the phone is outside iOS opens no
/// other, so nobody knocks. Tells when it lets nobody in.
async fn look_for(open: Option<&Route>, way: &mut Way, udid: &str, brought_back: &mut Option<Instant>, is_outside: &mut watch::Receiver<bool>, is_shut: &watch::Sender<bool>) -> Phone {
    let mut is_told = false;
    loop {
        let has_moved = is_outside.has_changed().unwrap_or(false);
        if *is_outside.borrow_and_update() {
            if let Some(phone) = go_over(open, way).await {
                return phone;
            }
            is_shut.send_replace(true);
            tokio::select! {
                Ok(()) = is_outside.changed() => is_outside.mark_changed(),
                () = tokio::time::sleep(BETWEEN_SEARCHES), if is_there(open) => {}
                else => std::future::pending().await,
            }
            continue;
        }
        if has_moved {
            // some Wi-Fi, maybe since before this search began anew
            is_shut.send_replace(false);
            way.hurry();
        }
        let start = Instant::now();
        // the app may have told meanwhile where the phone is now
        match store::anywhere(udid) {
            Ok(there) => way.moves(there),
            Err(error) => warn!(%error, "cannot read where the phone is"),
        }
        match reach(open, way).await {
            Ok(phone) => return phone,
            Err(PhoneError::Missing(what)) if may_repair(*brought_back) => {
                repair(udid, what, brought_back).await;
                continue;
            }
            Err(error) => {
                // every two seconds the same is no news
                if !std::mem::replace(&mut is_told, true) {
                    info!(%error, "the phone stays out of reach");
                }
                // a phone that let this Mac in and is only waking up may answer the next time
                if matches!(error, PhoneError::Way(_)) {
                    is_shut.send_replace(true);
                }
            }
        }
        tokio::time::sleep(rest(false, way.is_hopeful(), start.elapsed())).await;
    }
}

impl Service {
    /// Serves the app that called until the phone can be entered directly, and returns that. `None`: the app hung up, or is not ours.
    pub(super) async fn attend_from_afar(&mut self, line: TcpStream, open: Option<&Route>, brought_back: &mut Option<Instant>) -> Result<Option<Phone>, ServeError> {
        let app = match Companion::answer(line, &self.key).await {
            Ok(app) => app,
            Err(missing) => {
                info!(?missing, "whoever called has nothing to say");
                return Ok(None);
            }
        };
        info!(is_way_open = is_there(open), "the app is on the line, and this Mac is not in the phone");
        self.is_called_in_vain = false;
        self.is_afar = true;
        self.welcome(&app).await;
        // the search goes on while messages are read, so for this time it has the way for itself
        let stand_in = Way::in_place_of(&self.way, store::anywhere(&self.udid)?);
        let mut way = std::mem::replace(&mut self.way, stand_in);
        way.hurry();
        let udid = self.udid.clone();
        let (tell, is_shut) = watch::channel(false);
        let (tell_outside, mut is_outside) = watch::channel(false);
        let (allow, may_go_in) = watch::channel(false);
        let search = whenever(may_go_in, async || look_for(open, &mut way, &udid, brought_back, &mut is_outside, &tell).await);
        let mut guess = None;
        let result = self.listen_from_afar(app, open, search, Search { may_go_in: allow, is_outside: tell_outside, is_shut }, &mut guess).await;
        self.way = way;
        self.way.moves(store::anywhere(&self.udid)?);
        self.is_afar = false;
        // whoever was told that there is no screen would go on believing it
        if self.talk.last_used.is_some() || guess.is_some() {
            self.talk.start_over();
        }
        result
    }

    /// `guess` is what whoever thinks was asked too early and may still be left of it in the end.
    async fn listen_from_afar(
        &mut self,
        app: Companion,
        open: Option<&Route>,
        phone: impl Future<Output = Phone>,
        mut search: Search,
        guess: &mut Option<Guess>,
    ) -> Result<Option<Phone>, ServeError> {
        let mut app = Some(app);
        let time_to_say = tokio::time::sleep(TIME_TO_SAY);
        let sign_of_life = async {
            match open {
                Some(route) if !route.is_gone() => route.answers().await,
                _ => false,
            }
        };
        tokio::pin!(phone, time_to_say, sign_of_life);
        let mut had_time_to_say = false;
        // whether anybody answers over the way that was there, as soon as that is known
        let mut is_answered: Option<bool> = None;
        let mut within_phone = Within::new();
        let mut last_heard = Instant::now();
        let mut hearing: Option<(String, Instant)> = None;
        let mut asked: Option<Asked> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut was_unknown = self.way.is_unknown();
        loop {
            if std::mem::replace(&mut was_unknown, self.way.is_unknown()) != was_unknown {
                self.show_notices(app.as_ref());
            }
            // with the screen in reach of the app nobody waits; otherwise the phone may still turn out to be at home right after the call, and
            // then the app asks once more over there
            // what he looks at is there in a moment, and waiting for it saves a question
            let can_go_on = is_there(open) || within_phone.is_ready;
            let may_begin = if within_phone.is_ready { within_phone.reading.is_none() } else { *search.is_shut.borrow() };
            if let Some(Asked { id, text, is_called, .. }) = asked.take_if(|asked| may_begin || asked.since.elapsed() >= time_to_get_in(is_answered == Some(true))) {
                // nobody goes on looking for the phone meanwhile. If it was just found, the app asks once more over there
                if let Some(phone) = stop(&search.may_go_in, phone.as_mut()).await {
                    return Ok(Some(phone));
                }
                self.do_from_afar((&id, &text, is_called), guess.take(), can_go_on, &mut within_phone, &mut app).await?;
                last_heard = Instant::now();
            }
            let is_pause = async {
                match &hearing {
                    Some((_, last)) => tokio::time::sleep_until((*last + SHORT_PAUSE).into()).await,
                    None => std::future::pending().await,
                }
            };
            let put_off = self.put_off.pop_front();
            let (is_ready, is_reading) = (within_phone.is_ready, within_phone.reading.is_some());
            // nobody wants anything: at home the Mac does better by itself, and outside only what the phone cannot do alone
            let has_reason = match within_phone.is_outside {
                true => is_there(open) && self.needs_the_phone(),
                false => last_heard.elapsed() >= BEFORE_GOING_IN,
            };
            let is_quiet = asked.is_none() && hearing.is_none() && guess.is_none() && !is_reading;
            let is_idle = has_reason && is_quiet;
            tell_news(&search.may_go_in, may_go_in(is_ready, had_time_to_say, is_idle));
            let has_part = is_ready && is_quiet && self.has_work(true);
            let Within { pump, reading, .. } = &mut within_phone;
            let message = tokio::select! {
                biased;
                message = async { match put_off { Some(message) => Some(message), None => next(&mut app).await } } => message,
                (id, op) = pump.next() => {
                    if let Some(app) = &app {
                        app.send(ToApp::Bridge { id, op });
                    }
                    continue;
                }
                page = read(reading), if is_reading => {
                    within_phone.seen = page;
                    continue;
                }
                phone = &mut phone => return Ok(Some(phone)),
                () = &mut time_to_say, if !had_time_to_say => {
                    had_time_to_say = true;
                    continue;
                }
                is_there = &mut sign_of_life, if had_time_to_say && !is_ready && asked.is_some() && is_answered.is_none() => {
                    is_answered = Some(is_there);
                    continue;
                }
                () = is_pause, if !is_reading => {
                    if let Some((words, _)) = hearing.take() {
                        let page = within_phone.page(&words);
                        // without the page he would be told that there is none
                        if page.is_some() || !within_phone.is_ready {
                            *guess = self.guess_from_afar(words, page, guess.take()).await;
                        }
                    }
                    continue;
                }
                Ok(()) = search.is_shut.changed(), if asked.is_some() && !is_ready => continue,
                news = within(&mut self.keeper, &mut self.lessons.1, &mut self.brains, &mut self.sign_ins.1) => {
                    self.take_in(news, guess, app.as_ref())?;
                    continue;
                }
                Some(words) = self.rehearsals.recv() => {
                    let link = self.rehearsal(&words);
                    if let Some(app) = &app {
                        app.send(ToApp::Rehearse { link });
                    }
                    continue;
                }
                _ = ticks.tick() => {
                    self.look_at_limit();
                    self.catch_up(guess, app.as_ref())?;
                    let is_watching = self.runner.is_watching(now());
                    if is_ready && is_quiet
                        && let Some(line) = app.as_mut()
                    {
                        let Within { device, pump, .. } = &mut within_phone;
                        let (mut reach, catalog) = (Reach::Bridge(device, pump), self.catalog.clone());
                        if is_watching {
                            self.watch(reach.again(), &catalog, Some(line)).await?;
                        }
                        while let Some(plan) = schedule::due(self.plans.all(), now()).filter(|_| !self.runner.is_undisturbed(&self.jobs, now())) {
                            self.plans.begin(plan.id, now())?;
                            self.keep_appointment_from_afar(&plan, reach.again(), &catalog, line).await?;
                            last_heard = Instant::now();
                        }
                    }
                    if last_heard.elapsed() >= SILENCE && !is_watching {
                        info!("nobody says anything");
                        return Ok(None);
                    }
                    continue;
                }
                () = std::future::ready(()), if has_part => {
                    let (catalog, Within { device, pump, .. }) = (self.catalog.clone(), &mut within_phone);
                    self.go_on(Reach::Bridge(device, pump), &catalog, app.as_mut()).await?;
                    // what was read before that is another page by now
                    within_phone.seen = None;
                    last_heard = Instant::now();
                    continue;
                }
            };
            last_heard = Instant::now();
            let Some(message) = message else {
                info!("the app hung up");
                return Ok(None);
            };
            // what he takes back before it is begun is known to nobody else
            if let FromApp::Stop { id } = &message
                && asked.take_if(|asked| asked.id == *id).is_some()
                && let Some(guess) = guess.take()
            {
                self.forget(&guess);
            }
            match self.heed(message, guess, app.as_ref())? {
                Some(FromApp::BridgeResult { id, reply }) => within_phone.pump.answer(id, *reply),
                Some(FromApp::Local { ready, is_outside, apps }) => {
                    info!(ready, is_outside, apps = apps.len(), "the phone reads itself");
                    within_phone.is_outside = is_outside;
                    tell_news(&search.is_outside, is_outside);
                    if !ready {
                        // a locked phone says so in this way, and whoever speaks to it next may be somebody else
                        self.talk.before = None;
                    }
                    // whoever was told that there is a screen, or none, would go on believing it
                    if ready != within_phone.is_ready {
                        let was_asked = guess.take().is_some();
                        if was_asked || self.talk.last_used.is_some() {
                            self.talk.start_over();
                        }
                        within_phone.seen = None;
                        // a page that could not be opened while the phone was locked
                        if ready {
                            self.runner.wake();
                        }
                    }
                    within_phone.is_ready = ready;
                    // a job that stood still goes on, or the other way round
                    if self.is_afar == ready {
                        self.is_afar = !ready;
                        self.show_job(app.as_ref());
                    }
                    if !apps.is_empty() {
                        self.catalog = Catalog::new(apps.clone());
                        self.apps.replace(apps)?;
                        self.keeper.meet(&self.catalog);
                    }
                }
                Some(FromApp::Listening) => within_phone.look(),
                // our own app is in front, and he was somewhere else
                Some(FromApp::StepAside) if within_phone.is_ready => {
                    let is_known_here = is_there(open) && !within_phone.knows_the_app_before();
                    within_phone.bring_back(is_known_here.then(|| self.behind.app().to_owned()));
                }
                // the tunnel of the app has an address of its own in the private network
                Some(FromApp::Place { address, port }) => {
                    if let Some(port) = way::told(store::anywhere(&self.udid)?.as_ref(), address, port) {
                        info!("the phone can be reached from anywhere");
                        store::keep_place(address, port)?;
                    }
                }
                Some(FromApp::Hearing { text }) => {
                    let is_known = self.known(&text, &self.catalog).is_some();
                    hearing = (!is_known).then(|| (text.clone(), Instant::now()));
                    within_phone.look();
                    if let Some(app) = app.as_ref().filter(|_| is_known) {
                        app.send(ToApp::Known { text });
                    }
                }
                Some(FromApp::Task { id, text, is_called }) => {
                    hearing = None;
                    asked = Some(Asked { id, text, is_called, since: Instant::now() });
                }
                _ => {}
            }
        }
    }

    /// He paused, so whoever thinks is asked already.
    async fn guess_from_afar(&mut self, words: String, page: Option<Screen>, last: Option<Guess>) -> Option<Guess> {
        if words.split_whitespace().count() < 2 || last.as_ref().is_some_and(|last| fold(&last.words) == fold(&words)) {
            return last;
        }
        let catalog = self.catalog.clone();
        match self.think_ahead(words, page, last, &catalog).await {
            Ok(guess) => Some(guess),
            Err(error) => {
                warn!(%error, "thinking ahead failed");
                self.talk.start_over();
                None
            }
        }
    }

    /// `can_go_on`: what has become a job of several parts is gone on with as soon as this is over.
    async fn do_from_afar(&mut self, (id, text, is_called): (&str, &str, bool), guess: Option<Guess>, can_go_on: bool, within_phone: &mut Within, app: &mut Option<Companion>) -> Result<(), ServeError> {
        self.recall(id);
        if !self.is_begun(id) {
            let catalog = self.catalog.clone();
            let page = within_phone.page(text);
            let wish = Wish { id, is_watched: true, request: text, words: text, is_called, is_new_talk: false, page: page.as_ref(), share: None };
            let reach = match within_phone {
                Within { device, pump, is_ready: true, .. } => Reach::Bridge(device, pump),
                _ => Reach::Afar,
            };
            match self.fulfil(wish, guess, reach, &catalog, app.as_mut()).await? {
                Some(result) => self.last = Some(Begun { id: id.to_owned(), result }),
                // it has become a job of several parts, which needs the screen
                None => {
                    if let Some(app) = app.as_ref().filter(|_| !can_go_on) {
                        app.send_about(id, ToApp::Failed { text: GOES_ON_LATER.into() });
                    }
                }
            }
        } else if self.last.as_ref().is_none_or(|last| last.id != id)
            && let Some(app) = app.as_ref().filter(|_| !can_go_on)
        {
            // a job that stands still says nothing by itself, and the app would wait for it
            app.send_about(id, ToApp::Failed { text: GOES_ON_LATER.into() });
        }
        self.tell_all(id, app.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashMap;

    use idevice::rsd::{RsdHandshake, RsdService};
    use idevice::tcp::adapter::Adapter;

    use super::*;
    use crate::bridge::{BridgeOp, BridgeReply};
    use crate::core::screen::HOME_SCREEN;
    use crate::way::Kind;

    #[test]
    fn nobody_goes_in_before_the_app_has_spoken_or_beside_a_phone_that_is_at_work() {
        // whether it had its time to say so, and whether nobody needs the phone
        let cases = [(false, false), (false, true), (true, false), (true, true)];
        assert_eq!(cases.map(|(had_time, is_idle)| may_go_in(false, had_time, is_idle)), [false, false, true, true]);
        assert_eq!(cases.map(|(had_time, is_idle)| may_go_in(true, had_time, is_idle)), [false, true, false, true]);
    }

    /// Going in takes 4 s here and is given up after 10 s, like `go_over`.
    #[tokio::test(start_paused = true)]
    async fn a_search_that_was_stopped_begins_anew_with_all_its_time() {
        let (allow, may) = watch::channel(false);
        let (begun, over) = (Cell::new(0), Cell::new(0));
        let going_in = async || {
            begun.set(begun.get() + 1);
            let is_in = tokio::time::timeout(Duration::from_secs(10), tokio::time::sleep(Duration::from_secs(4))).await.is_ok();
            over.set(over.get() + 1);
            is_in
        };
        let start = tokio::time::Instant::now();
        let owner = async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            assert_eq!(begun.get(), 0, "the app has not spoken yet");
            tell_news(&allow, true);
            tokio::time::sleep(Duration::from_secs(2)).await;
            // the same again changes nothing, but a phone that reads itself after all has it for itself
            tell_news(&allow, true);
            tell_news(&allow, false);
            tokio::time::sleep(Duration::from_secs(60)).await;
            assert_eq!((begun.get(), over.get()), (1, 0));
            tell_news(&allow, true);
            tokio::time::sleep(Duration::from_secs(3)).await;
            // stopped and allowed again before anybody looked, as after a request that was done from afar
            tell_news(&allow, false);
            tell_news(&allow, true);
            std::future::pending::<()>().await;
        };
        let is_in = tokio::select! {
            is_in = whenever(may, going_in) => is_in,
            () = owner => unreachable!("it never ends"),
        };
        assert_eq!((is_in, begun.get(), over.get(), start.elapsed().as_secs()), (true, 3, 1, 70));
    }

    #[tokio::test]
    async fn a_stopped_search_has_let_go_before_anything_is_done() {
        let (allow, may) = watch::channel(true);
        let held = std::rc::Rc::new(());
        let search = whenever(may, async || {
            let _session = held.clone();
            std::future::pending::<()>().await;
        });
        tokio::pin!(search);
        assert!(tokio::time::timeout(Duration::from_millis(10), search.as_mut()).await.is_err());
        assert_eq!(std::rc::Rc::strong_count(&held), 2, "it goes in");
        assert!(stop(&allow, search.as_mut()).await.is_none());
        assert_eq!(std::rc::Rc::strong_count(&held), 1);
    }

    #[test]
    fn a_request_waits_as_long_as_going_in_may_take_if_somebody_answers() {
        // greeting the reader twice, ending it and greeting the next one
        assert!(time_to_get_in(true) > Duration::from_secs(9) && time_to_get_in(true) >= TIME_TO_OPEN);
        assert!(time_to_get_in(false) < Duration::from_secs(4), "nobody waits for a way that is dead");
    }

    #[tokio::test]
    async fn the_app_from_before_comes_from_whoever_was_in_the_phone_last() {
        let mut phone = Within::new();
        assert!(!phone.knows_the_app_before());
        phone.bring_back(Some("com.example.before".to_owned()));
        assert!(matches!(phone.pump.next().await.1, BridgeOp::Open { bundle_id, link: None } if bundle_id == "com.example.before"));
        phone.bring_back(None);
        assert!(matches!(phone.pump.next().await.1, BridgeOp::BringBack));
        // our own page and the home screen tell nothing about it
        let page = |app: &str| BridgeReply::Screen { screen: Screen { bundle_id: app.to_owned(), ..Screen::default() }, secrets: Vec::new(), is_still: true };
        for (app, knows) in [(guard::OWN, false), (HOME_SCREEN, false), ("com.example.before", true)] {
            phone.pump.answer(1, page(app));
            assert_eq!(phone.knows_the_app_before(), knows, "{app}");
        }
        let mut outside = Within::new();
        outside.is_outside = true;
        assert!(outside.knows_the_app_before());
    }

    /// A way at whose other end nobody answers is given up, but not sooner because the search was stopped before.
    #[tokio::test(start_paused = true)]
    async fn a_way_that_is_dead_is_given_up_after_its_whole_time() {
        let (ours, _silent) = tokio::io::duplex(1 << 16);
        let place = |text: &str| text.parse().expect("an address");
        let tunnel = Adapter::new(Box::new(ours), place("fd00::1"), place("fd00::2")).to_async_handle();
        let apps = RsdService { entitlement: String::new(), port: 1000, uses_remote_xpc: true, features: None, service_version: None };
        let services = RsdHandshake { services: HashMap::from([("com.apple.coredevice.appservice".to_owned(), apps)]), protocol_version: 7, properties: HashMap::new(), uuid: String::new() };
        let route = Route { tunnel, services, kind: Kind::Anywhere, pulse: None, held: None };
        assert!(!route.answers().await, "so a request does not wait for it");
        let start = tokio::time::Instant::now();
        assert!(go_over(Some(&route), &mut Way::new("TEST", None)).await.is_none());
        let whole = start.elapsed();
        assert!(whole > Duration::from_secs(5), "{whole:?}");
        let mut way = Way::new("TEST", None);
        let (allow, may) = watch::channel(true);
        let start = tokio::time::Instant::now();
        let stopped = async {
            tokio::time::sleep(Duration::from_secs(5)).await;
            tell_news(&allow, false);
            tokio::time::sleep(Duration::from_secs(30)).await;
            tell_news(&allow, true);
            std::future::pending::<()>().await;
        };
        let phone = tokio::select! {
            phone = whenever(may, async || go_over(Some(&route), &mut way).await) => phone,
            () = stopped => unreachable!("it never ends"),
        };
        assert!(phone.is_none() && !route.is_gone());
        assert_eq!(start.elapsed().as_secs(), (Duration::from_secs(35) + whole).as_secs());
    }
}
