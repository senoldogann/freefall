//! The agent in the app thinks with a key of the owner's, asked over the C calls as Swift asks it. The providers are made-up servers on this device, and
//! every key is invented.

use std::ffi::{CString, c_char, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use freefall::core::screen::Screen;
use freefall::seal::Seal;
use freefall::store::Spent;
use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_key, freefall_here_open, freefall_here_recount};
use serde_json::{Value, json};

const KEY: &str = "sk-ant-api03-invented-for-this-test";
const SEAL: [u8; 32] = [7; 32];
const WORDS: &str = "Halamın doğum günü ne zaman";
const CALL: &str = "5550100 numarasını ara";
/// Of `usage` below with Sonnet 5.6: 100 fresh tokens, 1,000 into the cache and 50 of answer.
const ONE_ANSWER: u64 = 100 * 2_000 + 1_000 * 2_500 + 50 * 10_000;

/// There is one agent, one key and one till in a program.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// All that any test has written into the log.
fn log() -> &'static Log {
    static LOG: OnceLock<Log> = OnceLock::new();
    LOG.get_or_init(|| {
        let log = Log::default();
        let writer = log.clone();
        tracing_subscriber::fmt().with_max_level(tracing::Level::TRACE).with_writer(move || writer.clone()).init();
        log
    })
}

struct Question {
    head: String,
    body: Value,
}

impl Question {
    fn instructions(&self) -> &str {
        self.body["system"][0]["text"].as_str().or_else(|| self.body["messages"][0]["content"].as_str()).unwrap_or_default()
    }

    fn is_for_the_judge(&self) -> bool {
        self.instructions().starts_with("You protect the owner")
    }
}

/// What a server does with a question.
enum Play {
    Says(String),
    /// Begins to answer and says no more.
    Hangs(String),
    /// Says the second part a while after the first.
    Pauses(String, String),
}

struct Server {
    port: u16,
    asked: Arc<Mutex<Vec<Question>>>,
}

impl Server {
    fn new(answer: impl Fn(&Question) -> Play + Send + 'static) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let (port, asked) = (listener.local_addr().expect("an address").port(), Arc::new(Mutex::new(Vec::new())));
        let heard = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("a caller");
                let Some(question) = read(&mut stream) else { continue };
                let play = answer(&question);
                heard.lock().expect("the list").push(question);
                match play {
                    Play::Says(text) => drop(stream.write_all(text.as_bytes())),
                    Play::Hangs(text) => {
                        drop(stream.write_all(text.as_bytes()));
                        std::thread::spawn(move || drop(stream.read(&mut [0; 1])));
                    }
                    Play::Pauses(first, rest) => {
                        drop(stream.write_all(first.as_bytes()));
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(500));
                            drop(stream.write_all(rest.as_bytes()));
                        });
                    }
                }
            }
        });
        Self { port, asked }
    }

    fn count(&self) -> usize {
        self.asked.lock().expect("the list").len()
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
            return Some(Question { head, body: serde_json::from_slice(&request[end + 4..]).expect("json") });
        }
    }
}

const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

fn usage(answer: u64) -> Value {
    json!({ "input_tokens": 100, "cache_creation_input_tokens": 1_000, "cache_read_input_tokens": 0, "output_tokens": answer })
}

fn stream(events: &[Value]) -> String {
    let events: String = events.iter().map(|event| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().expect("a kind"))).collect();
    format!("{HEAD}{events}")
}

fn begins() -> Value {
    json!({ "type": "message_start", "message": { "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-sonnet-5-6", "content": [], "stop_reason": null, "stop_sequence": null, "usage": usage(1) } })
}

/// As Anthropic's server streams these blocks.
fn blocks(blocks: &[Value], usage: &Value) -> String {
    let mut events = vec![begins()];
    for (index, block) in blocks.iter().enumerate() {
        let mut start = block.clone();
        let delta = match block["type"].as_str() {
            Some("text") => {
                start["text"] = json!("");
                Some(json!({ "type": "text_delta", "text": block["text"] }))
            }
            Some("server_tool_use") => {
                start["input"] = json!({});
                Some(json!({ "type": "input_json_delta", "partial_json": block["input"].to_string() }))
            }
            _ => None,
        };
        events.push(json!({ "type": "content_block_start", "index": index, "content_block": start }));
        events.extend(delta.map(|delta| json!({ "type": "content_block_delta", "index": index, "delta": delta })));
        events.push(json!({ "type": "content_block_stop", "index": index }));
    }
    events.push(json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn", "stop_sequence": null }, "usage": usage }));
    events.push(json!({ "type": "message_stop" }));
    stream(&events)
}

/// The last event of a search at `/v1/responses`, with the whole response in it.
fn responds(response: &str) -> String {
    format!("{HEAD}data: {{\"type\":\"response.completed\",\"response\":{response}}}\n\n")
}

fn claude_says(text: &str) -> Play {
    Play::Says(blocks(&[json!({ "type": "text", "text": text })], &usage(50)))
}

/// As everybody else's server does, with what it cost at the end.
fn other_says(text: &str, usage: &Value) -> Play {
    let chunk = json!({ "choices": [{ "delta": { "content": text } }], "usage": null });
    let last = json!({ "choices": [], "usage": usage });
    Play::Says(format!("{HEAD}data: {chunk}\n\ndata: {last}\n\ndata: [DONE]\n\n"))
}

fn folder() -> PathBuf {
    static FOLDERS: AtomicU64 = AtomicU64::new(0);
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let folder = std::env::temp_dir().join(format!("freefall-thinks-{}-{time}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

fn open(folder: &Path) -> bool {
    let folder = CString::new(folder.to_str().expect("a UTF-8 folder")).expect("no zero");
    // SAFETY: both live until this returns.
    unsafe { freefall_here_open(folder.as_ptr(), SEAL.as_ptr(), SEAL.len()) }
}

fn keep(provider: &str, key: &str) -> bool {
    let provider = CString::new(provider).expect("no zero");
    // SAFETY: both live until this returns.
    unsafe { freefall_here_key(provider.as_ptr(), key.as_ptr(), key.len()) }
}

fn spent(folder: &Path) -> u64 {
    Spent::load_from(folder, &Seal::new(&SEAL)).expect("it can be read").till().used()
}

/// What was spent once nobody waits for the end of an answer any more.
fn settled(folder: &Path, expected: u64) -> u64 {
    for _ in 0..200 {
        if spent(folder) == expected {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    spent(folder)
}

fn thinker(provider: &str, model: &str, port: u16) -> Value {
    json!({ "provider": provider, "model": model, "request_cents": 50, "day_cents": 500, "rehearsed_port": port })
}

fn claude(port: u16) -> Value {
    thinker("claude_key", "claude-sonnet-5-6", port)
}

fn request(id: &str, words: &str, thinker: Value) -> String {
    json!({ "language": "tr", "id": id, "words": words, "is_called": true, "by_phrase": false, "mode": "smart", "local_time": freefall::clock::now(), "thinker": thinker,
        "apps": [{ "bundle_id": "com.apple.mobilesafari", "name": "Safari", "schemes": [] }] }).to_string()
}

extern "C" fn tell(line: *const c_char, context: *mut c_void) {
    // SAFETY: the sender lives as long as the program, and lines come one after the other.
    let (told, line) = unsafe { (&*context.cast::<Sender<String>>(), std::ffi::CStr::from_ptr(line)) };
    drop(told.send(line.to_string_lossy().into_owned()));
}

fn id_of(request: &str) -> String {
    serde_json::from_str::<Value>(request).expect("json")["id"].as_str().expect("an id").to_owned()
}

/// Says something to the request with this id.
fn hear(id: &str, line: &Value) {
    let (id, line) = (CString::new(id).expect("no zero"), CString::new(line.to_string()).expect("no zero"));
    // SAFETY: both live until this returns.
    unsafe { freefall_here_hear(id.as_ptr(), line.as_ptr()) };
}

/// All lines up to the last one, or nothing if it was not begun. The phone shows an empty page and does what it is told.
fn done(request: &str) -> Option<Vec<Value>> {
    let (told, lines) = channel::<String>();
    let (id, request, told) = (id_of(request), CString::new(request).expect("no zero"), Box::leak(Box::new(told)));
    // SAFETY: the sender is never freed.
    if !unsafe { freefall_here_begin(request.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) } {
        return None;
    }
    let mut seen = Vec::new();
    loop {
        let line: Value = serde_json::from_str(&lines.recv_timeout(Duration::from_secs(30)).expect("a line")).expect("json");
        seen.push(line.clone());
        match line["type"].as_str() {
            Some("done" | "answer" | "failed") => return Some(seen),
            Some("bridge") => {
                let reply = match line["op"]["op"].as_str() {
                    Some("is_locked") => json!({ "kind": "bool", "value": false }),
                    Some("read_front") => json!({ "kind": "screen", "screen": Screen::default(), "secrets": [], "is_still": true }),
                    _ => json!({ "kind": "ok" }),
                };
                hear(&id, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            _ => {}
        }
    }
}

fn last(seen: Option<Vec<Value>>) -> (String, String) {
    let line = seen.expect("it was begun").pop().expect("a last line");
    (line["type"].as_str().unwrap_or_default().to_owned(), line["text"].as_str().unwrap_or_default().to_owned())
}

/// Whether the owner is asked about something. He stops it then.
fn asks_him(request: &str, id: &str) -> bool {
    let (told, lines) = channel::<String>();
    let (words, told) = (CString::new(request).expect("no zero"), Box::leak(Box::new(told)));
    // SAFETY: the sender is never freed.
    assert!(unsafe { freefall_here_begin(words.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) });
    let mut is_he_asked = false;
    loop {
        let line: Value = serde_json::from_str(&lines.recv_timeout(Duration::from_secs(30)).expect("a line")).expect("json");
        match line["type"].as_str() {
            Some("ask") => {
                is_he_asked = true;
                hear(id, &json!({ "type": "stop", "id": id }));
            }
            Some("bridge") => {
                let reply = if line["op"]["op"] == "is_locked" { json!({ "kind": "bool", "value": false }) } else { json!({ "kind": "screen", "screen": Screen::default(), "secrets": [], "is_still": true }) };
                hear(id, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
            }
            Some("done" | "answer" | "failed") => break,
            _ => {}
        }
    }
    is_he_asked
}

fn said(kind: &str, text: &str) -> (String, String) {
    (kind.to_owned(), text.to_owned())
}

#[test]
fn claude_thinks_with_the_key_and_what_he_cost_lasts() {
    let _serial = one_at_a_time();
    let (log, folder) = (log(), folder());
    let server = Server::new(|_| claude_says("answer \"15 Mart.\""));
    assert!(open(&folder) && keep("claude_key", KEY));
    let mut lines = done(&request("a1", WORDS, claude(server.port))).expect("it was begun");
    assert_eq!(last(Some(lines.clone())), said("answer", "15 Mart."));
    assert_eq!(settled(&folder, ONE_ANSWER), ONE_ANSWER);
    // the next one adds to it, also after the app was started anew
    assert!(open(&folder));
    lines.extend(done(&request("a2", WORDS, claude(server.port))).expect("it was begun"));
    assert_eq!(settled(&folder, 2 * ONE_ANSWER), 2 * ONE_ANSWER);
    {
        let asked = server.asked.lock().expect("the list");
        assert_eq!(asked.len(), 2);
        assert!(asked[0].head.starts_with("POST /v1/messages ") && asked[0].head.to_lowercase().contains(&format!("authorization: bearer {KEY}")), "{}", asked[0].head);
        assert_eq!((asked[0].body["model"].as_str(), asked[0].instructions()), (Some("claude-sonnet-5-6"), freefall::core::prompt::SYSTEM.as_str()));
    }
    // the key is in no line, no file and no log
    let files: Vec<u8> = std::fs::read_dir(&folder).expect("the folder").flat_map(|file| std::fs::read(file.expect("a file").path()).expect("read")).collect();
    let told = log.0.lock().expect("the log").clone();
    assert!(String::from_utf8_lossy(&told).contains("Claude was asked directly"), "the log is heard");
    for (place, bytes) in [("a line", json!(lines).to_string().into_bytes()), ("a file", files), ("the log", told)] {
        for secret in [KEY, "15 Mart", WORDS] {
            let is_there = bytes.windows(secret.len()).any(|part| part == secret.as_bytes());
            assert!(!is_there || (place == "a line" && secret == "15 Mart"), "{secret} is in {place}");
        }
    }
}

#[test]
fn nobody_is_asked_without_the_key_of_this_very_provider() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|_| claude_says("answer \"Olmamalı.\""));
    assert!(open(&folder));
    let ask = || done(&request("a1", WORDS, claude(server.port)));
    assert!(keep("claude_key", "") && ask().is_none(), "no key");
    assert!(keep("openai", KEY) && ask().is_none(), "the key of somebody else");
    assert!(keep("claude_key", KEY) && keep("claude_key", "") && ask().is_none(), "taken back");
    for (provider, key) in [("claude_key", "no\nkey"), ("claude_key", "ğ"), ("claude_key", "  "), ("claude_plan", KEY), ("ollama", KEY), ("nobody", KEY)] {
        assert!(keep("claude_key", KEY));
        assert!(!keep(provider, key) && ask().is_none(), "{provider}, {key:?}");
    }
    // SAFETY: null is what is tried here, and nothing behind the length is read then.
    assert!(!unsafe { freefall_here_key(std::ptr::null(), KEY.as_ptr(), KEY.len()) } && !unsafe { freefall_here_key(c"claude_key".as_ptr(), std::ptr::null(), 4) });
    // what needs no thought is done all the same
    assert_eq!(done(&request("a2", "Telefonu kilitle", claude(server.port))).map(|_| server.count()), Some(0));
    assert_eq!(spent(&folder), 0);
}

#[test]
fn nothing_is_asked_beyond_the_day_or_when_nobody_can_count() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|_| claude_says("answer \"Olmamalı.\""));
    let ask = |id: &str| last(done(&request(id, WORDS, claude(server.port))));
    let put = |used: u64| {
        use freefall::brain::Count;
        let mut file = Spent::load_from(&folder, &Seal::new(&SEAL)).expect("it can be read");
        assert!(file.write(file.today(), used));
    };
    assert!(keep("claude_key", KEY));
    put(4_999 * 1_000_000);
    assert!(open(&folder));
    assert_eq!(ask("a1"), said("failed", "Bugünkü düşünme sınırına geldim. Sınırı Beyin sayfasından yükseltebilirsin."));
    // a file that cannot be read is never taken for an empty one, and stays as it is
    let file = folder.join("spent.sealed");
    for broken in [&b"freefall sealed 1\nhalf"[..], b""] {
        std::fs::write(&file, broken).expect("written");
        assert!(open(&folder), "the book is another file");
        assert!(ask("a2").1.starts_with("Harcamayı kaydedemiyorum"));
        assert_eq!(freefall_engine::freefall_here_spent(), -1);
        assert_eq!(std::fs::read(&file).expect("still there"), broken);
    }
    assert_eq!(server.count(), 0);
}

#[test]
fn whoever_is_ended_in_the_middle_of_an_answer_finds_the_most_it_can_cost() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|_| Play::Hangs(stream(&[begins()])));
    assert!(open(&folder) && keep("claude_key", KEY));
    let (words, port) = (request("a1", WORDS, claude(server.port)), folder.clone());
    let working = std::thread::spawn(move || last(done(&words)));
    for _ in 0..200 {
        if server.count() > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // 8,000 tokens of answer alone are 8 cents
    assert!(spent(&port) > 80_000_000, "{}", spent(&port));
    hear("a1", &json!({ "type": "stop", "id": "a1" }));
    assert_eq!(working.join().expect("it ends"), said("failed", "Durdurdum."));
}

#[test]
fn a_judge_of_his_own_is_asked_and_only_claude_has_one() {
    let _serial = one_at_a_time();
    let folder = folder();
    let answer = |question: &Question| if question.is_for_the_judge() { "asked" } else if question.body["messages"].as_array().map_or(0, Vec::len) > 2 { "done \"Arıyorum.\"" } else { "open \"Safari\" at \"tel:5550100\"\ndone \"Arıyorum.\"" };
    let server = Server::new(move |question| claude_says(answer(question)));
    assert!(open(&folder) && keep("claude_key", KEY));
    let lines = done(&request("a1", CALL, claude(server.port))).expect("it was begun");
    let is_judged = server.asked.lock().expect("the list").iter().any(Question::is_for_the_judge);
    assert!(is_judged && lines.iter().all(|line| line["type"] != "ask"), "{lines:?}");

    let server = Server::new(move |question| other_says(answer(question), &json!({ "prompt_tokens": 10, "completion_tokens": 10 })));
    assert!(keep("openai", "sk-invented"));
    let (words, asked) = (request("a2", CALL, thinker("openai", "some", server.port)), server.asked.clone());
    let is_he_asked = asks_him(&words, "a2");
    assert!(is_he_asked && !asked.lock().expect("the list").iter().any(Question::is_for_the_judge));
}

#[test]
fn a_judge_that_cannot_answer_leaves_it_to_the_owner() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|question| {
        if question.is_for_the_judge() {
            let body = json!({ "type": "error", "error": { "type": "invalid_request_error", "message": "no" } }).to_string();
            return Play::Says(format!("HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()));
        }
        claude_says("open \"Safari\" at \"tel:5550100\"\ndone \"Arıyorum.\"")
    });
    assert!(open(&folder) && keep("claude_key", KEY));
    let is_asked = asks_him(&request("a1", CALL, claude(server.port)), "a1");
    assert!(is_asked && server.asked.lock().expect("the list").iter().any(Question::is_for_the_judge));
}

#[test]
fn an_answer_that_breaks_off_counts_as_much_as_it_may_have_cost() {
    let _serial = one_at_a_time();
    // it told a small sum on the way, and then the line broke, or it had to end in the middle of a line
    let early = json!({ "choices": [{ "delta": { "content": "answer \"15" } }], "usage": { "prompt_tokens": 10, "completion_tokens": 1 } });
    let cut = json!({ "choices": [{ "delta": { "content": " Mart" }, "finish_reason": "length" }], "usage": { "prompt_tokens": 10, "completion_tokens": 1 } });
    for (what, body) in [("cut off", format!("data: {early}\n\ndata: {cut}\n\n")), ("an error", format!("data: {early}\n\ndata: {}\n\n", json!({ "error": { "code": 500, "message": "no" } })))] {
        let folder = folder();
        let server = Server::new(move |_| Play::Says(format!("{HEAD}{body}")));
        assert!(open(&folder) && keep("gemini", "invented"));
        assert_eq!(last(done(&request("a1", WORDS, thinker("gemini", "some", server.port)))).0, "failed", "{what}");
        std::thread::sleep(Duration::from_millis(200));
        assert!(spent(&folder) > 8_000 * 20_000, "{what}: {}", spent(&folder));
        assert_eq!(server.asked.lock().expect("the list")[0].body["max_tokens"], 8_000);
    }
}

#[test]
fn a_real_key_never_goes_to_a_made_up_server() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|_| claude_says("answer \"Olmamalı.\""));
    assert!(open(&folder) && keep("claude_key", "sk-ant-api03-of-somebody"));
    assert!(done(&request("a1", WORDS, claude(server.port))).is_none());
    // and a made-up model never becomes a real one
    assert!(keep("claude_key", KEY));
    let mut both: Value = serde_json::from_str(&request("a2", WORDS, claude(server.port))).expect("json");
    both["rehearsed_model"] = json!(format!("http://127.0.0.1:{}/v1", server.port));
    assert!(done(&both.to_string()).is_none());
    assert_eq!(server.count(), 0);
}

#[test]
fn claude_looks_up_what_is_on_the_internet() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|question| {
        if question.body["tools"][0]["name"] == "web_search" {
            let page = json!({ "type": "web_search_result", "url": "https://ornek.fi/mac", "title": "Maçlar", "encrypted_content": "EqgfCioIARgB", "page_age": null });
            let found = [
                json!({ "type": "server_tool_use", "id": "srvtoolu_1", "name": "web_search", "input": { "query": "maç" } }),
                json!({ "type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": [page] }),
                json!({ "type": "text", "text": "Maç cumartesi 20.00'de." }),
            ];
            let mut usage = usage(50);
            usage["server_tool_use"] = json!({ "web_search_requests": 1 });
            return Play::Says(blocks(&found, &usage));
        }
        claude_says("web \"sonraki maç ne zaman\"")
    });
    assert!(open(&folder) && keep("claude_key", KEY));
    assert_eq!(last(done(&request("a1", "Sonraki maç ne zaman", claude(server.port)))), said("answer", "Maç cumartesi 20.00'de."));
    let cost = 2 * ONE_ANSWER + 10_000_000;
    assert_eq!(settled(&folder, cost), cost);
}

#[test]
fn another_provider_thinks_too_and_is_believed_what_it_cost() {
    let _serial = one_at_a_time();
    for (provider, usage, cost) in [
        ("xai", json!({ "prompt_tokens": 1_000, "completion_tokens": 100, "cost_in_usd_ticks": 50_000_000 }), 5_000_000),
        ("openrouter", json!({ "prompt_tokens": 1_000, "completion_tokens": 100, "cost": 0.002 }), 2_000_000),
        // nobody here knows what these take, so they count like the dearest that is known
        ("openai", json!({ "prompt_tokens": 1_000, "completion_tokens": 100, "total_tokens": 1_100 }), 6_000_000),
        ("gemini", json!({ "prompt_tokens": 1_000, "completion_tokens": 100, "total_tokens": 1_400 }), 12_000_000),
    ] {
        let folder = folder();
        let server = Server::new(move |_| other_says("answer \"15 Mart.\"", &usage));
        assert!(open(&folder) && keep(provider, "invented-key-of-somebody"));
        assert_eq!(last(done(&request("a1", WORDS, thinker(provider, "some-model", server.port)))), said("answer", "15 Mart."), "{provider}");
        assert_eq!(settled(&folder, cost), cost, "{provider}");
        let asked = server.asked.lock().expect("the list");
        assert!(asked[0].head.starts_with("POST /v1/chat/completions ") && asked[0].head.to_lowercase().contains("authorization: bearer invented-key-of-somebody"), "{}", asked[0].head);
        assert_eq!((asked[0].body["model"].as_str(), asked[0].body["stream_options"]["include_usage"].as_bool()), (Some("some-model"), Some(true)));
    }
}

#[test]
fn a_model_that_takes_no_effort_is_asked_without_it_from_then_on() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|question| match question.body.get("reasoning_effort") {
        Some(_) => {
            let body = json!({ "error": { "message": "Unsupported parameter: 'reasoning_effort'", "type": "invalid_request_error" } }).to_string();
            Play::Says(format!("HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()))
        }
        None => other_says("answer \"15 Mart.\"", &json!({ "prompt_tokens": 1_000, "completion_tokens": 100 })),
    });
    assert!(open(&folder) && keep("openai", "invented"));
    for (id, asked) in [("a1", 2), ("a2", 3)] {
        assert_eq!(last(done(&request(id, WORDS, thinker("openai", "one-that-cannot-think", server.port)))), said("answer", "15 Mart."));
        assert_eq!(server.count(), asked);
    }
    assert_eq!(settled(&folder, 12_000_000), 12_000_000, "what was refused costs nothing");
    // two answers of 0.6 cents each
    assert_eq!(freefall_engine::freefall_here_spent(), 2);
}

/// He may have a request thought about for a minute, but not the picture of it, which he waits for with the page open.
#[test]
fn whoever_names_the_moments_thinks_only_a_little() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|_| other_says("nothing", &json!({ "prompt_tokens": 1_000, "completion_tokens": 100 })));
    assert!(open(&folder) && keep("openai", "invented"));
    let mut chosen = thinker("openai", "some-model", server.port);
    chosen["effort"] = json!("high");
    assert_eq!(last(done(&request("a1", WORDS, chosen.clone()))).0, "failed");
    let (told, lines) = channel::<String>();
    let told = Box::leak(Box::new(told));
    let request = CString::new(json!({ "language": "tr", "id": "a1", "said": WORDS, "told": "15 Mart.", "steps": [], "thinker": chosen }).to_string()).expect("no zero");
    // SAFETY: the sender is never freed.
    assert!(unsafe { freefall_here_recount(request.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) });
    lines.recv_timeout(Duration::from_secs(30)).expect("a line");
    let asked = server.asked.lock().expect("the list");
    let efforts: Vec<&Value> = asked.iter().map(|question| &question.body["reasoning_effort"]).collect();
    assert_eq!((efforts.first(), efforts.last()), (Some(&&json!("high")), Some(&&json!("low"))));
}

#[test]
fn a_key_that_is_refused_is_told_in_words_he_can_use() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|_| {
        let body = json!({ "type": "error", "error": { "type": "authentication_error", "message": format!("invalid x-api-key {KEY}") } }).to_string();
        Play::Says(format!("HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()))
    });
    assert!(open(&folder) && keep("claude_key", KEY));
    assert_eq!(last(done(&request("a1", WORDS, claude(server.port)))), said("failed", "Anahtarın kabul edilmedi. Ayarlar'da Beyin sayfasından anahtarına bak."));
    assert_eq!((server.count(), settled(&folder, 0)), (1, 0));
}

/// With a key and a purse that is open the real provider would be called, so that is tried by hand.
#[test]
fn no_line_is_opened_for_whom_nobody_would_be_asked() {
    let _serial = one_at_a_time();
    assert!(keep("claude_key", ""), "it is taken back");
    assert!(!freefall_engine::freefall_here_dial(), "no key is kept");
    let folder = folder();
    std::fs::write(folder.join("spent.sealed"), b"no seal").expect("written");
    open(&folder);
    assert!(keep("claude_key", KEY) && freefall_engine::freefall_here_spent() == -1);
    assert!(!freefall_engine::freefall_here_dial(), "nobody knows what was spent");
}

/// What the page would show now.
fn trouble() -> Value {
    let (told, lines) = channel::<String>();
    // SAFETY: the sender lives until this returns, and `tell` is called before that.
    let is_told = unsafe { freefall_engine::freefall_here_trouble(tell, std::ptr::from_ref(&told).cast_mut().cast()) };
    let line = lines.try_recv().map_or(Value::Null, |line| serde_json::from_str(&line).expect("json"));
    assert!(is_told != line.is_null() && lines.try_recv().is_err());
    line
}

fn refuses(status: &str, kind: &str, message: &str) -> Play {
    let body = json!({ "type": "error", "error": { "type": kind, "message": message } }).to_string();
    Play::Says(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()))
}

#[test]
fn why_nobody_answered_is_known_until_somebody_does_or_the_key_is_another() {
    // the other tests have had trouble with theirs
    const KEY: &str = "sk-ant-api03-invented-for-the-last-trouble";
    let _serial = one_at_a_time();
    let folder = folder();
    let plays = [
        refuses("400 Bad Request", "invalid_request_error", "Your credit balance is too low to access the Anthropic API."),
        claude_says("answer \"15 Mart.\""),
        refuses("401 Unauthorized", "authentication_error", &format!("invalid x-api-key {KEY}")),
        refuses("402 Payment Required", "billing_error", "private"),
        refuses("402 Payment Required", "billing_error", "private"),
    ];
    let plays = Mutex::new(plays.into_iter());
    let server = Server::new(move |_| plays.lock().expect("the plays").next().expect("no more questions"));
    let ask = |id: &str| last(done(&request(id, WORDS, claude(server.port))));
    assert!(open(&folder) && keep("claude_key", "") && trouble().is_null());
    assert!(keep("claude_key", KEY) && trouble().is_null(), "nobody was asked yet");
    assert_eq!(ask("a1").0, "failed");
    let empty = json!({ "kind": "no_credit", "status": null });
    assert_eq!(trouble(), empty);
    // the app keeps the key anew before each request, and takes it back while the phone is locked
    assert!(keep("claude_key", KEY) && trouble() == empty);
    assert!(keep("claude_key", "") && trouble().is_null());
    assert!(keep("claude_key", KEY) && trouble() == empty);
    assert_eq!(ask("a2"), said("answer", "15 Mart."));
    assert!(trouble().is_null(), "it has answered");
    assert_eq!(ask("a3").0, "failed");
    assert_eq!(trouble(), json!({ "kind": "status", "status": 401 }));
    assert!(keep("claude_key", "sk-ant-api03-another-invented") && trouble().is_null(), "that was another key");
    assert!(keep("claude_key", KEY) && trouble().is_null(), "it was given anew");
    assert_eq!(ask("a4").0, "failed");
    assert!(!trouble().is_null() && keep("openai", KEY) && trouble().is_null(), "another provider");
    // a limit of ours says nothing about the provider
    let nothing_left = json!({ "provider": "claude_key", "model": "claude-sonnet-5-6", "request_cents": 0, "day_cents": 500, "rehearsed_port": server.port });
    assert!(keep("claude_key", KEY));
    assert_eq!(ask("a5").0, "failed");
    assert_eq!(last(done(&request("a6", WORDS, nothing_left))).0, "failed");
    assert_eq!((trouble(), server.count()), (empty, 5));
}

#[test]
fn an_answer_that_was_cut_off_came_all_the_same() {
    // the other tests have had trouble with theirs
    const KEY: &str = "sk-ant-api03-invented-for-a-long-answer";
    let _serial = one_at_a_time();
    let server = Server::new(|_| match claude_says("answer \"15 Ma") {
        Play::Says(text) => Play::Says(text.replace("end_turn", "max_tokens")),
        hangs => hangs,
    });
    assert!(open(&folder()) && keep("claude_key", KEY));
    assert_eq!(last(done(&request("a1", WORDS, claude(server.port)))).0, "failed");
    assert!(server.count() == 1 && trouble().is_null(), "{}", trouble());
}

#[test]
fn openrouter_searches_once_out_of_the_purse_of_the_thought() {
    let _serial = one_at_a_time();
    let folder = folder();
    let disk = folder.clone();
    let server = Server::new(move |question| {
        if question.head.starts_with("POST /v1/responses ") {
            assert!(spent(&disk) > 9_000_000, "the search is held before it goes");
            let body = json!({
                "status": "completed",
                "output": [{ "type": "message", "role": "assistant", "content": [{
                    "type": "output_text", "text": "Maç yarın.", "annotations": [{ "type": "url_citation", "title": "Fikstür", "url": "https://example.org/mac" }]
                }] }],
                "usage": { "cost": 0.012, "server_tool_use_details": { "web_search_requests": 1 } }
            }).to_string();
            return Play::Says(responds(&body));
        }
        other_says("web \"=\"", &json!({ "cost": 0.002 }))
    });
    assert!(open(&folder) && keep("openrouter", KEY));
    assert_eq!(last(done(&request("search", "Sonraki maç ne zaman", thinker("openrouter", "some/model", server.port)))), said("answer", "Maç yarın."));
    assert_eq!(settled(&folder, 14_000_000), 14_000_000);
    let asked = server.asked.lock().expect("the list");
    assert_eq!(asked.len(), 2);
    assert!(asked[1].head.to_lowercase().contains(&format!("authorization: bearer {KEY}")));
    assert_eq!(asked[1].body["model"], "some/model");
    assert_eq!(asked[1].body["tools"][0]["parameters"]["max_uses"], 1);
}

#[test]
fn the_opening_of_a_long_finding_reaches_the_app_before_its_end() {
    let _serial = one_at_a_time();
    let folder = folder();
    let long = "Maç yarın 20.00'de.\n\n## Ayrıntı\n- Rakip: Göztepe\n- Yer: Kadıköy";
    let server = Server::new(move |question| {
        if question.head.starts_with("POST /v1/responses ") {
            let search = json!({ "type": "response.output_item.done", "item": { "type": "openrouter:web_search", "status": "completed" } });
            let text = json!({ "type": "response.output_text.delta", "delta": &long[..40] });
            let whole = json!({ "status": "completed", "output": [{ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": long, "annotations": [] }] }], "usage": { "cost": 0.012, "server_tool_use_details": { "web_search_requests": 1 } } });
            let last = responds(&whole.to_string()).split_off(HEAD.len());
            return Play::Pauses(format!("{HEAD}data: {search}\n\ndata: {text}\n\n"), last);
        }
        other_says("web \"=\"", &json!({ "cost": 0.002 }))
    });
    assert!(open(&folder) && keep("openrouter", KEY));
    let lines = done(&request("long", "Sonraki maçı araştır", thinker("openrouter", "some/model", server.port))).expect("it was begun");
    let openings: Vec<&Value> = lines.iter().filter(|line| line["type"] == "opening").map(|line| &line["text"]).collect();
    assert_eq!(openings, ["Maç yarın 20.00'de."]);
    assert_eq!(last(Some(lines)), said("answer", long));
}

#[test]
fn openrouter_is_told_how_much_to_think_and_to_be_fast() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|_| other_says("answer \"Yarın.\"", &json!({ "cost": 0.002 })));
    assert!(open(&folder) && keep("openrouter", KEY));
    for (id, model, effort) in [("a", "anthropic/claude-sonnet-5.6", Some("high")), ("b", "some/model", None)] {
        let mut chosen = thinker("openrouter", model, server.port);
        chosen["effort"] = json!(effort);
        assert_eq!(last(done(&request(id, WORDS, chosen))), said("answer", "Yarın."));
    }
    let asked = server.asked.lock().expect("the list");
    let (first, second) = (&asked[0].body, &asked[1].body);
    assert_eq!((&first["reasoning_effort"], &second["reasoning_effort"]), (&json!("high"), &json!("low")));
    // the same server each time, so that it still knows the instructions
    assert!(first["session_id"].as_str().is_some_and(|name| name.len() == 32) && first["session_id"] == second["session_id"]);
    assert_eq!((&first["provider"]["sort"], &first["cache_control"]["type"], &second["cache_control"]), (&json!("latency"), &json!("ephemeral"), &Value::Null));
}

#[test]
fn a_search_that_cannot_be_done_is_explained_without_another_thought() {
    let _serial = one_at_a_time();
    let log = log();
    for (provider, words, why, count) in [
        ("openrouter", "Sonraki maç ne zaman", "anahtarını kabul etmedi", 2),
        ("gemini", "Sonraki maç ne zaman", "tek sorguyla", 1),
        ("xai", "Sonraki maç ne zaman", "tek sorguyla", 1),
    ] {
        let folder = folder();
        let server = Server::new(|question| {
            if question.head.starts_with("POST /v1/responses ") {
                return refuses("401 Unauthorized", "authentication_error", KEY);
            }
            other_says("web \"=\"", &json!({ "prompt_tokens": 1_000, "completion_tokens": 100 }))
        });
        assert!(open(&folder) && keep(provider, KEY));
        let (kind, text) = last(done(&request("refused", words, thinker(provider, "some-model", server.port))));
        assert_eq!(kind, "failed");
        assert!(text.contains(why) && !text.contains(KEY), "{provider}");
        assert_eq!(server.count(), count);
        assert_eq!(settled(&folder, 6_000_000), 6_000_000);
    }
    assert!(!String::from_utf8_lossy(&log.0.lock().expect("the log")).contains(KEY));
}

#[test]
fn a_streaming_thought_and_a_search_fit_together_in_fifty_cents() {
    let _serial = one_at_a_time();
    let folder = folder();
    let disk = folder.clone();
    let (release, wait) = channel::<()>();
    let (release, wait) = (Mutex::new(Some(release)), Arc::new(Mutex::new(Some(wait))));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let (port, asked) = (listener.local_addr().expect("an address").port(), Arc::new(Mutex::new(Vec::new())));
    let heard = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a caller");
            let Some(question) = read(&mut stream) else { continue };
            let is_search = question.head.starts_with("POST /v1/responses ");
            heard.lock().expect("the list").push(question);
            if is_search {
                // Both the open thought hold and the search hold are on disk together, within 50 cents.
                assert!(spent(&disk) > 350_000_000, "spent={}", spent(&disk));
                if let Some(release) = release.lock().expect("release").take() {
                    let _ = release.send(());
                }
                let body = json!({
                    "status": "completed",
                    "output": [{ "type": "message", "role": "assistant", "content": [{
                        "type": "output_text", "text": "Maç yarın.", "annotations": [{ "type": "url_citation", "uncited": true, "title": "Fikstür", "url": "https://example.org/mac" }]
                    }] }],
                    "usage": { "cost": 0.008, "server_tool_use_details": { "web_search_requests": 1 } }
                }).to_string();
                drop(stream.write_all(responds(&body).as_bytes()));
            } else {
                let wait = wait.clone();
                std::thread::spawn(move || {
                    let first = json!({ "choices": [{ "delta": { "content": "web \"=\"\n" } }], "usage": null });
                    let _ = stream.write_all(format!("{HEAD}data: {first}\n\n").as_bytes());
                    let _ = stream.flush();
                    if let Some(wait) = wait.lock().expect("wait").take() {
                        let _ = wait.recv_timeout(Duration::from_secs(10));
                    }
                    let last = json!({ "choices": [], "usage": { "cost": 0.002 } });
                    let _ = stream.write_all(format!("data: {last}\n\ndata: [DONE]\n\n").as_bytes());
                });
            }
        }
    });
    assert!(open(&folder) && keep("openrouter", KEY));
    assert_eq!(
        last(done(&request("stream-search", "Sonraki maç ne zaman", thinker("openrouter", "deepseek/deepseek-v4.1-flash", port)))),
        said("answer", "Maç yarın.")
    );
    assert_eq!(settled(&folder, 10_000_000), 10_000_000);
    let asked = asked.lock().expect("the list");
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1].body["tools"][0]["parameters"]["engine"], "exa");
    assert_eq!(asked[1].body["reasoning"]["effort"], "low");
}

#[test]
fn openai_searches_once_and_counts_mini_block_and_private_decline() {
    let _serial = one_at_a_time();
    let folder = folder();
    let server = Server::new(|question| {
        if question.head.starts_with("POST /v1/responses ") {
            let body = json!({
                "status": "completed",
                "output": [
                    { "type": "web_search_call", "status": "completed", "action": { "type": "search" } },
                    { "type": "message", "role": "assistant", "content": [{
                        "type": "output_text", "text": "Dolar 42 lira. ([tcmb](https://tcmb.gov.tr))", "annotations": [
                            { "type": "url_citation", "title": "TCMB", "url": "https://tcmb.gov.tr" }
                        ]
                    }] }
                ],
                "usage": { "input_tokens": 500, "output_tokens": 50, "total_tokens": 550 }
            }).to_string();
            return Play::Says(responds(&body));
        }
        other_says("web \"=\"", &json!({ "prompt_tokens": 1_000, "completion_tokens": 50 }))
    });
    assert!(open(&folder) && keep("openai", KEY));
    assert_eq!(last(done(&request("oai", "Dolar bugün kaç lira?", thinker("openai", "gpt-4.1-mini", server.port)))), said("answer", "Dolar 42 lira."));
    let thought_cost = 1_000 * 4_000 + 50 * 20_000;
    let search_cost = 8_000 * 4_000 + 50 * 20_000 + 10_000_000;
    assert_eq!(settled(&folder, thought_cost + search_cost), thought_cost + search_cost);

    // Private question declined by the searcher (`-`) without searching: no search fee is counted.
    let second = self::folder();
    let server = Server::new(|question| {
        if question.head.starts_with("POST /v1/responses ") {
            let body = json!({
                "status": "completed",
                "output": [{ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "-", "annotations": [] }] }],
                "usage": { "cost": 0.001, "input_tokens": 200, "output_tokens": 5 }
            }).to_string();
            return Play::Says(responds(&body));
        }
        other_says("web \"=\"", &json!({ "cost": 0.002 }))
    });
    assert!(open(&second) && keep("openrouter", KEY));
    let (kind, text) = last(done(&request("priv", WORDS, thinker("openrouter", "deepseek/deepseek-v4.1-flash", server.port))));
    assert_eq!((kind.as_str(), text.contains("kişisel")), ("failed", true), "{text}");
    assert_eq!(settled(&second, 3_000_000), 3_000_000);
}

#[test]
fn search_respects_automatic_model_refusal_and_request_limit() {
    let _serial = one_at_a_time();
    for (provider, model) in [("openrouter", "deepseek/deepseek-v4.1-flash:online"), ("openrouter", "perplexity/sonar"), ("openai", "gpt-5-search-api")] {
        let folder = folder();
        let server = Server::new(|_| other_says("web \"=\"", &json!({ "cost": 0.002, "prompt_tokens": 1_000, "completion_tokens": 100 })));
        assert!(open(&folder) && keep(provider, KEY));
        let (kind, text) = last(done(&request("auto", "Sonraki maç ne zaman", thinker(provider, model, server.port))));
        assert_eq!(kind, "failed");
        assert!(text.contains("soruyu görmeden"), "{provider}/{model}: {text}");
        assert_eq!(server.count(), 1, "no search request went out");
    }

    // Request limit leaves room for the first thought, but not for holding a search afterwards: 13 to 15 cents do, and it grows with what the model is told (2027-01-02).
    let folder = folder();
    let server = Server::new(|_| other_says("web \"=\"", &json!({ "cost": 0.002 })));
    assert!(open(&folder) && keep("openrouter", KEY));
    let tight = json!({ "provider": "openrouter", "model": "deepseek/deepseek-v4.1-flash", "request_cents": 14, "day_cents": 500, "rehearsed_port": server.port });
    let (kind, text) = last(done(&request("limit", "Sonraki maç ne zaman", tight)));
    assert_eq!(kind, "failed");
    assert!(text.contains("düşünme sınırına"), "{text}");
    assert_eq!(server.count(), 1, "search was never sent");
    assert_eq!(settled(&folder, 2_000_000), 2_000_000);
}
