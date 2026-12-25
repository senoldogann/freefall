//! The app is on the line while nobody can enter the phone, as on mobile data after its way was lost. What needs no screen is done as
//! always, and the phone is looked for all the while.

use std::time::{Duration, Instant};

use tokio::net::TcpStream;
use tokio::sync::watch;
use tracing::{info, warn};

use super::heed::within;
use super::talk::Guess;
use super::work::{Begun, Wish};
use super::{SHORT_PAUSE, ServeError, Service, TICK, next, rest};
use crate::afar::Reach;
use crate::companion::{Companion, FromApp, ToApp, rehearsal_link};
use crate::core::words::fold;
use crate::phone::Phone;
use crate::store;
use crate::way::Way;

/// After this long without a word nobody needs this Mac. An app that is still open calls again.
const SILENCE: Duration = Duration::from_secs(120);

/// Looks for the phone until it can be entered, and counts how often that was in vain.
async fn look_for(way: &mut Way, in_vain: &watch::Sender<usize>) -> Phone {
    loop {
        let start = Instant::now();
        match Phone::connect(way).await {
            Ok(phone) => return phone,
            Err(error) => in_vain.send_modify(|times| {
                // every two seconds the same is no news
                if *times == 0 {
                    info!(%error, "the phone stays out of reach");
                }
                *times += 1;
            }),
        }
        tokio::time::sleep(rest(false, way.is_hopeful(), start.elapsed())).await;
    }
}

impl Service {
    /// Serves the app that called until the phone can be entered, and returns that. `None`: the app hung up, or is not ours.
    pub(super) async fn attend_from_afar(&mut self, line: TcpStream) -> Result<Option<Phone>, ServeError> {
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
        let result = self.listen_from_afar(app, &mut way).await;
        self.way = way;
        self.is_afar = false;
        // whoever was told that there is no screen would go on believing it
        if self.talk.last_used.is_some() {
            self.talk.start_over();
        }
        result
    }

    async fn listen_from_afar(&mut self, app: Companion, way: &mut Way) -> Result<Option<Phone>, ServeError> {
        let mut app = Some(app);
        let (tell, mut in_vain) = watch::channel(0);
        let search = look_for(way, &tell);
        tokio::pin!(search);
        let mut last_heard = Instant::now();
        let mut hearing: Option<(String, Instant)> = None;
        let mut guess: Option<Guess> = None;
        let mut asked: Option<(String, String)> = None;
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            // right after the call the phone may still turn out to be at home, and then the app asks once more over there
            if *in_vain.borrow() > 0
                && let Some((id, text)) = asked.take()
            {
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
                        guess = self.guess_from_afar(words, guess.take()).await;
                    }
                    continue;
                }
                Ok(()) = in_vain.changed(), if asked.is_some() => continue,
                news = within(&mut self.keeper, &mut self.lessons.1, &mut self.brains, &mut self.sign_ins.1) => {
                    self.take_in(news, &mut guess, app.as_ref())?;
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
                    self.catch_up(&mut guess, app.as_ref())?;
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
            match self.heed(message, &mut guess, app.as_ref())? {
                Some(FromApp::Hearing { text }) => {
                    let is_known = self.known(&text, &self.catalog).is_some();
                    hearing = (!is_known).then(|| (text.clone(), Instant::now()));
                    if let Some(app) = app.as_ref().filter(|_| is_known) {
                        app.send(ToApp::Known { text });
                    }
                }
                Some(FromApp::Task { id, text }) => {
                    hearing = None;
                    asked = Some((id, text));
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
        }
        self.tell_all(id, app.as_ref())
    }
}
