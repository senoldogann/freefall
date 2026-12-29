//! Tests from `freebuff/here-fixes-58` that have no counterpart on this branch: a job that stands in the book while other
//! words are done, stop words that end it, and an old job that is gone on another request or asks to renew first.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::Inquiry as Asked;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::job::Job;
use freefall::core::order::Order;
use freefall::here::{Line, Minds, Shelf, Wish, carry_out};
use freefall::jobs::{self, Lasting};
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Jobs, Keep};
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
    Wish { id, words, is_called: true, by_phrase: false, seen: None, before: None, is_following: false, answer: None }
}

/// A mind that answers from a script: the plan, each part by what that part is about, and what a look at the proof says.
struct Script {
    id: usize,
    plan: &'static [&'static str],
    parts: &'static [(&'static str, &'static [&'static str])],
    lines: Vec<String>,
    at: usize,
    log: Arc<Mutex<Vec<(usize, String)>>>,
}

impl Mind for Script {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        if !message.starts_with("Task:") {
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
        self.log.lock().expect("the log").push((self.id, kind));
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
    log: Arc<Mutex<Vec<(usize, String)>>>,
    made: Arc<AtomicUsize>,
}

impl Scripts {
    fn new(plan: &'static [&'static str], parts: &'static [(&'static str, &'static [&'static str])]) -> Self {
        Self { plan, parts, log: Arc::default(), made: Arc::default() }
    }

    fn make(&self) -> Script {
        let id = self.made.fetch_add(1, Ordering::SeqCst) + 1;
        Script { id, plan: self.plan, parts: self.parts, lines: Vec::new(), at: 0, log: self.log.clone() }
    }

    fn made(&self) -> usize {
        self.made.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Default)]
struct PhoneApp {
    /// Send `Stop` once step 1 is `done` and another step exists.
    cut_when_done: bool,
}

#[derive(Debug, Default)]
struct Seen {
    lines: Vec<Value>,
    cards: Vec<Asked>,
}

fn sent(to: &mpsc::UnboundedSender<FromApp>, line: &Value) {
    let line = serde_json::from_str::<FromApp>(&line.to_string()).expect("a line of the app");
    let _ = to.send(line);
}

async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, app: PhoneApp, kill: watch::Sender<bool>) -> Seen {
    let (mut hands, mut seen) = (world.phone(&Fate::new(&[])), Seen::default());
    let mut answered = HashSet::new();
    while let Some(message) = from.recv().await {
        let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("written")).expect("read");
        seen.lines.push(line.clone());
        match line["type"].as_str() {
            Some("bridge") => {
                let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                let reply = match op {
                    BridgeOp::IsLocked => BridgeReply::Bool { value: false },
                    BridgeOp::Apps => BridgeReply::Apps { apps: hands.apps().await.expect("apps") },
                    op => freefall::alone::perform(&mut hands, op, phone::HOME).await,
                };
                sent(&to, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            Some("order") => {
                let id = line["id"].as_str().unwrap_or_default().to_owned();
                let order: Order = serde_json::from_value(line["order"].clone()).expect("an order");
                if let Some(Ok(text)) = world.carry_out(&Fate::new(&[]), &id, &order).await {
                    sent(&to, &json!({ "type": "did", "id": id, "is_done": true, "text": text }));
                }
            }
            Some("ask") => {
                let inquiry: Asked = serde_json::from_value(line).expect("a question");
                seen.cards.push(inquiry.clone());
                sent(&to, &json!({ "type": "consent", "about": inquiry.id(), "is_given": true }));
            }
            Some("job") => {
                let Some(job) = line["job"].as_object() else { continue };
                let steps = job["steps"].as_array().cloned().unwrap_or_default();
                let first_done = steps.first().is_some_and(|step| step["state"] == "done");
                let has_next = steps.len() > 1;
                if let Some(need) = job.get("need").filter(|need| !need.is_null()) {
                    let inquiry: Asked = serde_json::from_value(need.clone()).expect("a question");
                    if answered.insert(inquiry.id()) {
                        seen.cards.push(inquiry);
                    }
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

/// One request until its last line, or until the app ends.
async fn run(world: &World, wish: &Wish<'_>, scripts: &Scripts, book: &mut dyn Keep, app: PhoneApp) -> (Option<Value>, Seen) {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = || start.elapsed();
    let (kill, mut killed) = watch::channel(false);
    let keep_alive = kill.clone();
    let cut = app.cut_when_done;
    let mut maker = || Some(scripts.make());
    let minds = Minds::alone(&mut maker);
    let app_future = attend(world, from, to, app, kill);
    let work = async {
        let outgoing = tell;
        carry_out(wish, Mode::Smart, &apps(), minds, Shelf { jobs: book, lasting: Lasting::Kept }, Line { incoming: &mut incoming, outgoing: &outgoing }, &clock).await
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
    std::env::temp_dir().join(format!("freefall-here-fixes-ports-{name}-{:016x}", rand::random::<u64>()))
}

/// A standing job after its first part was done, saved to a fresh lasting book. Returns the folder, seal and the seeded book.
async fn standing(name: &str, script: &Scripts, world: &World) -> (std::path::PathBuf, Seal, Jobs) {
    let folder = folder(name);
    let seal = Seal::new(&[7; 32]);
    {
        let mut book = Jobs::load_from(&folder, &seal).expect("a new book");
        let (last, _) = run(world, &wish("a1", WORDS), script, &mut book, PhoneApp { cut_when_done: true }).await;
        assert!(last.is_none(), "the app ended between the two parts");
    }
    let book = Jobs::load_from(&folder, &seal).expect("the lasting book opens again");
    let job = jobs::find(&book, "a1").expect("the book has the job");
    assert!(job.end.is_none(), "the job is still standing");
    assert_eq!(job.parts[0].state, freefall::core::job::State::Proven);
    (folder, seal, book)
}

#[tokio::test(start_paused = true)]
async fn other_words_are_done_while_a_job_stands_and_the_job_stays_in_the_book() {
    let world = World::new();
    let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (folder, _seal, mut book) = standing("other", &seed_scripts, &world).await;
    let before = jobs::find(&book, "a1").cloned().expect("the standing job");
    let scripts = Scripts::new(&["done \"Saat 06:41.\""], &[]);
    let (last, seen) = run(&world, &wish("a2", "Saat kaç"), &scripts, &mut book, PhoneApp::default()).await;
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
        let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
        let (folder, _seal, mut book) = standing(said, &seed_scripts, &world).await;
        let scripts = Scripts::new(&["done \"Bunu yapmamalıydım.\""], &[]);
        let (last, _seen) = run(&world, &wish("a2", said), &scripts, &mut book, PhoneApp::default()).await;
        let last = last.expect("the last line");
        assert_eq!(last_line(&last).0, "failed", "{said}: {last}");
        assert!(last_line(&last).1.starts_with("Durdurdum") && last_line(&last).1.contains("Notu yazdım."), "{said}: {last}");
        assert_eq!(scripts.made(), 0, "{said}: no mind was asked to do the stop word as a new request");
        assert!(jobs::find(&book, "a1").is_none(), "{said}: the standing job is gone from the book: {:?}", book.all());
        drop(std::fs::remove_dir_all(&folder));
    }
}

fn aged(job: &Job) -> Job {
    Job { since: jiff::Zoned::now().datetime().saturating_sub(jiff::Span::new().hours(13)), ..job.clone() }
}

#[tokio::test(start_paused = true)]
async fn an_old_standing_job_goes_on_an_unrelated_request() {
    let world = World::new();
    let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (folder, _seal, mut book) = standing("old-other", &seed_scripts, &world).await;
    let old = aged(jobs::find(&book, "a1").expect("the standing job"));
    jobs::save(&mut book, old).expect("saved");
    let scripts = Scripts::new(&["done \"Saat 06:41.\""], &[]);
    let (last, seen) = run(&world, &wish("a2", "Saat kaç"), &scripts, &mut book, PhoneApp::default()).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last), ("done", "Saat 06:41."), "{last}");
    assert!(jobs::find(&book, "a1").is_none(), "the old job is gone from the book: {:?}", book.all());
    assert!(!seen.lines.iter().any(|line| line["type"] == "job"), "nothing is told about the removal: {:?}", seen.lines);
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn the_same_words_with_an_old_job_ask_to_renew_first() {
    let world = World::new();
    let seed_scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (folder, _seal, mut book) = standing("old-same", &seed_scripts, &world).await;
    let old = aged(jobs::find(&book, "a1").expect("the standing job"));
    jobs::save(&mut book, old).expect("saved");
    let scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS);
    let (last, seen) = run(&world, &wish("a2", WORDS), &scripts, &mut book, PhoneApp::default()).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "rests", "{last}");
    let card = seen.cards.last().expect("yesterday's job asks first: {:?}").clone();
    assert_eq!(card.question, "Devam edeyim mi?", "{card:?}");
    let yes = Wish { id: "a1", answer: Some((card.id(), true)), ..wish("a1", WORDS) };
    let (last, _) = run(&world, &yes, &scripts, &mut book, PhoneApp::default()).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert!(last_line(&last).1.contains("Alarmı kurdum."), "{last}");
    assert_eq!(world.count("not: Zeynep için not"), 1, "nothing was done twice");
    assert_eq!(world.count("alarm: 14:00"), 1);
    assert!(jobs::find(&book, "a1").is_some_and(|job| job.end.is_some()), "the job is over in the book");
    drop(std::fs::remove_dir_all(&folder));
}

