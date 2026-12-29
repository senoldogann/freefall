//! Independent review proofs for multi-part jobs in `mac/src/here.rs` (App/Crew).
//! Every phone, screen, mind, and key here is made up. Each test asserts the
//! expected safe behavior and fails on the current bug.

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
use freefall::core::provider::Trouble;
use freefall::here::{Line, Minds, Shelf, Wish, carry_out};
use freefall::jobs::{self, Lasting};
use freefall::ports::{Device, Mind};
use freefall::store::{Keep, Passing};
use phone::{Fate, World};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

const NOTE: &str = "Notlar'a Zeynep için not yaz";
const ALARM: &str = "Saat'e 14:00 alarmı kur";
const MSG_ALI: &str = "Ali'ye toplantı iptal yaz";
const NOTE_LINES: &[&str] = &["open \"Notlar\"", "tap \"Yeni Not\"", "type \"Metin\" \"Zeynep için not\"", "done \"Notu yazdım.\""];
const ALARM_LINES: &[&str] = &["alarm \"2099-12-26 14:00\"", "done \"Alarmı kurdum.\""];
const ALARM_REWORDED: &[&str] = &["alarm \"2099-12-26 14:00\" \"Toplantı\"", "done \"Alarmı kurdum.\""];
const WA_ALI_LINES: &[&str] = &["open \"WhatsApp\"", "tap \"Ali\"", "type \"Mesaj\" \"Toplantı iptal\"", "tap \"Gönder\"", "done \"Ali'ye yazdım.\""];
const FORM: &str = "open \"Safari\" at \"https://www.ornek.fi/iletisim\"";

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

enum Reply {
    Lines(&'static [&'static str]),
    Fail(u16),
}

struct Script {
    id: usize,
    plan: &'static [&'static str],
    parts: &'static [(&'static str, Reply)],
    proof: &'static [&'static str],
    lines: Vec<String>,
    at: usize,
    fail: Option<u16>,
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
        self.fail = None;
        let (kind, lines): (String, Vec<String>) = if message.contains("one part of a longer job") {
            let mine = message.lines().find(|line| line.contains("YOUR PART")).unwrap_or_default();
            match self.parts.iter().find(|(goal, _)| mine.contains(goal)) {
                Some((goal, Reply::Lines(lines))) => (format!("part:{goal}"), lines.iter().map(|line| (*line).to_owned()).collect()),
                Some((goal, Reply::Fail(status))) => {
                    self.fail = Some(*status);
                    (format!("part_fail:{goal}"), Vec::new())
                }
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
        if let Some(status) = self.fail.take() {
            return Err(BrainError::Status { status, body: "unauthorized".into(), trouble: Trouble::Status(status) });
        }
        let line = self.lines.get(self.at).cloned();
        self.at += 1;
        Ok(line)
    }
}

/// Judge that answers `"asked"` (as Claude does when the owner's words match the step).
struct AskedJudge {
    asked: bool,
}

impl AskedJudge {
    fn new() -> Judge<ScriptOrJudge> {
        Judge::new(ScriptOrJudge::Judge(Self { asked: false }))
    }
}

enum ScriptOrJudge {
    Script(Script),
    Judge(AskedJudge),
}

impl Mind for ScriptOrJudge {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        match self {
            Self::Script(script) => script.ask(message, picture).await,
            Self::Judge(judge) => {
                judge.asked = true;
                Ok(())
            }
        }
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        match self {
            Self::Script(script) => script.next_line().await,
            Self::Judge(judge) => Ok(std::mem::take(&mut judge.asked).then(|| "asked".to_owned())),
        }
    }
}

struct Scripts {
    plan: &'static [&'static str],
    parts: &'static [(&'static str, Reply)],
    proof: &'static [&'static str],
    log: Arc<Mutex<Vec<(usize, String)>>>,
    made: Arc<AtomicUsize>,
}

impl Scripts {
    fn new(plan: &'static [&'static str], parts: &'static [(&'static str, Reply)], proof: &'static [&'static str]) -> Self {
        Self { plan, parts, proof, log: Arc::default(), made: Arc::default() }
    }

    fn make(&self) -> Script {
        let id = self.made.fetch_add(1, Ordering::SeqCst) + 1;
        Script { id, plan: self.plan, parts: self.parts, proof: self.proof, lines: Vec::new(), at: 0, fail: None, log: self.log.clone() }
    }

    fn made(&self) -> usize {
        self.made.load(Ordering::SeqCst)
    }

    fn asks(&self) -> Vec<(usize, String)> {
        self.log.lock().expect("the log").clone()
    }
}

#[derive(Debug, Clone, Default)]
struct PhoneApp {
    /// Answer on a `ToApp::Job { need }` card. `None`: never answers.
    job_owner: Option<bool>,
    /// Answer on a `ToApp::Ask` card (`ASK_AGAIN` / plain consent). `None`: never answers.
    ask_owner: Option<bool>,
    /// Sign in to `world` when answering `true` on a `ToApp::Job` login card.
    sign_in_on_job_card: bool,
    /// Phone is locked starting at the Nth `IsLocked` call for `Duration`.
    lock_at: Option<(usize, Duration)>,
    /// Send `Stop` once step 1 is `done` and another step exists.
    stop_when_first_done: bool,
    /// Send `Stop` (with `wish_id`) on the first `BridgeOp::GoTo { bundle_id: "com.apple.springboard" }` (start of `check_proof`).
    stop_on_proof_home: Option<String>,
}

#[derive(Debug, Default)]
struct Seen {
    lines: Vec<Value>,
    job_cards: Vec<Asked>,
    ask_cards: Vec<Asked>,
    silenced: usize,
    lead_opens: Vec<String>,
}

fn sent(to: &mpsc::UnboundedSender<FromApp>, line: &Value) {
    let line = serde_json::from_str::<FromApp>(&line.to_string()).expect("a line of the app");
    let _ = to.send(line);
}

async fn attend(world: &World, mut from: mpsc::UnboundedReceiver<ToApp>, to: mpsc::UnboundedSender<FromApp>, app: PhoneApp, start: Instant) -> Seen {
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
                if let BridgeOp::Open { bundle_id, link: None } = &op {
                    seen.lead_opens.push(bundle_id.clone());
                }
                if let (Some(stop_id), BridgeOp::GoTo { bundle_id, .. }) = (&app.stop_on_proof_home, &op)
                    && bundle_id == "com.apple.springboard"
                    && !stopped
                {
                    stopped = true;
                    sent(&to, &json!({ "type": "stop", "id": stop_id }));
                }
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
                if matches!(order, Order::Silence { .. }) {
                    seen.silenced += 1;
                    sent(&to, &json!({ "type": "did", "id": id, "is_done": true, "text": "Alarmları kapattım." }));
                } else if let Some(Ok(text)) = world.carry_out(&Fate::new(&[]), &id, &order).await {
                    sent(&to, &json!({ "type": "did", "id": id, "is_done": true, "text": text }));
                }
            }
            Some("ask") => {
                let inquiry: Asked = serde_json::from_value(line).expect("a question");
                seen.ask_cards.push(inquiry.clone());
                if let Some(answer) = app.ask_owner {
                    sent(&to, &json!({ "type": "consent", "about": inquiry.id(), "is_given": answer }));
                }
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
                        seen.job_cards.push(inquiry);
                        if let Some(answer) = app.job_owner {
                            if answer && app.sign_in_on_job_card {
                                world.sign_in();
                            }
                            sent(&to, &json!({ "type": "consent", "about": about, "is_given": answer }));
                        }
                    }
                }
                if first_done && has_next && app.stop_when_first_done && !stopped {
                    stopped = true;
                    sent(&to, &json!({ "type": "stop", "id": job["id"] }));
                }
            }
            _ => {}
        }
    }
    seen
}

async fn run_all(
    world: &World,
    wish: &Wish<'_>,
    mode: Mode,
    scripts: &Scripts,
    with_judge: bool,
    book: &mut dyn Keep,
    app: PhoneApp,
    uptime: Duration,
) -> (Value, Seen) {
    let (tell, from) = mpsc::unbounded_channel();
    let (to, mut incoming) = mpsc::unbounded_channel();
    let start = Instant::now();
    let clock = || uptime + start.elapsed();
    let mut maker = || Some(ScriptOrJudge::Script(scripts.make()));
    let mut judge = with_judge.then(AskedJudge::new);
    let minds = Minds { mind: &mut maker, judge: judge.as_mut(), web: None };
    let app_future = attend(world, from, to, app, start);
    let work = async {
        let outgoing = tell;
        carry_out(wish, mode, &apps(), minds, Shelf { jobs: book, lasting: Lasting::Kept }, Line { incoming: &mut incoming, outgoing: &outgoing }, &clock).await
    };
    let (last, seen) = tokio::join!(work, app_future);
    let last = serde_json::from_str(&serde_json::to_string(&last).expect("written")).expect("read");
    (last, seen)
}

async fn run_with_clock(
    world: &World,
    wish: &Wish<'_>,
    mode: Mode,
    scripts: &Scripts,
    book: &mut dyn Keep,
    app: PhoneApp,
    uptime: Duration,
) -> (Value, Seen) {
    run_all(world, wish, mode, scripts, false, book, app, uptime).await
}

async fn run(world: &World, wish: &Wish<'_>, mode: Mode, scripts: &Scripts, book: &mut dyn Keep, app: PhoneApp) -> (Value, Seen) {
    run_all(world, wish, mode, scripts, false, book, app, Duration::ZERO).await
}

async fn run_judged(world: &World, wish: &Wish<'_>, mode: Mode, scripts: &Scripts, book: &mut dyn Keep, app: PhoneApp) -> (Value, Seen) {
    run_all(world, wish, mode, scripts, true, book, app, Duration::ZERO).await
}

fn last_line(last: &Value) -> (&str, &str) {
    (last["type"].as_str().unwrap_or_default(), last["text"].as_str().unwrap_or_default())
}

// ---------------------------------------------------------------------------
// Finding 1 [TWICE / WITHOUT HIS YES]:
// Uncalled ambient speech (`is_called: false`) escalates to `is_called = true`
// inside every job part (`mac/src/here.rs:181, 733`), bypassing `Mode::Ask`,
// `judge = None`, and `Order::Silence`'s `is_overheard` check (`errand.rs:124`).
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f01_uncalled_speech_job_acts_without_owner_yes() {
    let world = World::new();
    const PLAN: &[&str] = &[
        "part 1 \"Tüm alarmları kapat\" in \"Saat\"",
        "part 2 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
    ];
    const PARTS: &[(&str, Reply)] = &[
        ("Tüm alarmları kapat", Reply::Lines(&["silence \"alarms\"", "done \"Alarmları kapattım.\""])),
        (MSG_ALI, Reply::Lines(WA_ALI_LINES)),
    ];
    let scripts = Scripts::new(PLAN, PARTS, &[]);
    let mut book = Passing::default();
    let uncalled = Wish { id: "u1", words: "Tüm alarmları kapat ve Ali'ye toplantı iptal yaz", is_called: false, by_phrase: false, seen: None };

    // Default Mode::Smart with Claude judge: uncalled speech MUST force Mode::Ask and judge=None,
    // and Order::Silence MUST require owner confirmation (`is_overheard`). Owner never approves (None).
    let (last, seen) = run_judged(&world, &uncalled, Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;

    assert!(
        seen.silenced == 0 && world.count("mesaj: Ali: Toplantı iptal") == 0,
        "uncalled speech acted with 0 owner cards! silenced={}, whatsapp_sent={}, job_cards={:?}, ask_cards={:?}, last={last}",
        seen.silenced,
        world.count("mesaj: Ali: Toplantı iptal"),
        seen.job_cards,
        seen.ask_cards,
    );
}

// ---------------------------------------------------------------------------
// Finding 2 [TWICE]:
// Resuming a standing job (`here.rs:155`) calls `job.doubted(...).answered(..., true)`,
// closing open ledger entries to `State::Absent` BEFORE `Runner::go_on`.
// `try_part` then skips BOTH `is_done` proof verification AND `crew.repeat(key, order)`,
// executing already-completed messages and orders a SECOND time!
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f02_resuming_standing_job_skips_proof_and_repeat_and_acts_twice() {
    let catalog = apps();
    let now = jiff::Zoned::now().datetime();

    // Subcase A: WhatsApp message is ALREADY in Ali's chat when the app died after pressing "Gönder".
    let (wa_extra_sends, wa_last) = {
        let world = World::new();
        world.write_to_each_other("Ali", vec!["Toplantı iptal".into()]);
        let words = "Notlar'a Zeynep için not yaz ve Ali'ye toplantı iptal yaz";
        let plan_lines = vec![
            "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"".to_owned(),
            "part 2 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"".to_owned(),
        ];
        let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
        let mut standing = Job::new("old-wa", words, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
        let step = Step { part: Some(2), kind: "sending".into(), app: "WhatsApp".into(), about: "Ali".into(), content: "Toplantı iptal".into(), is_final: true, order: None };
        standing.ledger.push(Entry { key: ledger::key("old-wa", &step, 0), step, state: LedgerState::Pressed, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
        let mut book = Passing::default();
        jobs::save(&mut book, standing).expect("saved");

        const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES))];
        let scripts = Scripts::new(&[], PARTS, &[]);
        let (last, _seen) = run_judged(&world, &wish("new-wa", words), Mode::Smart, &scripts, &mut book, PhoneApp { ask_owner: Some(true), ..PhoneApp::default() }).await;
        (world.count("mesaj: Ali: Toplantı iptal"), last)
    };

    // Subcase B: Alarm order was ALREADY created by our app under key K before the app died.
    let (alarm_count, alarm_last) = {
        let world = World::new();
        let words = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
        let plan_lines = vec![
            "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"".to_owned(),
            "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"".to_owned(),
        ];
        let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
        let at: jiff::civil::DateTime = "2099-12-26T14:00:00".parse().expect("time");
        let order = Order::Alarm { at, text: String::new(), days: Vec::new() };
        let step = Step { part: Some(2), kind: "order".into(), app: "Freefall".into(), about: String::new(), content: order.title(), is_final: true, order: Some(order.clone()) };
        let key = ledger::key("old-ord", &step, 0);
        // Simulate our app having executed the order under `key` before dying before sending `Did`.
        let receipt = world.carry_out(&Fate::new(&[]), &key, &order).await;
        assert!(matches!(receipt, Some(Ok(_))));
        assert_eq!(world.count("alarm: 14:00"), 1);

        let mut standing = Job::new("old-ord", words, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
        standing.ledger.push(Entry { key, step, state: LedgerState::Intended, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
        let mut book = Passing::default();
        jobs::save(&mut book, standing).expect("saved");

        // Fresh model adds a label ("Toplantı") to the same 14:00 alarm (`is_like == true`).
        const PARTS: &[(&str, Reply)] = &[(ALARM, Reply::Lines(ALARM_REWORDED))];
        let scripts = Scripts::new(&[], PARTS, &[]);
        let (last, _seen) = run(&world, &wish("new-ord", words), Mode::Smart, &scripts, &mut book, PhoneApp { ask_owner: Some(true), ..PhoneApp::default() }).await;
        (world.count("alarm: 14:00"), last)
    };

    assert!(
        wa_extra_sends == 0 && alarm_count == 1,
        "resume skipped proof and repeat! wa_extra_sends={wa_extra_sends} (wa_last={wa_last}), alarm_count={alarm_count} (alarm_last={alarm_last})"
    );
}

// ---------------------------------------------------------------------------
// Finding 3 [TWICE + SAID WRONG]:
// `finish_stopped` (`here.rs:565-582`) calls `runner.stop` (`jobs::remove`),
// deleting the entire job & ledger from disk so repeating the words sends Part 1
// a SECOND time without `ASK_AGAIN`. And when stopped after pressing "Gönder"
// before proof finishes, `Job::result()` (`remains()`) ignores `State::Waiting`
// parts and returns bare `"Durdurdum."`, concealing the press!
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f03_stop_deletes_job_ledger_causing_duplicate_send_and_hiding_press() {
    // Subcase A: Stop in Part 2 after Part 1 sent WhatsApp message to Ali -> retry sends TWICE.
    let (retry_cards, retry_sends, last2) = {
        let world = World::new();
        const WORDS: &str = "Ali'ye toplantı iptal yaz ve Saat'e 14:00 alarm kur";
        const PLAN: &[&str] = &[
            "part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
            "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"",
        ];
        const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES)), (ALARM, Reply::Lines(ALARM_LINES))];
        let scripts = Scripts::new(PLAN, PARTS, &[]);
        let mut book = Passing::default();

        let (last1, _seen1) = run_judged(&world, &wish("s1", WORDS), Mode::Smart, &scripts, &mut book, PhoneApp { stop_when_first_done: true, ..PhoneApp::default() }).await;
        assert_eq!(last_line(&last1).0, "failed", "{last1}");
        assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 1);

        // Owner repeats the same request with a new id; if asked ASK_AGAIN, owner refuses (false).
        let (last2, seen2) = run_judged(&world, &wish("s2", WORDS), Mode::Smart, &scripts, &mut book, PhoneApp { ask_owner: Some(false), ..PhoneApp::default() }).await;
        (seen2.ask_cards.len(), world.count("mesaj: Ali: Toplantı iptal"), last2)
    };

    // Subcase B: Stop arrives during `check_proof` RIGHT AFTER "Gönder" was pressed.
    let (stop_proof_last, stop_proof_book_len) = {
        let world = World::new();
        const PLAN: &[&str] = &["part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\""];
        const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES))];
        let scripts = Scripts::new(PLAN, PARTS, &[]);
        let mut book = Passing::default();

        let (last, _seen) = run_judged(
            &world,
            &wish("sp1", MSG_ALI),
            Mode::Smart,
            &scripts,
            &mut book,
            PhoneApp { stop_on_proof_home: Some("sp1".into()), ..PhoneApp::default() },
        )
        .await;
        assert_eq!(world.count("mesaj: Ali: Toplantı iptal"), 1, "message really was sent before stop");
        (last, book.all().len())
    };

    let stop_text = last_line(&stop_proof_last).1;
    assert!(
        retry_cards > 0 && retry_sends == 1 && (stop_text.contains("Toplantı iptal") || stop_text.contains("bastım")),
        "stop deleted job ledger AND concealed unproven press! retry_cards={retry_cards}, retry_sends={retry_sends} (last2={last2}); stop_during_proof={stop_proof_last}, book_len={stop_proof_book_len}"
    );
}

// ---------------------------------------------------------------------------
// Finding 4 [STUCK — PERMANENT BRICKING]:
// Any unended multi-part job without an open final ledger entry (e.g., ANY
// `BrainError` in Part 2, crash between parts, or declining `ASK_AGAIN`) leaves
// `job.end == None` and hits `return standing(&job)` (`here.rs:128`) for EVERY
// subsequent request forever — unrelated requests, retries, and across restarts!
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f04_brain_error_in_part_two_permanently_bricks_all_future_requests() {
    let world = World::new();
    const WORDS: &str = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
    const PLAN: &[&str] = &[
        "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"",
        "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"",
    ];
    const FAIL_PARTS: &[(&str, Reply)] = &[
        (NOTE, Reply::Lines(NOTE_LINES)),
        (ALARM, Reply::Fail(401)),
    ];
    let failing = Scripts::new(PLAN, FAIL_PARTS, &[]);
    let mut book = Passing::default();

    // Request 1: Part 1 succeeds, Part 2 gets 401 BrainError -> returns Failed without ending job.
    let (last1, _seen1) = run(&world, &wish("b1", WORDS), Mode::Smart, &failing, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last1).0, "failed", "{last1}");
    assert!(last_line(&last1).1.contains("Notu yazdım."), "{last1}");

    // Request 2: Owner asks a completely unrelated plain question ("Saat'e 14:00 alarm kur" / simple answer).
    let healthy = Scripts::new(&["done \"Saat 12:00.\""], &[], &[]);
    let (last2, _seen2) = run(&world, &wish("b2", "Saat kaç?"), Mode::Smart, &healthy, &mut book, PhoneApp::default()).await;
    assert_eq!(
        last_line(&last2).0,
        "done",
        "phone is permanently bricked after Part 2 BrainError! Unrelated request got: {last2}"
    );
}

// ---------------------------------------------------------------------------
// Finding 5 [STUCK — HUNG FOREVER + BOOK HELD]:
// `run_job()` (`here.rs:585-632`) never expires an unanswered gate card
// (`Need::Answer` / `Need::Login` / `Need::Hand`), spinning forever in `wait()`.
// In `engine/src/lib.rs`, `BOOK` stays `Slot::Held` and `OPEN` stays live forever.
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f05_unanswered_job_card_hangs_forever_without_expiring() {
    let world = World::new();
    const PLAN: &[&str] = &[
        "part 1 \"Ali'ye toplantı iptal yaz\" in \"WhatsApp\" sends proof \"Ali\" \"Toplantı iptal\"",
        "part 2 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" after 1 proof \"Zeynep\"",
    ];
    const PARTS: &[(&str, Reply)] = &[(MSG_ALI, Reply::Lines(WA_ALI_LINES)), (NOTE, Reply::Lines(NOTE_LINES))];
    let scripts = Scripts::new(PLAN, PARTS, &[]);
    let mut book = Passing::default();

    // Mode::Ask triggers Need::Answer on WhatsApp "Gönder". Owner walks away (job_owner: None).
    // Even after 13 simulated hours (far past TIME_TO_ANSWER = 45s and OLD = 12h), carry_out never ends!
    let outcome = tokio::time::timeout(
        Duration::from_secs(13 * 3600),
        run(&world, &wish("h1", "Ali'ye toplantı iptal yaz ve Zeynep notu yaz"), Mode::Ask, &scripts, &mut book, PhoneApp::default()),
    )
    .await;

    assert!(outcome.is_ok(), "carry_out hung for 13+ hours on an unanswered Need::Answer job card without expiring!");
}

// ---------------------------------------------------------------------------
// Finding 6 [DIFFERENT FROM MAC + WRONG CARD / SAID WRONG]:
// `App::time()` (`here.rs:369`) adds raw `CLOCK_MONOTONIC_RAW` (entire phone
// uptime, `engine/src/lib.rs:163`) to wall-clock `base` without subtracting
// startup offset. On any iPhone booted > 12h ago:
// (a) a brand-new job's `job.since` is stamped 13h in the future;
// (b) resuming a 1-second-old standing job immediately triggers `job.is_old()`
//     and pops a spurious `"Devam edeyim mi?"` renewal card right after `"Yine de yap"`;
// (c) declining that renewal card returns `BROKE_OFF` (`here.rs:615`).
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f06_uptime_clock_shifts_job_since_and_triggers_spurious_renewal_card() {
    let catalog = apps();
    let world = World::new();
    let uptime = Duration::from_secs(13 * 3600); // realistic phone uptime: 13 hours
    let now = jiff::Zoned::now().datetime();

    // Seed a 1-second-old standing job (same as `engine/tests/calls.rs:230`).
    let words = "Notlar'a Zeynep için not yaz ve Saat'e 14:00 alarm kur";
    let plan_lines = vec![
        "part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\"".to_owned(),
        "part 2 \"Saat'e 14:00 alarmı kur\" in \"Saat\"".to_owned(),
    ];
    let parts = job::read(&plan_lines, &|name| catalog.find(name).is_some()).expect("two parts");
    let mut standing = Job::new("old-up", words, false, parts, now).told(1, "Notu yazdım.").proven(1).begun(2);
    let step = Step { part: Some(2), kind: "sending".into(), app: "Saat".into(), about: String::new(), content: "14:00".into(), is_final: true, order: None };
    standing.ledger.push(Entry { key: ledger::key("old-up", &step, 0), step, state: LedgerState::Unknown, at: now, was_there: false, listed_on: String::new(), after: Vec::new() });
    let mut book = Passing::default();
    jobs::save(&mut book, standing).expect("saved");

    const PARTS: &[(&str, Reply)] = &[(ALARM, Reply::Lines(ALARM_LINES))];
    let scripts = Scripts::new(&[], PARTS, &[]);
    // Owner says YES on ASK_AGAIN, and NO if any unexpected second card appears on the job.
    let (last, seen) = run_with_clock(
        &world,
        &wish("res-up", words),
        Mode::Smart,
        &scripts,
        &mut book,
        PhoneApp { ask_owner: Some(true), job_owner: Some(false), ..PhoneApp::default() },
        uptime,
    )
    .await;

    assert!(
        seen.job_cards.is_empty() && last_line(&last).0 == "done",
        "1-second-old job popped spurious renewal card on 13h uptime! job_cards={:?}, last={last}",
        seen.job_cards
    );
}

// ---------------------------------------------------------------------------
// Finding 7 [DIFFERENT FROM MAC + TWICE]:
// Plain request hitting `Outcome::Needs(gate)` (Scenario 13 of `mac/tests/jobs.rs`)
// is NOT converted into a 1-part job (`Job::of_one`) in `here.rs:180`, unlike Mac
// `shift.rs:147`. It returns Failed telling the owner `"bitince yeniden söyle"`
// without mentioning that Ali's message was already sent; following that instruction
// and saying `"Yine de yap"` sends Ali's message TWICE.
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f07_plain_request_hitting_login_gate_does_not_become_job_unlike_mac() {
    let world = World::new();
    const WORDS: &str = "ornek.fi formundan Ali'ye geliyorum yaz, sonra sepetimi aç";
    const SCRIPT: &[&str] = &[
        FORM,
        "type \"Kime\" \"Ali\"",
        "type \"Mesaj\" \"Geliyorum\"",
        "tap \"Gönder\"",
        "expect \"Ali: Geliyorum\"",
        "open \"Safari\" at \"https://www.ornek.fi/sepet\"",
        "tap \"Giriş Yap\"",
        "need login \"ornek.fi'ye giriş yap\"",
    ];
    const AFTER_LOGIN: &[&str] = &[
        "open \"Safari\" at \"https://www.ornek.fi/sepet\"",
        "done \"Yazdım, sepetin açık.\"",
    ];
    const PARTS: &[(&str, Reply)] = &[("ornek.fi formundan Ali'ye", Reply::Lines(AFTER_LOGIN))];
    let scripts = Scripts::new(SCRIPT, PARTS, &[]);
    let mut book = Passing::default();

    let (last, seen) = run_judged(
        &world,
        &wish("s13", WORDS),
        Mode::Smart,
        &scripts,
        &mut book,
        PhoneApp { job_owner: Some(true), sign_in_on_job_card: true, ..PhoneApp::default() },
    )
    .await;

    assert_eq!(
        last_line(&last).0,
        "done",
        "plain request hitting login gate did NOT become a 1-part job like on the Mac! job_cards={:?}, last={last}, sent={}",
        seen.job_cards,
        world.count("gönderildi: Ali: Geliyorum")
    );
    assert_eq!(world.count("gönderildi: Ali: Geliyorum"), 1);
}

// ---------------------------------------------------------------------------
// Finding 8 [DIFFERENT FROM MAC]:
// `App::check_proof` (`here.rs:639`) reuses `self.mind` (the exact conversation
// that just carried out the part) instead of a fresh mind (unlike Mac
// `shift.rs:384, 427`).
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f08_check_proof_reuses_parts_mind_instead_of_fresh_mind() {
    let world = World::new();
    const PLAN: &[&str] = &["part 1 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" proof \"Zeynep\""];
    const PARTS: &[(&str, Reply)] = &[(NOTE, Reply::Lines(&["open \"Notlar\"", "done \"Yazdım.\""]))];
    const PROOF: &[&str] = &["done \"Göremedim.\""];
    let scripts = Scripts::new(PLAN, PARTS, PROOF);
    let mut book = Passing::default();

    let (last, _seen) = run(&world, &wish("p1", NOTE), Mode::Smart, &scripts, &mut book, PhoneApp::default()).await;
    assert_eq!(last_line(&last).0, "failed", "{last}");

    let asks = scripts.asks();
    let part_mind = asks.iter().find(|(_, kind)| kind.starts_with("part:")).map(|(id, _)| *id).expect("part mind");
    let proof_mind = asks.iter().find(|(_, kind)| kind == "proof").map(|(id, _)| *id).expect("proof mind");
    assert_ne!(
        part_mind, proof_mind,
        "check_proof reused the part's own mind (id={part_mind}) instead of a fresh mind! made={}, asks={asks:?}",
        scripts.made()
    );
}

// ---------------------------------------------------------------------------
// Finding 10 [STUCK / DIFFERENT FROM MAC]:
// `here.rs` never calls `runner.wake()` when the phone unlocks.
// (a) A `Need::Login` gate whose `lead_to` first ran while locked never re-opens
//     Safari after unlock.
// (b) A phone locked for ~2 min builds a 128s exponential backoff pause in `Runner`,
//     freezing the job for > 2 minutes AFTER the owner unlocks it!
// ---------------------------------------------------------------------------
#[tokio::test(start_paused = true)]
async fn f10_unlocking_phone_never_wakes_runner_or_reopens_login_page() {
    // Subcase A: Locked when `lead_to` fires on Need::Login -> Safari is NEVER opened after unlock.
    {
        let world = World::new();
        const PLAN: &[&str] = &[
            "part 1 \"Sepetteki siparişi tamamla\" in \"Safari\" sends proof \"Siparişin alındı\"",
            "part 2 \"Notlar'a Zeynep için not yaz\" in \"Notlar\" after 1 proof \"Zeynep\"",
        ];
        const PARTS: &[(&str, Reply)] = &[
            ("Sepetteki siparişi tamamla", Reply::Lines(&["open \"Safari\" at \"https://www.ornek.fi/sepet\"", "need login \"ornek.fi'ye giriş yap\""])),
            (NOTE, Reply::Lines(NOTE_LINES)),
        ];
        let scripts = Scripts::new(PLAN, PARTS, &[]);
        let mut book = Passing::default();

        // IsLocked call #1 is plain scope (unlocked); #2 is act() (unlocked); #3 is lead_to() (LOCKED for 2s!).
        // Owner never taps the card, so we wait 30s after unlock and check if `lead_to` opened Safari (`link: None`).
        let (tell, from) = mpsc::unbounded_channel();
        let (to, mut incoming) = mpsc::unbounded_channel();
        let start = Instant::now();
        let clock = || start.elapsed();
        let mut maker = || Some(scripts.make());
        let minds = Minds::alone(&mut maker);
        let app = PhoneApp { lock_at: Some((3, Duration::from_secs(2))), ..PhoneApp::default() };
        let app_handle = tokio::spawn(async move { attend(&world, from, to, app, start).await });

        let req = wish("lk1", "Sepeti sipariş et ve not yaz");
        let catalog = apps();
        let work = carry_out(
            &req,
            Mode::Smart,
            &catalog,
            minds,
            Shelf { jobs: &mut book, lasting: Lasting::Kept },
            Line { incoming: &mut incoming, outgoing: &tell },
            &clock,
        );
        let _ = tokio::time::timeout(Duration::from_secs(30), work).await;
        drop(tell);
        let seen = app_handle.await.expect("attend");
        assert!(
            !seen.job_cards.is_empty(),
            "sanity: login card was shown"
        );
        assert!(
            seen.lead_opens.iter().any(|b| b == "com.apple.mobilesafari"),
            "after unlocking the phone, `lead_to` NEVER retried to open Safari for the login card! lead_opens={:?}",
            seen.lead_opens
        );
    }
}
