//! A locked phone that has nothing to do is let go, so that it can sleep, and is taken up again when it rings or when something is
//! due. Each open service knocks at this Mac every second and keeps it awake (2026-12-25: 420 mW with its screen off instead of
//! 235). Only the way to it stays open, because iOS lets nobody in anew while the phone is on mobile data. iOS has no rule that
//! closes it for being idle (research_notes/2026-12-25-tunnel-life.md).

use std::time::{Duration, Instant};

use tracing::info;

use super::heed::within;
use super::{ServeError, Service, TICK, Wanted, now};
use crate::aside::Behind;
use crate::bell::{Bell, Place};
use crate::companion::Companion;
use crate::core::schedule;
use crate::core::settings::Settings;
use crate::phone::{Phone, PhoneError};
use crate::programs;
use crate::store::StoreError;
use crate::way::{Route, Way};

/// A phone that was locked for so long and has nothing to do is let go.
const BEFORE_REST: Duration = Duration::from_secs(60);

/// It is not worth it for less.
const SHORTEST_REST: Duration = Duration::from_secs(120);

/// So much earlier than something is due the phone is taken up again.
const HEAD_START: Duration = Duration::from_secs(8);

/// Everything is opened again within half a second at home. Over a slow network it takes a good deal longer, and a phone that is in
/// a lift says nothing for a while.
const TIME_TO_OPEN: Duration = Duration::from_secs(10);

/// How often it is looked whether the bell still hangs where the phone calls.
const BETWEEN_BELLS: Duration = Duration::from_secs(5);

/// How long after a farewell that nobody heard the phone is looked for again. A ring ends that sooner.
const BETWEEN_FAREWELLS: Duration = Duration::from_secs(300);

/// While something planned is due so soon the phone is not left to itself.
const SOON: Duration = Duration::from_secs(60);

/// The phone, over the way that is open already if there is one. That one is given up only when it has gone: whatever else broke
/// is opened anew over it, but a new way may not be had until the phone is on some Wi-Fi again.
pub(super) async fn reach(open: Option<&Route>, way: &mut Way) -> Result<Phone, PhoneError> {
    // for a test at home of what the phone does by itself (`tools/alone.sh`): as if iOS let nobody in
    if std::env::var_os("FREEFALL_STAY_OUT").is_some() {
        tokio::time::sleep(TIME_TO_OPEN).await;
        return Err(PhoneError::OutOfReach);
    }
    match go_over(open, way).await {
        Some(phone) => Ok(phone),
        None => Phone::connect(way).await,
    }
}

/// The phone over the way that is open already, and no other.
pub(super) async fn go_over(open: Option<&Route>, way: &mut Way) -> Option<Phone> {
    let route = open.filter(|route| !route.is_gone())?;
    match tokio::time::timeout(TIME_TO_OPEN, Phone::over(route.clone(), way)).await {
        Ok(Ok(phone)) => return Some(phone),
        Ok(Err(error)) => info!(%error, "nothing opens over the way that was there"),
        Err(_) => info!("nobody answers over the way that was there"),
    }
    None
}

/// Whether nobody needs the phone for a while: how long it has been locked, and how long it is until something is to be done.
pub(super) fn may_rest(locked: Option<Duration>, until_next: Option<Duration>) -> bool {
    locked.is_some_and(|locked| locked >= BEFORE_REST) && until_next.is_none_or(|left| left >= SHORTEST_REST)
}

impl Service {
    /// Has the phone ring and call where it finds this Mac now, if it is reached from anywhere.
    pub(super) async fn hang_bell(&mut self) {
        let place = match self.way.address() {
            Some(phone) => Place::towards(phone).await,
            None => None,
        };
        if place != self.bell.place() {
            // the old one may hang where the new one is to be
            self.bell = Bell::silent();
            if let Some(place) = place {
                self.bell = Bell::hang(place).await;
            }
        }
    }

    /// How long it is until something planned is due.
    pub(super) fn until_next(&self) -> Option<Duration> {
        let moment = now();
        let next = self.plans.all().iter().filter_map(|plan| plan.next_clock(moment)).min()?;
        Some(next.duration_since(moment).unsigned_abs())
    }

    /// Whether there is something that a Mac in the phone itself does better: what is planned, also on a locked phone, and locking it again.
    pub(super) fn needs_the_phone(&self) -> bool {
        let is_due = schedule::due(self.plans.all(), now()).is_some() || self.until_next().is_some_and(|left| left < SOON);
        is_due || self.opened.is_some()
    }

    /// Whether the phone may be let go now, if nobody needs it. A way that closed during a rest shows that resting costs the way.
    pub(super) fn can_let_go(&self, route: &Route, locked: Option<Duration>) -> bool {
        !self.has_lost_way_at_rest && route.lasts() && may_rest(locked, self.until_next())
    }

    /// Lets the phone sleep, with nothing going over the way to it, until it rings, something is due, or somebody on this Mac wants
    /// it.
    pub(super) async fn rest(&mut self, route: &Route) -> Result<(), ServeError> {
        self.hang_bell().await;
        if let Err(error) = route.fall_silent() {
            info!(%error, "the way cannot fall silent");
        }
        let (start, until_next) = (Instant::now(), self.until_next());
        info!(until_next = ?until_next.map(|left| left.as_secs()), "the phone may rest");
        let mut ticks = tokio::time::interval(TICK);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let why = loop {
            tokio::select! {
                () = self.bell.rings() => {
                    self.rang = Some(Instant::now());
                    break "it rings";
                }
                line = self.bell.call() => {
                    self.called = Some(line);
                    self.rang = Some(Instant::now());
                    break "it calls";
                }
                Some(words) = self.rehearsals.recv() => {
                    self.rehearsed = Some(words);
                    break "somebody wants to try something";
                }
                // only a locked phone is let go, so there is nothing to take up
                Some(call) = self.calls.recv() => {
                    let circumstances = self.circumstances(&call)?;
                    programs::admit(&call, circumstances);
                }
                // what was begun before goes on without the phone
                news = within(&mut self.keeper, &mut self.lessons.1, &mut self.brains, &mut self.sign_ins.1) => self.take_in(news, &mut None, None)?,
                _ = ticks.tick() => {
                    if route.is_gone() {
                        self.has_lost_way_at_rest = true;
                        break "the way has closed";
                    }
                    if until_next.is_some_and(|left| start.elapsed() + HEAD_START >= left) {
                        break "something is due";
                    }
                    self.keeper.tick(&mut self.habits, now())?;
                }
            }
        };
        info!(why, rested = start.elapsed().as_secs(), "the phone is taken up again");
        if let Err(error) = route.wake() {
            info!(%error, "nobody knocks at the way");
        }
        // whatever the owner did meanwhile, nobody saw it
        self.behind = Behind::unknown();
        Ok(())
    }

    /// The owner wants no Mac. The phone is neither looked for nor opened, and nothing planned is begun, until the app calls: it does that only
    /// when he wants one again. A ring alone proves nothing and is not heard.
    pub(super) async fn stay_out(&mut self) -> Result<(), ServeError> {
        info!("the phone works alone, and this Mac stays out of it");
        // whatever the owner does meanwhile, nobody sees it
        self.behind = Behind::unknown();
        let (mut looks, again) = (tokio::time::interval(BETWEEN_BELLS), tokio::time::Instant::now() + BETWEEN_FAREWELLS);
        loop {
            tokio::select! {
                line = self.bell.call() => {
                    (self.called, self.rang) = (Some(line), Some(Instant::now()));
                    break;
                }
                // the private network may come after this program, or go and come back
                _ = looks.tick() => self.hang_bell().await,
                Some(words) = self.rehearsals.recv() => {
                    self.rehearsed = Some(words);
                    // the app is opened for it, and tells again what holds
                    (self.wanted, self.rang) = (Wanted::Yes, Some(Instant::now()));
                    break;
                }
                // the line ended before the phone had heard that this Mac is out of it, and at home it may not be able to call. So this Mac looks for it, and only says that
                () = async { tokio::select! { () = self.bell.rings() => {}, () = tokio::time::sleep_until(again) => {} } }, if self.keeper.copies.owes_farewell() => {
                    (self.wanted, self.rang) = (Wanted::Unsaid, Some(Instant::now()));
                    return Ok(());
                }
                news = within(&mut self.keeper, &mut self.lessons.1, &mut self.brains, &mut self.sign_ins.1) => self.take_in(news, &mut None, None)?,
            }
        }
        info!("this Mac is wanted again");
        Ok(())
    }

    /// Whether the phone worked alone when its app was last heard, and the app does not say now that a Mac is wanted again. Until it does nothing is begun, and
    /// nobody stays in the phone for long.
    pub(super) fn is_unwanted(&self, app: Option<&Companion>) -> bool {
        self.choices.now().works_alone && app.is_none() && self.rang.is_none_or(|at| at.elapsed() >= super::TIME_TO_FIND)
    }

    /// Keeps what the owner has chosen in the app.
    pub(super) fn change(&mut self, settings: Settings) -> Result<(), StoreError> {
        self.wanted = Wanted::by(&settings);
        self.keeper.copies.heard(&settings)?;
        if !settings.works_alone {
            self.breaks = 0;
        }
        self.choices.change(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_rests_when_it_is_locked_and_nothing_is_to_be_done_soon() {
        let minutes = |count: u64| Some(Duration::from_secs(count * 60));
        assert!(may_rest(minutes(1), None) && may_rest(minutes(1), minutes(2)));
        // in use, just locked, or not worth it before an alarm in a minute
        assert!(!may_rest(None, None) && !may_rest(Some(Duration::from_secs(59)), None) && !may_rest(minutes(30), minutes(1)));
    }
}
