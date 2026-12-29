//! What a Mac has learned comes to the phone over the C call, as Swift passes it on. Everything in it is made up.

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use freefall::along::{Load, Package};
use freefall::companion::ToApp;
use freefall::core::atlas::Atlas;
use freefall::core::fact::{self, Memory, New, Source};
use freefall::core::habit::Habit;
use freefall::seal::Seal;
use freefall::store::{Habits, LetGo};
use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_learned, freefall_here_open};
use serde_json::{Value, json};

const SEAL: [u8; 32] = [7; 32];
const SECRET: &str = "Uydurma Hanım";

/// There is one place in a program.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("freefall-along-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0).expect("a folder").map(|file| file.expect("a file").file_name().to_string_lossy().into_owned()).collect();
        names.sort_unstable();
        names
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

extern "C" fn tell(line: *const c_char, context: *mut c_void) {
    // SAFETY: the list lives until the call returns, and the line until this does.
    let (told, line) = unsafe { (&mut *context.cast::<Vec<String>>(), CStr::from_ptr(line)) };
    told.push(line.to_string_lossy().into_owned());
}

/// What the engine answers, if it understood the line.
fn answer(line: &str) -> Option<Value> {
    let (line, mut told) = (CString::new(line).expect("no zero"), Vec::<String>::new());
    // SAFETY: all of it lives until this returns.
    let is_told = unsafe { freefall_here_learned(line.as_ptr(), tell, std::ptr::from_mut(&mut told).cast()) };
    assert_eq!(told.len(), usize::from(is_told));
    told.pop().map(|line| serde_json::from_str(&line).expect("json"))
}

/// The lines as they come from the Mac.
fn lines(habits: usize) -> Vec<String> {
    let habits: Vec<Habit> = (0..habits).map(|number| Habit::new(&format!("{number}. listeyi göster"), vec!["find \"Notlar\" \"liste\" ".repeat(20)], jiff::civil::datetime(2026, 12, 20, 9, 0, 0, 0))).collect();
    let new = New { text: format!("Komşun dediğin kişi {SECRET}."), slot: None, name: None, quote: SECRET.into(), source: Source::Said, until: None, is_on_purpose: true };
    let facts = fact::learned(&Memory::default(), &new, jiff::civil::date(2026, 12, 20));
    let load = Load::new(&Package::new("a".into(), &habits, &facts, &habits[..1], &Atlas::default()).expect("written")).expect("packed");
    load.pieces().iter().map(|piece| serde_json::to_string(&ToApp::Along(piece.clone())).expect("written")).collect()
}

fn went(line: &str) -> String {
    answer(line).expect("an answer")["went"].as_str().expect("a word").to_owned()
}

/// Sends one after the other. What became of the last one.
fn sent(lines: &[String]) -> String {
    lines.iter().fold(String::new(), |_, line| went(line))
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn what_a_mac_sends_lies_sealed_beside_the_book_once_all_of_it_is_there() {
    let _serial = one_at_a_time();
    let log = Log::default();
    let writer = log.clone();
    let heard = tracing_subscriber::fmt().with_max_level(tracing::Level::TRACE).with_writer(move || writer.clone()).finish();
    let _heard = tracing::subscriber::set_default(heard);
    let folder = Folder::new("whole");
    assert!(open(&folder.0));
    let before = folder.files();
    let lines = lines(400);
    let (last, first) = lines.split_last().expect("pieces");
    assert!(first.len() > 2);
    for (part, line) in first.iter().enumerate() {
        let answer = answer(line).expect("an answer");
        assert_eq!((answer["type"].as_str(), answer["part"].as_u64(), answer["went"].as_str()), (Some("took"), Some(part as u64), Some("next")));
        assert_eq!(folder.files(), before, "nothing is written before the last piece");
    }
    let end = answer(last).expect("an answer");
    assert_eq!((end["went"].as_str(), &end["left"]), (Some("kept"), &json!([])));
    assert_eq!(Habits::load_from(&folder.0, &Seal::new(&SEAL)).expect("opened").all().len(), 400);
    for name in folder.files() {
        assert!(!String::from_utf8_lossy(&std::fs::read(folder.0.join(&name)).expect("read")).contains(SECRET), "{name}");
    }
    let log = String::from_utf8_lossy(&log.0.lock().expect("the log")).into_owned();
    assert!(log.contains("is here") && !log.contains(SECRET) && !log.contains("listeyi"), "{log}");
}

#[test]
fn whatever_cannot_be_taken_is_refused_at_once() {
    let _serial = one_at_a_time();
    let folder = Folder::new("refused");
    assert!(open(&folder.0));
    let lines = lines(400);
    assert_eq!([went(&lines[1]), went(&lines[0]), went(&lines[2]), went(&lines[1])], ["refused", "next", "refused", "refused"]);
    // no file can be written: the Mac tries it again another time
    let in_the_way = folder.0.join("habits.new");
    std::fs::create_dir(&in_the_way).expect("made");
    assert_eq!(sent(&lines), "refused");
    std::fs::remove_dir(&in_the_way).expect("gone");
    assert_eq!(sent(&lines), "kept");
    // no such line at all
    for line in ["", "{}", r#"{"type":"leaving"}"#] {
        assert_eq!(answer(line), None);
    }
}

extern "C" fn pass_on(line: *const c_char, context: *mut c_void) {
    // SAFETY: the sender is never freed, and lines come one after the other.
    let (told, line) = unsafe { (&*context.cast::<Sender<String>>(), CStr::from_ptr(line)) };
    drop(told.send(line.to_string_lossy().into_owned()));
}

/// The phone works alone since he said so, and does a request of his while the Mac comes to hear it.
#[test]
fn a_request_that_is_being_done_does_not_keep_it_away() {
    let _serial = one_at_a_time();
    let folder = Folder::new("busy");
    assert!(open(&folder.0));
    // whoever thinks takes the question and never answers
    let model = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let request = json!({ "id": "a1", "words": "Bu sayfada ne yazıyor", "is_called": true, "by_phrase": false, "mode": "smart", "local_time": jiff::Zoned::now().datetime(),
        "rehearsed_model": format!("http://{}/v1", model.local_addr().expect("an address")), "apps": [] });
    let (request, (told, lines)) = (CString::new(request.to_string()).expect("no zero"), channel::<String>());
    let told = Box::leak(Box::new(told));
    // SAFETY: the sender is never freed.
    assert!(unsafe { freefall_here_begin(request.as_ptr(), pass_on, std::ptr::from_ref(told).cast_mut().cast()) });
    assert_eq!(sent(&self::lines(400)), "kept");
    let stop = CString::new(r#"{"type":"stop","id":"a1"}"#).expect("no zero");
    // SAFETY: it lives until this returns.
    assert!(unsafe { freefall_here_hear(stop.as_ptr()) }, "it was still being done");
    loop {
        let line: Value = serde_json::from_str(&lines.recv_timeout(Duration::from_secs(30)).expect("a last line")).expect("json");
        if matches!(line["type"].as_str(), Some("done" | "answer" | "failed")) {
            break;
        }
        if line["type"] == "bridge" {
            let reply = CString::new(json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "error", "text": "no phone here" } }).to_string()).expect("no zero");
            // SAFETY: it lives until this returns.
            unsafe { freefall_here_hear(reply.as_ptr()) };
        }
    }
}

#[test]
fn what_he_has_forgotten_altogether_is_gone_from_the_disk_and_can_come_again() {
    let _serial = one_at_a_time();
    let folder = Folder::new("forgotten");
    assert!(open(&folder.0));
    let before = folder.files();
    assert_eq!(sent(&lines(3)), "kept");
    assert_ne!(folder.files(), before);
    let let_go = |what: LetGo| {
        let answer = answer(&serde_json::to_string(&ToApp::LetGo { what }).expect("written")).expect("an answer");
        assert_eq!((&answer["type"], &answer["what"]), (&json!("has_let_go"), &json!(what)));
        answer["is_done"] == true
    };
    assert!(let_go(LetGo::WhatCameAlong));
    assert_eq!(Habits::load_from(&folder.0, &Seal::new(&SEAL)).expect("opened").all().len(), 0);
    assert_eq!(sent(&lines(3)), "kept");
    assert_eq!(Habits::load_from(&folder.0, &Seal::new(&SEAL)).expect("opened").all().len(), 3);
    assert!(let_go(LetGo::Everything) && let_go(LetGo::Everything));
    assert_eq!(folder.files(), before);
    assert_eq!(sent(&lines(3)), "kept");
    assert_eq!(Habits::load_from(&folder.0, &Seal::new(&SEAL)).expect("opened").all().len(), 3);
}
