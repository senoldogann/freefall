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
use freefall::core::schedule::When;
use freefall::here::plans::Diary;
use freefall::core::job::{self, Job, State as PartState};
use freefall::core::ledger::{Entry, State, Step};
use freefall::core::screen::Screen;
use freefall::jobs;
use freefall::seal::Seal;
use freefall::store::{Jobs, Keep};
use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_key, freefall_here_learned, freefall_here_open, freefall_here_waiting};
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

/// His answer to the card of the job with this id.
fn answer(id: &str, port: u16, card: &Inquiry, is_given: bool) -> String {
    let mut request: Value = serde_json::from_str(&request(id, port)).expect("json");
    request["answer"] = json!({ "about": card.id(), "is_given": is_given });
    request.to_string()
}

/// The card with which a job rests.
fn card(seen: &[Value]) -> Inquiry {
    assert_eq!(only_last(seen)["type"], "rests", "{seen:?}");
    let need = seen.iter().rev().map(|line| &line["job"]["need"]).find(|need| !need.is_null()).expect("a card");
    serde_json::from_value(need.clone()).expect("a question")
}

/// The same with the made-up model of a test, for which there is no key.
fn rehearsed_for(id: &str, words: &str, port: u16) -> String {
    let mut request: Value = serde_json::from_str(&request_for(id, words, port)).expect("json");
    request["thinker"] = Value::Null;
    request["rehearsed_model"] = json!(format!("http://127.0.0.1:{port}"));
    request.to_string()
}

fn request_for(id: &str, words: &str, port: u16) -> String {
    json!({
        "language": "tr", "id": id, "words": words, "is_called": true, "by_phrase": false, "mode": "smart",
        "local_time": freefall::clock::now(), "thinker": thinker(port),
        "apps": [{ "bundle_id": "com.apple.mobilesafari", "name": "Safari", "schemes": [] }]
    })
    .to_string()
}

extern "C" fn tell(line: *const c_char, context: *mut c_void) {
    // SAFETY: the sender lives as long as the test, and lines come one after the other.
    let (told, line) = unsafe { (&*context.cast::<Sender<String>>(), std::ffi::CStr::from_ptr(line)) };
    drop(told.send(line.to_string_lossy().into_owned()));
}

fn id_of(request: &str) -> String {
    serde_json::from_str::<Value>(request).expect("json")["id"].as_str().expect("an id").to_owned()
}

/// Says something to the request with this id.
fn hear(id: &str, line: &Value) -> bool {
    let (id, line) = (CString::new(id).expect("no zero"), CString::new(line.to_string()).expect("no zero"));
    // SAFETY: both live until this returns.
    unsafe { freefall_here_hear(id.as_ptr(), line.as_ptr()) }
}

/// The job that waits for him, or nothing.
fn waiting() -> Value {
    let (told, lines) = channel::<String>();
    let now = CString::new(freefall::clock::now().to_string()).expect("no zero");
    // SAFETY: both live until this returns, and it tells before that.
    let is_told = unsafe { freefall_here_waiting(now.as_ptr(), c"tr".as_ptr(), tell, std::ptr::from_ref(&told).cast_mut().cast()) };
    assert_eq!(is_told, lines.try_recv().map(|line| told.send(line)).is_ok());
    if is_told { serde_json::from_str(&lines.recv().expect("a line")).expect("json") } else { Value::Null }
}

fn is_last(line: &Value) -> bool {
    matches!(line["type"].as_str(), Some("done" | "answer" | "failed" | "rests"))
}

/// Drives one request through the C calls. Every bridge call is answered as a
/// phone with an empty page would, and `on_line` may answer a job's question.
fn run(request: &str, mut on_line: impl FnMut(&Value)) -> Vec<Value> {
    let (told, lines) = channel::<String>();
    let (id, request, told) = (id_of(request), CString::new(request).expect("no zero"), Box::leak(Box::new(told)));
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
            let _ = hear(&id, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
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
    let now = freefall::clock::now();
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
        assert!(hear("stopped", &json!({ "type": "stop", "id": "stopped" })));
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
    let server = Server::new(vec![says(&format!("done \"{SECOND}\""))]);
    assert!(open(&folder) && keep_key());
    let seal = Seal::new(&SEAL);
    // the same words show what may have been done, and as long as he says nothing it stays as it was
    for id in ["first", "again"] {
        let card = card(&run(&request(id, server.port), |line| assert_ne!(line["type"], "ask", "{line}")));
        assert_eq!((card.question.as_str(), card.yes.as_str()), ("Bir daha yapayım mı?", "Bir daha yap"));
        assert_eq!(server.count(), 0, "nothing of part two was asked of a mind: {:?}", server.asked);
        let book = Jobs::load_from(&folder, &seal).expect("the book is still there");
        assert_eq!(book.all().len(), 1, "one job: {:?}", book.all());
        let job = jobs::find(&book, "old").expect("the old job");
        assert!(job.end.is_none() && job.parts[0].state == PartState::Proven && job.parts[1].state != PartState::Proven, "{job:?}");
    }
    // Other words are done as if nothing stood there.
    let other = Server::new(vec![says("done \"Baktım.\"")]);
    let seen = run(&request_for("other", "Safari'de başka bir şey yap", other.port), |line| assert_ne!(line["type"], "job", "{line}"));
    assert_eq!((only_last(&seen)["type"].as_str(), other.count()), (Some("done"), 1), "{seen:?}");
    // Yes: the old job goes on at part two under its old id, and part one is not done again.
    let card = card(&run(&request("later", server.port), |_| {}));
    let seen = run(&answer("old", server.port, &card, true), |line| assert!(line["type"] != "job" || line["job"]["need"].is_null(), "asked once: {line}"));
    let last = only_last(&seen);
    assert_eq!(last["type"], "done", "{last}");
    let text = last["text"].as_str().unwrap_or_default();
    assert!(text.contains(FIRST) && text.contains(SECOND), "{last}");
    assert_eq!(server.count(), 1, "one fresh mind for part two only: {:?}", server.asked);
    let asked = server.asked.lock().expect("the list").clone();
    assert!(asked[0].contains("YOUR PART: ikinci notu bul") && !asked[0].contains("YOUR PART: ilk notu bul"), "part one was not asked again: {asked:?}");
    let book = Jobs::load_from(&folder, &seal).expect("the lasting book");
    let job = jobs::find(&book, "old").expect("under its old id");
    assert!(job.end.is_some() && job.parts.iter().all(|part| part.state == PartState::Proven), "{job:?}");
    assert!(jobs::find(&book, "later").is_none(), "no second job under the new id");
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
    let card = card(&run(&request("gate", server.port), |_| {}));
    // iOS has ended the app meanwhile, and it asks what waits
    assert!(open(&folder));
    assert_eq!(waiting()["job"]["need"], serde_json::to_value(&card).expect("written"));
    let seen = run(&answer("gate", server.port, &card, true), |line| assert!(line["type"] != "job" || line["job"]["need"].is_null(), "asked once: {line}"));
    let last = only_last(&seen);
    assert_eq!(last["type"], "done", "{last}");
    let text = last["text"].as_str().unwrap_or_default();
    assert!(text.contains(FIRST) && text.contains(SECOND), "{last}");
    assert_eq!(server.count(), 4, "{:?}", server.asked);
    assert_eq!(waiting(), Value::Null, "nothing waits any more");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_made_up_model_does_every_part_too() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![says(&PLAN.join("\n")), says(&format!("done \"{FIRST}\"")), says(&format!("done \"{SECOND}\""))]);
    assert!(open(&folder));
    let seen = run(&rehearsed_for("made-up", WORDS, server.port), |_| {});
    assert_eq!((only_last(&seen)["type"].as_str(), server.count()), (Some("done"), 3), "{seen:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn whoever_did_the_last_request_hears_the_next_one() {
    const FIRST_WORDS: &str = "Safari'deki sayfada kim yazmış";
    const NEXT_WORDS: &str = "ona ne cevap vermişler";
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![says("answer \"Bir öğretmen.\""), says("answer \"Teşekkür etmişler.\""), says("answer \"Bilmiyorum.\"")]);
    assert!(open(&folder) && keep_key());
    for (id, words) in [("first", FIRST_WORDS), ("next", NEXT_WORDS)] {
        let seen = run(&request_for(id, words, server.port), |_| {});
        assert_eq!(only_last(&seen)["type"], "answer", "{seen:?}");
    }
    // whatever was talked about is gone with everything else that he wants forgotten
    let (told, lines) = channel::<String>();
    let line = CString::new(r#"{"type":"let_go"}"#).expect("no zero");
    // SAFETY: both live until this returns, and it tells before that.
    assert!(unsafe { freefall_here_learned(line.as_ptr(), tell, std::ptr::from_ref(&told).cast_mut().cast()) } && lines.recv().is_ok());
    let seen = run(&request_for("after", NEXT_WORDS, server.port), |_| {});
    assert_eq!(only_last(&seen)["type"], "answer", "{seen:?}");
    let asked = server.asked.lock().expect("the list").clone();
    assert!(asked[1].contains(FIRST_WORDS) && asked[1].contains("Bir öğretmen.") && asked[1].contains(NEXT_WORDS), "{}", asked[1]);
    assert!(!asked[2].contains(FIRST_WORDS) && !asked[2].contains("Bir öğretmen."), "{}", asked[2]);
    let _ = std::fs::remove_dir_all(&folder);
}

// Plans

const TASK: &str = "Hava durumunu söyle";
const PLANNED: &str = "Her sabah sekizde hava durumunu söyle";

/// He starts a plan that came due five minutes ago, and what he hears of it.
fn started(folder: &Path, id: &str, port: u16) -> Vec<Value> {
    let now = freefall::clock::now();
    let mut diary = Diary::load_from(folder, &Seal::new(&SEAL)).expect("the plans");
    diary.plans.add(When::Once { at: now - jiff::Span::new().minutes(5) }, TASK, PLANNED, now - jiff::Span::new().hours(1)).expect("written");
    let due = serde_json::to_value(diary.page(now, &Default::default())).expect("written")["due"][0].clone();
    let mut request: Value = serde_json::from_str(&request_for(id, "", port)).expect("json");
    request["plan"] = json!({ "plan": due["plan"], "at": due["at"] });
    request["before"] = json!([{ "words": "Ayşe kim", "answer": "Kuzenin." }]);
    run(&request.to_string(), |_| {})
}

fn planned(folder: &Path) -> Vec<String> {
    Diary::load_from(folder, &Seal::new(&SEAL)).expect("the plans").plans.all().iter().map(|plan| plan.task.clone()).collect()
}

#[test]
fn a_plan_that_he_starts_is_no_part_of_a_talk() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![says("answer \"Kuzenin.\""), says("answer \"On iki derece.\""), says("answer \"Perşembe.\"")]);
    assert!(open(&folder) && keep_key());
    assert_eq!(only_last(&run(&request_for("first", "Ayşe kim", server.port), |_| {}))["type"], "answer");
    assert_eq!(only_last(&started(&folder, "plan", server.port))["text"], "On iki derece.");
    assert_eq!(only_last(&run(&request_for("next", "Bugün günlerden ne", server.port), |_| {}))["type"], "answer");
    let asked = server.asked.lock().expect("the list").clone();
    assert!(asked[1].contains(TASK) && !asked[1].contains("Kuzenin"), "the plan knows nothing of the talk before it: {}", asked[1]);
    assert!(!asked[2].contains("On iki derece") && !asked[2].contains(TASK) && !asked[2].contains("Kuzenin"), "and nobody talks about the plan after it: {}", asked[2]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_plan_that_waits_for_a_sign_in_is_shown_again_and_goes_on() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![says("need login \"Giriş yap\""), says("done \"On iki derece.\"")]);
    assert!(open(&folder) && keep_key());
    let card = card(&started(&folder, "plan", server.port));
    // iOS has ended the app meanwhile
    assert!(open(&folder));
    assert_eq!(waiting()["job"]["need"], serde_json::to_value(&card).expect("written"));
    assert_eq!(only_last(&run(&answer("plan", server.port, &card, true), |_| {}))["text"], "On iki derece.");
    let asked = server.asked.lock().expect("the list").clone();
    assert!(asked[1].contains(&format!("YOUR PART: {TASK}")), "{}", asked[1]);
    assert_eq!((waiting(), planned(&folder)), (Value::Null, Vec::new()));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_part_that_plans_something_is_asked_about_again_after_the_app_was_ended() {
    let _serial = one_at_a_time();
    let folder = folder();
    let plans = || says(&format!("schedule \"daily 08:00\" \"{TASK}\"\ndone \"Planladım.\""));
    let server = Server::new(vec![says(&PLAN.join("\n")), says(&format!("done \"{FIRST}\"")), plans(), plans()]);
    assert!(open(&folder) && keep_key());
    let card = card(&run(&request("job", server.port), |_| {}));
    assert_eq!((card.question.as_str(), planned(&folder)), ("Planlayayım mı?", Vec::new()));
    assert!(open(&folder));
    assert_eq!(waiting()["job"]["need"], serde_json::to_value(&card).expect("written"));
    let last = only_last(&run(&answer("job", server.port, &card, true), |line| assert!(line["type"] != "job" || line["job"]["need"].is_null(), "asked once: {line}"))).clone();
    assert_eq!((last["type"].as_str(), planned(&folder)), (Some("done"), vec![TASK.to_owned()]), "{last}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A plain request does not rest with that question. If iOS ends the app then, nothing is planned, nothing waits, and the same words ask once more.
#[test]
fn a_plan_that_nobody_said_yes_to_is_not_there_after_the_app_was_ended() {
    let _serial = one_at_a_time();
    let (folder, left) = (folder(), folder());
    let plans = || says(&format!("schedule \"daily 08:00\" \"{TASK}\"\ndone \"Planladım.\""));
    // after a no he hears one word more
    let server = Server::new(vec![plans(), says("fail \"Peki.\""), plans()]);
    assert!(open(&folder) && keep_key());
    let mut questions = Vec::new();
    let mut decide = |id: &str, line: &Value, is_yes: bool| {
        if line["type"] != "ask" {
            return;
        }
        let inquiry: Inquiry = serde_json::from_value(line.clone()).expect("a question");
        questions.push(inquiry.question.clone());
        assert!(hear(id, &json!({ "type": "consent", "about": inquiry.id(), "is_given": is_yes })));
    };
    run(&request_for("a1", PLANNED, server.port), |line| {
        // what is on the disk while the question is open is all that a new app has
        if line["type"] == "ask" {
            for file in std::fs::read_dir(&folder).expect("the folder") {
                let file = file.expect("a file");
                std::fs::copy(file.path(), left.join(file.file_name())).expect("copied");
            }
        }
        decide("a1", line, false);
    });
    assert!(open(&left));
    assert_eq!((waiting(), planned(&left)), (Value::Null, Vec::new()));
    assert_eq!(only_last(&run(&request_for("a2", PLANNED, server.port), |line| decide("a2", line, true)))["type"], "done");
    assert_eq!((planned(&left), questions), (vec![TASK.to_owned()], vec!["Planlayayım mı?".to_owned(); 2]));
    for folder in [folder, left] {
        let _ = std::fs::remove_dir_all(&folder);
    }
}
