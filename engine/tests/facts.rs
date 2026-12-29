//! What is remembered about the owner, over the real C calls: told once it is used in a later request after a restart,
//! forgotten from the disk and from the prompt, a fact counted on the Mac stays, "bunu unutma" keeps a fact and "bunu
//! unut" takes it away, and a habit learned from a forgotten fact goes with it. Every provider is a made-up server on
//! this device, every key is invented, and every fact is made up.

use std::collections::VecDeque;
use std::ffi::{CString, c_char, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use freefall::core::fact::{self, Memory, New, Source};
use freefall::core::habit::Habit;
use freefall::core::screen::Screen;
use freefall::seal::Seal;
use freefall::store::{Facts, Habits};
use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_key, freefall_here_open};
use serde_json::{Value, json};

const KEY: &str = "invented-key-for-facts";
const SEAL: [u8; 32] = [11; 32];
const FACT: &str = "Kahveyi sütsüz içiyorsun.";
const QUOTE: &str = "kahveyi sütsüz içiyorum";
const TELLING: &str = "Bunu unutma, kahveyi sütsüz içiyorum.";
const ASKING: &str = "Kahveyi sütsüz mü içiyorum?";
const MEMORY_SAYS: &str = r#"{"new":[{"quote":"kahveyi sütsüz içiyorum","text":"Kahveyi sütsüz içiyorsun.","slot":null,"name":null,"until":null}],"over":[]}"#;

/// There is one agent and one book in a program.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn today() -> jiff::civil::Date {
    freefall::clock::now().date()
}

#[derive(Clone)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn new() -> Self {
        Self(Arc::new((Mutex::new(false), Condvar::new())))
    }

    fn wait(&self) {
        let (is_open, wake) = &*self.0;
        let mut open = is_open.lock().unwrap_or_else(PoisonError::into_inner);
        while !*open {
            open = wake.wait(open).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn release(&self) {
        let (is_open, wake) = &*self.0;
        *is_open.lock().unwrap_or_else(PoisonError::into_inner) = true;
        wake.notify_all();
    }
}

enum Play {
    Says(String),
    Waits(Gate, String),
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
                let Some(body) = read(&mut stream) else { continue };
                heard.lock().expect("the list").push(body["messages"].to_string());
                let play = plays.lock().expect("the plays").pop_front();
                match play {
                    Some(Play::Says(text)) => drop(stream.write_all(text.as_bytes())),
                    Some(Play::Waits(gate, text)) => {
                        gate.wait();
                        drop(stream.write_all(text.as_bytes()));
                    }
                    None => {
                        let body = json!({ "error": { "message": "no more plays", "type": "invalid_request_error" } }).to_string();
                        drop(stream.write_all(format!("HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()));
                    }
                }
            }
        });
        Self { port, asked }
    }

    fn count(&self) -> usize {
        self.asked.lock().expect("the list").len()
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("the list").clone()
    }
}

fn read(stream: &mut std::net::TcpStream) -> Option<Value> {
    let (mut request, mut part) = (Vec::new(), [0; 4096]);
    loop {
        let count = stream.read(&mut part).ok().filter(|count| *count > 0)?;
        request.extend_from_slice(&part[..count]);
        let Some(end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&request[..end]).into_owned();
        let length = head.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
        if request.len() >= end + 4 + length {
            return Some(serde_json::from_slice(&request[end + 4..]).expect("json"));
        }
    }
}

const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

fn says(text: &str) -> String {
    let chunk = json!({ "choices": [{ "delta": { "content": text } }], "usage": null });
    let last = json!({ "choices": [], "usage": { "prompt_tokens": 10, "completion_tokens": 10 } });
    format!("{HEAD}data: {chunk}\n\ndata: {last}\n\ndata: [DONE]\n\n")
}

fn memory_play() -> Play {
    Play::Says(says(MEMORY_SAYS))
}

fn answer_play() -> Play {
    Play::Says(says("answer \"Tamam.\""))
}

fn folder() -> PathBuf {
    static FOLDERS: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let folder = std::env::temp_dir().join(format!("freefall-facts-{}-{time}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::SeqCst)));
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

fn local_time() -> jiff::civil::DateTime {
    jiff::Timestamp::now().to_zoned(jiff::tz::TimeZone::UTC).datetime()
}

fn request(id: &str, words: &str, port: u16) -> String {
    json!({
        "id": id, "words": words, "is_called": true, "by_phrase": false, "mode": "smart",
        "local_time": local_time(), "thinker": thinker(port),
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

/// Drives one request through the C calls. Every bridge call is answered as a phone with an empty page would.
fn run_at(request: &str, _port: u16) -> Vec<Value> {
    let (told, lines) = channel::<String>();
    let (request, told) = (CString::new(request).expect("no zero"), Box::leak(Box::new(told)));
    // SAFETY: the sender is never freed.
    assert!(unsafe { freefall_here_begin(request.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) }, "the request begins");
    let mut seen = Vec::new();
    loop {
        let text = lines.recv_timeout(Duration::from_secs(30)).expect("a line");
        let line: Value = serde_json::from_str(&text).expect("json");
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

fn run(request: &str, port: u16) -> Vec<Value> {
    run_at(request, port)
}

fn only_last(seen: &[Value]) -> &Value {
    let last: Vec<&Value> = seen.iter().filter(|line| is_last(line)).collect();
    assert_eq!(last.len(), 1, "exactly one last line: {seen:?}");
    last[0]
}

fn load_memory(folder: &Path) -> Memory {
    Facts::load_from(folder, &Seal::new(&SEAL)).expect("the facts file").now().clone()
}

fn seed_fact(folder: &Path, text: &str, slot: Option<&str>, source: Source) {
    let new = New {
        text: text.into(),
        slot: slot.map(str::to_owned),
        name: None,
        quote: QUOTE.into(),
        source,
        until: None,
        is_on_purpose: true,
    };
    let memory = fact::learned(&Memory::default(), &new, today());
    let seal = Seal::new(&SEAL);
    let mut facts = Facts::load_from(folder, &seal).expect("a new facts file");
    facts.change(memory).expect("the facts are written");
}

fn seed_habits(folder: &Path, habits_list: Vec<Habit>) {
    let seal = Seal::new(&SEAL);
    let mut habits = Habits::load_from(folder, &seal).expect("a new habits file");
    habits.take_over(habits_list).expect("the habits are written");
}

fn wait_until(deadline: Instant, what: &str, mut condition: impl FnMut() -> bool) {
    while !condition() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_fact_told_once_is_in_the_prompt_of_a_later_request_after_a_restart() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![memory_play(), answer_play(), answer_play()]);
    assert!(open(&folder) && keep_key());
    let first = run(&request("tell", TELLING, server.port), server.port);
    assert_eq!(only_last(&first)["type"], "answer");
    assert!(load_memory(&folder).facts.iter().any(|fact| fact.text == FACT), "{:?}", load_memory(&folder));
    // the app was ended and opened again: the same folder and key open the book on the disk
    assert!(open(&folder), "the book opens again");
    let second = run(&request("ask", ASKING, server.port), server.port);
    assert_eq!(only_last(&second)["type"], "answer");
    let asked = server.asked();
    assert_eq!(asked.len(), 3, "the request, its memory and the later request: {asked:?}");
    assert!(asked[2].contains(FACT), "the later request is told what he said before: {}", asked[2]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_forgotten_fact_is_gone_from_the_disk_and_from_the_next_prompt() {
    let _serial = one_at_a_time();
    let folder = folder();
    seed_fact(&folder, FACT, None, Source::Said);
    let gate = Gate::new();
    let server = Server::new(vec![Play::Waits(gate.clone(), says("answer \"Tamam.\"")), answer_play()]);
    assert!(open(&folder) && keep_key());
    let first = request("forget", "Bugün hava nasıl?", server.port);
    let worker = std::thread::spawn(move || run_at(&first, server.port));
    wait_until(Instant::now() + Duration::from_secs(10), "the request reached the model", || server.count() == 1);
    assert!(hear(&json!({ "type": "memory", "correction": { "do": "forget", "id": "fact:1" } })), "the correction is heard");
    gate.release();
    let seen = worker.join().expect("the request ends");
    let memory_line = seen.iter().find(|line| line["type"] == "memory" && line.get("forgotten").is_some()).expect("the app is told what is remembered: {seen:?}");
    let words = memory_line["forgotten"]["words"].as_array().cloned().unwrap_or_default();
    assert!(words.iter().any(|word| word == FACT), "the app is told what was forgotten: {memory_line}");
    assert!(load_memory(&folder).facts.is_empty(), "{:?}", load_memory(&folder));
    let next = run(&request("ask", ASKING, server.port), server.port);
    assert_eq!(only_last(&next)["type"], "answer");
    let asked = server.asked();
    assert_eq!(asked.len(), 2, "the request and the next one: {asked:?}");
    assert!(!asked[1].contains(FACT), "the next prompt does not know it any more: {}", asked[1]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_fact_counted_on_the_mac_stays_after_a_request_in_the_app() {
    let _serial = one_at_a_time();
    let folder = folder();
    let counted = "Sabahları Örnek uygulamasını açıyorsun.";
    seed_fact(&folder, counted, Some("routine example.app"), Source::Counted);
    let server = Server::new(vec![memory_play(), answer_play()]);
    assert!(open(&folder) && keep_key());
    let seen = run(&request("tell", TELLING, server.port), server.port);
    assert_eq!(only_last(&seen)["type"], "answer");
    let memory_line = seen.iter().find(|line| line["type"] == "memory").expect("the app is shown what is remembered: {seen:?}");
    assert!(memory_line["rows"].as_array().is_some_and(|rows| rows.iter().any(|row| row["text"] == counted)), "{memory_line}");
    let memory = load_memory(&folder);
    assert!(memory.facts.iter().any(|fact| fact.text == counted && fact.source == Source::Counted), "{memory:?}");
    assert!(memory.facts.iter().any(|fact| fact.text == FACT), "{memory:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn bunu_unutma_keeps_a_fact_and_bunu_unut_removes_it() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![memory_play(), answer_play()]);
    assert!(open(&folder) && keep_key());
    let kept = run(&request("keep", TELLING, server.port), server.port);
    assert_eq!(only_last(&kept)["type"], "answer");
    assert!(load_memory(&folder).facts.iter().any(|fact| fact.text == FACT), "{:?}", load_memory(&folder));
    let forgotten = run(&request("forget", "Bunu unut", server.port), server.port);
    assert_eq!(only_last(&forgotten)["type"], "done", "{forgotten:?}");
    assert!(load_memory(&folder).facts.is_empty(), "{:?}", load_memory(&folder));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn forgetting_a_fact_takes_the_habits_learned_from_it_along() {
    let _serial = one_at_a_time();
    let folder = folder();
    seed_fact(&folder, "Kahveyi sütlü içiyorsun.", Some("coffee"), Source::Said);
    seed_habits(&folder, vec![
        Habit::new("bana kahve söyle", vec!["open \"Foodora\"".to_owned(), "tap \"Sütlü\"".to_owned()], local_time()),
        Habit::new("Foodora'yı göster", vec!["open \"Foodora\"".to_owned()], local_time()),
    ]);
    assert!(open(&folder) && keep_key());
    let server = Server::new(Vec::new());
    let seen = run(&request("forget", "Kahveyi unut", server.port), server.port);
    assert_eq!(only_last(&seen)["type"], "done", "{seen:?}");
    assert!(load_memory(&folder).facts.is_empty(), "{:?}", load_memory(&folder));
    let habits = Habits::load_from(&folder, &Seal::new(&SEAL)).expect("the habits file");
    assert_eq!(habits.all().iter().map(|habit| habit.pattern.as_str()).collect::<Vec<_>>(), ["Foodora'yı göster"], "{:?}", habits.all());
    assert_eq!(server.count(), 0, "a memory command needs no model: {:?}", server.asked());
    let _ = std::fs::remove_dir_all(&folder);
}
