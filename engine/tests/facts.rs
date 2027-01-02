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
use freefall_engine::{freefall_here_begin, freefall_here_correct, freefall_here_hear, freefall_here_key, freefall_here_open};
use serde_json::{Value, json};

const KEY: &str = "invented-key-for-facts";
const SEAL: [u8; 32] = [11; 32];
const FACT: &str = "Kahveyi sütsüz içiyorsun.";
const QUOTE: &str = "kahveyi sütsüz içiyorum";
const TELLING: &str = "Bunu unutma, kahveyi sütsüz içiyorum.";
const ASKING: &str = "Kahveyi sütsüz mü içiyorum?";
const MEMORY_SAYS: &str = r#"{"new":[{"quote":"kahveyi sütsüz içiyorum","text":"Kahveyi sütsüz içiyorsun.","slot":null,"name":null,"until":null}],"over":[]}"#;
const KEEPER_MARK: &str = "You keep the memory of an assistant";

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
    freefall::clock::now()
}

fn request(id: &str, words: &str, port: u16) -> String {
    request_called(id, words, port, true)
}

fn request_called(id: &str, words: &str, port: u16, is_called: bool) -> String {
    json!({
        "language": "tr", "id": id, "words": words, "is_called": is_called, "by_phrase": false, "mode": "smart",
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

fn id_of(request: &str) -> String {
    serde_json::from_str::<Value>(request).expect("json")["id"].as_str().expect("an id").to_owned()
}

/// Says something to the request with this id.
fn hear(id: &str, line: &Value) -> bool {
    let (id, line) = (CString::new(id).expect("no zero"), CString::new(line.to_string()).expect("no zero"));
    // SAFETY: both live until this returns.
    unsafe { freefall_here_hear(id.as_ptr(), line.as_ptr()) }
}

/// What he asks on the page.
fn correct(correction: &Value) -> Option<Value> {
    let (told, lines) = channel::<String>();
    let (correction, told) = (CString::new(correction.to_string()).expect("no zero"), Box::leak(Box::new(told)));
    // SAFETY: the sender is never freed, and the line lives until this returns.
    if !(unsafe { freefall_here_correct(correction.as_ptr(), c"tr".as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) }) {
        return None;
    }
    let text = lines.recv_timeout(Duration::from_secs(10)).expect("a line");
    assert!(lines.recv_timeout(Duration::from_millis(100)).is_err(), "exactly one line");
    Some(serde_json::from_str(&text).expect("json"))
}

fn is_last(line: &Value) -> bool {
    matches!(line["type"].as_str(), Some("done" | "answer" | "failed"))
}

/// Drives one request through the C calls. Every bridge call is answered as a phone with an empty page would.
fn run_at(request: &str, _port: u16) -> Vec<Value> {
    let (told, lines) = channel::<String>();
    let (id, request, told) = (id_of(request), CString::new(request).expect("no zero"), Box::leak(Box::new(told)));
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
        asked: Vec::new(),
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
    let server = Server::new(vec![answer_play(), memory_play(), answer_play()]);
    assert!(open(&folder) && keep_key());
    let first = run(&request("tell", TELLING, server.port), server.port);
    assert_eq!(only_last(&first)["type"], "answer");
    wait_until(Instant::now() + Duration::from_secs(10), "the fact is learned after the last line", || load_memory(&folder).facts.iter().any(|fact| fact.text == FACT));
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
    let server = Server::new(vec![answer_play()]);
    assert!(open(&folder) && keep_key());
    let memory_line = correct(&json!({ "do": "forget", "id": "fact:1" })).expect("the page correction is done while no request runs");
    let words = memory_line["forgotten"]["words"].as_array().cloned().unwrap_or_default();
    assert!(words.iter().any(|word| word == FACT), "the app is told what was forgotten: {memory_line}");
    assert_eq!(server.count(), 0, "no model was asked for the correction: {:?}", server.asked());
    assert!(load_memory(&folder).facts.is_empty(), "{:?}", load_memory(&folder));
    let next = run(&request("ask", ASKING, server.port), server.port);
    assert_eq!(only_last(&next)["type"], "answer");
    let asked = server.asked();
    assert_eq!(asked.len(), 1, "the next request only: {asked:?}");
    assert!(!asked[0].contains(FACT), "the next prompt does not know it any more: {}", asked[0]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_fact_counted_on_the_mac_stays_after_a_request_in_the_app() {
    let _serial = one_at_a_time();
    let folder = folder();
    let counted = "Sabahları Örnek uygulamasını açıyorsun.";
    seed_fact(&folder, counted, Some("routine example.app"), Source::Counted);
    let server = Server::new(vec![answer_play(), memory_play()]);
    assert!(open(&folder) && keep_key());
    let seen = run(&request("tell", TELLING, server.port), server.port);
    assert_eq!(only_last(&seen)["type"], "answer");
    wait_until(Instant::now() + Duration::from_secs(10), "the fact is learned after the last line", || load_memory(&folder).facts.iter().any(|fact| fact.text == FACT));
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
    let server = Server::new(vec![answer_play(), memory_play()]);
    assert!(open(&folder) && keep_key());
    let kept = run(&request("keep", TELLING, server.port), server.port);
    assert_eq!(only_last(&kept)["type"], "answer");
    wait_until(Instant::now() + Duration::from_secs(10), "the fact is learned after the last line", || load_memory(&folder).facts.iter().any(|fact| fact.text == FACT));
    let forgotten = run(&request("forget", "Bunu unut", server.port), server.port);
    assert_eq!(only_last(&forgotten)["type"], "done", "{forgotten:?}");
    assert!(load_memory(&folder).facts.is_empty(), "{:?}", load_memory(&folder));
    assert_eq!(server.count(), 2, "only the first request and its memory asked the model: {:?}", server.asked());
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

#[test]
fn facts_are_learned_after_the_last_line_and_only_from_a_called_request() {
    let _serial = one_at_a_time();
    let first_folder = folder();
    let gate = Gate::new();
    let server = Server::new(vec![Play::Waits(gate.clone(), says("done \"Tamam.\"")), memory_play()]);
    assert!(open(&first_folder) && keep_key());
    let first = request("tell", TELLING, server.port);
    let worker = std::thread::spawn(move || run_at(&first, server.port));
    wait_until(Instant::now() + Duration::from_secs(10), "the request reached the model", || server.count() == 1);
    let asked = server.asked();
    assert!(!asked[0].contains(KEEPER_MARK), "the request is asked first, not the memory: {}", asked[0]);
    assert!(!asked[0].contains("nothing_is_kept"), "where facts are kept the prompt does not say nothing can be remembered: {}", asked[0]);
    assert_eq!(server.count(), 1, "the memory waits for the last line: {asked:?}");
    gate.release();
    let seen = worker.join().expect("the request ends");
    assert_eq!(only_last(&seen)["type"], "done");
    wait_until(Instant::now() + Duration::from_secs(10), "the fact is learned after the last line", || load_memory(&first_folder).facts.iter().any(|fact| fact.text == FACT));
    let asked = server.asked();
    assert_eq!(asked.len(), 2, "the request and then the memory: {asked:?}");
    assert!(asked[1].contains(KEEPER_MARK), "the memory is asked after the last line: {}", asked[1]);
    assert!(asked[1].contains("Result: Tamam."), "the memory gets what came of the request: {}", asked[1]);
    let _ = std::fs::remove_dir_all(&first_folder);

    // overheard talk is not learned
    let other = folder();
    let server = Server::new(vec![answer_play()]);
    assert!(open(&other) && keep_key());
    let seen = run(&request_called("overheard", TELLING, server.port, false), server.port);
    assert_eq!(only_last(&seen)["type"], "answer");
    wait_until(Instant::now() + Duration::from_secs(10), "the overheard request ends", || server.count() == 1);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(server.count(), 1, "an uncalled request asks no memory: {:?}", server.asked());
    assert!(load_memory(&other).facts.is_empty(), "overheard talk is not remembered: {:?}", load_memory(&other));
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn a_page_correction_is_done_without_a_request_running() {
    let _serial = one_at_a_time();
    let folder = folder();
    seed_fact(&folder, FACT, None, Source::Said);
    let server = Server::new(Vec::new());
    assert!(open(&folder) && keep_key());
    let old = json!({ "type": "memory", "correction": { "do": "forget", "id": "fact:1" } });
    assert!(!hear("keep", &old), "nothing hears the mid-request line while no request runs");
    let memory_line = correct(&old["correction"]).expect("the page correction is done without a request");
    assert_eq!(memory_line["type"], "memory");
    let words = memory_line["forgotten"]["words"].as_array().cloned().unwrap_or_default();
    assert!(words.iter().any(|word| word == FACT), "the app is told what was forgotten: {memory_line}");
    assert!(load_memory(&folder).facts.is_empty(), "{:?}", load_memory(&folder));
    assert_eq!(server.count(), 0, "the correction needs no model: {:?}", server.asked());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn forgetting_clears_what_was_fresh() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![answer_play(), memory_play()]);
    assert!(open(&folder) && keep_key());
    let kept = run(&request("keep", TELLING, server.port), server.port);
    assert_eq!(only_last(&kept)["type"], "answer");
    wait_until(Instant::now() + Duration::from_secs(10), "the fact is fresh", || load_memory(&folder).facts.iter().any(|fact| fact.text == FACT));
    let all = run(&request("all", "Her şeyi unut", server.port), server.port);
    assert_eq!(only_last(&all)["type"], "done", "{all:?}");
    // a new fact takes the same id as the one forgotten with everything
    seed_fact(&folder, FACT, None, Source::Said);
    let this = run(&request("this", "Bunu unut", server.port), server.port);
    assert_eq!(only_last(&this)["type"], "done", "{this:?}");
    assert!(load_memory(&folder).facts.iter().any(|fact| fact.text == FACT), "the forgotten fresh id is not taken again: {:?}", load_memory(&folder));
    assert_eq!(server.count(), 2, "a memory command needs no model: {:?}", server.asked());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_fact_is_found_by_its_asked_words_and_forgetting_takes_them_along() {
    let _serial = one_at_a_time();
    let folder = folder();
    let with_asked = r#"{"new":[{"quote":"kahveyi sütsüz içiyorum","text":"Kahveyi sütsüz içiyorsun.","slot":"coffee","name":null,"until":null,"asked":["latte","espresso"]}],"over":[],"words":[]}"#;
    let server = Server::new(vec![answer_play(), Play::Says(says(with_asked)), answer_play(), answer_play()]);
    assert!(open(&folder) && keep_key());
    let first = run(&request("tell", TELLING, server.port), server.port);
    assert_eq!(only_last(&first)["type"], "answer");
    wait_until(Instant::now() + Duration::from_secs(10), "the fact with asked words is learned", || {
        load_memory(&folder).facts.iter().any(|fact| fact.text == FACT && fact.asked == ["latte", "espresso"])
    });
    assert!(open(&folder), "reopened after restart");
    let found = run(&request("latte", "Bir latte söyle", server.port), server.port);
    assert_eq!(only_last(&found)["type"], "answer");
    let asked = server.asked();
    assert!(asked[2].contains(FACT), "found by asked word: {}", asked[2]);
    assert!(!asked[2].contains("espresso"), "asked words are not told to the agent: {}", asked[2]);
    let memory_line = correct(&json!({ "do": "forget", "id": "fact:1" })).expect("forgotten");
    assert!(!memory_line.to_string().contains("espresso"), "asked words are not shown on the page: {memory_line}");
    assert!(load_memory(&folder).facts.is_empty());
    let after = run(&request("latte2", "Bir latte söyle", server.port), server.port);
    assert_eq!(only_last(&after)["type"], "answer");
    let asked = server.asked();
    assert!(!asked[3].contains(FACT), "forgotten fact is no longer found: {}", asked[3]);
    let _ = std::fs::remove_dir_all(&folder);
}
