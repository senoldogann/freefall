//! What still happens after the owner has said "dur", on the simulated phone.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use freefall::agent::{Agent, Outcome, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Layouts, Plans};
use phone::request::Nowhere;
use phone::{Fate, World, catalog, nowhere};
use tokio::sync::watch;

const MESSAGE: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "expect \"Geliyorum\"", "done \"Yazdım.\""];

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

/// How it ended, and how many lines whoever thinks was heard with.
async fn write_to_ali(world: &World, claude_stops_at: Option<usize>, judge_stops_at: Option<usize>) -> (Outcome, usize) {
    let (stop, stopped) = watch::channel(false);
    let mut claude = Interrupted { lines: MESSAGE, said: 0, stops_at: claude_stops_at, stop: &stop };
    let mut judge = Judge::new(Interrupted { lines: &["asked"], said: 0, stops_at: judge_stops_at, stop: &stop });
    let (fate, seal, mut no_jobs) = (Fate::new(&[]), Seal::new(&[7; 32]), Nowhere);
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let said = "WhatsApp'tan Ali'ye geliyorum yaz";
    let task = Task {
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, known: Vec::new(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut no_jobs, "a1", said, None), hands: None, web: None, stopped,
    };
    let report = Agent::run(&mut world.phone(&fate), &mut claude, &catalog(), task, Start::Blank, &|_| {}).await.expect("the phone is there");
    (report.outcome, claude.said)
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_once_he_has_stopped_it() {
    let world = World::new();
    let (outcome, _) = write_to_ali(&world, None, None).await;
    assert!(matches!(outcome, Outcome::Done(_)) && !world.facts().is_empty(), "{outcome:?}");
    // the second opinion is still being formed
    let world = World::new();
    let (outcome, _) = write_to_ali(&world, None, Some(0)).await;
    assert_eq!((outcome, world.facts()), (Outcome::Stopped, Vec::new()));
}

#[tokio::test(start_paused = true)]
async fn a_line_that_is_ready_does_not_come_before_his_stop() {
    for _ in 0..20 {
        let (outcome, said) = write_to_ali(&World::new(), Some(1), None).await;
        assert_eq!((outcome, said), (Outcome::Stopped, 2));
    }
}
