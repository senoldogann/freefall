//! Which request has the screen. iOS shows one app, so of several requests that are done at once only one reads and presses there. The others think, search the internet or have our app do
//! something meanwhile, and whoever needs the screen waits in a line for it.
//!
//! Who has it keeps it until his request ends or rests. Only where he opens an app anyway he lets those go first who wait (`Turn::AfterOthers`), because no page of his is lost by that. What is
//! in front afterwards is not what he has seen (`Front::Left`). To look what is in front takes the screen from nobody, so that is not done while somebody has it.
//!
//! On a Mac the service has the phone in its own hands (`serve::beside`). What it does there itself has the hands as well as the screen (`Seat::takes_all`), so nothing at all is done on the phone
//! for a request beside that until it is over.
//!
//! Nobody can wait here for somebody who waits for him. A request waits for the screen in one place only, before a step that needs it (`Agent::have_screen`): nothing of that step is asked,
//! written down or done yet, and it holds no lock. Whoever has the screen waits for the phone, for whoever thinks, for the owner or for the disk. Each of these comes to an end by itself, and none
//! of them is another request. The lock in here is held for a few lines, never while anybody waits, and no other one is taken inside of it.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::oneshot;

/// Goes on while the phone sleeps, as the timers here do not.
pub type Clock = Box<dyn Fn() -> Duration + Send + Sync>;

/// Between two looks at the clock while somebody waits.
const TICK: Duration = Duration::from_secs(1);

/// Whom a request lets go first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Now,
    /// Everybody who waits: something else is opened now, and whatever is in front may go.
    AfterOthers,
    /// The phone only has to be told something, whatever is in front. That waits for nobody but the service of a Mac that has the hands as well.
    Hands,
}

/// What is in front for a request that has just got the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    /// No other one has had it since this one looked there last.
    AsSeen,
    /// Another one has, and what it left there says nothing to this one.
    Left,
}

/// One for all requests of a phone.
pub struct Turns {
    clock: Clock,
    line: Mutex<Line>,
}

#[derive(Default)]
struct Line {
    holder: Option<u64>,
    /// He has the hands of the phone as well.
    has_all: bool,
    /// Who waits, the first in front, and how he hears that it is his.
    waiting: VecDeque<(u64, oneshot::Sender<()>)>,
    /// Who needs no more than the hands. They are free as soon as the service is done, whoever has the screen then.
    for_hands: Vec<(u64, oneshot::Sender<()>)>,
    /// Goes up whenever somebody gets the screen. Whoever has looked in an earlier round may have seen another page.
    round: u64,
    /// When the last one gave it back.
    free_since: Option<Duration>,
    kept: Option<Kept>,
    seats: u64,
}

/// He has something to do at a page that is lost as soon as anything else is opened, such as one that waits for a code.
struct Kept {
    job: String,
    until: Duration,
    /// When he was left alone with it. Of something that he has said after that he does not wait at the page any more.
    since: Duration,
}

impl Turns {
    pub fn new(clock: Clock) -> Arc<Self> {
        Arc::new(Self { clock, line: Mutex::default() })
    }

    pub fn is_taken(&self) -> bool {
        self.line().holder.is_some()
    }

    /// Whether nobody has the screen or waits for it. What is in front is what he has before him then, also if it is a page that was kept for him.
    pub fn is_his(&self) -> bool {
        let line = self.line();
        line.holder.is_none() && line.waiting.is_empty()
    }

    /// Whether something that was begun long ago may go on at the screen: nobody has it, and nobody waits for it or has something to do at a page, unless that page was kept for this job.
    pub fn is_free_for(&self, job: &str) -> bool {
        let line = self.line();
        line.holder.is_none() && line.kept.as_ref().map_or(line.waiting.is_empty(), |kept| kept.job == job)
    }

    /// Whether an app may be opened for a sentence that is still being said, which is so if nobody has the screen or waits for it. Whoever has only looked until then has seen another page,
    /// and nobody does anything more on one that was kept.
    pub fn opens_early(&self) -> bool {
        let mut line = self.line();
        let is_free = line.holder.is_none() && line.waiting.is_empty();
        if is_free {
            line.kept = None;
            line.round += 1;
        }
        is_free
    }

    /// Nothing is to be done any more at a page that was kept for this job.
    pub fn lets_go_of(&self, job: &str) {
        let mut line = self.line();
        if line.kept.take_if(|kept| kept.job == job).is_some() {
            line.serve();
        }
    }

    /// As it is by now.
    fn line(&self) -> MutexGuard<'_, Line> {
        let now = (self.clock)();
        let mut line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        if line.kept.take_if(|kept| now >= kept.until).is_some() {
            line.serve();
        }
        line
    }
}

impl Line {
    fn give(&mut self, seat: u64) {
        self.holder = Some(seat);
        self.round += 1;
    }

    /// The next one gets it, if nobody has it.
    fn serve(&mut self) {
        while self.holder.is_none() && self.kept.is_none()
            && let Some((seat, tell)) = self.waiting.pop_front()
        {
            if tell.send(()).is_ok() {
                self.give(seat);
            }
        }
    }

    fn take_back(&mut self, seat: u64, now: Duration) {
        if self.holder == Some(seat) {
            self.is_left(now);
            self.serve();
        }
    }

    /// Nobody has anything now.
    fn is_left(&mut self, now: Duration) {
        (self.holder, self.has_all, self.free_since) = (None, false, Some(now));
        for (_, tell) in self.for_hands.drain(..) {
            // one that has gone away does not hear it
            let _ = tell.send(());
        }
    }

    fn forgets(&mut self, seat: u64) {
        self.waiting.retain(|(other, _)| *other != seat);
        self.for_hands.retain(|(other, _)| *other != seat);
    }

    /// Gives it to somebody if nobody has to be waited for. `said`: when he asked for what it is for.
    fn give_at_once(&mut self, seat: u64, said: Duration) -> bool {
        if self.kept.take_if(|kept| said >= kept.since).is_some() {
            self.serve();
        }
        let is_free = self.holder.is_none() && self.kept.is_none() && self.waiting.is_empty();
        if is_free {
            self.give(seat);
        }
        is_free
    }
}

/// The place of a request in the line. All copies are the same one.
#[derive(Clone)]
pub struct Seat {
    turns: Arc<Turns>,
    number: u64,
    /// When he asked for what it is for.
    said: Duration,
    /// The round in which it knew last what is in front.
    seen: Arc<AtomicU64>,
    /// It was given up, and nobody sits down there again.
    is_over: Arc<AtomicBool>,
}

/// Gives the seat up when it goes, also where the request breaks off.
pub struct Leaving(Seat);

impl Drop for Leaving {
    fn drop(&mut self) {
        self.0.gives_up();
    }
}

impl Seat {
    /// `job`: what it is for. If the screen was kept for that, it has it.
    pub fn new(turns: &Arc<Turns>, job: &str) -> (Self, Leaving) {
        Self::waited(turns, job, Duration::ZERO)
    }

    /// The same for something that he said so long ago: it has stood in a line until now, and says nothing about what he is at since.
    pub fn waited(turns: &Arc<Turns>, job: &str, ago: Duration) -> (Self, Leaving) {
        let said = (turns.clock)().saturating_sub(ago);
        let mut line = turns.line();
        let number = line.seats;
        line.seats += 1;
        if line.kept.take_if(|kept| kept.job == job).is_some() {
            line.give(number);
        }
        // while another one has the screen, this one has seen nothing that it will find there
        let seen = if line.holder.is_none_or(|holder| holder == number) { line.round } else { 0 };
        drop(line);
        let seat = Self { turns: turns.clone(), number, said, seen: Arc::new(AtomicU64::new(seen)), is_over: Arc::default() };
        (seat.clone(), Leaving(seat))
    }

    /// Whether a page that somebody began to read so long ago can still be in front, as far as other requests go.
    pub fn has_seen(&self, ago: Duration) -> bool {
        let now = (self.turns.clock)();
        let line = self.turns.line();
        line.holder.is_none() && line.free_since.is_none_or(|since| since + ago <= now)
    }

    /// Whether it was given up.
    pub fn is_over(&self) -> bool {
        self.is_over.load(Ordering::SeqCst)
    }

    pub fn has_screen(&self) -> bool {
        self.turns.line().holder == Some(self.number)
    }

    /// For a look at what is in front. None while another one has the screen; else what to ask `is_still` afterwards.
    pub fn glances(&self) -> Option<u64> {
        let line = self.turns.line();
        let may_look = match line.holder {
            Some(holder) => holder == self.number,
            None => line.kept.as_ref().is_none_or(|kept| self.said >= kept.since),
        };
        may_look.then(|| {
            self.seen.store(line.round, Ordering::SeqCst);
            line.round
        })
    }

    /// Whether nobody has got the screen since that look began.
    pub fn is_still(&self, round: u64) -> bool {
        self.turns.line().round == round
    }

    /// Takes the screen if nobody has to be waited for.
    pub fn takes_if_free(&self) -> bool {
        let mut line = self.turns.line();
        line.holder == Some(self.number) || (!self.is_over() && line.give_at_once(self.number, self.said))
    }

    /// The same with the hands of the phone, for the service of a Mac.
    pub fn takes_all(&self) -> bool {
        let mut line = self.turns.line();
        let is_his = line.holder == Some(self.number) || (!self.is_over() && line.give_at_once(self.number, self.said));
        line.has_all |= is_his;
        is_his
    }

    /// Comes back with the screen. `waits` is called if somebody has to be waited for. None: the seat was given up, because nobody is at the other end of the line to the app any more.
    pub async fn take(&self, turn: Turn, waits: &(dyn Fn() + Sync)) -> Option<Front> {
        if turn == Turn::Hands {
            return self.take_hands(waits).await;
        }
        let told = {
            let now = (self.turns.clock)();
            let mut line = self.turns.line();
            if self.is_over() {
                return None;
            }
            let has_it = line.holder == Some(self.number);
            let is_his = if has_it { turn == Turn::Now || line.waiting.is_empty() } else { line.give_at_once(self.number, self.said) };
            (!is_his).then(|| {
                let (tell, told) = oneshot::channel();
                line.waiting.push_back((self.number, tell));
                line.take_back(self.number, now);
                told
            })
        };
        if let Some(mut told) = told {
            waits();
            let _line = InLine(self);
            loop {
                tokio::select! {
                    biased;
                    told = &mut told => break told.ok()?,
                    // for how long a page is kept for him nobody says when it is over
                    () = tokio::time::sleep(TICK) => drop(self.turns.line()),
                }
            }
        }
        // that it was given to this one is a round, too
        let round = self.turns.line().round;
        let is_as_seen = round <= self.seen.swap(round, Ordering::SeqCst) + 1;
        Some(if is_as_seen { Front::AsSeen } else { Front::Left })
    }

    async fn take_hands(&self, waits: &(dyn Fn() + Sync)) -> Option<Front> {
        let mut is_told = false;
        loop {
            let free = {
                let mut line = self.turns.line();
                if self.is_over() {
                    return None;
                }
                if line.holder == Some(self.number) || !line.has_all {
                    return Some(Front::AsSeen);
                }
                let (tell, free) = oneshot::channel();
                line.for_hands.push((self.number, tell));
                free
            };
            if !std::mem::replace(&mut is_told, true) {
                waits();
            }
            let _line = InLine(self);
            // the service may have taken them for the next thing by the time this one looks
            free.await.ok()?;
        }
    }

    /// What comes next begins on a page of its own, or nothing is done for a while.
    pub fn frees_it(&self) {
        let now = (self.turns.clock)();
        self.turns.line().take_back(self.number, now);
    }

    /// The same where he has something to do on the page: whoever waits already does not take it from him for so long.
    pub fn keeps_it(&self, job: &str, time: Duration) {
        let now = (self.turns.clock)();
        let mut line = self.turns.line();
        if line.holder == Some(self.number) {
            line.is_left(now);
            line.kept = Some(Kept { job: job.to_owned(), until: now + time, since: now });
        }
    }

    /// Nobody here waits for the screen or has it any more, and nobody will.
    pub fn gives_up(&self) {
        let now = (self.turns.clock)();
        let mut line = self.turns.line();
        self.is_over.store(true, Ordering::SeqCst);
        line.forgets(self.number);
        line.take_back(self.number, now);
    }
}

/// Stands in the line for as long as it is there.
struct InLine<'a>(&'a Seat);

impl Drop for InLine<'_> {
    fn drop(&mut self) {
        self.0.turns.line().forgets(self.0.number);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use tokio::time::Instant;

    use super::*;

    fn turns() -> Arc<Turns> {
        let start = Instant::now();
        Turns::new(Box::new(move || start.elapsed()))
    }

    const SOON: Duration = Duration::from_millis(5);

    /// Counts how often somebody was told that he waits.
    async fn take(seat: &Seat, turn: Turn, told: &AtomicUsize) -> Option<Front> {
        seat.take(turn, &|| {
            told.fetch_add(1, Ordering::SeqCst);
        })
        .await
    }

    #[tokio::test(start_paused = true)]
    async fn the_first_one_has_it_until_he_goes_and_the_next_is_told_to_wait() {
        let (turns, told) = (turns(), AtomicUsize::new(0));
        let ((one, leaves), (two, _two), (three, _three)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"), Seat::new(&turns, "3"));
        assert!(!turns.is_taken());
        // nobody waits who is alone, and what he saw before counts
        assert_eq!((take(&one, Turn::Now, &told).await, told.load(Ordering::SeqCst)), (Some(Front::AsSeen), 0));
        assert!(turns.is_taken() && one.has_screen() && !two.has_screen());
        let order = Mutex::new(Vec::new());
        let waits = async |name: &str, seat: &Seat| {
            let front = take(seat, Turn::Now, &told).await;
            order.lock().expect("the order").push(name.to_owned());
            seat.frees_it();
            front
        };
        let (second, third, ()) = tokio::join!(waits("two", &two), waits("three", &three), async {
            tokio::time::sleep(SOON).await;
            assert_eq!(told.load(Ordering::SeqCst), 2);
            drop(leaves);
        });
        assert_eq!((second, third), (Some(Front::Left), Some(Front::Left)));
        assert_eq!(*order.lock().expect("the order"), ["two", "three"]);
    }

    #[tokio::test(start_paused = true)]
    async fn who_opens_something_else_goes_to_the_end_of_the_line() {
        let (turns, told) = (turns(), AtomicUsize::new(0));
        let ((one, _one), (two, _two)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"));
        take(&one, Turn::Now, &told).await;
        // nobody waits, so nothing of his is gone
        assert_eq!((take(&one, Turn::AfterOthers, &told).await, told.load(Ordering::SeqCst)), (Some(Front::AsSeen), 0));
        let (front, ()) = tokio::join!(take(&two, Turn::Now, &told), async {
            tokio::time::sleep(SOON).await;
            assert_eq!(take(&one, Turn::Now, &told).await, Some(Front::AsSeen), "on his own page he goes on");
            assert!(one.has_screen());
            let again = async {
                let front = take(&one, Turn::AfterOthers, &told).await;
                assert!(!two.has_screen());
                front
            };
            let (again, ()) = tokio::join!(again, async {
                tokio::time::sleep(SOON).await;
                assert!(two.has_screen() && !one.has_screen());
                two.frees_it();
            });
            assert_eq!(again, Some(Front::Left));
        });
        assert_eq!(front, Some(Front::Left));
    }

    #[tokio::test(start_paused = true)]
    async fn a_look_takes_nothing_and_counts_only_if_nobody_else_got_the_screen() {
        let (turns, told) = (turns(), AtomicUsize::new(0));
        let ((one, leaves), (two, _two)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"));
        let (first, second) = (one.glances().expect("free"), two.glances().expect("free"));
        assert!(!turns.is_taken() && one.is_still(first) && two.is_still(second));
        take(&one, Turn::Now, &told).await;
        assert!(!two.is_still(second) && two.glances().is_none() && one.glances().is_some());
        // whoever begins now has not seen anything
        let (three, _three) = Seat::new(&turns, "3");
        drop(leaves);
        for seat in [&two, &three] {
            assert_eq!(take(seat, Turn::Now, &told).await, Some(Front::Left));
            seat.frees_it();
        }
        // what is opened for a sentence that he is still saying is another page, too
        two.glances().expect("free");
        assert!(turns.opens_early());
        assert_eq!(take(&two, Turn::Now, &told).await, Some(Front::Left));
        assert!(!turns.opens_early(), "nobody takes it from whoever has it");
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_was_read_while_another_one_had_the_screen_is_not_his() {
        let (turns, told) = (turns(), AtomicUsize::new(0));
        let ((one, _one), (two, _two)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"));
        assert!(two.has_seen(Duration::from_secs(1)), "nobody has had it yet");
        take(&one, Turn::Now, &told).await;
        assert!(!two.has_seen(Duration::ZERO));
        one.frees_it();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(two.has_seen(Duration::from_millis(300)) && !two.has_seen(Duration::from_millis(301)));
    }

    #[tokio::test(start_paused = true)]
    async fn whoever_stops_waiting_is_in_nobodys_way() {
        let (turns, told) = (turns(), AtomicUsize::new(0));
        let ((one, leaves), (two, _two), (three, _three)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"), Seat::new(&turns, "3"));
        take(&one, Turn::Now, &told).await;
        assert!(tokio::time::timeout(Duration::from_secs(3), take(&two, Turn::Now, &told)).await.is_err());
        // and one whose line to the app is gone hears so at once
        let (gone, ()) = tokio::join!(take(&two, Turn::Now, &told), async {
            tokio::time::sleep(SOON).await;
            two.gives_up();
        });
        assert_eq!(gone, None);
        let (front, ()) = tokio::join!(take(&three, Turn::Now, &told), async {
            tokio::time::sleep(SOON).await;
            drop(leaves);
        });
        assert!(front.is_some() && three.has_screen());
        // it asks again in vain, whether the screen is free or not
        for is_free in [false, true] {
            if is_free {
                three.frees_it();
            }
            let again = tokio::time::timeout(Duration::from_secs(3), take(&two, Turn::Now, &told)).await;
            assert!(matches!(again, Ok(None)) && !two.takes_if_free());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_with_something_for_him_to_do_is_kept_for_a_while() {
        let (told, kept) = (AtomicUsize::new(0), Duration::from_secs(180));
        // how long somebody waits who was there before, if this happens after a minute
        let waited = async |meanwhile: Option<&str>| {
            let turns = turns();
            let ((one, leaves), (two, _two)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"));
            take(&one, Turn::Now, &told).await;
            tokio::time::sleep(SOON).await;
            one.keeps_it("1", kept);
            drop(leaves);
            assert!(!turns.is_taken() && two.glances().is_none() && !two.takes_if_free());
            let start = Instant::now();
            let (took, later) = tokio::join!(
                async {
                    take(&two, Turn::Now, &told).await;
                    start.elapsed()
                },
                async {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    let (seat, leaves) = meanwhile.map(|job| Seat::new(&turns, job)).unzip();
                    let has_it = seat.as_ref().is_some_and(Seat::has_screen);
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    drop(leaves);
                    (has_it, seat)
                }
            );
            (took.as_secs(), later.0)
        };
        assert_eq!(waited(None).await, (180, false));
        // he has answered, and the job goes on where he was
        assert_eq!(waited(Some("1")).await, (70, true));
        // that he wants something else says nothing by itself
        assert_eq!(waited(Some("3")).await, (180, false));
        // but if that needs the screen, he does not wait at the page any more, and nobody else has to
        let turns = turns();
        let ((one, _one), (two, _two)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"));
        take(&one, Turn::Now, &told).await;
        tokio::time::sleep(SOON).await;
        one.keeps_it("1", kept);
        // what has only its place since, and was said before that, waits like the others
        let (late, _late) = Seat::waited(&turns, "4", Duration::from_secs(60));
        assert!(late.glances().is_none() && !late.takes_if_free());
        let (three, _three) = Seat::new(&turns, "3");
        assert!(three.glances().is_some() && three.takes_if_free() && !two.takes_if_free());
        // and the same if he does not want that job any more
        tokio::time::sleep(SOON).await;
        three.keeps_it("3", kept);
        turns.lets_go_of("1");
        assert!(!two.takes_if_free());
        turns.lets_go_of("3");
        assert!(two.takes_if_free());
    }

    /// Inside the app each request has hands of its own for what needs no screen. A Mac has one pair, and while it does something itself they are not free.
    #[tokio::test(start_paused = true)]
    async fn what_needs_only_the_hands_waits_for_the_service_of_a_mac_alone() {
        let (turns, told) = (turns(), AtomicUsize::new(0));
        let ((one, leaves), (two, _two)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"));
        take(&one, Turn::Now, &told).await;
        assert_eq!((take(&two, Turn::Hands, &told).await, told.load(Ordering::SeqCst), two.has_screen()), (Some(Front::AsSeen), 0, false));
        drop(leaves);
        let (service, leaves) = Seat::new(&turns, "3");
        assert!(service.takes_all() && !turns.is_free_for("3"));
        // one that waits for the screen is in front of this one, and has it for as long as it likes after that
        let ((four, _four), of_the_screen) = (Seat::new(&turns, "4"), AtomicUsize::new(0));
        let hands = tokio::time::timeout(Duration::from_secs(60), take(&two, Turn::Hands, &told));
        let (_, front, ()) = tokio::join!(take(&four, Turn::Now, &of_the_screen), hands, async {
            tokio::time::sleep(SOON).await;
            assert!(service.has_screen() && told.load(Ordering::SeqCst) == 1);
            drop(leaves);
        });
        assert!(matches!(front, Ok(Some(Front::AsSeen))) && four.has_screen() && !two.has_screen());
        // and whoever is hung up on waits for nothing any more
        four.frees_it();
        let (service, _service) = Seat::new(&turns, "5");
        assert!(service.takes_all());
        let (front, ()) = tokio::join!(take(&two, Turn::Hands, &told), async {
            tokio::time::sleep(SOON).await;
            two.gives_up();
        });
        assert_eq!(front, None);
    }

    #[test]
    fn what_was_begun_before_goes_on_only_where_nobody_is_disturbed() {
        let turns = turns();
        let ((one, _one), (two, _two)) = (Seat::new(&turns, "1"), Seat::new(&turns, "2"));
        assert!(turns.is_free_for("1") && turns.is_free_for("2"));
        assert!(one.takes_if_free() && !turns.is_free_for("1"));
        assert!(!turns.is_his());
        one.keeps_it("1", Duration::from_secs(180));
        assert!(turns.is_free_for("1") && !turns.is_free_for("2") && turns.is_his());
        let (again, _again) = Seat::new(&turns, "1");
        assert!(again.has_screen() && again.takes_all(), "it was kept for this one");
        again.frees_it();
        assert!(two.takes_all());
    }
}
