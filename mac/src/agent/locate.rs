//! Finding on the page what a line speaks of, by its number or its name.

use std::time::Duration;

use tokio::time::Instant;

use super::{ARRIVAL, Agent, PATIENCE, QUIET, QUIET_SCROLL, Stop, refuse};
use crate::core::action::{Aim, Direction};
use crate::core::atlas::Step;
use crate::core::guard::{self, Risk};
use crate::core::screen::{self, Found, Item, Role, Screen};
use crate::core::words::fold;
use crate::phone::Spot;
use crate::ports::{Device, Mind};

pub(super) const MOST_PAGES: usize = 12;

/// How long a name may take to appear where something else can be tried if it does not.
const GLIMPSE: Duration = Duration::from_millis(300);

/// Scrolling for a name ends after this long: a list of settings is through by then, and a feed has no end.
pub(super) const LONGEST_SEARCH: Duration = Duration::from_millis(2500);

impl<D: Device, M: Mind> Agent<'_, D, M> {
    pub(super) async fn locate(&mut self, aim: &Aim, seen: &Screen, may_go_back: bool) -> Result<Item, Stop> {
        match aim {
            Aim::Number(number) => {
                let Some(wanted) = number.checked_sub(1).and_then(|index| seen.items.get(index)) else {
                    return refuse(format!("there is no item {number}"));
                };
                // a number is from the page the model saw, which must not be mistaken for one that is just leaving
                self.rest().await?;
                match screen::relocate(wanted, &self.now) {
                    Some(item) => Ok(item.clone()),
                    None => refuse(format!("item {number} is gone")),
                }
            }
            Aim::Name(name) => {
                if let Some(item) = self.appears(name, if may_go_back { GLIMPSE } else { PATIENCE }).await? {
                    return Ok(item);
                }
                // as it is before anything is moved, so that its map learns what is not there any more
                self.survey();
                if self.now.items.is_empty() {
                    // what has not come by now is not waited for once more
                    self.moving = None;
                }
                // an app opens where it was left, so its first page may be a few steps back
                for _ in 0..if may_go_back { 4 } else { 0 } {
                    if !self.back().await? {
                        break;
                    }
                    if let Some(item) = self.appears(name, GLIMPSE).await? {
                        return Ok(item);
                    }
                    self.survey();
                }
                match self.search(name).await? {
                    Some(item) => Ok(item),
                    None => {
                        self.steps.push(Step::Missed(name.clone()));
                        refuse(format!("there is no \"{name}\" on this page, not even further down"))
                    }
                }
            }
        }
    }

    /// Where there is one place to write, that is the one the model means, however it calls it. A list with a search field is
    /// no such place: what was to go into a new note would only be looked for.
    pub(super) fn only_field(&self, aim: &Aim) -> Option<Item> {
        let Aim::Name(name) = aim else { return None };
        let is_search = ["ara", "bul", "search"].iter().any(|word| fold(name).contains(&format!(" {word}")));
        let mut fields = self.now.items.iter().filter(|item| item.role.takes_text());
        match (fields.next(), fields.next()) {
            (Some(only), None) if only.role != Role::Search || is_search => Some(only.clone()),
            _ => None,
        }
    }

    /// Looks for a name on the screen until the page has held still for `hold`.
    async fn appears(&mut self, name: &str, hold: Duration) -> Result<Option<Item>, Stop> {
        let start = Instant::now();
        let mut still_since = start;
        loop {
            // while one page slides over the other, both can be read
            let is_sliding = self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < QUIET);
            let is_leaving = |item: &Item| is_sliding && self.moving.as_ref().is_some_and(|moving| moving.from.items.iter().any(|old| old.object == item.object));
            // an app that is still starting shows nothing, which does not mean that something is missing on its page
            let is_blank = self.now.items.is_empty() && self.moving.as_ref().is_some_and(|moving| moving.since.elapsed() < ARRIVAL);
            let is_over = (still_since.elapsed() >= hold && !self.now.is_loading && !is_blank) || start.elapsed() >= ARRIVAL;
            match screen::find_to_press(name, &self.now) {
                Found::One(item) if is_leaving(item) => {}
                // "Sil" is not "Sil: Helsinki": what cannot be undone is pressed only under its own name
                Found::One(item) if !screen::is_named(item, name) && guard::risk_of_item(item, &self.now).is_some_and(|risk| risk != Risk::Setting) => {
                    return refuse(format!("there is no \"{name}\", only \"{}\"; use its number or its full name if you mean that", item.label));
                }
                Found::One(item) => return Ok(Some(item.clone())),
                Found::Several(_) if is_sliding => {}
                Found::Several(items) => {
                    let names: Vec<String> = items.iter().take(6).map(|item| format!("\"{}\"", item.label)).collect();
                    return refuse(format!("several things fit: {}", names.join(", ")));
                }
                Found::None if is_over => return Ok(None),
                Found::None => {}
            }
            let left = if is_sliding { QUIET.saturating_sub(self.moving.as_ref().map_or(QUIET, |moving| moving.since.elapsed())) } else { hold.saturating_sub(still_since.elapsed()) };
            let next = self.glance_on(left).await?;
            let last = std::mem::replace(&mut self.now, next);
            if !screen::reads_the_same(&self.now, &last) {
                still_since = Instant::now();
            }
        }
    }

    /// Scrolls down for a name, and back to the top if it is nowhere.
    pub(super) async fn search(&mut self, name: &str) -> Result<Option<Item>, Stop> {
        let start = Instant::now();
        let mut pages = 0;
        while pages < MOST_PAGES && start.elapsed() < LONGEST_SEARCH && self.scroll(Direction::Down, pages == 0).await? {
            pages += 1;
            if let Some(item) = self.appears(name, Duration::ZERO).await? {
                return Ok(Some(item));
            }
        }
        if pages > 0 {
            self.scroll_to_top().await?;
        }
        Ok(None)
    }

    /// iOS scrolls to the top when the status bar is touched.
    pub(super) async fn scroll_to_top(&mut self) -> Result<bool, Stop> {
        self.phone.touch(Spot { x: 0.25, y: 0.012 }, Duration::ZERO).await?;
        self.steps.push(Step::Top);
        Ok(self.stir(QUIET_SCROLL).await?)
    }

    pub(super) fn spot(&self, item: &Item) -> Spot {
        let (x, y) = item.frame.center();
        Spot { x: x / self.now.frame.width, y: y / self.now.frame.height }
    }

    /// The field to write into, once there is one.
    pub(super) async fn field(&mut self) -> Result<Item, Stop> {
        let start = Instant::now();
        loop {
            let fields = || self.now.items.iter().filter(|item| item.role.takes_text());
            if let Some(item) = fields().find(|item| item.is_focused).or_else(|| fields().find(|item| item.role == Role::Search)).or_else(|| fields().next()) {
                return Ok(item.clone());
            }
            if start.elapsed() > ARRIVAL {
                return refuse("there is no field to write into");
            }
            self.now = self.glance_on(ARRIVAL.saturating_sub(start.elapsed())).await?;
        }
    }
}
