//! The owner wants the phone to work without this Mac. Before it stays out it hands over what it has learned (`crate::along`).

use std::time::Duration;

use tokio::time::Instant;
use tracing::{info, warn};

use super::{ServeError, Service};
use crate::along::{Load, Package, Reply};
use crate::companion::{Companion, FromApp, ToApp};
use crate::store::{self, StoreError};

/// He waits for this Mac to be gone, and until then the phone does nothing by itself.
const TIME_TO_HAND_OVER: Duration = Duration::from_secs(20);
/// After so many lines that ended in the middle of it, it may be the taking that ends the app. Without a last word it would never be alone.
const MOST_BREAKS: u32 = 2;

impl Service {
    /// The last word to the app before this Mac stays out. Only after it the app is sure that nobody else presses. Returns whether it stays out: he may want it
    /// back meanwhile.
    pub(super) async fn take_leave(&mut self, app: Option<&mut Companion>) -> Result<bool, ServeError> {
        let Some(app) = app else { return Ok(true) };
        // what he has forgotten while something was being done must not go along, nor wait here until he wants this Mac again
        for correction in std::mem::take(&mut self.keeper.postponed) {
            self.correct(&correction, &mut None, Some(app))?;
        }
        if app.takes_along && self.breaks < MOST_BREAKS && !self.hand_over(app).await? {
            return Ok(false);
        }
        app.send(ToApp::Leaving);
        Ok(true)
    }

    /// Whatever goes wrong with it, this Mac leaves; the next time it leaves it tries again. Returns whether it is still to leave.
    async fn hand_over(&mut self, app: &mut Companion) -> Result<bool, ServeError> {
        let started = Instant::now();
        let put_off = self.put_off.len();
        let Some(mut load) = self.load() else { return Ok(true) };
        loop {
            let reply = tokio::time::timeout_at(started + TIME_TO_HAND_OVER, load.go_on(app)).await;
            let (pieces, bytes, ms) = (load.pieces().len(), load.bytes, started.elapsed().as_millis());
            match reply {
                Ok(Reply::Kept { left }) => {
                    self.breaks = 0;
                    let (facts, maps) = self.keeper.everything();
                    info!(habits = self.habits.all().len(), facts = facts.facts.len(), maps = maps.maps.len(), pieces, bytes, ms, ?left, "the phone has what was learned");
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
                        return Ok(false);
                    }
                    if is_about_memory {
                        // what he has just forgotten must not go along
                        let Some(anew) = self.load() else { return Ok(true) };
                        load = anew;
                    }
                    continue;
                }
            }
            // nobody is there for what he said while this Mac was leaving
            self.put_off.truncate(put_off);
            return Ok(true);
        }
    }

    fn load(&self) -> Option<Load> {
        self.pack().inspect_err(|error| warn!(%error, "what was learned is not handed over")).ok()
    }

    fn pack(&self) -> Result<Load, LoadError> {
        let origin = store::origin(&store::folder(), &self.seal)?;
        let (facts, maps) = self.keeper.everything();
        let package = Package::new(origin, self.habits.all(), facts, maps).map_err(|_| LoadError::Form)?;
        Load::new(&package).map_err(|_| LoadError::Form)
    }
}

#[derive(Debug, thiserror::Error)]
enum LoadError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("it cannot be written as JSON")]
    Form,
}
