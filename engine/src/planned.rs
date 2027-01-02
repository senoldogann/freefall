//! The plans of this phone (`freefall::here::plans`) for the app: its page, what iOS has to announce, and the one that he starts. They lie in the folder of the book, and several requests may plan
//! at once. So each of these has its turn at the desk, reads them as they are then, and has written them before it is over.

use std::sync::PoisonError;

use freefall::core::schedule::Edge;
use freefall::here::plans::{Diary, Occurrence, Page, Started};
use freefall::store::{Plans, StoreError};
use jiff::civil::DateTime;
use serde::Deserialize;
use tracing::warn;

use crate::{PLACE, desk, reason};

/// `None` if the book is not open or the disk refuses. Nothing of the reason is told but a word of a fixed list.
fn in_turn<T>(work: impl FnOnce(Diary) -> Result<T, StoreError>) -> Option<T> {
    let _turn = desk().turn();
    let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    let (folder, seal) = place.as_ref()?;
    Diary::load_from(folder, seal).and_then(work).inspect_err(|error| warn!(reason = reason(error), "the plans of the phone")).ok()
}

/// What it would ask for, if it is due. Nothing is begun by it.
pub fn look_up(occurrence: Occurrence, now: DateTime) -> Option<Started> {
    in_turn(|diary| Ok(diary.look_up(occurrence, now))).flatten()
}

/// What the page shows, after what nobody started was written down.
pub fn page(now: DateTime) -> Option<Page> {
    in_turn(|mut diary| diary.own_up(now).map(|()| diary.page(now)))
}

/// False if the disk refuses. One that is not there is gone all the same.
pub fn remove(plan: u32) -> bool {
    in_turn(|mut diary| diary.remove(plan)).is_some()
}

/// He has arrived at a place or left it, as the app has seen it.
#[derive(Deserialize)]
pub struct Arrival {
    place: String,
    edge: Edge,
    at: DateTime,
}

/// False if the disk refuses. Then it is said again.
pub fn reached(arrival: &Arrival) -> bool {
    in_turn(|mut diary| diary.reached(&arrival.place, arrival.edge, arrival.at)).is_some()
}

/// All plans for a request, which may plan something, and the one that he starts with it.
pub struct Held {
    pub plans: Option<Plans>,
    pub started: Option<(Occurrence, Started)>,
}

impl Held {
    /// `None` if the plan that he wants to start cannot be begun: then nothing may be done.
    pub fn take(plan: Option<Occurrence>, now: DateTime) -> Option<Self> {
        let Some(occurrence) = plan else { return Some(Self { plans: in_turn(|diary| Ok(diary.plans.beside_others(desk()))), started: None }) };
        in_turn(|mut diary| {
            let started = diary.start(occurrence, now)?;
            Ok(started.map(|started| Self { plans: Some(diary.plans.beside_others(desk())), started: Some((occurrence, started)) }))
        })
        .flatten()
    }

    /// He has seen how it ended.
    pub fn ended(&self) {
        if let Some((occurrence, _)) = &self.started {
            in_turn(|mut diary| diary.ended(occurrence.plan));
        }
    }
}
