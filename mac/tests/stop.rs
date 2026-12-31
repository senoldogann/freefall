//! What still happens after the owner has said "dur", and what a part of a job may hand on, on the simulated phone.

#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;

use freefall::agent::{Agent, Outcome, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::numbers::Numbers;
use freefall::core::job::{self, Job};
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Passing, Plans};
use phone::scene::Scene;
use phone::{Fate, Pace, World, catalog, nowhere};
use tokio::sync::{mpsc, watch};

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
    let (fate, seal, mut shelf) = (Fate::new(&[]), Seal::new(&[7; 32]), Passing::default());
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let said = "WhatsApp'tan Ali'ye geliyorum yaz";
    let task = Task {
        numbers: &mut Numbers::default(),
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut shelf, "a1", said, None), hands: None, web: None, vault: &[], stopped,
    };
    let report = Agent::run(&mut world.phone(&fate), &mut claude, &catalog(), task, Start::Blank, &|_| {}).await.expect("the phone is there");
    Left { outcome: report.outcome, said: claude.said, plans: plans.all().len(), is_written_down: !shelf.all().is_empty() }
}

/// "Dur" comes before a number is pressed.
#[tokio::test(start_paused = true)]
async fn no_number_is_pressed_once_he_has_stopped_it() {
    const LINES: &[&str] = &["open \"WhatsApp\"", "look", "tap 2", "done \"Açtım.\""];
    for (stops_at, presses) in [(None, 1), (Some(2), 0)] {
        let world = World::new();
        let left = carry_out(&world, LINES, stops_at, None).await;
        assert_eq!((left.outcome == Outcome::Stopped, world.presses()), (stops_at.is_some(), presses));
    }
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
    let (world, fate, seal, mut shelf) = (World::new(), Fate::new(&[]), Seal::new(&[7; 32]), Passing::default());
    let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
    let said = "10 dakikalık sayaç kur";
    let broken = freefall::jobs::broken_off(&shelf, "a1", said, "", &freefall::jobs::Trail::default(), jiff::Zoned::now().datetime());
    freefall::jobs::save(&mut shelf, broken).expect("memory works");
    let (_stop, stopped) = watch::channel(false);
    let (mut claude, mut judge) = (phone::request::Voice::new(&["timer 600", "done \"Kurdum.\""]), Judge::new(phone::request::Voice::new(&["asked"])));
    let (hands, mut orders) = mpsc::unbounded_channel();
    let (ask, mut cards) = mpsc::unbounded_channel();
    let task = Task {
        numbers: &mut Numbers::default(),
        request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: Some(ask) }, book: Book::new(&mut shelf, "a1", said, Some(1)), hands: Some(hands), web: None, vault: &[], stopped,
    };
    // the Mac stops while the card is on the phone
    let (mut phone, catalog) = (world.phone(&fate), catalog());
    let card = tokio::select! {
        report = Agent::run(&mut phone, &mut claude, &catalog, task, Start::Blank, &|_| {}) => panic!("nobody was asked: {:?}", report.map(|report| report.outcome)),
        card = cards.recv() => card,
    };
    assert!(card.is_some_and(|(card, _)| card.question == "Planlayayım mı?") && orders.try_recv().is_err());
    assert!(shelf.all()[0].open(1).is_empty(), "{:?}", shelf.all()[0].ledger);
}

/// The time was given to somebody else, and the app says so a moment after the press, or two seconds later.
#[tokio::test(start_paused = true)]
async fn whoever_takes_the_next_time_hands_it_on_also_when_the_app_was_slow_to_refuse() {
    for wait in ["", ">2"] {
        let (from_then, both) = if wait.is_empty() { (String::new(), String::new()) } else { (format!("[{wait}] "), "[<2] spinner Kontrol ediliyor\n".to_owned()) };
        let scene = format!("== com.apple.mobiletimer Saat\n# seç\ntitle Saat seç\nbutton 13:30 -> pick\nbutton Onayla -> =dolu\n# dolu\ntitle Saat seç\n{both}{from_then}text 13:30 az önce başkasına verildi. Lütfen başka bir saat seç.\nbutton 14:15 -> !14:15; =tamam\n# tamam\ntitle Tamam\ntext Yeni saat 14:15\n");
        let world = World::staged(Scene::read(&scene), &[], &[], Pace { answer: std::time::Duration::from_millis(12), blank: std::time::Duration::ZERO });
        let (fate, seal, mut shelf) = (Fate::new(&[]), Seal::new(&[7; 32]), Passing::default());
        let (mut plans, mut layouts) = (Plans::load_from(&nowhere(), &seal).expect("no plans"), Layouts::load_from(&nowhere(), &seal).expect("nothing kept"));
        let said = "En erken saate al";
        let lines = ["part 1 \"boş saati bul\" in \"Saat\" gives saat", "part 2 \"randevuyu {saat} yap\" in \"Saat\" after 1 sends proof \"{saat}\""].map(str::to_owned);
        let job = Job::new("a1", said, false, job::read(&lines, &|_| true).expect("two parts"), jiff::Zoned::now().datetime());
        freefall::jobs::save(&mut shelf, job.begun(1).kept(1, "saat", &["13:30".into()]).told(1, "13:30 boş.").proven(1).begun(2)).expect("memory works");
        let (_stop, stopped) = watch::channel(false);
        let mut claude = phone::request::Voice::new(&["open \"Saat\"", "tap \"13:30\"", "tap \"Onayla\"", "expect \"13:30\"", "done \"13:30'a aldım.\""]);
        claude.then(&["tap \"14:15\"", "keep saat \"14:15\"", "done \"14:15'e aldım.\""]);
        claude.then(&["done \"14:15'e aldım.\""]);
        let mut judge = Judge::new(phone::request::Voice::new(&["asked"]));
        let task = Task {
            numbers: &mut Numbers::default(),
            request: said, words: said, plans: &mut plans, layouts: &mut layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &Atlas::default(), told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known: Vec::new(), limits: Limits { may_change: true, apps: None },
            consent: Consent { mode: Mode::Smart, judge: Some(&mut judge), owner: None }, book: Book::new(&mut shelf, "a1", said, Some(2)), hands: None, web: None, vault: &[], stopped,
        };
        let report = Agent::run(&mut world.phone(&fate), &mut claude, &catalog(), task, Start::Blank, &|_| {}).await.expect("the phone is there");
        assert_eq!((shelf.all()[0].fill("{saat}"), world.facts()), ("14:15".into(), vec!["14:15".to_owned()]), "{wait:?}: {:?}, {:?}", report.outcome, claude.asked.last());
    }
}
