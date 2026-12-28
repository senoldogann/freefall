//! How much may be spent on thinking that is paid for by use. Everybody who thinks about one request of the owner shares one purse,
//! and nobody asks before it has said that there is enough left.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::core::provider::Span;

/// Every sum here is in billionths of a dollar, without tax.
pub const DOLLAR: u64 = 1_000_000_000;

/// As long as an answer is coming in, the longest one is held for it: 16,000 tokens, $0.16 with Sonnet 5.6. The next question may be asked before that is
/// over, so a limit below two of them is reached although little was spent.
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

/// One for each request of the owner. How much of the day is spent already is told by whoever keeps count of the days, and `used` is what this
/// request adds to it.
#[derive(Clone)]
pub struct Purse(Arc<Mutex<Book>>);

impl Purse {
    pub fn new(limits: Limits, used_today: u64) -> Self {
        Self(Arc::new(Mutex::new(Book { limits, before: used_today, used: 0, held: 0 })))
    }

    /// What this request has cost. As long as an answer is still coming in, that is as much as it may become.
    pub fn used(&self) -> u64 {
        let book = self.book();
        book.used + book.held
    }

    /// Holds enough for a question that costs `question` at most and an answer of `least` to `most` tokens at the price of `token` each, or says
    /// which limit is in the way.
    pub(super) fn hold(&self, question: u64, token: u64, least: u64, most: u64) -> Result<Held, Span> {
        let mut book = self.book();
        let (left, span) = book.left();
        if left < question + least * token {
            return Err(span);
        }
        let answer = ((left - question) / token).min(most);
        let sum = question + answer * token;
        book.held += sum;
        Ok(Held { purse: self.clone(), sum, answer, counts: question, span })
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
    sum: u64,
    /// How many tokens the answer may have.
    pub answer: u64,
    pub counts: u64,
    /// The limit that is reached first.
    pub span: Span,
}

impl Held {
    /// One try is lost and another is to follow: it counts at once, if there is so much beside what is held, and that is for the next one.
    pub(super) fn count_lost(&mut self) -> Result<(), Span> {
        let mut book = self.purse.book();
        let (left, span) = book.left();
        if left < self.counts {
            return Err(span);
        }
        book.used += self.counts;
        self.counts = 0;
        Ok(())
    }

    /// The answer has begun, and what it costs is told at its end only.
    pub(super) fn count_all(&mut self) {
        self.counts = self.sum;
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut book = self.purse.book();
        book.held -= self.sum;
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
        let mut held = purse.hold(100, 10, 5, 30).expect("enough");
        assert_eq!((held.answer, left(&purse), purse.used()), (30, (100, Span::Day), 400));
        assert_eq!(purse.hold(60, 10, 5, 30).err(), Some(Span::Day), "only 4 tokens are left for an answer");
        assert_eq!(purse.clone().hold(45, 10, 5, 30).expect("a short answer").answer, 5, "it may be no longer than what is left");
        assert_eq!(purse.used(), 445, "it never began, so its question counts");
        held.counts = 56;
        assert_eq!((held.count_lost(), held.counts, purse.used()), (Err(Span::Day), 56, 445));
        held.counts = 5;
        assert_eq!((held.count_lost(), held.counts, purse.used()), (Ok(()), 0, 450));
        held.counts = 120;
        drop(held);
        assert_eq!((purse.used(), left(&purse).0), (170, 330));
        purse.hold(100, 10, 5, 10).expect("enough").count_all();
        assert_eq!(purse.used(), 370);
    }

    #[test]
    fn what_is_exactly_enough_is_enough_for_both_limits() {
        for (limits, before, span) in [(Limits { request: 1000, day: 9000 }, 0, Span::Request), (Limits { request: 9000, day: 9000 }, 8000, Span::Day)] {
            let purse = Purse::new(limits, before);
            assert_eq!(purse.hold(501, 10, 50, 99).err(), Some(span));
            assert_eq!(purse.used(), 0, "nothing is held for what is not asked");
            assert_eq!(purse.hold(500, 10, 50, 99).expect("exactly enough").answer, 50);
            let mut held = purse.hold(250, 10, 0, 0).expect("half of what is left");
            assert_eq!((held.count_lost(), purse.used()), (Ok(()), 1000));
            held.counts = 1;
            assert_eq!(held.count_lost(), Err(span));
        }
    }
}
