//! What needs no thought, and how that is learned.

use tokio::sync::mpsc;
use tracing::{info, warn};

use super::work::Wish;
use super::{Service, now};
use crate::abilities;
use crate::agent::Report;
use crate::brain::Thinker;
use crate::core::catalog::Catalog;
use crate::core::habit::Habit;
use crate::core::job::Alone;
use crate::core::lesson::{self, Nothing, Stretch};
use crate::core::{habit, precedent, rephrase as others};
use crate::here::speaking;
use crate::language::Language;
use crate::store::StoreError;
use crate::{memory, teacher};

/// What somebody learned while nobody waited for it.
pub(super) enum Lesson {
    /// In the language of the request it came from, whatever the app says by then.
    Habit { pattern: String, stretch: Stretch, language: Language },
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
    /// It only goes to a page of this name, which many apps have.
    pub(super) fn is_page(&self) -> bool {
        speaking::is_page(&self.lines)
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
        abilities::opening(words, &names, catalog).filter(|_| !abilities::may_be_an_answer(words, before)).map(|lines| Known { from: From::App, pattern: None, lines })
    }

    /// The same for a part of a job.
    pub(super) fn known_part(&self, part: &Alone, catalog: &Catalog) -> Option<Known> {
        let is_its_app = |name: &str| catalog.find(name).zip(catalog.find(&part.app)).is_some_and(|(app, own)| app.bundle_id == own.bundle_id);
        let known = |said: &str| self.known(said, catalog, None).map(|known| ((known.from, known.pattern), known.lines));
        lesson::for_part(part, is_its_app, known).map(|((from, pattern), lines)| Known { from, pattern, lines })
    }

    /// What follows from how something went that was done by this habit, or by nobody but whoever thought. `is_in_reach`: it was done on the screen. `heard`: what he had heard right before it.
    pub(super) fn draw_lesson(&mut self, said: &str, pattern: Option<&str>, report: &Report, is_in_reach: bool, heard: Option<&str>) -> Result<(), StoreError> {
        let is_cut = pattern.is_some_and(|pattern| self.habits.all().iter().any(|habit| habit.pattern == pattern && habit.is_cut));
        if let Some(pattern) = pattern {
            self.habits.use_one(pattern, !report.is_out_of_date, now())?;
        }
        // what is known already and still right needs no other lesson
        let is_new = pattern.is_none() || report.is_out_of_date || (is_cut && report.gap.is_none());
        // where nobody had to think there is none
        if is_new && is_in_reach && report.thoughts > 0 {
            let broken = pattern.and_then(|pattern| self.habits.all().iter().find(|habit| habit.pattern == pattern)).cloned();
            if let Err(why) = self.teach(said, report, broken, heard) {
                info!(why = why.kind(), "nothing learned");
            }
        }
        Ok(())
    }

    /// Has a habit made of what just worked, while nobody waits for it. `broken` is the one that did not lead there any more.
    fn teach(&self, said: &str, report: &Report, broken: Option<Habit>, heard: Option<&str>) -> Result<(), Nothing> {
        // what he only wants known is no work to do again
        let elsewhere = heard.is_some_and(|heard| lesson::is_about(&report.way, heard, said));
        let ready = teacher::ready(said, report, memory::is_telling(said), elsewhere)?;
        let (said, tell) = (said.to_owned(), self.lessons.0.clone());
        let (thinker, names, facts) = (self.talk.thinker.clone(), self.keeper.names(now().date()), self.keeper.about(&said, now().date()));
        let language = Language::now();
        tokio::spawn(language.during(async move {
            let learned = match teacher::lesson(&thinker, &said, &names, &facts, &ready, broken.as_ref()).await {
                Ok(learned) => learned,
                Err(error) => return warn!(%error, "the teacher failed"),
            };
            match learned {
                Ok((pattern, stretch)) => {
                    let lines = stretch.lines.clone();
                    drop(tell.send(Lesson::Habit { pattern: pattern.clone(), stretch, language }));
                    // other ways of saying it are made of Turkish endings; in English the exact words are known, with other names in them
                    if language == Language::Turkish {
                        rephrase(&thinker, pattern, &lines, &tell).await;
                    }
                }
                Err(why) => info!(why = why.kind(), "nothing learned"),
            }
        }));
        Ok(())
    }

    /// Has somebody think, one after the other, how else he may ask for what was learned before anybody thought about that.
    pub(super) fn find_other_words(&mut self) -> Result<(), StoreError> {
        self.habits.keep(others::checked(self.habits.all()))?;
        let habits: Vec<_> = self.habits.all().iter().filter(|habit| habit.of.is_none() && !habit.is_rephrased && habit.language == Language::Turkish).cloned().collect();
        let (thinker, tell) = (self.talk.thinker.clone(), self.lessons.0.clone());
        tokio::spawn(Language::Turkish.during(async move {
            for habit in habits {
                rephrase(&thinker, habit.pattern, &habit.lines, &tell).await;
            }
        }));
        Ok(())
    }
}

impl Service {
    /// How something like this was done another day, for a request of his that somebody has to think about.
    pub(super) fn way_for(&self, wish: &Wish<'_>, catalog: &Catalog) -> Option<Habit> {
        self.way_like(wish.words, catalog).filter(|_| wish.is_watched && wish.is_called && wish.attachment.is_none() && wish.share.is_none())
    }

    /// Whoever says "hayır, o değil" is not to get once more what is about to be forgotten.
    pub(super) fn way_like(&self, said: &str, catalog: &Catalog) -> Option<Habit> {
        precedent::most_like(self.keeper.ways.all(), said, catalog).filter(|_| !habit::is_correction(said)).cloned()
    }

    /// Counts whether the way of another day has helped, and keeps this one if it was long. `approved`: whom he has agreed to write to or call in it. `heard` as in `draw_lesson`.
    pub(super) fn keep_way(&mut self, said: &str, told: Option<&Habit>, report: &Report, approved: &[String], heard: Option<&str>) -> Result<(), StoreError> {
        if let Some((told, has_helped)) = told.zip(teacher::has_helped(&report.outcome, report.thoughts)) {
            info!(has_helped, thoughts = report.thoughts, "a way was told");
            self.keeper.ways.use_one(&told.pattern, has_helped, now())?;
        }
        match teacher::way_to_keep(said, report, approved, heard, &self.catalog) {
            None => Ok(()),
            Some(Ok(lines)) => {
                info!(lines = lines.len(), "a way is kept");
                self.keeper.ways.learn(said, lines, now())
            }
            Some(Err(why)) => {
                info!(why, "no way is kept");
                Ok(())
            }
        }
    }
}

async fn rephrase(thinker: &Thinker, pattern: String, lines: &[String], tell: &mpsc::UnboundedSender<Lesson>) {
    match teacher::rephrase(thinker, &pattern, lines).await {
        Ok(others) => drop(tell.send(Lesson::Others { pattern, others })),
        Err(error) => warn!(%error, "nobody thought of other ways to say it"),
    }
}
