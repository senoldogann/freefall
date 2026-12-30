//! The plans of this phone (`freefall::here::plans`) for the app: its page, what iOS has to announce, and the one that he starts. They lie in the folder of the book. While a request
//! is done it holds them as well, because it may plan something, so nobody else writes then.

use std::sync::PoisonError;

use freefall::core::schedule::Edge;
use freefall::here::plans::{Diary, Occurrence, Page, Started};
use freefall::store::StoreError;
use jiff::civil::DateTime;
use serde::Deserialize;
use tracing::warn;

use crate::{PLACE, Slot, book, reason};

pub fn diary() -> Option<Diary> {
    let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    let (folder, seal) = place.as_ref()?;
    told(Diary::load_from(folder, seal))
}

/// Nothing of the reason but a word of a fixed list.
fn told<T>(result: Result<T, StoreError>) -> Option<T> {
    result.inspect_err(|error| warn!(reason = reason(error), "the plans of the phone")).ok()
}

/// What the page shows, after what nobody started was written down.
pub fn page(now: DateTime) -> Option<Page> {
    let slot = book();
    let mut diary = diary()?;
    if !matches!(&*slot, Slot::Held) {
        told(diary.own_up(now))?;
    }
    Some(diary.page(now))
}

/// False while a request is done, or if the disk refuses. One that is not there is gone all the same.
pub fn remove(plan: u32) -> bool {
    let slot = book();
    !matches!(&*slot, Slot::Held) && diary().and_then(|mut diary| told(diary.remove(plan))).is_some()
}

/// He has arrived at a place or left it, as the app has seen it.
#[derive(Deserialize)]
pub struct Arrival {
    place: String,
    edge: Edge,
    at: DateTime,
}

/// False while a request is done, which holds the plans, or if the disk refuses. Then it is said again.
pub fn reached(arrival: &Arrival) -> bool {
    let slot = book();
    !matches!(&*slot, Slot::Held) && diary().and_then(|mut diary| told(diary.reached(&arrival.place, arrival.edge, arrival.at))).is_some()
}

/// A plan that he starts, and all plans, for as long as a request is done.
pub struct Held {
    pub diary: Option<Diary>,
    pub started: Option<(Occurrence, Started)>,
}

impl Held {
    /// Call once the request has the book. `None` if the plan that he wants to start cannot be begun: then nothing may be done.
    pub fn take(plan: Option<Occurrence>, now: DateTime) -> Option<Self> {
        let mut diary = diary();
        let started = match plan {
            None => None,
            Some(occurrence) => Some((occurrence, told(diary.as_mut()?.start(occurrence, now))??)),
        };
        Some(Self { diary, started })
    }

    /// He has seen how it ended.
    pub fn ended(&mut self) {
        if let Some((diary, (occurrence, _))) = self.diary.as_mut().zip(self.started.as_ref()) {
            told(diary.ended(occurrence.plan));
        }
    }
}
