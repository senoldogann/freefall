//! The page as it is now: reading it, waiting for it to change or to come to rest, and what it proves.

use std::time::Duration;

use tokio::time::Instant;

use super::locate::{QUIET_IN_PLACE, was_chosen};
use super::{ARRIVAL, Agent, AgentError, Moving, Next, Outcome, PATIENCE, QUIET, Stop, refuse};
use crate::ax::{AxError, ObjectRef};
use crate::core::action::Direction;
use crate::core::atlas::Step;
use crate::core::guard;
use crate::core::proof::{self, Rejection, finds_nothing};
use crate::core::screen::{self, Found, Item, Role, Screen, has_reached};
use crate::core::words::fold;
use crate::ports::{Device, Mind};
use crate::watch::{Looked, Wait};

/// So long after somebody was led away from a page he wrote on, that page is still leaving. iOS lets no finger press anything
/// meanwhile, but we can: a new note that was opened after 450 ms took no text any more, after 700 ms it did (2026-12-25).
/// Nothing is waited for once a page of the web has made way (`has_made_way`).
const WRITTEN_PAGE_LEAVES: Duration = Duration::from_millis(750);

/// So long a page that is not there yet is waited for before the model is asked again, which takes about two seconds itself. In 20 long requests on the
/// phone 20 of 445 thoughts said no more than to wait, 54 s in all (log of 2026-12-27 to 29).
const LONGEST_ARRIVAL: Duration = Duration::from_secs(4);

/// So long a page that was read on until it held still, or on which a text has just arrived, counts as the one that is there. Reading it once more took 0.19 s (57 times in the
/// log of December 2026).
pub(super) const JUST_READ: Duration = Duration::from_millis(100);

const LONGEST_SETTLE: Duration = Duration::from_millis(1800);

/// So long the phone waits by itself before it shows what it has. Whether a page is still sliding or a name has come is known only here.
const LONGEST_LOOK: Duration = Duration::from_millis(400);
/// The page that a link leads to is waited for so long while Safari shows that it is on its way.
const LONGEST_WAY: Duration = Duration::from_secs(6);

/// Keeps every letter as it is written.
const NOTES: &str = "com.apple.mobilenotes";

/// Whether everything of `old` can still be read on `new`, next to more.
fn contains_page(new: &Screen, old: &Screen) -> bool {
    !old.items.is_empty() && new.items.len() > old.items.len() && old.items.iter().all(|item| new.items.iter().any(|other| other.label == item.label))
}

/// Whether the page of the web that was written on is gone already. A browser does not slide one page over another, so then there is nothing left to hit by
/// mistake. While anything of it can still be read, as behind "Sending", it is waited for like any other: without that, a form of three steps on one page sent
/// two of them empty and said it was done (browser phone, 2026-12-31). The heading has to be another one too, for a page that only draws itself anew.
fn has_made_way(old: &Screen, new: &Screen) -> bool {
    old.items.iter().any(|item| item.is_focused && item.is_web && item.role.takes_text()) && is_another_page(old, new)
}

/// Whether another page of the web is there, with nothing left of the old one.
pub(super) fn is_another_page(old: &Screen, new: &Screen) -> bool {
    guard::is_browser(&old.bundle_id) && headings(old) != headings(new) && !old.items.iter().filter(|item| item.is_web).any(|item| new.items.iter().any(|other| other.object == item.object))
}

/// Whether the page before is still there while Safari loads the one that a press has led to. If it was loading something already, nobody can tell.
fn is_leaving(old: &Screen, new: &Screen) -> bool {
    let has_stayed = |item: &Item| item.is_web && old.items.iter().any(|other| other.object == item.object);
    new.is_on_its_way && !old.is_on_its_way && new.items.iter().any(has_stayed)
}

/// Whether nothing is there yet of the page that a press has led to: the one before has stayed, or there is only the name of the next one.
fn is_still_to_come(old: &Screen, new: &Screen) -> bool {
    is_leaving(old, new) || new.is_on_its_way && new.is_loading
}

/// The value next to a name; some rows read "iOS Sürümü, 27.2" as one label.
pub(super) fn value_of(screen: &Screen, name: &str) -> Option<String> {
    let Found::One(item) = screen::find_to_read(name, screen) else { return None };
    if item.role == Role::Switch && ["0", "1"].contains(&item.value.as_str()) {
        return Some(if item.value == "1" { say!("Açık", "On") } else { say!("Kapalı", "Off") });
    }
    if !item.value.is_empty() {
        return Some(item.full_value().to_owned());
    }
    let rest = item.full_label().split_once(", ").filter(|(label, _)| fold(label) == fold(name)).map(|(_, rest)| rest.trim());
    rest.filter(|rest| !rest.is_empty()).map(str::to_owned)
}

fn headings(screen: &Screen) -> Vec<&str> {
    screen.items.iter().filter(|item| item.role == Role::Title).map(|item| item.label.as_str()).collect()
}

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// One reading of the screen, however long the phone needs to have something to show.
    pub(super) async fn glance(&mut self) -> Result<Screen, AgentError> {
        Ok(self.look(Wait::Not).await?.screen)
    }

    /// The next reading for somebody who looks until something is there, for `left` at most. Where every look is a long way it comes only
    /// when the page has changed.
    pub(super) async fn glance_on(&mut self, left: Duration) -> Result<Screen, AgentError> {
        Ok(self.look(Wait::ForChange(left.min(LONGEST_LOOK))).await?.screen)
    }

    async fn look(&mut self, wait: Wait) -> Result<Looked, AgentError> {
        let found = |screen: Screen| Looked { screen, is_still: false };
        if !self.phone.is_in_reach() {
            return Ok(found(Screen::default()));
        }
        let (start, mut has_reopened) = (Instant::now(), false);
        loop {
            let screen = match self.panel {
                Some(panel) => match self.phone.read_panel(&self.owner, panel).await {
                    // it has not come yet, or has gone by itself
                    Ok(None) if start.elapsed() < PATIENCE => continue,
                    Ok(None) => {
                        self.panel = None;
                        continue;
                    }
                    panel => panel.map(|panel| found(panel.unwrap_or_default())),
                },
                None => self.phone.look(&self.owner, &self.now, wait).await,
            };
            match screen {
                Ok(looked) => {
                    self.is_taken = false;
                    self.task.numbers.note(&looked.screen.numbers);
                    return Ok(looked);
                }
                Err(AxError::Taken) => {
                    self.is_taken = true;
                    return Ok(found(Screen::default()));
                }
                // an app that is just starting has nothing to show yet
                Err(AxError::Refused { .. }) if start.elapsed() < ARRIVAL => tokio::time::sleep(Duration::from_millis(30)).await,
                // a reader that is stuck is ended only after a while, and one new reader is always worth a try
                Err(AxError::Closed | AxError::Timeout(_)) if !has_reopened || start.elapsed() < ARRIVAL => {
                    has_reopened = true;
                    self.phone.reopen_eyes().await?;
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// Waits for the first sign that the last step did something, which it has `quiet` to give.
    pub(super) async fn stir(&mut self, quiet: Duration) -> Result<bool, AgentError> {
        // whoever did something may have looked already
        let (since, mut early) = self.early.take().map_or_else(|| (Instant::now(), None), |(since, looked)| (since, Some(looked)));
        loop {
            let (screen, is_over) = match early.take() {
                Some(looked) => {
                    self.task.numbers.note(&looked.screen.numbers);
                    (looked.screen, true)
                }
                None => (self.glance_on(quiet.saturating_sub(since.elapsed())).await?, false),
            };
            if !screen::reads_the_same(&screen, &self.now) {
                let is_writing = |screen: &Screen| screen.items.iter().any(|item| item.is_focused && item.role.takes_text() && item.role != Role::Search);
                // for a moment both pages can be read
                if is_writing(&self.now) && (!is_writing(&screen) || headings(&screen) != headings(&self.now)) && !has_made_way(&self.now, &screen) {
                    self.left_writing = Some(since);
                }
                let from = std::mem::replace(&mut self.now, screen);
                self.note(self.refused_since(&from))?;
                self.moving = Some(Moving { from, since, awaited: None, is_tick: false });
                self.is_unseen = true;
                return Ok(true);
            }
            if is_over || since.elapsed() > quiet {
                return Ok(false);
            }
        }
    }

    /// Waits until a page that comes piece by piece is there and holds still. False if nothing came.
    pub(super) async fn arrive(&mut self) -> Result<bool, AgentError> {
        let start = Instant::now();
        if !self.stir(LONGEST_ARRIVAL).await? {
            return Ok(false);
        }
        let mut still_since = Instant::now();
        while (self.now.is_loading || still_since.elapsed() < QUIET) && start.elapsed() < LONGEST_ARRIVAL {
            let next = self.glance_on(QUIET.saturating_sub(still_since.elapsed())).await?;
            let last = std::mem::replace(&mut self.now, next);
            if !screen::reads_the_same(&self.now, &last) {
                still_since = Instant::now();
            }
        }
        Ok(true)
    }

    /// Waits until the page is there that a press has led to. The one before was read after 0.26 s in its place, as "all there is", and what is called the same stands on both.
    pub(super) async fn let_it_come(&mut self) -> Result<(), Stop> {
        while let Some(moving) = self.moving.as_ref().filter(|moving| moving.since.elapsed() < LONGEST_WAY && is_still_to_come(&moving.from, &self.now)) {
            let left = LONGEST_WAY.saturating_sub(moving.since.elapsed()).min(LONGEST_LOOK);
            self.make_way()?;
            self.now = self.glance_on(left).await?;
        }
        Ok(())
    }

    /// Lets the page come to rest, for whoever has to read all of it. Returns whether it was seen to hold still.
    pub(super) async fn rest(&mut self) -> Result<bool, AgentError> {
        self.come_to_rest(QUIET).await
    }

    /// The same for whoever thinks and is told of it, which takes longer than any page may still slide. So one on which something was chosen is not held back: it was told 0.65 s after
    /// the press, however long it had held still. Whoever presses next without a thought goes by `rest`, for what he presses may be for good.
    pub(super) async fn rest_to_be_told(&mut self) -> Result<bool, AgentError> {
        self.come_to_rest(QUIET_IN_PLACE).await
    }

    /// `chosen`: so long after the press a page may still make way on which something was chosen.
    async fn come_to_rest(&mut self, chosen: Duration) -> Result<bool, AgentError> {
        let is_fresh = self.read_at.take().is_some_and(|at| at.elapsed() < JUST_READ);
        let Some(Moving { from, since, awaited, .. }) = self.moving.take() else {
            if !is_fresh {
                self.now = self.glance().await?;
            }
            // after a press for good nobody looks before this, and some apps think for longer than anybody waits for a page
            let refused: Vec<Rejection> = [&self.pressed_on, &self.came_from].into_iter().flatten().flat_map(|from| self.refused_since(from)).collect();
            self.note(refused)?;
            return Ok(is_fresh);
        };
        let start = Instant::now();
        // results come later than the page around them, so that this one holds still says nothing yet
        let wait = if awaited.is_some() { Wait::ForRest(LONGEST_LOOK) } else { Wait::ForRestSince(LONGEST_LOOK) };
        loop {
            let Looked { screen, is_still } = self.look(wait).await?;
            let last = std::mem::replace(&mut self.now, screen);
            let is_sliding = since.elapsed() < QUIET && contains_page(&self.now, &from) && (since.elapsed() < chosen || !was_chosen(&from, &self.now));
            let is_to_come = since.elapsed() < LONGEST_WAY && is_still_to_come(&from, &self.now);
            let is_there = !self.now.is_loading && !self.now.items.is_empty() && !is_to_come;
            let is_awaited = awaited.as_ref().is_some_and(|words| since.elapsed() < ARRIVAL && !screen::mentions(&self.now, words) && !(since.elapsed() > QUIET && finds_nothing(&self.now)));
            let is_at_rest = is_there && !is_sliding && !is_awaited && (is_still || screen::reads_much_the_same(&self.now, &last));
            let longest = match () {
                () if is_to_come => LONGEST_WAY,
                () if is_awaited => ARRIVAL,
                () => LONGEST_SETTLE,
            };
            if is_at_rest || start.elapsed() > longest {
                // an app may think for a while before it says no
                self.note(self.refused_since(&from))?;
                self.came_from = Some(from);
                return Ok(is_at_rest);
            }
        }
    }

    pub(super) fn await_results(&mut self, words: &str) {
        let from = self.moving.take().map_or_else(|| self.now.clone(), |moving| moving.from);
        self.moving = Some(Moving { from, since: Instant::now(), awaited: Some(words.to_owned()), is_tick: false });
        self.steps.push(Step::Found);
        self.is_unseen = true;
    }

    pub(super) async fn let_written_page_leave(&mut self) {
        if let Some(since) = self.left_writing.take() {
            tokio::time::sleep(WRITTEN_PAGE_LEAVES.saturating_sub(since.elapsed())).await;
        }
    }

    /// The heading of the page, often the person or thing it is about. `button`: what is about to be pressed.
    pub(super) fn heading(&self, button: Option<ObjectRef>) -> String {
        self.passed.heading(&self.now, self.moving.as_ref().map(|moving| &moving.from), button)
    }

    pub(super) async fn expect(&mut self, text: &str) -> Result<(), Stop> {
        let (wanted, start) = (fold(text), Instant::now());
        let patience = if self.moving.is_some() { ARRIVAL } else { PATIENCE };
        // The rest of the page is looked through once it could have answered, and once more before anybody gives up. But after a press that something may come of for good only what comes on the
        // screen shows that it worked: "Sent" may stand in a menu further up all the time
        let mut looks = if self.record.has_only_settings() { vec![patience, QUIET] } else { Vec::new() };
        loop {
            let items = self.now.items.iter().map(Item::text);
            let is_there = fold(&items.collect::<Vec<_>>().join(" . ")).contains(&wanted);
            // the same words may stand there from before, and what came of the press is seen a moment later
            if is_there && (start.elapsed() > QUIET || !self.is_old(text)) {
                return Ok(());
            }
            if !is_there && looks.last().is_some_and(|at| start.elapsed() > *at) {
                looks.pop();
                if self.stands_further_on(&wanted).await? {
                    return Ok(());
                }
                continue;
            }
            if !is_there && start.elapsed() > patience {
                return refuse(format!("\"{text}\" is not on the screen"));
            }
            let longest = if is_there { QUIET } else { looks.last().copied().unwrap_or(patience) };
            self.now = self.glance_on(longest.saturating_sub(start.elapsed())).await?;
        }
    }

    /// Whether this stands further up or down on a page of the web, and brings it up if it can be pressed. The number beside "Basket" stands at the top of a shop, and whoever had put something in
    /// further down waited 3 s for it and then had to think again (a shop in a simulator, 2026-12-31).
    async fn stands_further_on(&mut self, wanted: &str) -> Result<bool, Stop> {
        if !self.now.items.iter().any(|item| item.is_web) {
            return Ok(false);
        }
        for direction in [Direction::Up, Direction::Down] {
            if self.look_beyond(direction).await?.found.iter().any(|line| fold(line).contains(wanted)) {
                let there = self.out.iter().find(|item| fold(&item.text()).contains(wanted)).map(|item| item.object);
                if let Some(there) = there {
                    self.bring(there).await?;
                }
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the app says of this that it did not work, on the page on which something was just pressed. On another page it is only read.
    pub(super) fn is_refused(&self, text: &str) -> bool {
        let before = self.moving.as_ref().map(|moving| &moving.from).or(self.pressed_on.as_ref());
        before.is_some_and(|before| self.refused_since(before).iter().any(|refusal| fold(&refusal.said).contains(&fold(text))))
    }

    fn note(&mut self, refused: Vec<Rejection>) -> Result<(), AgentError> {
        if let Some(refusal) = refused.first().filter(|_| self.was_for_good) {
            self.failed = Some(refusal.said.clone());
            self.task.book.refused()?;
        }
        self.refusals.extend(refused);
        Ok(())
    }

    /// What the app says now that did not work, if this is still the page on which something was pressed.
    fn refused_since(&self, before: &Screen) -> Vec<Rejection> {
        if headings(before) != headings(&self.now) {
            return Vec::new();
        }
        let said = proof::failures(&self.now, &proof::new_words(before, &[]), &self.wrote());
        said.into_iter().map(|said| Rejection { said, offers: proof::offers(&self.now) }).collect()
    }

    /// What was written before the last press that something may come of for good, and since.
    pub(super) fn wrote(&self) -> Vec<String> {
        self.pressed_on.as_ref().map(proof::in_fields).unwrap_or_default().into_iter().chain(self.written.iter().cloned()).collect()
    }

    /// Whether a text stood there before the last press that something may come of for good, while what was written then still stands in its field.
    fn is_old(&self, text: &str) -> bool {
        let Some(before) = &self.pressed_on else { return false };
        let now = proof::in_fields(&self.now);
        proof::shows(before, text) && proof::in_fields(before).iter().any(|value| now.contains(value))
    }

    /// Whether a text on the screen shows that what was done has worked. One that stands only in the field it was written into may
    /// still wait to be sent or saved, except in a note, which has nothing to press for that. And the name of a switch stands there
    /// whether it has moved or not. What stood there before the press shows nothing either as long as nothing has left its field, nor does anything where the app says that it failed.
    pub(super) fn is_evident(&self, text: &str) -> bool {
        let is_open = || self.now.items.iter().any(|item| guard::may_finish(item, &self.now));
        let has_stayed = |(label, value): &(String, String)| self.now.items.iter().any(|item| item.role == Role::Switch && item.label == *label && !has_reached(&item.value, value));
        let before = self.pressed_on.as_ref().map(|before| proof::new_words(before, &[])).unwrap_or_default();
        let written = self.wrote();
        if self.is_old(text) || proof::says_it_failed(&self.now, &before, &written) {
            return false;
        }
        (proof::shows(&self.now, text) || self.now.bundle_id == NOTES || !is_open()) && !self.switched.iter().any(has_stayed)
    }

    /// Reads the answer off the screen without asking the model once more. If it cannot be told apart, the model looks.
    pub(super) async fn answer_value(&mut self, name: &str) -> Result<Next, Stop> {
        let start = Instant::now();
        loop {
            if let Some(value) = value_of(&self.now, name) {
                return Ok(Next::End(Outcome::Answer(value)));
            }
            if start.elapsed() > PATIENCE && !(start.elapsed() < PATIENCE * 6 && self.scroll(Direction::Down, false).await?) {
                return Ok(Next::Show { picture: false });
            }
            self.now = self.glance_on(PATIENCE.saturating_sub(start.elapsed())).await?;
        }
    }
}
