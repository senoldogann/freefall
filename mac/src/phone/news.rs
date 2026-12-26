//! What the phone tells without being asked.

use std::time::Instant;

use idevice::notification_proxy::NotificationProxyClient;
use idevice::RsdService;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use super::{Phone, PhoneError, from};

/// The notification for every locking and unlocking.
pub const LOCK_CHANGED: &str = "com.apple.springboard.lockstate";

/// The one for every change of what is in front, once that app has arrived, also to and from the home screen and after
/// unlocking, but not for locking.
pub const FRONT_CHANGED: &str = "com.apple.mobile.SubstantialTransition";

/// What the phone tells without being asked, by the names iOS and apps give it.
pub struct News {
    names: mpsc::UnboundedReceiver<(String, Instant)>,
    listening: AbortHandle,
}

impl News {
    pub(super) async fn subscribe(mut service: NotificationProxyClient, names: &[&str]) -> Result<Self, PhoneError> {
        service.observe_notifications(names).await.map_err(from("notifications"))?;
        let (tell, names) = mpsc::unbounded_channel();
        let listening = tokio::spawn(async move {
            while let Ok(name) = service.receive_notification().await {
                if tell.send((name, Instant::now())).is_err() {
                    break;
                }
            }
        });
        Ok(Self { names, listening: listening.abort_handle() })
    }

    /// The names of what was told since the last time, without waiting. `None` once the phone has gone.
    pub fn told(&mut self) -> Option<Vec<String>> {
        let mut told = Vec::new();
        loop {
            match self.names.try_recv() {
                Ok((name, _)) => told.push(name),
                Err(mpsc::error::TryRecvError::Empty) => return Some(told),
                Err(mpsc::error::TryRecvError::Disconnected) => return None,
            }
        }
    }

    /// What was told and when, which may be a while ago. `None` once the phone has gone.
    pub async fn next(&mut self) -> Option<(String, Instant)> {
        self.names.recv().await
    }
}

impl Drop for News {
    fn drop(&mut self) {
        self.listening.abort();
    }
}

impl Phone {
    /// Has the phone tell whenever one of these notifications is posted on it.
    pub async fn tell_about(&mut self, names: &[&str]) -> Result<News, PhoneError> {
        let service = NotificationProxyClient::connect_rsd(&mut self.route.tunnel, &mut self.route.services).await.map_err(from("notifications"))?;
        News::subscribe(service, names).await
    }
}
