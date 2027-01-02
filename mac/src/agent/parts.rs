//! What the agent does differently when it works on a job: it hands on what it found out, says when only the owner can go
//! on, and writes down what cannot be undone.

use tokio::time::Instant;

use super::{ARRIVAL, Agent, Next, Outcome, PATIENCE, Stop, Walk, now, refuse};
use crate::core::action::Action;
use crate::core::guard::Risk;
use crate::core::job::{self, Gate, Need};
use crate::core::ledger::State;
use crate::core::screen::{Item, Screen};
use crate::core::words::fold;
use crate::ports::{Device, Mind};

/// Parts that do not fit together this often will not.
const MOST_MISFITS: usize = 2;

impl<D: Device, M: Mind> Agent<'_, D, M> {
    /// Carries out what belongs to jobs only. `None`: this line does not.
    pub(super) async fn job_line(&mut self, action: &Action) -> Result<Option<Next>, Stop> {
        // while the parts are being written nothing is done
        if !self.parts.is_empty() && !matches!(action, Action::Part(_)) {
            return Ok(Some(Next::Line));
        }
        match action {
            Action::Part(_) if self.task.book.is_of_job() => return refuse("this is one part already, and the plan stands; do it with action lines"),
            Action::Part(_) if self.task.book.is_for_another() => return refuse("this request is done at once and has no parts; do it with action lines"),
            Action::Part(line) => self.parts.push(line.clone()),
            Action::Keep(name, texts) => self.keep(name, texts).await?,
            Action::KeepValue(name, of) => self.keep_value(name, of).await?,
            Action::Need(..) if self.is_unseen => return Ok(Some(Next::Show { picture: false })),
            Action::Need(need, what) => return Ok(Some(Next::End(Outcome::Needs(self.gate(*need, what).await?)))),
            Action::Done(_) | Action::Answer(_) | Action::AnswerValue(_) => {
                return match self.task.book.missing() {
                    Some(name) => refuse(format!("hand on {name} first, with keep {name} \"text\", as it stands on the screen or stood on a page you saw before, or with keep {name} value of \"Label\"")),
                    None => Ok(None),
                };
            }
            _ => return Ok(None),
        }
        Ok(Some(Next::Line))
    }

    /// Makes a job of the part lines, or tells the model what is wrong with them.
    pub(super) fn plan(&mut self, walk: &mut Walk) {
        let lines = std::mem::take(&mut self.parts);
        match job::read(&lines, &|name| self.catalog.find(name).is_some()) {
            Ok(parts) => walk.end = Some(Outcome::Parts(parts)),
            Err(_) if self.misfits >= MOST_MISFITS => walk.end = Some(Outcome::Failed(say!("Bunu adımlara bölemedim.", "I couldn't split this into steps."))),
            Err(why) => {
                self.misfits += 1;
                walk.results = vec![format!("These parts do not fit together:\n{why}\nWrite all part lines again.")];
            }
        }
    }

    /// Only what can be read counts, on the page, on one that was shown before or in what our app said. Whatever else a model hands on it made up.
    async fn keep(&mut self, name: &str, texts: &[String]) -> Result<(), Stop> {
        let start = Instant::now();
        loop {
            let told = self.told.join(" . ");
            // a sum is often shown only before the yes to it, and never again
            let was_shown = |text: &String| self.shown.iter().any(|page| is_quoted(text, page));
            let Some(text) = texts.iter().find(|text| !stands_on(text, &self.now, &told) && !was_shown(text)) else {
                return self.task.book.keep(name, texts, &self.refusals)?.or_else(refuse);
            };
            if start.elapsed() > ARRIVAL || (self.moving.is_none() && start.elapsed() > PATIENCE) {
                return refuse(format!("\"{text}\" does not stand on the screen like that; copy it letter by letter, or look first"));
            }
            self.now = self.glance().await?;
        }
    }

    async fn keep_value(&mut self, name: &str, of: &str) -> Result<(), Stop> {
        let start = Instant::now();
        loop {
            if let Some(value) = super::page::value_of(&self.now, of) {
                return self.task.book.keep(name, &[value], &self.refusals)?.or_else(refuse);
            }
            if start.elapsed() > PATIENCE {
                return refuse(format!("there is no value next to \"{of}\"; look, and copy the text itself"));
            }
            self.now = self.glance().await?;
        }
    }

    /// Where the owner has to go on: this page, and the app in which the work goes on afterwards.
    async fn gate(&mut self, need: Need, what: &str) -> Result<Gate, Stop> {
        // iOS hides its own keyboard while ours is there
        self.phone.let_go();
        self.rest().await?;
        let app = self.task.book.app().and_then(|name| self.catalog.find(name));
        let (name, bundle_id) = app.map_or((&self.now.app, &self.now.bundle_id), |app| (&app.name, &app.bundle_id));
        let name = self.task.book.app().unwrap_or(name);
        let gate = Gate::by_hand(need, what, name, bundle_id, &self.now, now());
        if self.task.book.already_answered(&gate.card) {
            return refuse("the owner already answered this call in words. Follow his reply or end with fail");
        }
        Ok(gate)
    }

    /// From here on it counts as something that may have happened.
    pub(super) fn write_down(&mut self, risk: Risk, page: &str, control: &str) -> Result<(), Stop> {
        if risk.may_be_repeated() {
            self.task.book.turn_page();
            return Ok(());
        }
        // a form has the same heading for everybody and "Sil" is the same for every alarm, so it takes all that was written
        // or what was opened before to tell one step from another
        let content = match (self.written.join(" · "), self.trail.last()) {
            (written, _) if !written.is_empty() => written,
            (_, Some(opened)) => format!("{opened}: {control}"),
            (_, None) => control.to_owned(),
        };
        let intended = self.task.book.intend(risk, &self.now, page, &content, now())?;
        if intended.is_err() {
            self.not_elsewhere()?;
        }
        intended.or_else(refuse)
    }

    /// Ends this where the same is done in another chat. Nobody has to think about what to do then.
    pub(super) fn not_elsewhere(&self) -> Result<(), Stop> {
        self.task.book.done_elsewhere().map_or(Ok(()), |text| Err(Stop::Ended(Box::new(Outcome::Failed(text)))))
    }

    /// What the phone said about the press.
    pub(super) fn settle(&mut self, risk: Option<Risk>, state: State) -> Result<(), Stop> {
        if risk.is_some() { Ok(self.task.book.settle(state)?) } else { Ok(()) }
    }
}

/// Whether every word of a text can be read, wherever it stands. Pages often show a time and a place in two labels.
fn stands_on(text: &str, screen: &Screen, told: &str) -> bool {
    let page = fold(&screen.items.iter().map(Item::text).chain([told.to_owned()]).collect::<Vec<_>>().join(" . "));
    let text = fold(text);
    !text.trim().is_empty() && text.split_whitespace().all(|word| page.contains(&format!(" {word} ")))
}

/// Whether a text stands there word for word. In all that was shown in a request single words and digits stand somewhere, whatever is made of them.
fn is_quoted(text: &str, page: &str) -> bool {
    let text = fold(text);
    !text.trim().is_empty() && fold(page).contains(&text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::page;

    #[test]
    fn only_what_can_be_read_is_handed_on() {
        let forecast = page(&[(48, 0, "Cumartesi, 26 Aralık", ""), (48, 0, "Kar yağışı", "-2° / -7°"), (9, 1, "Bot, 49,90 €", "")]);
        for text in ["Kar yağışı", "26 Aralık Cumartesi", "Kar yağışı, -2° / -7°", "49,90 €", "15:00"] {
            assert!(stands_on(text, &forecast, "Yarın: 15:00 Dişçi."), "{text}");
        }
        for text in ["Kar yağacak", "-3°", "2026-12-26", "49 €, 95", "", "15:30"] {
            assert!(!stands_on(text, &forecast, "Yarın: 15:00 Dişçi."), "{text}");
        }
    }

    #[test]
    fn of_a_page_that_is_gone_only_a_quotation_is_handed_on() {
        let before = "heading \"Review the change\"\ntext \"To pay now\" = €0.70\ntext \"New price\" = €23.60\nbutton \"Bot, 49,90 €\"";
        for text in ["€0.70", "0.70 €", "To pay now €0.70", "new price", "49,90 €"] {
            assert!(is_quoted(text, before), "{text}");
        }
        for text in ["€23.70", "€0.60", "0.7", "price new", " . ", ""] {
            assert!(!is_quoted(text, before), "{text}");
        }
    }
}
