//! iOS's screen reader, which is what sees and presses here: opening it, keeping it from building trees for nobody, and ending it
//! when it is stuck.

use std::sync::Arc;
use std::time::{Duration, Instant};

use idevice::core_device::AppServiceClient;
use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use tokio::task::AbortHandle;
use tracing::{info, warn};

use super::{APPS_SERVICE, MarkService, Phone, PhoneError, Stream, from, mark_service};
use crate::ax::AxError;
use crate::ax::session::{self, Companion, SERVICE, Session, Unanswered, Waiting};
use crate::front;
use crate::way::Way;

const LAST_TREES: Duration = Duration::from_secs(3);

/// iOS's screen reading service can get stuck for good. It exists only for clients like this one, and iOS starts a new
/// one as soon as somebody asks for it, so a stuck one is ended.
const READER: &str = "/AccessibilityAudit.framework/Support/axauditd";

const KILL: u32 = 9;

/// A question may wait this long, and four times as long as an answer usually takes, before somebody looks whether the app it
/// is about is still in front.
const DOUBT: Duration = Duration::from_millis(400);

/// Which app is in front iOS knows at once or never. Ten times as long as usual on top of that, for a slow network.
const LONGEST_ANSWER: Duration = Duration::from_secs(2);

/// An app in front may be busy with a page. Answers that came at all came within three seconds, nearly all of them within 0.3.
const LONGEST_ANSWER_OF_AN_APP: Duration = Duration::from_secs(4);

/// iOS starts the next screen reader only so long after it started the last one, however early that one was ended.
const BETWEEN_STARTS: Duration = Duration::from_secs(10);

/// iOS puts an app to sleep in the middle of an answer as soon as another one has taken its place, for example because the
/// owner speaks up while something is being done. That answer never comes, and until then the screen reader answers nobody:
/// 17 s went by like that (2026-12-25). A new reader takes 0.2 s.
pub(super) struct Guard(AbortHandle);

/// What is to be done about the question that waits the longest.
#[derive(Debug, PartialEq)]
enum Doubt {
    None,
    /// If this app is not in front any more, nobody will answer.
    Look(i64),
    End,
}

/// `reader` is how long the screen reader has been there. Whoever ends a young one has to wait for the next all the same, and
/// meanwhile the answer may still come.
fn doubt(waited: Duration, about: Option<i64>, usual: Duration, reader: Duration) -> Doubt {
    if waited < DOUBT + usual * 4 || reader < BETWEEN_STARTS {
        return Doubt::None;
    }
    let longest = usual * 10 + if about.is_some() { LONGEST_ANSWER_OF_AN_APP } else { LONGEST_ANSWER };
    if waited > longest { Doubt::End } else { about.map_or(Doubt::None, Doubt::Look) }
}

impl Guard {
    pub(super) fn over(eyes: &Session, tunnel: AdapterHandle, services: RsdHandshake) -> Self {
        Self(tokio::spawn(watch_over(eyes.waiting(), tunnel, services)).abort_handle())
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn watch_over(waiting: Waiting, mut tunnel: AdapterHandle, services: RsdHandshake) {
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let Some(question) = waiting.oldest() else { continue };
        let Unanswered { since, pid } = question;
        let is_lost = match doubt(since.elapsed(), pid, waiting.usual(), waiting.greeted().elapsed()) {
            Doubt::None => false,
            Doubt::End => true,
            // iOS refuses to say what runs now and then, and must not hold this up
            Doubt::Look(pid) => match tokio::time::timeout(Duration::from_secs(1), front::running(tunnel.clone(), &services)).await {
                Ok(Some(running)) => !running.iter().any(|process| process.pid == pid && process.is_in_front),
                _ => false,
            },
        };
        if !is_lost || waiting.oldest() != Some(question) {
            continue;
        }
        let ended = end_reader(&mut tunnel, &services).await;
        info!(ms = since.elapsed().as_secs_f64() * 1000.0, has_worked = ended.is_ok(), about = ?pid, "nobody answered any more, so the screen reader was ended");
        return;
    }
}

pub(super) async fn end_reader(tunnel: &mut AdapterHandle, services: &RsdHandshake) -> Result<(), PhoneError> {
    let port = services.services.get(APPS_SERVICE).ok_or(PhoneError::Missing(APPS_SERVICE))?.port;
    let stream = tunnel.connect(port).await.map_err(|error| from("app service")(error.into()))?;
    let mut service = AppServiceClient::new(Box::new(stream) as Stream).await.map_err(from("app service"))?;
    let running = service.list_processes().await.map_err(from("app service"))?;
    for process in running.iter().filter(|process| process.executable_url.as_ref().is_some_and(|path| path.relative.ends_with(READER))) {
        service.send_signal(process.pid, KILL).await.map_err(from("app service"))?;
    }
    Ok(())
}

pub(super) async fn open_eyes(tunnel: &mut AdapterHandle, services: &RsdHandshake, mark: MarkService<'_>) -> Result<(Session, Companion), PhoneError> {
    mark_service(mark, services, SERVICE);
    // it also keeps silent while the app in front is busy, as one that is just starting; ending it then only makes things
    // worse (github.com/Derrors/iphone-control/issues/416)
    let first = greet_eyes(tunnel, services).await;
    let second = if let Err(PhoneError::Ax(AxError::Stuck)) = first { greet_eyes(tunnel, services).await } else { first };
    match second {
        Err(PhoneError::Ax(AxError::Stuck)) => {
            mark_service(mark, services, APPS_SERVICE);
            end_reader(tunnel, services).await?;
            mark_service(mark, services, SERVICE);
            tokio::time::sleep(Duration::from_millis(600)).await;
            greet_eyes(tunnel, services).await
        }
        other => other,
    }
}

async fn greet_eyes(tunnel: &mut AdapterHandle, services: &RsdHandshake) -> Result<(Session, Companion), PhoneError> {
    let port = services.services.get(SERVICE).ok_or(PhoneError::Missing(SERVICE))?.port;
    let greet = async || {
        let stream = tunnel.clone().connect(port).await.map_err(|error| from(SERVICE)(error.into()))?;
        Ok::<Session, PhoneError>(Session::open(stream).await?)
    };
    session::pair(greet).await
}

impl Phone {
    /// After something else read the screen, which ends our reading.
    pub async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        self.reopen_eyes_tracked(&mut |_, _| {}).await?;
        self.has_new_reader = true;
        Ok(())
    }

    /// For whoever has not begun yet: `take_new_reader` tells only of those that were replaced in the middle of something.
    pub(crate) async fn reopen_eyes_tracked(&mut self, mark: MarkService<'_>) -> Result<(), PhoneError> {
        let (eyes, companion) = open_eyes(&mut self.route.tunnel, &self.route.services, mark).await?;
        (self.eyes, self.companion) = (Arc::new(eyes), companion);
        self.calm = None;
        self.guard = Guard::over(&self.eyes, self.route.tunnel.clone(), self.route.services.clone());
        info!("the screen reader is a new one");
        Ok(())
    }

    /// Whether the screen reader was replaced in the middle of something since this was asked last.
    pub fn take_new_reader(&mut self) -> bool {
        std::mem::take(&mut self.has_new_reader)
    }

    /// Returns when one of the two sessions has left, once for every pair, and the eyes may be others then. Until that has
    /// happened, some four seconds after connecting, iOS still builds trees, and a question may get stuck behind one.
    pub async fn settle(&mut self) {
        if let Some(successor) = self.companion.successor().await {
            self.eyes = Arc::new(successor);
            self.guard = Guard::over(&self.eyes, self.route.tunnel.clone(), self.route.services.clone());
        }
    }

    /// Call now and then while nobody waits for anything, because the eyes may be exchanged for others. If iOS builds trees of
    /// the screen all the same, a new pair of sessions ends that.
    pub async fn quieten(&mut self, way: &mut Way) -> Result<(), PhoneError> {
        if self.companion.is_here() || self.companion.is_refused() {
            return Ok(());
        }
        let trees = self.eyes.trees();
        let (since, expected) = *self.calm.get_or_insert((Instant::now(), trees));
        // what was being built when the companion left still comes
        if since.elapsed() < LAST_TREES {
            self.calm = Some((since, trees));
            return Ok(());
        }
        if trees == expected || !way.may_quieten() {
            return Ok(());
        }
        warn!("iOS builds trees of the screen that nobody asked for");
        end_reader(&mut self.route.tunnel, &self.route.services).await?;
        self.reopen_eyes().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_waits_for_ever_and_no_young_reader_is_ended() {
        let after = |waited: u64, about: Option<i64>, usual: u64, reader: u64| doubt(Duration::from_millis(waited), about, Duration::from_millis(usual), Duration::from_secs(reader));
        // an app that has gone to sleep will not answer; one in front gets its time
        assert_eq!((after(300, Some(7), 0, 60), after(600, Some(7), 0, 60), after(4_100, Some(7), 0, 60)), (Doubt::None, Doubt::Look(7), Doubt::End));
        assert_eq!((after(1_900, None, 0, 60), after(2_100, None, 0, 60)), (Doubt::None, Doubt::End));
        // over a slow network everything takes longer
        assert_eq!((after(1_900, Some(7), 400, 60), after(5_900, None, 400, 60), after(6_100, None, 400, 60)), (Doubt::None, Doubt::None, Doubt::End));
        // the next reader comes ten seconds after this one began, however early it is ended
        assert_eq!((after(8_000, None, 0, 9), after(8_000, None, 0, 10)), (Doubt::None, Doubt::End));
    }
}
