//! Going to an app, to a page in it, and to what it finds for some words.

use std::time::Duration;

use tokio::time::Instant;

use super::press::WRITES_ITS_SUM;
use super::{Agent, Moving, NO_PICTURE, NO_PICTURE_OF_NUMBER, Next, PICTURE_FAILED, QUIET, QUIET_SCROLL, Stop, refuse};
use crate::ax::{Act, ObjectRef, Untold};
use crate::core::action::{Direction, MOST_PAGES};
use crate::core::atlas::Step;
use crate::core::ledger::State;
use crate::core::passed::Passed;
use crate::core::screen::{self, HOME_SCREEN, Role, Screen};
use crate::core::words::fold;
use crate::core::{guard, links, prompt};
use crate::picture;
use crate::phone::{PhoneError, Spot};
use crate::ports::{Device, Mind};
use crate::watch::{self, Pages};

/// The model gets no more letters than this at once, or it would read for seconds. All it has read is sent to it again with every thought, so reading
/// much in few thoughts costs less than the same in many.
const MOST_READ: usize = 24_000;

/// Letters of a page that is looked through for a name.
const MOST_LOOKED_THROUGH: usize = 60_000;

/// Whoever asks for more screens than the phone goes through at once is reading a book, and gets so much of a page of the web for each of them. A novel in pieces
/// of 24,000 letters took 21 thoughts and 88 s (2026-12-31).
const READ_OF_A_SCREEN: usize = MOST_READ / MOST_PAGES;

/// What whoever thinks is told when a site was looked for in place of an address.
pub(super) fn searched_for(site: &str) -> String {
    format!("the phone does not open such addresses unless the owner has named the site, so \"{site}\" was searched for instead: look, and press its own page among the results")
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Goes to a page of an app by its link. Where the phone does not follow that, whoever wrote it wants to go to this app all the same.
    pub(super) async fn open_at(&mut self, name: &str, link: &str) -> Result<Next, Stop> {
        let is_open_to_us = self.catalog.find(name).is_none_or(|app| guard::may_open(link, &app.bundle_id, &app.schemes, &self.his_words()));
        if is_open_to_us {
            self.open(name, Some(&links::with_whole_text(link))).await?;
            return Ok(Next::Line);
        }
        if let Some(site) = self.search_for_site(name, link).await? {
            return Ok(Next::Instead { line: format!("find \"{name}\" \"{site}\""), text: searched_for(&site) });
        }
        self.open(name, None).await?;
        Ok(Next::Instead { line: format!("open \"{name}\""), text: format!("the phone does not open such links, so {name} is open where it was left; go on by pressing") })
    }

    /// Looks in the browser `name` for the site of an address that the owner has not named, and returns what the site is called. Nothing but that goes out, and the site is reached by a press.
    /// Whoever was only refused thought twice, for 3 s, before he searched (three requests of the owner's, December 2026). `None` if it is no browser or no site, or if the site is open there.
    pub(super) async fn search_for_site(&mut self, name: &str, address: &str) -> Result<Option<String>, Stop> {
        let is_browser = self.catalog.find(name).is_some_and(|app| guard::is_browser(&app.bundle_id));
        let Some(site) = guard::site_of(address).filter(|_| is_browser) else { return Ok(None) };
        // a part of a job goes on where the one before has left the site
        if self.task.request != self.task.words {
            self.open(name, None).await?;
            self.rest().await?;
        }
        if self.passed.site(&self.now).and_then(|shown| guard::site_of(shown.rsplit(", ").next()?)).as_ref() == Some(&site) {
            return Ok(None);
        }
        self.find(name, &site).await?;
        Ok(Some(site))
    }

    pub(super) async fn open(&mut self, name: &str, link: Option<&str>) -> Result<(), Stop> {
        let Some(app) = self.app_named(name).await else { return refuse(format!("there is no app called {name}")) };
        let (bundle_id, schemes) = (app.bundle_id, app.schemes);
        if !self.task.limits.allow_app(&bundle_id) {
            return refuse(format!("the owner closed {name} to you"));
        }
        let risk = link.and_then(guard::risk_of_link);
        if let Some(link) = link {
            if !guard::may_open(link, &bundle_id, &schemes, &self.his_words()) {
                return refuse("the phone does not open such links; go there by pressing");
            }
            if risk.is_some() {
                self.consent(risk, link, None).await?;
            }
        }
        self.remember(risk);
        self.panel = None;
        match self.phone.go_to(&bundle_id, link).await {
            // a call has a screen of its own, so who is in front says nothing against it, and whoever is told so may call twice
            Err(PhoneError::NotInFront) if risk.is_some() => self.settle(risk, State::Pressed)?,
            Err(PhoneError::NotInFront) => {
                // nobody can find by pressing what is there now
                self.steps.push(Step::Turned);
                return Err(PhoneError::NotInFront.into());
            }
            went => drop(self.surely(risk, went)?),
        }
        let is_there_already = self.now.bundle_id == bundle_id;
        if !is_there_already || link.is_some() {
            // not before, and not if it was in front: then it stands where it was scrolled to
            (self.passed, self.agreed, self.did_last) = (Passed::opened(), None, Some(Instant::now()));
            // a link leads to a page that nobody can find by pressing
            self.steps.push(if link.is_some() { Step::Turned } else { Step::Opened });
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
        let Some(app) = self.app_named(name).await else { return refuse(format!("there is no app called {name}")) };
        if let Some(link) = links::search(&app.bundle_id, words) {
            self.open(name, Some(&link)).await?;
            self.await_results(words);
            self.searches.push((app.bundle_id, fold(words)));
            return Ok(());
        }
        self.open(name, None).await?;
        self.search_here(words).await
    }

    /// The app's own search: the field, the words, and the results. The words are remembered, so the same are not written twice.
    pub(super) async fn search_here(&mut self, words: &str) -> Result<(), Stop> {
        let mut item = match self.way_to_search().await {
            // it calls itself something else, or came only while the pages before it were being closed
            Err(Stop::Refused(why)) => self.now.items.iter().find(|item| item.role == Role::Search).cloned().ok_or(Stop::Refused(why))?,
            found => found?,
        };
        if !item.role.takes_text() {
            // a tab or a magnifying glass that leads to the field
            self.press(&item).await?;
            item = self.field().await?;
        }
        self.said = std::mem::take(&mut self.said).and(words);
        self.put(&item, words).await?;
        // what comes of it may be another page, with a heading of its own
        self.leave_page();
        // nothing is sent or ordered by searching, whatever the field calls itself
        self.phone.press_return().await?;
        self.await_results(words);
        self.searches.push((self.now.bundle_id.clone(), fold(words)));
        // whoever goes back for a name now leaves what was found
        self.is_just_opened = false;
        Ok(())
    }

    /// A page that was only opened, or that came of a press, is read before it is scrolled away: what it costs may stand at its top. Returns whether
    /// that was only just now, for some write it a moment later.
    async fn read_what_came(&mut self) -> Result<bool, Stop> {
        // what he said yes to was all of a page, not what is left of it
        self.agreed = None;
        if self.is_unread() {
            self.rest().await?;
        }
        Ok(self.did_last.take().is_some_and(|since| since.elapsed() < WRITES_ITS_SUM))
    }

    fn is_unread(&self) -> bool {
        self.moving.is_some() && (self.now.items.is_empty() || self.passed.is_unread())
    }

    /// Moves by a page. The phone says itself when a list has ended; where it knows no list, a finger may still move
    /// the page if `may_drag`.
    pub(super) async fn scroll(&mut self, direction: Direction, may_drag: bool) -> Result<bool, Stop> {
        self.move_on().await?;
        let before = self.now.clone();
        let act = if direction == Direction::Down { Act::PageDown } else { Act::PageUp };
        if let Some(anchor) = watch::anchor(&self.now)
            && self.act_seen(anchor, act, QUIET_SCROLL).await?
            && self.stir(QUIET_SCROLL).await?
        {
            self.has_moved(&before);
            return Ok(true);
        }
        if !may_drag {
            return Ok(false);
        }
        let (start, end) = watch::finger(&self.now, direction);
        self.phone.slide(start, end).await?;
        let has_moved = self.stir(QUIET_SCROLL).await?;
        if has_moved {
            self.has_moved(&before);
        }
        Ok(has_moved)
    }

    /// Before the page is moved: what it costs may stand on the part that goes out of sight.
    async fn move_on(&mut self) -> Result<(), Stop> {
        let is_hurried = self.read_what_came().await?;
        self.turn_page();
        self.passed = std::mem::take(&mut self.passed).scrolled(&self.now, &[], is_hurried);
        Ok(())
    }

    fn has_moved(&mut self, before: &Screen) {
        self.out = screen::out_of_sight(&self.out, before, &self.now);
        self.steps.push(Step::Scrolled);
    }

    /// With what came of the last press. On another page nothing of the one before can be reached any more.
    pub(super) fn turn_page(&mut self) {
        let is_unread = self.passed.is_unread();
        self.passed = std::mem::take(&mut self.passed).turned(&self.now);
        if is_unread && self.passed.is_fresh {
            self.out.clear();
            self.end = None;
        }
    }

    /// Before something is pressed.
    pub(super) fn leave_page(&mut self) {
        self.turn_page();
        self.passed = std::mem::take(&mut self.passed).pressed(&self.now);
    }

    /// Has the phone bring back what is out of sight on this page, which takes it a tenth of the time of one screen: 0.06 to 0.16 s in Safari and in Ayarlar against 0.7 to
    /// 1.5 s (on the phone 2026-12-30). False if nothing came.
    pub(super) async fn bring(&mut self, object: ObjectRef) -> Result<bool, Stop> {
        self.move_on().await?;
        let before = self.now.clone();
        let has_moved = match self.act_seen(object, Act::ScrollToVisible, QUIET_SCROLL).await {
            Ok(did) => did && self.stir(QUIET_SCROLL).await?,
            // a page that was written anew has other things on it, whatever they are called
            Err(Stop::Refused(_)) => {
                self.out.clear();
                false
            }
            Err(stop) => return Err(stop),
        };
        if has_moved {
            self.has_moved(&before);
        }
        Ok(has_moved)
    }

    /// Goes on page by page and returns all that stands there and was not seen yet, without anybody thinking in between.
    pub(super) async fn read_on(&mut self, direction: Direction, pages: usize) -> Result<Next, Stop> {
        let is_seen = !self.is_unseen;
        let start = tokio::time::Instant::now();
        // whoever has just seen it come to rest has read it
        let is_read = self.is_unread() && self.rest().await?;
        let is_hurried = self.read_what_came().await?;
        if !is_read {
            self.rest().await?;
        }
        tracing::info!(rest_ms = start.elapsed().as_millis() as u64, "read from here");
        // of a page that was seen, only what was cut is still to be given, and not again what the last reading gave whole
        let here = if is_seen { screen::cut_lines(&self.now).into_iter().filter(|line| !self.read_last.contains(line)).collect() } else { screen::lines(&self.now) };
        self.turn_page();
        let end = self.end.take().filter(|(way, _)| *way == direction).map(|(_, end)| end);
        let read = match self.phone.read_on(self.task.words, self.now.clone(), direction, pages.min(MOST_PAGES), pages.max(MOST_PAGES) * READ_OF_A_SCREEN, end).await {
            Ok(pages) => pages,
            // a reader that is stuck is replaced, as wherever a page is read
            Err(PhoneError::Ax(_)) => {
                self.phone.reopen_eyes().await?;
                return refuse("the page could not be read on; look and try again");
            }
            Err(error) => return Err(error.into()),
        };
        if read.untold == Untold::Texts {
            return self.picture_what_is_not_told(direction, pages).await;
        }
        self.steps.push(Step::Scrolled);
        self.went_by(&read, is_hurried);
        // what lies over the page is not read by this
        self.read_at = (read.is_still && self.panel.is_none()).then(Instant::now);
        let Pages { found, is_all, has_gap, end, untold, .. } = read;
        self.read_last = [here.as_slice(), found.as_slice()].concat();
        self.end = end.map(|end| (direction, end));
        let found = if direction == Direction::Down { [here, found].concat() } else { [found, here].concat() };
        if found.is_empty() {
            return refuse("there is nothing more in that direction");
        }
        let what = if is_seen { ", without what you saw whole before" } else { "" };
        // told only that there may be more, one of five answers was that nothing is there
        let back = if direction == Direction::Down { "up" } else { "down" };
        let gap = if has_gap { format!(" The page went on by more than a screen at least once, so something between may be missing; if it matters, read {back} and then this way again.") } else { String::new() };
        let further = pages.max(5);
        let rest = match direction {
            _ if is_all => "That is all there is.".to_owned(),
            _ if self.end.is_some() => {
                let (edge, way) = if direction == Direction::Down { ("end", "down") } else { ("top", "up") };
                format!("That is the page to its {edge}. Only a list may load more there: if what you look for is missing in one, or nothing of it may be missing, your next line is read {way} {further}.")
            }
            Direction::Up => format!("This is not all of it. If what you look for is not here, your only line now is read up {further}."),
            Direction::Down => format!("This is not all of it. If what you look for is not here, your only line now is read down {further}."),
        };
        let empty = if untold == Untold::Stretch { " More than a screen of it has nothing on it that can be read: a large picture, or a text that this page keeps back. If that matters, picture down 10 shows it." } else { "" };
        Ok(Next::Read(format!("this stands there, from top to bottom{what}:\n<read>\n{}\n</read>\n{rest}{gap}{empty}", prompt::disarm(&found.join("\n")))))
    }

    /// Where a page keeps its texts back they are told nowhere, so pictures of it come in place of them, without another thought.
    async fn picture_what_is_not_told(&mut self, direction: Direction, screens: usize) -> Result<Next, Stop> {
        const KEPT_BACK: &str = "This page keeps its texts from being read, also those that are on the screen: a list of it has at most the names of its buttons.";
        if direction == Direction::Up {
            return refuse(format!("{KEPT_BACK} Write scroll top and then picture down 10"));
        }
        match self.picture_on(screens.min(MOST_PAGES)).await? {
            Next::Pictured { pictures, text } => Ok(Next::Pictured { pictures, text: format!("{KEPT_BACK} So these are pictures of it: {text} Go on with picture down 10 and never with read down. What you see in them can be pressed by its name.") }),
            other => Ok(other),
        }
    }

    /// Keeps of what came by whatever a press, a yes or a number may depend on.
    fn went_by(&mut self, read: &Pages, is_hurried: bool) {
        self.passed = std::mem::take(&mut self.passed).scrolled(&self.now, &read.found, is_hurried);
        if read.has_gap {
            self.passed = std::mem::take(&mut self.passed).skipped();
        }
        self.is_unseen |= !screen::reads_the_same(&self.now, &read.now);
        let all = Screen { items: [read.left.as_slice(), &self.now.items].concat(), ..Screen::default() };
        self.out = screen::out_of_sight(&self.out, &all, &read.now);
        self.now = read.now.clone();
        self.task.numbers.note(&self.now.numbers);
    }

    /// Learns what stands further down or up on a page of the web, of which whoever thinks is told nothing. Nothing on the screen moves.
    pub(super) async fn look_beyond(&mut self, direction: Direction) -> Result<Pages, Stop> {
        let is_hurried = self.read_what_came().await?;
        self.turn_page();
        let read = match self.phone.read_on(self.task.words, self.now.clone(), direction, 0, MOST_LOOKED_THROUGH, None).await {
            Ok(read) => read,
            // whoever looks for something there scrolls for it then
            Err(PhoneError::Ax(_)) => return Ok(Pages::default()),
            Err(error) => return Err(error.into()),
        };
        self.went_by(&read, is_hurried);
        Ok(read)
    }

    /// A picture of this screen and of each one below it, without anybody thinking in between: for what stands in no list, such as a
    /// scanned document. The list cannot say there whether the page moved, so the pictures do.
    pub(super) async fn picture_on(&mut self, screens: usize) -> Result<Next, Stop> {
        let mut pictures: Vec<Vec<u8>> = Vec::new();
        self.rest().await?;
        let end = loop {
            // each screen for itself: what must not be seen may stand further down
            let hidden = if self.now.has_secret { Some(NO_PICTURE) } else { self.now.has_masked_number.then_some(NO_PICTURE_OF_NUMBER) };
            if let Some(why) = hidden {
                break why;
            }
            if *self.task.stopped.borrow() {
                return Ok(Next::Line);
            }
            // the finger and not a scroll of the list: the list may stay the same while the page moves, and then both would move it
            let (start, end) = watch::long_finger(&self.now);
            // it goes while the picture still comes, but not below the last one
            let is_last = pictures.len() == screens;
            let taken = if is_last { self.phone.picture().await.map(|picture| (picture, None)) } else { self.phone.picture_and_slide(start, end).await };
            let (picture, moved) = match taken {
                Ok(taken) => taken,
                Err(PhoneError::OutOfReach) => return Err(PhoneError::OutOfReach.into()),
                Err(error) => {
                    tracing::warn!(%error, "no picture");
                    break PICTURE_FAILED;
                }
            };
            if moved.is_some() {
                self.goes_by().await?;
            }
            if let Some(last) = pictures.last() {
                if picture::is_same(last, &picture).map_err(PhoneError::from)? {
                    if moved.is_some() {
                        // it was pushed against its end, and whoever reads it next waits until it has come back
                        self.moving = Some(Moving { from: self.now.clone(), since: Instant::now(), awaited: None });
                    }
                    break "There is nothing more below the last one.";
                }
                self.steps.push(Step::Scrolled);
            }
            pictures.push(picture);
            if pictures.len() > screens {
                break "The page may go on: for more, your only line now is picture down 10.";
            }
            // his stop is heard before the next screen, and not only after the last
            if *self.task.stopped.borrow() {
                return Ok(Next::Line);
            }
            match moved {
                Some(moved) => moved?,
                None => {
                    self.goes_by().await?;
                    self.phone.slide(start, end).await?;
                }
            }
            self.stir(QUIET_SCROLL).await?;
            self.rest().await?;
        };
        if pictures.is_empty() {
            return refuse(end);
        }
        let text = format!("{} pictures come with this, of one screen after the other from the top one down. They overlap, so what stands on two of them is there once. {end}", pictures.len());
        Ok(Next::Pictured { pictures, text })
    }

    /// Keeps what stood on a screen that a finger moves away.
    async fn goes_by(&mut self) -> Result<(), Stop> {
        let is_hurried = self.read_what_came().await?;
        self.passed = std::mem::take(&mut self.passed).scrolled(&self.now, &[], is_hurried);
        Ok(())
    }

    pub(super) async fn back(&mut self) -> Result<bool, Stop> {
        let (before, since) = (self.now.clone(), Instant::now());
        let has_moved = self.go_back().await?;
        if has_moved {
            // often only a sheet closes, and it is still the page whose sum was scrolled away
            (self.passed, self.did_last) = (std::mem::take(&mut self.passed).pressed(&before), Some(since));
        }
        Ok(has_moved)
    }

    async fn go_back(&mut self) -> Result<bool, Stop> {
        if self.moving.is_some() {
            self.rest().await?;
        }
        self.steps.push(Step::Turned);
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
