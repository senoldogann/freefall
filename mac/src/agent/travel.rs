//! Going to an app, to a page in it, and to what it finds for some words.

use std::time::Duration;

use tokio::time::Instant;

use super::{Agent, Moving, QUIET, QUIET_SCROLL, Stop, refuse};
use crate::ax::Act;
use crate::core::action::{Aim, Direction};
use crate::core::ledger::State;
use crate::core::screen::{self, HOME_SCREEN, Item, Role, Screen};
use crate::core::{guard, links};
use crate::phone::Spot;
use crate::ports::{Device, Mind};

/// What the search of an app is asked for by; every other name for it is found, too.
const SEARCH: &str = "Ara";

/// The model gets no more letters than this at once, or it would read for seconds.
const MOST_READ: usize = 12_000;

impl<D: Device, M: Mind> Agent<'_, D, M> {
    pub(super) async fn open(&mut self, name: &str, link: Option<&str>) -> Result<(), Stop> {
        let Some(app) = self.catalog.find(name) else { return refuse(format!("there is no app called {name}")) };
        let (bundle_id, schemes) = (app.bundle_id.clone(), app.schemes.clone());
        if !self.task.limits.allow_app(&bundle_id) {
            return refuse(format!("the owner closed {name} to you"));
        }
        let risk = link.and_then(guard::risk_of_link);
        if let Some(link) = link {
            if !guard::may_open(link, &bundle_id, &schemes, self.task.words) {
                return refuse("the phone does not open such links; go there by pressing");
            }
            if risk.is_some() {
                self.consent(risk, link).await?;
            }
        }
        self.remember(risk);
        self.panel = None;
        let process = self.phone.open(&bundle_id, link).await?;
        self.settle(risk, State::Pressed)?;
        self.phone.arrive(process).await;
        let is_there_already = self.now.bundle_id == bundle_id;
        if !is_there_already || link.is_some() {
            // the page is read when somebody needs it: it may take long to load, and often this was all there was to do
            let blank = Screen { app: name.to_owned(), bundle_id, frame: self.now.frame, ..Screen::default() };
            self.moving = Some(Moving { from: std::mem::replace(&mut self.now, blank), since: Instant::now(), awaited: None });
        }
        self.is_just_opened = link.is_none();
        self.is_unseen = true;
        Ok(())
    }

    /// Searches inside an app: by a link where the app has one, else the way everybody does it.
    pub(super) async fn find(&mut self, name: &str, words: &str) -> Result<(), Stop> {
        let Some(app) = self.catalog.find(name) else { return refuse(format!("there is no app called {name}")) };
        if let Some(link) = links::search(&app.bundle_id, words) {
            self.open(name, Some(&link)).await?;
            self.await_results(words);
            return Ok(());
        }
        self.open(name, None).await?;
        let mut item = match self.locate(&Aim::Name(SEARCH.into()), &Screen::default(), true).await {
            // it calls itself something else, or came only while the pages before it were being closed
            Err(Stop::Refused(why)) => self.now.items.iter().find(|item| item.role == Role::Search).cloned().ok_or(Stop::Refused(why))?,
            found => found?,
        };
        if !item.role.takes_text() {
            // a tab or a magnifying glass that leads to the field
            self.press(&item).await?;
            item = self.field().await?;
        }
        self.put(&item, words).await?;
        // nothing is sent or ordered by searching, whatever the field calls itself
        self.phone.press_return().await?;
        self.await_results(words);
        Ok(())
    }

    /// Moves by a page. The phone says itself when a list has ended; where it knows no list, a finger may still move
    /// the page if `may_drag`.
    pub(super) async fn scroll(&mut self, direction: Direction, may_drag: bool) -> Result<bool, Stop> {
        let act = if direction == Direction::Down { Act::PageDown } else { Act::PageUp };
        // the page that holds most of the screen scrolls, not the bar above or below it
        let middle = self.now.frame.height / 2.0;
        let from_middle = |item: &Item| (item.frame.center().1 - middle).abs();
        let anchor = self.now.items.iter().min_by(|a, b| from_middle(a).total_cmp(&from_middle(b))).map(|item| item.object);
        if let Some(anchor) = anchor
            && self.act_seen(anchor, act, QUIET_SCROLL).await?
            && self.stir(QUIET_SCROLL).await?
        {
            return Ok(true);
        }
        if !may_drag {
            return Ok(false);
        }
        let (from, to) = if direction == Direction::Down { (0.72, 0.30) } else { (0.30, 0.72) };
        self.phone.drag(Spot { x: 0.5, y: from }, Spot { x: 0.5, y: to }, Duration::from_millis(220)).await?;
        Ok(self.stir(QUIET_SCROLL).await?)
    }

    /// Goes on page by page and returns all that stands there and was not seen yet, without anybody thinking in between.
    pub(super) async fn read_on(&mut self, direction: Direction, pages: usize) -> Result<String, Stop> {
        let is_seen = !self.is_unseen;
        self.rest().await?;
        let mut found = if is_seen { Vec::new() } else { screen::lines(&self.now) };
        let mut is_all = false;
        for _ in 0..pages {
            let before = self.now.clone();
            is_all = !self.scroll(direction, true).await?;
            self.rest().await?;
            let came = screen::came(&before, &self.now);
            is_all |= came.is_empty();
            found = if direction == Direction::Down { [found, came].concat() } else { [came, found].concat() };
            if is_all || found.iter().map(String::len).sum::<usize>() > MOST_READ {
                break;
            }
        }
        if found.is_empty() {
            return refuse("there is nothing more in that direction");
        }
        let (what, rest) = (if is_seen { ", without what you saw before" } else { "" }, if is_all { "That is all there is." } else { "There may be more." });
        Ok(format!("this stands there, from top to bottom{what}:\n{}\n{rest}", found.join("\n")))
    }

    pub(super) async fn back(&mut self) -> Result<bool, Stop> {
        if self.moving.is_some() {
            self.rest().await?;
        }
        if self.panel.take().is_some() {
            // the way home ends below the panel, in the app where the owner was
            self.phone.open(HOME_SCREEN, None).await?;
            return Ok(self.stir(QUIET).await?);
        }
        // a sheet has no way back, but something to close it with
        if let Some(button) = self.now.back.or_else(|| screen::closing(&self.now)) {
            self.act_seen(button, Act::Press, QUIET).await?;
        } else {
            self.phone.drag(Spot { x: 0.0, y: 0.5 }, Spot { x: 0.8, y: 0.5 }, Duration::from_millis(200)).await?;
        }
        Ok(self.stir(QUIET).await?)
    }
}
