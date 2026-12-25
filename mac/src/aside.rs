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
    /// Something else may be in front since.
    is_old: bool,
}

impl Behind {
    /// Nobody knows yet, and the home screen is never wrong.
    pub fn unknown() -> Self {
        Self { app: HOME.to_owned(), is_old: true }
    }

    /// Call when the phone tells `FRONT_CHANGED`, and when it could not tell for a while.
    pub fn forget(&mut self) {
        self.is_old = true;
    }

    /// Finds out what is in front now, if that is not known. An app that is just starting can keep the phone silent for
    /// seconds, so whatever else happens goes first: drop this then, and begin again.
    pub async fn look(&mut self, phone: &mut Phone) {
        if self.is_old && let Ok(app) = phone.front().await {
            return self.saw(app);
        }
        std::future::pending().await
    }

    fn saw(&mut self, app: String) {
        self.is_old = false;
        if app != OWN {
            self.app = app;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_own_app_does_not_hide_the_one_before_it() {
        let mut behind = Behind::unknown();
        behind.saw("com.apple.mobilenotes".into());
        behind.forget();
        behind.saw(OWN.into());
        assert_eq!((behind.app.as_str(), behind.is_old), ("com.apple.mobilenotes", false));
        // what was in front before the phone was away still counts until it says something else
        behind.forget();
        assert_eq!(behind.app, "com.apple.mobilenotes");
        behind.saw(HOME.into());
        assert_eq!(behind.app, HOME);
    }
}
