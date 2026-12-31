//! Whether the page on which something was written or chosen is still there for the lines after it. They were written before anybody could see what
//! comes over that page by itself, and what comes often has a button of the same name: "Devam", "Tamam".

use super::{Agent, Stop, refuse};
use crate::core::action::Aim;
use crate::core::screen::{self, Found, Item, Role, Screen};
use crate::core::words::fold;
use crate::ports::{Device, Mind};

const CAME_BY_ITSELF: &str = "not done: something came by itself after the step before this one, and this line was written for the page before it. Look at what is there, deal with it first if it is in the way, and then go on with what is left";

/// What was written or chosen last. A page stays where it is for that, unlike for a press on a button, which may lead anywhere.
pub(super) struct Stay {
    item: Item,
    /// What was written, or nothing where something was only chosen.
    text: Option<String>,
    /// The page as it was before the first of several such steps.
    page: Screen,
    /// The page was to be moved since, so that it cannot be seen says nothing.
    is_scrolled_away: bool,
}

impl Stay {
    /// Whether what was written into or chosen can be seen. A page may be drawn anew, with the same things on it as other objects.
    fn is_on(&self, screen: &Screen) -> bool {
        // a button that shows what is chosen may have that in its name, behind a comma
        let name = |item: &Item| fold(item.label.split(',').next().unwrap_or_default());
        let has_its_name = |item: &Item| item.role == self.item.role && !self.item.label.is_empty() && name(item) == name(&self.item);
        let has_its_text = |item: &Item| item.role.takes_text() && self.text.as_ref().is_some_and(|text| fold(&item.text()).contains(fold(text).trim_end()));
        screen.items.iter().any(|item| item.object == self.item.object || has_its_name(item) || has_its_text(item))
    }

    /// Whether something else is there now: a question of iOS, a page in place of this one, or something over it, of which alone iOS tells then.
    fn has_made_way(&self, now: &Screen) -> bool {
        // what a search finds takes the place of its page
        let is_search = self.item.role == Role::Search;
        !now.items.is_empty() && (now.bundle_id != self.page.bundle_id || !is_search && !self.is_scrolled_away && !self.is_on(now))
    }

    /// Whether whoever wrote a line knew that something else would come: a switch may ask back, and then the answer has a name that was not there before.
    fn was_expected_by(&self, aim: Option<&Aim>) -> bool {
        self.text.is_none() && matches!(aim, Some(Aim::Name(name)) if screen::find_to_press(name, &self.page) == Found::None)
    }

    /// Whether this came to the page while the thing of that name that was there before is still there.
    fn is_doubled_by(&self, found: &Item, aim: Option<&Aim>, now: &Screen) -> bool {
        let Some(Aim::Name(name)) = aim else { return false };
        let is_among = |screen: &Screen, item: &Item| screen.items.iter().any(|other| other.object == item.object);
        !is_among(&self.page, found) && self.page.items.iter().any(|item| !item.role.is_passive() && screen::is_named(item, name) && is_among(now, item))
    }
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Before this is written into, or chosen.
    pub(super) fn stay_for(&mut self, item: &Item, text: Option<&str>) {
        let page = self.stay.take().filter(|stay| !stay.has_made_way(&self.now)).map_or_else(|| self.now.clone(), |stay| stay.page);
        self.stay = Some(Stay { item: item.clone(), text: text.map(str::to_owned), page, is_scrolled_away: false });
    }

    /// Before the page is moved: on a phone that is slow it may be seen only some readings later that it was.
    pub(super) fn stay_scrolled(&mut self) {
        if let Some(stay) = &mut self.stay {
            stay.is_scrolled_away = true;
        }
    }

    /// Whoever waits for words of the page that came has expected it. What he wrote himself is no such word.
    pub(super) fn has_expected(&mut self, text: &str) {
        self.stay.take_if(|stay| stay.has_made_way(&self.now) && !stay.text.as_ref().is_some_and(|written| fold(written).contains(fold(text).trim())));
    }

    /// Refuses a line if something came by itself since the last step. `found` is what it would press.
    pub(super) async fn is_still_meant(&mut self, aim: Option<&Aim>, found: Option<&Item>) -> Result<(), Stop> {
        let is_over = |stay: &Stay, now: &Screen| stay.has_made_way(now) && !stay.was_expected_by(aim) || found.is_some_and(|found| stay.is_doubled_by(found, aim, now));
        if !self.stay.as_ref().is_some_and(|stay| is_over(stay, &self.now)) {
            return Ok(());
        }
        // for a moment a page may not show its field, as while it makes room for the keyboard
        self.rest().await?;
        if self.stay.as_ref().is_some_and(|stay| is_over(stay, &self.now)) { refuse(CAME_BY_ITSELF) } else { Ok(()) }
    }
}
