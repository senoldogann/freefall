//! The owner wants the phone to work without this Mac. Before it stays out it hands over what it has learned (`crate::along`). And if he forgets something here after that,
//! the phone lets go of it as well.

use std::time::Duration;

use tokio::time::Instant;
use tracing::{info, warn};

use super::{ServeError, Service};
use crate::along::{Load, Reply};
use crate::companion::{Companion, FromApp, ToApp};
use crate::store::{LetGo, StoreError};

/// He waits for this Mac to be gone, and until then the phone does nothing by itself.
const TIME_TO_HAND_OVER: Duration = Duration::from_secs(20);
/// After so many lines that ended in the middle of it, it may be the taking that ends the app. Without a last word it would never be alone.
const MOST_BREAKS: u32 = 2;

/// How it ended.
#[derive(Debug, PartialEq)]
enum End {
    /// The phone has all of it.
    Whole,
    /// It has nothing of it, or not all.
    LeftBehind,
    /// He wants this Mac again.
    Wanted,
}

impl Service {
    /// The last word to the app before this Mac stays out. Only after it the app is sure that nobody else presses. Returns whether it stays out: he may want it
    /// back meanwhile.
    pub(super) async fn take_leave(&mut self, app: Option<&mut Companion>) -> Result<bool, ServeError> {
        let Some(app) = app else { return Ok(true) };
        // what he has forgotten while something was being done must not go along, nor wait here until he wants this Mac again
        for correction in std::mem::take(&mut self.keeper.postponed) {
            self.correct(&correction, &mut None, Some(app))?;
        }
        // the phone may have answered while something was being done
        for message in std::mem::take(&mut self.put_off) {
            match message {
                FromApp::HasLetGo { what, is_done } => self.has_let_go(what, is_done)?,
                message => self.put_off.push_back(message),
            }
        }
        // an app from before does not know what could be missing
        let is_left_behind = if app.takes_along {
            let put_off = self.put_off.len();
            let end = if self.breaks < MOST_BREAKS { self.hand_over(app).await? } else { End::LeftBehind };
            if end == End::Wanted {
                return Ok(false);
            }
            // nobody is there for what he said while this Mac was leaving
            self.put_off.truncate(put_off);
            end == End::LeftBehind
        } else {
            false
        };
        app.send(ToApp::Leaving { is_left_behind });
        Ok(true)
    }

    /// Whatever goes wrong with it, this Mac leaves; the next time it leaves it tries again.
    async fn hand_over(&mut self, app: &mut Companion) -> Result<End, ServeError> {
        let started = Instant::now();
        let deadline = started + TIME_TO_HAND_OVER;
        let mut load: Option<Load> = None;
        loop {
            // first the phone lets go of what was forgotten, or that would be taken for his wish on one of the sides
            let reply = match &mut load {
                None if self.awaited == LetGo::Nothing => {
                    match self.keeper.pack(&self.habits) {
                        Ok(packed) => load = Some(packed),
                        Err(error) => {
                            warn!(%error, "what was learned is not handed over");
                            return Ok(End::LeftBehind);
                        }
                    }
                    continue;
                }
                None => tokio::time::timeout_at(deadline, app.incoming.recv()).await.map(|message| message.map_or(Reply::Gone, Reply::Other)),
                Some(load) => tokio::time::timeout_at(deadline, load.go_on(app)).await,
            };
            let (pieces, bytes) = load.as_ref().map_or((0, 0), |load| (load.pieces().len(), load.bytes));
            let ms = started.elapsed().as_millis();
            match reply {
                Ok(Reply::Kept { left }) => {
                    self.breaks = 0;
                    if left.is_empty() {
                        self.keeper.copies.joined()?;
                    }
                    info!(habits = self.habits.all().len(), pieces, bytes, ms, ?left, "the phone has what was learned");
                    return Ok(if left.is_empty() { End::Whole } else { End::LeftBehind });
                }
                Ok(Reply::Refused) => warn!(pieces, bytes, ms, "the phone did not take what was learned"),
                Ok(Reply::Gone) => {
                    self.breaks += 1;
                    warn!(pieces, bytes, ms, "the line ended before the phone had what was learned");
                }
                Err(_) => warn!(pieces, bytes, ms, "the phone did not take what was learned in time"),
                Ok(Reply::Other(message)) => {
                    let is_about_memory = matches!(message, FromApp::Memory { .. });
                    if let Some(message) = self.heed(message, &mut None, Some(app))? {
                        // about the screen or a request, for whoever is there then
                        self.put_off.push_back(message);
                    }
                    if !self.choices.now().works_alone {
                        return Ok(End::Wanted);
                    }
                    if is_about_memory {
                        // what he has just forgotten must not go along
                        load = None;
                    }
                    continue;
                }
            }
            return Ok(End::LeftBehind);
        }
    }

    /// Has the phone let go of what was forgotten here, once on each line.
    pub(super) fn have_it_let_go(&mut self, app: &Companion) {
        let owed = self.keeper.copies.owed();
        if app.takes_along && owed > self.awaited {
            app.send(ToApp::LetGo { what: owed });
            self.awaited = owed;
        }
    }

    /// Until it has, it is owed: on the next line, and after this Mac was started anew.
    pub(super) fn has_let_go(&mut self, what: LetGo, is_done: bool) -> Result<(), StoreError> {
        if what == self.awaited {
            self.awaited = LetGo::Nothing;
        }
        info!(?what, is_done, "the phone lets go of what was forgotten here");
        if is_done { self.keeper.copies.let_go(what) } else { Ok(()) }
    }
}
