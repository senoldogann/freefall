//! Several requests at once over the real C calls: each on its own thread, with a line to the app of its own, one screen, one book and one till for all. Every model is a made-up server on this device
//! that answers as soon as the test lets it, and every key is invented.

use std::collections::BTreeSet;
use std::ffi::{CStr, CString, c_char, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use freefall::ax::{ObjectRef, Rect};
use freefall::consent::Inquiry;
use freefall::core::schedule::{Edge, When};
use freefall::core::screen::{Item, Role, Screen};
use freefall::here::plans::Diary;
use freefall::seal::Seal;
use freefall::store::Facts;
use freefall_engine::{freefall_here_ahead, freefall_here_begin, freefall_here_give_up, freefall_here_hear, freefall_here_key, freefall_here_open, freefall_here_plans, freefall_here_reached, freefall_here_unplan, freefall_here_waiting};
use serde_json::{Value, json};

const KEY: &str = "invented-key-for-three";
const SEAL: [u8; 32] = [23; 32];
const PATIENCE: Duration = Duration::from_secs(20);

/// There is one agent for a program, and it does three requests at most.
fn alone() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    *front() = None;
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app that is in front.
fn front() -> MutexGuard<'static, Option<String>> {
    static FRONT: Mutex<Option<String>> = Mutex::new(None);
    FRONT.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Folder(PathBuf);

impl Folder {
    /// With the book open in it.
    fn new() -> Self {
        static FOLDERS: AtomicU64 = AtomicU64::new(0);
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
        let folder = Self(std::env::temp_dir().join(format!("freefall-three-{}-{time}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::SeqCst))));
        std::fs::create_dir_all(&folder.0).expect("a folder");
        assert!(open(&folder.0));
        folder
    }

    fn diary(&self) -> Diary {
        Diary::load_from(&self.0, &Seal::new(&SEAL)).expect("the plans")
    }

    fn facts(&self) -> Vec<String> {
        Facts::load_from(&self.0, &Seal::new(&SEAL)).expect("the facts").now().facts.iter().map(|fact| fact.text.clone()).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn open(folder: &Path) -> bool {
    let folder = CString::new(folder.to_str().expect("a UTF-8 folder")).expect("no zero");
    // SAFETY: both live until this returns.
    unsafe { freefall_here_open(folder.as_ptr(), SEAL.as_ptr(), SEAL.len()) }
}

/// Something that several wait for.
#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn wait(&self) {
        let (is_open, wake) = &*self.0;
        drop(wake.wait_while(is_open.lock().unwrap_or_else(PoisonError::into_inner), |is_open| !*is_open));
    }

    fn opens(&self) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.1.notify_all();
    }
}

/// Whoever thinks. Each question is answered on a thread of its own, so one that takes long keeps nobody waiting.
struct Model {
    port: u16,
    asked: Arc<Mutex<Vec<Value>>>,
}

/// What was asked last, and how many questions and answers were before it.
struct Question {
    text: String,
    before: usize,
}

impl Model {
    fn new(answer: impl Fn(&Question) -> String + Send + Sync + 'static) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let model = Self { port: listener.local_addr().expect("an address").port(), asked: Arc::default() };
        let (asked, answer) = (model.asked.clone(), Arc::new(answer));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (mut stream, asked, answer) = (stream.expect("a caller"), asked.clone(), answer.clone());
                std::thread::spawn(move || {
                    let Some(body) = read(&mut stream) else { return };
                    let messages = body["messages"].clone();
                    asked.lock().expect("the list").push(messages.clone());
                    let last = messages.as_array().and_then(|messages| messages.last()).map(|last| last["content"].as_str().map_or_else(|| last["content"].to_string(), str::to_owned));
                    let text = answer(&Question { text: last.unwrap_or_default(), before: messages.as_array().map_or(0, |messages| messages.len().saturating_sub(2)) });
                    let chunk = json!({ "choices": [{ "delta": { "content": text } }], "usage": null });
                    let last = json!({ "choices": [], "usage": { "prompt_tokens": 10, "completion_tokens": 10 } });
                    drop(stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {chunk}\n\ndata: {last}\n\ndata: [DONE]\n\n").as_bytes()));
                });
            }
        });
        model
    }

    fn count(&self) -> usize {
        self.asked.lock().expect("the list").len()
    }

    fn was_asked(&self, times: usize) {
        until("so many questions", || self.count() >= times);
    }

    /// All that was told with the question whose last message has this in it.
    fn told_with(&self, part: &str) -> String {
        let asked = self.asked.lock().expect("the list");
        let found = asked.iter().rev().find(|messages| messages.as_array().and_then(|messages| messages.last()).is_some_and(|last| last.to_string().contains(part)));
        found.unwrap_or_else(|| panic!("nobody asked about {part}: {asked:?}")).to_string()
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

fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is_so() {
        assert!(start.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

const SAFARI: &str = "com.apple.mobilesafari";
const MUSIC: &str = "com.spotify.client";

fn apps() -> Value {
    json!([{ "bundle_id": SAFARI, "name": "Safari", "schemes": [] }, { "bundle_id": MUSIC, "name": "Spotify", "schemes": [] }])
}

/// One that a made-up model thinks about without a key.
fn request(id: &str, words: &str, model: &Model) -> Value {
    json!({ "language": "tr", "id": id, "words": words, "is_called": true, "by_phrase": false, "mode": "smart", "local_time": freefall::clock::now(), "apps": apps(), "rehearsed_model": format!("http://127.0.0.1:{}/v1", model.port) })
}

/// The same with a key, in a chat.
fn in_chat(chat: &str, id: &str, words: &str, model: &Model) -> Value {
    let mut request = request(id, words, model);
    request["rehearsed_model"] = Value::Null;
    request["chat"] = json!(chat);
    request["thinker"] = json!({ "provider": "openai", "model": "rehearsed", "request_cents": 100_000, "day_cents": 100_000, "rehearsed_port": model.port });
    request
}

fn keeps_key() -> bool {
    // SAFETY: both live until this returns.
    unsafe { freefall_here_key(c"openai".as_ptr(), KEY.as_ptr(), KEY.len()) }
}

extern "C" fn tell(line: *const c_char, context: *mut c_void) {
    // SAFETY: the sender is never freed, and lines come one after the other.
    let (told, line) = unsafe { (&*context.cast::<Sender<String>>(), CStr::from_ptr(line)) };
    drop(told.send(line.to_string_lossy().into_owned()));
}

fn is_last(line: &Value) -> bool {
    matches!(line["type"].as_str(), Some("done" | "answer" | "failed" | "rests"))
}

/// A request that is being done, on a phone that does what it is told.
struct Running {
    id: String,
    lines: Receiver<String>,
    seen: Vec<Value>,
}

fn begin(request: &Value) -> Option<Running> {
    let (told, lines) = channel::<String>();
    let (text, told) = (CString::new(request.to_string()).expect("no zero"), Box::leak(Box::new(told)));
    // SAFETY: the sender is never freed.
    let is_begun = unsafe { freefall_here_begin(text.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) };
    is_begun.then(|| Running { id: request["id"].as_str().expect("an id").to_owned(), lines, seen: Vec::new() })
}

fn hear(id: &str, line: &Value) -> bool {
    let (id, line) = (CString::new(id).expect("no zero"), CString::new(line.to_string()).expect("no zero"));
    // SAFETY: both live until this returns.
    unsafe { freefall_here_hear(id.as_ptr(), line.as_ptr()) }
}

impl Running {
    fn says(&self, line: &Value) {
        assert!(hear(&self.id, line), "{} is not being done any more", self.id);
    }

    fn next(&mut self) -> Value {
        let line = self.lines.recv_timeout(PATIENCE).unwrap_or_else(|_| panic!("{} says nothing more: {:#?}", self.id, self.seen));
        self.hears(&line)
    }

    /// Goes on until the model was asked so many times.
    fn goes_on_until(&mut self, model: &Model, asked: usize) {
        until("so many questions", || {
            while let Ok(line) = self.lines.try_recv() {
                self.hears(&line);
            }
            model.count() >= asked
        });
    }

    fn hears(&mut self, line: &str) -> Value {
        let line: Value = serde_json::from_str(line).expect("json");
        if line["type"] == "bridge" {
            let reply = match line["op"]["op"].as_str() {
                Some("is_locked") => json!({ "kind": "bool", "value": false }),
                Some(op @ ("open" | "go_to")) => {
                    *front() = line["op"]["bundle_id"].as_str().map(str::to_owned);
                    if op == "open" { json!({ "kind": "pid", "pid": 1 }) } else { json!({ "kind": "ok" }) }
                }
                Some("read_front") => {
                    let bundle_id = front().clone().unwrap_or_default();
                    let app = if bundle_id.is_empty() { "" } else { "Safari" };
                    let title = Item { object: ObjectRef { pid: 1, id: 1, is_app: false }, role: Role::Title, label: "Bir sayfa".into(), value: String::new(), whole: None, is_selected: false, is_enabled: true, is_focused: false, is_web: false, control: None, frame: Rect::default() };
                    json!({ "kind": "screen", "screen": Screen { app: app.into(), items: vec![title], bundle_id, ..Screen::default() }, "secrets": [], "is_still": true })
                }
                _ => json!({ "kind": "ok" }),
            };
            // nobody waits for the last one, which takes our keyboard away
            hear(&self.id, &json!({ "type": "bridge_result", "id": line["id"], "reply": reply }));
        }
        self.seen.push(line.clone());
        line
    }

    /// The first line of this kind that is still to come.
    fn comes_to(&mut self, kind: &str) -> Value {
        loop {
            let line = self.next();
            if line["type"] == kind {
                return line;
            }
            assert!(!is_last(&line), "it ended before {kind}: {:#?}", self.seen);
        }
    }

    /// Its question, which is not answered yet.
    fn asks(&mut self) -> Inquiry {
        serde_json::from_value(self.comes_to("ask")).expect("a question")
    }

    fn ends(mut self) -> (String, String) {
        loop {
            let line = self.next();
            if is_last(&line) {
                assert_eq!(self.lines.recv_timeout(Duration::from_millis(30)), Err(RecvTimeoutError::Timeout), "the last line is the last one");
                return (line["type"].as_str().unwrap_or_default().into(), line["text"].as_str().unwrap_or_default().into());
            }
        }
    }

    /// Nothing comes for a while but what it asks of the phone.
    fn is_quiet(&mut self) {
        while let Ok(line) = self.lines.recv_timeout(Duration::from_millis(100)) {
            assert!(line.contains(r#""type":"bridge""#), "{line}");
        }
    }
}

fn said(kind: &str, text: &str) -> (String, String) {
    (kind.to_owned(), text.to_owned())
}

fn consents(about: &Inquiry, is_given: bool) -> Value {
    json!({ "type": "consent", "about": about.id(), "is_given": is_given })
}

/// What he said, out of all that the model is told with it.
fn his_words(question: &Question) -> String {
    ["birinci", "ikinci", "üçüncü", "dördüncü"].into_iter().find(|word| question.text.contains(*word)).unwrap_or("?").to_owned()
}

#[test]
fn three_are_done_at_once_and_a_fourth_is_refused() {
    let _alone = alone();
    let (_folder, gate) = (Folder::new(), Gate::default());
    let waits = gate.clone();
    let model = Model::new(move |question| {
        waits.wait();
        format!("answer \"Cevabın {}.\"", his_words(question))
    });
    let [one, two, three] = [("1", "birinci soru ne"), ("2", "ikinci soru ne"), ("3", "üçüncü soru ne")].map(|(id, words)| std::thread::spawn({
        let request = request(id, words, &model);
        move || begin(&request).expect("there is room").ends()
    }));
    // all three think now, and none of them waits for another one
    model.was_asked(3);
    assert!(begin(&request("4", "dördüncü soru ne", &model)).is_none(), "a fourth");
    assert!(begin(&request("2", "ikinci soru ne", &model)).is_none(), "one of them once more");
    gate.opens();
    let ends = [one, two, three].map(|one| one.join().expect("it ends"));
    assert_eq!(ends, [said("answer", "Cevabın birinci."), said("answer", "Cevabın ikinci."), said("answer", "Cevabın üçüncü.")]);
    // its place is free with the last line
    assert_eq!(begin(&request("4", "dördüncü soru ne", &model)).expect("there is room again").ends(), said("answer", "Cevabın dördüncü."));
    assert!(!hear("1", &json!({ "type": "stop", "id": "1" })), "it is over");
}

#[test]
fn a_stop_ends_one_and_no_other() {
    let _alone = alone();
    let (_folder, gate) = (Folder::new(), Gate::default());
    let waits = gate.clone();
    let model = Model::new(move |question| {
        waits.wait();
        format!("answer \"Cevabın {}.\"", his_words(question))
    });
    let mut all = [("1", "birinci soru ne"), ("2", "ikinci soru ne"), ("3", "üçüncü soru ne")].map(|(id, words)| begin(&request(id, words, &model)).expect("there is room"));
    for (number, running) in all.iter_mut().enumerate() {
        running.goes_on_until(&model, number + 1);
    }
    let [one, two, three] = all;
    // a stop for another one says nothing to this one
    one.says(&json!({ "type": "stop", "id": "2" }));
    two.says(&json!({ "type": "stop", "id": "2" }));
    assert_eq!(two.ends(), said("failed", "Durdurdum."));
    assert!(begin(&request("2", "ikinci soru ne", &model)).is_some_and(|again| {
        again.says(&json!({ "type": "stop", "id": "2" }));
        again.ends().0 == "failed"
    }), "its place is free, and the others have theirs");
    gate.opens();
    assert_eq!((one.ends(), three.ends()), (said("answer", "Cevabın birinci."), said("answer", "Cevabın üçüncü.")));
}

const PLANS_IT: &str = "schedule \"daily 08:00\" \"Hava durumunu söyle\"\ndone \"Planladım.\"";

/// The number of a question is made of its words, so two requests may ask under the same one.
#[test]
fn what_he_answers_is_heard_by_the_one_that_he_answers() {
    let _alone = alone();
    let folder = Folder::new();
    let model = Model::new(|question| if question.before == 0 { PLANS_IT.into() } else { "done \"Peki.\"".into() });
    let (mut one, mut two) = (begin(&request("1", "Her sabah sekizde hava durumunu söyle", &model)).expect("begun"), begin(&request("2", "Sabahları sekizde bana havayı söyle", &model)).expect("begun"));
    let (first, second) = (one.asks(), two.asks());
    assert_eq!(first.id(), second.id());
    two.says(&consents(&second, true));
    assert_eq!(two.ends(), said("done", "Planladım."));
    one.is_quiet();
    // words are no yes, and they go to whoever has asked
    let mut words = consents(&first, false);
    words["words"] = json!("akşam olsun");
    one.says(&words);
    assert_eq!(one.ends(), said("done", "Peki."));
    assert!(model.told_with("akşam olsun").contains("Her sabah sekizde"), "the one that had asked");
    assert_eq!(folder.diary().plans.all().len(), 1);
}

#[test]
fn what_several_plan_and_take_away_at_once_is_all_kept() {
    let _alone = alone();
    let folder = Folder::new();
    let now = freefall::clock::now();
    let (long_ago, seven) = (now - jiff::Span::new().hours(1), When::Weekly { days: (1..=7).collect(), at: jiff::civil::time(7, 0, 0, 0) });
    let mut diary = folder.diary();
    diary.plans.add(seven, "Perdeleri aç", "her sabah yedide perdeleri aç", long_ago).expect("written");
    diary.plans.add(When::Place { place: "home".into(), edge: Edge::Arrive, is_every: true }, "Kediyi besle", "eve varınca kediyi besle", long_ago).expect("written");
    let model = Model::new(|question| if question.text.contains("birinci") { "schedule \"daily 08:00\" \"Birinci\"\ndone \"Planladım.\"" } else { "schedule \"daily 09:00\" \"İkinci\"\ndone \"Planladım.\"" }.into());
    let (mut one, mut two) = (begin(&request("1", "Her sabah sekizde birinci işi yap", &model)).expect("begun"), begin(&request("2", "Her sabah dokuzda ikinci işi yap", &model)).expect("begun"));
    let (first, second) = (one.asks(), two.asks());
    // both have read the plans by now. What he does on the pages meanwhile is done at once
    assert!(freefall_here_unplan(1));
    let arrival = CString::new(json!({ "place": "home", "edge": "arrive", "at": now }).to_string()).expect("no zero");
    // SAFETY: it lives until this returns.
    assert!(unsafe { freefall_here_reached(arrival.as_ptr()) });
    let page = told(|tell, context| {
        let now = CString::new(now.to_string()).expect("no zero");
        // SAFETY: both live until this returns.
        unsafe { freefall_here_plans(now.as_ptr(), c"tr".as_ptr(), tell, context) }
    });
    assert_eq!((page[0]["plans"].as_array().map(Vec::len), page[0]["due"][0]["plan"].as_u64()), (Some(1), Some(1001)), "{page:?}");
    one.says(&consents(&first, true));
    two.says(&consents(&second, true));
    assert_eq!((one.ends(), two.ends()), (said("done", "Planladım."), said("done", "Planladım.")));
    let tasks: BTreeSet<String> = folder.diary().plans.all().iter().map(|plan| plan.task.clone()).collect();
    assert_eq!(tasks, ["Birinci", "Kediyi besle", "İkinci"].map(str::to_owned).into());
    assert!(folder.diary().plans.all().iter().any(|plan| plan.reached == Some(now)), "that he has arrived is not forgotten");
}

/// What an engine call tells before it returns.
fn told(call: impl FnOnce(extern "C" fn(*const c_char, *mut c_void), *mut c_void) -> bool) -> Vec<Value> {
    extern "C" fn keep(line: *const c_char, context: *mut c_void) {
        // SAFETY: the list lives until the call has returned, and nobody else uses it meanwhile.
        let (told, line) = unsafe { (&mut *context.cast::<Vec<Value>>(), CStr::from_ptr(line)) };
        told.push(serde_json::from_slice(line.to_bytes()).expect("json"));
    }
    let mut told = Vec::new();
    let is_told = call(keep, std::ptr::from_mut(&mut told).cast());
    assert_eq!(is_told, !told.is_empty());
    told
}

/// Both come to it in the same moment, in other words, and our app does one number once.
#[test]
fn the_same_order_of_two_requests_has_one_number() {
    let _alone = alone();
    let (_folder, gate) = (Folder::new(), Gate::default());
    let waits = gate.clone();
    let model = Model::new(move |_| {
        waits.wait();
        "alarm \"2099-01-05 06:41\"".into()
    });
    let does = |id: &'static str, words: &str| {
        let request = request(id, words, &model);
        std::thread::spawn(move || {
            let mut running = begin(&request).expect("begun");
            let order = running.comes_to("order");
            std::thread::sleep(Duration::from_millis(50));
            running.says(&json!({ "type": "did", "id": order["id"], "is_done": true, "text": "Kuruldu." }));
            (order["id"].clone(), running.ends())
        })
    };
    let both = [does("1", "Yediye çeyrek kala uyandır beni birinci"), does("2", "İkinci bir şey: 06.41'e alarm lazım")];
    model.was_asked(2);
    gate.opens();
    let both = both.map(|one| one.join().expect("it ends"));
    assert_eq!(both[0], both[1]);
    assert_eq!(both[0].1, said("done", "Kuruldu."));
}

fn ahead(words: &str) -> Value {
    let hearing = CString::new(json!({ "language": "tr", "words": words, "mode": "smart", "apps": apps() }).to_string()).expect("no zero");
    // SAFETY: it lives until this returns.
    told(|tell, context| unsafe { freefall_here_ahead(hearing.as_ptr(), tell, context) }).remove(0)
}

#[test]
fn while_he_speaks_nothing_is_opened_over_the_page_of_a_request() {
    let _alone = alone();
    let (_folder, gate) = (Folder::new(), Gate::default());
    let waits = gate.clone();
    // one thinks, and the other one thinks at a page that it has opened
    let model = Model::new(move |question| match question.text.contains("birinci") || question.before > 0 {
        false => "open \"Safari\"\nlook".into(),
        true => {
            waits.wait();
            "answer \"Oldu.\"".into()
        }
    });
    let (opens, looks) = (ahead("Spotify'da bir şarkı"), ahead("Bu sayfada"));
    assert_eq!((opens["opens"].as_str(), opens["op"]["op"].as_str(), looks["op"]["op"].as_str()), (Some(MUSIC), Some("open"), Some("read_front")));
    let mut thinks = begin(&request("1", "birinci soru ne", &model)).expect("begun");
    thinks.goes_on_until(&model, 1);
    assert_eq!((ahead("Spotify'da bir şarkı"), ahead("Bu sayfada")), (opens, looks), "nobody has the screen");
    let mut reads = begin(&request("2", "ikinci sayfada ne yazıyor", &model)).expect("begun");
    reads.goes_on_until(&model, 3);
    for words in ["Spotify'da bir şarkı", "Bu sayfada"] {
        assert_eq!(ahead(words), json!({ "is_known": false, "opens": null, "op": null }), "{words}");
    }
    gate.opens();
    assert_eq!((thinks.ends(), reads.ends()), (said("answer", "Oldu."), said("answer", "Oldu.")));
    assert_eq!(ahead("Spotify'da bir şarkı")["opens"], MUSIC);
}

fn waiting() -> Vec<String> {
    let now = CString::new(freefall::clock::now().to_string()).expect("no zero");
    // SAFETY: both live until this returns.
    let lines = told(|tell, context| unsafe { freefall_here_waiting(now.as_ptr(), c"tr".as_ptr(), tell, context) });
    assert!(lines.iter().all(|line| line["type"] == "job" && line["job"]["need"]["question"].is_string()), "{lines:?}");
    lines.iter().map(|line| line["job"]["id"].as_str().expect("an id").to_owned()).collect()
}

/// Opens a page, and on the page that it is shown then only he can go on.
fn needs_him(question: &Question) -> String {
    if question.before == 0 { "open \"Safari\"\nlook" } else { "need login \"Giriş yap\"" }.into()
}

#[test]
fn every_job_that_waits_for_him_is_told_the_first_one_first() {
    let _alone = alone();
    let (folder, gate) = (Folder::new(), Gate::default());
    let waits = gate.clone();
    let model = Model::new(move |question| {
        if question.text.contains("YOUR PART") {
            waits.wait();
            return "answer \"Açtım.\"".into();
        }
        needs_him(question)
    });
    let mut cards = Vec::new();
    for (id, words) in [("old", "birinci hesabıma gir"), ("new", "ikinci hesabıma gir")] {
        let mut running = begin(&request(id, words, &model)).expect("begun");
        let card = loop {
            let line = running.next();
            if let Ok(card) = serde_json::from_value::<Inquiry>(line["job"]["need"].clone()) {
                break card;
            }
        };
        assert_eq!(running.ends().0, "rests");
        cards.push(card);
    }
    assert_eq!(waiting(), ["old", "new"]);
    // iOS has ended the app meanwhile
    assert!(open(&folder.0));
    assert_eq!(waiting(), ["old", "new"]);
    // he has done what the older one waits for, and it goes on
    let mut answer = request("old", "birinci hesabıma gir", &model);
    answer["answer"] = json!({ "about": cards[0].id(), "is_given": true });
    let mut running = begin(&answer).expect("begun");
    assert_eq!(waiting(), ["new"], "from the moment on in which it is begun");
    running.goes_on_until(&model, 5);
    assert_eq!(waiting(), ["new"]);
    gate.opens();
    running.ends();
    assert_eq!(waiting(), ["new"]);
}

fn give_up(job: &str) -> Vec<Value> {
    let job = CString::new(job).expect("no zero");
    // SAFETY: both live until this returns.
    told(|tell, context| unsafe { freefall_here_give_up(job.as_ptr(), c"tr".as_ptr(), tell, context) })
}

/// He has stopped it in its chat, where only its card was left.
#[test]
fn a_job_that_waits_for_him_can_be_given_up_while_others_are_done() {
    let _alone = alone();
    let (_folder, gate) = (Folder::new(), Gate::default());
    let waits = gate.clone();
    let model = Model::new(move |question| {
        if question.text.contains("YOUR PART") || question.text.contains("üçüncü") {
            waits.wait();
            return "answer \"Oldu.\"".into();
        }
        // one has set an alarm before it comes to what only he can do
        let first = if question.before == 0 && question.text.contains("birinci") { "alarm \"2099-01-05 06:41\"\n" } else { "" };
        first.to_owned() + &needs_him(question)
    });
    let rests = |id: &str, words: &str| {
        let mut running = begin(&request(id, words, &model)).expect("begun");
        let card = loop {
            let line = running.next();
            if line["type"] == "order" {
                running.says(&json!({ "type": "did", "id": line["id"], "is_done": true, "text": "Kuruldu." }));
            }
            if let Ok(card) = serde_json::from_value::<Inquiry>(line["job"]["need"].clone()) {
                break card;
            }
        };
        assert_eq!(running.ends().0, "rests");
        card
    };
    let (_, card) = (rests("one", "birinci hesabıma gir"), rests("two", "ikinci hesabıma gir"));
    let mut other = begin(&request("three", "üçüncü soru ne", &model)).expect("begun");
    other.goes_on_until(&model, 5);
    assert_eq!((give_up("nobody"), give_up("three")), (Vec::new(), Vec::new()));
    let said = give_up("one");
    // what was done for good stays done, and he hears of it
    assert!(said.len() == 1 && said[0]["type"] == "failed" && said[0]["text"].as_str().is_some_and(|text| text.starts_with("Durdurdum.")), "{said:?}");
    assert_eq!((waiting(), give_up("one")), (vec!["two".to_owned()], Vec::new()));
    // and the alarm that it has set stays known: with the same words there would be a second one
    let mut again = begin(&request("again", "birinci hesabıma gir", &model)).expect("begun");
    assert_eq!(again.asks().question, "Bunu daha önce yapmış olabilirim. Yine de yapayım mı?");
    again.says(&json!({ "type": "stop", "id": "again" }));
    assert_eq!(again.ends().0, "failed");
    // one that a request is at is stopped there
    let mut answer = request("two", "ikinci hesabıma gir", &model);
    answer["answer"] = json!({ "about": card.id(), "is_given": true });
    let mut running = begin(&answer).expect("begun");
    running.goes_on_until(&model, 6);
    assert_eq!(give_up("two"), Vec::<Value>::new());
    running.says(&json!({ "type": "stop", "id": "two" }));
    assert_eq!(running.ends(), ("failed".to_owned(), "Durdurdum.".to_owned()));
    gate.opens();
    assert_eq!((other.ends(), waiting()), (("answer".to_owned(), "Oldu.".to_owned()), Vec::new()));
}

/// Whoever has thought about the last request goes on with the next one in that chat. What he knows is told in no other one.
#[test]
fn whoever_has_heard_it_goes_on_in_his_chat_alone() {
    let _alone = alone();
    let (_folder, gate) = (Folder::new(), Gate::default());
    assert!(keeps_key());
    let waits = gate.clone();
    let model = Model::new(move |question| {
        if question.text.contains("ikinci") {
            waits.wait();
        }
        format!("answer \"{} sonra {}.\"", question.before, his_words(question))
    });
    let asks = |chat: &str, id: &str, words: &str| begin(&in_chat(chat, id, words, &model)).expect("begun");
    assert_eq!(asks("a", "a1", "birinci soru ne").ends(), said("answer", "0 sonra birinci."));
    // another chat begins with somebody who knows nothing, and the first one goes on meanwhile
    let mut other = asks("b", "b1", "ikinci soru ne");
    other.goes_on_until(&model, 2);
    assert_eq!(asks("a", "a2", "üçüncü soru ne").ends(), said("answer", "2 sonra üçüncü."));
    assert!(!model.told_with("ikinci").contains("birinci") && model.told_with("üçüncü").contains("birinci"));
    gate.opens();
    assert_eq!(other.ends(), said("answer", "0 sonra ikinci."));
    assert_eq!(asks("b", "b2", "dördüncü soru ne").ends(), said("answer", "2 sonra dördüncü."));
    assert!(model.told_with("dördüncü").contains("ikinci") && !model.told_with("dördüncü").contains("birinci"));
}

const TELLING: &str = "Bunu unutma, kahveyi sütsüz içiyorum.";
const FACT: &str = "Kahveyi sütsüz içiyorsun.";
const LEARNED: &str = r#"{"new":[{"quote":"kahveyi sütsüz içiyorum","text":"Kahveyi sütsüz içiyorsun.","slot":null,"name":null,"until":null}],"over":[]}"#;

#[test]
fn what_he_wants_forgotten_is_what_he_said_in_that_chat_and_nobody_goes_on_knowing_it() {
    let _alone = alone();
    let (folder, gate) = (Folder::new(), Gate::default());
    assert!(keeps_key());
    let waits = gate.clone();
    let model = Model::new(move |question| {
        if question.text.contains("ikinci") {
            waits.wait();
        }
        if question.text.contains("Result: ") { LEARNED.into() } else { format!("answer \"{} önce.\"", question.before) }
    });
    let asks = |chat: &str, id: &str, words: &str| begin(&in_chat(chat, id, words, &model)).expect("begun");
    assert_eq!(asks("a", "a1", TELLING).ends(), said("answer", "0 önce."));
    until("it is learned after the last line", || folder.facts() == [FACT]);
    // this one is told of it, and is at it for long
    let asked = model.count();
    let mut knows = asks("b", "b1", "ikinci soru: kahveyi nasıl içiyorum");
    knows.goes_on_until(&model, asked + 1);
    assert!(model.told_with("ikinci").contains(FACT));
    // in a chat in which he has told nothing "bunu" is nothing that is remembered
    assert_eq!(asks("c", "c1", "Bunu unut").ends().0, "done");
    assert_eq!(folder.facts(), [FACT]);
    assert_eq!(asks("a", "a2", "Bunu unut").ends().0, "done");
    assert_eq!(folder.facts(), Vec::<String>::new());
    gate.opens();
    assert_eq!(knows.ends().0, "answer");
    assert_eq!(asks("b", "b2", "üçüncü soru ne").ends(), said("answer", "0 önce."), "whoever knew it is not asked any more");
    assert!(!model.told_with("üçüncü").contains(FACT));
}
