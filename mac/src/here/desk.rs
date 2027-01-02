//! The book of this phone while several requests are done at once. Each of them reads and writes on a page of its own (`Page`), a `Keep` like any other. What it changes is joined with what the
//! others have written and is on the disk before anybody else may write.
//!
//! A job belongs to the request that is at it (`Keep::takes_up`): nobody else changes it meanwhile, so nobody ever writes back an older state of it. What a request is about to do for good is told
//! to all that are open beside it in the moment in which it is written down (`Trace`), so of two that want the same only the one that comes first does it. Whom it was told is written down as well
//! (`Job::beside`): iOS may end the app, and whoever is asked for again then is told once more.
//!
//! One lock is for all files in the folder of the book. Whoever changes plans, facts, habits, ways or maps reads them again in his turn (`Desk::turn`) and has written them before it is over. In a
//! turn nobody waits for anything but the disk, asks anybody or takes another turn, so no two can wait for each other.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::core::job::Job;
use crate::core::ledger::{Entry, State};
use crate::store::{Change, Keep, StoreError};

/// A step that cannot be undone and that another request has written down since this one is open. It stays here when the other one is over.
#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    pub job: String,
    /// What he asked for there.
    pub words: String,
    pub entry: Entry,
}

#[derive(Default)]
pub struct Desk(Mutex<Papers>);

/// What lies there, for whoever has his turn.
#[derive(Default)]
pub struct Papers {
    /// None as long as the book did not open.
    jobs: Option<Box<dyn Keep + Send>>,
    readers: Vec<Reader>,
    pages: u64,
}

/// A request that has a page.
struct Reader {
    number: u64,
    /// The jobs it is at.
    at: Vec<String>,
    beside: Vec<Trace>,
}

impl Reader {
    fn is_at(&self, id: &str) -> bool {
        self.at.iter().any(|other| other == id)
    }

    fn knows(&mut self, job: &Job, entry: &Entry) -> Option<&mut Trace> {
        self.beside.iter_mut().find(|trace| trace.job == job.id && trace.entry.key == entry.key)
    }

    /// Of a step, or of what has come of it since.
    fn hears(&mut self, job: &Job, entry: &Entry) {
        match self.knows(job, entry) {
            Some(trace) => trace.entry = entry.clone(),
            None => self.beside.push(Trace { job: job.id.clone(), words: job.words.clone(), entry: entry.clone() }),
        }
    }
}

impl Desk {
    pub fn turn(&self) -> MutexGuard<'_, Papers> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// For the request with this id, which is at its job from now on if no other one is (`Keep::takes_up`). None if the book did not open.
    pub fn page(self: &Arc<Self>, id: &str) -> Option<Page> {
        let mut papers = self.turn();
        papers.jobs.as_ref()?;
        let number = papers.pages;
        papers.pages += 1;
        papers.readers.push(Reader { number, at: Vec::new(), beside: Vec::new() });
        papers.take_up(number, id);
        let seen = papers.all();
        drop(papers);
        Some(Page { desk: self.clone(), number, seen })
    }
}

impl Papers {
    pub fn is_open(&self) -> bool {
        self.jobs.is_some()
    }

    /// Call while no request has a page.
    pub fn lay_out(&mut self, jobs: impl Keep + Send + 'static) {
        self.jobs = Some(Box::new(jobs));
    }

    pub fn put_away(&mut self) {
        self.jobs = None;
    }

    /// The jobs that no request is at.
    pub fn resting(&self) -> impl Iterator<Item = &Job> {
        self.jobs.iter().flat_map(|jobs| jobs.all()).filter(|job| !self.readers.iter().any(|reader| reader.is_at(&job.id)))
    }

    fn all(&self) -> Vec<Job> {
        self.jobs.as_ref().map(|jobs| jobs.all().to_vec()).unwrap_or_default()
    }

    /// The requests beside this one.
    fn others(&self, number: u64) -> impl Iterator<Item = &Reader> {
        self.readers.iter().filter(move |reader| reader.number != number)
    }

    fn is_anothers(&self, number: u64, id: &str) -> bool {
        self.others(number).any(|reader| reader.is_at(id))
    }

    fn take_up(&mut self, number: u64, id: &str) -> bool {
        if self.is_anothers(number, id) {
            return false;
        }
        let Self { jobs: Some(jobs), readers, .. } = self else { return true };
        if let Some(reader) = readers.iter_mut().find(|reader| reader.number == number).filter(|reader| !reader.is_at(id)) {
            reader.at.push(id.to_owned());
            // it may have been under way before, and what was done beside it then still counts
            for job in jobs.all().iter().filter(|job| job.beside.iter().any(|other| other == id)) {
                finals(job).for_each(|entry| reader.hears(job, entry));
            }
        }
        true
    }

    /// Has all others know what this one has just written down for good, or what came of it. What was done before they were begun they are not told.
    fn tell(&mut self, number: u64, before: &[Job]) {
        let Self { jobs: Some(jobs), readers, .. } = self else { return };
        for (job, entry) in jobs.all().iter().flat_map(|job| finals(job).map(move |entry| (job, entry))) {
            let is_new = is_done_now(before, job, entry);
            for reader in readers.iter_mut().filter(|reader| reader.number != number) {
                if is_new || reader.knows(job, entry).is_some() {
                    reader.hears(job, entry);
                }
            }
        }
    }
}

fn finals(job: &Job) -> impl Iterator<Item = &Entry> {
    job.ledger.iter().filter(|entry| entry.step.is_final)
}

/// Whether this was written down just now, or once more after it had not been done.
fn is_done_now(before: &[Job], job: &Job, entry: &Entry) -> bool {
    let was_there = |old: &&Job| old.ledger.iter().any(|old| old.key == entry.key && old.state != State::Absent);
    entry.state != State::Absent && before.iter().find(|old| old.id == job.id).filter(was_there).is_none()
}

/// What a request sees of the book, and where it writes. When it goes, it leaves its jobs to whoever asks for them next.
pub struct Page {
    desk: Arc<Desk>,
    number: u64,
    /// As it was when something was written here last. Its own jobs are always so, because nobody else writes them.
    seen: Vec<Job>,
}

impl Keep for Page {
    fn all(&self) -> &[Job] {
        &self.seen
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        self.change(&mut |_, _| Some(jobs.clone()))
    }

    fn change(&mut self, change: &mut Change<'_>) -> Result<(), StoreError> {
        let mut papers = self.desk.turn();
        let Some(before) = papers.jobs.as_ref().map(|jobs| jobs.all().to_vec()) else {
            return Err(StoreError::File { path: "jobs".into(), source: std::io::Error::other("it was put away while a request had a page of it") });
        };
        let beside = papers.readers.iter().find(|reader| reader.number == self.number).map(|reader| reader.beside.as_slice()).unwrap_or_default();
        let mut after = change(&before, beside).map(|wanted| joined(&before, wanted, |id| papers.is_anothers(self.number, id)));
        for job in after.iter_mut().flatten() {
            if finals(job).any(|entry| is_done_now(&before, job, entry)) {
                let told: Vec<String> = papers.others(self.number).flat_map(|reader| &reader.at).filter(|id| !job.beside.contains(id)).cloned().collect();
                job.beside.extend(told);
            }
        }
        if let Some((after, jobs)) = after.filter(|after| *after != before).zip(papers.jobs.as_mut()) {
            jobs.replace(after)?;
            papers.tell(self.number, &before);
        }
        self.seen = papers.all();
        Ok(())
    }

    fn takes_up(&mut self, id: &str) -> bool {
        let mut papers = self.desk.turn();
        let is_its_own = papers.take_up(self.number, id);
        self.seen = papers.all();
        is_its_own
    }

    fn is_anothers(&self, id: &str) -> bool {
        self.desk.turn().is_anothers(self.number, id)
    }

    fn beside(&self) -> Vec<Trace> {
        self.desk.turn().readers.iter().find(|reader| reader.number == self.number).map(|reader| reader.beside.clone()).unwrap_or_default()
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.desk.turn().readers.retain(|reader| reader.number != self.number);
    }
}

/// What another request is at stays as it is, whatever somebody else makes of the whole book. What is new stands at the end.
fn joined(before: &[Job], mut wanted: Vec<Job>, is_anothers: impl Fn(&str) -> bool) -> Vec<Job> {
    let mut after = Vec::with_capacity(before.len() + 1);
    for job in before {
        let changed = wanted.iter().position(|other| other.id == job.id).map(|at| wanted.remove(at));
        after.extend(if is_anothers(&job.id) { Some(job.clone()) } else { changed });
    }
    after.extend(wanted.into_iter().filter(|job| !is_anothers(&job.id)));
    after
}

#[cfg(test)]
mod tests {
    use jiff::civil::DateTime;

    use super::*;
    use crate::core::guard::Risk;
    use crate::core::order::Order;
    use crate::core::screen::Screen;
    use crate::jobs::{self, Book, Lasting};
    use crate::store::Passing;

    const WORDS: &str = "Ali'ye geliyorum yaz";

    fn desk() -> Arc<Desk> {
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Passing::default());
        desk
    }

    fn page(desk: &Arc<Desk>, id: &str) -> Page {
        desk.page(id).expect("it is open")
    }

    fn now() -> DateTime {
        crate::clock::now()
    }

    fn sends(page: &mut Page, id: &str, words: &str) -> Result<(), String> {
        let screen = Screen { app: "WhatsApp".into(), ..Screen::default() };
        Book::here(page, id, words, Lasting::Kept).intend(Risk::Send, &screen, "Ali", "Geliyorum", now()).expect("the disk works")
    }

    fn says_more(page: &mut Page, id: &str, words: &str) {
        let job = jobs::find(page, id).expect("its own").with_words(words);
        jobs::save(page, job).expect("written");
    }

    /// The app was ended, and what was on the disk is all that is left.
    fn after_a_restart(desk: &Desk) -> Arc<Desk> {
        let mut left = Passing::default();
        left.replace(desk.turn().jobs.as_ref().expect("open").all().to_vec()).expect("written");
        let again = Arc::new(Desk::default());
        again.turn().lay_out(left);
        again
    }

    fn ids(desk: &Desk) -> Vec<String> {
        desk.turn().jobs.as_ref().expect("open").all().iter().map(|job| job.id.clone()).collect()
    }

    #[test]
    fn nobody_undoes_what_the_other_one_has_written() {
        let desk = desk();
        let (mut one, mut two) = (page(&desk, "1"), page(&desk, "2"));
        assert!(!one.takes_up("2") && one.is_anothers("2") && !two.is_anothers("2"));
        assert!(!page(&desk, "2").takes_up("2"), "nobody else gets it with a page of that id");
        for (page, id) in [(&mut one, "1"), (&mut two, "2")] {
            jobs::save(page, Job::new(id, "ilk", false, Vec::new(), now())).expect("written");
        }
        // each of them has seen the other one as it was then
        says_more(&mut two, "2", "sonra");
        jobs::end(&mut one, "1", "Oldu.", true).expect("written");
        // and whatever one of them makes of the whole book is for its own jobs only
        jobs::remove(&mut one, "2").expect("nothing written");
        one.replace(Vec::new()).expect("written");
        assert_eq!(ids(&desk), ["2"]);
        assert_eq!(jobs::find(&two, "2").map(|job| job.words.clone()).as_deref(), Some("ilk\nsonra"));
        drop(two);
        assert!(one.takes_up("2") && jobs::find(&one, "2").is_some_and(|job| job.words.ends_with("sonra")), "it is left to whoever asks next, as it is now");
        assert_eq!(desk.turn().resting().count(), 0);
    }

    /// Of plain requests only the last is kept, but not while somebody is at the one before.
    #[test]
    fn a_request_that_is_open_is_not_forgotten_for_the_next_one() {
        let desk = desk();
        let (mut one, mut two) = (page(&desk, "1"), page(&desk, "2"));
        jobs::save(&mut one, Job::new("1", "ilk", false, Vec::new(), now())).expect("written");
        jobs::save(&mut two, Job::new("2", "ikinci", false, Vec::new(), now())).expect("written");
        assert_eq!(ids(&desk), ["1", "2"]);
        drop(one);
        says_more(&mut two, "2", "bir de bu");
        assert_eq!(ids(&desk), ["2"]);
    }

    #[test]
    fn the_same_words_do_it_once_whoever_comes_first() {
        let desk = desk();
        let (mut one, mut two, mut other) = (page(&desk, "1"), page(&desk, "2"), page(&desk, "3"));
        assert!(Book::here(&mut two, "2", WORDS, Lasting::Kept).done_elsewhere().is_none());
        assert_eq!(sends(&mut one, "1", WORDS), Ok(()));
        // the second one, in the same words and also if the first is over by then
        for is_over in [false, true] {
            if is_over {
                jobs::end(&mut one, "1", "Yazdım.", true).expect("written");
            }
            assert!(sends(&mut two, "2", "ali'ye geliyorum yaz.").is_err());
            let said = Book::here(&mut two, "2", WORDS, Lasting::Kept).done_elsewhere().expect("he hears that");
            assert!(said.contains("\"Geliyorum\" (Ali, WhatsApp)"), "{said}");
        }
        assert!(jobs::find(&two, "2").is_none(), "nothing is written down for what is not done");
        // he may want it once more after that, and another request is another matter
        drop((one, two));
        assert_eq!(sends(&mut page(&desk, "4"), "4", WORDS), Ok(()));
        assert_eq!(sends(&mut other, "3", "Ayşe'ye de yaz"), Ok(()));
    }

    /// "Evet, gönder" in two talks is about two things, unless it comes to the same.
    #[test]
    fn in_a_talk_the_same_words_need_the_same_step() {
        let desk = desk();
        let (mut one, mut two) = (page(&desk, "1"), page(&desk, "2"));
        let yes = |page: &mut Page, id: &str, whom: &str| {
            let screen = Screen { app: "WhatsApp".into(), ..Screen::default() };
            let mut book = Book::here(page, id, "Evet, gönder", Lasting::Kept).in_talk();
            assert!(book.done_elsewhere().is_none(), "before it comes to something nobody can tell");
            let is_written = book.intend(Risk::Send, &screen, whom, "Geliyorum", now()).expect("the disk works").is_ok();
            (is_written, book.done_elsewhere().is_some())
        };
        assert_eq!(yes(&mut one, "1", "Ali"), (true, false));
        assert_eq!(yes(&mut two, "2", "Ayşe"), (true, false));
        assert_eq!(yes(&mut page(&desk, "3"), "3", "Ali"), (true, false), "the first one did it before this one was asked for");
        assert_eq!(yes(&mut two, "2", "ali"), (false, true));
    }

    /// The first one had ended, and nothing is left of it but that. The second one was still at it when iOS ended the app, and is asked for again.
    #[test]
    fn whoever_is_asked_for_again_still_knows_what_was_done_beside_him() {
        let desk = desk();
        let (mut one, two) = (page(&desk, "1"), page(&desk, "2"));
        assert_eq!(sends(&mut one, "1", WORDS), Ok(()));
        jobs::end(&mut one, "1", "Yazdım.", true).expect("written");
        drop((one, two));
        let desk = after_a_restart(&desk);
        assert!(sends(&mut page(&desk, "2"), "2", WORDS).is_err());
        assert_eq!(sends(&mut page(&desk, "3"), "3", WORDS), Ok(()), "he has read that it is done, and wants it once more");
        // of one that was alone nothing is kept
        jobs::end(&mut page(&desk, "3"), "3", "Yazdım.", true).expect("written");
        assert!(desk.turn().jobs.as_ref().expect("open").all().iter().any(|job| job.id == "3" && job.ledger.is_empty()));
    }

    /// What was not done after all is in nobody's way.
    #[test]
    fn a_step_that_did_not_happen_counts_for_nobody() {
        let desk = desk();
        let (mut one, mut two) = (page(&desk, "1"), page(&desk, "2"));
        let screen = Screen { app: "WhatsApp".into(), ..Screen::default() };
        let mut book = Book::here(&mut one, "1", WORDS, Lasting::Kept);
        book.intend(Risk::Send, &screen, "Ali", "Geliyorum", now()).expect("written").expect("allowed");
        book.settle(State::Absent).expect("written");
        assert_eq!(sends(&mut two, "2", WORDS), Ok(()));
        // and now it is the first one that comes too late
        assert!(sends(&mut one, "1", WORDS).is_err());
    }

    #[test]
    fn the_same_order_has_one_number() {
        let desk = desk();
        let (mut one, mut two) = (page(&desk, "1"), page(&desk, "2"));
        let at = jiff::civil::date(2099, 1, 5).at(7, 0, 0, 0);
        let alarm = |text: &str| Order::Alarm { at, days: Vec::new(), text: text.into() };
        let order = |page: &mut Page, id: &str, words: &str, order: &Order| Book::here(page, id, words, Lasting::Kept).intend_order(order, now()).expect("written").expect("allowed");
        let (key, _, prior) = order(&mut one, "1", "yediye alarm kur", &alarm(""));
        assert_eq!(prior, None);
        // in other words, and also when the first is over: our app does one number once
        for is_over in [false, true] {
            if is_over {
                jobs::end(&mut one, "1", "Kuruldu.", true).expect("written");
            }
            let (same, told, prior) = order(&mut two, "2", "sabah yedide uyandır", &alarm("Kalk"));
            assert_eq!((same, told, prior), (key.clone(), alarm(""), Some(State::Intended)));
        }
        // two timers in one request are two, whatever number the other one has for them
        let timer = Order::Timer { seconds: 600 };
        let mut three = page(&desk, "3");
        let mut book = Book::here(&mut three, "3", "iki sayaç kur", Lasting::Kept);
        let first = book.intend_order(&timer, now()).expect("written").expect("allowed").0;
        order(&mut two, "2", "sabah yedide uyandır", &timer);
        let second = Book::here(&mut three, "3", "iki sayaç kur", Lasting::Kept);
        drop(second);
        assert_eq!(jobs::find(&two, "2").expect("its own").ledger.iter().filter(|entry| entry.key == first).count(), 1);
    }

    #[test]
    fn a_disk_that_refuses_changes_nothing_for_anybody() {
        struct Full(Vec<Job>);
        impl Keep for Full {
            fn all(&self) -> &[Job] {
                &self.0
            }
            fn replace(&mut self, _: Vec<Job>) -> Result<(), StoreError> {
                Err(StoreError::PairKey)
            }
        }
        let desk = Arc::new(Desk::default());
        assert!(desk.page("1").is_none());
        desk.turn().lay_out(Full(Vec::new()));
        let (mut one, two) = (page(&desk, "1"), page(&desk, "2"));
        let screen = Screen::default();
        assert!(Book::here(&mut one, "1", WORDS, Lasting::Kept).intend(Risk::Send, &screen, "Ali", "Geliyorum", now()).is_err());
        assert!(one.all().is_empty() && two.beside().is_empty());
    }
}
