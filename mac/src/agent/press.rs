//! Pressing, holding, touching and setting things. Whatever cannot be undone is pressed once.

use std::time::Duration;

use tokio::time::Instant;

use super::page::JUST_READ;
use super::permit::Pressed;
use super::{ARRIVAL, Agent, Next, PATIENCE, QUIET, QUIET_SCROLL, Stop, doubt, miss, refuse};
use crate::ax::{self, Act, AxError, ObjectRef, traits};
use crate::core::action::{Aim, Direction};
use crate::core::atlas::Step;
use crate::core::calendar::is_moment;
use crate::core::guard::{self, Risk};
use crate::core::ledger::State;
use crate::core::screen::{self, Control, Item, Role, Screen, has_reached};
use crate::core::signin;
use crate::core::stakes;
use crate::core::words::fold;
use crate::language::{Both, both};
use crate::phone::{PhoneError, Spot};
use crate::ports::{Device, Mind};

const QUIET_PICTURE: Duration = Duration::from_millis(120);
/// Two taps at one place in less than about a third of a second are one double tap, and Safari enlarges a page for it that was not made for phones (webkit.org/blog/5610). Then every
/// place that is still to be touched is somewhere else. Apple does not name the time nor the distance, so both are a guess on the safe side.
const BETWEEN_TAPS: Duration = Duration::from_millis(400);
const ONE_PLACE: f64 = 60.0;
/// So long after a page came it may still write what it costs.
pub(super) const WRITES_ITS_SUM: Duration = Duration::from_millis(1500);
/// So often a page that is still loading is waited for.
const MOST_WAITS: usize = 2;
/// So long an open list is gone through for a choice. One of all countries has 250.
const LONGEST_LIST: Duration = Duration::from_secs(10);
/// One of no more rows is in sight as a whole. A longer one may go on where nobody sees it: under "United States" come its islands, too.
const WHOLE_LIST: usize = 6;
/// A list of less than these is not gone through by its order.
const FEWEST_ROWS: usize = 5;
/// So quickly a finger goes over a list that is to roll on.
const FLICK: Duration = Duration::from_millis(90);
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
        let item = &self.above_the_bar(item).await?;
        // A list of the web lies over its page, and once something is chosen that is there again, with all that was read of it further up and down, and with what it costs. As a new page it was
        // waited for: 0.9 s before each button at its end (an exam on the phone, 2026-12-31)
        let under = self.under_list.take();
        let page = (item.control == Some(Control::List)).then(|| (self.now.clone(), self.out.clone(), self.passed.clone()));
        self.press_there(item).await?;
        if let Some((page, out, passed)) = under.filter(|_| !item.is_web) {
            (self.out, self.passed) = (out, passed.pressed(&page));
        }
        self.under_list = page;
        Ok(())
    }

    async fn press_there(&mut self, item: &Item) -> Result<(), Stop> {
        self.let_written_page_leave().await;
        // an answer and a list take nothing by themselves, whatever they are called
        let may_confirm = !matches!(item.control, Some(Control::Answer | Control::List));
        if may_confirm {
            self.wait_for_what_it_confirms(stakes::name_of(item)).await?;
        }
        self.task.book.passes(&self.now);
        self.survey();
        let on_map = self.touched_on_map(item);
        let risk = if may_confirm { self.risk_after_a_break(self.risk_of(item), &item.label) } else { self.risk_of(item) };
        let is_repeated = self.unmoved.take() == Some((item.role, item.label.clone()));
        if is_repeated && risk.is_some() {
            return refuse("it was pressed already; look what came of it");
        }
        let risk = self.consent(risk, shown(item), may_confirm.then(|| Pressed::on(item))).await?;
        if is_repeated {
            self.remember(risk);
            let touched = self.phone.touch(self.spot(item), Duration::ZERO).await;
            self.surely(risk, touched)?;
        } else {
            self.act_once(item.object, risk).await?;
        }
        self.steps.push(Step::Pressed(on_map));
        self.leave_trail(item);
        if self.stir(QUIET).await? {
            return Ok(());
        }
        // Where a page is still loading nothing shows that another one is on its way: a link whose page took 1.2 s had "changed nothing" (a simulator with a slow server, 2026-12-31)
        if item.is_web && item.role == Role::Link && self.now.is_on_its_way && self.stir(ARRIVAL).await? {
            return Ok(());
        }
        // iOS loses such a press while the list before it is still closing. To open one twice does no harm
        if item.control == Some(Control::List) && self.act_seen(item.object, Act::Press, QUIET).await? && self.stir(QUIET).await? {
            return Ok(());
        }
        // a page that has written it anew just before knows nothing of the press
        if risk.is_none() && item.is_web && !ax::is_there(self.phone.eyes(), item.object).await? {
            return miss(item.object);
        }
        if item.role.takes_value() || item.role.takes_text() || item.is_selected {
            return Ok(());
        }
        // the number beside "Basket" stands at the top of a shop, and whoever is told that nothing changed puts the same thing in twice
        if item.is_web && risk.is_none() && self.has_changed_out_of_sight().await? {
            return Ok(());
        }
        self.unmoved = Some((item.role, item.label.clone()));
        let further_on = if item.is_web { ", and what stands further up or down may have: read that first" } else { "" };
        doubt(format!("nothing changed on the screen{further_on}; tap it once more only if you are sure that it is the right thing"))
    }

    /// Whether something that was seen further up or down on this page says something else now.
    async fn has_changed_out_of_sight(&mut self) -> Result<bool, Stop> {
        let known = self.out.clone();
        for direction in [Direction::Up, Direction::Down] {
            if !known.is_empty() {
                self.look_beyond(direction).await?;
            }
            if known.iter().any(|old| self.out.iter().any(|new| new.object == old.object && new.text() != old.text())) {
                return Ok(true);
            }
        }
        Ok(false)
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
        if risk.is_some() {
            // to a press on what a page has written anew iOS says yes, and nothing happens: it would count as done
            let is_there = ax::is_there(self.phone.eyes(), object).await;
            // he may have said stop meanwhile
            let may_go_on = self.make_way();
            if may_go_on.is_err() || !matches!(is_there, Ok(true)) {
                self.settle(risk, State::Absent)?;
            }
            may_go_on?;
            if !is_there? {
                return refuse("it is gone");
            }
        }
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
        if act == Act::Press {
            self.pressed.push(object);
        }
        self.did(object, done).await
    }

    pub(super) async fn did<T>(&mut self, object: ObjectRef, done: Result<T, AxError>) -> Result<T, Stop> {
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
        // a list of a web page on which nothing was chosen yet says nothing of itself. But whoever sets a button to 1 has taken it for a box, and "Add to basket" was pressed (2026-12-31)
        let is_taken_for_a_box = item.value.is_empty() && ["0", "1"].contains(&value.trim());
        if item.role == Role::Button && (!item.value.is_empty() || item.is_web) && !is_taken_for_a_box {
            return self.choose(item, value).await;
        }
        if !item.role.takes_value() {
            return refuse(format!("a {} has no value to set; tap it instead", item.role.name()));
        }
        if has_reached(&item.value, value) {
            return Ok(());
        }
        if item.control == Some(Control::Answer) && !has_reached("1", value) {
            return refuse("one of several answers cannot be taken back; choose another one instead");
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
        // before anybody looks what has opened for it
        let item = &self.above_the_bar(item).await?;
        let before = self.now.clone();
        if !(item.is_web && is_moment(choice)) {
            self.press(item).await?;
        } else if self.choose_moment(item, choice).await? {
            return Ok(());
        }
        let (mut start, mut is_pressed_again) = (Instant::now(), false);
        let mut listed = loop {
            let listed = offered(&before, &self.now);
            if let Some(chosen) = chosen(&listed, choice) {
                return self.press(chosen).await;
            }
            // a list that is there and stands still gets no other choices; one thing alone may be a bar that has come back
            if listed.len() > 1 {
                break listed;
            }
            // the field before it said that it has changed as the list was touched, and the page wrote both anew
            let again = list_like(item, &self.now).filter(|_| listed.is_empty() && !is_pressed_again).cloned();
            match again {
                // to open one twice does no harm
                Some(again) if again.object != item.object || start.elapsed() >= PATIENCE => {
                    self.press(&again).await?;
                    (start, is_pressed_again) = (Instant::now(), true);
                }
                _ if start.elapsed() < PATIENCE => self.now = self.glance_on(PATIENCE.saturating_sub(start.elapsed())).await?,
                _ => break listed,
            }
        };
        if listed.len() <= WHOLE_LIST {
            // nobody goes through one that is there as a whole: a finger that is moved over it chooses the line on which it is lifted
            self.rest().await?;
            listed = offered(&before, &self.now);
            if let Some(chosen) = chosen(&listed, choice) {
                return self.press(chosen).await;
            }
        }
        if listed.is_empty() {
            return doubt("no list has opened; look at what is there now");
        }
        // where a finger stays on the list: it says so itself only while it holds still
        let strip = strip_of(&listed, &self.now);
        let learn = |listed: &mut Vec<Item>, seen: Vec<Item>| listed.extend(seen.into_iter().filter(|item| listed.iter().all(|known| known.label != item.label)).collect::<Vec<_>>());
        // that of all countries has two hundred, and mostly they are in the order of the alphabet, so nobody has to go through all of them
        while listed.len() > WHOLE_LIST && start.elapsed() < LONGEST_LIST {
            if offered(&before, &self.now).len() < FEWEST_ROWS {
                // it rolls on too quickly to be read
                self.rest().await?;
            }
            let Place::Further(direction, is_far) = place_in(&offered(&before, &self.now), choice) else { break };
            if !self.scroll_list(strip, direction, is_far).await? {
                break;
            }
            if chosen(&offered(&before, &self.now), choice).is_some() {
                // while it still rolls on, one row becomes another
                self.rest().await?;
                if let Some(chosen) = chosen(&offered(&before, &self.now), choice) {
                    return self.press(chosen).await;
                }
            }
            learn(&mut listed, offered(&before, &self.now));
        }
        // any other is longer than the screen, too, and opens where the last choice is. A finger on the bar above would close it, so it goes up page by page
        let is_searched = listed.len() > WHOLE_LIST && matches!(place_in(&offered(&before, &self.now), choice), Place::NoOrder);
        for direction in [Direction::Down, Direction::Up] {
            while is_searched && start.elapsed() < LONGEST_LIST && self.scroll_list(strip, direction, false).await? {
                let seen = offered(&before, &self.now);
                if let Some(chosen) = chosen(&seen, choice) {
                    return self.press(chosen).await;
                }
                learn(&mut listed, seen);
            }
        }
        // of very many only those that share a word with it are worth reading
        let is_like = |item: &&Item| listed.len() <= MOST_NAMED || fold(choice).split_whitespace().any(|word| word.len() > 2 && fold(&item.label).contains(word));
        let names: Vec<String> = listed.iter().filter(is_like).take(MOST_NAMED).map(|item| format!("\"{}\"", item.label)).collect();
        refuse(format!("\"{}\" is open now and has no \"{choice}\", only: {}. Tap the one that is meant", item.label, names.join(", ")))
    }

    /// iOS presses a button of a page wherever it is, and touches whatever is none, as a list or a field for a day, where it stands. Below the bar of Safari that touch is for the bar: it opened the
    /// address, twice in an exam on the phone, and the tabs in a simulator, and it may as well go back (iOS 27.2, 2026-12-31). So such a thing is brought up first, which takes 40 ms.
    async fn above_the_bar(&mut self, item: &Item) -> Result<Item, Stop> {
        const PRESSED_ANYWHERE: u64 = traits::BUTTON | traits::LINK | traits::SWITCH;
        let is_at_risk = is_without_bars(&self.now) || is_under_a_bar(item, &self.now);
        // whoever presses finds out that something is gone
        if !item.is_web || !is_at_risk || ax::standing(self.phone.eyes(), item.object).await?.is_none_or(|there| there.traits & PRESSED_ANYWHERE != 0) {
            return Ok(item.clone());
        }
        // The list before it is still closing: what is touched now is lost, or goes to the bar that is coming back. The tabs of Safari opened that way (a simulator, 2026-12-31)
        let start = Instant::now();
        while is_without_bars(&self.now) && start.elapsed() < PATIENCE {
            self.now = self.glance_on(PATIENCE.saturating_sub(start.elapsed())).await?;
        }
        if is_under_a_bar(item, &self.now) {
            self.bring(item.object).await?;
            self.now = self.glance().await?;
        }
        Ok(self.now.items.iter().find(|now| now.object == item.object).unwrap_or(item).clone())
    }

    /// Moves a list that lies over the page by a part of itself. A menu of iOS does not do so when it is asked, only for a finger, and that has to stay on it: beside it one would
    /// close it. If it `is_far`, the finger leaves at full speed and the list rolls on by some fifty rows.
    async fn scroll_list(&mut self, strip: Option<(Spot, Spot)>, direction: Direction, is_far: bool) -> Result<bool, Stop> {
        if self.scroll(direction, false).await? {
            return Ok(true);
        }
        let Some((upper, lower)) = strip else { return Ok(false) };
        let (start, end) = if direction == Direction::Down { (lower, upper) } else { (upper, lower) };
        if is_far { self.phone.drag(start, end, FLICK).await? } else { self.phone.slide(start, end).await? }
        Ok(self.stir(QUIET_SCROLL).await?)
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

    pub(super) async fn turn(&mut self, item: &Item, value: &str) -> Result<(), Stop> {
        self.leave_page();
        let turned = self.phone.turn(item.object, &item.value, value).await;
        let now = self.did(item.object, turned).await?;
        if !has_reached(&now, value) {
            return doubt(format!("it stopped at {now}"));
        }
        self.is_unseen = true;
        self.now = self.glance().await?;
        Ok(())
    }

    /// Return sends, orders or searches, depending on what the key says. `wrote_at`: when the page was read, if the line before this one has written a text.
    pub(super) async fn enter(&mut self, wrote_at: Option<Instant>) -> Result<(), Stop> {
        self.may_change()?;
        // the keyboard of iOS comes back a moment after ours has gone, and without its key nobody knows what Return does
        if self.now.return_object.is_none() || wrote_at.is_none_or(|at| at.elapsed() >= JUST_READ) {
            self.now = self.glance().await?;
        }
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
        if let Some((_, at)) = self.touched.filter(|(last, _)| ((spot.x - last.x) * self.now.frame.width).hypot((spot.y - last.y) * self.now.frame.height) < ONE_PLACE) {
            tokio::time::sleep_until(at + BETWEEN_TAPS).await;
        }
        let touched = self.phone.touch(spot, Duration::ZERO).await;
        self.touched = Some((spot, Instant::now()));
        self.surely(risk, touched)?;
        // pages that need a picture often show no change to those who only read
        self.stir(QUIET_PICTURE).await?;
        Ok(())
    }
}

/// What can be pressed now and was not there before.
pub(super) fn came(before: &Screen, now: &Screen) -> Vec<Item> {
    now.items.iter().filter(|item| !item.role.is_passive() && before.items.iter().all(|old| old.object != item.object)).cloned().collect()
}

/// The upper and the lower end of a way for a finger that stays on this list.
fn strip_of(listed: &[Item], now: &Screen) -> Option<(Spot, Spot)> {
    let first = listed.first()?;
    let top = listed.iter().map(|item| item.frame.y).fold(f64::INFINITY, f64::min).max(0.0);
    let bottom = listed.iter().map(|item| item.frame.y + item.frame.height).fold(0.0, f64::max).min(now.frame.height);
    let at = |part: f64| Spot { x: first.frame.center().0 / now.frame.width, y: (top + (bottom - top) * part) / now.frame.height };
    Some((at(0.15), at(0.85)))
}

/// Where something stands in a list, seen from the part of it that is on the screen.
#[derive(Debug, PartialEq)]
enum Place {
    /// That way, and whether it is far.
    Further(Direction, bool),
    /// It would have to be in sight.
    Nowhere,
    /// The list is in no order that anybody could go by.
    NoOrder,
}

fn place_in(seen: &[Item], choice: &str) -> Place {
    // a name in Turkish and one in English are in the same order by this, but for a few that nobody goes far for
    let key = |name: &str| name.to_lowercase().chars().filter_map(|letter| "abcçdefgğhıijklmnoöpqrsştuüvwxyz".chars().position(|other| other == letter)).collect::<Vec<_>>();
    // what closes the list lies beside its rows
    let is_row = |item: &&Item| seen.first().is_some_and(|first| (first.frame.x - item.frame.x).abs() < 1.0);
    let names: Vec<Vec<usize>> = seen.iter().filter(is_row).map(|item| key(&item.label)).collect();
    // "Country 1", "Country 2" are the same name but for a number, and no order for "Finland"
    let is_in_order = names.len() >= FEWEST_ROWS && names.windows(2).filter(|two| two[0] < two[1]).count() + 2 >= names.len();
    // the first is often no name but "Choose one"
    let first = names.windows(2).next().map(|two| if two[0] > two[1] { &two[1] } else { &two[0] });
    let (Some(first), Some(last), wanted) = (first, names.last(), key(choice)) else { return Place::NoOrder };
    let is_far = |name: &[usize]| wanted.first().zip(name.first()).is_some_and(|(a, b)| a.abs_diff(*b) > 2);
    match () {
        () if !is_in_order || wanted.is_empty() => Place::NoOrder,
        () if wanted > *last => Place::Further(Direction::Down, is_far(last)),
        () if wanted < *first => Place::Further(Direction::Up, is_far(first)),
        () => Place::Nowhere,
    }
}

/// Whether nobody is told of the bars of a browser. It always has some.
fn is_without_bars(screen: &Screen) -> bool {
    guard::is_browser(&screen.bundle_id) && !screen.items.is_empty() && screen.items.iter().all(|item| item.is_web)
}

/// Whether a bar at the lower edge lies over something of the page, or over a part of it.
fn is_under_a_bar(item: &Item, screen: &Screen) -> bool {
    /// It begins so far above its buttons.
    const EDGE: f64 = 16.0;
    let is_bar = |other: &&Item| !other.is_web && other.frame.y > screen.frame.height / 2.0;
    screen.items.iter().filter(is_bar).any(|other| other.frame.y - EDGE < item.frame.y + item.frame.height)
}

/// The list on this page that was meant, also if the page has written it anew since, and nothing else there is called so.
fn list_like<'a>(item: &Item, now: &'a Screen) -> Option<&'a Item> {
    let is_alike = |other: &&Item| other.control == Some(Control::List) && other.label == item.label;
    let mut alike = now.items.iter().filter(is_alike);
    now.items.iter().find(|other| other.object == item.object).filter(is_alike).or_else(|| alike.next().filter(|_| alike.next().is_none()))
}

/// What a list offers that has just opened: neither a field nor what lies all over the screen to close it, nor a button of a bar
/// that has come back to where it was.
fn offered(before: &Screen, now: &Screen) -> Vec<Item> {
    let has_come_back = |item: &Item| before.items.iter().any(|old| old.label == item.label && old.frame == item.frame);
    // While a list of iOS is open nothing of the page under it is told (19 of 19 in a simulator, 2026-12-31). So where something of a page is, that page has opened one of its own or none at all:
    // whatever else has come is a bar, and what was called so before was only written anew
    let is_page_told = now.items.iter().any(|item| item.is_web);
    let count = |screen: &Screen, like: &Item| screen.items.iter().filter(|item| item.is_web && item.role == like.role && item.label == like.label).count();
    let is_of_a_list = |item: &Item| !is_page_told || count(now, item) > count(before, item);
    came(before, now).into_iter().filter(|item| !item.role.takes_text() && item.frame.height < now.frame.height / 3.0 && !has_come_back(item) && is_of_a_list(item)).collect()
}

/// "Vagon 5" is "Vagon 5, sessiz" where no other choice begins so, and in a list that is there as a whole "Direct" is "Direct only" and "2" is "Slot 2". A word is not looked for behind
/// others: "Direct" is not "Not direct".
fn chosen<'a>(listed: &'a [Item], choice: &str) -> Option<&'a Item> {
    let wanted = fold(choice);
    let is_number = !wanted.trim().is_empty() && wanted.split_whitespace().all(|word| word.chars().all(|digit| digit.is_ascii_digit()));
    let is_meant = |label: &str| if is_number { label.contains(&wanted) } else { !wanted.trim().is_empty() && label.starts_with(&wanted) };
    let mut alike = listed.iter().filter(|item| (listed.len() <= WHOLE_LIST && is_meant(&fold(&item.label))) || item.label.split_once(',').is_some_and(|(name, _)| fold(name) == wanted));
    listed.iter().find(|item| screen::is_named(item, choice)).or_else(|| alike.next().filter(|_| alike.next().is_none()))
}

/// What he reads of a control.
pub(super) fn shown(item: &Item) -> &str {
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

    /// The buttons of Safari's bar come back as new ones, and one of them may be called like a choice. A finger that moved the "list" on them opened the tabs (a simulator, 2026-12-31).
    #[test]
    fn a_bar_that_has_come_back_is_no_choice() {
        let at = |id: u64, y: f64| Item { object: ObjectRef { pid: 1, id, is_app: false }, frame: ax::Rect { x: 40.0, y, width: 48.0, height: 48.0 }, ..rows(&["Back"]).remove(0) };
        let on = |items: &[Item]| Screen { items: items.to_vec(), frame: ax::Rect { x: 0.0, y: 0.0, width: 440.0, height: 956.0 }, ..Screen::default() };
        assert_eq!(offered(&on(&[at(1, 874.0)]), &on(&[at(2, 874.0), at(3, 400.0)])), [at(3, 400.0)]);
        // beside a page of the web it is always a bar, and what the page has written anew is no choice either, but what it has not had before is
        let of_the_page = |id: u64, label: &str| Item { is_web: true, label: label.to_owned(), ..at(id, 40.0 * id as f64) };
        let before = on(&[of_the_page(1, "Next page")]);
        assert_eq!(offered(&before, &on(&[of_the_page(4, "Next page"), of_the_page(5, "Red"), at(6, 874.0)])), [of_the_page(5, "Red")]);
    }

    fn rows(labels: &[&str]) -> Vec<Item> {
        let row = |(at, label): (usize, &&str)| Item {
            object: ObjectRef { pid: 1, id: at as u64, is_app: false }, role: Role::Button, label: (*label).to_owned(), value: String::new(), whole: None, is_selected: false, is_enabled: true, is_focused: false, is_web: false, control: None,
            frame: ax::Rect { x: 40.0, y: 44.0 * at as f64, width: 250.0, height: 44.0 },
        };
        labels.iter().enumerate().map(row).collect()
    }

    #[test]
    fn a_choice_is_known_by_its_beginning_where_all_of_them_are_in_sight() {
        let is = |labels: &[&str], choice: &str| chosen(&rows(labels), choice).map(|item| item.label.clone());
        assert_eq!(is(&["Direct only", "At most 1", "Any"], "Direct").as_deref(), Some("Direct only"));
        assert_eq!(is(&["1 adult", "2 adults", "10 adults"], "1").as_deref(), Some("1 adult"));
        assert_eq!(is(&["Standard", "Standard with insurance"], "Standard").as_deref(), Some("Standard"));
        assert_eq!(is(&["Choose", "Slot 5", "Slot 2", "Slot 4"], "2").as_deref(), Some("Slot 2"));
        assert_eq!(is(&["Choose", "10.8 kWh", "0.8 kWh"], "0.8").as_deref(), Some("0.8 kWh"));
        for (labels, choice) in [(&["Slot 12", "Slot 5"][..], "2"), (&["2 adults", "2 children"], "2"), (&["Any", "Not direct"], "Direct"), (&["Economy Light", "Economy Flex", "Business"], "Economy"), (&["Any", "At most 1"], ""), (&["United Kingdom", "United States Minor Outlying Islands", "Uruguay", "Uzbekistan", "Vanuatu", "Vatican City", "Venezuela"], "United States")] {
            assert_eq!(is(labels, choice), None, "{choice}");
        }
    }

    #[test]
    fn a_list_in_the_order_of_the_alphabet_tells_where_something_is() {
        use Direction::{Down, Up};
        let countries = rows(&["Choose a country", "Afghanistan", "Albania", "Algeria", "Andorra", "Angola"]);
        assert_eq!(place_in(&countries, "Turkey"), Place::Further(Down, true));
        assert_eq!(place_in(&countries, "Austria"), Place::Further(Down, false));
        assert_eq!(place_in(&countries, "Algarve"), Place::Nowhere);
        let near_the_end = rows(&["Suriye", "Şili", "Tacikistan", "Tanzanya", "Tayland", "Türkiye"]);
        assert_eq!(place_in(&near_the_end, "Çekya"), Place::Further(Up, true));
        assert_eq!(place_in(&near_the_end, "Uganda"), Place::Further(Down, false));
        for in_no_order in [&["Uzunluk", "Alan", "Hacim", "Kütle", "Zaman", "Açı"][..], &["Kilometre (km)", "Metre (m)"], &["Raf 1", "Raf 2", "Raf 3", "Raf 4", "Raf 5", "Raf 6"]] {
            assert_eq!(place_in(&rows(in_no_order), "Enerji"), Place::NoOrder);
        }
        // what closes a menu of iOS stands beside its rows and is called by another name
        let mut with_a_way_out = countries;
        with_a_way_out.push(Item { label: "Bağlamsal menüyü kapat".into(), frame: ax::Rect::default(), ..with_a_way_out[0].clone() });
        assert_eq!(place_in(&with_a_way_out, "Austria"), Place::Further(Down, false));
    }
}
