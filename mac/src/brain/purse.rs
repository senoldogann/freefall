//! How much may be spent on thinking that is paid for by use. Everybody who thinks about one request of the owner shares one purse,
//! and nobody asks before it has said that there is enough left. All purses of a day take out of one till.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::civil::Date;
use tracing::warn;

use super::BrainError;
use crate::core::provider::Span;

/// Every sum here is in billionths of a dollar, without tax.
pub const DOLLAR: u64 = 1_000_000_000;

/// As long as an answer is coming in, the longest one is held for it: 8,000 tokens, $0.08 with Sonnet 5.6. The next question may be asked before that is
/// over, so a limit below two of them is reached although little was spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub request: u64,
    pub day: u64,
}

/// Why nothing is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Empty {
    Limit(Span),
    /// Nobody could say afterwards what was spent.
    NotKept,
}

impl From<Empty> for BrainError {
    fn from(empty: Empty) -> Self {
        match empty {
            Empty::Limit(span) => Self::Spent(span),
            Empty::NotKept => Self::NotKept,
        }
    }
}

/// Keeps what a day has cost where it is still found after the program was ended.
pub trait Count: Send {
    fn today(&self) -> Date;
    /// Returns whether it is written down. If not, nothing is spent.
    fn write(&mut self, day: Date, used: u64) -> bool;
}

/// Counts for as long as the program runs.
struct Passing(Date);

impl Count for Passing {
    fn today(&self) -> Date {
        self.0
    }

    fn write(&mut self, _: Date, _: u64) -> bool {
        true
    }
}

struct Day {
    day: Date,
    /// What is held for answers that are still open included: if the program is ended meanwhile, that is what may have been paid.
    used: u64,
    /// Without it nothing is given out.
    count: Option<Box<dyn Count>>,
}

impl Day {
    /// Begins a new day. A clock that was put back makes none: the money of the later day is spent all the same. If it was wrong by more than a journey
    /// can explain, the days go on from today, with what was spent.
    fn turn(&mut self) {
        let Some(today) = self.count.as_ref().map(|count| count.today()) else { return };
        if today > self.day {
            (self.day, self.used) = (today, 0);
        } else if today.tomorrow().is_ok_and(|tomorrow| self.day > tomorrow) {
            self.day = today;
        }
    }

    fn write(&mut self, used: u64) -> bool {
        let is_written = self.count.as_mut().is_some_and(|count| count.write(self.day, used));
        if is_written {
            self.used = used;
        }
        is_written
    }
}

/// What all requests of a day have cost together.
#[derive(Clone)]
pub struct Till(Arc<Mutex<Day>>);

impl Till {
    /// `used` was spent on `day`.
    pub fn new(day: Date, used: u64, count: impl Count + 'static) -> Self {
        Self(Arc::new(Mutex::new(Day { day, used, count: Some(Box::new(count)) })))
    }

    /// Where nobody knows what was spent already, or nobody can write it down.
    pub fn shut() -> Self {
        Self(Arc::new(Mutex::new(Day { day: Date::MIN, used: 0, count: None })))
    }

    pub fn is_shut(&self) -> bool {
        self.day().count.is_none()
    }

    pub fn used(&self) -> u64 {
        let mut day = self.day();
        day.turn();
        day.used
    }

    /// Returns the day it is counted on. Two requests may ask at the same moment, so the limit is looked at here.
    fn take(&self, sum: u64, limit: u64) -> Result<Date, Empty> {
        let mut day = self.day();
        day.turn();
        let used = day.used.saturating_add(sum);
        if used > limit {
            return Err(Empty::Limit(Span::Day));
        }
        if day.write(used) { Ok(day.day) } else { Err(Empty::NotKept) }
    }

    /// What is spent already counts whether there is enough or not, and also if it can be written down only the next time.
    fn add(&self, sum: u64) {
        let mut day = self.day();
        day.turn();
        day.used = day.used.saturating_add(sum);
        let used = day.used;
        if !day.write(used) {
            warn!("less was written down than was spent");
        }
    }

    /// Of a day that is over nothing comes back.
    fn give_back(&self, on: Date, sum: u64) {
        let mut day = self.day();
        let used = day.used.saturating_sub(sum);
        if sum > 0 && day.day == on && !day.write(used) {
            warn!("more was written down than was spent");
        }
    }

    fn day(&self) -> MutexGuard<'_, Day> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Book {
    limits: Limits,
    used: u64,
    /// For questions whose answer is still open.
    held: u64,
}

/// One for each request of the owner.
#[derive(Clone)]
pub struct Purse {
    book: Arc<Mutex<Book>>,
    till: Till,
}

impl Purse {
    /// For a program that keeps nothing, after so much was used today.
    pub fn new(limits: Limits, used_today: u64) -> Self {
        Self::of(limits, &Till::new(Date::ZERO, used_today, Passing(Date::ZERO)))
    }

    pub fn of(limits: Limits, till: &Till) -> Self {
        Self { book: Arc::new(Mutex::new(Book { limits, used: 0, held: 0 })), till: till.clone() }
    }

    /// What this request has cost. As long as an answer is still coming in, that is as much as it may become.
    pub fn used(&self) -> u64 {
        let book = self.book();
        book.used.saturating_add(book.held)
    }

    /// The next request of the same talk has the whole limit of a request again. What the day has cost stays.
    pub fn renew(&self) {
        self.book().used = 0;
    }

    /// What is left, and which of the two limits it is up to.
    fn left(&self, book: &Book) -> (u64, Span) {
        let (request, day) = (book.limits.request.saturating_sub(book.used.saturating_add(book.held)), book.limits.day.saturating_sub(self.till.used()));
        if day <= request { (day, Span::Day) } else { (request, Span::Request) }
    }

    /// Holds enough for a question that costs `question` at most and an answer of `least` to `most` tokens at the price of `token` each, or says
    /// what is in the way. It is written down before it returns.
    pub(super) fn hold(&self, question: u64, token: u64, least: u64, most: u64) -> Result<Held, Empty> {
        let mut book = self.book();
        let (left, span) = self.left(&book);
        if left < question.saturating_add(least.saturating_mul(token)) {
            return Err(Empty::Limit(span));
        }
        let answer = ((left - question) / token).min(most);
        let sum = question + answer * token;
        let day = self.till.take(sum, book.limits.day)?;
        book.held += sum;
        Ok(Held { purse: self.clone(), day, sum, answer, counts: question, question, span })
    }

    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Purse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let book = self.book();
        formatter.debug_struct("Purse").field("limits", &book.limits).field("used", &book.used).field("held", &book.held).finish()
    }
}

/// The same purse, not one with the same in it.
impl PartialEq for Purse {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.book, &other.book)
    }
}

impl Eq for Purse {}

/// What is held for one question. When it goes, what was really used is counted and the rest is free again, also if nobody hears the end of
/// the answer. Until an answer begins that is the question. A thought that was broken off before its first sign may cost its question (`count_question`); the
/// question is counted by its bytes, three to four times its tokens, which leaves room for that.
pub(super) struct Held {
    purse: Purse,
    day: Date,
    sum: u64,
    /// How many tokens the answer may have.
    pub answer: u64,
    pub counts: u64,
    /// What the question may cost by itself.
    question: u64,
    /// The limit that is reached first.
    pub span: Span,
}

impl Held {
    /// One try is lost and another is to follow: it counts at once, if there is so much beside what is held, and that is for the next one.
    pub(super) fn count_lost(&mut self) -> Result<(), Empty> {
        let mut book = self.purse.book();
        let (left, span) = self.purse.left(&book);
        if left < self.counts {
            return Err(Empty::Limit(span));
        }
        self.purse.till.take(self.counts, book.limits.day)?;
        book.used = book.used.saturating_add(self.counts);
        self.counts = 0;
        Ok(())
    }

    /// The answer has begun, and what it costs is told at its end only.
    pub(super) fn count_all(&mut self) {
        self.counts = self.sum;
    }

    /// It began and broke off before its first word. Reading the question may be paid for all the same ("you may still be charged for the prompt
    /// processing cost by the upstream provider, even if no content is generated", openrouter.ai/docs/api-reference/errors, read 2026-12-30), the answer is not.
    pub(super) fn count_question(&mut self) {
        self.counts = self.question;
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut book = self.purse.book();
        book.held -= self.sum;
        book.used = book.used.saturating_add(self.counts);
        if self.counts > self.sum {
            self.purse.till.add(self.counts - self.sum);
        } else {
            self.purse.till.give_back(self.day, self.sum - self.counts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearer_limit_counts_and_what_is_held_is_not_given_twice() {
        let left = |purse: &Purse| purse.left(&purse.book());
        let limits = Limits { request: 1000, day: 5000 };
        assert_eq!(left(&Purse::new(limits, 0)), (1000, Span::Request));
        // more was used than is allowed today
        assert_eq!(left(&Purse::new(limits, 9000)), (0, Span::Day));

        let purse = Purse::new(limits, 4500);
        let mut held = purse.hold(100, 10, 5, 30).expect("enough");
        assert_eq!((held.answer, left(&purse), purse.used()), (30, (100, Span::Day), 400));
        assert_eq!(purse.hold(60, 10, 5, 30).err(), Some(Empty::Limit(Span::Day)), "only 4 tokens are left for an answer");
        assert_eq!(purse.clone().hold(45, 10, 5, 30).expect("a short answer").answer, 5, "it may be no longer than what is left");
        assert_eq!(purse.used(), 445, "it never began, so its question counts");
        held.counts = 56;
        assert_eq!((held.count_lost(), held.counts, purse.used()), (Err(Empty::Limit(Span::Day)), 56, 445));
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
            assert_eq!(purse.hold(501, 10, 50, 99).err(), Some(Empty::Limit(span)));
            assert_eq!(purse.used(), 0, "nothing is held for what is not asked");
            assert_eq!(purse.hold(500, 10, 50, 99).expect("exactly enough").answer, 50);
            let mut held = purse.hold(250, 10, 0, 0).expect("half of what is left");
            assert_eq!((held.count_lost(), purse.used()), (Ok(()), 1000));
            held.counts = 1;
            assert_eq!(held.count_lost(), Err(Empty::Limit(span)));
        }
    }

    /// Keeps what it was told last, where a test can see it. It can be broken, and its clock can be set.
    #[derive(Clone)]
    struct Disk(Arc<Mutex<Platter>>);

    /// The clock, what was written, and whether it can be written on.
    type Platter = (Date, Vec<(Date, u64)>, bool);

    impl Disk {
        fn new(day: Date) -> Self {
            Self(Arc::new(Mutex::new((day, Vec::new(), true))))
        }

        fn last(&self) -> Option<(Date, u64)> {
            self.0.lock().expect("a disk").1.last().copied()
        }

        fn set(&self, day: Date) {
            self.0.lock().expect("a disk").0 = day;
        }

        fn is_whole(&self, is_whole: bool) {
            self.0.lock().expect("a disk").2 = is_whole;
        }
    }

    impl Count for Disk {
        fn today(&self) -> Date {
            self.0.lock().expect("a disk").0
        }

        fn write(&mut self, day: Date, used: u64) -> bool {
            let mut disk = self.0.lock().expect("a disk");
            if disk.2 {
                disk.1.push((day, used));
            }
            disk.2
        }
    }

    const LIMITS: Limits = Limits { request: 1000, day: 1500 };

    fn day(number: i8) -> Date {
        Date::constant(2026, 12, number)
    }

    #[test]
    fn the_most_is_on_the_disk_before_the_question_goes_and_the_truth_after_it() {
        let disk = Disk::new(day(28));
        let till = Till::new(day(28), 200, disk.clone());
        let held = Purse::of(LIMITS, &till).hold(100, 10, 5, 30).expect("enough");
        assert_eq!(disk.last(), Some((day(28), 600)), "whoever is ended now may have paid all of it");
        drop(held);
        assert_eq!(disk.last(), Some((day(28), 300)));
        // two requests of a day take out of the same till
        let (one, other) = (Purse::of(LIMITS, &till), Purse::of(LIMITS, &till));
        let mut held = one.hold(900, 10, 0, 0).expect("enough");
        assert_eq!(other.hold(301, 10, 0, 0).err(), Some(Empty::Limit(Span::Day)));
        // it cost more than anybody thought
        held.counts = 1100;
        drop(held);
        assert_eq!((disk.last(), one.used(), other.used()), (Some((day(28), 1400)), 1100, 0));
    }

    /// The worst that can happen: all three have looked at what is left before any of them takes something.
    #[test]
    fn of_three_that_ask_at_the_same_moment_not_all_go_through() {
        let till = Till::new(Date::ZERO, 600, Passing(Date::ZERO));
        let purses = [0; 3].map(|_| Purse::of(LIMITS, &till));
        let wanted = purses.each_ref().map(|purse| purse.left(&purse.book()).0.min(500));
        assert_eq!(wanted, [500; 3], "each of them fits alone");
        assert_eq!(wanted.map(|sum| till.take(sum, LIMITS.day).is_ok()), [true, false, false]);
        assert_eq!(till.used(), 1100);
    }

    #[test]
    fn what_cannot_be_written_is_not_spent() {
        let disk = Disk::new(day(28));
        let till = Till::new(day(28), 0, disk.clone());
        let purse = Purse::of(LIMITS, &till);
        disk.is_whole(false);
        assert_eq!((purse.hold(100, 10, 5, 30).err(), purse.used(), till.used()), (Some(Empty::NotKept), 0, 0));
        disk.is_whole(true);
        let held = purse.hold(100, 10, 5, 30).expect("enough");
        disk.is_whole(false);
        drop(held);
        assert_eq!((till.used(), disk.last()), (400, Some((day(28), 400))), "too much is counted then, and never too little");
        // what an answer cost beyond that is not forgotten because the disk was full just then
        disk.is_whole(true);
        let mut held = purse.hold(100, 10, 5, 30).expect("enough");
        held.counts = 700;
        disk.is_whole(false);
        drop(held);
        disk.is_whole(true);
        drop(Purse::of(LIMITS, &till).hold(100, 10, 0, 0).expect("enough"));
        assert_eq!(disk.last(), Some((day(28), 1200)));
        assert_eq!(Purse::of(LIMITS, &Till::shut()).hold(1, 1, 0, 0).err(), Some(Empty::NotKept));
    }

    #[test]
    fn a_day_begins_only_when_a_later_one_comes() {
        let disk = Disk::new(day(28));
        let till = Till::new(day(28), 1400, disk.clone());
        disk.set(day(27));
        assert_eq!(till.used(), 1400, "a clock that is put back gives nothing back");
        let held = Purse::of(LIMITS, &till).hold(100, 10, 0, 0).expect("the rest");
        disk.set(day(29));
        assert_eq!(till.used(), 0);
        let other = Purse::of(LIMITS, &till).hold(700, 10, 0, 0).expect("a new day");
        drop(held);
        assert_eq!((till.used(), disk.last()), (700, Some((day(29), 700))), "what was held yesterday does not come back today");
        drop(other);
        // a clock that was months ahead once must not make one day of them
        let far = Till::new(Date::constant(2027, 6, 1), 1400, disk.clone());
        assert_eq!(far.used(), 1400);
        disk.set(day(30));
        assert_eq!(far.used(), 0);
    }
}
