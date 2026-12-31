//! Choosing a day or a time where a page of the web leaves that to iOS, which opens a calendar or wheels for it. They are the same on every page, so one line does what took three thoughts for a
//! day and a time. All of it was tried on Safari in an iPhone simulator with iOS 27.2 on 2026-12-31 (`tests/real_ios.rs`).

use jiff::civil::{Date, Time};
use tokio::time::Instant;

use super::press::came;
use super::{Agent, PATIENCE, QUIET, Stop, doubt, refuse};
use crate::ax::{Act, ObjectRef};
use crate::core::atlas::Step;
use crate::core::calendar::{self, Calendar, shown};
use crate::core::screen::{self, Item, Screen};
use crate::ports::{Device, Mind};

/// Further away than so many months the wheels are quicker than a step for each of them.
const MOST_MONTHS: i32 = 24;
/// While a calendar slides in or out, iOS says yes to a press and does nothing.
const MOST_PRESSES: usize = 3;

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Chooses what is wanted for `field` on what has opened since `before`. False if that is no calendar and no wheels, or if something else than a day or a time is wanted.
    pub(super) async fn pick(&mut self, field: &Item, before: &Screen, wanted: &str) -> Result<bool, Stop> {
        let (day, time) = (calendar::day(wanted), calendar::time(wanted));
        let has_picked = match (day, time) {
            (Some(day), _) => self.pick_day(before, day).await?,
            (None, Some(time)) => self.pick_time(before, time).await?,
            (None, None) => false,
        };
        if !has_picked {
            return Ok(false);
        }
        let screen = self.now.frame;
        let around = |now: &Screen| calendar::around(&came(before, now), screen).cloned();
        self.press_until(around, |now| around(now).is_none().then_some(())).await?;
        // the bars of Safari come back last. Until then a press does nothing, and to whoever pressed the next field they were what had opened for it
        let has_come_back = |now: &Screen, bar: &Item| now.items.iter().any(|item| (item.role, &item.label) == (bar.role, &bar.label));
        self.until(|now| before.items.iter().filter(|item| !item.is_web).all(|bar| has_come_back(now, bar)).then_some(())).await?;
        let Some(now) = screen::relocate(field, &self.now).map(|field| shown(field).to_owned()) else { return Ok(true) };
        let says = (calendar::day(&now), calendar::time(&now));
        if says == (None, None) || says == (day, time) { Ok(true) } else { doubt(format!("it stopped at {now}")) }
    }

    async fn pick_day(&mut self, before: &Screen, day: Date) -> Result<bool, Stop> {
        let Some((month, head)) = Calendar::read(&came(before, &self.now)).map(|calendar| (calendar.month, calendar.head.object)) else { return Ok(false) };
        let months = |date: Date| i32::from(date.year()) * 12 + i32::from(date.month());
        let far = months(day) - months(month);
        if far.abs() > MOST_MONTHS {
            self.go_to_month(before, day).await?;
        } else {
            self.step(head, far).await?;
        }
        let cell = |now: &Screen| {
            let opened = came(before, now);
            let calendar = Calendar::read(&opened).filter(|calendar| calendar.month == day.first_of_month())?;
            calendar.days.get(usize::from(day.day().unsigned_abs()) - 1).map(|cell| (*cell).clone())
        };
        if !self.until(cell).await?.is_some_and(|cell| cell.is_selected) {
            self.press_until(cell, |now| cell(now).filter(|cell| cell.is_selected)).await?;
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
        // what was not carried out of so many steps is made up for once
        for _ in 0..2 {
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
        refuse("a calendar is open and did not go on; choose on it by pressing")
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
