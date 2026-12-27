//! What still happens after the owner has said "dur", on the simulated phone.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use freefall::agent::{Agent, Outcome, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::job::Job;
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Plans, StoreError};
use phone::{Fate, World, catalog, nowhere};
use tokio::sync::{mpsc, watch};

const MESSAGE: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];

/// The book of what was done and cannot be undone.
#[derive(Default)]
struct Shelf(Vec<Job>);

impl Keep for Shelf {
    fn all(&self) -> &[Job] {
        &self.0
    }

    fn replace(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        self.0 = jobs;
        Ok(())
    }
}

/// Says one line after the other. The owner stops everything while it thinks about the line with this number.
struct Interrupted<'a> {
    lines: &'static [&'static str],
    said: usize,
    stops_at: Option<usize>,
    stop: &'a watch::Sender<bool>,
}

impl Mind for Interrupted<'_> {
    async fn ask(&mut self, _message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        if self.stops_at == Some(self.said) {
            self.stop.send_replace(true);
        }
        self.said += 1;
        Ok(self.lines.get(self.said - 1).map(|line| (*line).to_owned()))
    }
}

/// What is left of a request.
struct Left {
    outcome: Outcome,
    /// Lines that whoever thinks was heard with.
    said: usize,
    plans: usize,
    /// Whether the book has something in it.
    is_written_down: bool,
}

async fn carry_out(world: &World, lines: &'static [&'static str], claude_stops_at: Option<usize>, judge_stops_at: Option<usize>) -> Left {
    let (stop, stopped) = watch::channel(false);
    let mut claude = Interrupted { lines, said: 0, stops_at: claude_stops_at, stop: &stop };
    let mut judge = Judge::new(Interrupted { lines: &["asked"], said: 0, stops_at: judge_stops_at, stop: &stop });
    let (fate, seal, mut shelf) = (Fate::new(&[]), Seal::new(&[7; 32]), Shelf::default());
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let said = "WhatsApp'tan Ali'ye geliyorum yaz";
    let task = Task {
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut shelf, "a1", said, None), hands: None, web: None, stopped,
    };
    let report = Agent::run(&mut world.phone(&fate), &mut claude, &catalog(), task, Start::Blank, &|_| {}).await.expect("the phone is there");
    Left { outcome: report.outcome, said: claude.said, plans: plans.all().len(), is_written_down: !shelf.0.is_empty() }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_once_he_has_stopped_it() {
    let world = World::new();
    let left = carry_out(&world, MESSAGE, None, None).await;
    assert!(matches!(left.outcome, Outcome::Done(_)) && !world.facts().is_empty() && left.is_written_down, "{:?}", left.outcome);
    // the second opinion is still being formed
    let world = World::new();
    let left = carry_out(&world, MESSAGE, None, Some(0)).await;
    assert_eq!((left.outcome, world.facts()), (Outcome::Stopped, Vec::new()));
    assert!(!left.is_written_down, "a job would look for a message that was never sent");
}

#[tokio::test(start_paused = true)]
async fn nothing_is_planned_once_he_has_stopped_it() {
    const PLAN: &[&str] = &["schedule \"daily 08:00\" \"Ali'ye günaydın yaz\"", "done \"Planladım.\""];
    let planned = carry_out(&World::new(), PLAN, None, None).await;
    let stopped = carry_out(&World::new(), PLAN, None, Some(0)).await;
    assert_eq!((planned.plans, stopped.plans, stopped.outcome), (1, 0, Outcome::Stopped));
}

#[tokio::test(start_paused = true)]
async fn a_line_that_is_ready_does_not_come_before_his_stop() {
    for _ in 0..20 {
        let left = carry_out(&World::new(), MESSAGE, Some(1), None).await;
        assert_eq!((left.outcome, left.said), (Outcome::Stopped, 2));
    }
}

/// Whatever stands open in the book is told to our app once more when the Mac is back, without a question. So nothing may stand there before his yes.
#[tokio::test(start_paused = true)]
async fn an_order_is_not_written_down_before_he_has_agreed() {
    let (world, fate, seal, mut shelf) = (World::new(), Fate::new(&[]), Seal::new(&[7; 32]), Shelf::default());
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let said = "10 dakikalık sayaç kur";
    let broken = freefall::jobs::broken_off(&shelf, "a1", said, "", &freefall::jobs::Trail::default(), jiff::Zoned::now().datetime());
    freefall::jobs::save(&mut shelf, broken).expect("memory works");
    let (_stop, stopped) = watch::channel(false);
    let (mut claude, mut judge) = (phone::request::Voice::new(&["timer 600", "done \"Kurdum.\""]), Judge::new(phone::request::Voice::new(&["asked"])));
    let (hands, mut orders) = mpsc::unbounded_channel();
    let (ask, mut cards) = mpsc::unbounded_channel();
    let task = Task {
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: Some(ask) }, book: Book::new(&mut shelf, "a1", said, Some(1)), hands: Some(hands), web: None, stopped,
    };
    // the Mac stops while the card is on the phone
    let (mut phone, catalog) = (world.phone(&fate), catalog());
    let card = tokio::select! {
        report = Agent::run(&mut phone, &mut claude, &catalog, task, Start::Blank, &|_| {}) => panic!("nobody was asked: {:?}", report.map(|report| report.outcome)),
        card = cards.recv() => card,
    };
    assert!(card.is_some_and(|(card, _)| card.question == "Planlayayım mı?") && orders.try_recv().is_err());
    assert!(shelf.0[0].open(1).is_empty(), "{:?}", shelf.0[0].ledger);
}
