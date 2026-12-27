//! What needs no thought, and how that is learned.

use tokio::sync::mpsc;
use tracing::{info, warn};

use super::{Service, now};
use crate::abilities::{self, Deed, Work};
use crate::agent::{Outcome, Report};
use crate::brain::Thinker;
use crate::core::action::{self, Action};
use crate::core::catalog::Catalog;
use crate::core::habit::Habit;
use crate::core::job::Alone;
use crate::core::lesson::{self, Nothing, Stretch};
use crate::core::{fact, habit, links, rephrase as others};
use crate::store::StoreError;
use crate::{memory, teacher};

/// What somebody learned while nobody waited for it.
pub(super) enum Lesson {
    Habit { pattern: String, stretch: Stretch },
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

/// Where it begins.
pub(super) enum Way {
    /// On what he looks at.
    FromPage,
    /// In this app, whatever is in front.
    ToApp(String),
    /// On a page of the settings, or on what he looks at if a button there has its name.
    ToPage,
    /// The phone only has to be told, or a link leads there. An app that he wants closed does not have to come to the front first, and one that
    /// is opened at a link would only be opened twice.
    Nowhere,
}

impl Known {
    pub(super) fn way(&self, catalog: &Catalog) -> Way {
        let has_search_link = |app: &str, words: &str| catalog.find(app).is_some_and(|app| links::search(&app.bundle_id, words).is_some());
        match self.lines.first().map(|line| action::parse(line)) {
            None | Some(Ok(Action::Open { link: Some(_), .. })) => Way::Nowhere,
            Some(Ok(Action::Find { app, words })) if has_search_link(&app, &words) => Way::Nowhere,
            Some(Ok(Action::Open { app, .. } | Action::Find { app, .. })) => Way::ToApp(app),
            Some(Ok(Action::Deed(_))) if self.is_page() => Way::ToPage,
            Some(Ok(Action::Deed(_))) => Way::Nowhere,
            Some(_) => Way::FromPage,
        }
    }

    /// It only goes to a page of this name, which many apps have.
    pub(super) fn is_page(&self) -> bool {
        self.lines.first().is_some_and(|line| matches!(action::parse(line), Ok(Action::Deed(Deed { work: Work::Page(_), .. }))))
    }
}

impl Service {
    /// What to do for a request that was carried out before, or that anybody can understand.
    pub(super) fn known(&self, words: &str, catalog: &Catalog, before: Option<(&str, &str)>) -> Option<Known> {
        // nobody has to think about what `obey` answers
        if self.keeper.command(words, now().date()).is_some() {
            return Some(Known { from: From::Memory, pattern: None, lines: Vec::new() });
        }
        let names = self.keeper.names(now().date());
        // no way that was learned is faster than what the phone does at once
        if let Some(lines) = abilities::known(words, &names, catalog) {
            return Some(Known { from: From::Ability, pattern: None, lines });
        }
        if let Some((pattern, lines)) = habit::recall_after(self.habits.all(), words, &names, before)
            && !habit::is_wrong_for(&self.keeper.about(words, now().date()), words, &pattern, &lines)
        {
            return Some(Known { from: From::Habit, pattern: Some(pattern), lines });
        }
        let name = habit::app_to_open(words)?;
        let app = catalog.to_open(fact::meant(&names, &name).unwrap_or(&name))?;
        Some(Known { from: From::App, pattern: None, lines: vec![format!("open \"{}\"", app.name), format!("done \"{name} açık.\"")] })
    }

    /// The same for a part of a job.
    pub(super) fn known_part(&self, part: &Alone, catalog: &Catalog) -> Option<Known> {
        let is_its_app = |name: &str| catalog.find(name).zip(catalog.find(&part.app)).is_some_and(|(app, own)| app.bundle_id == own.bundle_id);
        let known = |said: &str| self.known(said, catalog, None).map(|known| ((known.from, known.pattern), known.lines));
        lesson::for_part(part, is_its_app, known).map(|((from, pattern), lines)| Known { from, pattern, lines })
    }

    /// What follows from how something went that was done by this habit, or by nobody but whoever thought. `is_in_reach`: it was done on the screen.
    pub(super) fn draw_lesson(&mut self, said: &str, pattern: Option<&str>, report: &Report, is_in_reach: bool) -> Result<(), StoreError> {
        let is_cut = pattern.is_some_and(|pattern| self.habits.all().iter().any(|habit| habit.pattern == pattern && habit.is_cut));
        if let Some(pattern) = pattern {
            self.habits.use_one(pattern, !report.is_out_of_date, now())?;
        }
        // what is known already and still right needs no other lesson
        let is_new = pattern.is_none() || report.is_out_of_date || (is_cut && report.gap.is_none());
        // and where nobody had to think there is none
        if is_new && is_in_reach && report.thoughts > 0 {
            let broken = pattern.and_then(|pattern| self.habits.all().iter().find(|habit| habit.pattern == pattern)).cloned();
            if let Err(why) = self.teach(said, report, broken) {
                info!(why = why.kind(), "nothing learned");
            }
        }
        Ok(())
    }

    /// Has a habit made of what just worked, while nobody waits for it. `broken` is the one that did not lead there any more.
    fn teach(&self, said: &str, report: &Report, broken: Option<Habit>) -> Result<(), Nothing> {
        let result = match &report.outcome {
            Outcome::Done(text) | Outcome::Answer(text) => text.clone(),
            _ => return Err(Nothing::Unfinished),
        };
        // what he only wants known is no work to do again
        if memory::is_telling(said) {
            return Err(Nothing::Telling);
        }
        if lesson::is_to_an_unsaid_place(&report.way, said) || self.talk.just_now().is_some_and(|(_, heard)| lesson::is_about(&report.way, heard, said)) {
            return Err(Nothing::Elsewhere);
        }
        let Stretch { lines: way, is_cut } = lesson::stretch(&report.way, report.gap)?;
        let (said, page, tell) = (said.to_owned(), report.page.clone(), self.lessons.0.clone());
        let (thinker, names, facts) = (self.talk.thinker.clone(), self.keeper.names(now().date()), self.keeper.about(&said, now().date()));
        tokio::spawn(async move {
            let learned = match teacher::learn(&thinker, &teacher::Finished { said: &said, way: &way, result: &result, page: &page, names: &names, facts: &facts }).await {
                Ok(learned) => learned,
                Err(error) => return warn!(%error, "the teacher failed"),
            };
            match learned.and_then(|(pattern, lines)| Ok((habit::place(broken.as_ref(), &said, &names, &pattern, &lines)?, lines))) {
                Ok((pattern, lines)) => {
                    drop(tell.send(Lesson::Habit { pattern: pattern.clone(), stretch: Stretch { lines: lines.clone(), is_cut } }));
                    rephrase(&thinker, pattern, &lines, &tell).await;
                }
                Err(why) => info!(why = why.kind(), "nothing learned"),
            }
        });
        Ok(())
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
