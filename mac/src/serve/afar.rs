//! The app is on the line while nobody can enter the phone from this Mac, as on mobile data.
//!
//! If the tunnel of the app holds a way into the phone (`ios/Route`), everything goes on: this Mac thinks, and the phone reads and presses by
//! itself, one round trip for each step. If not, what needs no screen is done as always, and the phone is looked for all the while.

use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tracing::{info, warn};

use super::appointment::BEFORE_OWED;
use super::asleep::{go_over, reach};
use super::early::{Early, early, still_opened};
use super::heed::within;
use super::talk::{Guess, may_be_all};
use super::work::{Begun, Wish};
use super::{now, BETWEEN_SEARCHES, SENTENCE, SHORT_PAUSE, ServeError, Service, TICK, may_repair, next, repair, rest};
use crate::abilities;
use crate::afar::{GOES_ON_LATER, Reach};
use crate::bridge::{BridgeDevice, BridgeSender, Pump};
use crate::companion::{Companion, FromApp, ToApp};
use crate::core::catalog::{Catalog, points_at_page};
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
    /// The app that was sent for in the middle of his sentence, unless the phone has refused it. Until that is read, `seen` is the page he spoke
    /// in front of, and whoever has to think does not wait for more.
    ahead: Option<String>,
    /// The phone has said that this app is there. If ours is in front after that, it came later.
    has_come: bool,
    /// The page he spoke in front of when the first of them was sent for. It cannot be read again, and he may say at any later word that he means it.
    left: Option<(Instant, Screen)>,
    /// Our own app was in front only for a moment, so what he means by "bunu" does not stand on our page.
    is_passing: bool,
    /// The apps that came to the front while he spoke, as soon as the phone says so, and those that it did not open.
    opened: (mpsc::UnboundedSender<Went>, mpsc::UnboundedReceiver<Went>),
}

/// The app that came to the front, or the one that did not.
type Went = Result<String, String>;

/// When the page was asked for, and what stands there.
type Reading = JoinHandle<Option<(Instant, Screen)>>;

/// What a pause of his leads to.
#[derive(Debug, PartialEq)]
enum Pause {
    /// It is not known yet what he wants, or it is asked about already.
    Waits,
    /// He sees what he names, so nobody has to think, and nobody waits whether more comes.
    AtHand,
    /// Whoever thinks is asked, about this page if there is a way into the phone.
    Asks(Option<Box<Screen>>),
}

/// Whether he may still be speaking. What was understood at once is not `hearing` any more, but nothing else may begin before he has it. A
/// sentence that nobody finishes is not waited for for ever.
fn is_speaking(hearing: Option<&(String, Instant)>, said: Option<&(String, Instant)>) -> bool {
    hearing.is_some() || said.is_some_and(|(_, last)| last.elapsed() < SENTENCE)
}

/// Waits for the reading that goes on. Nothing is lost if somebody stops waiting.
async fn read(reading: &mut Option<Reading>) -> Option<(Instant, Screen)> {
    let Some(page) = reading else { return std::future::pending().await };
    let page = page.await.ok().flatten();
    *reading = None;
    page
}

async fn shown(device: BridgeDevice) -> Option<(Instant, Screen)> {
    let begun = Instant::now();
    device.read_front("", &Screen::default()).await.ok().map(|page| (begun, page))
}

/// Tells of it only when it is done. If the phone refuses, his request still opens the app or says why it cannot.
async fn go(mut device: BridgeDevice, app: String, tell: mpsc::UnboundedSender<Went>) {
    let went = device.go_to(&app, None).await;
    if let Err(error) = &went {
        warn!(%error, "the app did not open early");
    }
    // nobody hears it any more if the app has hung up meanwhile
    drop(tell.send(if went.is_ok() { Ok(app) } else { Err(app) }));
}

/// Whether what was asked ahead still counts, with this page in front. Our own app makes way for the one he was in, so a question about our page
/// counts only as long as that is seen to be there, or if an app was `opened` for him, for then nothing else can be seen of it any more.
fn still_counts(guess: &Guess, page: Option<&Screen>, opened: Option<&str>) -> bool {
    let is_ours = guess.thought.as_ref().is_some_and(|thought| thought.screen.bundle_id == guard::OWN);
    !is_ours || page.is_some_and(|page| page.bundle_id == guard::OWN) || opened.is_some()
}

/// The same once our app has said that it was in front only for a moment: then nothing on our page is what he means by "bunu".
fn goes_on(guess: &Guess, opened: Option<&str>) -> bool {
    still_counts(guess, None, opened.filter(|_| !points_at_page(&guess.words)))
}

impl Within {
    fn new() -> Self {
        let (sender, pump) = BridgeSender::new();
        Self { device: BridgeDevice::new(sender), pump, is_ready: false, is_outside: false, reading: None, seen: None, ahead: None, has_come: false, left: None, is_passing: false, opened: mpsc::unbounded_channel() }
    }

    fn look(&mut self) {
        let is_news = self.seen.as_ref().is_none_or(|(begun, page)| begun.elapsed() >= AGAIN || self.is_left(page));
        if !self.is_ready || self.reading.is_some() || !is_news {
            return;
        }
        let device = self.device.clone();
        self.reading = Some(tokio::spawn(shown(device)));
    }

    /// Whether another app was sent for since he looked at this page.
    fn is_left(&self, page: &Screen) -> bool {
        self.ahead.as_ref().is_some_and(|app| page.bundle_id != *app)
    }

    /// Whether somebody who thinks has to wait for the reading that goes on. The page he spoke in front of will do: he may only want something
    /// that needs no page of the app, or that a link leads to. Our own page says less than the one that is there in a moment.
    fn waits_for_page(&self) -> bool {
        self.reading.is_some() && !self.seen.as_ref().is_some_and(|(_, page)| self.is_left(page) && page.bundle_id != guard::OWN)
    }

    /// Whether these words name something on the page he looks at, such as the row "Safari" in the settings, or may do so if nobody has read it.
    fn may_be_here(&self, words: &str) -> bool {
        self.seen.as_ref().map_or_else(|| abilities::may_name(words), |(_, page)| abilities::at_hand(words, page).is_some())
    }

    /// Opens the app for a request that is known, which needs no page. A reading that has begun goes on: the phone does one thing after the other and
    /// ends it first anyway, and "X'i aç" may still become "X'i aç ve bunu Ali'ye gönder".
    fn go_ahead(&mut self, app: String) {
        tokio::spawn(go(self.device.clone(), app.clone(), self.opened.0.clone()));
        self.leave_for(app);
    }

    /// Opens the app for somebody who has to think, and keeps the page in front of which he said so.
    fn go_ahead_from_here(&mut self, app: String) {
        let going = go(self.device.clone(), app.clone(), self.opened.0.clone());
        let is_seen = self.reading.is_some() || self.seen.as_ref().is_some_and(|(begun, _)| begun.elapsed() < FRESH);
        if is_seen {
            tokio::spawn(going);
        } else {
            self.seen = None;
            let page = shown(self.device.clone());
            // the phone does one thing after the other, so the page has to be asked for first
            self.reading = Some(tokio::spawn(async move { tokio::join!(biased; page, async { drop(tokio::spawn(going)) }).0 }));
        }
        self.leave_for(app);
    }

    fn leave_for(&mut self, app: String) {
        self.left = self.left.take().or_else(|| self.seen.clone().filter(|(begun, _)| begun.elapsed() < FRESH));
        (self.ahead, self.has_come) = (Some(app), false);
    }

    /// What became of an app that was sent for. If the phone has refused it, he still looks at what he looked at.
    fn learn(&mut self, went: &Went) {
        match went {
            Ok(app) => self.has_come |= self.ahead.as_ref() == Some(app),
            Err(app) => drop(self.ahead.take_if(|ahead| ahead == app)),
        }
    }

    /// What came of a reading. If nothing did, the page he spoke in front of is still better than none.
    fn take_in(&mut self, page: Option<(Instant, Screen)>) {
        let last = self.seen.take().filter(|(_, last)| self.is_left(last));
        self.seen = page.or(last);
        self.left = self.left.take().or_else(|| self.seen.clone().filter(|(_, page)| self.is_left(page)));
    }

    /// The sentence that an app was opened for is over. He looks at that app now, and at nothing that was read before.
    fn arrive(&mut self) {
        self.seen = self.seen.take().filter(|(_, page)| !self.is_left(page));
        (self.ahead, self.left, self.is_passing) = (None, None, false);
    }

    /// He hands over a sentence, and `said` is what was heard of one until now. Whoever gives a sentence up and writes the next one tells nobody, so
    /// only the same words belong to the app that was opened and to the page before it.
    fn hand_over(&mut self, words: &str, said: Option<&str>) {
        if said.is_none_or(|said| fold(said) != fold(words)) {
            self.arrive();
        }
    }

    /// Something else is in front soon. The phone does one thing after the other, so it still ends a reading that it has begun.
    fn forget_page(&mut self) {
        if let Some(reading) = self.reading.take() {
            reading.abort();
        }
        self.seen = None;
    }

    /// Reads the page once more, however lately that was done.
    fn look_again(&mut self) {
        self.forget_page();
        self.look();
    }

    /// Our own app is in front and has nothing to show. An app that was sent for takes its place anyway, unless ours came after it: then it is sent
    /// for once more. If the phone refuses that, ours asks again.
    fn make_way(&mut self) {
        let Some(app) = self.ahead.clone() else { return self.bring_back() };
        self.is_passing = true;
        if std::mem::take(&mut self.has_come) {
            self.forget_page();
            tokio::spawn(go(self.device.clone(), app, self.opened.0.clone()));
        }
    }

    /// Nobody waits for it, but what was read before is over.
    fn bring_back(&mut self) {
        self.forget_page();
        let device = self.device.clone();
        tokio::spawn(async move { device.bring_back().await });
    }

    /// The page and when reading it began, if that was lately. One he asks for a code on is read again, because codes were taken out of it. One
    /// that he has left stays as it was, and is the one he means by "bunu", unless it is ours and our app was only passing.
    fn page(&mut self, words: &str) -> Option<(Instant, Screen)> {
        let is_meant = points_at_page(words);
        let is_passing = |page: &Screen| is_meant && self.is_passing && page.bundle_id == guard::OWN;
        let is_his = |(begun, page): &(Instant, Screen)| (begun.elapsed() < FRESH || self.is_left(page)) && !is_passing(page) && !conceal::asks_for_code(words);
        let meant = self.left.as_ref().filter(|page| is_meant && is_his(page));
        let page = meant.or(self.seen.as_ref().filter(|page| is_his(page))).cloned();
        self.seen = None;
        page
    }

    /// He has said it all: the page his request begins on, and the app that was opened for it. If he means the page before that app, it is that one.
    fn begins_on(&mut self, words: &str) -> (Option<Screen>, Option<String>) {
        let page = self.page(words).filter(|(_, page)| !self.is_left(page) || points_at_page(words));
        (self.left, self.is_passing) = (None, false);
        (page.map(|(_, page)| page), self.ahead.take())
    }

    /// He paused after these words. A page on which they name something is kept for the press, as old as it is.
    /// What nobody called for does not come here: the app hands it over only when all of it is said (`Assistant.hear`).
    fn pause(&mut self, words: &str, last: Option<&Guess>) -> Pause {
        if !may_be_all(words, last) {
            return Pause::Waits;
        }
        match self.page(words) {
            // what he named the app for he has not seen there yet
            Some(seen) if self.ahead.is_none() && abilities::at_hand(words, &seen.1).is_some() => {
                self.seen = Some(seen);
                Pause::AtHand
            }
            // without the page he would be told that there is none
            None if self.is_ready => Pause::Waits,
            seen => Pause::Asks(seen.map(|(_, page)| Box::new(page))),
        }
    }
}

/// Whether the way that was open before the call still is.
fn is_there(open: Option<&Route>) -> bool {
    open.is_some_and(|route| !route.is_gone())
}

/// Looks for the phone until it can be entered, over the way that is still `open` if there is one. While the phone is outside iOS opens no
/// other, so nobody knocks. Tells when it lets nobody in.
async fn look_for(open: Option<&Route>, way: &mut Way, udid: &str, brought_back: &mut Option<Instant>, mut is_outside: watch::Receiver<bool>, is_shut: &watch::Sender<bool>) -> Phone {
    let mut is_told = false;
    loop {
        if *is_outside.borrow_and_update() {
            if let Some(phone) = go_over(open, way).await {
                return phone;
            }
            is_shut.send_replace(true);
            tokio::select! {
                Ok(()) = is_outside.changed() => {}
                () = tokio::time::sleep(BETWEEN_SEARCHES), if is_there(open) => {}
                else => std::future::pending().await,
            }
            if !*is_outside.borrow() {
                // some Wi-Fi
                is_shut.send_replace(false);
                way.hurry();
            }
            continue;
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
        info!("the app is on the line, the phone is out of reach");
        self.is_called_in_vain = false;
        self.is_afar = true;
        self.welcome(&app).await;
        // the search goes on while messages are read, so for this time it has the way for itself
        let stand_in = Way::in_place_of(&self.way, store::anywhere(&self.udid)?);
        let mut way = std::mem::replace(&mut self.way, stand_in);
        way.hurry();
        let udid = self.udid.clone();
        let (tell, is_shut) = watch::channel(false);
        let (tell_outside, is_outside) = watch::channel(false);
        let search = look_for(open, &mut way, &udid, brought_back, is_outside, &tell);
        let mut guess = None;
        let result = self.listen_from_afar(app, open, search, &tell_outside, is_shut, &mut guess).await;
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
        search: impl Future<Output = Phone>,
        tell_outside: &watch::Sender<bool>,
        mut is_shut: watch::Receiver<bool>,
        guess: &mut Option<Guess>,
    ) -> Result<Option<Phone>, ServeError> {
        let mut app = Some(app);
        tokio::pin!(search);
        let mut within_phone = Within::new();
        let mut last_heard = Instant::now();
        let mut hearing: Option<(String, Instant)> = None;
        // all that was heard of a sentence that is not handed over yet, and when the last word of it came
        let mut said: Option<(String, Instant)> = None;
        let mut asked: Option<Asked> = None;
        let mut opened_early: Option<String> = None;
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
            let may_begin = if within_phone.is_ready { !within_phone.waits_for_page() } else { *is_shut.borrow() };
            if let Some(Asked { id, text, is_called, .. }) = asked.take_if(|asked| may_begin || asked.since.elapsed() >= TIME_TO_GET_IN) {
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
            let (is_ready, is_reading, waits_for_page) = (within_phone.is_ready, within_phone.reading.is_some(), within_phone.waits_for_page());
            // nobody wants anything: at home the Mac does better by itself, and outside only what the phone cannot do alone
            let has_reason = match within_phone.is_outside {
                true => is_there(open) && self.needs_the_phone(),
                false => last_heard.elapsed() >= BEFORE_GOING_IN,
            };
            let is_quiet = asked.is_none() && !is_speaking(hearing.as_ref(), said.as_ref()) && guess.is_none() && !is_reading;
            let is_idle = has_reason && is_quiet;
            let has_part = is_ready && is_quiet && self.has_work(true);
            let Within { pump, reading, opened: (_, opened), .. } = &mut within_phone;
            let message = tokio::select! {
                biased;
                message = async { match put_off { Some(message) => Some(message), None => next(&mut app).await } } => message,
                (id, op) = pump.next() => {
                    if let Some(app) = &app {
                        app.send(ToApp::Bridge { id, op });
                    }
                    continue;
                }
                Some(went) = opened.recv() => {
                    if let Ok(app) = &went {
                        self.keeper.opened(app);
                    }
                    within_phone.learn(&went);
                    continue;
                }
                page = read(reading), if is_reading => {
                    within_phone.take_in(page);
                    continue;
                }
                phone = &mut search, if !is_ready || is_idle => return Ok(Some(phone)),
                () = is_pause, if !waits_for_page => {
                    let Some((words, _)) = hearing.take() else { continue };
                    match within_phone.pause(&words, guess.as_ref()) {
                        Pause::Waits => {}
                        Pause::AtHand => {
                            if let Some(app) = &app {
                                app.send(ToApp::Known { text: words });
                            }
                        }
                        Pause::Asks(page) => {
                            let catalog = self.catalog.clone();
                            *guess = self.think_ahead(words, page.map(|page| *page), guess.take(), &catalog).await;
                        }
                    }
                    continue;
                }
                Ok(()) = is_shut.changed(), if asked.is_some() && !is_ready => continue,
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
                    // nobody has finished that sentence, and everything else would wait for it
                    if asked.is_none()
                        && last_heard.elapsed() >= SENTENCE
                        && let Some(guess) = guess.take()
                    {
                        self.forget(&guess);
                    }
                    // he gave that sentence up, and what he wants next has nothing to do with it
                    if said.take_if(|(_, last)| last.elapsed() >= SENTENCE).is_some() {
                        within_phone.arrive();
                        opened_early = None;
                    }
                    if is_quiet && last_heard.elapsed() > BEFORE_OWED && !self.has_work(true) {
                        self.tell_owed(app.as_ref())?;
                    }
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
                            self.debts.owe(&plan, now())?;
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
            opened_early = still_opened(opened_early, &message);
            if let FromApp::Task { text, .. } = &message {
                within_phone.hand_over(text, said.as_ref().map(|(said, _)| said.as_str()));
            }
            // the sentence is over, whoever does what it says
            if matches!(message, FromApp::Task { .. } | FromApp::Answered) {
                (hearing, said) = (None, None);
            }
            if matches!(message, FromApp::Listening | FromApp::Answered | FromApp::Stop { .. }) {
                within_phone.arrive();
            }
            // what he takes back before it is begun is known to nobody else
            if let FromApp::Stop { id } = &message
                && asked.take_if(|asked| asked.id == *id).is_some()
                && let Some(guess) = guess.take()
            {
                self.forget(&guess);
            }
            match self.heed(message, guess, app.as_ref())? {
                Some(FromApp::BridgeResult { id, reply }) => within_phone.pump.answer(id, *reply),
                Some(FromApp::Local { ready, is_outside, does_deeds, apps }) => {
                    info!(ready, is_outside, does_deeds, apps = apps.len(), "the phone reads itself");
                    within_phone.is_outside = is_outside;
                    within_phone.device.does_deeds = does_deeds;
                    tell_outside.send_replace(is_outside);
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
                        (within_phone.seen, within_phone.ahead, within_phone.left, within_phone.is_passing) = (None, None, None, false);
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
                Some(FromApp::StepAside) if within_phone.is_ready => {
                    within_phone.make_way();
                    let ahead = within_phone.ahead.as_deref();
                    if let Some(wrong) = guess.take_if(|guess| !goes_on(guess, ahead)) {
                        self.talk.start_over();
                        *guess = wrong.without_thought();
                    }
                }
                // the tunnel of the app has an address of its own in the private network
                Some(FromApp::Place { address, port }) => {
                    if let Some(port) = way::told(store::anywhere(&self.udid)?.as_ref(), address, port) {
                        info!("the phone can be reached from anywhere");
                        store::keep_place(address, port)?;
                    }
                }
                Some(FromApp::Hearing { text }) => {
                    let known = self.known(&text, &self.catalog, self.talk.just_now());
                    let is_known = known.is_some();
                    said = Some((text.clone(), Instant::now()));
                    hearing = said.clone().filter(|_| !is_known);
                    match early(&text, known.as_ref(), &self.catalog, opened_early.as_deref(), self.runner.is_undisturbed(&self.jobs, now())) {
                        Early::Opens(app) if within_phone.is_ready && (is_known || !within_phone.may_be_here(&text)) => {
                            info!("opening early");
                            opened_early = Some(app.clone());
                            if is_known { within_phone.go_ahead(app) } else { within_phone.go_ahead_from_here(app) }
                        }
                        Early::Opens(_) if !is_known => within_phone.look(),
                        Early::Reads => within_phone.look(),
                        Early::Opens(_) | Early::Nothing => {}
                    }
                    if let Some(app) = app.as_ref().filter(|_| is_known) {
                        app.send(ToApp::Known { text });
                    }
                }
                Some(FromApp::Task { id, text, is_called }) => {
                    // whoever was asked is thinking meanwhile, so this look seldom costs any time
                    if guess.as_ref().is_some_and(|guess| !still_counts(guess, None, within_phone.ahead.as_deref()) && fold(&guess.words) == fold(&text)) {
                        within_phone.look_again();
                    }
                    asked = Some(Asked { id, text, is_called, since: Instant::now() });
                }
                _ => {}
            }
        }
    }

    /// `can_go_on`: what has become a job of several parts is gone on with as soon as this is over.
    async fn do_from_afar(&mut self, (id, text, is_called): (&str, &str, bool), guess: Option<Guess>, can_go_on: bool, within_phone: &mut Within, app: &mut Option<Companion>) -> Result<(), ServeError> {
        self.recall(id);
        if !self.is_begun(id) {
            let catalog = self.catalog.clone();
            let (page, opened) = within_phone.begins_on(text);
            let guess = match guess {
                // the same words are asked once more, and whoever answered them already may take for done what nobody did; what he heard last goes along
                Some(wrong) if !still_counts(&wrong, page.as_ref(), opened.as_deref()) => {
                    self.talk.start_over();
                    wrong.without_thought()
                }
                guess => guess,
            };
            // our own page may have been read before our app made way, so without a guess it is read again, unless another app is there by now
            let page = page.filter(|page| opened.is_some() || page.bundle_id != guard::OWN);
            let wish = Wish { id, is_watched: true, request: text, words: text, is_called, is_new_talk: false, page: page.as_ref(), opened: opened.as_deref(), share: None };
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
    use super::*;
    use crate::ax::{ObjectRef, Rect};
    use crate::bridge::{BridgeOp, BridgeReply};
    use crate::core::screen::{Item, Role};
    use crate::serve::talk::Thought;
    use crate::web::Ahead;

    const WORDS: &str = "bu sayfada ne yazıyor";
    const OTHER: &str = "com.example.app";

    /// A phone that reads itself and showed a page with this button so long ago.
    fn showing(label: &str, age: Duration) -> Within {
        let button = Item {
            object: ObjectRef { pid: 1, id: 1, is_app: false },
            role: Role::Button,
            label: label.into(),
            value: String::new(),
            whole: None,
            is_selected: false,
            is_enabled: true,
            is_focused: false,
            is_web: false,
            frame: Rect::default(),
        };
        let page = Screen { bundle_id: "com.example.app".into(), items: vec![button], ..Screen::default() };
        let begun = Instant::now().checked_sub(age).expect("this Mac has run for longer");
        Within { is_ready: true, seen: Some((begun, page)), ..Within::new() }
    }

    #[test]
    fn what_he_names_is_pressed_without_a_question() {
        let mut within_phone = showing("Devam", Duration::ZERO);
        assert_eq!(within_phone.pause("Devam'a bas", None), Pause::AtHand);
        assert!(within_phone.seen.is_some(), "it is pressed on this page");
        assert_eq!(showing("Devam", Duration::ZERO).pause("Devam", None), Pause::Waits, "a single word may go on");
        assert_eq!(showing("Devam", FRESH).pause("Devam'a bas", None), Pause::Waits, "the page is too old");
        assert!(matches!(showing("Devam", Duration::ZERO).pause("Devam'a bas sonra aramaları göster", None), Pause::Asks(Some(_))), "more came");
        assert!(matches!(showing("Bitir", Duration::ZERO).pause("Devam'a bas", None), Pause::Asks(Some(_))), "it is not there");
        assert_eq!(Within::new().pause("Devam'a bas", None), Pause::Asks(None), "nobody can read the phone");
    }

    /// Does what it is told next and answers so.
    async fn does(within_phone: &mut Within, reply: BridgeReply) -> BridgeOp {
        let (id, op) = tokio::time::timeout(Duration::from_secs(5), within_phone.pump.next()).await.expect("the phone is told something");
        within_phone.pump.answer(id, reply);
        op
    }

    fn going() -> BridgeOp {
        BridgeOp::GoTo { bundle_id: "com.example.new".into(), link: None }
    }

    fn page_of(bundle_id: &str) -> BridgeReply {
        BridgeReply::Screen { screen: Screen { bundle_id: bundle_id.into(), ..Screen::default() }, secrets: Vec::new(), is_still: true }
    }

    #[tokio::test]
    async fn an_app_that_opens_early_is_read_while_he_goes_on() {
        let mut within_phone = showing("Devam", Duration::ZERO);
        within_phone.go_ahead_from_here("com.example.new".into());
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, going());
        assert_eq!(within_phone.opened.1.recv().await, Some(Ok("com.example.new".into())));
        within_phone.look();
        assert!(!within_phone.waits_for_page(), "he may have said it all, and what he looked at is there");
        assert!(matches!(does(&mut within_phone, page_of("com.example.new")).await, BridgeOp::ReadFront { .. }));
        let page = read(&mut within_phone.reading).await;
        within_phone.take_in(page);
        assert!(matches!(within_phone.pause("Yenide aramaları göster", None), Pause::Asks(Some(page)) if page.bundle_id == "com.example.new"));
    }

    /// Whoever thinks may only want a link, or nothing of the app at all.
    #[tokio::test]
    async fn nobody_waits_for_the_page_of_an_app_named_last() {
        let mut within_phone = showing("Devam", Duration::ZERO);
        within_phone.go_ahead_from_here("com.example.new".into());
        assert!(within_phone.reading.is_none());
        assert!(matches!(within_phone.pause("aramaları göster Yenide", None), Pause::Asks(Some(page)) if page.bundle_id == "com.example.app"));
    }

    #[tokio::test]
    async fn a_page_that_nobody_has_read_yet_is_asked_for_before_the_app() {
        let mut within_phone = showing("Devam", FRESH);
        within_phone.go_ahead_from_here("com.example.new".into());
        assert!(within_phone.waits_for_page());
        assert!(matches!(does(&mut within_phone, page_of("com.example.app")).await, BridgeOp::ReadFront { .. }));
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, going());
        let page = read(&mut within_phone.reading).await;
        within_phone.take_in(page);
        assert_eq!(within_phone.page("Yenide aramaları göster").map(|(_, page)| page.bundle_id).as_deref(), Some("com.example.app"));
    }

    #[tokio::test]
    async fn what_is_known_already_waits_for_no_page() {
        let mut within_phone = showing("Devam", FRESH);
        within_phone.go_ahead("com.example.new".into());
        assert!(within_phone.reading.is_none(), "nobody asks for one");
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, going());
        assert_eq!(within_phone.opened.1.recv().await, Some(Ok("com.example.new".into())));
        assert!(within_phone.opened.1.try_recv().is_err());
    }

    /// "Yeni'yi aç" is known, and then he goes on. What was read before the reading that is still under way is too old by then.
    #[tokio::test]
    async fn the_page_that_is_being_read_when_a_known_app_opens_is_kept() {
        let mut within_phone = showing("Devam", FRESH);
        within_phone.look();
        let (id, _) = within_phone.pump.next().await;
        within_phone.go_ahead("com.example.new".into());
        assert!(within_phone.reading.is_some(), "it goes on");
        within_phone.pump.answer(id, page_of("com.example.app"));
        let page = read(&mut within_phone.reading).await;
        within_phone.take_in(page);
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, going());
        assert_eq!(within_phone.begins_on("Yeni'yi aç ve bunu Ali'ye gönder").0.map(|page| page.bundle_id).as_deref(), Some("com.example.app"));
    }

    /// What the phone tells of an app that was sent for.
    async fn hears(within_phone: &mut Within) {
        let went = within_phone.opened.1.recv().await.expect("it says so");
        within_phone.learn(&went);
    }

    async fn is_idle(within_phone: &mut Within) -> bool {
        tokio::time::timeout(Duration::from_millis(50), within_phone.pump.next()).await.is_err()
    }

    /// He presses the button of the phone once more to end the sentence, and that brings our app in front of the one that has opened.
    #[tokio::test]
    async fn an_app_that_ours_has_covered_comes_back() {
        let mut within_phone = showing("Devam", Duration::ZERO);
        within_phone.go_ahead_from_here("com.example.new".into());
        within_phone.make_way();
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, going());
        assert!(is_idle(&mut within_phone).await, "it was on its way");
        hears(&mut within_phone).await;

        within_phone.make_way();
        within_phone.make_way();
        assert_eq!(does(&mut within_phone, BridgeReply::Error { text: "no".into() }).await, going());
        assert!(is_idle(&mut within_phone).await, "ours asks more than once");
        hears(&mut within_phone).await;
        within_phone.make_way();
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, BridgeOp::BringBack, "then it is the one from before");
    }

    /// "Yeni'den bunu", then he presses "Durdur" and writes. The app tells nobody that he gave the sentence up.
    #[tokio::test]
    async fn what_he_writes_has_nothing_to_do_with_a_sentence_he_gave_up() {
        let said = Some("Yeni'den bunu Ali'ye gönder");
        for (words, said, is_same) in [("yeni'den bunu Ali'ye gönder", said, true), ("bunu Ali'ye gönder", said, false), ("bunu Ali'ye gönder", None, false)] {
            let mut within_phone = showing("Devam", Duration::ZERO);
            within_phone.go_ahead_from_here("com.example.new".into());
            // what he writes on is not read yet
            within_phone.seen = None;
            within_phone.hand_over(words, said);
            let (page, opened) = within_phone.begins_on(words);
            assert_eq!((page.is_some(), opened.is_some()), (is_same, is_same), "{words}, {said:?}");
        }
    }

    #[tokio::test]
    async fn an_opening_that_the_phone_refuses_is_none() {
        let mut within_phone = showing("Devam", Duration::ZERO);
        within_phone.go_ahead_from_here("com.example.new".into());
        assert_eq!(does(&mut within_phone, BridgeReply::Error { text: "the phone is locked".into() }).await, going());
        assert_eq!(within_phone.opened.1.recv().await, Some(Err("com.example.new".into())));
    }

    /// "WhatsApp'a gir" opens the app, and is no word about a talk in it that is called "WhatsApp Business".
    #[tokio::test]
    async fn nothing_is_pressed_on_a_page_that_he_has_not_seen() {
        let mut within_phone = Within { ahead: Some("com.example.app".into()), ..showing("Yeni Uygulama", Duration::ZERO) };
        assert!(matches!(within_phone.pause("Yeni'ye gir", None), Pause::Asks(Some(_))));
        let mut within_phone = showing("Yeni Uygulama", Duration::ZERO);
        assert!(within_phone.may_be_here("Yeni'ye gir"), "it stands on the page he looks at");
        assert_eq!(within_phone.pause("Yeni'ye gir", None), Pause::AtHand);
        assert!(!showing("Devam", Duration::ZERO).may_be_here("Yeni'ye gir"));
        assert!(Within::new().may_be_here("Yeni'ye gir"), "nobody knows yet");
        assert!(!Within::new().may_be_here("Yeni'de aramaları"));
    }

    /// "Yeni'den" has opened the app before anybody could know that "bunu" would follow.
    #[tokio::test]
    async fn the_page_he_means_is_there_until_his_sentence_is_over() {
        let id = |page: Option<Screen>| page.map(|page| page.bundle_id);
        let left = || {
            let mut within_phone = showing("Devam", Duration::ZERO);
            within_phone.go_ahead_from_here("com.example.new".into());
            within_phone
        };
        let app = || Some("com.example.new".to_owned());
        assert_eq!(left().begins_on("Yeni'den bunu Ali'ye gönder").0.map(|page| page.bundle_id).as_deref(), Some("com.example.app"), "nobody was asked in a pause");
        assert_eq!(left().begins_on("Yeni'den Ali'ye selam gönder"), (None, app()), "the page of the app is read for that");

        let mut within_phone = left();
        assert!(matches!(within_phone.pause("Yeni'den bunu", None), Pause::Asks(Some(page)) if page.bundle_id == "com.example.app"));
        assert!(matches!(within_phone.pause("Yeni'den bunu Ali'ye", None), Pause::Asks(Some(page)) if page.bundle_id == "com.example.app"), "he paused twice");
        assert_eq!(id(within_phone.begins_on("Yeni'den bunu Ali'ye gönder").0).as_deref(), Some("com.example.app"), "asked about fewer words");

        let mut within_phone = left();
        within_phone.take_in(Some((Instant::now(), Screen { bundle_id: "com.example.new".into(), ..Screen::default() })));
        assert_eq!(id(within_phone.begins_on("Yeni'den Ali'ye bunu gönder").0).as_deref(), Some("com.example.app"), "the app was read before he said it");
        assert!(within_phone.left.is_none() && within_phone.ahead.is_none(), "the next sentence is about another page");
    }

    /// "Yeni'den bunu Ali'ye gönder", said about an answer that stands in our own app.
    #[tokio::test]
    async fn an_answer_on_our_own_page_can_be_what_he_means() {
        let words = "Yeni'den bunu Ali'ye gönder";
        let ours = || Screen { bundle_id: guard::OWN.into(), ..Screen::default() };
        let left = || {
            let mut within_phone = Within { is_ready: true, seen: Some((Instant::now(), ours())), ..Within::new() };
            within_phone.go_ahead_from_here("com.example.new".into());
            within_phone
        };
        assert_eq!(left().pause(words, None), Pause::Asks(Some(Box::new(ours()))));
        assert_eq!(left().begins_on(words), (Some(ours()), Some("com.example.new".to_owned())), "nobody was asked in a pause");
        assert_eq!(left().begins_on("Yeni'den Ali'ye selam gönder").0, None);

        let mut within_phone = Within { is_passing: true, ..left() };
        assert_eq!(within_phone.pause(words, None), Pause::Waits, "our app was there only for a moment");
        assert_eq!(within_phone.begins_on(words).0, None);
        assert!(!within_phone.is_passing, "the next sentence may be about our page");
    }

    #[tokio::test]
    async fn the_next_sentence_begins_where_the_last_one_has_led() {
        let mut within_phone = Within { ahead: Some("com.example.new".into()), ..showing("Devam", Duration::ZERO) };
        within_phone.arrive();
        assert!(within_phone.seen.is_none(), "that page is gone");
        let mut within_phone = Within { ahead: Some("com.example.app".into()), ..showing("Devam", Duration::ZERO) };
        within_phone.arrive();
        assert_eq!(within_phone.pause("Devam'a bas", None), Pause::AtHand, "now he sees it");
    }

    #[test]
    fn nothing_else_begins_before_he_has_what_was_understood() {
        let now = Instant::now();
        let said = |last: Instant| ("Devam'a".to_owned(), last);
        assert!(is_speaking(None, Some(&said(now))), "understood at once, and not handed over yet");
        assert!(is_speaking(Some(&said(now)), Some(&said(now))));
        assert!(!is_speaking(None, now.checked_sub(SENTENCE).map(said).as_ref()), "he never finished it");
        assert!(!is_speaking(None, None), "handed over");
    }

    /// What he names is pressed on the page that was read before he paused, so that page must not look newer than it is.
    #[test]
    fn a_page_keeps_its_age_until_it_is_too_old() {
        let mut within_phone = Within::new();
        let begun = Instant::now();
        within_phone.seen = Some((begun, page("com.example.app")));
        assert_eq!(within_phone.page("Devam'a bas").map(|(begun, _)| begun), Some(begun));
        assert!(within_phone.page("Devam'a bas").is_none(), "nobody has put it back");
        within_phone.seen = Some((begun.checked_sub(FRESH).expect("this Mac has run for longer"), page("com.example.app")));
        assert!(within_phone.page("Devam'a bas").is_none(), "too old");
    }

    fn page(bundle_id: &str) -> Screen {
        Screen { bundle_id: bundle_id.into(), ..Screen::default() }
    }

    fn asked_about(screen: Screen) -> Guess {
        Guess { words: WORDS.into(), thought: Some(Thought { screen, is_following: false }), search: None, searches: 0 }
    }

    /// The phone reads the page, and this app is in front.
    async fn sees(within_phone: &mut Within, bundle_id: &str) {
        let (id, op) = within_phone.pump.next().await;
        assert!(matches!(op, BridgeOp::ReadFront { .. }), "{op:?}");
        within_phone.pump.answer(id, BridgeReply::Screen { screen: page(bundle_id), secrets: Vec::new(), is_still: true });
        let page = read(&mut within_phone.reading).await;
        within_phone.take_in(page);
    }

    /// He pressed a button in another app, and ours comes to the front for a moment. What was asked in that moment is about the wrong page.
    #[tokio::test]
    async fn a_question_about_our_page_ends_when_our_app_makes_way() {
        let mut within_phone = Within { is_ready: true, ..Within::new() };
        within_phone.look();
        sees(&mut within_phone, guard::OWN).await;
        let guess = asked_about(within_phone.page(WORDS).expect("while he speaks our page is as good as any").1);
        within_phone.bring_back();
        assert!(!still_counts(&guess, None, None), "nobody knows yet what is there now");
        let (id, op) = within_phone.pump.next().await;
        assert_eq!(op, BridgeOp::BringBack);
        within_phone.pump.answer(id, BridgeReply::Ok);
        within_phone.look();
        sees(&mut within_phone, OTHER).await;
        let (now, opened) = within_phone.begins_on(WORDS);
        assert_eq!(now.as_ref().map(|page| page.bundle_id.as_str()), Some(OTHER));
        assert!(!still_counts(&guess, now.as_ref(), opened.as_deref()));
    }

    /// Our app may also leave by itself, and then nobody says so.
    #[tokio::test]
    async fn our_page_is_looked_for_once_more_when_he_is_done() {
        for (in_front, counts) in [(guard::OWN, true), (OTHER, false)] {
            let mut within_phone = Within { is_ready: true, seen: Some((Instant::now(), page(guard::OWN))), ..Within::new() };
            within_phone.look();
            assert!(within_phone.reading.is_none(), "it was read just now");
            within_phone.look_again();
            sees(&mut within_phone, in_front).await;
            assert_eq!(still_counts(&asked_about(page(guard::OWN)), within_phone.begins_on(WORDS).0.as_ref(), None), counts, "{in_front}");
        }
    }

    /// The page that is being read when he is done may be the one from before our app left.
    #[tokio::test(start_paused = true)]
    async fn a_reading_that_goes_on_when_he_is_done_does_not_count() {
        let mut within_phone = Within { is_ready: true, ..Within::new() };
        within_phone.look();
        let (early, _) = within_phone.pump.next().await;
        within_phone.look_again();
        // the phone does one thing after the other, so the page from before comes first
        within_phone.pump.answer(early, BridgeReply::Screen { screen: page(guard::OWN), secrets: Vec::new(), is_still: true });
        tokio::time::timeout(Duration::from_secs(1), sees(&mut within_phone, OTHER)).await.expect("it is read once more");
        assert!(!still_counts(&asked_about(page(guard::OWN)), within_phone.begins_on(WORDS).0.as_ref(), None));
    }

    /// What is searched for is the same on every page: it is neither begun a second time nor left running when nobody wants it any more.
    #[tokio::test]
    async fn a_search_outlives_the_thought_about_the_wrong_page_but_not_the_sentence() {
        let with_search = || {
            let (answer, running) = tokio::sync::oneshot::channel();
            let search = Some(Ahead::waits_for(WORDS.into(), running));
            (Guess { search, searches: 1, ..asked_about(page(guard::OWN)) }, answer)
        };
        let (guess, answer) = with_search();
        let left = guess.without_thought().expect("the search is left");
        assert!(left.thought.is_none());
        assert!(still_counts(&left, None, None), "nothing in it is about a page");
        let (begun, search) = left.search_for(WORDS);
        assert_eq!(begun, 1);
        answer.send("cevap".into()).expect("it goes on");
        assert_eq!(search.expect("the same words").answer().await.expect("an answer"), "cevap");

        let (guess, mut answer) = with_search();
        let (begun, search) = guess.search_for("başka bir soru");
        assert_eq!(begun, 1, "the one that ends counts, too");
        assert!(search.is_none());
        tokio::time::timeout(Duration::from_secs(1), answer.closed()).await.expect("nobody searches for what he did not say");

        assert!(asked_about(page(guard::OWN)).without_thought().is_none(), "nothing was searched for");
    }

    #[test]
    fn a_question_about_another_app_needs_no_second_look() {
        assert!(still_counts(&asked_about(page(OTHER)), None, None));
        assert!(still_counts(&asked_about(Screen::default()), None, None), "nobody can read the phone");
    }
    /// Our own page is in front, and he names another app: nobody has to see our page once more, because he leaves it anyway.
    #[tokio::test]
    async fn a_question_about_our_page_goes_along_to_the_app_he_names() {
        let words = "aramaları göster Yenide";
        let mut within_phone = Within { is_ready: true, seen: Some((Instant::now(), page(guard::OWN))), ..Within::new() };
        within_phone.go_ahead_from_here("com.example.new".into());
        assert!(!within_phone.waits_for_page(), "nobody reads the app he named last");
        let Pause::Asks(Some(ours)) = within_phone.pause(words, None) else { panic!("whoever thinks is asked while the app opens") };
        assert_eq!(ours.bundle_id, guard::OWN);
        let guess = Guess { words: words.into(), ..asked_about(*ours) };
        assert!(still_counts(&guess, None, within_phone.ahead.as_deref()), "so nobody looks once more");
        let (page, opened) = within_phone.begins_on(words);
        assert_eq!((page.as_ref(), opened.as_deref()), (None, Some("com.example.new")));
        assert!(still_counts(&guess, page.as_ref(), opened.as_deref()));
    }

    #[tokio::test]
    async fn a_question_about_our_page_is_looked_after_again_if_the_phone_refuses_the_app() {
        for (in_front, counts) in [(guard::OWN, true), (OTHER, false)] {
            let mut within_phone = Within { is_ready: true, seen: Some((Instant::now(), page(guard::OWN))), ..Within::new() };
            within_phone.go_ahead_from_here("com.example.new".into());
            assert_eq!(does(&mut within_phone, BridgeReply::Error { text: "no".into() }).await, going());
            within_phone.ahead = None;
            let guess = Guess { words: "aramaları göster Yenide".into(), ..asked_about(page(guard::OWN)) };
            assert!(!still_counts(&guess, None, within_phone.ahead.as_deref()));
            within_phone.look_again();
            sees(&mut within_phone, in_front).await;
            let (page, opened) = within_phone.begins_on(&guess.words);
            assert_eq!(still_counts(&guess, page.as_ref(), opened.as_deref()), counts, "{in_front}");
        }
    }

    /// "Yeni'den bunu gönder", said while our app only passes: what he means stood in the app before it.
    #[tokio::test]
    async fn a_question_about_our_page_ends_if_he_means_the_one_behind_it() {
        for (words, counts) in [("Yeni'den bunu Ali'ye gönder", false), ("Yeni'den Ali'ye selam gönder", true)] {
            let mut within_phone = Within { is_ready: true, seen: Some((Instant::now(), page(guard::OWN))), ..Within::new() };
            within_phone.go_ahead_from_here("com.example.new".into());
            let Pause::Asks(Some(ours)) = within_phone.pause(words, None) else { panic!("our app may be the one he looks at") };
            let guess = Guess { words: words.into(), ..asked_about(*ours) };
            assert!(still_counts(&guess, None, within_phone.ahead.as_deref()));
            within_phone.is_passing = true;
            assert_eq!(goes_on(&guess, within_phone.ahead.as_deref()), counts, "{words}");
        }
    }

    /// Our page tells nobody anything about the app he goes on to speak of, and that one is there in a moment.
    #[tokio::test]
    async fn the_page_of_the_app_is_waited_for_if_only_ours_was_seen() {
        let mut within_phone = Within { is_ready: true, seen: Some((Instant::now(), page(guard::OWN))), ..Within::new() };
        within_phone.go_ahead_from_here("com.example.new".into());
        within_phone.look();
        assert!(within_phone.waits_for_page());
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, going());
        sees(&mut within_phone, "com.example.new").await;
        assert!(matches!(within_phone.pause("Yenide aramaları göster", None), Pause::Asks(Some(page)) if page.bundle_id == "com.example.new"));
    }

    /// In our own app only he presses, so what he names there is thought about, and a button of the app he was in is pressed after ours has left.
    #[tokio::test]
    async fn a_button_is_never_at_hand_on_our_own_page() {
        let mut within_phone = showing("Devam", Duration::ZERO);
        let button = within_phone.seen.take().expect("a page").1;
        within_phone.seen = Some((Instant::now(), Screen { bundle_id: guard::OWN.into(), ..button.clone() }));
        let Pause::Asks(Some(ours)) = within_phone.pause("Devam'a bas", None) else { panic!("whoever thinks is asked") };
        let guess = Guess { words: "Devam'a bas".into(), ..asked_about(*ours) };
        within_phone.bring_back();
        within_phone.seen = Some((Instant::now(), button));
        assert!(!still_counts(&guess, None, None));
        assert_eq!(within_phone.pause("Devam'a bas", guess.without_thought().as_ref()), Pause::AtHand);
    }
}
