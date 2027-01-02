//! The app is on the line while nobody can enter the phone from this Mac, as on mobile data.
//!
//! If the tunnel of the app holds a way into the phone (`ios/Route`), everything goes on: this Mac thinks, and the phone reads and presses by
//! itself, one round trip for each step. If not, what needs no screen is done as always, and the phone is looked for all the while.

use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use super::appointment::BEFORE_OWED;
use super::asleep::{go_over, reach};
use super::beside::{self, next_wanted};
use super::heed::within;
use super::talk::{Guess, is_thought_about};
use super::work::Wish;
use super::farewell::Farewell;
use super::{now, BETWEEN_SEARCHES, SENTENCE, ServeError, Service, TICK, Wanted, may_repair, next, pause, repair, rest};
use crate::afar::{GOES_ON_LATER, Reach};
use crate::bridge::{BridgeDevice, BridgeOp, BridgeSender, Pump};
use crate::companion::{Attachment, Companion, FromApp, ToApp};
use crate::core::catalog::Catalog;
use crate::core::schedule;
use crate::core::screen::Screen;
use crate::here::speaking::{AGAIN, is_his};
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
    attachment: Option<Attachment>,
    since: Instant,
}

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

    /// Nobody waits for it, but what was read before is over.
    fn bring_back(&mut self) {
        if let Some((_, reading)) = self.reading.take() {
            reading.abort();
        }
        self.seen = None;
        let device = self.device.clone();
        tokio::spawn(async move { device.bring_back().await });
    }

    /// The page, if it is still what he looks at.
    fn page(&mut self, words: &str) -> Option<Screen> {
        self.seen.take().filter(|(begun, page)| is_his(page, begun.elapsed(), words)).map(|(_, page)| page)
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
                _ = is_outside.changed() => {}
                () = tokio::time::sleep(BETWEEN_SEARCHES), if is_there(open) => {}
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
        let app = match Companion::answer(line, &self.pairing, self.beside.sorts()).await {
            Ok(app) => app,
            Err(missing) => {
                info!(?missing, "app call admission ended");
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
        self.wanted = self.wanted.hung_up();
        // whoever was told that there is no screen would go on believing it
        if self.talk.last_used.is_some() || guess.is_some() {
            self.talk.start_over();
        }
        result
    }

    /// `guess` is what whoever thinks was asked too early and may still be left of it in the end.
    pub(super) async fn listen_from_afar(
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
        let mut asked: Option<Asked> = None;
        let mut listening: Option<Instant> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut was_unknown = self.way.is_unknown();
        loop {
            while let Some(over) = self.beside.ended.pop_front() {
                self.sees_out(over, app.as_ref())?;
            }
            // it was to be begun while this Mac still had the phone. What was put off may be about it, and comes first
            if asked.is_none() && self.put_off.is_empty() {
                self.put_off.extend(self.beside.comes_up().map(FromApp::from));
            }
            if self.wanted == Wanted::No {
                // whoever did not hear it calls again, or is looked for
                if self.take_leave(app.as_mut()).await? != Farewell::Wanted {
                    return Ok(None);
                }
                continue;
            }
            if std::mem::replace(&mut was_unknown, self.way.is_unknown()) != was_unknown {
                self.show_notices(app.as_ref());
            }
            // with the screen in reach of the app nobody waits; otherwise the phone may still turn out to be at home right after the call, and
            // then the app asks once more over there
            // what he looks at is there in a moment, and waiting for it saves a question
            let can_go_on = is_there(open) || within_phone.is_ready;
            let may_begin = if within_phone.is_ready { within_phone.reading.is_none() } else { *is_shut.borrow() };
            if let Some(asked) = asked.take_if(|asked| may_begin || asked.since.elapsed() >= TIME_TO_GET_IN) {
                self.do_from_afar(&asked, guess.take(), can_go_on, &mut within_phone, &mut app).await?;
                last_heard = Instant::now();
            }
            let put_off = self.next_put_off();
            let (is_ready, is_reading) = (within_phone.is_ready, within_phone.reading.is_some());
            // nobody wants anything: at home the Mac does better by itself, and outside only what the phone cannot do alone
            let has_reason = match within_phone.is_outside {
                true => is_there(open) && self.needs_the_phone(),
                false => last_heard.elapsed() >= BEFORE_GOING_IN,
            };
            let is_quiet = asked.is_none() && hearing.is_none() && guess.is_none() && !is_reading;
            let is_idle = has_reason && is_quiet;
            // he presses the button to say "vazgeç", and until he has said something nothing goes on
            let is_heard_out = listening.is_none_or(|since| since.elapsed() > SENTENCE);
            let has_part = is_ready && is_quiet && is_heard_out && self.has_work(true);
            let Within { pump, reading, .. } = &mut within_phone;
            let message = tokio::select! {
                biased;
                message = async { match put_off { Some(message) => Some(message), None => next(app.as_mut()).await } } => message,
                // begun while this Mac had the phone. Whoever needs it no more comes to the end of what he is at
                Some(over) = self.beside.overs.recv() => {
                    self.sees_out(over, app.as_ref())?;
                    continue;
                }
                Some(read) = self.beside.reads.recv() => {
                    self.beside.has_read(read);
                    continue;
                }
                Some(wanted) = next_wanted(&mut self.beside.postponed, &mut self.beside.wants) => {
                    self.beside.hangs_up_on(&wanted.lane);
                    continue;
                }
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
                phone = &mut search, if self.wanted == Wanted::Yes && (!is_ready || is_idle) => return Ok(Some(phone)),
                () = pause(&hearing), if !is_reading => {
                    if let Some((words, _)) = hearing.take() {
                        let page = within_phone.page(&words);
                        // without the page he would be told that there is none
                        if page.is_some() || !within_phone.is_ready {
                            *guess = self.guess_from_afar(words, page, guess.take()).await;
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
                    // the phone did it by itself, or he said no more: such a guess must not hold anything up, nor be taken for the same words later
                    if asked.is_none() && hearing.is_none() && last_heard.elapsed() > SENTENCE {
                        self.forget(guess.take());
                    }
                    self.own_up(app.as_ref())?;
                    if is_quiet && last_heard.elapsed() > BEFORE_OWED && !self.has_work(true) {
                        self.tell_owed(app.as_ref())?;
                        self.look_around();
                    }
                    if is_quiet {
                        self.join_beside(app.as_ref())?;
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
                        while let Some(plan) = schedule::due(self.plans.all(), now()).filter(|_| !self.choices.now().works_alone && !self.runner.is_undisturbed(&self.jobs, now())) {
                            let Some(id) = self.begin_plan(&plan, false, Some(line))? else { continue };
                            self.keep_appointment_from_afar(&plan, &id, reach.again(), &catalog, line).await?;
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
            {
                self.forget(guess.take());
            }
            // nor does anybody else know what he adds to it
            if let FromApp::Say { id, text } = &message
                && let Some(asked) = asked.as_mut().filter(|asked| asked.id == *id && !self.is_begun(id))
            {
                asked.text.push_str(&format!("\n{text}"));
                self.beside.has_heard(id, 1);
                self.forget(guess.take());
                continue;
            }
            match self.listen(message, guess, app.as_ref()).await? {
                Some(FromApp::BridgeResult { id, reply }) => within_phone.pump.answer(id, *reply),
                Some(FromApp::Local { ready, is_outside, apps }) => {
                    info!(ready, is_outside, apps = apps.len(), "the phone reads itself");
                    within_phone.is_outside = is_outside;
                    tell_outside.send_replace(is_outside);
                    // a locked phone says so in this way
                    self.talk.lately.is_locked = !ready;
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
                            if let Some(app) = app.as_ref().filter(|_| self.way.has_young_reader()) {
                                app.send(ToApp::Bridge { id: 0, op: BridgeOp::SpareReader });
                            }
                        }
                    }
                    within_phone.is_ready = ready;
                    // a job that stood still goes on, or the other way round
                    if self.is_afar == ready {
                        self.is_afar = !ready;
                        self.show_job(app.as_ref());
                    }
                    self.say_that_it_waits(app.as_ref());
                    if !apps.is_empty() {
                        self.catalog = Catalog::new(apps.clone());
                        self.apps.replace(apps)?;
                        self.keeper.meet(&self.catalog);
                    }
                }
                Some(FromApp::Listening) => {
                    listening = Some(Instant::now());
                    within_phone.look();
                }
                // our own app is in front, and he was somewhere else
                Some(FromApp::StepAside) if within_phone.is_ready => within_phone.bring_back(),
                // the tunnel of the app has an address of its own in the private network
                Some(FromApp::Place { address, port }) => {
                    if let Some(port) = way::told(store::anywhere(&self.udid)?.as_ref(), address, port) {
                        info!("the phone can be reached from anywhere");
                        store::keep_place(address, port)?;
                    }
                }
                Some(FromApp::Hearing { text, by_phrase, is_called }) => {
                    (self.talk.by_phrase, self.talk.is_called) = (by_phrase, is_called);
                    let is_known = is_called && self.known(&text, &self.catalog, self.talk.just_now()).is_some();
                    hearing = (!is_known).then(|| (text.clone(), Instant::now()));
                    if !is_thought_about(&text, guess.as_ref()) {
                        within_phone.look();
                    }
                    if let Some(app) = app.as_ref().filter(|_| is_known) {
                        app.send(ToApp::Known { text });
                    }
                }
                Some(FromApp::RunPlan { key }) => {
                    if let Some(line) = app.as_mut() {
                        self.forget(guess.take());
                        within_phone.seen = None;
                        let Within { device, pump, .. } = &mut within_phone;
                        let reach = if is_ready { Reach::Bridge(device, pump) } else { Reach::Afar };
                        self.run_plan(&key, reach, &self.catalog.clone(), line).await?;
                    }
                }
                Some(message @ FromApp::Task { .. }) => {
                    let Some(next) = beside::Asked::of(&message) else { continue };
                    // begun like any other once somebody has looked at what he has added
                    if !self.is_begun(&next.id) && self.beside.has_it_read(&next, &self.talk.thinker) {
                        continue;
                    }
                    // it may wait already, and what was read or what he has said since stands only there
                    let next = self.beside.drops(&next.id).unwrap_or(next);
                    // after a break the app asks again for all that it has open, and one of them is done after the other
                    if asked.is_some() && self.beside.tells_them_apart() {
                        self.beside.lines_up(next, false);
                        continue;
                    }
                    let beside::Asked { id, text, is_called, by_phrase, chat, before, attachment, .. } = next;
                    self.select_chat(chat, before, guess);
                    (self.talk.by_phrase, self.talk.is_called) = (by_phrase, is_called);
                    (hearing, listening) = (None, None);
                    asked = Some(Asked { id, text, is_called, attachment, since: Instant::now() });
                }
                _ => {}
            }
        }
    }

    /// He paused, so whoever thinks is asked already.
    async fn guess_from_afar(&mut self, words: String, page: Option<Screen>, last: Option<Guess>) -> Option<Guess> {
        if !self.is_to_be_guessed(&words, last.as_ref()) {
            return last;
        }
        let catalog = self.catalog.clone();
        self.guess_ahead(words, page, last, &catalog).await
    }

    /// `can_go_on`: what has become a job of several parts is gone on with as soon as this is over.
    async fn do_from_afar(&mut self, Asked { id, text, is_called, attachment, .. }: &Asked, guess: Option<Guess>, can_go_on: bool, within_phone: &mut Within, app: &mut Option<Companion>) -> Result<(), ServeError> {
        self.recall(id);
        let is_still_job = if !self.is_begun(id) {
            let catalog = self.catalog.clone();
            let page = within_phone.page(text);
            let wish = Wish { id, is_watched: true, request: text, words: text, is_called: *is_called, page: page.as_ref(), attachment: attachment.as_ref().map(|added| added.text.as_str()), share: None };
            let reach = match within_phone {
                Within { device, pump, is_ready: true, .. } => Reach::Bridge(device, pump),
                _ => Reach::Afar,
            };
            match self.fulfil(wish, guess, reach, &catalog, app.as_mut()).await? {
                Some(result) => {
                    self.remembers(id, result);
                    false
                }
                // it has become a job of several parts, which needs the screen
                None => true,
            }
        } else {
            self.last.as_ref().is_none_or(|last| last.id != *id)
        };
        // a job that stands still says nothing by itself, and the app would wait for it
        if is_still_job && let Some(app) = app.as_ref().filter(|_| !can_go_on) {
            app.send_about(id, ToApp::Failed { text: GOES_ON_LATER.into() });
        }
        self.tell_all(id, app.as_ref())
    }
}
