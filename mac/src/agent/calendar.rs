//! Choosing a day or a time where a page of the web leaves that to iOS, which opens a calendar or wheels for it. They are the same on every page, so one line does what took three thoughts for a
//! day and a time. All of it was tried on Safari in an iPhone simulator with iOS 27.2 on 2026-12-31 (`tests/real_ios.rs`).

use jiff::civil::{Date, Time};
use tokio::time::Instant;

use super::press::came;
use super::{Agent, PATIENCE, QUIET, Refusal, Stop, Trace, doubt, refuse};
use crate::ax::{Act, ObjectRef};
use crate::core::atlas::Step;
use crate::core::calendar::{self, Calendar, shown};
use crate::core::screen::{self, Item, Role, Screen};
use crate::ports::{Device, Mind};

/// Further away than so many months the wheels are quicker than a step for each of them.
const MOST_MONTHS: i32 = 24;
/// While a calendar slides in or out, iOS says yes to a press and does nothing.
const MOST_PRESSES: usize = 3;
/// And what was lost of many steps in a row is made up for.
const MOST_ROUNDS: usize = 3;

/// What has come of a press on a field for a day or a time.
#[derive(Clone, Copy)]
enum Opened {
    /// A calendar or wheels of iOS.
    Calendar,
    /// iOS puts today into an empty field, and a page may write the field anew for that. The calendar closes with the field that it was for, and the next time it stays.
    Nothing,
    Other,
}

fn opened(before: &Screen, now: &Screen, field: &Item) -> Option<Opened> {
    let came = came(before, now);
    let is_written_anew = || now.items.iter().all(|item| item.object != field.object) && screen::relocate(field, now).is_some();
    // what closes a calendar may be there before its days are, and that looked like a menu without the day (a simulator, 2026-12-31)
    let has_moments = || came.iter().any(|item| item.role == Role::Button && item.label.contains(|letter: char| letter.is_ascii_digit()));
    match () {
        () if Calendar::read(&came).is_some() || !calendar::wheels(&came).is_empty() => Some(Opened::Calendar),
        () if is_written_anew() => Some(Opened::Nothing),
        // a list of the page itself, or a menu of iOS with days or times in it
        () if came.iter().any(|item| item.is_web && !was_covered(item, before)) || is_menu(&came, now) && has_moments() => Some(Opened::Other),
        () => None,
    }
}

/// Whether this may have been there all the time under the keyboard, which leaves as soon as another field is pressed. It was taken for a list of the page, and the day after a name was never
/// chosen (an application in a simulator, 2027-01-01).
fn was_covered(item: &Item, before: &Screen) -> bool {
    let lowest = before.items.iter().filter(|item| item.is_web).map(|item| item.frame.y).fold(f64::NEG_INFINITY, f64::max);
    before.return_key.is_some() && item.frame.y > lowest
}

/// Whether something of iOS has opened that has a choice in it.
fn is_menu(came: &[Item], now: &Screen) -> bool {
    calendar::way_out(came, now.frame).is_some() && came.len() > 1
}

/// What closes the calendar or the wheels that have opened since `before`. `None` if they are closed.
fn way_out(before: &Screen, now: &Screen) -> Option<Item> {
    calendar::way_out(&came(before, now), now.frame).cloned()
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Chooses a day or a time for a field of a page: opens what iOS has for it, chooses, closes it and looks whether the field says so. False if something else has opened, and is open now.
    pub(super) async fn choose_moment(&mut self, field: &Item, wanted: &str) -> Result<bool, Stop> {
        let says = |text: &str| (calendar::day(text), calendar::time(text));
        let before = self.now.clone();
        let mut field = field.clone();
        for _ in 0..MOST_ROUNDS {
            let has_opened = match self.press(&field).await {
                Ok(()) => self.until(|now| opened(&before, now, &field)).await?.or_else(|| {
                    let came = came(&before, &self.now);
                    (is_menu(&came, &self.now) || came.iter().any(|item| item.is_web)).then_some(Opened::Other)
                }),
                // while the calendar of the field before slides away iOS says yes to a press, too, and nothing opens
                Err(Stop::Refused(Refusal { trace: Trace::Unknown | Trace::Gone(_), .. })) => {
                    self.unmoved = None;
                    None
                }
                Err(stop) => return Err(stop),
            };
            let has_picked = match (has_opened, says(wanted)) {
                (Some(Opened::Other), _) => return Ok(false),
                (Some(Opened::Calendar), (Some(day), _)) => self.pick_day(&before, day).await?,
                (Some(Opened::Calendar), (None, Some(time))) => self.pick_time(&before, time).await?,
                _ => false,
            };
            if matches!(has_opened, Some(Opened::Calendar)) && !has_picked {
                return Ok(false);
            }
            field = self.close(&before, &field).await?;
            // there are languages whose days nobody here can read
            let is_unreadable = says(&field.value) == (None, None) && field.value.contains(|letter: char| letter.is_ascii_digit());
            if says(&field.value) == says(wanted) || has_picked && is_unreadable {
                return Ok(true);
            }
        }
        doubt(format!("it stopped at {}", shown(&field)))
    }

    /// Closes what is open, if the page has not done so by writing its field anew, and returns the field once it can be seen again. The bars of Safari come back last: until then a press does
    /// nothing, and to whoever pressed the next field they were what had opened for it.
    async fn close(&mut self, before: &Screen, field: &Item) -> Result<Item, Stop> {
        let is_whole = |now: &Screen| way_out(before, now).is_none() && now.items.iter().any(|item| !item.is_web);
        for _ in 0..MOST_PRESSES {
            if way_out(before, &self.now).is_some() {
                self.press_until(|now| way_out(before, now), |now| way_out(before, now).is_none().then_some(())).await?;
            }
            if let Some(field) = self.until(|now| screen::relocate(field, now).filter(|_| is_whole(now)).cloned()).await? {
                return Ok(field);
            }
        }
        refuse("a calendar is open and did not go on; choose on it by pressing")
    }

    async fn pick_day(&mut self, before: &Screen, day: Date) -> Result<bool, Stop> {
        let months = |date: Date| i32::from(date.year()) * 12 + i32::from(date.month());
        let shown = |now: &Screen| Calendar::read(&came(before, now)).map(|calendar| (months(day) - months(calendar.month), calendar.head.object));
        let Some((far, _)) = shown(&self.now) else { return Ok(false) };
        if far.abs() > MOST_MONTHS {
            self.go_to_month(before, day).await?;
        }
        // of many steps in a row some get lost while the months slide by
        for _ in 0..MOST_ROUNDS {
            let Some((far, head)) = shown(&self.now).filter(|(far, _)| *far != 0) else { break };
            self.step(head, far).await?;
            self.until(|now| shown(now).filter(|(far, _)| *far == 0)).await?;
        }
        let cell = |now: &Screen| {
            let opened = came(before, now);
            let calendar = Calendar::read(&opened).filter(|calendar| calendar.month == day.first_of_month())?;
            calendar.days.get(usize::from(day.day().unsigned_abs()) - 1).map(|cell| (*cell).clone())
        };
        if !self.until(cell).await?.is_some_and(|cell| cell.is_selected) {
            self.press_until(cell, |now| (cell(now).is_some_and(|cell| cell.is_selected) || way_out(before, now).is_none()).then_some(())).await?;
        }
        Ok(true)
    }

    /// With the wheels for month and year, which lie behind the name of the month.
    async fn go_to_month(&mut self, before: &Screen, day: Date) -> Result<(), Stop> {
        let head = |now: &Screen| Calendar::read(&came(before, now)).map(|calendar| calendar.head.clone());
        let wheels = |now: &Screen| {
            let opened = came(before, now);
            let (month, year): (Vec<&Item>, Vec<&Item>) = calendar::wheels(&opened).into_iter().partition(|item| calendar::month(shown(item)).is_some());
            Some((year.first()?.object, month.first()?.object))
        };
        let (year, month) = self.press_until(head, wheels).await?;
        self.turn_to(year, i32::from(day.year()), None).await?;
        self.turn_to(month, i32::from(day.month()), Some(12)).await?;
        self.press_until(head, |now| wheels(now).is_none().then_some(())).await
    }

    async fn pick_time(&mut self, before: &Screen, time: Time) -> Result<bool, Stop> {
        let wheels: Vec<ObjectRef> = calendar::wheels(&came(before, &self.now)).into_iter().map(|item| item.object).collect();
        let (hour, minute, half) = match wheels[..] {
            [hour, minute] => (hour, minute, None),
            [hour, minute, half] => (hour, minute, Some(half)),
            _ => return Ok(false),
        };
        self.turn_to(hour, i32::from(time.hour()), Some(if half.is_some() { 12 } else { 24 })).await?;
        self.turn_to(minute, i32::from(time.minute()), Some(60)).await?;
        // last, for it changes with the hours
        let half = half.and_then(|half| self.now.items.iter().find(|item| item.object == half).cloned());
        let wanted = if time.hour() < 12 { "AM" } else { "PM" };
        if let Some(half) = half.filter(|half| !screen::has_reached(shown(half), wanted)) {
            self.turn(&half, wanted).await?;
        }
        Ok(true)
    }

    /// Brings a wheel to a number, or to the month of that number. One that goes `round` after so many of them goes the shorter way.
    async fn turn_to(&mut self, wheel: ObjectRef, wanted: i32, round: Option<i32>) -> Result<(), Stop> {
        let stands = |now: &Screen| now.items.iter().find(|item| item.object == wheel).and_then(|item| calendar::number(shown(item)));
        let far = |now: i32| match round {
            Some(round) => (wanted - now + round / 2).rem_euclid(round) - round / 2,
            None => wanted - now,
        };
        for _ in 0..MOST_ROUNDS {
            let Some(now) = stands(&self.now) else { return refuse("the wheel is gone") };
            if far(now) == 0 {
                return Ok(());
            }
            self.step(wheel, far(now)).await?;
            self.until(|now| stands(now).filter(|now| far(*now) == 0)).await?;
        }
        match stands(&self.now) {
            Some(now) if far(now) != 0 => doubt(format!("it stopped at {now}")),
            _ => Ok(()),
        }
    }

    /// So many steps on or back, without a look in between.
    async fn step(&mut self, object: ObjectRef, by: i32) -> Result<(), Stop> {
        for _ in 0..by.abs() {
            self.act(object, if by > 0 { Act::Increment } else { Act::Decrement }).await?;
        }
        Ok(())
    }

    /// Presses a part of it until that has led to what it is for. It confirms nothing, so nobody waits for a sum or is asked.
    async fn press_until<T>(&mut self, part: impl Fn(&Screen) -> Option<Item>, find: impl Fn(&Screen) -> Option<T>) -> Result<T, Stop> {
        for _ in 0..MOST_PRESSES {
            let Some(item) = self.until(&part).await? else { break };
            self.act_seen(item.object, Act::Press, QUIET).await?;
            self.steps.push(Step::Turned);
            if self.stir(QUIET).await? && let Some(found) = self.until(&find).await? {
                return Ok(found);
            }
        }
        // what is gone cannot be pressed any more: then it has led there after all, or the page has closed it
        find(&self.now).map_or_else(|| refuse("a calendar is open and did not go on; choose on it by pressing"), Ok)
    }

    /// Looks until this is there, or for as long as a page takes to follow.
    async fn until<T>(&mut self, find: impl Fn(&Screen) -> Option<T>) -> Result<Option<T>, Stop> {
        let start = Instant::now();
        loop {
            let found = find(&self.now);
            if found.is_some() || start.elapsed() >= PATIENCE {
                return Ok(found);
            }
            self.now = self.glance_on(PATIENCE.saturating_sub(start.elapsed())).await?;
        }
    }
}
