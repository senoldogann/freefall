//! Faults found by main in the crew in the app (Task 58): the phone's uptime in every time of a job, a standing job that
//! blocks the phone, and an overheard request whose parts forget that nobody called the owner.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::{Inquiry as Asked, Judge};
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::job::{self, Job};
use freefall::core::ledger::{self, Entry, State as LedgerState, Step};
use freefall::core::order::Order;
use freefall::here::{Line, Minds, Shelf, Wish, carry_out};
use freefall::jobs::{self, Lasting};
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Jobs, Keep, Passing};
use phone::{Fate, World};
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

const WORDS: &str = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
const NOTE: &str = "Notlar'a Zeynep için not yaz";
const ALARM: &str = "Saat'e 14:00 alarmı kur";
const NOTE_LINES: &[&str] = &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Zeynep için not\"", "done \"Notu yazdım.\""];
const ALARM_LINES: &[&str] = &["alarm \"2099-12-26 14:00\"", "done \"Alarmı kurdum.\""];
const TWO_PARTS: &[&str] = &[
    "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"",
    "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"",
];
const TWO_SCRIPTS: &[(&str, &[&str])] = &[(NOTE, NOTE_LINES), (ALARM, ALARM_LINES)];

const SEND: &str = "WhatsApp'tan Ali'ye geliyorum yaz";
const OVERHEARD: &str = "Notlar'a Zeynep için not yaz ve WhatsApp'tan Ali'ye geliyorum yaz";
const SEND_PARTS: &[&str] = &[
    "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"",
    "part 2 \"WhatsApp'tan Ali'ye geliyorum yaz\" in \"WhatsApp\"",
];
const SEND_LINES: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "done \"Yazdım.\""];
const SEND_SCRIPTS: &[(&str, &[&str])] = &[(NOTE, NOTE_LINES), (SEND, SEND_LINES)];

const MSG_ALI: &str = "Ali'ye toplantı iptal yaz";
const WORDS_ALI: &str = "Notlar'a Zeynep için not yaz ve Ali'ye toplantı iptal yaz";
const WA_ALI_LINES: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Toplantı iptal\"", "tap \"Gönder\"", "done \"Ali'ye yazdım.\""];
const ALARM_REWORDED: &[&str] = &["alarm \"2099-12-26 14:00\" \"Toplantı\"", "done \"Alarmı kurdum.\""];
const ALI_PARTS: &[&str] = &[
    "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"",
    "part 2 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
];
const ALI_SCRIPTS: &[(&str, &[&str])] = &[(NOTE, NOTE_LINES), (MSG_ALI, WA_ALI_LINES)];
const SEND_ONE: &[&str] = &["part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\""];
const MSG_ALI2: &str = "Ali'ye geliyorum yaz";
const WORDS_STOP: &str = "Ali'ye toplantı iptal yaz ve Ali'ye geliyorum yaz";
const WA_ALI2_LINES: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Geliyorum\"", "tap \"Gönder\"", "done \"Ali'ye yazdım.\""];
const STOP_PARTS: &[&str] = &[
    "part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
    "part 2 \"Ali'ye geliyorum yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Geliyorum\"",
];
const STOP_SCRIPTS: &[(&str, &[&str])] = &[(MSG_ALI, WA_ALI_LINES), (MSG_ALI2, WA_ALI2_LINES)];

fn apps() -> Catalog {
    let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
    Catalog::new(vec![
        app("com.apple.mobilenotes", "Notlar"),
        app("com.apple.mobiletimer", "Saat"),
        app("com.apple.mobilesafari", "Safari"),
        app("net.whatsapp.WhatsApp", "WhatsApp"),
    ])
}

fn wish<'a>(id: &'a str, words: &'a str) -> Wish<'a> {
    Wish { id, words, is_called: true, by_phrase: false, seen: None }
}

/// A mind that answers from a script and keeps every message it was asked.
struct Script {
    id: usize,
    plan: &'static [&'static str],
    parts: &'static [(&'static str, &'static [&'static str])],
    lines: Vec<String>,
    at: usize,
    log: Arc<Mutex<Vec<(usize, String, String)>>>,
    judge_counter: Option<Arc<AtomicUsize>>,
}

impl Mind for Script {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        if !message.starts_with("Task:") {
            if let Some(counter) = &self.judge_counter {
                counter.fetch_add(1, Ordering::SeqCst);
                self.at = 0;
                return Ok(());
            }
            let last = self.at.saturating_sub(1);
            if self.lines.get(last).is_some_and(|line| line.starts_with("done ")) {
                self.at = last;
            }
            return Ok(());
        }
        let (kind, lines): (String, Vec<String>) = if message.contains("one part of a longer job") {
            let mine = message.lines().find(|line| line.contains("YOUR PART")).unwrap_or_default();
            match self.parts.iter().find(|(goal, _)| mine.contains(goal)) {
                Some((goal, lines)) => (format!("part:{goal}"), lines.iter().map(|line| (*line).to_owned()).collect()),
                None => ("part:unknown".into(), vec!["done \"Yapamadım.\"".into()]),
            }
        } else if message.contains("only look and change nothing") {
            ("proof".into(), Vec::new())
        } else {
            ("plan".into(), self.plan.iter().map(|line| (*line).to_owned()).collect())
        };
        self.log.lock().expect("the log").push((self.id, kind, message.to_owned()));
        self.lines = lines;
        self.at = 0;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        let line = self.lines.get(self.at).cloned();
        self.at += 1;
        Ok(line)
    }
}

struct Scripts {
    plan: &'static [&'static str],
    parts: &'static [(&'static str, &'static [&'static str])],
    log: Arc<Mutex<Vec<(usize, String, String)>>>,
    made: Arc<AtomicUsize>,
}

impl Scripts {
    fn new(plan: &'static [&'static str], parts: &'static [(&'static str, &'static [&'static str])]) -> Self {
        Self { plan, parts, log: Arc::default(), made: Arc::default() }
    }

    fn make(&self) -> Script {
        let id = self.made.fetch_add(1, Ordering::SeqCst) + 1;
        Script { id, plan: self.plan, parts: self.parts, lines: Vec::new(), at: 0, log: self.log.clone(), judge_counter: None }
    }

    fn make_judge(&self, asked: Arc<AtomicUsize>) -> Script {
        Script { id: 0, plan: &[], parts: &[], lines: vec!["asked".into()], at: 0, log: self.log.clone(), judge_counter: Some(asked) }
    }

    fn made(&self) -> usize {
        self.made.load(Ordering::SeqCst)
    }

    fn asks(&self) -> Vec<(usize, String, String)> {
        self.log.lock().expect("the log").clone()
    }
}

#[derive(Debug, Clone, Default)]
struct PhoneApp {
    owner: Option<bool>,
    ask_owner: Option<bool>,
    cut_when_done: bool,
    stop_when_first_done: bool,
    stop_on_proof_home: Option<String>,
}

#[derive(Debug, Default)]
struct Seen {
    lines: Vec<Value>,
    cards: Vec<Asked>,
    ask_cards: Vec<Asked>,
}

fn sent(to: &mpsc::UnboundedSender<FromApp>, line: &Value) {
    let line = serde_json::from_str::<FromApp>(&line.to_string()).expect("a line of the app");
    let _ = to.send(line);
}

async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, app: PhoneApp, _start: Instant, kill: watch::Sender<bool>) -> Seen {
    let (mut hands, mut seen) = (world.phone(&Fate::new(&[])), Seen::default());
    let mut answered = HashSet::new();
    let mut stopped = false;
    while let Some(message) = from.recv().await {
        let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("written")).expect("read");
        seen.lines.push(line.clone());
        match line["type"].as_str() {
            Some("bridge") => {
                let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                if let (Some(stop_id), BridgeOp::GoTo { bundle_id, .. }) = (&app.stop_on_proof_home, &op)
                    && bundle_id == "com.apple.springboard"
                    && !stopped
                {
                    stopped = true;
                    sent(&to, &json!({ "type": "stop", "id": stop_id }));
                }
                let reply = match op {
                    BridgeOp::IsLocked => BridgeReply::Bool { value: false },
                    BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                    op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                };
                sent(&to, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            Some("order") if !stopped => {
                let id = line["id"].as_str().unwrap_or_default().to_owned();
                let order: Order = serde_json::from_value(line["order"].clone()).expect("an order");
                if let Some(Ok(text)) = world.carry_out(&Fate::new(&[]), &id, &order).await {
                    sent(&to, &json!({ "type": "did", "id": id, "is_done": true, "text": text }));
                }
            }
            Some("ask") => {
                let inquiry: Asked = serde_json::from_value(line).expect("a question");
                let is_given = app.ask_owner.unwrap_or(true);
                seen.ask_cards.push(inquiry.clone());
                sent(&to, &json!({ "type": "consent", "about": inquiry.id(), "is_given": is_given }));
            }
            Some("job") => {
                let Some(job) = line["job"].as_object() else { continue };
                let steps = job["steps"].as_array().cloned().unwrap_or_default();
                let first_done = steps.first().is_some_and(|step| step["state"] == "done");
                let has_next = steps.len() > 1;
                if let Some(need) = job.get("need").filter(|need| !need.is_null()) {
                    let inquiry: Asked = serde_json::from_value(need.clone()).expect("a question");
                    let about = inquiry.id();
                    if answered.insert(about.clone()) {
                        seen.cards.push(inquiry.clone());
                        if let Some(answer) = app.owner {
                            sent(&to, &json!({ "type": "consent", "about": about, "is_given": answer }));
                        }
                    }
                }
                if first_done && has_next && app.stop_when_first_done && !stopped {
                    stopped = true;
                    sent(&to, &json!({ "type": "stop", "id": job["id"] }));
                }
                if first_done && has_next && app.cut_when_done {
                    kill.send_replace(true);
                    return seen;
                }
            }
            _ => {}
        }
    }
    seen
}

async fn run(world: &World, wish: &Wish<'_>, scripts: &Scripts, book: &mut dyn Keep, app: PhoneApp, base_clock: Duration, judge_asked: &Arc<AtomicUsize>) -> (Option<Value>, Seen) {
    run_mode(world, wish, scripts, book, app, base_clock, judge_asked, Mode::Smart).await
}

#[allow(clippy::too_many_arguments)]
async fn run_mode(world: &World, wish: &Wish<'_>, scripts: &Scripts, book: &mut dyn Keep, app: PhoneApp, base_clock: Duration, judge_asked: &Arc<AtomicUsize>, mode: Mode) -> (Option<Value>, Seen) {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = move || base_clock + start.elapsed();
    let (kill, mut killed) = watch::channel(false);
    let keep_alive = kill.clone();
    let cut = app.cut_when_done;
    let mut maker = || Some(scripts.make());
    let mut judge = Judge::new(scripts.make_judge(judge_asked.clone()));
    let minds = Minds { mind: &mut maker, judge: Some(&mut judge), web: None };
    let app_future = attend(world, from, to, app, start, kill);
    let work = async {
        let outgoing = tell;
        carry_out(wish, mode, &apps(), minds, Shelf { jobs: book, lasting: Lasting::Kept }, Line { incoming: &mut incoming, outgoing: &outgoing }, &clock).await
    };
    let (last, seen) = {
        tokio::pin!(work);
        let this_run = async {
            if !cut {
                return Some(work.await);
            }
            loop {
                tokio::select! {
                    biased;
                    is_killed = killed.wait_for(|is| *is) => if is_killed.is_ok_and(|is| *is) { break None; },
                    last = &mut work => break Some(last),
                }
            }
        };
        tokio::join!(this_run, app_future)
    };
    drop(keep_alive);
    let last = last.map(|line| serde_json::from_str(&serde_json::to_string(&line).expect("written")).expect("read"));
    (last, seen)
}

fn last_line(last: &Value) -> (&str, &str) {
    (last["type"].as_str().unwrap_or_default(), last["text"].as_str().unwrap_or_default())
}

fn folder(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("freefall-here-fixes-{name}-{:016x}", rand::random::<u64>()))
}

/// A standing job after its first part was done, saved to a fresh lasting book. Returns the folder, seal and the seeded book.
async fn standing(name: &str, script: &Scripts, world: &World, judge_asked: &Arc<AtomicUsize>) -> (std::path::PathBuf, Seal, Jobs) {
    let folder = folder(name);
    let seal = Seal::new(&[7; 32]);
    {
        let mut book = Jobs::load_from(&folder, &seal).expect("a new book");
        let (last, _) = run(world, &wish("a1", WORDS), script, &mut book, PhoneApp { cut_when_done: true, ..PhoneApp::default() }, Duration::ZERO, judge_asked).await;
        assert!(last.is_none(), "the app ended between the two parts");
    }
    let book = Jobs::load_from(&folder, &seal).expect("the lasting book opens again");
    let job = jobs::find(&book, "a1").expect("the book has the job");
    assert!(job.end.is_none(), "the job is still standing");
    assert_eq!(job.parts[0].state, freefall::core::job::State::Proven);
    (folder, seal, book)
}

#[tokio::test(start_paused = true)]
async fn the_clock_of_a_phone_that_has_been_on_for_days_does_not_lift_the_job() {
    let folder = folder("clock");
    let seal = Seal::new(&[7; 32]);
    let mut book = Jobs::load_from(&folder, &seal).expect("a new book");
    let world = World::new();
    let scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let judge_asked = Arc::new(AtomicUsize::new(0));
    let five_days = Duration::from_secs(5 * 24 * 3600);
    let (last, _) = run(&world, &wish("a1", WORDS), &scripts, &mut book, PhoneApp::default(), five_days, &judge_asked).await;
    assert_eq!(last_line(last.as_ref().expect("the last line")).0, "done", "{last:?}");
    let job = jobs::find(&book, "a1").expect("the job is in the book");
    let now = jiff::Zoned::now().datetime();
    let off = job.since.duration_until(now).unsigned_abs();
    assert!(off < Duration::from_secs(120), "the job was written {off:?} away from now because the clock began at five days: since {}", job.since);
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn other_words_are_done_while_a_job_stands_and_the_job_stays_in_the_book() {
    let world = World::new();
    let judge_asked = Arc::new(AtomicUsize::new(0));
    let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (folder, _seal, mut book) = standing("other", &seed_scripts, &world, &judge_asked).await;
    let before = jobs::find(&book, "a1").cloned().expect("the standing job");
    let scripts = Scripts::new(&["done \"Saat 06:41.\""], &[]);
    let (last, seen) = run(&world, &wish("a2", "Saat kaç"), &scripts, &mut book, PhoneApp::default(), Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last), ("done", "Saat 06:41."), "{last}");
    assert_eq!(scripts.made(), 1, "the request was done as usual");
    assert!(seen.cards.is_empty(), "nobody had to be asked: {:?}", seen.cards);
    assert_eq!(jobs::find(&book, "a1"), Some(&before), "the standing job is left as it was in the book: {:?}", book.all());
    assert!(jobs::find(&book, "a2").is_none(), "the plain request leaves nothing in the book");
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn stop_words_end_a_standing_job() {
    for said in ["durdur", "vazgeç"] {
        let world = World::new();
        let judge_asked = Arc::new(AtomicUsize::new(0));
        let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
        let (folder, _seal, mut book) = standing(said, &seed_scripts, &world, &judge_asked).await;
        let scripts = Scripts::new(&["done \"Bunu yapmamalıydım.\""], &[]);
        let (last, seen) = run(&world, &wish("a2", said), &scripts, &mut book, PhoneApp::default(), Duration::ZERO, &judge_asked).await;
        let last = last.expect("the last line");
        assert_eq!(last_line(&last), ("failed", "Durdurdum."), "{said}: {last}");
        assert_eq!(scripts.made(), 0, "{said}: no mind was asked to do the stop word as a new request");
        assert!(jobs::find(&book, "a1").is_none(), "{said}: the standing job is gone from the book: {:?}", book.all());
        assert!(seen.lines.iter().any(|line| line["type"] == "job" && line["job"].is_null()), "{said}: the job card is taken away: {:?}", seen.lines);
        drop(std::fs::remove_dir_all(&folder));
    }
}

#[tokio::test(start_paused = true)]
async fn the_same_words_go_on_without_a_question_when_no_final_step_is_open() {
    let world = World::new();
    let judge_asked = Arc::new(AtomicUsize::new(0));
    let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (folder, _seal, mut book) = standing("resume", &seed_scripts, &world, &judge_asked).await;
    let open = jobs::find(&book, "a1").is_some_and(|job| job.ledger.iter().rev().any(|entry| entry.step.is_final && entry.is_open()));
    assert!(!open, "no final step is open when the app ended before the second part");
    let scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (last, seen) = run(&world, &wish("a2", WORDS), &scripts, &mut book, PhoneApp::default(), Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert!(last_line(&last).1.contains("Alarmı kurdum."), "{last}");
    assert!(seen.cards.is_empty(), "no question was put to him: {:?}", seen.cards);
    assert_eq!(world.count("not: Zeynep için not"), 1, "nothing was done twice");
    assert_eq!(world.count("alarm: 14:00"), 1, "the second part went on");
    assert!(jobs::find(&book, "a1").is_some_and(|job| job.end.is_some()), "the job is over in the book");
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn the_parts_of_an_overheard_request_are_held_to_the_same_consent() {
    let world = World::new();
    let judge_asked = Arc::new(AtomicUsize::new(0));
    let scripts = Scripts::new(SEND_PARTS, SEND_SCRIPTS);
    let folder = folder("overheard");
    let seal = Seal::new(&[7; 32]);
    let mut book = Jobs::load_from(&folder, &seal).expect("a new book");
    let overheard = Wish { id: "a1", words: OVERHEARD, is_called: false, by_phrase: false, seen: None };
    let (last, seen) = run(&world, &overheard, &scripts, &mut book, PhoneApp { owner: Some(true), ..PhoneApp::default() }, Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert_eq!(judge_asked.load(Ordering::SeqCst), 0, "a part of an overheard request is not judged");
    let part_asks: Vec<String> = scripts.asks().into_iter().filter(|(_, kind, _)| kind.starts_with("part:")).map(|(_, _, message)| message).collect();
    assert!(!part_asks.is_empty(), "the parts were asked: {:?}", scripts.asks());
    for message in &part_asks {
        assert!(message.contains("<uncalled>"), "a part tells that nobody called him for it: {message}");
    }
    assert!(seen.cards.iter().any(|card| card.question == "Göndereyim mi?"), "the owner was asked before the message was sent: {:?}", seen.cards);
    assert_eq!(world.count("mesaj: Ali: Geliyorum"), 1, "after his yes the message was sent once");
    drop(std::fs::remove_dir_all(&folder));
}

fn aged(job: &Job) -> Job {
    Job { since: jiff::Zoned::now().datetime().saturating_sub(jiff::Span::new().hours(13)), ..job.clone() }
}

#[tokio::test(start_paused = true)]
async fn an_old_standing_job_goes_on_an_unrelated_request() {
    let world = World::new();
    let judge_asked = Arc::new(AtomicUsize::new(0));
    let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (folder, _seal, mut book) = standing("old-other", &seed_scripts, &world, &judge_asked).await;
    let old = aged(jobs::find(&book, "a1").expect("the standing job"));
    jobs::save(&mut book, old).expect("saved");
    let scripts = Scripts::new(&["done \"Saat 06:41.\""], &[]);
    let (last, seen) = run(&world, &wish("a2", "Saat kaç"), &scripts, &mut book, PhoneApp::default(), Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last), ("done", "Saat 06:41."), "{last}");
    assert!(jobs::find(&book, "a1").is_none(), "the old job is gone from the book: {:?}", book.all());
    assert!(!seen.lines.iter().any(|line| line["type"] == "job"), "nothing is told about the removal: {:?}", seen.lines);
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn the_same_words_with_an_old_job_ask_to_renew_first() {
    let world = World::new();
    let judge_asked = Arc::new(AtomicUsize::new(0));
    let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (folder, _seal, mut book) = standing("old-same", &seed_scripts, &world, &judge_asked).await;
    let old = aged(jobs::find(&book, "a1").expect("the standing job"));
    jobs::save(&mut book, old).expect("saved");
    let scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (last, seen) = run(&world, &wish("a2", WORDS), &scripts, &mut book, PhoneApp { owner: Some(true), ..PhoneApp::default() }, Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert!(last_line(&last).1.contains("Alarmı kurdum."), "{last}");
    assert!(seen.cards.iter().any(|card| card.question == "Devam edeyim mi?"), "yesterday's job asks first: {:?}", seen.cards);
    assert_eq!(world.count("not: Zeynep için not"), 1, "nothing was done twice");
    assert_eq!(world.count("alarm: 14:00"), 1);
    assert!(jobs::find(&book, "a1").is_some_and(|job| job.end.is_some()), "the job is over in the book");
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn a_resumed_job_looks_for_its_proof_and_its_order_before_it_acts_again() {
    let catalog = apps();
    let now = jiff::Zoned::now().datetime();
    let judge_asked = Arc::new(AtomicUsize::new(0));

    // A message that is already in Ali's chat when the app ended after pressing Gönder is not sent again.
    let world = World::new();
    world.write_to_each_other("Ali", vec!["Toplantı iptal".into()]);
    let plan_lines: Vec<String> = ALI_PARTS.iter().map(|line| (*line).to_owned()).collect();
    let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
    let mut standing = Job::new("old-wa", WORDS_ALI, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
    let step = Step { part: Some(2), kind: "sending".into(), app: "WhatsApp".into(), about: "Ali".into(), content: "Toplantı iptal".into(), is_final: true, order: None };
    standing.ledger.push(Entry { key: ledger::key("old-wa", &step, 0), step, state: LedgerState::Pressed, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
    let mut book = Passing::default();
    jobs::save(&mut book, standing).expect("saved");
    let scripts = Scripts::new(&[], ALI_SCRIPTS);
    let (last, _) = run(&world, &wish("new-wa", WORDS_ALI), &scripts, &mut book, PhoneApp::default(), Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 0, "the message was already there and is not sent again");

    // An order our own app already carried out under its key is asked about, not done again.
    let world = World::new();
    let words = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
    let plan_lines: Vec<String> = TWO_PARTS.iter().map(|line| (*line).to_owned()).collect();
    let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
    let at: jiff::civil::DateTime = "2099-12-26T14:00:00".parse().expect("time");
    let order = Order::Alarm { at, text: String::new(), days: Vec::new() };
    let step = Step { part: Some(2), kind: "order".into(), app: "Freefall".into(), about: String::new(), content: order.title(), is_final: true, order: Some(order.clone()) };
    let key = ledger::key("old-ord", &step, 0);
    assert!(matches!(world.carry_out(&Fate::new(&[]), &key, &order).await, Some(Ok(_))));
    assert_eq!(world.count("alarm: 14:00"), 1);
    let mut standing = Job::new("old-ord", words, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
    standing.ledger.push(Entry { key, step, state: LedgerState::Intended, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
    let mut book = Passing::default();
    jobs::save(&mut book, standing).expect("saved");
    let scripts = Scripts::new(&[], &[(ALARM, ALARM_REWORDED)]);
    let (last, _) = run(&world, &wish("new-ord", words), &scripts, &mut book, PhoneApp::default(), Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert_eq!(world.count("alarm: 14:00"), 1, "the order is asked about and not made a second time");
}

#[tokio::test(start_paused = true)]
async fn a_stopped_job_keeps_what_it_did_and_tells_of_a_press() {
    let judge_asked = Arc::new(AtomicUsize::new(0));

    // Stop after the first part sent a message: the same words ask before sending again.
    let world = World::new();
    let scripts = Scripts::new(STOP_PARTS, STOP_SCRIPTS);
    let mut book = Passing::default();
    let (last1, _seen1) = run(&world, &wish("s1", WORDS_STOP), &scripts, &mut book, PhoneApp { stop_when_first_done: true, ..PhoneApp::default() }, Duration::ZERO, &judge_asked).await;
    let last1 = last1.expect("the last line");
    assert_eq!(last_line(&last1).0, "failed", "{last1}");
    assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 1);
    let (last2, seen2) = run(&world, &wish("s2", WORDS_STOP), &scripts, &mut book, PhoneApp { ask_owner: Some(false), ..PhoneApp::default() }, Duration::ZERO, &judge_asked).await;
    let last2 = last2.expect("the last line");
    assert!(!seen2.ask_cards.is_empty(), "the same words ask before doing it again: {last2}; {:?}", seen2.lines);
    assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 1, "the message was not sent a second time: {:?}", scripts.asks());

    // Stop after Gönder was pressed and before it was proven: he hears what may have happened.
    let world = World::new();
    let scripts = Scripts::new(SEND_ONE, &[(MSG_ALI, WA_ALI_LINES)]);
    let mut book = Passing::default();
    let (last, _) = run(&world, &wish("sp1", MSG_ALI), &scripts, &mut book, PhoneApp { stop_on_proof_home: Some("sp1".into()), ..PhoneApp::default() }, Duration::ZERO, &judge_asked).await;
    let last = last.expect("the last line");
    assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 1, "the message really was sent before the stop");
    let text = last_line(&last).1;
    assert!(text.contains("Toplantı iptal") || text.contains("bastım"), "the last line tells of the press: {last}");
    assert!(
        book.all().iter().any(|job| job.end.is_some() && job.ledger.iter().any(|entry| entry.step.is_final && entry.state != LedgerState::Absent)),
        "what was done for good stays in the book: {:?}",
        book.all()
    );
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_job_card_rests_after_the_time_of_other_questions() {
    let world = World::new();
    let scripts = Scripts::new(SEND_ONE, &[(MSG_ALI, WA_ALI_LINES)]);
    let mut book = Passing::default();
    let judge_asked = Arc::new(AtomicUsize::new(0));
    let outcome = tokio::time::timeout(
        Duration::from_secs(13 * 3600),
        run_mode(&world, &wish("h1", MSG_ALI), &scripts, &mut book, PhoneApp::default(), Duration::ZERO, &judge_asked, Mode::Ask),
    )
    .await;
    let (last, seen) = outcome.expect("an unanswered job card rests after the time other questions have, it does not hang for hours");
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "failed", "{last}");
    assert!(last_line(&last).1.contains("Göndereyim mi?"), "the last line says what it waits for: {last}");
    let job = jobs::find(&book, "h1").expect("the job rests in the book");
    assert!(job.end.is_none(), "the job is not over");
    assert!(job.parts.iter().any(|part| job.gate(part.number).is_some()), "the card stays on the job: {job:?}");
    assert!(seen.cards.iter().any(|card| card.question == "Göndereyim mi?"), "the card was shown: {:?}", seen.cards);
}

