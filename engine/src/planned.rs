//! The plans of this phone (`freefall::here::plans`) for the app: its page, what iOS has to announce, and the one that he starts. They lie in the folder of the book, and several requests may plan
//! at once. So each of these has its turn at the desk, reads them as they are then, and has written them before it is over.

use std::sync::PoisonError;

use freefall::companion::ToApp;
use freefall::core::schedule::{Edge, PlanKey, Said};
use freefall::here::desk::Papers;
use freefall::here::plans::{Diary, Page, Selection, Started};
use freefall::store::{Plans, StoreError};
use jiff::civil::DateTime;
use serde::Deserialize;
use tracing::warn;

use crate::{PLACE, desk, reason};

/// `None` if the book is not open or the disk refuses. Nothing of the reason is told but a word of a fixed list.
fn in_turn<T>(work: impl FnOnce(Diary, &Papers) -> Result<T, StoreError>) -> Option<T> {
    let turn = desk().turn();
    let place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    let (folder, seal) = place.as_ref()?;
    Diary::load_from(folder, seal).and_then(|mut diary| {
        diary.recover(&turn, freefall::clock::now())?;
        work(diary, &turn)
    }).inspect_err(|error| warn!(reason = reason(error), "the plans of the phone")).ok()
}

/// What it would ask for, if it is due. Nothing is begun by it.
pub fn look_up(occurrence: &Selection, now: DateTime) -> Option<Started> {
    in_turn(|diary, _| Ok(diary.look_up(occurrence, now))).flatten()
}

/// What the page shows, after what nobody started was written down.
pub fn page(now: DateTime) -> Option<Page> {
    in_turn(|mut diary, papers| diary.own_up(now).map(|()| diary.page(now, papers)))
}

/// False if the disk refuses. One that is not there is gone all the same.
pub fn remove(plan: u32) -> bool {
    in_turn(|mut diary, _| diary.remove(plan)).is_some()
}

/// The same checked changes as on the line to the Mac. Only the old entry point accepts a number alone.
#[derive(Deserialize)]
pub struct Change {
    #[serde(flatten)]
    key: PlanKey,
    #[serde(flatten)]
    action: Action,
    local_time: DateTime,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Action {
    PausePlan { is_paused: bool },
    Unplan,
}

pub fn change(change: Change) -> bool {
    if !freefall::clock::shows(change.local_time) {
        return false;
    }
    in_turn(|mut diary, _| match change.action {
        Action::PausePlan { is_paused } => diary.plans.pause(&change.key, is_paused, freefall::clock::now()),
        Action::Unplan if diary.plans.all().iter().any(|plan| change.key.matches(plan)) => diary.remove(change.key.id),
        Action::Unplan => Ok(false),
    }).unwrap_or(false)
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
    in_turn(|mut diary, _| diary.reached(&arrival.place, arrival.edge, arrival.at)).is_some()
}

/// All plans for a request, which may plan something, and the one that he starts with it.
pub struct Held {
    pub plans: Option<Plans>,
    pub started: Option<Started>,
}

impl Held {
    /// `None` if the plan that he wants to start cannot be begun: then nothing may be done.
    pub fn take(plan: Option<&Selection>, job: &str, now: DateTime) -> Option<Self> {
        let Some(occurrence) = plan else { return Some(Self { plans: in_turn(|diary, _| Ok(diary.plans.beside_others(desk()))), started: None }) };
        in_turn(|mut diary, _| {
            let started = diary.start_run(occurrence, job, now)?;
            Ok(started.map(|started| Self { plans: Some(diary.plans.beside_others(desk())), started: Some(started) }))
        })
        .flatten()
    }

    /// He has seen how it ended.
    pub fn ended(&self, job: &str, last: &ToApp) {
        if self.started.is_some() {
            let said = (!matches!(last, ToApp::Rests)).then(|| Said::of(last));
            in_turn(|mut diary, _| diary.ended(job, said, freefall::clock::now()));
        }
    }
}
