//! Ticking an answer or a box of a page of the web: that only marks it, and iOS does it wherever it stands.

use std::time::Duration;

use tokio::time::Instant;

use super::locate::{QUIET_IN_PLACE, stays_in_place};
use super::{Agent, Moving, QUIET, Stop, miss, refuse};
use crate::ax::{self, Act, ObjectRef, Stop as Thing};
use crate::core::action::{Aim, Direction};
use crate::core::atlas::Step;
use crate::core::guard::{self, Risk, Rule};
use crate::core::screen::{self, Control, Found, Item, Screen};
use crate::core::stakes;
use crate::ports::{Device, Mind};

/// So long it may take to say that it is ticked. A page writes that as soon as it has heard of the press.
const SAYS_SO: Duration = Duration::from_millis(250);
/// So long a page may be told without what it is just writing anew (two of ten in a simulator, 2026-12-31).
const WRITES_ANEW: Duration = Duration::from_millis(400);
/// What iOS tells of one that is ticked, and of one that is not.
const TICKED: &str = "1";
const EMPTY: &str = "0";

/// What came of a press on it.
enum Heard {
    /// This is what it says now, or must say where it is gone since.
    Says(String),
    Nothing,
    /// It was gone before that. iOS says yes to such a press, too, and nothing happens.
    WasGone,
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Ticks what a line speaks of where it stands, seen or not. iOS presses it there, and asked it says itself whether it is ticked, so nobody brings it into sight and looks at the page for it:
    /// that took half a second, 81 times in an exam of 40 questions (on the phone, 2026-12-31). `value`: what it is to say then, if the line tells that. False if the line speaks of something else,
    /// or if somebody has to be asked about it. Then that is pressed as anything else is.
    pub(super) async fn tick(&mut self, aim: &Aim, value: Option<&str>, seen: &Screen) -> Result<bool, Stop> {
        let next = self.next_called_so(aim).await?;
        let Some(mut item) = next.clone().or_else(|| self.known_tick(aim, seen)) else { return Ok(false) };
        while let Some(left) = self.may_be_leaving(&item) {
            tokio::time::sleep(left).await;
            self.now = self.glance().await?;
            let Some(still) = next.clone().or_else(|| self.known_tick(aim, seen)) else { return Ok(false) };
            item = still;
        }
        let is_taken_back = item.control == Some(Control::Answer) && value == Some(EMPTY);
        if is_taken_back || !self.only_ticks(&item) {
            return Ok(false);
        }
        self.may_press(&item)?;
        // from before the phone is told, as with any other press: its answer may get lost
        self.was_harmless = true;
        self.remember(Some(Risk::Setting));
        // Some pages write everything anew for each of them. Only what was gone before the press is looked for and pressed: where the page has gone on to the next question because of it, the same
        // words are an answer to something else
        let (item, heard) = match self.press_where_it_stands(&item, value).await? {
            Heard::WasGone => {
                let Some(again) = self.written_anew(&item, |_| true).await? else { return miss(item.object) };
                let heard = self.press_where_it_stands(&again, value).await?;
                (again, heard)
            }
            heard => (item, heard),
        };
        let Heard::Says(says) = heard else { return Ok(false) };
        self.switched.extend(value.map(|value| (item.label.clone(), value.to_owned())));
        self.steps.push(Step::Turned);
        self.leave_trail(&item);
        // as after any other press: a sum may be written anew for it, or another page come, before the next thing is pressed
        (self.moving, self.is_unseen, self.unmoved) = (Some(Moving { from: self.now.clone(), since: Instant::now(), awaited: None, is_tick: true }), true, None);
        self.pressed.push(item.object);
        self.ticked = Some(Item { value: says, ..item });
        Ok(true)
    }

    /// The page as it is now, if something was ticked on it since it was read: what came of that is no effect of the next step. Where the page has gone on by itself meanwhile, that step was meant
    /// for the one before.
    pub(super) async fn read_what_was_ticked(&mut self) -> Result<(), Stop> {
        let Some(ticked) = self.ticked.take() else { return Ok(()) };
        let now = self.glance().await?;
        // to read it takes a part of the time that it is given
        if let Some(moving) = &self.moving {
            tokio::time::sleep(QUIET_IN_PLACE.saturating_sub(moving.since.elapsed())).await;
        }
        if ax::is_there(self.phone.eyes(), ticked.object).await? {
            self.now = now;
        } else if self.written_anew(&ticked, |again| again.value == ticked.value).await?.is_none() {
            return refuse("the page has gone on by itself after the answer before, so this did not happen: go on from what is there now");
        }
        // With nothing to pay on it the page is read by that, and may be scrolled. Otherwise it is given its time before, because the sum may still be written anew. Whatever pays is given that anyway
        if stakes::sums(&self.now).is_empty() && !self.passed.has_sums() {
            self.turn_page();
        }
        Ok(())
    }

    /// Whether nobody has to be asked about it.
    fn only_ticks(&self, item: &Item) -> bool {
        let name = stakes::name_of(item);
        let confirms_nothing = || stakes::of(name, Some(item.object), &self.now).is_none() && self.passed.taken_by(name, false, &self.now).is_empty() && self.nothing_known(name).is_none();
        let is_answer = item.control == Some(Control::Answer);
        guard::rule(self.task.consent.mode, Risk::Setting) == Rule::Free && (is_answer || guard::risk_of_item(item, &self.now) == Some(Risk::Setting) && confirms_nothing())
    }

    /// So long it may still be going with its page, because something else was pressed there just before.
    fn may_be_leaving(&self, item: &Item) -> Option<Duration> {
        let moving = self.moving.as_ref().filter(|moving| self.ticked.is_none() && moving.from.items.iter().any(|old| old.object == item.object))?;
        let quiet = if stays_in_place(&moving.from, &self.now) { QUIET_IN_PLACE } else { QUIET };
        Some(quiet.saturating_sub(moving.since.elapsed())).filter(|left| !left.is_zero())
    }

    /// The answer or the box that a line speaks of, if it stands on the page as it was read last, on the screen or further up or down.
    pub(super) fn known_tick(&self, aim: &Aim, seen: &Screen) -> Option<Item> {
        let item = match aim {
            Aim::Number(number) => {
                let wanted = seen.items.get(number.checked_sub(1)?)?;
                let is_known = self.now.items.iter().chain(&self.out).any(|known| known.object == wanted.object);
                if is_known { Some(wanted) } else { screen::same_tick(wanted, seen, &self.now) }
            }
            Aim::Name(name) if self.is_named_only_out_of_sight(name) => return self.tick_out_of_sight(name),
            Aim::Name(name) => match screen::find_to_press(name, &self.now) {
                Found::One(item) if !item.role.is_passive() => Some(item),
                Found::Several(_) => None,
                // its words may be on the screen, and the answer itself below the edge
                Found::One(_) | Found::None => return self.tick_out_of_sight(name),
            },
        };
        item.filter(|item| item.can_be_ticked()).cloned()
    }

    /// Of several answers or boxes called so the one that comes next. Whoever answers a page in one go goes down it, and the one on the screen was marked instead: of an exam about a chart two
    /// questions had the same months for answers, and both were wrong, twice (in a simulator, 2027-01-01). None if only one is called so, or if nobody knows where he is.
    async fn next_called_so(&mut self, aim: &Aim) -> Result<Option<Item>, Stop> {
        let (Aim::Name(name), false) = (aim, self.pressed.is_empty()) else { return Ok(None) };
        let known: Vec<Item> = self.now.items.iter().chain(&self.out).filter(|item| item.can_be_ticked()).cloned().collect();
        let called_so: Vec<&Item> = known.iter().filter(|item| screen::is_named(item, name)).collect();
        if called_so.iter().all(|item| item.object == called_so[0].object) {
            return Ok(None);
        }
        let root = ax::front_app(self.phone.eyes()).await?;
        for web in ax::webs(self.phone.eyes(), root).await? {
            let Some(told) = ax::told_by(self.phone.eyes(), web).await? else { continue };
            if let Some(next) = next_of(&told.stops, &known, &self.pressed, &called_so) {
                return Ok(Some(next.clone()));
            }
        }
        Ok(None)
    }

    fn tick_out_of_sight(&self, name: &str) -> Option<Item> {
        match screen::find_to_press(name, &Screen { items: self.out.clone(), ..Screen::default() }) {
            Found::One(item) => Some(item.clone()).filter(Item::can_be_ticked),
            _ => None,
        }
    }

    /// The same one on a page that has written everything anew, as soon as it `is_so`. None if the page has gone on to something else, or if several are called so and nobody knows which it was.
    async fn written_anew(&mut self, item: &Item, is_so: impl Fn(&Item) -> bool) -> Result<Option<Item>, Stop> {
        let (start, before) = (Instant::now(), self.now.clone());
        let was_in_sight = before.items.iter().any(|known| known.object == item.object);
        loop {
            self.now = self.glance().await?;
            self.out.clear();
            let again = if was_in_sight { screen::same_tick(item, &before, &self.now).cloned() } else { self.only_one_called_so(item).await? };
            if again.as_ref().is_some_and(&is_so) || start.elapsed() >= WRITES_ANEW {
                return Ok(again.filter(is_so));
            }
        }
    }

    async fn only_one_called_so(&mut self, item: &Item) -> Result<Option<Item>, Stop> {
        for direction in [Direction::Down, Direction::Up] {
            self.look_beyond(direction).await?;
        }
        let mut called_so = self.now.items.iter().chain(&self.out).filter(|other| other.control == item.control && other.label == item.label);
        Ok(called_so.next().filter(|_| called_so.next().is_none()).cloned())
    }

    /// Whether it is there, the press and what it says then are sent together: one way to the phone and back instead of three, 81 times in an exam. The phone answers one after the other.
    async fn press_where_it_stands(&mut self, item: &Item, value: Option<&str>) -> Result<Heard, Stop> {
        let (object, eyes) = (item.object, self.phone.eyes());
        let is_answer = item.control == Some(Control::Answer);
        let wanted = if is_answer {
            // pressed once more it stays as it is
            TICKED
        } else {
            let Some(before) = ax::standing(eyes, object).await? else { return Ok(Heard::WasGone) };
            let wanted = value.unwrap_or(if before.value == TICKED { EMPTY } else { TICKED });
            // another box may have ticked it meanwhile, as one for all of them does
            if before.value == wanted {
                return Ok(Heard::Says(before.value));
            }
            wanted
        };
        let start = Instant::now();
        let (was_there, pressed, mut after) = tokio::join!(ax::is_there(eyes, object), ax::act(eyes, object, Act::Press), ax::standing(eyes, object));
        self.did(object, pressed).await?;
        let was_there = was_there?;
        loop {
            match after? {
                Some(there) if there.value == wanted => return Ok(Heard::Says(there.value)),
                Some(_) if start.elapsed() < SAYS_SO => after = ax::standing(self.phone.eyes(), object).await,
                // whoever pressed a box once more would take back what it does not tell
                Some(there) => return Ok(if is_answer { Heard::Nothing } else { Heard::Says(there.value) }),
                None => return Ok(if was_there { Heard::Says(wanted.to_owned()) } else { Heard::WasGone }),
            }
        }
    }
}

/// The first of these after what was `pressed` last, and none that was pressed already. Of boxes several may be ticked under one question, in any order, and of answers one is.
fn next_of<'a>(page: &[Thing], known: &[Item], pressed: &[ObjectRef], called_so: &[&'a Item]) -> Option<&'a Item> {
    let last = *pressed.last()?;
    let at = page.iter().position(|stop| stop.object == last)?;
    let is_answer = |label: &str| known.iter().any(|item| item.label == label);
    let is_question = |stop: &Thing| stop.told.as_ref().is_some_and(|told| told.label.chars().filter(|letter| letter.is_alphanumeric()).count() > 1 && !is_answer(&told.label));
    let first = page[..at].iter().rposition(is_question).map_or(0, |question| question + 1);
    let end = page[at..].iter().position(is_question).map_or(page.len(), |question| at + question);
    let within = |stops: &[Thing]| stops.iter().filter(|stop| !pressed.contains(&stop.object)).find_map(|stop| called_so.iter().copied().find(|item| item.object == stop.object));
    match known.iter().find(|item| item.object == last).and_then(|item| item.control) {
        Some(Control::Box) => within(&page[first..end]).or_else(|| within(&page[end..])),
        Some(_) => within(&page[end..]),
        None => within(&page[at..]),
    }
}
