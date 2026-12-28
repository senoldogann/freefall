//! How many tokens may be used for thinking that is paid for by use. Everybody who thinks about one request of the owner shares one purse,
//! and nobody asks before it has said that there is enough left.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::core::provider::Span;

/// Tokens of every kind, counted alike: read, written to the cache, read from it, and answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub request: u64,
    pub day: u64,
}

#[derive(Debug)]
struct Book {
    limits: Limits,
    /// Of the day, before this request.
    before: u64,
    used: u64,
    /// For questions whose answer is still open.
    held: u64,
}

impl Book {
    /// What is left, and which of the two limits it is up to.
    fn left(&self) -> (u64, Span) {
        let gone = self.used + self.held;
        let (request, day) = (self.limits.request.saturating_sub(gone), self.limits.day.saturating_sub(self.before + gone));
        if day <= request { (day, Span::Day) } else { (request, Span::Request) }
    }
}

/// One for each request of the owner. How much of the day is used already is told by whoever keeps count of the days, and `used` is what this
/// request adds to it.
#[derive(Clone)]
pub struct Purse(Arc<Mutex<Book>>);

impl Purse {
    pub fn new(limits: Limits, used_today: u64) -> Self {
        Self(Arc::new(Mutex::new(Book { limits, before: used_today, used: 0, held: 0 })))
    }

    /// What this request has used. As long as an answer is still coming in, that is as much as it may become.
    pub fn used(&self) -> u64 {
        let book = self.book();
        book.used + book.held
    }

    /// Holds enough for a question of at most `question` tokens and an answer of `least` to `most`, or says which limit is in the way.
    pub(super) fn hold(&self, question: u64, least: u64, most: u64) -> Result<Held, Span> {
        let mut book = self.book();
        let (left, span) = book.left();
        if left < question + least {
            return Err(span);
        }
        let answer = (left - question).min(most);
        book.held += question + answer;
        Ok(Held { purse: self.clone(), tokens: question + answer, answer, counts: question, span })
    }

    fn book(&self) -> MutexGuard<'_, Book> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Purse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.book().fmt(formatter)
    }
}

/// The same purse, not one with the same in it.
impl PartialEq for Purse {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Purse {}

/// What is held for one question. When it goes, what was really used is counted and the rest is free again, also if nobody hears the end of
/// the answer. Until an answer begins that is the question.
pub(super) struct Held {
    purse: Purse,
    tokens: u64,
    /// How long the answer may be.
    pub answer: u64,
    pub counts: u64,
    /// The limit that is reached first.
    pub span: Span,
}

impl Held {
    /// The answer has begun, and what it costs is told at its end only.
    pub(super) fn count_all(&mut self) {
        self.counts = self.tokens;
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut book = self.purse.book();
        book.held -= self.tokens;
        book.used += self.counts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearer_limit_counts_and_what_is_held_is_not_given_twice() {
        let left = |purse: &Purse| purse.book().left();
        let limits = Limits { request: 1000, day: 5000 };
        assert_eq!(left(&Purse::new(limits, 0)), (1000, Span::Request));
        // more was used than is allowed today
        assert_eq!(left(&Purse::new(limits, 9000)), (0, Span::Day));

        let purse = Purse::new(limits, 4500);
        let mut held = purse.hold(100, 50, 300).expect("enough");
        assert_eq!((held.answer, left(&purse), purse.used()), (300, (100, Span::Day), 400));
        assert_eq!(purse.hold(60, 50, 300).err(), Some(Span::Day), "only 40 are left for an answer");
        assert_eq!(purse.clone().hold(50, 50, 300).expect("a short answer").answer, 50, "it may be no longer than what is left");
        assert_eq!(purse.used(), 450, "it never began, so its question counts");
        assert_eq!(purse.hold(60, 0, 0).err(), Some(Span::Day), "a question alone may be too much, too");
        held.counts = 120;
        drop(held);
        assert_eq!((purse.used(), left(&purse).0), (170, 330));
        purse.hold(100, 50, 100).expect("enough").count_all();
        assert_eq!(purse.used(), 370);
    }
}
