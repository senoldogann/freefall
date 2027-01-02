//! What a task does that stays is written down before it is done. The phone's answer can get lost and this Mac can stop at
//! any moment, so whoever goes on afterwards reads here what may have happened already. A step that cannot be undone is
//! never taken again on a guess.

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::guard::Risk;
use super::order::Order;
use super::words::fold;

/// The kind of a step nobody can tell more about than that something was pressed.
pub const PRESSING: &str = "pressing";

/// Something that is about to be done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    /// The part of a job it belongs to, if there are parts.
    pub part: Option<usize>,
    /// Such as "sending", in the words of `guard::Risk`.
    pub kind: String,
    pub app: String,
    /// The heading of the page, often the person or thing it is about.
    pub about: String,
    /// The text that was written, or the name of the control.
    pub content: String,
    /// It cannot be undone. A text in a form can, and a button that only leads on.
    pub is_final: bool,
    /// What our own app was told to do, to tell it again under the same number.
    pub order: Option<Order>,
}

impl Step {
    /// Whether this does the same for the same person or page, whatever is written there. Where nobody is named it is the same thing only if it says so. The title of an order leaves out its time.
    pub fn is_like(&self, other: &Self) -> bool {
        if let (Some(one), Some(two)) = (&self.order, &other.order) {
            return one.is_same(two);
        }
        let is_same = |one: &str, other: &str| fold(one) == fold(other);
        self.kind == other.kind && self.app == other.app && is_same(&self.about, &other.about) && (!self.about.is_empty() || is_same(&self.content, &other.content))
    }

    /// For the owner, "Ali, WhatsApp".
    pub fn place(&self) -> String {
        [self.about.as_str(), self.app.as_str()].into_iter().filter(|name| !name.is_empty()).collect::<Vec<_>>().join(", ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// About to be done. Found like this after a break it may have happened or not.
    Intended,
    /// The phone said that it was pressed. What came of it has not been seen yet.
    Pressed,
    /// It was seen on the phone, or our own app said so.
    Confirmed,
    /// It has not happened for sure.
    Absent,
    /// The answer got lost, or somebody looked for it and did not find it.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    #[serde(flatten)]
    pub step: Step,
    pub state: State,
    pub at: DateTime,
    /// What is to prove it could be read before it was done, for example in an older message with the same words.
    pub was_there: bool,
    /// The heading of the page on which the thing stood before it was opened.
    pub listed_on: String,
    /// What the app wrote on the screen after it, until something else was pressed: many say only there that it worked.
    #[serde(default)]
    pub after: Vec<String>,
}

impl Entry {
    /// It may have happened, and nobody has seen it.
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Intended | State::Pressed | State::Unknown)
    }

    /// For the owner: "Geliyorum" (Ali, WhatsApp).
    pub fn title(&self) -> String {
        format!("\"{}\" ({})", self.step.content, self.step.place())
    }

    /// Whether finding its proof shows that it happened: what was there before shows nothing about a step whose answer got
    /// lost.
    pub fn can_be_shown(&self) -> bool {
        !self.was_there || matches!(self.state, State::Pressed | State::Confirmed)
    }
}

/// The number of a step, the same whenever it is tried again. It is made here, because a model gives the same step
/// another name every time. A plain request counts as a first part, which it can become. `before` is how often the owner
/// got the same in this try already: two timers of ten minutes are two.
pub fn key(job: &str, step: &Step, before: usize) -> String {
    let part = step.part.unwrap_or(1).to_string();
    let order = step.order.as_ref().and_then(|order| serde_json::to_string(order).ok()).unwrap_or_default();
    let mut sum = Sha256::new();
    for text in [job, &part, &step.kind, &step.app, &step.about, &step.content, &order, &before.to_string()] {
        sum.update(text.as_bytes());
        sum.update([0]);
    }
    sum.finalize().iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

/// Why nothing that cannot be undone may be done now in this part, for the model to read: the answer to the last such step
/// got lost, so nobody knows whether it was taken.
pub fn doubt(ledger: &[Entry], part: Option<usize>) -> Option<String> {
    let lost = ledger.iter().find(|entry| entry.step.part == part && entry.step.is_final && entry.state == State::Unknown)?;
    Some(format!("nobody knows yet whether {} worked. Look what came of it, but do nothing of that kind again", lost.step.kind))
}

/// Why this step must not be taken although nothing is in doubt: it was taken already. A press is confirmed only after a try is
/// over, so whoever takes such a step again is a later one that begins anew. Our own app does an order once by itself.
pub fn objection(ledger: &[Entry], step: &Step) -> Option<String> {
    object(ledger, step, |_| true)
}

/// The same for a step that he has just said yes to, because a request that broke off goes on. A sign-in has several pages of one kind, and he
/// may want three things deleted; but what was done on the same page he cannot tell from what is to come, so it is not done again even then.
pub fn objection_after_a_yes(ledger: &[Entry], step: &Step) -> Option<String> {
    object(ledger, step, |done| done.about == step.about && (done.kind != Risk::Delete.name() || done.content == step.content))
}

fn object(ledger: &[Entry], step: &Step, is_same: impl Fn(&Step) -> bool) -> Option<String> {
    let is_done = |entry: &&Entry| entry.step.is_final && entry.state == State::Confirmed && entry.step.order.is_none();
    let done = ledger.iter().filter(is_done).find(|entry| entry.step.part == step.part && entry.step.kind == step.kind && is_same(&entry.step))?;
    Some(format!("{} was done already at {}: {}. Do not do it again", done.step.kind, done.at.strftime("%H:%M"), done.title()))
}

/// The ledger with a step that is about to be taken. One that is tried again takes the place of its first try.
pub fn intended(ledger: &[Entry], entry: Entry) -> Vec<Entry> {
    ledger.iter().filter(|other| other.key != entry.key).cloned().chain([entry.clone()]).collect()
}

/// The ledger of a plain request that becomes the first part of a job. It went on after what the phone took, so that is done.
pub fn handed_over(ledger: &[Entry]) -> Vec<Entry> {
    let state = |entry: &Entry| if entry.state == State::Pressed { State::Confirmed } else { entry.state };
    ledger.iter().map(|entry| Entry { step: Step { part: Some(1), ..entry.step.clone() }, state: state(entry), ..entry.clone() }).collect()
}

/// The same for one that broke off. `seen` is when the last step began that the phone answered: what was pressed before that is done, and what
/// was pressed last nobody knows.
pub fn broken_off(ledger: &[Entry], seen: Option<DateTime>) -> Vec<Entry> {
    let state = |entry: &Entry| match entry.state {
        State::Pressed if seen.is_some_and(|seen| entry.at < seen) => State::Confirmed,
        State::Pressed => State::Unknown,
        state => state,
    };
    ledger.iter().map(|entry| Entry { step: Step { part: Some(1), ..entry.step.clone() }, state: state(entry), ..entry.clone() }).collect()
}

/// The ledger once it is known what came of the step with this number.
pub fn settled(ledger: &[Entry], key: &str, state: State) -> Vec<Entry> {
    ledger.iter().map(|entry| if entry.key == key { Entry { state, ..entry.clone() } } else { entry.clone() }).collect()
}

/// The ledger once it is known what came of everything a part has left open.
pub fn closed(ledger: &[Entry], part: Option<usize>, state: State) -> Vec<Entry> {
    let after = |entry: &Entry| if entry.step.part == part && entry.is_open() { Entry { state, ..entry.clone() } } else { entry.clone() };
    ledger.iter().map(after).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(part: usize, about: &str, content: &str) -> Step {
        Step { part: Some(part), kind: "sending".into(), app: "WhatsApp".into(), about: about.into(), content: content.into(), is_final: true, order: None }
    }

    fn entry(step: Step, state: State) -> Entry {
        Entry { key: key("job", &step, 0), step, state, at: "2026-12-25T14:02:00".parse().unwrap_or_default(), was_there: false, listed_on: String::new(), after: Vec::new() }
    }

    #[test]
    fn a_step_has_the_same_number_whenever_it_is_tried_again() {
        let first = key("job", &send(1, "Ali", "Geliyorum"), 0);
        assert_eq!(first, key("job", &send(1, "Ali", "Geliyorum"), 0));
        for other in [send(2, "Ali", "Geliyorum"), send(1, "Ayşe", "Geliyorum"), send(1, "Ali", "Geliyorum!"), send(1, "AliG", "eliyorum")] {
            assert_ne!(first, key("job", &other, 0));
        }
        let timer = |seconds| Step { order: Some(Order::Timer { seconds }), ..send(1, "", "sayaç") };
        assert_ne!(key("job", &timer(600), 0), key("job", &timer(60), 0));
        assert_ne!(key("job", &timer(600), 0), key("job", &timer(600), 1));
    }

    #[test]
    fn nothing_final_follows_a_step_whose_answer_got_lost() {
        let lost = [entry(send(1, "Ali", "Geliyorum"), State::Unknown)];
        assert!(doubt(&lost, Some(1)).is_some_and(|why| why.contains("sending")));
        // others may go on, and once it is sure that nothing happened, it may be tried again
        assert_eq!((doubt(&lost, Some(2)), doubt(&lost, None)), (None, None));
        for known in [State::Absent, State::Confirmed] {
            assert_eq!(doubt(&closed(&lost, Some(1), known), Some(1)), None);
        }
    }

    #[test]
    fn what_a_try_did_the_next_one_does_not_do_again() {
        // whatever it calls it
        let done = [entry(send(1, "Ali", "Geliyorum"), State::Confirmed)];
        assert_eq!(objection(&done, &send(1, "Ali Yılmaz", "Geliyorum.")).as_deref(), Some("sending was done already at 14:02: \"Geliyorum\" (Ali, WhatsApp). Do not do it again"));
        // others may, and the second press of one try is for the second opinion to judge
        assert_eq!(objection(&done, &send(2, "Ali", "Geliyorum")), None);
        assert_eq!(objection(&[entry(send(1, "Ali", "Geliyorum"), State::Pressed)], &send(1, "Ayşe", "Geliyorum")), None);
        // text in a form can be written again, and an order is told again under its number
        for free in [Step { is_final: false, ..send(1, "Yeni Not", "süt") }, Step { order: Some(Order::Timer { seconds: 600 }), ..send(1, "", "sayaç") }] {
            assert_eq!(objection(&[entry(free.clone(), State::Confirmed)], &free), None);
        }
    }

    #[test]
    fn what_a_plain_request_did_stays_done_when_it_becomes_a_job() {
        let plain = |state| entry(Step { part: None, ..send(1, "Ali", "Geliyorum") }, state);
        let job = handed_over(&[plain(State::Pressed)]);
        assert_eq!((job[0].state, job[0].key.as_str()), (State::Confirmed, key("job", &send(1, "Ali", "Geliyorum"), 0).as_str()));
        assert!(objection(&job, &send(1, "Ali", "Geliyorum")).is_some());
        // what nobody is sure of stays that way
        assert!(doubt(&handed_over(&[plain(State::Unknown)]), Some(1)).is_some());
    }

    #[test]
    fn after_a_break_his_yes_is_for_another_page_or_thing() {
        let step = |kind: Risk, about: &str, content: &str| Step { kind: kind.name().into(), ..send(1, about, content) };
        let done = [entry(step(Risk::Send, "İletişim", "Geliyorum"), State::Confirmed), entry(step(Risk::Delete, "Notlar", "Süt: Sil"), State::Confirmed)];
        let is_refused = |step: &Step| objection_after_a_yes(&done, step).is_some();
        assert!(is_refused(&step(Risk::Send, "İletişim", "Geliyorum.")) && is_refused(&step(Risk::Delete, "Notlar", "Süt: Sil")));
        assert!(!is_refused(&step(Risk::Send, "Kodu gir", "Devam")) && !is_refused(&step(Risk::Delete, "Notlar", "Ekmek: Sil")));
        assert!(objection(&done, &step(Risk::Delete, "Notlar", "Ekmek: Sil")).is_some());
    }

    #[test]
    fn what_was_pressed_last_before_a_break_nobody_knows() {
        let at = |time: &str, state| Entry { at: time.parse().expect("a time"), ..entry(Step { part: None, ..send(1, "Ali", time) }, state) };
        let ledger = [at("2026-12-27T22:20:10", State::Pressed), at("2026-12-27T22:20:30", State::Pressed), at("2026-12-27T22:20:20", State::Absent)];
        let states = |seen: Option<&str>| broken_off(&ledger, seen.map(|seen| seen.parse().expect("a time"))).iter().map(|entry| (entry.step.part, entry.state)).collect::<Vec<_>>();
        assert_eq!(states(Some("2026-12-27T22:20:25")), [(Some(1), State::Confirmed), (Some(1), State::Unknown), (Some(1), State::Absent)]);
        assert_eq!(states(None)[0].1, State::Unknown);
    }

    #[test]
    fn a_step_that_is_tried_again_is_one_step() {
        let first = intended(&[], entry(send(1, "Ali", "Geliyorum"), State::Intended));
        let gone = settled(&first, &first[0].key, State::Absent);
        let again = intended(&gone, entry(send(1, "Ali", "Geliyorum"), State::Intended));
        assert_eq!(again, first);
        assert!(again[0].is_open() && !gone[0].is_open());
        assert_eq!(closed(&again, Some(1), State::Confirmed)[0].state, State::Confirmed);
        assert_eq!(closed(&again, Some(2), State::Confirmed), again);
    }

    #[test]
    fn what_was_there_before_proves_nothing_after_a_lost_answer() {
        let old = |state| Entry { was_there: true, ..entry(send(1, "Ali", "tamam"), state) };
        assert!(old(State::Pressed).can_be_shown() && old(State::Confirmed).can_be_shown());
        assert!(!old(State::Intended).can_be_shown() && !old(State::Unknown).can_be_shown());
        assert!(entry(send(1, "Ali", "tamam"), State::Unknown).can_be_shown());
    }
}
