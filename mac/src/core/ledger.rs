//! What a task does that stays is written down before it is done. The phone's answer can get lost and this Mac can stop at
//! any moment, so whoever goes on afterwards reads here what may have happened already. A step that cannot be undone is
//! never taken again on a guess.

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::order::Order;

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
    /// It cannot be undone. A text in a form can.
    pub is_final: bool,
    /// What our own app was told to do, to tell it again under the same number.
    pub order: Option<Order>,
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
}

impl Entry {
    /// It may have happened, and nobody has seen it.
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Intended | State::Pressed | State::Unknown)
    }

    /// For the owner, "Ali, WhatsApp".
    pub fn place(&self) -> String {
        [self.step.about.as_str(), self.step.app.as_str()].into_iter().filter(|name| !name.is_empty()).collect::<Vec<_>>().join(", ")
    }

    /// Whether finding its proof shows that it happened: what was there before shows nothing about a step whose answer got
    /// lost.
    pub fn can_be_shown(&self) -> bool {
        !self.was_there || self.state == State::Pressed
    }
}

/// The number of a step, the same whenever it is tried again. It is made here, because a model gives the same step
/// another name every time. A plain request counts as a first part, which it can become.
pub fn key(job: &str, step: &Step) -> String {
    let part = step.part.unwrap_or(1).to_string();
    let mut sum = Sha256::new();
    for text in [job, &part, &step.kind, &step.app, &step.about, &step.content] {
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

/// Why this step must not be taken although nothing is in doubt: it was taken already. Parts up to the number `old` were
/// written for an earlier plan, and a new one likes to begin with what the old one has done.
pub fn objection(ledger: &[Entry], step: &Step, old: usize) -> Option<String> {
    let final_ones = || ledger.iter().filter(|entry| entry.step.is_final && entry.state != State::Absent);
    let is_mine = |entry: &Entry| entry.step.part == step.part;
    let is_same = |entry: &Entry| (&entry.step.kind, &entry.step.app, &entry.step.about, &entry.step.content) == (&step.kind, &step.app, &step.about, &step.content);
    let is_old = |entry: &Entry| entry.step.part.is_some_and(|part| part <= old) && step.part.is_some_and(|part| part > old);
    // a press is confirmed only after a try is over, so whoever takes such a step again is a later one that begins anew
    let is_over = |entry: &Entry| is_mine(entry) && entry.state == State::Confirmed && entry.step.order.is_none() && entry.step.kind == step.kind;
    // the same press twice in one try is for the second opinion to judge, and an order has a number under which our own app
    // does it once
    let done = final_ones().find(|entry| is_over(entry) || (is_same(entry) && is_old(entry)))?;
    Some(format!("{} was done already at {}: \"{}\" ({}). Do not do it again", done.step.kind, done.at.strftime("%H:%M"), done.step.content, done.place()))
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
        Entry { key: key("job", &step), step, state, at: "2026-12-25T14:02:00".parse().unwrap_or_default(), was_there: false, listed_on: String::new() }
    }

    #[test]
    fn a_step_has_the_same_number_whenever_it_is_tried_again() {
        assert_eq!(key("job", &send(1, "Ali", "Geliyorum")), key("job", &send(1, "Ali", "Geliyorum")));
        for other in [send(2, "Ali", "Geliyorum"), send(1, "Ayşe", "Geliyorum"), send(1, "Ali", "Geliyorum!"), send(1, "AliG", "eliyorum")] {
            assert_ne!(key("job", &send(1, "Ali", "Geliyorum")), key("job", &other));
        }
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
    fn a_new_plan_does_not_repeat_what_the_old_one_did() {
        for state in [State::Intended, State::Pressed, State::Confirmed] {
            let ledger = [entry(send(1, "Ali", "Geliyorum"), state)];
            assert_eq!(objection(&ledger, &send(4, "Ali", "Geliyorum"), 3).as_deref(), Some("sending was done already at 14:02: \"Geliyorum\" (Ali, WhatsApp). Do not do it again"));
            assert_eq!(objection(&ledger, &send(4, "Ayşe", "Geliyorum"), 3), None);
            // in one plan two parts may look the same: a form has the same heading for everybody
            assert_eq!(objection(&ledger, &send(2, "Ali", "Geliyorum"), 0), None);
        }
        // what a later try finds done is not done again, whatever it calls it
        let done = [entry(send(1, "Ali", "Geliyorum"), State::Confirmed)];
        assert!(objection(&done, &send(1, "Ali Yılmaz", "Geliyorum."), 0).is_some());
        assert_eq!(objection(&[entry(send(1, "Ali", "Geliyorum"), State::Pressed)], &send(1, "Ayşe", "Geliyorum"), 0), None);
        // text in a form can be written again
        let written = Step { is_final: false, ..send(1, "Yeni Not", "süt") };
        assert_eq!(objection(&[entry(written.clone(), State::Pressed)], &written, 0), None);
        // our own app can be told the same again, and gives the same answer
        let order = |part| Step { order: Some(Order::Timer { seconds: 600 }), ..send(part, "Freefall", "timer 600") };
        assert_eq!(objection(&[entry(order(1), State::Confirmed)], &order(1), 0), None);
        assert!(objection(&[entry(order(1), State::Confirmed)], &order(4), 3).is_some());
    }

    #[test]
    fn what_a_plain_request_did_stays_done_when_it_becomes_a_job() {
        let plain = |state| entry(Step { part: None, ..send(1, "Ali", "Geliyorum") }, state);
        let job = handed_over(&[plain(State::Pressed)]);
        assert_eq!((job[0].state, job[0].key.as_str()), (State::Confirmed, key("job", &send(1, "Ali", "Geliyorum")).as_str()));
        assert!(objection(&job, &send(1, "Ali", "Geliyorum"), 0).is_some());
        // what nobody is sure of stays that way
        assert!(doubt(&handed_over(&[plain(State::Unknown)]), Some(1)).is_some());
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
        assert!(old(State::Pressed).can_be_shown());
        assert!(!old(State::Intended).can_be_shown() && !old(State::Unknown).can_be_shown());
        assert!(entry(send(1, "Ali", "tamam"), State::Unknown).can_be_shown());
    }

    #[test]
    fn a_ledger_survives_the_disk() {
        let order = Order::Timer { seconds: 600 };
        let ledger = vec![entry(Step { order: Some(order), ..send(1, "Ali", "Geliyorum") }, State::Intended)];
        let bytes = serde_json::to_vec(&ledger).unwrap_or_default();
        assert_eq!(serde_json::from_slice::<Vec<Entry>>(&bytes).ok(), Some(ledger));
    }
}
