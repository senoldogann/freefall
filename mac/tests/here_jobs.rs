//! Whole jobs done inside the app of the phone: a request that becomes several parts runs part after part with a fresh mind for
//! each, shows how far it is, waits for the owner where only he can go on, and leaves the job standing when the app is gone.

#[allow(dead_code, reason = "phone.rs needs the rest of it")]
mod phone;

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use freefall::brain::BrainError;
use freefall::bridge::{BridgeOp, BridgeReply};
use freefall::companion::{FromApp, ToApp};
use freefall::consent::Inquiry as Asked;
use freefall::core::atlas::Atlas;
use freefall::core::catalog::{App, Catalog};
use freefall::core::guard::Mode;
use freefall::core::job::State;
use freefall::core::order::Order;
use freefall::here::{Line, Minds, Planning, Shelf, Wish, carry_out};
use freefall::jobs::{self, Lasting};
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Jobs, Keep, Passing};
use freefall::web::{Found, Question, Web};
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

const UNPROVEN: &[&str] = &["part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\""];
const UNPROVEN_SCRIPTS: &[(&str, &[&str])] = &[(NOTE, &["open \"Notlar\"", "done \"Yazdım.\""])];
const NO_PROOF: &[&str] = &["done \"Göremedim.\""];

const GATE: &str = "Sepetteki siparişi tamamla";
const GATE_SCRIPTS: &[(&str, &[&str])] = &[(GATE, &["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "need login \"ornek.fi'ye giriş yap\""]), (NOTE, NOTE_LINES)];
const GATE_PARTS: &[&str] = &[
    "part 1 \"Sepetteki siparişi tamamla\" in \"Safari\" sends proof \"Siparişin alındı\"",
    "part 2 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" after 1 proof \"Zeynep\"",
];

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
    Wish { id, words, is_called: true, by_phrase: false, seen: None, before: Vec::new(), chat: None, is_following: false, answer: None, attachment: None, waited: Duration::ZERO }
}

/// A mind that answers from a script: the plan, each part by what that part is about, and what a look at the proof says.
struct Script {
    id: usize,
    plan: &'static [&'static str],
    parts: &'static [(&'static str, &'static [&'static str])],
    proof: &'static [&'static str],
    lines: Vec<String>,
    at: usize,
    log: Arc<Mutex<Vec<(usize, String)>>>,
}

impl Mind for Script {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        // what comes after a line is what the phone said to it, and the script goes on where it was
        if !message.starts_with("Task:") {
            // after changing something, `done` makes the agent look once more before it ends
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
            ("proof".into(), self.proof.iter().map(|line| (*line).to_owned()).collect())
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

/// Makes a fresh mind whenever the crew asks for one and keeps what each of them was asked.
struct Scripts {
    plan: &'static [&'static str],
    parts: &'static [(&'static str, &'static [&'static str])],
    proof: &'static [&'static str],
    log: Arc<Mutex<Vec<(usize, String)>>>,
    made: Arc<AtomicUsize>,
}

impl Scripts {
    fn new(plan: &'static [&'static str], parts: &'static [(&'static str, &'static [&'static str])], proof: &'static [&'static str]) -> Self {
        Self { plan, parts, proof, log: Arc::default(), made: Arc::default() }
    }

    fn make(&self) -> Script {
        let id = self.made.fetch_add(1, Ordering::SeqCst) + 1;
        Script { id, plan: self.plan, parts: self.parts, proof: self.proof, lines: Vec::new(), at: 0, log: self.log.clone() }
    }

    fn made(&self) -> usize {
        self.made.load(Ordering::SeqCst)
    }

    fn asks(&self) -> Vec<(usize, String)> {
        self.log.lock().expect("the log").clone()
    }
}

/// What the owner and the app do while the crew works.
#[derive(Debug, Clone, Default)]
struct PhoneApp {
    /// The phone is locked for this long, beginning with the IsLocked call with this number.
    lock_at: Option<(usize, Duration)>,
    /// He presses stop when the first part is done and the next is at hand.
    stop_when_done: bool,
    /// The app ends when the first part is done and the next is at hand.
    cut_when_done: bool,
    /// Whoever searches the internet for it.
    web: Option<Web>,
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

async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, app: PhoneApp, start: Instant, kill: watch::Sender<bool>) -> Seen {
    let (mut hands, mut seen) = (world.phone(&Fate::new(&[])), Seen::default());
    let mut answered = HashSet::new();
    let mut stopped = false;
    let mut locks = 0usize;
    let mut lock_until = None;
    while let Some(message) = from.recv().await {
        let line: Value = serde_json::from_str(&serde_json::to_string(&message).expect("written")).expect("read");
        seen.lines.push(line.clone());
        match line["type"].as_str() {
            Some("bridge") => {
                let op: BridgeOp = serde_json::from_value(line["op"].clone()).expect("an operation");
                let reply = match op {
                    BridgeOp::IsLocked => {
                        locks += 1;
                        if let Some((at, time)) = app.lock_at
                            && locks >= at
                            && lock_until.is_none()
                        {
                            lock_until = Some(start + time);
                        }
                        let is_locked = lock_until.is_some_and(|until| Instant::now() < until);
                        BridgeReply::Bool { value: is_locked }
                    }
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
                sent(&to, &json!({ "type": "consent", "about": inquiry.id(), "is_given": true }));
            }
            Some("job") => {
                let Some(job) = line["job"].as_object() else { continue };
                let steps = job["steps"].as_array().cloned().unwrap_or_default();
                let first_done = steps.first().is_some_and(|step| step["state"] == "done");
                let has_next = steps.len() > 1;
                if let Some(need) = job.get("need").filter(|need| !need.is_null())
                {
                    let inquiry: Asked = serde_json::from_value(need.clone()).expect("a question");
                    if answered.insert(inquiry.id()) {
                        seen.cards.push(inquiry);
                    }
                }
                if first_done && has_next && app.stop_when_done && !stopped {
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

/// One request until its last line, or until the app ends.
async fn run(world: &World, wish: &Wish<'_>, scripts: &Scripts, book: &mut dyn Keep, lasting: Lasting, app: PhoneApp) -> (Option<Value>, Seen) {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = || start.elapsed();
    let (kill, mut killed) = watch::channel(false);
    let keep_alive = kill.clone();
    let cut = app.cut_when_done;
    let mut maker = || Some(scripts.make());
    let minds = Minds { web: app.web.clone(), ..Minds::alone(&mut maker) };
    let app_future = attend(world, from, to, app, start, kill);
    let work = async {
        let outgoing = tell;
        carry_out(wish, Mode::Smart, &apps(), minds, Shelf { jobs: book, lasting, planning: Planning::default(), layouts: None, habits: &[], facts: &[], ways: &[], atlas: &Atlas::default(), memory: None }, Line { incoming: &mut incoming, outgoing: &outgoing, turns: &phone::alone() }, &clock).await.last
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

#[tokio::test(start_paused = true)]
async fn parts_become_a_job_and_each_part_gets_a_fresh_mind() {
    let world = World::new();
    let scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS, &[]);
    let mut book = Passing::default();
    let (last, seen) = run(&world, &wish("a1", WORDS), &scripts, &mut book, Lasting::Kept, PhoneApp::default()).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert!(last_line(&last).1.contains("Notu yazdım.") && last_line(&last).1.contains("Alarmı kurdum."), "{last}");
    assert_eq!(world.count("not: Zeynep için not"), 1);
    assert_eq!(world.count("alarm: 14:00"), 1);
    assert!(
        seen.lines.iter().any(|line| line["type"] == "job"
            && line["job"]["steps"].as_array().is_some_and(|steps| steps.len() == 2 && steps.iter().all(|step| step["state"] == "done"))),
        "the owner saw how far the job was: {:?}",
        seen.lines
    );

    // a fresh mind for the plan and one for each part; none of them saw another part
    assert_eq!(scripts.made(), 4, "one for the plan, one for each part, and one that would look at the proof if the phone did not find it");
    let asks = scripts.asks();
    let ids: HashSet<usize> = asks.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids.len(), 3);
    assert_eq!(asks.iter().filter(|(_, kind)| kind == "plan").count(), 1);
    for id in &ids {
        let kinds: Vec<&str> = asks.iter().filter(|(other, _)| other == id).map(|(_, kind)| kind.as_str()).collect();
        assert!(!(kinds.iter().any(|kind| kind.contains(NOTE)) && kinds.iter().any(|kind| kind.contains(ALARM))), "mind {id} saw both parts: {kinds:?}");
    }
    assert!(asks.iter().any(|(_, kind)| kind == &format!("part:{NOTE}")));
    assert!(asks.iter().any(|(_, kind)| kind == &format!("part:{ALARM}")));
}

#[tokio::test(start_paused = true)]
async fn a_part_that_cannot_be_proven_ends_failed() {
    let world = World::new();
    let scripts = Scripts::new(UNPROVEN, UNPROVEN_SCRIPTS, NO_PROOF);
    let mut book = Passing::default();
    let (last, seen) = run(&world, &wish("a1", NOTE), &scripts, &mut book, Lasting::Kept, PhoneApp::default()).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "failed", "{last}");
    assert!(last_line(&last).1.contains("göremedim"), "{last}");
    assert_eq!(world.count("not: Zeynep için not"), 0);
    assert!(scripts.asks().iter().any(|(_, kind)| kind == "proof"), "somebody looked at what was done: {:?}", scripts.asks());
    assert!(seen.cards.is_empty(), "nobody had to be asked: {:?}", seen.cards);
}

#[tokio::test(start_paused = true)]
async fn his_no_at_a_gate_ends_the_job_without_doing_the_next_part() {
    let world = World::new();
    let scripts = Scripts::new(GATE_PARTS, GATE_SCRIPTS, &[]);
    let mut book = Passing::default();
    let (last, seen) = run(&world, &wish("a1", "Sepeti sipariş et ve Zeynep için not yaz"), &scripts, &mut book, Lasting::Kept, PhoneApp::default()).await;
    assert_eq!(last_line(&last.expect("the last line")).0, "rests");
    let card = seen.cards.first().expect("the card went out with the job").id();
    let no = Wish { answer: Some((card, false, None)), ..wish("a1", "Sepeti sipariş et ve Zeynep için not yaz") };
    let (last, _seen) = run(&world, &no, &scripts, &mut book, Lasting::Kept, PhoneApp::default()).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "failed", "{last}");
    assert!(last_line(&last).1.contains("vazgeçtin") || last_line(&last).1.contains("Olmadı"), "{last}");
    assert_eq!(seen.cards.len(), 1, "the card went out with the job: {:?}; last {last}", seen.cards);
    assert!(seen.cards[0].question.contains("Giriş"), "{:?}", seen.cards);
    assert_eq!(world.count("not: Zeynep için not"), 0, "the next part was not done");
    assert!(scripts.asks().iter().all(|(_, kind)| !kind.contains(NOTE)), "the next part was not even begun: {:?}", scripts.asks());
    assert!(book.all().iter().all(|job| job.end.is_some()), "the job is over in the book");
}

#[tokio::test(start_paused = true)]
async fn a_stop_in_the_middle_tells_what_was_done() {
    let world = World::new();
    let scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS, &[]);
    let mut book = Passing::default();
    let (last, seen) = run(&world, &wish("a1", WORDS), &scripts, &mut book, Lasting::Kept, PhoneApp { stop_when_done: true, ..PhoneApp::default() }).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "failed", "{last}");
    assert!(last_line(&last).1.contains("Durdurdum") && last_line(&last).1.contains("Notu yazdım."), "the last line tells what was done: {last}; facts {:?}; asks {:?}", world.facts(), scripts.asks());
    assert_eq!(world.count("not: Zeynep için not"), 1);
    assert_eq!(world.count("alarm: 14:00"), 0, "nothing after the stop");
    assert!(book.all().iter().all(|job| job.end.is_some()), "what was stopped is not open any more: {:?}", book.all());
    let is_last = |line: &Value| ["done", "answer", "failed"].contains(&line["type"].as_str().unwrap_or_default());
    assert!(!seen.lines.iter().any(is_last), "there is only the one last line: {:?}", seen.lines);
}

#[tokio::test(start_paused = true)]
async fn an_app_that_ends_between_two_parts_leaves_the_job_standing() {
    let folder = std::env::temp_dir().join(format!("freefall-here-jobs-{:016x}", rand::random::<u64>()));
    let seal = Seal::new(&[7; 32]);
    let world = World::new();
    let scripts = Scripts::new(TWO_PARTS, TWO_SCRIPTS, &[]);
    {
        let mut book = Jobs::load_from(&folder, &seal).expect("a new book");
        let (last, _seen) = run(&world, &wish("a1", WORDS), &scripts, &mut book, Lasting::Kept, PhoneApp { cut_when_done: true, ..PhoneApp::default() }).await;
        assert!(last.is_none(), "the app ended between the two parts");
    }
    let mut book = Jobs::load_from(&folder, &seal).expect("the lasting book opens again");
    let job = jobs::find(&book, "a1").expect("the book has the job");
    assert!(job.end.is_none(), "the job is still standing");
    assert_eq!(job.parts[0].state, State::Proven);
    assert_ne!(job.parts[1].state, State::Proven);
    assert_eq!(world.count("not: Zeynep için not"), 1);
    assert_eq!(world.count("alarm: 14:00"), 0);

    // the same words go on with what is left, and nothing is done a second time
    let later = Scripts::new(TWO_PARTS, TWO_SCRIPTS, &[]);
    let (last, _seen) = run(&world, &wish("a2", WORDS), &later, &mut book, Lasting::Kept, PhoneApp::default()).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert!(later.asks().iter().all(|(_, kind)| kind != "plan" && !kind.contains(NOTE)), "{:?}", later.asks());
    assert_eq!(world.count("not: Zeynep için not"), 1, "nothing was done a second time");
    assert_eq!(world.count("alarm: 14:00"), 1);
    drop(std::fs::remove_dir_all(&folder));
}

#[tokio::test(start_paused = true)]
async fn a_locked_phone_waits_and_says_so_once_until_it_is_open() {
    let world = World::new();
    let scripts = Scripts::new(UNPROVEN, &[(NOTE, NOTE_LINES)], &[]);
    let mut book = Passing::default();
    let (last, seen) = run(&world, &wish("a1", NOTE), &scripts, &mut book, Lasting::Kept, PhoneApp { lock_at: Some((2, Duration::from_secs(3))), ..PhoneApp::default() }).await;
    let last = last.expect("the last line");
    assert_eq!(last_line(&last).0, "done", "{last}");
    assert!(last_line(&last).1.contains("Notu yazdım."), "{last}");
    assert_eq!(world.count("not: Zeynep için not"), 1);
    let told = |line: &&Value| line["type"] == "working" && line["text"].as_str().is_some_and(|text| text.to_lowercase().contains("kilid"));
    assert_eq!(seen.lines.iter().filter(told).count(), 1, "the owner heard once that the phone is locked: {:?}", seen.lines);
}

/// What a part has found out is for the job, and he hears what came of all of it.
#[tokio::test(start_paused = true)]
async fn nothing_is_said_early_of_what_a_part_looks_up() {
    const MATCH: &str = "Sonraki maçı bul";
    let (web, mut questions) = mpsc::unbounded_channel::<Question>();
    tokio::spawn(async move {
        while let Some(question) = questions.recv().await {
            let _ = question.opening.send("Maç yarın.".into());
            tokio::time::sleep(Duration::from_secs(5)).await;
            let _ = question.reply.send(Ok(Found { text: "Maç yarın.\n\n## Ayrıntı\n- Rakip: Göztepe".into(), sources: Vec::new() }));
        }
    });
    let world = World::new();
    let scripts = Scripts::new(&["part 1 \"Sonraki maçı bul\" in \"Safari\"", "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\""], &[(MATCH, &["web \"maç\""]), (ALARM, ALARM_LINES)], &[]);
    let (last, seen) = run(&world, &wish("a1", "Sonraki maçı bul ve 14:00 alarm kur"), &scripts, &mut Passing::default(), Lasting::Kept, PhoneApp { web: Some(web), ..PhoneApp::default() }).await;
    let last = last.expect("the last line");
    assert!(last_line(&last).0 == "done" && last_line(&last).1.contains("Maç yarın."), "{last}");
    assert!(seen.lines.iter().all(|line| line["type"] != "opening"), "{:?}", seen.lines);
}
