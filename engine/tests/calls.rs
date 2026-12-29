//! The last line over the C calls: exactly once, after the parts are done, at a
//! gate question, when a part fails for good, and when the owner stops a job.
//! Every provider is a made-up server on this device, every key is invented.
//!
//! Guard tests, already green on 49d4577: the finished two-part job, the gate
//! question, and the stop while a part runs. Red before their fixes: the part
//! that cannot be thought out (its last line left out what was done), and the
//! standing job after a death between the press and the note (same words were
//! refused in a sentence instead of asking once, then going on at part two).

use std::collections::VecDeque;
use std::ffi::{CString, c_char, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use freefall::consent::Inquiry;
use freefall::core::job::{self, Job, State as PartState};
use freefall::core::ledger::{Entry, State, Step};
use freefall::core::screen::Screen;
use freefall::jobs;
use freefall::seal::Seal;
use freefall::store::{Jobs, Keep};
use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_key, freefall_here_open};
use serde_json::{Value, json};

const KEY: &str = "invented-key-for-the-last-line";
const SEAL: [u8; 32] = [7; 32];
const WORDS: &str = "Safari'de iki adımı yap";
const PLAN: &[&str] = &[
    "part 1 \"ilk notu bul\" in \"Safari\"",
    "part 2 \"ikinci notu bul\" in \"Safari\"",
];
const FIRST: &str = "Birinci adım tamam.";
const SECOND: &str = "İkinci adım tamam.";

/// There is one agent and one book in a program.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone)]
struct Question {
    body: Value,
}

enum Play {
    Says(String),
    Hangs(String),
}

struct Server {
    port: u16,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new(plays: Vec<Play>) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let plays = Arc::new(Mutex::new(VecDeque::from(plays)));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("a caller");
                let Some(question) = read(&mut stream) else { continue };
                heard.lock().expect("the list").push(question.body["messages"].to_string());
                let play = plays.lock().expect("the plays").pop_front().expect("no more plays");
                match play {
                    Play::Says(text) => drop(stream.write_all(text.as_bytes())),
                    Play::Hangs(text) => {
                        drop(stream.write_all(text.as_bytes()));
                        std::thread::spawn(move || drop(stream.read(&mut [0; 1])));
                    }
                }
            }
        });
        Self { port, asked }
    }

    fn count(&self) -> usize {
        self.asked.lock().expect("the list").len()
    }

    fn was_asked(&self, text: &str) -> bool {
        self.asked.lock().expect("the list").iter().any(|body| body.contains(text))
    }
}

fn read(stream: &mut std::net::TcpStream) -> Option<Question> {
    let (mut request, mut part) = (Vec::new(), [0; 4096]);
    loop {
        let count = stream.read(&mut part).ok().filter(|count| *count > 0)?;
        request.extend_from_slice(&part[..count]);
        let Some(end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&request[..end]).into_owned();
        let length = head.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
        if request.len() >= end + 4 + length {
            return Some(Question { body: serde_json::from_slice(&request[end + 4..]).expect("json") });
        }
    }
}

const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

fn says(text: &str) -> Play {
    let chunk = json!({ "choices": [{ "delta": { "content": text } }], "usage": null });
    let last = json!({ "choices": [], "usage": { "prompt_tokens": 10, "completion_tokens": 10 } });
    Play::Says(format!("{HEAD}data: {chunk}\n\ndata: {last}\n\ndata: [DONE]\n\n"))
}

fn hangs() -> Play {
    let chunk = json!({ "choices": [{ "delta": { "content": "düşünüyorum" } }], "usage": null });
    Play::Hangs(format!("{HEAD}data: {chunk}\n\n"))
}

fn refuses() -> Play {
    let body = json!({ "error": { "message": "no", "type": "invalid_request_error" } }).to_string();
    Play::Says(format!("HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()))
}

fn folder() -> PathBuf {
    static FOLDERS: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let folder = std::env::temp_dir().join(format!("freefall-calls-{}-{time}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

fn open(folder: &Path) -> bool {
    let folder = CString::new(folder.to_str().expect("a UTF-8 folder")).expect("no zero");
    // SAFETY: both live until this returns.
    unsafe { freefall_here_open(folder.as_ptr(), SEAL.as_ptr(), SEAL.len()) }
}

fn keep_key() -> bool {
    // SAFETY: both live until this returns.
    unsafe { freefall_here_key(c"openai".as_ptr(), KEY.as_ptr(), KEY.len()) }
}

fn thinker(port: u16) -> Value {
    json!({ "provider": "openai", "model": "rehearsed", "request_cents": 100_000, "day_cents": 100_000, "rehearsed_port": port })
}

fn request(id: &str, port: u16) -> String {
    request_for(id, WORDS, port)
}

fn request_for(id: &str, words: &str, port: u16) -> String {
    json!({
        "id": id, "words": words, "is_called": true, "by_phrase": false, "mode": "smart",
        "local_time": jiff::Zoned::now().datetime(), "thinker": thinker(port),
        "apps": [{ "bundle_id": "com.apple.mobilesafari", "name": "Safari", "schemes": [] }]
    })
    .to_string()
}

extern "C" fn tell(line: *const c_char, context: *mut c_void) {
    // SAFETY: the sender lives as long as the test, and lines come one after the other.
    let (told, line) = unsafe { (&*context.cast::<Sender<String>>(), std::ffi::CStr::from_ptr(line)) };
    drop(told.send(line.to_string_lossy().into_owned()));
}

fn hear(line: &Value) -> bool {
    let line = CString::new(line.to_string()).expect("no zero");
    // SAFETY: it lives until this returns.
    unsafe { freefall_here_hear(line.as_ptr()) }
}

fn is_last(line: &Value) -> bool {
    matches!(line["type"].as_str(), Some("done" | "answer" | "failed"))
}

/// Drives one request through the C calls. Every bridge call is answered as a
/// phone with an empty page would, and `on_line` may answer a job's question.
fn run(request: &str, mut on_line: impl FnMut(&Value)) -> Vec<Value> {
    let (told, lines) = channel::<String>();
    let (request, told) = (CString::new(request).expect("no zero"), Box::leak(Box::new(told)));
    // SAFETY: the sender is never freed.
    assert!(unsafe { freefall_here_begin(request.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) }, "the request begins");
    let mut seen = Vec::new();
    loop {
        let text = lines.recv_timeout(Duration::from_secs(30)).expect("a line");
        let line: Value = serde_json::from_str(&text).expect("json");
        on_line(&line);
        if line["type"] == "bridge" {
            let reply = match line["op"]["op"].as_str() {
                Some("is_locked") => json!({ "kind": "bool", "value": false }),
                Some("read_front") => json!({ "kind": "screen", "screen": Screen::default(), "secrets": [], "is_still": true }),
                Some("open") => json!({ "kind": "pid", "pid": 1 }),
                _ => json!({ "kind": "ok" }),
            };
            let _ = hear(&json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
        }
        let last = is_last(&line);
        seen.push(line);
        if last {
            assert!(lines.recv_timeout(Duration::from_millis(300)).is_err(), "the last line is the last one: {seen:?}");
            return seen;
        }
    }
}

fn only_last(seen: &[Value]) -> &Value {
    let last: Vec<&Value> = seen.iter().filter(|line| is_last(line)).collect();
    assert_eq!(last.len(), 1, "exactly one last line: {seen:?}");
    last[0]
}

/// The book after the app died in part two: part one proven, a final press in
/// part two whose answer never reached the book.
fn seed_standing(folder: &Path, id: &str) {
    let seal = Seal::new(&SEAL);
    let mut book = Jobs::load_from(folder, &seal).expect("a new book");
    let now = jiff::Zoned::now().datetime();
    let lines = PLAN.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
    let parts = job::read(&lines, &|name| name == "Safari").expect("two parts");
    let mut job = Job::new(id, WORDS, false, parts, now).proven(1);
    job.parts[0].said = FIRST.to_owned();
    job = job.begun(2);
    job.ledger.push(Entry {
        key: "k2".into(),
        step: Step { part: Some(2), kind: "sending".into(), app: "Safari".into(), about: String::new(), content: "İkinci not".into(), is_final: true, order: None },
        state: State::Unknown,
        at: now,
        was_there: false,
        listed_on: String::new(),
        after: Vec::new(),
    });
    jobs::save(&mut book, job).expect("the standing job is written");
}

fn settled() -> (PathBuf, Server) {
    let folder = folder();
    let server = Server::new(vec![says(&PLAN.join("\n")), says(&format!("done \"{FIRST}\"")), says(&format!("done \"{SECOND}\""))]);
    assert!(open(&folder) && keep_key());
    (folder, server)
}

#[test]
fn a_job_of_two_parts_ends_with_one_last_line_after_both_are_done() {
    let _serial = one_at_a_time();
    let (folder, server) = settled();
    let seen = run(&request("done", server.port), |_| {});
    let last = only_last(&seen);
    assert_eq!(last["type"], "done", "{last}");
    let text = last["text"].as_str().unwrap_or_default();
    assert!(text.contains(FIRST) && text.contains(SECOND), "{last}");
    let idx = seen.iter().position(|line| line == last).expect("the last line");
    assert!(seen[..idx].iter().any(|line| line["type"] == "job"
        && line["job"]["steps"].as_array().is_some_and(|steps| steps.len() == 2 && steps.iter().all(|step| step["state"] == "done"))),
        "the last line comes after both parts are done: {seen:?}");
    assert_eq!(server.count(), 3, "the plan and one mind for each part: {:?}", server.asked);
    assert!(server.was_asked("ilk notu bul") && server.was_asked("ikinci notu bul"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_part_that_fails_for_good_says_what_was_done() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![says(&PLAN.join("\n")), says(&format!("done \"{FIRST}\"")), refuses()]);
    assert!(open(&folder) && keep_key());
    let seen = run(&request("failed", server.port), |_| {});
    let last = only_last(&seen);
    assert_eq!(last["type"], "failed", "{last}");
    let text = last["text"].as_str().unwrap_or_default();
    assert!(text.contains(FIRST), "the last line says what was done: {last}");
    assert!(!text.contains(SECOND), "it does not claim the whole job was done: {last}");
    assert_eq!(server.count(), 3, "{:?}", server.asked);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_stop_while_a_part_runs_says_stopped_not_failed() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![says(&PLAN.join("\n")), says(&format!("done \"{FIRST}\"")), hangs()]);
    assert!(open(&folder) && keep_key());
    let asked = server.asked.clone();
    let stopper = std::thread::spawn(move || {
        for _ in 0..500 {
            if asked.lock().expect("the list").len() >= 3 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(asked.lock().expect("the list").len() >= 3, "the second part was asked");
        std::thread::sleep(Duration::from_millis(100));
        assert!(hear(&json!({ "type": "stop", "id": "stopped" })));
    });
    let seen = run(&request("stopped", server.port), |_| {});
    stopper.join().expect("the stop was sent");
    let last = only_last(&seen);
    assert_eq!(last["type"], "failed", "{last}");
    let text = last["text"].as_str().unwrap_or_default();
    assert!(text.contains("Durdurdum") && text.contains(FIRST), "stopped and what was done: {last}");
    assert!(!text.contains(SECOND) && !text.contains("Olmadı") && !text.contains("aksilik"), "not a failure: {last}");
    assert_eq!(server.count(), 3, "the stopped part was not asked again: {:?}", server.asked);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn death_between_the_press_and_the_note_asks_before_part_two_and_keeps_part_one() {
    let _serial = one_at_a_time();
    let folder = folder();
    seed_standing(&folder, "old");
    let server = Server::new(vec![says("done \"Başka bir iş tamam.\""), says(&format!("done \"{SECOND}\""))]);
    assert!(open(&folder) && keep_key());
    let seal = Seal::new(&SEAL);
    let ask_again_card = |line: &Value| {
        if line["type"] != "ask" {
            return false;
        }
        let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a card");
        assert_eq!(inquiry.question, "Bunu daha önce yapmış olabilirim. Yine de yapayım mı?");
        assert_eq!(inquiry.yes, "Yine de yap");
        assert!(inquiry.content.contains("İkinci not"), "{inquiry:?}");
        true
    };
    // No answer, then no: nothing is pressed and the standing job stays as it was.
    for (id, answer) in [("silent", None), ("no", Some(false))] {
        let mut cards = 0;
        let seen = run(&request(id, server.port), |line| {
            if ask_again_card(line) {
                let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a card");
                let reply = match answer {
                    Some(is_given) => json!({ "type": "consent", "about": inquiry.id(), "is_given": is_given }),
                    None => json!({ "type": "stop", "id": id }),
                };
                assert!(hear(&reply));
                cards += 1;
            }
            assert!(line["type"] != "job" || line["job"]["need"].is_null(), "no other card before the answer: {line}");
        });
        assert_eq!(cards, 1, "asked once before part two: {seen:?}");
        let last = only_last(&seen);
        assert_eq!(last["type"], "failed", "{last}");
        assert!(last["text"].as_str().is_some_and(|text| text.contains("bir daha yapmadım")), "{last}");
        assert_eq!(server.count(), 0, "nothing of part two was asked of a mind: {:?}", server.asked);
        let book = Jobs::load_from(&folder, &seal).expect("the book is still there");
        assert_eq!(book.all().len(), 1, "one job: {:?}", book.all());
        let job = jobs::find(&book, "old").expect("the old job");
        assert!(job.end.is_none() && job.parts[0].state == PartState::Proven && job.parts[1].state != PartState::Proven, "{job:?}");
        assert_eq!(job.ledger[0].state, State::Unknown, "nothing was pressed or settled: {:?}", job.ledger);
    }
    // Other words with the job standing are done as usual and the job stays as it was.
    let other = request_for("other", "Safari'de başka bir şey yap", server.port);
    let seen = run(&other, |line| {
        assert!(line["type"] != "ask" && (line["type"] != "job" || line["job"]["need"].is_null()), "nothing is asked for other words: {line}");
    });
    let last = only_last(&seen);
    assert_eq!(last["type"], "done", "{last}");
    assert!(last["text"].as_str().is_some_and(|text| text.contains("Başka bir iş tamam.")), "{last}");
    assert_eq!(server.count(), 1, "the other request got its own mind: {:?}", server.asked);
    let book = Jobs::load_from(&folder, &seal).expect("the book is still there");
    assert_eq!(book.all().len(), 1, "one job after other words: {:?}", book.all());
    let job = jobs::find(&book, "old").expect("the old job");
    assert!(job.end.is_none() && job.parts[0].state == PartState::Proven && job.parts[1].state != PartState::Proven, "{job:?}");
    assert_eq!(job.ledger[0].state, State::Unknown, "nothing was pressed or settled: {:?}", job.ledger);
    // Yes: the old job goes on at part two under its old id, and part one is not done again.
    let mut cards = 0;
    let seen = run(&request("yes", server.port), |line| {
        if ask_again_card(line) {
            let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a card");
            assert!(hear(&json!({ "type": "consent", "about": inquiry.id(), "is_given": true })));
            cards += 1;
        }
        if line["type"] == "job" && !line["job"]["need"].is_null() {
            cards += 1;
        }
    });
    assert_eq!(cards, 1, "asked once, not once more at part two: {seen:?}");
    let last = only_last(&seen);
    assert_eq!(last["type"], "done", "{last}");
    let text = last["text"].as_str().unwrap_or_default();
    assert!(text.contains(FIRST) && text.contains(SECOND), "{last}");
    assert_eq!(server.count(), 2, "one mind for other words and one fresh mind for part two only: {:?}", server.asked);
    let asked = server.asked.lock().expect("the list").clone();
    assert!(asked.iter().any(|body| body.contains("YOUR PART: ikinci notu bul") && !body.contains("YOUR PART: ilk notu bul")), "part one was not asked again: {asked:?}");
    let book = Jobs::load_from(&folder, &seal).expect("the lasting book");
    assert_eq!(book.all().len(), 1, "it stays one job: {:?}", book.all());
    let job = jobs::find(&book, "old").expect("under its old id");
    assert!(job.end.is_some() && job.parts.iter().all(|part| part.state == PartState::Proven), "{job:?}");
    assert!(jobs::find(&book, "yes").is_none(), "no second job under the new id");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_gate_question_answered_then_the_job_finishes_with_one_last_line() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![
        says(&PLAN.join("\n")),
        says("need login \"Giriş yap\""),
        says(&format!("done \"{FIRST}\"")),
        says(&format!("done \"{SECOND}\"")),
    ]);
    assert!(open(&folder) && keep_key());
    let mut cards = 0;
    let seen = run(&request("gate", server.port), |line| {
        if line["type"] == "job" && line["job"].get("need").is_some_and(|need| !need.is_null()) {
            let inquiry: Inquiry = serde_json::from_value(line["job"]["need"].clone()).expect("a question");
            assert!(hear(&json!({ "type": "consent", "about": inquiry.id(), "is_given": true })));
            cards += 1;
        }
    });
    assert_eq!(cards, 1, "the owner was asked once: {seen:?}");
    let last = only_last(&seen);
    assert_eq!(last["type"], "done", "{last}");
    let text = last["text"].as_str().unwrap_or_default();
    assert!(text.contains(FIRST) && text.contains(SECOND), "{last}");
    assert_eq!(server.count(), 4, "{:?}", server.asked);
    let _ = std::fs::remove_dir_all(&folder);
}
