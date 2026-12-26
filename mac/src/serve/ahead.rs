//! The page the owner looks at, read while he still speaks, so that nobody has to wait for it once he is done.

use std::time::Duration;

use futures_util::FutureExt;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::ax::{AxError, Page, Skeleton};

pub(super) type Reading = JoinHandle<Result<Page, AxError>>;

/// A page that was read no longer ago than this is what he looks at: he speaks about it and touches nothing.
const FRESH: Duration = Duration::from_millis(1500);
/// While he goes on speaking it is read again after this long.
const AGAIN: Duration = Duration::from_millis(900);
/// An app that iOS has put to sleep does not answer, and he does not wait for that: so long after it began, or a moment if that is
/// over already.
const LONGEST: Duration = Duration::from_millis(700);
const MOMENT: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(super) struct Ahead {
    reading: Option<(Instant, Reading)>,
    /// When reading it began, and what stood there.
    seen: Option<(Instant, Page)>,
}

impl Ahead {
    /// Has the page read, unless that was done just now or still goes on. `read` is told how it was built the last time.
    pub(super) fn look(&mut self, read: impl FnOnce(Skeleton) -> Reading) {
        if let Some((begun, reading)) = &mut self.reading
            && let Some(end) = reading.now_or_never()
        {
            self.seen = end.ok().and_then(Result::ok).map(|page| (*begun, page));
            self.reading = None;
        }
        if self.reading.is_none() && self.seen.as_ref().is_none_or(|(begun, _)| begun.elapsed() >= AGAIN) {
            let last = self.seen.as_ref().map(|(_, page)| Skeleton::of(&page.elements)).unwrap_or_default();
            self.reading = Some((Instant::now(), read(last)));
        }
    }

    /// The page, if it was read lately, with all its secrets. Nothing is lost if somebody stops waiting for it.
    pub(super) async fn page(&mut self) -> Option<&Page> {
        if let Some((begun, reading)) = &mut self.reading {
            let (begun, until) = (*begun, (*begun + LONGEST).max(Instant::now() + MOMENT));
            let end = tokio::time::timeout_at(until, reading).await;
            if end.is_err() {
                self.forget();
                return None;
            }
            self.reading = None;
            self.seen = end.ok().and_then(Result::ok).and_then(Result::ok).map(|page| (begun, page));
        }
        self.seen.as_ref().filter(|(begun, _)| begun.elapsed() < FRESH).map(|(_, page)| page)
    }

    /// Lets a reading that goes on come to its end, for whoever is about to open another app: iOS puts the one that leaves to sleep in the
    /// middle of an answer, and everybody behind it waits.
    pub(super) async fn finish(&mut self) {
        self.page().await;
        self.forget();
    }

    /// Something else is in front by now.
    pub(super) fn forget(&mut self) {
        if let Some((_, reading)) = self.reading.take() {
            reading.abort();
        }
        self.seen = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str) -> Page {
        Page { elements: Vec::new(), bundle_id: name.to_owned() }
    }

    fn after(time: u64, name: &'static str) -> impl FnOnce(Skeleton) -> Reading {
        move |_| tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(time)).await;
            Ok(page(name))
        })
    }

    #[tokio::test(start_paused = true)]
    async fn it_is_there_when_he_is_done_and_not_older_than_his_sentence() {
        let mut ahead = Ahead::default();
        assert_eq!(ahead.page().await, None, "nobody has looked");
        ahead.look(after(400, "first"));
        // two words later it is still being read, or was read just now
        ahead.look(after(400, "too early"));
        tokio::time::sleep(Duration::from_millis(500)).await;
        ahead.look(after(400, "too early"));
        assert_eq!(ahead.page().await, Some(&page("first")));
        tokio::time::sleep(Duration::from_millis(600)).await;
        ahead.look(after(300, "second"));
        assert_eq!(ahead.page().await, Some(&page("second")), "waits for one that goes on");
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(ahead.page().await, None, "too old");
    }

    /// Whoever opens another app must not leave this one in the middle of an answer.
    #[tokio::test(start_paused = true)]
    async fn a_reading_ends_before_its_app_is_left() {
        let mut ahead = Ahead::default();
        ahead.look(after(400, "leaving"));
        let start = Instant::now();
        ahead.finish().await;
        assert!((Duration::from_millis(400)..LONGEST).contains(&start.elapsed()));
        assert_eq!(ahead.page().await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn nobody_waits_for_an_app_that_sleeps() {
        let mut ahead = Ahead::default();
        ahead.look(after(60_000, "never"));
        let start = Instant::now();
        assert_eq!(ahead.page().await, None);
        assert!(start.elapsed() <= LONGEST);
        ahead.look(after(100, "another"));
        ahead.forget();
        assert_eq!(ahead.page().await, None);
    }
}
