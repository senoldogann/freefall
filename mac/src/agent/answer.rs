//! Marking an answer of a page, as an exam and many a form have them: one of several, and to choose it only marks it.

use std::time::Duration;

use tokio::time::Instant;

use super::locate::{QUIET_IN_PLACE, stays_in_place};
use super::{Agent, Moving, QUIET, Stop, miss, refuse};
use crate::ax::{self, Act, ObjectRef};
use crate::core::action::{Aim, Direction};
use crate::core::atlas::Step;
use crate::core::guard::{self, Risk, Rule};
use crate::core::screen::{self, Found, Item, Screen};
use crate::ports::{Device, Mind};

/// So long an answer may take to say that it is marked. A page writes that as soon as it has heard of the press.
const SAYS_SO: Duration = Duration::from_millis(250);
const MARKED: &str = "1";

/// What came of a press on an answer.
#[derive(PartialEq)]
enum Heard {
    /// It says that it is marked, or is gone since.
    Yes,
    Nothing,
    /// It was gone before that. iOS says yes to such a press, too, and nothing happens.
    WasGone,
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Marks the answer that a line speaks of where it stands, seen or not. iOS presses it there, and asked it says itself whether it is marked, so nobody brings it into sight and looks at the
    /// page for it: that took half a second, 81 times in an exam of 40 questions (on the phone, 2026-12-31). False if the line speaks of something else, or if the answer does not say that it is
    /// marked. Then that is pressed as anything else is.
    pub(super) async fn mark(&mut self, aim: &Aim, seen: &Screen) -> Result<bool, Stop> {
        let Some(mut answer) = self.known_answer(aim, seen) else { return Ok(false) };
        if self.may_be_leaving(&answer) || guard::rule(self.task.consent.mode, Risk::Setting) != Rule::Free {
            return Ok(false);
        }
        self.may_press(&answer)?;
        // from before the phone is told, as with any other press: its answer may get lost
        self.remember(Some(Risk::Setting));
        let mut since = Instant::now();
        let mut heard = self.press_where_it_stands(answer.object).await?;
        // Some pages write everything anew for each answer. Only what was gone before the press is looked for and pressed: where the page has gone on to the next question because of it, the same
        // words are an answer to something else
        if heard == Heard::WasGone {
            let Some(again) = self.written_anew(&answer).await? else { return miss(answer.object) };
            (answer, since) = (again, Instant::now());
            heard = self.press_where_it_stands(answer.object).await?;
        }
        if heard != Heard::Yes {
            return Ok(false);
        }
        self.steps.push(Step::Turned);
        self.leave_trail(&answer);
        // as after any other press: a sum may be written anew for it, or another page come, before the next thing is pressed
        (self.moving, self.is_unseen, self.unmoved) = (Some(Moving { from: self.now.clone(), since, awaited: None }), true, None);
        self.marked = Some(answer);
        Ok(true)
    }

    /// The page as it is now, if something was marked on it since it was read: what came of that is no effect of the next step. Where the page has gone on by itself meanwhile, that step was meant
    /// for the one before.
    pub(super) async fn read_what_was_marked(&mut self) -> Result<(), Stop> {
        let Some(marked) = self.marked.take() else { return Ok(()) };
        if ax::is_there(self.phone.eyes(), marked.object).await? {
            self.now = self.glance().await?;
            return Ok(());
        }
        match self.written_anew(&marked).await? {
            Some(again) if again.value == MARKED => Ok(()),
            _ => refuse("the page has gone on by itself after the answer before, so this did not happen: go on from what is there now"),
        }
    }

    /// Whether it may be going with its page, because something else than an answer was pressed there just before.
    fn may_be_leaving(&self, answer: &Item) -> bool {
        self.marked.is_none()
            && self.moving.as_ref().is_some_and(|moving| {
                let quiet = if stays_in_place(&moving.from, &self.now) { QUIET_IN_PLACE } else { QUIET };
                moving.since.elapsed() < quiet && moving.from.items.iter().any(|old| old.object == answer.object)
            })
    }

    /// The answer that a line speaks of, if it stands on the page as it was read last, on the screen or further up or down.
    fn known_answer(&self, aim: &Aim, seen: &Screen) -> Option<Item> {
        let item = match aim {
            Aim::Number(number) => {
                let wanted = seen.items.get(number.checked_sub(1)?)?;
                let is_known = self.now.items.iter().chain(&self.out).any(|known| known.object == wanted.object);
                if is_known { Some(wanted) } else { screen::same_answer(wanted, seen, &self.now) }
            }
            Aim::Name(name) => match screen::find_to_press(name, &self.now) {
                Found::One(item) if !item.role.is_passive() => Some(item),
                Found::Several(_) => None,
                // its words may be on the screen, and the answer itself below the edge
                Found::One(_) | Found::None => return self.answer_out_of_sight(name),
            },
        };
        item.filter(|item| item.is_answer).cloned()
    }

    fn answer_out_of_sight(&self, name: &str) -> Option<Item> {
        match screen::find_to_press(name, &Screen { items: self.out.clone(), ..Screen::default() }) {
            Found::One(item) => Some(item.clone()).filter(|item| item.is_answer),
            _ => None,
        }
    }

    /// The same answer on a page that has written everything anew. None if the page has gone on to something else, or if several are called so and nobody knows which it was.
    async fn written_anew(&mut self, answer: &Item) -> Result<Option<Item>, Stop> {
        let now = self.glance().await?;
        let before = std::mem::replace(&mut self.now, now);
        self.out.clear();
        if before.items.iter().any(|item| item.object == answer.object) {
            return Ok(screen::same_answer(answer, &before, &self.now).cloned());
        }
        for direction in [Direction::Down, Direction::Up] {
            self.look_beyond(direction).await?;
        }
        let mut called_so = self.now.items.iter().chain(&self.out).filter(|other| other.is_answer && other.label == answer.label);
        Ok(called_so.next().filter(|_| called_so.next().is_none()).cloned())
    }

    /// Whether it is there, the press and what it says then are sent together: one way to the phone and back instead of three, 81 times in an exam. The phone answers one after the other.
    async fn press_where_it_stands(&mut self, answer: ObjectRef) -> Result<Heard, Stop> {
        let (start, eyes) = (Instant::now(), self.phone.eyes());
        let (was_there, pressed, mut after) = tokio::join!(ax::is_there(eyes, answer), ax::act(eyes, answer, Act::Press), ax::standing(eyes, answer));
        self.did(answer, pressed).await?;
        let was_there = was_there?;
        loop {
            match after? {
                Some(there) if there.value == MARKED => return Ok(Heard::Yes),
                None if was_there => return Ok(Heard::Yes),
                None => return Ok(Heard::WasGone),
                Some(_) if start.elapsed() >= SAYS_SO => return Ok(Heard::Nothing),
                Some(_) => after = ax::standing(self.phone.eyes(), answer).await,
            }
        }
    }
}
