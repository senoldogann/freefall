//! Habits in the app over the C calls: learned once, used without a mind, a
//! broken one hands over once, and an unreadable file is never written over.
//! Every provider is a made-up server on this device, every key is invented.

use std::collections::VecDeque;
use std::ffi::{CString, c_char, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use freefall::core::habit::Habit;
use freefall::core::screen::Screen;
use freefall::seal::Seal;
use freefall::store::Habits;
use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_key, freefall_here_open};
use serde_json::{Value, json};

const KEY: &str = "invented-key-for-habits";
const SEAL: [u8; 32] = [9; 32];
const PATTERN: &str = "Safari'de * sayfasını aç";
const DENIZ: &str = "Safari'de Deniz sayfasını aç";
const BORA: &str = "Safari'de Bora sayfasını aç";
const TEACHER_SAYS: &str = "when \"Safari'de * sayfasını aç\"\nopen \"Safari\" at \"https://www.apple.com/?q=*1\"\ndone \"*1 sayfası açık.\"";
const TEACHER_MARK: &str = "You turn something it has just done into a habit";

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
                let play = plays.lock().expect("the plays").pop_front();
                match play {
                    Some(Play::Says(text)) => drop(stream.write_all(text.as_bytes())),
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

fn plan(name: &str) -> Play {
    let text = format!("open \"Safari\" at \"https://www.apple.com/?q={name}\"\ndone \"{name} sayfası açık.\"");
    says(&text)
}

fn folder() -> PathBuf {
    static FOLDERS: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let folder = std::env::temp_dir().join(format!("freefall-habits-{}-{time}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::SeqCst)));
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

fn drop_key() -> bool {
    // SAFETY: a zero length uses no pointer.
    unsafe { freefall_here_key(c"openai".as_ptr(), std::ptr::null(), 0) }
}

fn thinker(port: u16) -> Value {
    json!({ "provider": "openai", "model": "rehearsed", "request_cents": 100_000, "day_cents": 100_000, "rehearsed_port": port })
}

fn request(id: &str, words: &str, port: u16) -> String {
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

fn is_last(line: &Value) -> bool {
    matches!(line["type"].as_str(), Some("done" | "answer" | "failed"))
}

/// Drives one request through the C calls. Every bridge call is answered as a
/// phone with an empty page would.
fn run(request: &str) -> Vec<Value> {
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

fn only_last(seen: &[Value]) -> &Value {
    let last: Vec<&Value> = seen.iter().filter(|line| is_last(line)).collect();
    assert_eq!(last.len(), 1, "exactly one last line: {seen:?}");
    last[0]
}

fn lines_of(names: &[&str]) -> Vec<String> {
    vec![format!("open \"Safari\" at \"https://www.apple.com/?q={}\"", names[0]), format!("done \"{} sayfası açık.\"", names[0])]
}

fn seed_habits(folder: &Path, habits_list: Vec<Habit>) {
    let seal = Seal::new(&SEAL);
    let mut habits = Habits::load_from(folder, &seal).expect("a new habits file");
    habits.take_over(habits_list).expect("the habits are written");
}

fn wait_for_habit(folder: &Path, pattern: &str) -> Habit {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(habits) = Habits::load_from(folder, &Seal::new(&SEAL))
            && let Some(habit) = habits.all().iter().find(|habit| habit.pattern == pattern)
        {
            return habit.clone();
        }
        assert!(Instant::now() < deadline, "the habit {pattern:?} was learned");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_same_request_twice_asks_the_made_up_model_only_the_first_time() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![plan("Deniz"), says(TEACHER_SAYS)]);
    assert!(open(&folder) && keep_key());
    let first = run(&request("first", DENIZ, server.port));
    assert_eq!(only_last(&first)["text"], "Deniz sayfası açık.");
    let learned = wait_for_habit(&folder, PATTERN);
    assert_eq!(learned.lines, vec!["open \"Safari\" at \"https://www.apple.com/?q=*1\"".to_owned(), "done \"*1 sayfası açık.\"".to_owned()]);
    assert_eq!(server.count(), 2, "the request and its teacher: {:?}", server.asked());
    let before = server.count();
    let second = run(&request("second", DENIZ, server.port));
    assert_eq!(only_last(&second)["text"], "Deniz sayfası açık.");
    assert!(second.iter().any(|line| line["type"] == "bridge" && line["op"]["op"] == "go_to"), "{second:?}");
    assert_eq!(server.count(), before, "the second time no question is put to the model: {:?}", server.asked());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_same_request_with_another_name_runs_from_the_habit_without_a_key() {
    let _serial = one_at_a_time();
    let folder = folder();
    seed_habits(&folder, vec![Habit::new(PATTERN, vec!["open \"Safari\" at \"https://www.apple.com/?q=*1\"".to_owned(), "done \"*1 sayfası açık.\"".to_owned()], freefall::clock::now())]);
    let server = Server::new(Vec::new());
    assert!(open(&folder) && drop_key());
    for (id, words, name) in [("deniz", DENIZ, "Deniz"), ("bora", BORA, "Bora")] {
        let seen = run(&request(id, words, server.port));
        assert_eq!(only_last(&seen)["text"], format!("{name} sayfası açık."));
        let opened: Vec<&Value> = seen.iter().filter(|line| line["type"] == "bridge" && line["op"]["op"] == "go_to").collect();
        assert_eq!(opened.len(), 1, "one open for {name}: {seen:?}");
        assert!(opened[0].to_string().contains(name), "the star is the name he said: {:?}", opened[0]);
    }
    assert_eq!(server.count(), 0, "no key and no model: {:?}", server.asked());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_broken_habit_hands_over_once_and_nothing_happens_twice() {
    let _serial = one_at_a_time();
    let folder = folder();
    seed_habits(&folder, vec![Habit::new(PATTERN, vec!["open \"Safari\" at \"https://www.apple.com/?q=*1\"".to_owned(), "tap \"Yok\"".to_owned()], freefall::clock::now())]);
    let server = Server::new(vec![says("done \"Tamam.\""), says("no")]);
    assert!(open(&folder) && keep_key());
    let seen = run(&request("broken", DENIZ, server.port));
    assert_eq!(only_last(&seen)["text"], "Tamam.");
    let opened = seen.iter().filter(|line| line["type"] == "bridge" && line["op"]["op"] == "go_to").count();
    assert_eq!(opened, 1, "the habit's one step happens once");
    let asked = server.asked();
    let handovers: Vec<&String> = asked.iter().filter(|body| body.contains("These lines were carried out already")).collect();
    assert_eq!(handovers.len(), 1, "the thinker is asked once after the habit breaks: {asked:?}");
    assert!(handovers[0].contains("q=Deniz"), "the thinker gets what was already done: {}", handovers[0]);
    let normal = asked.iter().filter(|body| !body.contains(TEACHER_MARK)).count();
    assert_eq!(normal, 1, "only the handover asks the thinking model: {asked:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_unreadable_habits_file_is_left_as_it_was_and_teaches_nothing() {
    let _serial = one_at_a_time();
    let folder = folder();
    seed_habits(&folder, vec![Habit::new(PATTERN, lines_of(&["Deniz"]), freefall::clock::now())]);
    let path = folder.join("habits.sealed");
    let mut bytes = std::fs::read(&path).expect("the habits file");
    bytes.truncate(bytes.len() / 2);
    std::fs::write(&path, &bytes).expect("half a file");
    let before = std::fs::read(&path).expect("the unreadable file");
    let server = Server::new(vec![plan("Deniz"), says(TEACHER_SAYS)]);
    assert!(!open(&folder), "unreadable habits do not open the book");
    assert!(keep_key());
    let seen = run(&request("unreadable", DENIZ, server.port));
    assert_eq!(only_last(&seen)["text"], "Deniz sayfası açık.");
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(std::fs::read(&path).expect("the file is still there"), before, "the unreadable file is byte for byte the same");
    assert_eq!(server.count(), 1, "nothing is taught over a file that did not open: {:?}", server.asked());
    let _ = std::fs::remove_dir_all(&folder);
}

/// What a Mac has learned of a long request comes along, and spares whoever thinks here half of his thoughts.
#[test]
fn the_way_of_another_day_is_told_to_whoever_thinks() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![says("answer \"Bakıyorum.\"")]);
    let mut ways = Habits::ways(&folder, &Seal::new(&SEAL)).expect("ways");
    let now = freefall::clock::now();
    ways.learn("Safari'de haftalık bülten sayfasındaki eski kayıtları göster", ["open \"Safari\"", "tap \"Eski Kayıtlar\"", "done"].map(str::to_owned).to_vec(), now).expect("written");
    assert!(open(&folder) && keep_key());
    let seen = run(&request("like", "Safari'de haftalık bülten sayfasındaki yeni kayıtları göster", server.port));
    assert_eq!(only_last(&seen)["type"], "answer", "{seen:?}");
    let asked = server.asked();
    assert!(asked[0].contains("<way>") && asked[0].contains("Eski Kayıtlar"), "{}", asked[0].split("\"role\":\"user\"").last().unwrap_or_default());
    let _ = std::fs::remove_dir_all(&folder);
}
