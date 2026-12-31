//! Writing into fields.

use std::time::Duration;

use tokio::time::Instant;

use super::travel::searched_for;
use super::{Agent, Lines, QUIET, Stop, doubt, now, refuse};
use crate::ax::{Act, ObjectRef};
use crate::core::atlas::{Pressed, Step};
use crate::core::guard;
use crate::core::numbers;
use crate::core::screen::{self, Item, Role, Screen};
use crate::core::words::fold;
use crate::phone::PhoneError;
use crate::ports::{Device, Mind};

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// `seen`: the page the model saw. `lines`: what comes after this one.
    pub(super) async fn write(&mut self, item: &Item, text: &str, seen: &Screen, lines: &mut Lines<'_, M>) -> Result<(), Stop> {
        self.may_change()?;
        if !item.role.takes_text() {
            return refuse(format!("a {} takes no text", item.role.name()));
        }
        if !guard::may_type(text, item, &self.now.bundle_id, &self.his_words()) {
            let browser = self.now.app.clone();
            if !item.is_web && let Some(site) = self.search_for_site(&browser, text).await? {
                return refuse(searched_for(&site));
            }
            return refuse("the phone does not open such addresses; search for it, or go there by pressing");
        }
        if item.role == Role::Password || self.phone.is_secret(item.object) {
            return refuse("only iOS or the owner fills in passwords and codes; leave the page open and end with need login or need code");
        }
        if !guard::may_name_account(text, &item.label, self.task.words) {
            return refuse("into this field goes only what the owner has said in this request, letter for letter; if he has not, leave the page open and end with need login");
        }
        let found = numbers::masks(text);
        if !found.is_empty() {
            return self.write_number(item, text, found).await;
        }
        if item.role != Role::Search {
            self.task.book.wrote(&self.now, text, now())?;
        }
        self.survey();
        let on_map = self.on_map(item);
        self.said = std::mem::take(&mut self.said).and(text);
        let ahead = self.ahead(seen, text);
        self.meanwhile(ahead, lines, async |agent| agent.put_down(item, text, on_map).await).await
    }

    async fn put_down(&mut self, item: &Item, text: &str, on_map: Pressed) -> Result<(), Stop> {
        let before = self.now.clone();
        self.put(item, text).await?;
        self.steps.push(Step::Wrote(on_map));
        if item.role != Role::Search {
            // what Return does here has to be read off iOS's own keyboard
            self.phone.let_go();
        }
        self.remember(None);
        self.has_changed_something |= item.role != Role::Search;
        self.written.push(text.to_owned());
        // what a search suggests comes in by itself
        self.now = self.glance().await?;
        self.wrote_at = Some(Instant::now());
        self.is_unseen = true;
        self.is_covered(item, &before);
        Ok(())
    }

    /// Of a page of the web that lies under the keyboard iOS tells nothing, and the next field of a form often does.
    pub(super) fn is_covered(&mut self, item: &Item, before: &Screen) {
        if item.is_web {
            self.out = screen::out_of_sight(&self.out, before, &self.now);
        }
    }

    /// Now and then a field does not take the text, in Notes four times in a row (2026-12-25): the cursor was not there any
    /// more, or it is another field by now. A finger puts it back.
    pub(super) async fn put(&mut self, item: &Item, text: &str) -> Result<(), Stop> {
        if self.put_once(item, text).await? {
            return Ok(());
        }
        self.phone.let_go();
        self.now = self.glance().await?;
        // what a longer text said before does not count: "süt" stands in "süt ve ekmek", too
        let was_there = fold(&item.text()).contains(fold(text).trim_end());
        let is_there = |item: &Item| item.role.takes_text() && if was_there { fold(item.full_value()) == fold(text) } else { fold(&item.text()).contains(fold(text).trim_end()) };
        if self.now.items.iter().any(is_there) {
            return Ok(());
        }
        let Some(field) = screen::relocate(item, &self.now).cloned() else { return refuse("the field is gone") };
        self.phone.touch(self.spot(&field), Duration::ZERO).await?;
        self.stir(QUIET).await?;
        let field = self.now.items.iter().find(|item| item.is_focused && item.role.takes_text()).cloned().unwrap_or(field);
        if self.put_once(&field, text).await? { Ok(()) } else { doubt("the text did not arrive in the field") }
    }

    /// Returns whether the text arrived.
    async fn put_once(&mut self, item: &Item, text: &str) -> Result<bool, Stop> {
        let typing = self.phone.prepare_typing(text);
        let (typing, field) = tokio::join!(typing, self.focus(item));
        let typing = typing?;
        let field = match field {
            Ok(field) => field,
            Err(problem) => {
                self.phone.take_back(typing).await?;
                return Err(problem);
            }
        };
        match self.phone.paste(typing, field, text).await {
            Err(PhoneError::NotTyped) => Ok(false),
            result => Ok(result.map(|()| true)?),
        }
    }

    /// Puts the cursor into a field and returns the field that has it: a search field often moves when it is used.
    pub(super) async fn focus(&mut self, item: &Item) -> Result<ObjectRef, Stop> {
        if item.is_focused {
            return Ok(item.object);
        }
        self.let_written_page_leave().await;
        self.act(item.object, Act::Press).await?;
        let start = Instant::now();
        loop {
            self.now = self.glance_on(QUIET.saturating_sub(start.elapsed())).await?;
            if let Some(focused) = self.now.items.iter().find(|item| item.is_focused && item.role.takes_text()) {
                return Ok(focused.object);
            }
            if start.elapsed() > QUIET {
                return Ok(item.object);
            }
        }
    }
}
