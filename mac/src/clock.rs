//! What the clock of the owner shows. A Mac finds out itself in which time zone it is. Inside an app of the iPhone nothing here can: `/etc/localtime`, where jiff
//! looks, tells it nothing there, and it goes on with UTC without a word (2026-12-29). So the app tells what its clock shows, with every request.

use std::sync::{Mutex, PoisonError};

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, Zoned};

/// How far his clock is ahead of UTC, once somebody has told.
static AHEAD: Mutex<Option<SignedDuration>> = Mutex::new(None);

/// Every time zone is a multiple of this away from UTC.
const STEP: i64 = 15 * 60;
/// From Baker Island to Kiritimati.
const FARTHEST: i64 = 14 * 60 * 60;
/// Two that look at the same clock, one after the other.
const APART: i64 = 90;

fn utc() -> DateTime {
    Timestamp::now().to_zoned(TimeZone::UTC).datetime()
}

pub fn now() -> DateTime {
    match *AHEAD.lock().unwrap_or_else(PoisonError::into_inner) {
        Some(ahead) => utc().saturating_add(ahead),
        None => Zoned::now().datetime(),
    }
}

/// How far his clock is ahead of UTC.
pub fn ahead_of_utc() -> SignedDuration {
    AHEAD.lock().unwrap_or_else(PoisonError::into_inner).unwrap_or_else(|| Zoned::now().offset().into())
}

/// How far a clock that shows `told` is ahead of one that shows `utc`. `None` if no time zone explains it.
fn ahead(told: DateTime, utc: DateTime) -> Option<SignedDuration> {
    let seconds = utc.duration_until(told).as_secs();
    let steps = (seconds + STEP / 2).div_euclid(STEP) * STEP;
    (steps.abs() <= FARTHEST && (seconds - steps).abs() < APART).then(|| SignedDuration::from_secs(steps))
}

/// Takes over what his clock shows in this moment. False if that cannot be: then every alarm would be wrong.
pub fn shows(told: DateTime) -> bool {
    let ahead = ahead(told, utc());
    if ahead.is_some() {
        *AHEAD.lock().unwrap_or_else(PoisonError::into_inner) = ahead;
    }
    ahead.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_zone_is_known_by_what_the_clock_shows() {
        let utc = jiff::civil::date(2026, 12, 29).at(0, 22, 35, 0);
        let hours = |told: DateTime| ahead(told, utc).map(|ahead| ahead.as_secs() as f64 / 3600.0);
        for (day, hour, minute, second, ahead) in [(29, 2, 22, 36, 2.0), (29, 0, 22, 30, 0.0), (28, 16, 22, 35, -8.0), (29, 5, 52, 35, 5.5), (29, 6, 7, 40, 5.75), (29, 14, 22, 35, 14.0)] {
            assert_eq!(hours(jiff::civil::date(2026, 12, day).at(hour, minute, second, 0)), Some(ahead), "{day} {hour}:{minute}");
        }
        // a clock that goes wrong, and one of another day
        assert_eq!(hours(jiff::civil::date(2026, 12, 29).at(2, 27, 35, 0)), None);
        assert_eq!(hours(jiff::civil::date(2026, 12, 30).at(0, 22, 35, 0)), None);
    }
}
