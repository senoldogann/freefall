//! Has a field filled from the vault of the app. Nobody here knows with what: the app puts it in the place of its name, after the owner has agreed with his face.

use tokio::time::Instant;

use super::{Agent, PATIENCE, QUIET, Stop, doubt, refuse};
use crate::ax::Act;
use crate::core::action::Aim;
use crate::core::atlas::Step;
use crate::core::guard;
use crate::core::screen::{self, Item, Role, Screen};
use crate::core::signin;
use crate::core::vault::{self, Entry, Part, Place};
use crate::ports::{Device, Mind};

/// What he was asked about in this request. It is not asked about twice, whatever he said.
pub(super) struct Opened {
    entry: String,
    place: Place,
    /// What may still be written there, each once.
    left: Vec<String>,
}

const BY_HAND: &str = "Leave the page open and end with need login";

impl<D: Device, M: Mind> Agent<'_, D, M> {
    pub(super) async fn fill(&mut self, aim: &Aim, name: &str, part: &str, seen: &Screen, may_go_back: bool) -> Result<(), Stop> {
        self.may_change()?;
        let entries = self.task.vault;
        let Some(entry) = entries.iter().find(|entry| entry.name == name) else { return refuse(format!("there is no \"{name}\" in the vault. {BY_HAND}")) };
        let Some(part) = entry.parts.iter().find(|one| one.name == part) else { return refuse(format!("\"{name}\" has no part \"{part}\"")) };
        let item = match self.only_field(aim) {
            Some(item) => item,
            None => self.locate(aim, seen, may_go_back).await?,
        };
        self.is_still_meant(Some(aim), Some(&item)).await?;
        let mut item = self.with_its_address(item).await?;
        let place = self.may_fill(entry, part, &item)?;
        if !self.opened.iter().any(|opened| opened.entry == entry.name && opened.place == place) {
            self.open_vault(entry, &place).await?;
            // he was in our app meanwhile, and the page may have gone on
            let Some(again) = screen::relocate(&item, &self.now).cloned() else { return refuse("the field is gone") };
            item = self.with_its_address(again).await?;
            if self.may_fill(entry, part, &item)? != place {
                return refuse(format!("this is another place than the one the owner has agreed to. {BY_HAND}"));
            }
        }
        let may_write = |opened: &Opened| opened.entry == entry.name && opened.place == place && opened.left.contains(&part.name);
        if !self.opened.iter().any(may_write) {
            return refuse(format!("refused by the phone: \"{}\" of \"{name}\" was written here already or the owner does not want it, and there is no second time. If the page did not take it, end with fail and say that what is in the vault may be old", part.name));
        }
        self.survey();
        let on_map = self.on_map(&item);
        let field = self.focus(&item).await?;
        let is_same = |one: &Item| one.object == field && one.is_focused && one.role == item.role && one.label == item.label;
        if vault::has_left(&self.now, &place) || !self.now.items.iter().any(is_same) {
            return refuse(format!("the page went on or did not take the cursor, so nothing was written. Look at it, or: {BY_HAND}"));
        }
        self.make_way()?;
        // it counts as written from before the app is told, because an answer can get lost
        self.opened.iter_mut().filter(|opened| opened.entry == entry.name && opened.place == place).for_each(|opened| opened.left.retain(|left| *left != part.name));
        self.has_changed_something = true;
        let filled = self.phone.fill(field, &entry.name, &part.name).await;
        self.phone.let_go();
        self.steps.push(Step::Wrote(on_map));
        self.remember(None);
        self.now = self.glance().await?;
        self.is_unseen = true;
        match filled {
            Ok(()) => Ok(()),
            Err(error) => {
                tracing::warn!(%error, "a field was not filled from the vault");
                doubt(format!("nobody knows whether it arrived in the field, and it is not written a second time. {BY_HAND}"))
            }
        }
    }

    /// Safari shows no address while its keyboard is up, as after the field before this one.
    pub(super) async fn with_its_address(&mut self, item: Item) -> Result<Item, Stop> {
        let Some(close) = vault::hides_address(&self.now).map(|button| button.object) else { return Ok(item) };
        self.act(close, Act::Press).await?;
        let start = Instant::now();
        while vault::hides_address(&self.now).is_some() && start.elapsed() < PATIENCE {
            self.now = self.glance_on(QUIET).await?;
        }
        screen::relocate(&item, &self.now).cloned().map_or_else(|| refuse("the field is gone"), Ok)
    }

    /// Whether this part belongs into this field, and where that is.
    fn may_fill(&self, entry: &Entry, part: &Part, item: &Item) -> Result<Place, Stop> {
        if signin::offer(&self.now).is_some() {
            return refuse("iOS itself offers to sign in here, and that comes first: tap its button");
        }
        if !item.role.takes_text() || item.role == Role::Search {
            return refuse(format!("a {} is not filled from the vault", item.role.name()));
        }
        let takes_secrets = item.role == Role::Password || self.phone.is_secret(item.object);
        if part.is_secret && !takes_secrets || !part.is_secret && item.role == Role::Password {
            return refuse(format!("\"{}\" does not belong into this field", part.name));
        }
        let place = vault::place(&self.now, item).or_else(refuse)?;
        if entry.place.as_ref().is_some_and(|only| *only != place) {
            return refuse(format!("refused by the phone: \"{}\" is kept for another place than this one. {BY_HAND}", entry.name));
        }
        Ok(place)
    }

    /// Asks him in our app, where alone iOS looks for his face, and comes back to where the field is.
    async fn open_vault(&mut self, entry: &Entry, place: &Place) -> Result<(), Stop> {
        if self.task.consent.owner.is_none() {
            return refuse(format!("nobody is asked for his face now. {BY_HAND}"));
        }
        let shown = if let Place::Host(host) = place { host } else { &self.now.app };
        let (card, app) = (entry.card(shown), self.now.bundle_id.clone());
        self.phone.go_to(guard::OWN, None).await?;
        let answer = self.task.consent.ask_owner(card).await;
        self.phone.go_to(&app, None).await?;
        (self.moving, self.is_unseen) = (None, true);
        self.now = self.glance().await?;
        self.make_way()?;
        let left = if answer == Some(true) { entry.parts.iter().map(|part| part.name.clone()).collect() } else { Vec::new() };
        self.opened.push(Opened { entry: entry.name.clone(), place: place.clone(), left });
        match answer {
            Some(true) => Ok(()),
            Some(false) => refuse(format!("the owner does not want this from the vault. {BY_HAND}")),
            None => refuse(format!("the owner did not answer, so nothing was written. {BY_HAND}")),
        }
    }
}
