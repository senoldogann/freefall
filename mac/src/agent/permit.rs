//! Whether a step may be taken: what the owner has asked for, what he is asked, and what only he can do.

use std::time::Duration;
use crate::language::{Both, both};

use tokio::time::Instant;

use super::press::WRITES_ITS_SUM;
use super::{Agent, Event, MOST_DENIALS, Moving, Outcome, Refusal, Stop, Trace, doubt, now, refuse};
use crate::ax::ObjectRef;
use crate::consent::{self, Question, Step};
use crate::core::action::Direction;
use crate::core::agreed::Agreed;
use crate::core::atlas;
use crate::core::guard::{self, Risk, Rule, Verdict};
use crate::core::job::Gate;
use crate::core::prompt;
use crate::core::screen::{Item, Role, Screen};
use crate::core::signin;
use crate::core::stakes::{self, Stakes, Whose};
use crate::ports::{Device, Mind};

/// So long iOS may wait for the owner's face.
const TIME_FOR_A_FACE: Duration = Duration::from_secs(30);

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// What iOS would sign in with if this were pressed. A page can write the words of iOS itself, so whatever may pay, send or
    /// delete something stays that, however its page speaks of signing in.
    pub(super) fn offer_behind(&self, item: &Item) -> Option<signin::Offer> {
        let is_graver = guard::risk_of_item(item, &self.now).is_some_and(|risk| risk != Risk::SignIn);
        if is_graver || !signin::takes_up(item, &self.now) { None } else { signin::offer(&self.now) }
    }

    /// iOS signs in with what it keeps itself as soon as the owner has looked at the phone. Nothing of it is ever read here,
    /// and only he can let it happen.
    pub(super) async fn sign_in(&mut self, button: &Item, offer: &signin::Offer) -> Result<(), Stop> {
        self.may_change()?;
        self.may_press(button)?;
        if offer.is_foreign {
            return refuse("what iOS offers here was kept for another site or is for another device. Close it and end with need login");
        }
        if self.task.consent.owner.is_none() {
            return refuse("nobody is at the phone now to show iOS his face. Leave the page open and end with need login");
        }
        let risk = Some(Risk::SignIn);
        // asked each time, with the place: that a page to sign in was opened before says nothing about where this one signs in
        let title = format!("{} ({})", button.label, offer.title());
        self.ask_consent(Risk::SignIn, self.task.book.times(Risk::SignIn), &title, Some(button.object), None).await?;
        self.task.book.pressed(&self.now, &title, now())?;
        self.steps.push(atlas::Step::Turned);
        (self.notify)(Event::Look { place: offer.place.clone() });
        self.act_once(button.object, risk).await?;
        self.leave_trail(button);
        let start = Instant::now();
        while start.elapsed() < TIME_FOR_A_FACE {
            self.make_way()?;
            let screen = self.glance().await?;
            if signin::offer(&screen).is_none() {
                self.moving = Some(Moving { from: std::mem::replace(&mut self.now, screen), since: Instant::now(), awaited: None, is_tick: false });
                self.is_unseen = true;
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        doubt("the owner did not look at the phone, so iOS has not signed in. Leave the page open and end with need login")
    }

    /// What he has said in this talk. A site that he has named a moment ago he need not name again.
    pub(super) fn his_words(&self) -> String {
        prompt::exchanges(&self.task.before).into_iter().map(|(said, _)| said).chain([self.owner.as_str()]).collect::<Vec<_>>().join("\n")
    }

    pub(super) fn may_change(&self) -> Result<(), Stop> {
        if self.task.limits.may_change { Ok(()) } else { refuse("refused by the phone: this session may only look") }
    }

    pub(super) fn remember(&mut self, risk: Option<Risk>) {
        self.has_changed_something |= risk.is_some();
        let counts = risk.filter(|_| !std::mem::take(&mut self.was_harmless));
        self.record = std::mem::take(&mut self.record).after(counts);
        self.was_for_good = risk.is_some();
        if risk.is_some() {
            self.failed = None;
            self.written.clear();
            self.pressed_on = Some(self.now.clone());
        }
        self.leave_page();
        self.did_last = Some(Instant::now());
    }

    /// What was pressed when the line broke may have worked, whatever stands on it. And what a button takes may stand where nobody sees it any more.
    pub(super) fn risk_after_a_break(&self, risk: Option<Risk>, control: &str) -> Option<Risk> {
        let is_paid = || !self.passed.taken_by(control, false, &self.now).is_empty();
        risk.or_else(|| self.task.book.was_pressed_last(control).then_some(Risk::React)).or_else(|| is_paid().then_some(Risk::Pay)).or_else(|| self.nothing_known(control).map(|_| Risk::Commit))
    }

    /// Why nobody can say what a press of this name confirms, if it may be something, and who decides then. He reads it on his card, too.
    pub(super) fn nothing_known(&self, name: &str) -> Option<(Both, Whose)> {
        let is_unknown = || stakes::is_grave(name) && stakes::of(name, None, &self.now).is_none() && self.passed.taken_by(name, false, &self.now).is_empty();
        match () {
            () if self.is_unfinished(name) => Some((both("sayfa hâlâ yükleniyor, tutarı göremedim", "the page is still loading, I couldn't see the amount"), Whose::Judged)),
            () if self.passed.is_hurried && is_unknown() => Some((both("sayfanın başını okuyamadım, orada bir tutar olabilir", "I couldn't read the top of the page, there may be an amount there"), Whose::HisUnlessHarmless)),
            () => None,
        }
    }

    /// Whether this is a box to choose a card or cash with, which takes nothing yet.
    fn only_says_with_what(&self, pressed: &Pressed<'_>) -> bool {
        let is_box = |item: &Item| Some(item.object) == pressed.object && item.role == Role::Switch && stakes::is_means_of_paying(item.full_label());
        self.now.items.iter().any(is_box)
    }

    /// Whether the page still loads and does not say what a press of this name confirms.
    pub(super) fn is_unfinished(&self, name: &str) -> bool {
        self.now.is_loading && stakes::is_grave(name) && stakes::of(name, None, &self.now).is_none() && self.passed.taken_by(name, false, &self.now).is_empty()
    }

    /// Passes if the step can be undone or the owner wants it, and tells what it is: only here it is known what a press confirms. `pressed`: the control in
    /// full, if it is one of the page. Without one it is a link or an order, which is asked about each time.
    pub(super) async fn consent(&mut self, risk: Option<Risk>, control: &str, pressed: Option<Pressed<'_>>) -> Result<Option<Risk>, Stop> {
        self.was_harmless = false;
        self.turn_page();
        // from a basket to the pages behind it nothing is asked
        let is_way = pressed.is_some_and(|pressed| self.leads_there(&pressed));
        let (risk, pressed) = if is_way && matches!(risk, None | Some(Risk::Pay | Risk::SignIn | Risk::Commit)) { (None, None) } else { (risk, pressed) };
        let mut confirmed = self.seen(risk, pressed);
        if self.passed.may_be_old && !self.passed.is_told && confirmed.as_ref().is_some_and(|seen| !seen.above.is_empty()) {
            // once: then he is asked about what is known, and hears that it may be old
            self.passed.is_told = true;
            if self.still_takes(risk, pressed).await? {
                confirmed = self.seen(risk, pressed);
            } else {
                return refuse("this press did not happen: what it takes stands further up on the page, and something was pressed since, so that may be another sum now. Scroll up until you see it, then come back and press again");
            }
        }
        if self.passed.is_hurried && !self.passed.is_told && confirmed.as_ref().is_some_and(|seen| seen.missing.is_some()) {
            // once: then whoever judges is told that nobody has read it
            self.passed.is_told = true;
            return refuse("this press did not happen: the page was scrolled away before anybody could read its top, and what this confirms may stand there. Scroll up to the top and look, then come back and press again");
        }
        let risk = risk.or(confirmed.as_ref().map(|seen| if seen.is_money() { Risk::Pay } else { Risk::Commit }));
        if risk.is_some() {
            self.heard_first()?;
        }
        if risk.is_some_and(|risk| !risk.may_be_repeated()) {
            self.not_elsewhere()?;
            // a second press after a lost answer must not pass for the "really?" of iOS
            if let Some(why) = self.task.book.doubt() {
                return refuse(why);
            }
        }
        // for the next press alone, whatever that is
        let agreed = self.agreed.take();
        if let (Some(risk), Some(seen)) = (risk, &confirmed) {
            // no press like this rides on the consent of the one before: that may have been for another sum or another day. But a page that came
            // of his yes and says nothing new only asks whether he is sure
            let is_said = seen.is_money() && agreed.is_some_and(|agreed| agreed.is_asked_again(seen.pressed.name, seen.pressed.object, self.passed.is_fresh, &self.now));
            if is_said && risk == Risk::Pay && !self.task.book.is_after_break() {
                self.make_way()?;
                self.task.book.pressed(&self.now, control, now())?;
                return Ok(Some(risk));
            }
            let button = seen.pressed.object;
            self.ask_consent(risk, self.task.book.times(risk), control, button, confirmed).await?;
        } else if let Verdict::Ask(risk, times) = self.verdict(risk, pressed) {
            // "Öde" says itself what it does, and he sees how much. If the page does not say it, it must not say it only after his yes
            let around = pressed.filter(|_| risk == Risk::Pay).map(|pressed| Seen { stakes: stakes::around(pressed.name, pressed.object, &self.now), above: Vec::new(), missing: None, pressed, read: stakes::around });
            // the book has what was done in this session, too
            self.ask_consent(risk, times.max(self.task.book.times(risk)), control, pressed.and_then(|pressed| pressed.object), around).await?;
        }
        // he may have stopped it while the control was looked for
        self.make_way()?;
        self.task.book.pressed(&self.now, control, now())?;
        Ok(risk)
    }

    /// What a press confirms, as far as it stands beside it or was read further up and down.
    fn seen<'a>(&self, risk: Option<Risk>, pressed: Option<Pressed<'a>>) -> Option<Seen<'a>> {
        let pressed = pressed.filter(|pressed| risk != Some(Risk::Security) && !self.only_says_with_what(pressed))?;
        // a place on a picture of which the list knows nothing may be the button
        let is_unknown = pressed.name.trim().is_empty() && pressed.object.is_none();
        let read: Reading = if is_unknown { stakes::beside_a_total } else { stakes::of };
        let (stakes, above, missing) = (read(pressed.name, pressed.object, &self.now), self.passed.taken_by(pressed.name, risk == Some(Risk::Pay), &self.now), self.nothing_known(pressed.name));
        let above = above.into_iter().map(|sum| if self.passed.may_be_old { say!("{sum} (yukarıda, değişmiş olabilir)", "{sum} (further up, may have changed)") } else { sum }).collect::<Vec<_>>();
        (stakes.is_some() || !above.is_empty() || missing.is_some()).then_some(Seen { stakes, above, missing, pressed, read })
    }

    /// Whether a press takes what it took before something was chosen on a page of the web: the phone reads once more by itself what stands further up and down, once the page has had its time to write
    /// another sum. An hour for the delivery changes none, and to have whoever thinks look for it took 3 s in nearly every checkout (a simulator, 2026-12-31).
    async fn still_takes(&mut self, risk: Option<Risk>, pressed: Option<Pressed<'_>>) -> Result<bool, Stop> {
        let Some(pressed) = pressed.filter(|_| self.now.items.iter().any(|item| item.is_web)) else { return Ok(false) };
        let takes = |agent: &Self| agent.passed.taken_by(pressed.name, risk == Some(Risk::Pay), &agent.now);
        let before = takes(self);
        tokio::time::sleep(self.did_last.map_or(Duration::ZERO, |at| WRITES_ITS_SUM.saturating_sub(at.elapsed()))).await;
        self.now = self.glance().await?;
        for direction in [Direction::Up, Direction::Down] {
            self.look_beyond(direction).await?;
        }
        Ok(!self.passed.may_be_old && takes(self) == before)
    }

    fn leads_there(&self, pressed: &Pressed<'_>) -> bool {
        pressed.object.is_some_and(|button| self.passed.leads_there(pressed.name, &self.now, self.moving.as_ref().map(|moving| &moving.from), button))
    }

    /// Where the press happens, as he reads it and whoever judges hears it: in a browser the site.
    fn place(&self) -> String {
        self.passed.site(&self.now).unwrap_or_else(|| self.now.app.clone())
    }

    /// Whether he is asked. The step after one of the same kind may be the "really?" of iOS, which has a button that was not there before. A link and a key
    /// are none, and no yes to one sum is a yes to the next.
    fn verdict(&self, risk: Option<Risk>, pressed: Option<Pressed<'_>>) -> Verdict {
        let object = pressed.and_then(|pressed| pressed.object);
        let is_meant = |risk: Risk| object.zip(self.pressed_on.as_ref()).is_some_and(|(object, before)| before.items.iter().all(|item| item.object != object) && guard::asks_whether_sure(risk, before, &self.now));
        let is_first = |risk: Risk| risk == Risk::Pay || !risk.may_be_repeated() && !is_meant(risk);
        match risk.filter(|risk| is_first(*risk)) {
            Some(risk) => Verdict::Ask(risk, self.record.times(risk)),
            None => guard::judge(risk, &self.record),
        }
    }

    /// He had time to think, and a fare goes on changing meanwhile. What he has agreed to is what he has seen.
    async fn hold_to(&mut self, seen: &Seen<'_>) -> Result<(), Stop> {
        let read = |screen: &Screen| (seen.read)(seen.pressed.name, seen.pressed.object, screen);
        let later = read(&self.glance().await?);
        if later == seen.stakes {
            return Ok(());
        }
        // perhaps only a clock runs down there
        tokio::time::sleep(A_SECOND_LATER).await;
        let now = self.glance().await?;
        if seen.stakes.as_ref().is_some_and(|stakes| stakes.still_hold(later.as_ref(), read(&now).as_ref())) {
            return Ok(());
        }
        self.now = now;
        refuse("the page changed while the owner was asked, so this press did not happen: look at the sums, days and times on it now. If it is still what he wants, press again and he is asked about these")
    }

    /// `button`: the control of the page that is to be pressed, if it is one.
    pub(super) async fn ask_consent(&mut self, risk: Risk, times: usize, control: &str, button: Option<ObjectRef>, seen: Option<Seen<'_>>) -> Result<(), Stop> {
        self.heard_first()?;
        // before he is asked, or he would agree to something that is not done
        if self.task.book.may_be_lost() && !risk.may_be_repeated() {
            self.denials += 1;
            return if self.denials < MOST_DENIALS { refuse(unkept(risk, control)) } else { Err(Stop::Ended(Box::new(Outcome::Failed(LEFT_TO_HIM.into())))) };
        }
        // what the app itself says has failed was not done, and "send again" is no second message. Only the last one: a page may say so every time
        let times = times.saturating_sub(usize::from(self.failed.is_some()));
        let (page, app) = (self.heading(button), self.place());
        let goal = self.task.book.goal();
        let page_says = seen.as_ref().map(Seen::text).filter(|text| !text.is_empty());
        let whose = seen.as_ref().map_or(Whose::Judged, Seen::whose);
        let is_his = whose == Whose::His;
        let question = Question { risk, times, owner: &self.owner, people: &self.people, part: &goal, app: &app, page: &page, control, written: &self.written, trail: &self.trail, page_says: page_says.as_deref(), is_his, failed: self.failed.as_deref() };
        // he may have gone on by himself while the line was gone, so nothing is done for good without his yes, and with it once more
        let is_new_ground = self.task.book.is_after_break() && !risk.may_be_repeated() && risk != Risk::Security;
        let takes_his_key = self.takes_his_key() && guard::rule(self.task.consent.mode, risk) == Rule::Judge;
        let step = match is_new_ground || takes_his_key || whose == Whose::HisUnlessHarmless {
            true => self.task.consent.ask_unless_harmless(&question, self.task.book.answer()).await?,
            false => self.task.consent.find(&question, self.task.book.answer()).await?,
        };
        self.heard_first()?;
        match step {
            Step::Go if is_new_ground => self.task.book.agreed(control),
            Step::Free if is_new_ground && self.task.book.was_pressed_last(control) => self.task.book.forget_pressed()?,
            _ => {}
        }
        // he may have stopped it meanwhile, and what is in the book counts as done until somebody has looked
        self.make_way()?;
        match step {
            Step::Free => {
                self.was_harmless = true;
                self.denials = 0;
                self.task.book.turn_page();
                Ok(())
            }
            Step::Go => {
                self.denials = 0;
                if let Some(seen) = &seen {
                    self.hold_to(seen).await?;
                    self.make_way()?;
                }
                let is_known = risk == Risk::Pay && !self.passed.may_be_old;
                let agreed = page_says.as_deref().filter(|_| is_known).and_then(|card| Agreed::to(card, &self.now));
                self.write_down(risk, &page, control)?;
                self.agreed = agreed;
                Ok(())
            }
            Step::ByHand => refuse(format!("{} is only for the owner's own hand. Leave the page open and end with need hand \"what he has to do\"", risk.name())),
            // no answer is no "no", and a job can wait for it
            Step::AskOwner if self.task.book.is_of_job() => Err(Stop::Ended(Box::new(Outcome::Needs(Gate::answer(consent::for_owner(&question), now()))))),
            Step::AskOwner => {
                self.denials += 1;
                refuse(unanswered(risk, times, control))
            }
            step @ (Step::Refuse | Step::Declined) => {
                if step == Step::Declined {
                    self.task.book.decline(consent::for_owner(&question))?;
                }
                self.denials += 1;
                // his own no is about this very press
                if step == Step::Declined { Err(Stop::Refused(Refusal { why: unwanted(risk), trace: Trace::Unwanted })) } else { refuse(refusal(risk, times, control)) }
            }
        }
    }
}

/// What he hears where whoever thinks tries it another way all the same.
const LEFT_TO_HIM: Both = both("Geri alınamayacak bir adıma gelip durdum. Telefon bunu tek başına henüz yapamıyor, o adım sende.", "I reached a step that can't be undone, so I stopped. I can't do it on the phone by myself yet, so that step is yours.");

/// Nobody would know afterwards whether this was done.
fn unkept(risk: Risk, control: &str) -> String {
    format!("refused by the phone, so this press did not happen: {} cannot be undone, and nothing here would remember that it was done. The owner was not asked. Do not press {control:?} again and do not try another way. Leave the page open and end with need hand \"what he has to do\"", risk.name())
}

/// A control of the page that is to be pressed, by its whole name.
#[derive(Clone, Copy)]
pub(super) struct Pressed<'a> {
    pub name: &'a str,
    pub object: Option<ObjectRef>,
}

impl<'a> Pressed<'a> {
    pub fn on(item: &'a Item) -> Self {
        Self { name: stakes::name_of(item), object: Some(item.object) }
    }
}

/// What the page says that he is asked about, and how it is read again afterwards.
pub(super) struct Seen<'a> {
    stakes: Option<Stakes>,
    /// Sums that stood further up, or on the page before.
    above: Vec<String>,
    missing: Option<(Both, Whose)>,
    pressed: Pressed<'a>,
    read: Reading,
}

type Reading = fn(&str, Option<ObjectRef>, &Screen) -> Option<Stakes>;

impl Seen<'_> {
    fn is_nameless(&self) -> bool {
        self.pressed.name.trim().is_empty() && self.pressed.object.is_none()
    }

    fn is_money(&self) -> bool {
        !self.above.is_empty() || self.stakes.as_ref().is_some_and(|stakes| stakes.is_money)
    }

    fn whose(&self) -> Whose {
        if let Some((_, whose)) = self.missing {
            return whose;
        }
        match &self.stakes {
            Some(stakes) if self.above.is_empty() || stakes.is_money => stakes.whose,
            _ if self.above.is_empty() => Whose::Judged,
            // a place that nobody knows may be the button
            _ if self.is_nameless() => Whose::HisUnlessHarmless,
            _ => stakes::whose_money(self.pressed.name),
        }
    }

    fn text(&self) -> String {
        if let Some((missing, _)) = self.missing {
            return missing.into();
        }
        self.above.iter().cloned().chain(self.stakes.as_ref().map(Stakes::text)).collect::<Vec<_>>().join(" · ")
    }
}

/// Between two looks that tell a clock from a sum.
const A_SECOND_LATER: Duration = Duration::from_millis(1200);

fn unwanted(risk: Risk) -> String {
    format!("refused by the phone: the owner does not want {} here. Do not try again", risk.name())
}

/// An app goes on showing what was deleted for a while. Whoever sees it there and is refused would tell the owner that it was not deleted (Takvim,
/// iOS 27.2, 2026-12-28).
fn refusal(risk: Risk, times: usize, control: &str) -> String {
    if risk != Risk::Delete || times == 0 {
        return unwanted(risk);
    }
    format!("refused by the phone, so this press did not happen. Do not press {control:?} again. {MAY_BE_DELETED}")
}

const MAY_BE_DELETED: &str = "In this request the phone already took a press that deletes: if that was for the same thing, the page may be from before it; look with the app's own search or open the page anew, and if it is still not clear, end by saying that it is not certain whether it was deleted. If it was for something else, this one is not deleted";

/// He was asked and said nothing, or nobody is there to be asked. Whoever took that for a no would tell him that he had said one.
fn unanswered(risk: Risk, times: usize, control: &str) -> String {
    let end = if risk == Risk::Delete && times > 0 { MAY_BE_DELETED } else { "End by saying that it was not done because no answer came" };
    format!("refused by the phone, so this press did not happen: {} needs a yes of the owner, and none came. He did not say no. Do not press {control:?} again. {end}", risk.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_has_deleted_is_not_told_that_the_owner_does_not_want_it() {
        let after = refusal(Risk::Delete, 1, "Etkinliği Sil");
        assert!(after.contains("this press did not happen") && after.contains("already took a press") && after.contains("Do not press \"Etkinliği Sil\" again") && after.contains("not certain") && !after.contains("does not want"), "{after}");
        assert_eq!(refusal(Risk::Delete, 0, "Etkinliği Sil"), "refused by the phone: the owner does not want deleting here. Do not try again");
        assert_eq!(refusal(Risk::Send, 2, "Gönder"), unwanted(Risk::Send));
    }

    #[test]
    fn whoever_did_not_answer_has_not_said_no() {
        for (risk, times) in [(Risk::Send, 0), (Risk::Send, 2), (Risk::Delete, 0), (Risk::Delete, 1)] {
            let told = unanswered(risk, times, "Gönder");
            assert_ne!(told, unwanted(risk));
            assert!(told.contains("none came") && told.contains("He did not say no") && told.contains("Do not press \"Gönder\" again") && !told.contains("does not want"), "{told}");
            assert_eq!(told.contains("already took a press"), risk == Risk::Delete && times > 0, "{told}");
        }
    }
}
