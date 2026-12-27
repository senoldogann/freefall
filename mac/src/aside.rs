//! Gives the front back to the app that was there before a button of the phone opened ours. Camera Control brings our app
//! to the front although it has nothing to show.

use std::time::{Duration, Instant};

use tracing::{info, warn};

use crate::ax;
use crate::core::guard::OWN;
use crate::core::screen::HOME_SCREEN;
use crate::core::usage;
use crate::phone::{Phone, PhoneError};

/// Whoever speaks waits no longer than this for something he did not ask for.
const PATIENCE: Duration = Duration::from_secs(1);
const BETWEEN_LOOKS: Duration = Duration::from_millis(20);

/// The app behind ours, or the one that would be if ours came to the front now.
pub struct Behind {
    app: String,
    in_front: Vec<String>,
}

impl Behind {
    /// Nobody knows yet, and the home screen is never wrong.
    pub fn unknown() -> Self {
        Self { app: HOME_SCREEN.to_owned(), in_front: Vec::new() }
    }

    /// Call with the apps in front whenever that has changed. None: the home screen.
    pub fn saw(&mut self, apps: &[String]) {
        // ours only hides the one before it, and that is the one that is wanted back
        if !apps.iter().any(|app| app == OWN) {
            let app = usage::came_to_front(&self.in_front, apps).or(apps.first().map(String::as_str));
            self.app = app.unwrap_or(HOME_SCREEN).to_owned();
        }
        self.in_front = apps.to_vec();
    }

    /// The home screen if nobody knows it.
    pub fn app(&self) -> &str {
        &self.app
    }

    /// If this fails our app stays in front, asks again and in the end leaves by itself.
    pub async fn bring_back(&self, phone: &mut Phone) {
        let start = Instant::now();
        match open(phone, &self.app).await {
            Ok(is_there) => info!(ms = start.elapsed().as_millis(), is_there, is_home = self.app == HOME_SCREEN, "made way"),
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
        let mut after = |apps: &[&str]| {
            behind.saw(&apps.iter().map(|app| (*app).to_owned()).collect::<Vec<_>>());
            behind.app.clone()
        };
        assert_eq!(after(&["com.apple.mobilenotes"]), "com.apple.mobilenotes");
        // while one takes the place of another both are there
        assert_eq!(after(&["com.apple.mobilenotes", "com.apple.Maps"]), "com.apple.Maps");
        assert_eq!(after(&[OWN, "com.apple.Maps"]), "com.apple.Maps");
        assert_eq!(after(&[OWN]), "com.apple.Maps");
        assert_eq!(after(&["com.apple.Maps"]), "com.apple.Maps");
        assert_eq!(after(&[]), HOME_SCREEN);
    }
}
