//! What needs no thought, and how that is learned.

use tokio::sync::mpsc;
use tracing::{info, warn};

use super::{Service, now};
use crate::abilities::{self, Deed, Work};
use crate::agent::{Outcome, Report};
use crate::brain::Thinker;
use crate::core::action::{self, Action};
use crate::core::catalog::Catalog;
use crate::core::{fact, habit, rephrase as others};
use crate::store::StoreError;
use crate::{memory, teacher};

/// What somebody learned while nobody waited for it.
pub(super) enum Lesson {
    Habit { pattern: String, lines: Vec<String> },
    /// Other ways to say what this pattern does.
    Others { pattern: String, others: Vec<String> },
}

/// How it is known, for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum From {
    Habit,
    Ability,
    App,
    Page,
    Memory,
}

/// A request that needs no thinking.
pub(super) struct Known {
    pub(super) from: From,
    /// Nil for what needs no habit, such as opening an app.
    pub(super) pattern: Option<String>,
    pub(super) lines: Vec<String>,
}

impl Known {
    /// The phone only has to be told, and an app that he wants closed does not have to come to the front first.
    pub(super) fn needs_no_page(&self) -> bool {
        self.lines.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Deed(_))))
    }

    /// It only goes to a page of this name, which many apps have.
    pub(super) fn is_page(&self) -> bool {
        self.lines.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Deed(Deed { work: Work::Page(_), .. }))))
    }
}

impl Service {
    /// What to do for a request that was carried out before, or that anybody can understand.
    pub(super) fn known(&self, words: &str, catalog: &Catalog) -> Option<Known> {
        // nobody has to think about what `obey` answers
        if self.keeper.command(words, now().date()).is_some() {
            return Some(Known { from: From::Memory, pattern: None, lines: Vec::new() });
        }
        let names = self.keeper.names(now().date());
        // no way that was learned is faster than what the phone does at once
        if let Some(lines) = abilities::known(words, &names, catalog) {
            return Some(Known { from: From::Ability, pattern: None, lines });
        }
        if let Some((pattern, lines)) = habit::recall(self.habits.all(), words, &names)
            && !habit::is_wrong_for(&self.keeper.about(words, now().date()), words, &pattern, &lines)
        {
            return Some(Known { from: From::Habit, pattern: Some(pattern), lines });
        }
        let name = habit::app_to_open(words)?;
        let app = catalog.to_open(fact::meant(&names, &name).unwrap_or(&name))?;
        Some(Known { from: From::App, pattern: None, lines: vec![format!("open \"{}\"", app.name), format!("done \"{name} açık.\"")] })
    }

    /// Has a habit made of what just worked, while nobody waits for it.
    pub(super) fn teach(&self, said: &str, report: &Report) {
        let result = match &report.outcome {
            Outcome::Done(text) | Outcome::Answer(text) => text.clone(),
            _ => return,
        };
        // what the app did by itself carries a date that will be over next time, and so does a question for the internet
        // and opening an app needs no lesson
        let is_only_open = report.way.iter().filter(|line| !line.starts_with("done")).all(|line| line.starts_with("open ") && !line.contains("\" at \""));
        // and what he only wants known is no work to do again
        if report.thoughts == 0 || report.has_gap || is_only_open || memory::is_telling(said) || report.way.iter().any(|line| ["alarm ", "timer ", "remind ", "event ", "agenda ", "weather ", "schedule ", "web "].iter().any(|order| line.starts_with(order))) {
            return;
        }
        let (said, way, page, tell) = (said.to_owned(), report.way.clone(), report.page.clone(), self.lessons.0.clone());
        let (thinker, names, facts) = (self.talk.thinker.clone(), self.keeper.names(now().date()), self.keeper.about(&said, now().date()));
        tokio::spawn(async move {
            match teacher::learn(&thinker, &teacher::Finished { said: &said, way: &way, result: &result, page: &page, names: &names, facts: &facts }).await {
                Ok(Some((pattern, lines))) => {
                    drop(tell.send(Lesson::Habit { pattern: pattern.clone(), lines: lines.clone() }));
                    rephrase(&thinker, pattern, &lines, &tell).await;
                }
                Ok(None) => info!("nothing to learn from that"),
                Err(error) => warn!(%error, "the teacher failed"),
            }
        });
    }

    /// Has somebody think, one after the other, how else he may ask for what was learned before anybody thought about that.
    pub(super) fn find_other_words(&mut self) -> Result<(), StoreError> {
        self.habits.keep(others::checked(self.habits.all()))?;
        let habits: Vec<_> = self.habits.all().iter().filter(|habit| habit.of.is_none() && !habit.is_rephrased).cloned().collect();
        let (thinker, tell) = (self.talk.thinker.clone(), self.lessons.0.clone());
        tokio::spawn(async move {
            for habit in habits {
                rephrase(&thinker, habit.pattern, &habit.lines, &tell).await;
            }
        });
        Ok(())
    }
}

async fn rephrase(thinker: &Thinker, pattern: String, lines: &[String], tell: &mpsc::UnboundedSender<Lesson>) {
    match teacher::rephrase(thinker, &pattern, lines).await {
        Ok(others) => drop(tell.send(Lesson::Others { pattern, others })),
        Err(error) => warn!(%error, "nobody thought of other ways to say it"),
    }
}
