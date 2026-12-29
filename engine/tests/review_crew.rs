//! Independent review proof for `engine/src/lib.rs` multi-part jobs over the C API.
//! Uses a local loopback made-up server, no real keys, no network.

use std::collections::VecDeque;
use std::ffi::{CString, c_char, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use freefall::core::screen::Screen;
use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_open};
use serde_json::{Value, json};

const SEAL: [u8; 32] = [9; 32];
const WORDS: &str = "Safari'de iki adımı yap";
const PLAN: &[&str] = &[
    "part 1 \"ilk notu bul\" in \"Safari\"",
    "part 2 \"ikinci notu bul\" in \"Safari\"",
];

fn one_at_a_time() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Server {
    port: u16,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new(plays: Vec<String>) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let port = listener.local_addr().expect("local addr").port();
        let plays = Arc::new(Mutex::new(VecDeque::from(plays)));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("a caller");
                let Some(body) = read_body(&mut stream) else { continue };
                heard.lock().expect("list").push(body["messages"].to_string());
                let Some(play) = plays.lock().expect("plays").pop_front() else { break };
                let _ = stream.write_all(play.as_bytes());
            }
        });
        Self { port, asked }
    }

    fn count(&self) -> usize {
        self.asked.lock().expect("list").len()
    }
}

fn read_body(stream: &mut std::net::TcpStream) -> Option<Value> {
    let (mut request, mut part) = (Vec::new(), [0; 4096]);
    loop {
        let count = stream.read(&mut part).ok().filter(|count| *count > 0)?;
        request.extend_from_slice(&part[..count]);
        let Some(end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&request[..end]).into_owned();
        let length = head.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
        if request.len() >= end + 4 + length {
            return serde_json::from_slice(&request[end + 4..]).ok();
        }
    }
}

const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

fn says(text: &str) -> String {
    let chunk = json!({ "choices": [{ "delta": { "content": text } }], "usage": null });
    let last = json!({ "choices": [], "usage": { "prompt_tokens": 10, "completion_tokens": 10 } });
    format!("{HEAD}data: {chunk}\n\ndata: {last}\n\ndata: [DONE]\n\n")
}

fn folder() -> PathBuf {
    static FOLDERS: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let folder = std::env::temp_dir().join(format!("freefall-review-crew-{}-{time}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

fn open(folder: &Path) -> bool {
    let folder = CString::new(folder.to_str().expect("UTF-8")).expect("no zero");
    // SAFETY: both live until this returns.
    unsafe { freefall_here_open(folder.as_ptr(), SEAL.as_ptr(), SEAL.len()) }
}

extern "C" fn tell(line: *const c_char, context: *mut c_void) {
    // SAFETY: sender lives until the test finishes.
    let (told, line) = unsafe { (&*context.cast::<Sender<String>>(), std::ffi::CStr::from_ptr(line)) };
    drop(told.send(line.to_string_lossy().into_owned()));
}

fn hear(line: &Value) -> bool {
    let line = CString::new(line.to_string()).expect("no zero");
    // SAFETY: lives until this returns.
    unsafe { freefall_here_hear(line.as_ptr()) }
}

fn is_last(line: &Value) -> bool {
    matches!(line["type"].as_str(), Some("done" | "answer" | "failed"))
}

fn run(request: &str) -> Vec<Value> {
    let (told, lines) = channel::<String>();
    let (request, told) = (CString::new(request).expect("no zero"), Box::leak(Box::new(told)));
    // SAFETY: sender lives for the test.
    assert!(unsafe { freefall_here_begin(request.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) }, "request begins");
    let mut seen = Vec::new();
    loop {
        let text = lines.recv_timeout(Duration::from_secs(15)).expect("a line");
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
            return seen;
        }
    }
}

fn rehearsed_request(id: &str, words: &str, port: u16) -> String {
    json!({
        "id": id,
        "words": words,
        "is_called": true,
        "by_phrase": false,
        "mode": "smart",
        "local_time": jiff::Zoned::now().datetime(),
        "rehearsed_model": format!("http://127.0.0.1:{port}"),
        "apps": [{ "bundle_id": "com.apple.mobilesafari", "name": "Safari", "schemes": [] }]
    })
    .to_string()
}

// ---------------------------------------------------------------------------
// Finding 9 [STUCK / BROKEN ENGINE PATH]:
// `engine/src/lib.rs:191-199, 317` leaves `thinkers = None` when `rehearsed_model`
// is used, so `maker()` returns `None` at Part 1. Every multi-part job fails at
// Part 1 with the misleading `ABSENT` error AND leaves the 0/2 job unended in
// `jobs.sealed`, permanently bricking all subsequent requests!
// ---------------------------------------------------------------------------
#[test]
fn f09_rehearsed_model_multi_part_job_fails_at_part_one_and_bricks_book() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(vec![
        says(&PLAN.join("\n")),
        says("done \"Birinci adım tamam.\""),
        says("done \"İkinci adım tamam.\""),
        says("done \"Saat 12:00.\""),
    ]);
    assert!(open(&folder));

    let seen1 = run(&rehearsed_request("r1", WORDS, server.port));
    let last1 = seen1.iter().find(|line| is_last(line)).expect("last line 1").clone();

    let seen2 = run(&rehearsed_request("r2", "Saat kaç?", server.port));
    let last2 = seen2.iter().find(|line| is_last(line)).expect("last line 2").clone();

    let _ = std::fs::remove_dir_all(&folder);

    assert_eq!(
        last1["type"], "done",
        "rehearsed_model failed at Part 1 (server calls={}) with last1={last1}, and follow-up request got last2={last2}",
        server.count()
    );
    assert_eq!(last2["type"], "done", "follow-up request bricked: {last2}");
}
