//! Pressing, holding, touching and setting things. Whatever cannot be undone is pressed once.

use std::time::Duration;

use tokio::time::Instant;

use super::permit::Pressed;
use super::{ARRIVAL, Agent, Next, PATIENCE, QUIET, Stop, doubt, miss, refuse};
use crate::ax::{self, Act, AxError, ObjectRef};
use crate::core::action::{Aim, Direction};
use crate::core::atlas::Step;
use crate::core::guard::{self, Risk};
use crate::core::ledger::State;
use crate::core::screen::{self, Item, Role, Screen, has_reached};
use crate::core::signin;
use crate::core::stakes;
use crate::core::words::fold;
use crate::language::{Both, both};
use crate::phone::{PhoneError, Spot};
use crate::ports::{Device, Mind};

const QUIET_PICTURE: Duration = Duration::from_millis(120);
/// So long after a page came it may still write what it costs.
pub(super) const WRITES_ITS_SUM: Duration = Duration::from_millis(1500);
/// So often a page that is still loading is waited for.
const MOST_WAITS: usize = 2;
/// So long an open list is gone through for a choice. One of all countries has 250.
const LONGEST_LIST: Duration = Duration::from_secs(10);
/// So many choices are told where the one that was meant is not among them.
const MOST_NAMED: usize = 40;
const SENDS: Both = both("Gönder", "Send");

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Presses what a line speaks of, whatever that takes.
    pub(super) async fn tap(&mut self, aim: &Aim, seen: &Screen, may_go_back: bool) -> Result<Next, Stop> {
        let item = self.locate(aim, seen, may_go_back).await?;
        if let Some(offer) = self.offer_behind(&item) {
            self.sign_in(&item, &offer).await?;
            // whatever stands on the page now, nobody may go on without having seen it
            return Ok(Next::Show { picture: false });
        }
        // the heading of a page: the way leads through a page that is open already
        if item.role != Role::Title {
            self.press(&item).await?;
        }
        Ok(Next::Line)
    }

    /// Presses without a finger, which cannot miss. A few controls only listen to real touches; those get one when the
    /// model insists after it was told that nothing happened. Nothing is ever pressed twice by itself.
    pub(super) async fn press(&mut self, item: &Item) -> Result<(), Stop> {
        self.may_press(item)?;
        self.let_written_page_leave().await;
        self.wait_for_what_it_confirms(stakes::name_of(item)).await?;
        self.task.book.passes(&self.now);
        self.survey();
        let on_map = self.touched_on_map(item);
        let risk = self.risk_after_a_break(self.risk_of(item), &item.label);
        let is_repeated = self.unmoved.take() == Some((item.role, item.label.clone()));
        if is_repeated && risk.is_some() {
            return refuse("it was pressed already; look what came of it");
        }
        let risk = self.consent(risk, shown(item), Some(Pressed::on(item))).await?;
        if is_repeated {
            self.remember(risk);
            let touched = self.phone.touch(self.spot(item), Duration::ZERO).await;
            self.surely(risk, touched)?;
        } else {
            self.act_once(item.object, risk).await?;
        }
        self.steps.push(Step::Pressed(on_map));
        self.leave_trail(item);
        if self.stir(QUIET).await? || item.role.takes_value() || item.role.takes_text() || item.is_selected {
            return Ok(());
        }
        self.unmoved = Some((item.role, item.label.clone()));
        doubt("nothing changed on the screen; tap it once more only if you are sure that it is the right thing")
    }

    /// The same rules as for pressing: many things happen on a long press, too.
    pub(super) async fn hold(&mut self, item: &Item) -> Result<(), Stop> {
        self.may_press(item)?;
        if self.offer_behind(item).is_some() {
            return refuse("iOS signs in with this; tap it");
        }
        self.wait_for_what_it_confirms(stakes::name_of(item)).await?;
        self.task.book.passes(&self.now);
        let risk = self.risk_after_a_break(self.risk_of(item), &item.label);
        let risk = self.consent(risk, shown(item), Some(Pressed::on(item))).await?;
        self.remember(risk);
        self.steps.push(Step::Turned);
        let held = self.phone.touch(self.spot(item), Duration::from_millis(700)).await;
        self.surely(risk, held)?;
        self.leave_trail(item);
        self.stir(QUIET).await?;
        Ok(())
    }

    /// The sum often comes later than the button under it.
    async fn wait_for_what_it_confirms(&mut self, name: &str) -> Result<(), Stop> {
        if !stakes::confirms(name) && !stakes::pays(name) {
            return Ok(());
        }
        let start = Instant::now();
        while self.now.is_loading && start.elapsed() < ARRIVAL {
            self.now = self.glance_on(ARRIVAL.saturating_sub(start.elapsed())).await?;
        }
        if !stakes::is_grave(name) || stakes::of(name, None, &self.now).is_some_and(|stakes| stakes.is_money) {
            return Ok(());
        }
        if self.is_unfinished(name) {
            self.unfinished += 1;
            // some pages never stop: then whoever judges is told so
            if self.unfinished > MOST_WAITS {
                return Ok(());
            }
            // the menu of a bank says no sum, however long anybody waits
            if stakes::may_only_open(name) {
                return Ok(());
            }
            return refuse("the page is still loading and does not say yet what this confirms, so this press did not happen: look again and press it once the page is there");
        }
        // some pages write the sum a moment later, and nothing on them says that they are still loading
        if let Some(moving) = &self.moving {
            let left = WRITES_ITS_SUM.saturating_sub(moving.since.elapsed());
            if !left.is_zero() {
                tokio::time::sleep(left).await;
                self.now = self.glance().await?;
            }
        }
        Ok(())
    }

    pub(super) fn may_press(&self, item: &Item) -> Result<(), Stop> {
        if !self.task.limits.allow_pressing(item.role) {
            return refuse("refused by the phone: this session may only look");
        }
        if !item.is_enabled {
            return refuse(format!("\"{}\" is disabled", item.label));
        }
        if self.now.has_secret && guard::shows_a_secret(&item.label) {
            return refuse("what is hidden there stays hidden");
        }
        Ok(())
    }

    pub(super) fn leave_trail(&mut self, item: &Item) {
        self.trail.push(shown(item).to_owned());
        let surplus = self.trail.len().saturating_sub(4);
        self.trail.drain(..surplus);
    }

    /// Presses something that may not be pressed twice. It counts as pressed from before the phone was told, because an
    /// answer can get lost; only if the thing was gone nothing happened for sure.
    pub(super) async fn act_once(&mut self, object: ObjectRef, risk: Option<Risk>) -> Result<(), Stop> {
        let before = self.record.clone();
        let written = risk.map(|_| std::mem::take(&mut self.written));
        self.remember(risk);
        // what cannot be undone is written down as soon as it is known to be done, and nobody looks before that
        let done = if risk.is_some() { ax::act(self.phone.eyes(), object, Act::Press).await } else { self.act_and_look(object, Act::Press, QUIET).await };
        if let Some(written) = written {
            self.written = written_after_press(written, &done);
        }
        match done {
            Ok(_) => {
                self.task.book.took()?;
                self.settle(risk, State::Pressed)
            }
            Err(AxError::Refused { .. }) => {
                self.record = before;
                self.settle(risk, State::Absent)?;
                // what cannot be undone is not looked for and pressed again by itself
                if risk.is_some() { refuse("it is gone") } else { miss(object) }
            }
            Err(AxError::Closed | AxError::Timeout(_)) => {
                self.steps.push(Step::Turned);
                self.settle(risk, State::Unknown)?;
                self.phone.reopen_eyes().await?;
                doubt("the phone did not say whether it worked; look what came of it and do not press it again before you know")
            }
            Err(error) => {
                self.settle(risk, State::Unknown)?;
                Err(error.into())
            }
        }
    }

    /// What was told the phone in one step: without an answer that it was done nobody knows whether it was, and it is not done again before somebody has looked.
    pub(super) fn surely<T>(&mut self, risk: Option<Risk>, done: Result<T, PhoneError>) -> Result<T, Stop> {
        self.settle(risk, if done.is_ok() { State::Pressed } else { State::Unknown })?;
        Ok(done?)
    }

    /// The page that came of it is kept for `stir`, which has to come next.
    async fn act_and_look(&mut self, object: ObjectRef, act: Act, quiet: Duration) -> Result<bool, AxError> {
        self.early = None;
        if self.panel.is_some() {
            return ax::act(self.phone.eyes(), object, act).await;
        }
        let since = Instant::now();
        let (did, looked) = self.phone.act(object, act, self.task.words, &self.now, quiet).await?;
        self.early = looked.map(|looked| (since, looked));
        Ok(did)
    }

    pub(super) async fn act(&mut self, object: ObjectRef, act: Act) -> Result<bool, Stop> {
        let done = ax::act(self.phone.eyes(), object, act).await;
        self.did(object, done).await
    }

    /// For whoever looks right afterwards what came of it, with `stir(quiet)`.
    pub(super) async fn act_seen(&mut self, object: ObjectRef, act: Act, quiet: Duration) -> Result<bool, Stop> {
        let done = self.act_and_look(object, act, quiet).await;
        self.did(object, done).await
    }

    async fn did<T>(&mut self, object: ObjectRef, done: Result<T, AxError>) -> Result<T, Stop> {
        match done {
            Ok(did) => Ok(did),
            Err(AxError::Refused { .. }) => miss(object),
            Err(AxError::Closed | AxError::Timeout(_)) => {
                self.phone.reopen_eyes().await?;
                doubt("the phone did not say whether it worked; look what came of it")
            }
            Err(error) => Err(error.into()),
        }
    }

    pub(super) async fn set(&mut self, item: &Item, value: &str) -> Result<(), Stop> {
        self.may_change()?;
        // a list of a web page on which nothing was chosen yet says nothing of itself
        if item.role == Role::Button && (!item.value.is_empty() || item.is_web) {
            return self.choose(item, value).await;
        }
        if !item.role.takes_value() {
            return refuse(format!("a {} has no value to set; tap it instead", item.role.name()));
        }
        if has_reached(&item.value, value) {
            return Ok(());
        }
        self.has_changed_something = true;
        if item.role == Role::Switch {
            self.switched.push((item.label.clone(), value.to_owned()));
            return self.press(item).await;
        }
        let name = stakes::name_of(item);
        let slid = self.risk_of_slide(item);
        if !stakes::is_grave(name) && slid.is_none() {
            return self.turn(item, value).await;
        }
        self.wait_for_what_it_confirms(name).await?;
        self.task.book.passes(&self.now);
        let risk = guard::risk_of_stakes(name, Some(item.object), &self.now).or(slid).or_else(|| self.risk_after_a_break(None, name));
        let risk = self.consent(risk, shown(item), Some(Pressed::on(item))).await?;
        self.remember(risk);
        let turned = self.turn(item, value).await;
        self.settle(risk, if turned.is_ok() { State::Pressed } else { State::Unknown })?;
        turned
    }

    /// A button that shows what is chosen opens a list of what there is: a menu of iOS, or a choice on a page of the web. Both presses go by the same rules as any other.
    async fn choose(&mut self, item: &Item, choice: &str) -> Result<(), Stop> {
        if fold(item.full_value()) == fold(choice) {
            return Ok(());
        }
        let before = self.now.clone();
        self.press(item).await?;
        let start = Instant::now();
        let mut listed = loop {
            let listed = came(&before, &self.now);
            if let Some(chosen) = chosen(&listed, choice) {
                return self.press(chosen).await;
            }
            // a list that is there and stands still gets no other choices
            if !listed.is_empty() || start.elapsed() >= PATIENCE {
                break listed;
            }
            self.now = self.glance_on(PATIENCE.saturating_sub(start.elapsed())).await?;
        };
        // one of all countries is longer than the screen and opens where the last choice is. A finger on the bar above would close it, so it goes up page by page
        for direction in [Direction::Down, Direction::Up] {
            while !listed.is_empty() && start.elapsed() < LONGEST_LIST && self.scroll(direction, false).await? {
                let seen = came(&before, &self.now);
                if let Some(chosen) = chosen(&seen, choice) {
                    return self.press(chosen).await;
                }
                listed.extend(seen.into_iter().filter(|item| listed.iter().all(|known| known.label != item.label)).collect::<Vec<_>>());
            }
        }
        // of very many only those that share a word with it are worth reading
        let is_like = |item: &&Item| listed.len() <= MOST_NAMED || fold(choice).split_whitespace().any(|word| word.len() > 2 && fold(&item.label).contains(word));
        let names: Vec<String> = listed.iter().filter(is_like).take(MOST_NAMED).map(|item| format!("\"{}\"", item.label)).collect();
        refuse(format!("\"{}\" is open now and has no \"{choice}\", only: {}. Tap the one that is meant", item.label, names.join(", ")))
    }

    /// What it may be to draw this aside: "Kaydırarak onayla", "Slide to pay", or one without a name where the page says what is to be paid. The wheels on
    /// which a time or a month is chosen have no name either, so there it has to stand beside them that something is drawn aside.
    fn risk_of_slide(&self, item: &Item) -> Option<Risk> {
        let name = stakes::name_of(item);
        match () {
            () if !item.role.takes_value() || item.role == Role::Switch => None,
            () if item.full_label().trim().is_empty() => {
                let is_told = || self.now.items.iter().any(|item| item.role.is_passive() && stakes::is_slid(item.full_label()));
                ((item.role == Role::Slider || is_told()) && self.may_take_a_total()).then_some(Risk::Pay)
            }
            () if stakes::is_slid(name) => guard::risk_of_control(name, &self.now).or_else(|| self.may_take_a_total().then_some(Risk::Pay)),
            () => guard::risk_of_control(name, &self.now).filter(|risk| *risk == Risk::Delete || stakes::is_grave(name)),
        }
    }

    /// Whether something that says nothing of itself may pay: the page says what is to be paid, or did before it was scrolled away.
    fn may_take_a_total(&self) -> bool {
        stakes::beside_a_total("", None, &self.now).is_some() || !self.passed.taken_by("", true, &self.now).is_empty()
    }

    fn risk_of(&self, item: &Item) -> Option<Risk> {
        self.risk_of_slide(item).or_else(|| guard::risk_of_item(item, &self.now))
    }

    async fn turn(&mut self, item: &Item, value: &str) -> Result<(), Stop> {
        self.passed = std::mem::take(&mut self.passed).pressed(&self.now);
        let turned = self.phone.turn(item.object, &item.value, value).await;
        let now = self.did(item.object, turned).await?;
        if !has_reached(&now, value) {
            return doubt(format!("it stopped at {now}"));
        }
        self.is_unseen = true;
        self.now = self.glance().await?;
        Ok(())
    }

    /// Return sends, orders or searches, depending on what the key says.
    pub(super) async fn enter(&mut self) -> Result<(), Stop> {
        self.may_change()?;
        self.now = self.glance().await?;
        // in a search field Return searches, whatever stands on the key
        let is_search = self.now.items.iter().any(|item| item.is_focused && item.role == Role::Search);
        let label = self.now.return_key.clone().unwrap_or_default();
        self.wait_for_what_it_confirms(&label).await?;
        let risk = if is_search { None } else { self.risk_after_a_break(guard::risk_of_control(&label, &self.now), &label) };
        // a key without a name sends what the page is for
        let name = if label.is_empty() && !is_search && stakes::of(SENDS.now(), None, &self.now).is_some() { SENDS.now() } else { label.as_str() };
        let risk = self.consent(risk, &label, (!name.is_empty()).then_some(Pressed { name, object: None })).await?;
        self.steps.push(Step::Turned);
        match self.now.return_object {
            Some(key) => self.act_once(key, risk).await?,
            None => {
                self.remember(risk);
                let pressed = self.phone.press_return().await;
                self.surely(risk, pressed)?;
            }
        }
        self.stir(QUIET).await?;
        Ok(())
    }

    /// A place on the last picture. If the list knows what is there, its name decides whether that is allowed.
    pub(super) async fn touch(&mut self, x: u32, y: u32) -> Result<(), Stop> {
        self.may_change()?;
        if signin::offer(&self.now).is_some() {
            return refuse("iOS offers to sign in here; tap its button by its name");
        }
        let spot = Spot { x: f64::from(x) / 1000.0, y: f64::from(y) / 1000.0 };
        let point = (spot.x * self.now.frame.width, spot.y * self.now.frame.height);
        // a word or a picture that lies over a button is not what the finger presses
        let lies_there = |screen: &Screen| {
            let there = || screen.items.iter().filter(|item| item.frame.contains(point));
            there().rfind(|item| !item.role.is_passive()).or_else(|| there().next_back()).cloned()
        };
        let aimed_at = lies_there(&self.now).map(|item| stakes::name_of(&item).to_owned()).unwrap_or_default();
        self.wait_for_what_it_confirms(&aimed_at).await?;
        let found = lies_there(&self.now);
        let name = found.as_ref().map(|item| stakes::name_of(item).to_owned()).unwrap_or_default();
        if name != aimed_at {
            return refuse("something else stands at this place now; look again");
        }
        let label = found.as_ref().map(|item| item.label.clone()).unwrap_or_default();
        let known = match &found {
            // the same as for a press, so that no finger does what a press may not
            Some(item) => {
                self.may_press(item)?;
                self.risk_of(item)
            }
            None => guard::risk_of_control("", &self.now),
        };
        // what the list does not know may be the button that pays, and so may a picture that is all the list knows of it
        let named = found.as_ref().filter(|item| known.is_some() || !item.role.is_passive());
        let known = known.or_else(|| (named.is_none() && self.may_take_a_total()).then_some(Risk::Pay));
        let risk = self.risk_after_a_break(known, &label);
        let risk = self.consent(risk, &label, Some(named.map_or(Pressed { name: "", object: None }, Pressed::on))).await?;
        self.remember(risk);
        self.steps.push(Step::Turned);
        let touched = self.phone.touch(spot, Duration::ZERO).await;
        self.surely(risk, touched)?;
        // pages that need a picture often show no change to those who only read
        self.stir(QUIET_PICTURE).await?;
        Ok(())
    }
}

/// What can be pressed now and was not there before.
fn came(before: &Screen, now: &Screen) -> Vec<Item> {
    now.items.iter().filter(|item| !item.role.is_passive() && before.items.iter().all(|old| old.object != item.object)).cloned().collect()
}

/// "Vagon 5" is "Vagon 5, sessiz" where no other choice begins so.
fn chosen<'a>(listed: &'a [Item], choice: &str) -> Option<&'a Item> {
    let mut beginning = listed.iter().filter(|item| item.label.split_once(',').is_some_and(|(name, _)| fold(name) == fold(choice)));
    listed.iter().find(|item| screen::is_named(item, choice)).or_else(|| beginning.next().filter(|_| beginning.next().is_none()))
}

/// What he reads of a control.
fn shown(item: &Item) -> &str {
    if item.label.is_empty() { &item.value } else { &item.label }
}

/// A definite refusal did not use what was written. Every other outcome may have used it.
fn written_after_press(written: Vec<String>, done: &Result<bool, AxError>) -> Vec<String> {
    match done {
        Err(AxError::Refused { .. }) => written,
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_press_that_surely_did_not_happen_keeps_what_was_written() {
        let written = || vec!["Fixture title".to_owned(), "Örnek metin".to_owned()];
        assert_eq!(written_after_press(written(), &Err(AxError::Refused { kind: 0, error: 0 })), written());
        for done in [Ok(true), Ok(false), Err(AxError::Closed), Err(AxError::Timeout(0)), Err(AxError::Archive(String::new()))] {
            assert!(written_after_press(written(), &done).is_empty());
        }
    }
}
