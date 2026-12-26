//! The app is on the line while nobody can enter the phone, as on mobile data after its way was lost. What needs no screen is done as
//! always, and the phone is looked for all the while.

use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::sync::watch;
use tracing::{info, warn};

use super::asleep::reach;
use super::heed::within;
use super::talk::Guess;
use super::work::{Begun, Wish};
use super::{SHORT_PAUSE, ServeError, Service, TICK, may_repair, next, repair, rest};
use crate::afar::{GOES_ON_LATER, Reach};
use crate::companion::{Companion, FromApp, ToApp, rehearsal_link};
use crate::core::words::fold;
use crate::phone::{Phone, PhoneError};
use crate::store;
use crate::way::{Route, Way};

/// After this long without a word nobody needs this Mac. An app that is still open calls again.
const SILENCE: Duration = Duration::from_secs(120);

/// What he asks right after the call waits no longer than this for the phone to turn out to be in reach.
const TIME_TO_GET_IN: Duration = Duration::from_secs(3);

/// A request that is not begun yet.
struct Asked {
    id: String,
    text: String,
    since: Instant,
}

/// Looks for the phone until it can be entered, over the way that is still `open` if there is one: outside no other is to be had. Tells
/// when it lets nobody in.
async fn look_for(open: Option<&Route>, way: &mut Way, udid: &str, brought_back: &mut Option<Instant>, is_shut: &watch::Sender<bool>) -> Phone {
    let mut is_told = false;
    loop {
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
    /// Serves the app that called until the phone can be entered, and returns that. `None`: the app hung up, or is not ours.
    pub(super) async fn attend_from_afar(&mut self, line: TcpStream, open: Option<&Route>, brought_back: &mut Option<Instant>) -> Result<Option<Phone>, ServeError> {
        let app = match Companion::answer(line, &self.key).await {
            Ok(app) => app,
            Err(missing) => {
                info!(?missing, "whoever called has nothing to say");
                return Ok(None);
            }
        };
        info!("the app is on the line, the phone is out of reach");
        self.is_afar = true;
        self.welcome(&app).await;
        // the search goes on while messages are read, so for this time it has the way for itself
        let mut way = std::mem::replace(&mut self.way, Way::new(&self.udid, store::anywhere(&self.udid)?));
        way.hurry();
        let udid = self.udid.clone();
        let (tell, is_shut) = watch::channel(false);
        let search = look_for(open, &mut way, &udid, brought_back, &tell);
        let mut guess = None;
        let result = self.listen_from_afar(app, search, is_shut, &mut guess).await;
        self.way = way;
        self.is_afar = false;
        // whoever was told that there is no screen would go on believing it
        if self.talk.last_used.is_some() || guess.is_some() {
            self.talk.start_over();
        }
        result
    }

    /// `guess` is what whoever thinks was asked too early and may still be left of it in the end.
    async fn listen_from_afar(&mut self, app: Companion, search: impl Future<Output = Phone>, mut is_shut: watch::Receiver<bool>, guess: &mut Option<Guess>) -> Result<Option<Phone>, ServeError> {
        let mut app = Some(app);
        tokio::pin!(search);
        let mut last_heard = Instant::now();
        let mut hearing: Option<(String, Instant)> = None;
        let mut asked: Option<Asked> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            // right after the call the phone may still turn out to be at home, and then the app asks once more over there
            let is_shut_now = *is_shut.borrow();
            if let Some(Asked { id, text, .. }) = asked.take_if(|asked| is_shut_now || asked.since.elapsed() >= TIME_TO_GET_IN) {
                self.do_from_afar(&id, &text, guess.take(), &mut app).await?;
                last_heard = Instant::now();
            }
            let is_pause = async {
                match &hearing {
                    Some((_, last)) => tokio::time::sleep_until((*last + SHORT_PAUSE).into()).await,
                    None => std::future::pending().await,
                }
            };
            let put_off = self.put_off.pop_front();
            let message = tokio::select! {
                biased;
                message = async { match put_off { Some(message) => Some(message), None => next(&mut app).await } } => message,
                phone = &mut search => return Ok(Some(phone)),
                () = is_pause => {
                    if let Some((words, _)) = hearing.take() {
                        *guess = self.guess_from_afar(words, guess.take()).await;
                    }
                    continue;
                }
                Ok(()) = is_shut.changed(), if asked.is_some() => continue,
                news = within(&mut self.keeper, &mut self.lessons.1, &mut self.brains, &mut self.sign_ins.1) => {
                    self.take_in(news, guess, app.as_ref())?;
                    continue;
                }
                Some(words) = self.rehearsals.recv() => {
                    if let Some(app) = &app {
                        app.send(ToApp::Rehearse { link: rehearsal_link(&self.key, &words) });
                    }
                    continue;
                }
                _ = ticks.tick() => {
                    self.look_at_limit();
                    self.catch_up(guess, app.as_ref())?;
                    if last_heard.elapsed() >= SILENCE {
                        info!("nobody says anything");
                        return Ok(None);
                    }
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
                Some(FromApp::Hearing { text }) => {
                    let is_known = self.known(&text, &self.catalog).is_some();
                    hearing = (!is_known).then(|| (text.clone(), Instant::now()));
                    if let Some(app) = app.as_ref().filter(|_| is_known) {
                        app.send(ToApp::Known { text });
                    }
                }
                Some(FromApp::Task { id, text }) => {
                    hearing = None;
                    asked = Some(Asked { id, text, since: Instant::now() });
                }
                // the rest is about the screen
                _ => {}
            }
        }
    }

    /// He paused, so whoever thinks is asked already.
    async fn guess_from_afar(&mut self, words: String, last: Option<Guess>) -> Option<Guess> {
        if words.split_whitespace().count() < 2 || last.as_ref().is_some_and(|last| fold(&last.words) == fold(&words)) {
            return last;
        }
        let catalog = self.catalog.clone();
        match self.think_ahead(words, None, last, &catalog).await {
            Ok(guess) => Some(guess),
            Err(error) => {
                warn!(%error, "thinking ahead failed");
                self.talk.start_over();
                None
            }
        }
    }

    async fn do_from_afar(&mut self, id: &str, text: &str, guess: Option<Guess>, app: &mut Option<Companion>) -> Result<(), ServeError> {
        self.recall(id);
        if !self.is_begun(id) {
            let catalog = self.catalog.clone();
            let wish = Wish { id, is_watched: true, request: text, words: text, is_new_talk: false, page: None, share: None };
            if let Some(result) = self.fulfil(wish, guess, Reach::Afar, &catalog, app.as_mut()).await? {
                self.last = Some(Begun { id: id.to_owned(), result });
            }
        } else if self.last.as_ref().is_none_or(|last| last.id != id)
            && let Some(app) = app
        {
            // a job that stands still says nothing by itself, and the app would wait for it
            app.send_about(id, ToApp::Failed { text: GOES_ON_LATER.into() });
        }
        self.tell_all(id, app.as_ref())
    }
}
