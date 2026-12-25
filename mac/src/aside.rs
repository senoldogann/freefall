//! Gives the front back to the app that was there before a button of the phone opened ours. Camera Control brings our app
//! to the front although it has nothing to show.

use std::time::{Duration, Instant};

use tracing::{info, warn};

use crate::ax;
use crate::core::front::HOME;
use crate::core::guard::OWN;
use crate::phone::{Phone, PhoneError};

/// Whoever speaks waits no longer than this for something he did not ask for.
const PATIENCE: Duration = Duration::from_secs(1);
const BETWEEN_LOOKS: Duration = Duration::from_millis(20);

/// The app behind ours, or the one that would be if ours came to the front now.
pub struct Behind {
    app: String,
    /// Something else is in front since, and the phone has not said what.
    is_old: bool,
}

impl Behind {
    /// Nobody knows yet, and the home screen is never wrong.
    pub fn unknown() -> Self {
        Self { app: HOME.to_owned(), is_old: true }
    }

    /// Call when the phone tells `FRONT_CHANGED`.
    pub fn forget(&mut self) {
        self.is_old = true;
    }

    /// Call now and then. A phone on which an app is just starting may keep silent, and is asked again the next time.
    pub async fn look(&mut self, phone: &mut Phone) {
        if self.is_old && let Ok(Ok(app)) = tokio::time::timeout(PATIENCE, phone.front()).await {
            self.is_old = false;
            if app != OWN {
                self.app = app;
            }
        }
    }

    /// If this fails our app stays in front, asks again and in the end leaves by itself.
    pub async fn bring_back(&self, phone: &mut Phone) {
        let start = Instant::now();
        match open(phone, &self.app).await {
            Ok(is_there) => info!(ms = start.elapsed().as_millis(), is_there, is_home = self.app == HOME, "made way"),
            Err(error) => warn!(%error, "the app from before did not come back"),
        }
    }
}

/// Returns whether it was there in time. Waiting for it matters: whoever reads the screen next means that app, not ours.
async fn open(phone: &mut Phone, app: &str) -> Result<bool, PhoneError> {
    let process = phone.open(app, None).await?;
    let is_there = async {
        while !ax::front_app(phone.eyes()).await.is_ok_and(|front| front.pid == process) {
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
    };
    Ok(tokio::time::timeout(PATIENCE, is_there).await.is_ok())
}
