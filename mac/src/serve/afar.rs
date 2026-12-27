//! The app is on the line while nobody can enter the phone from this Mac, as on mobile data.
//!
//! If the tunnel of the app holds a way into the phone (`ios/Route`), everything goes on: this Mac thinks, and the phone reads and presses by
//! itself, one round trip for each step. If not, what needs no screen is done as always, and the phone is looked for all the while.

use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tracing::{info, warn};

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
use crate::core::catalog::Catalog;
use crate::core::conceal;
use crate::core::guard;
use crate::core::schedule;
use crate::core::screen::Screen;
use crate::phone::{Phone, PhoneError};
use crate::ports::Device;
use crate::remote;
use crate::store;
use crate::way::{Route, Way};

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
    /// The apps that came to the front while he spoke, as soon as the phone says so.
    opened: (mpsc::UnboundedSender<String>, mpsc::UnboundedReceiver<String>),
}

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
fn is_speaking(hearing: Option<&(String, Instant)>, last_word: Option<Instant>) -> bool {
    hearing.is_some() || last_word.is_some_and(|last| last.elapsed() < SENTENCE)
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
async fn go(mut device: BridgeDevice, app: String, tell: mpsc::UnboundedSender<String>) {
    match device.go_to(&app, None).await {
        // nobody hears it any more if the app has hung up meanwhile
        Ok(()) => drop(tell.send(app)),
        Err(error) => warn!(%error, "the app did not open early"),
    }
}

impl Within {
    fn new() -> Self {
        let (sender, pump) = BridgeSender::new();
        Self { device: BridgeDevice::new(sender), pump, is_ready: false, is_outside: false, reading: None, seen: None, opened: mpsc::unbounded_channel() }
    }

    fn look(&mut self) {
        if !self.is_ready || self.reading.is_some() || self.seen.as_ref().is_some_and(|(begun, _)| begun.elapsed() < AGAIN) {
            return;
        }
        let device = self.device.clone();
        self.reading = Some(tokio::spawn(shown(device)));
    }

    /// What is known needs no page of the app, so nobody waits for this one.
    fn go_ahead(&mut self, app: String) {
        self.forget_page();
        tokio::spawn(go(self.device.clone(), app, self.opened.0.clone()));
    }

    /// Whoever has to think wants to see what the app shows.
    fn go_ahead_and_look(&mut self, app: String) {
        self.forget_page();
        let (device, tell) = (self.device.clone(), self.opened.0.clone());
        self.reading = Some(tokio::spawn(async move {
            go(device.clone(), app, tell).await;
            shown(device).await
        }));
    }

    /// Something else is in front soon. The phone does one thing after the other, so it still ends a reading that it has begun.
    fn forget_page(&mut self) {
        if let Some(reading) = self.reading.take() {
            reading.abort();
        }
        self.seen = None;
    }

    /// Nobody waits for it, but what was read before is over.
    fn bring_back(&mut self) {
        self.forget_page();
        let device = self.device.clone();
        tokio::spawn(async move { device.bring_back().await });
    }

    /// The page and when reading it began, if that was lately and it is not our own. One he asks for a code on is read again, because codes were
    /// taken out of it.
    fn page(&mut self, words: &str) -> Option<(Instant, Screen)> {
        let is_his = |(begun, page): &(Instant, Screen)| begun.elapsed() < FRESH && page.bundle_id != guard::OWN && !conceal::asks_for_code(words);
        self.seen.take().filter(is_his)
    }

    /// He paused after these words. A page on which they name something is kept for the press, as old as it is.
    /// What nobody called for does not come here: the app hands it over only when all of it is said (`Assistant.hear`).
    fn pause(&mut self, words: &str, last: Option<&Guess>) -> Pause {
        if !may_be_all(words, last) {
            return Pause::Waits;
        }
        match self.page(words) {
            Some(seen) if abilities::at_hand(words, &seen.1).is_some() => {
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
        let mut way = std::mem::replace(&mut self.way, Way::new(&self.udid, store::anywhere(&self.udid)?));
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
        let mut last_word: Option<Instant> = None;
        let mut asked: Option<Asked> = None;
        let mut opened_early: Option<String> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            // with the screen in reach of the app nobody waits; otherwise the phone may still turn out to be at home right after the call, and
            // then the app asks once more over there
            // what he looks at is there in a moment, and waiting for it saves a question
            let can_go_on = is_there(open) || within_phone.is_ready;
            let may_begin = if within_phone.is_ready { within_phone.reading.is_none() } else { *is_shut.borrow() };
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
            let (is_ready, is_reading) = (within_phone.is_ready, within_phone.reading.is_some());
            // nobody wants anything: at home the Mac does better by itself, and outside only what the phone cannot do alone
            let has_reason = match within_phone.is_outside {
                true => is_there(open) && self.needs_the_phone(),
                false => last_heard.elapsed() >= BEFORE_GOING_IN,
            };
            let is_quiet = asked.is_none() && !is_speaking(hearing.as_ref(), last_word) && guess.is_none() && !is_reading;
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
                Some(app) = opened.recv() => {
                    self.keeper.opened(&app);
                    continue;
                }
                page = read(reading), if is_reading => {
                    within_phone.seen = page;
                    continue;
                }
                phone = &mut search, if !is_ready || is_idle => return Ok(Some(phone)),
                () = is_pause, if !is_reading => {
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
            opened_early = still_opened(opened_early, &message);
            // the sentence is over, whoever does what it says
            if matches!(message, FromApp::Task { .. } | FromApp::Answered) {
                (hearing, last_word) = (None, None);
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
                Some(FromApp::Local { ready, is_outside, apps }) => {
                    info!(ready, is_outside, apps = apps.len(), "the phone reads itself");
                    within_phone.is_outside = is_outside;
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
                Some(FromApp::StepAside) if within_phone.is_ready => within_phone.bring_back(),
                // the tunnel of the app has an address of its own in the private network
                Some(FromApp::Place { address }) => {
                    if store::anywhere(&self.udid)?.is_none_or(|known| known.address != address) && remote::is_private(address) {
                        info!("the phone can be reached from anywhere");
                        store::keep_place(address)?;
                    }
                }
                Some(FromApp::Hearing { text }) => {
                    let known = self.known(&text, &self.catalog);
                    let is_known = known.is_some();
                    last_word = Some(Instant::now());
                    hearing = (!is_known).then(|| (text.clone(), Instant::now()));
                    match early(&text, known.as_ref(), &self.catalog, opened_early.as_deref(), self.runner.is_undisturbed(&self.jobs, now())) {
                        Early::Opens(app) if within_phone.is_ready => {
                            info!("opening early");
                            opened_early = Some(app.clone());
                            if is_known { within_phone.go_ahead(app) } else { within_phone.go_ahead_and_look(app) }
                        }
                        Early::Reads => within_phone.look(),
                        Early::Opens(_) | Early::Nothing => {}
                    }
                    if let Some(app) = app.as_ref().filter(|_| is_known) {
                        app.send(ToApp::Known { text });
                    }
                }
                Some(FromApp::Task { id, text, is_called }) => {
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
            let page = within_phone.page(text);
            let wish = Wish { id, is_watched: true, request: text, words: text, is_called, is_new_talk: false, page: page.as_ref().map(|(_, page)| page), share: None };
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
        let (id, op) = within_phone.pump.next().await;
        within_phone.pump.answer(id, reply);
        op
    }

    fn going() -> BridgeOp {
        BridgeOp::GoTo { bundle_id: "com.example.app".into(), link: None }
    }

    fn page_of(bundle_id: &str) -> BridgeReply {
        BridgeReply::Screen { screen: Screen { bundle_id: bundle_id.into(), ..Screen::default() }, secrets: Vec::new(), is_still: true }
    }

    #[tokio::test]
    async fn an_app_that_opens_early_is_read_for_whoever_thinks() {
        let mut within_phone = showing("Devam", Duration::ZERO);
        within_phone.go_ahead_and_look("com.example.app".into());
        assert!(within_phone.seen.is_none(), "that page is gone");
        assert_eq!(does(&mut within_phone, BridgeReply::Ok).await, going());
        assert_eq!(within_phone.opened.1.recv().await.as_deref(), Some("com.example.app"));
        assert!(matches!(does(&mut within_phone, page_of("com.example.app")).await, BridgeOp::ReadFront { .. }));
        assert_eq!(read(&mut within_phone.reading).await.map(|(_, page)| page.bundle_id).as_deref(), Some("com.example.app"));
    }

    #[tokio::test]
    async fn what_is_known_already_waits_for_no_page() {
        let mut within_phone = Within { is_ready: true, ..Within::new() };
        within_phone.look();
        within_phone.go_ahead("com.example.app".into());
        assert!(within_phone.reading.is_none(), "his request begins at once");
        while does(&mut within_phone, BridgeReply::Ok).await != going() {}
        assert_eq!(within_phone.opened.1.recv().await.as_deref(), Some("com.example.app"));
        assert!(within_phone.opened.1.try_recv().is_err());
    }

    #[tokio::test]
    async fn an_opening_that_the_phone_refuses_is_none() {
        let mut within_phone = Within { is_ready: true, ..Within::new() };
        within_phone.go_ahead_and_look("com.example.app".into());
        assert_eq!(does(&mut within_phone, BridgeReply::Error { text: "the phone is locked".into() }).await, going());
        does(&mut within_phone, page_of("com.example.other")).await;
        assert_eq!(read(&mut within_phone.reading).await.map(|(_, page)| page.bundle_id).as_deref(), Some("com.example.other"), "he still looks at this");
        assert!(within_phone.opened.1.try_recv().is_err());
    }

    #[test]
    fn nothing_else_begins_before_he_has_what_was_understood() {
        let now = Instant::now();
        assert!(is_speaking(None, Some(now)), "understood at once, and not handed over yet");
        assert!(is_speaking(Some(&("Devam'a".into(), now)), Some(now)));
        assert!(!is_speaking(None, now.checked_sub(SENTENCE)), "he never finished it");
        assert!(!is_speaking(None, None), "handed over");
    }

    /// What he names is pressed on the page that was read before he paused, so that page must not look newer than it is.
    #[test]
    fn a_page_keeps_its_age_until_it_is_too_old() {
        let mut within_phone = Within::new();
        let begun = Instant::now();
        let page = |bundle_id: &str| Screen { bundle_id: bundle_id.into(), ..Screen::default() };
        within_phone.seen = Some((begun, page("com.example.app")));
        assert_eq!(within_phone.page("Devam'a bas").map(|(begun, _)| begun), Some(begun));
        assert!(within_phone.page("Devam'a bas").is_none(), "nobody has put it back");
        within_phone.seen = Some((begun.checked_sub(FRESH).expect("this Mac has run for longer"), page("com.example.app")));
        assert!(within_phone.page("Devam'a bas").is_none(), "too old");
        within_phone.seen = Some((begun, page(guard::OWN)));
        assert!(within_phone.page("Devam'a bas").is_none(), "our own");
    }
}
