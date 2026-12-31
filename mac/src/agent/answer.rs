//! Marking an answer of a page, as an exam and many a form have them: one of several, and to choose it only marks it.

use std::time::Duration;

use tokio::time::Instant;

use super::{Agent, Stop, miss};
use crate::ax::{self, Act, ObjectRef};
use crate::core::action::{Aim, Direction};
use crate::core::atlas::Step;
use crate::core::screen::{self, Found, Item, Screen};
use crate::ports::{Device, Mind};

/// So long an answer may take to say that it is marked. A page writes that as soon as it has heard of the press.
const SAYS_SO: Duration = Duration::from_millis(250);
const MARKED: &str = "1";

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// The answer that a line speaks of, on the screen or further up or down on what was read of the page.
    pub(super) fn known_answer(&self, aim: &Aim, seen: &Screen) -> Option<Item> {
        let item = match aim {
            Aim::Number(number) => seen.items.get(number.checked_sub(1)?).cloned(),
            Aim::Name(name) => match screen::find_to_press(name, &self.now) {
                Found::One(item) if !item.role.is_passive() => Some(item.clone()),
                Found::Several(_) => None,
                // its words may be on the screen, and the answer itself below the edge
                Found::One(_) | Found::None => match screen::find_to_press(name, &Screen { items: self.out.clone(), ..Screen::default() }) {
                    Found::One(item) => Some(item.clone()),
                    _ => None,
                },
            },
        };
        item.filter(|item| item.is_answer)
    }

    /// Marks an answer where it stands, seen or not. iOS presses it there, and asked it says itself whether it is marked, so nobody brings it into sight and looks at the page for it: that took
    /// half a second, 81 times in an exam of 40 questions (on the phone, 2026-12-31). False if it does not say so. Then it is pressed as anything else is.
    pub(super) async fn mark(&mut self, item: &Item) -> Result<bool, Stop> {
        let mut object = item.object;
        for _ in 0..2 {
            self.act(object, Act::Press).await?;
            if self.is_marked(object).await? {
                return Ok(self.has_marked_it(item));
            }
            if ax::is_there(self.phone.eyes(), object).await? {
                return Ok(false);
            }
            // the page has written it anew, before the press or because of it
            let Some(again) = self.written_anew(item).await? else { return miss(object) };
            if again.value == MARKED {
                return Ok(self.has_marked_it(item));
            }
            object = again.object;
        }
        Ok(false)
    }

    /// The same answer on a page that has written everything anew. None if several are called so and nobody knows which it was.
    async fn written_anew(&mut self, item: &Item) -> Result<Option<Item>, Stop> {
        let was_seen = self.now.items.iter().any(|known| known.object == item.object);
        self.out.clear();
        self.now = self.glance().await?;
        if was_seen {
            return Ok(screen::relocate(item, &self.now).cloned());
        }
        for direction in [Direction::Down, Direction::Up] {
            self.look_beyond(direction).await?;
        }
        let mut called_so = self.now.items.iter().chain(&self.out).filter(|other| other.is_answer && other.label == item.label);
        Ok(called_so.next().filter(|_| called_so.next().is_none()).cloned())
    }

    async fn is_marked(&self, object: ObjectRef) -> Result<bool, Stop> {
        let start = Instant::now();
        loop {
            match ax::look_at(self.phone.eyes(), object).await?.value.as_str() {
                MARKED => return Ok(true),
                // what is gone says nothing any more
                "" => return Ok(false),
                _ if start.elapsed() >= SAYS_SO => return Ok(false),
                _ => {}
            }
        }
    }

    fn has_marked_it(&mut self, item: &Item) -> bool {
        self.steps.push(Step::Turned);
        self.leave_trail(item);
        // nobody has looked at the page since
        (self.has_marked, self.is_unseen) = (true, true);
        true
    }

    /// The page as it is now, if something was marked on it since it was read. What came of that is no effect of the next press, and no sign that the page has moved.
    pub(super) async fn read_what_was_marked(&mut self) -> Result<(), Stop> {
        if std::mem::take(&mut self.has_marked) {
            self.now = self.glance().await?;
        }
        Ok(())
    }
}
