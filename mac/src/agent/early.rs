//! What comes after a text is mostly the press that sends it, and the model has written that line while the text is still being typed (0.13 s after
//! the one before in the median, log of 2026-12-31). So the second opinion about it is asked for meanwhile. Nothing is decided by that: before the
//! press the whole question is put anew, and what was said early counts only if it is the same to the letter (`Judge::opinion`).

use std::future::Future;

use tokio::sync::watch;

use super::{Agent, Lines};
use crate::consent::{Consent, Question};
use crate::core::action::{self, Action, Aim};
use crate::core::guard::{self, Mode, Record, Verdict};
use crate::core::passed::Passed;
use crate::core::screen::{self, Found, Item, Screen};
use crate::core::stakes;
use crate::ports::{Device, Mind};

/// All that a question about the next press is made of, as it was before the text was typed: from then on the agent is busy.
pub(super) struct Ahead<'a> {
    /// The page the model saw, for the numbers it writes.
    seen: Screen,
    now: Screen,
    /// The page that this one still slides over.
    from: Option<Screen>,
    passed: Passed,
    record: Record,
    /// The kinds of steps that this part of a job has taken before.
    taken: Vec<String>,
    owner: &'a str,
    people: Vec<(String, String)>,
    part: String,
    written: Vec<String>,
    trail: Vec<String>,
    failed: Option<String>,
    stopped: watch::Receiver<bool>,
}

impl<'a, D: Device, M: Mind> Agent<'a, D, M> {
    /// `None` if a press would be refused without a question.
    pub(super) fn ahead(&self, seen: &Screen, text: &str) -> Option<Ahead<'a>> {
        self.task.book.doubt().is_none().then(|| Ahead {
            seen: seen.clone(),
            now: self.now.clone(),
            from: self.moving.as_ref().map(|moving| moving.from.clone()),
            passed: self.passed.clone(),
            record: self.record.clone().after(None),
            taken: self.task.book.taken().map(str::to_owned).collect(),
            owner: self.task.words,
            people: self.people.clone(),
            part: self.task.book.goal(),
            written: self.written.iter().cloned().chain([text.to_owned()]).collect(),
            trail: self.trail.clone(),
            failed: self.failed.clone(),
            stopped: self.task.stopped.clone(),
        })
    }

    /// Types, or whatever `typing` does, and has the judge think about the line behind it as soon as that is there. Who is asked for consent is lent
    /// out for so long, and what stays here lets nothing pass.
    pub(super) async fn meanwhile<T>(&mut self, ahead: Option<Ahead<'a>>, lines: &mut Lines<'_, M>, typing: impl AsyncFnOnce(&mut Self) -> T) -> T {
        let Some(ahead) = ahead else { return typing(self).await };
        let mut consent = std::mem::replace(&mut self.task.consent, Consent { mode: Mode::Ask, judge: None, owner: None });
        let done = ahead.ask_during(typing(self), lines, &mut consent).await;
        self.task.consent = consent;
        done
    }
}

impl Ahead<'_> {
    async fn ask_during<T, M: Mind>(&self, typing: impl Future<Output = T>, lines: &mut Lines<'_, M>, consent: &mut Consent<'_, M>) -> T {
        tokio::pin!(typing);
        let line = tokio::select! {
            biased;
            line = lines.coming() => line,
            // nobody waits here for a line that is not there yet; it comes in its turn
            done = &mut typing => return done,
        };
        let Some(line) = line else { return typing.await };
        // a question that is being sent is sent to its end, or whoever judges would hear half of it
        tokio::join!(self.ask(line, consent), typing).1
    }

    async fn ask<M: Mind>(&self, line: &str, consent: &mut Consent<'_, M>) {
        if *self.stopped.borrow() {
            return;
        }
        let Ok(Action::Tap(aim)) = action::parse(action::unglued(line).unwrap_or(line)) else { return };
        // The button may come only with the text; then the judge is told the name by which the line knows it
        let (name, button) = match &aim {
            Aim::Number(number) => match number.checked_sub(1).and_then(|index| self.seen.items.get(index)) {
                Some(item) => (super::press::shown(item), Some(item)),
                None => return,
            },
            Aim::Name(name) => match screen::find_to_press(name, &self.now) {
                Found::One(item) if screen::is_named(item, name) => (super::press::shown(item), Some(item)),
                _ => (name.as_str(), None),
            },
        };
        let (object, whole, from) = (button.map(|item| item.object), button.map_or(name, stakes::name_of), self.from.as_ref());
        if object.is_some_and(|object| self.passed.leads_there(whole, &self.now, from, object)) {
            return;
        }
        // what confirms money is his alone, and a day may still change with the text
        if stakes::of(whole, object, &self.now).is_some() {
            return;
        }
        let risk = button.map_or_else(|| guard::risk_of_control(name, &self.now), |item: &Item| guard::risk_of_item(item, &self.now));
        let Verdict::Ask(risk, times) = guard::judge(risk, &self.record) else { return };
        let before = self.taken.iter().filter(|kind| *kind == risk.name()).count();
        let question = Question {
            risk, times: times.max(before).saturating_sub(usize::from(self.failed.is_some())), owner: self.owner, people: &self.people, part: &self.part,
            app: &self.passed.site(&self.now).unwrap_or_else(|| self.now.app.clone()), page: &self.passed.heading(&self.now, from, object),
            control: name, written: &self.written, trail: &self.trail, page_says: None, is_his: false, failed: self.failed.as_deref(),
        };
        consent.ask_early(&question).await;
    }
}
